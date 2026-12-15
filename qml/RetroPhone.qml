import QtQuick
import QtQuick.Controls
import QtQuick.Shapes
import "Util.js" as Util
import "LcdFont.js" as Font

// The "retro" skin: a classic monochrome candybar phone. One context key (the
// Navi key, labelled on the LCD), a C key, an up/down rocker and the keypad.
// The window around it is transparent and frameless (see Main.qml).
Item {
    id: root
    required property var phone
    property alias number: field.text
    signal menuRequested(Item anchor)

    readonly property var calls: Util.parse(phone.callsJson, [])
    readonly property var established: ["connected", "hold", "remotehold"]
    readonly property var current: calls.find(c => c.ringing && c.incoming)
        || calls.find(c => c.state === "connected")
        || calls[0] || null
    readonly property bool inCall: !!current && established.includes(current.state)
    property string dtmfDigits: ""
    property var now: new Date()
    property real volumeShownUntil: 0
    // Up/down in idle steps through recent numbers.
    property int recentIndex: -1
    property string recentName: ""
    property bool settingRecent: false

    Timer {
        interval: 1000
        repeat: true
        running: root.visible
        onTriggered: root.now = new Date()
    }

    onVisibleChanged: if (visible) field.forceActiveFocus()
    Component.onCompleted: if (visible) field.forceActiveFocus()

    // Hidden game: dial *#76253*# (S-N-A-K-E). Like a phone's service codes it
    // starts as soon as the code is complete.
    readonly property string gameCode: "*#76253*#"
    readonly property bool playing: game.active && !current
    SnakeGame {
        id: game
        suspended: !!root.current || !root.visible || !root.Window.active
    }
    function startGame() {
        field.clear();
        game.start();
        field.forceActiveFocus();
    }

    Connections {
        target: root.phone
        function onHasCallsChanged() {
            if (!root.phone.hasCalls)
                root.dtmfDigits = "";
        }
    }

    // ---- keys ---------------------------------------------------------------

    function press(key) {
        if (playing) {
            game.key(key);
            return;
        }
        phone.dtmf(key); // DTMF in a call, otherwise the local key tone
        if (inCall)
            dtmfDigits = (dtmfDigits + key).slice(-11);
        else
            field.insert(field.length, key);
        field.forceActiveFocus();
    }

    function navi() {
        if (playing) {
            game.navi();
            return;
        }
        if (field.text.trim() === gameCode) {
            startGame();
            return;
        }
        const c = current;
        if (c && c.ringing && c.incoming)
            phone.answer(c.id);
        else if (c && established.includes(c.state))
            phone.toggleHold(c.id);
        else if (c)
            phone.hangup(c.id);
        else if (field.text.trim()) {
            if (phone.call(field.text.trim()))
                field.clear();
        } else
            menuRequested(naviKey);
        field.forceActiveFocus();
    }

    function cKey() {
        if (playing) {
            game.quit();
            field.forceActiveFocus();
            return;
        }
        const c = current;
        if (c && c.ringing && c.incoming)
            phone.decline(c.id);
        else if (field.text)
            field.remove(field.length - 1, field.length);
        else if (c)
            phone.hangup(c.id);
        field.forceActiveFocus();
    }

    function recent() {
        const seen = {};
        return Util.parse(phone.historyJson, []).filter(h => {
            if (!h.number || seen[h.number])
                return false;
            seen[h.number] = true;
            return true;
        });
    }

    function scroll(step) {
        if (playing) {
            game.key(step < 0 ? "2" : "8"); // the rocker steers up and down
            return;
        }
        if (current) {
            // In a call the rocker sets the earpiece volume, as on the real thing.
            const v = Math.max(0, Math.min(100, phone.speakerVolume + step * 10));
            phone.setVolume("output", v);
            volumeShownUntil = Date.now() + 2000;
            now = new Date();
            return;
        }
        const list = recent();
        if (list.length === 0)
            return;
        recentIndex = ((recentIndex + step) % list.length + list.length) % list.length;
        settingRecent = true;
        field.text = list[recentIndex].number;
        settingRecent = false;
        recentName = list[recentIndex].name || "";
    }

    // ---- what the LCD shows -------------------------------------------------

    // LCD text area, in dots.
    readonly property int lcdLeft: 8
    readonly property int lcdRight: 76
    readonly property int lcdMiddle: 42

    function trim(text, scale) {
        const n = Font.fit(lcdRight - lcdLeft, scale || 1);
        return text.length > n ? text.slice(0, n - 1) + "." : text;
    }

    function text(t, y, opts) {
        const o = opts || {};
        return { t: "text", text: o.keepLength ? t : trim(t, o.scale), x: o.x !== undefined ? o.x : lcdMiddle,
                 y: y, scale: o.scale || 1, align: o.align || "center" };
    }

    function idleStatus() {
        if (phone.unreadMessages > 0)
            return phone.unreadMessages === 1 ? qsTr("1 message") : qsTr("%1 messages").arg(phone.unreadMessages);
        if (phone.dnd)
            return qsTr("Silent");
        switch (phone.statusKind) {
        case "connecting": return qsTr("Connecting");
        case "error": return qsTr("No service");
        case "offline": return qsTr("Offline");
        case "local": return qsTr("Local");
        default: return Qt.formatDate(now, "dd.MM.yyyy");
        }
    }

    function numberLines(n) {
        const ops = [];
        if (n.length <= 10) {
            // Big digits, five to a line, right-aligned.
            const lines = n.length <= 5 ? [n] : [n.slice(0, n.length - 5), n.slice(n.length - 5)];
            const top = lines.length === 1 ? 17 : 9;
            lines.forEach((l, i) => ops.push(text(l, top + i * 16, { scale: 2, align: "right", x: lcdRight, keepLength: true })));
        } else {
            const per = Font.fit(lcdRight - lcdLeft, 1);
            const tail = n.slice(-per * 3);
            for (let i = 0; i * per < tail.length; i++)
                ops.push(text(tail.slice(i * per, (i + 1) * per), 10 + i * 9, { align: "right", x: lcdRight, keepLength: true }));
        }
        return ops;
    }

    function scene() {
        if (playing)
            return game.ops();
        const kind = phone.statusKind;
        const bars = kind === "online" || kind === "local" ? 4
            : kind === "connecting" ? 1 + now.getSeconds() % 4 : 0;
        let ops = [
            { t: "icon", name: "antenna", x: 0, y: 0 },
            { t: "bars", x: 0, y: 10, filled: bars, mirror: false },
            { t: "icon", name: "battery", x: 80, y: 0 },
            { t: "bars", x: 83, y: 10, filled: 4, mirror: true }
        ];
        let soft = "";
        const c = current;

        if (c && Date.now() < volumeShownUntil) {
            ops.push(text(qsTr("Volume"), 9));
            ops.push({ t: "rect", x: 14, y: 22, w: 56, h: 9, fill: false });
            const w = Math.round(52 * phone.speakerVolume / 100);
            if (w > 0)
                ops.push({ t: "rect", x: 16, y: 24, w: w, h: 5, fill: true });
            soft = established.includes(c.state) ? (c.state === "hold" ? qsTr("Resume") : qsTr("Hold")) : "";
        } else if (c && c.ringing && c.incoming) {
            ops.push(text(c.name || c.number, 6));
            if (c.name && c.name !== c.number)
                ops.push(text(c.number, 16));
            if (now.getSeconds() % 2 === 0)
                ops.push(text(qsTr("calling"), 27));
            soft = qsTr("Answer");
        } else if (c && established.includes(c.state)) {
            ops.push(text(c.name || c.number, 4));
            if (c.state === "hold") {
                ops.push(text(qsTr("On hold"), 15));
                ops.push(text(Util.duration(c.duration), 25));
            } else {
                ops.push(text(Util.duration(c.duration), 15, { scale: 2 }));
            }
            if (dtmfDigits)
                ops.push(text(dtmfDigits, 32, { align: "right", x: lcdRight }));
            soft = c.state === "hold" ? qsTr("Resume") : qsTr("Hold");
        } else if (c) {
            ops.push(text(qsTr("Calling"), 10));
            ops.push(text(c.name || c.number, 22));
            soft = qsTr("End");
        } else if (field.text) {
            if (recentName && recentIndex >= 0)
                ops.push(text(recentName, 0));
            ops = ops.concat(numberLines(field.text));
            soft = qsTr("Call");
        } else {
            ops.push(text(Qt.formatTime(now, "hh:mm"), 1, { align: "right", x: 77 }));
            ops.push(text(phone.accountTitle || "Kurzwahl", 15));
            ops.push(text(idleStatus(), 26));
            soft = qsTr("Menu");
        }
        if (soft)
            ops.push(text(soft, 41));
        return ops;
    }

    // ---- the phone --------------------------------------------------------
    // Drawn in a 240×500 design space and scaled to fit the window. The LCD is
    // laid over it at full resolution so its dots stay crisp.

    // Keyboard input: digits, Backspace, Enter (Navi), Escape (C), Up/Down.
    TextField {
        id: field
        width: 1
        height: 1
        opacity: 0
        inputMethodHints: Qt.ImhDialableCharactersOnly
        onTextChanged: {
            if (text === root.gameCode)
                Qt.callLater(root.startGame);
            if (!root.settingRecent) {
                root.recentIndex = -1;
                root.recentName = "";
            }
        }
        onAccepted: root.navi()
        // While the game runs, every key goes to it and nothing reaches the field.
        Keys.onPressed: event => {
            if (!root.playing)
                return;
            event.accepted = true;
            const turns = { [Qt.Key_Right]: 0, [Qt.Key_Down]: 1, [Qt.Key_Left]: 2, [Qt.Key_Up]: 3 };
            if (event.key in turns) {
                if (!game.paused && !game.over)
                    game.turn(turns[event.key]);
            } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space)
                game.navi();
            else if (event.key === Qt.Key_Escape || event.key === Qt.Key_Backspace)
                game.quit();
            else if (event.text.length === 1)
                game.key(event.text);
        }
        Keys.onEscapePressed: root.cKey()
        Keys.onUpPressed: root.scroll(-1)
        Keys.onDownPressed: root.scroll(1)
    }

    // Design space: 214×497, the proportions of the handset this skin is modelled on.
    readonly property real k: Math.min(width / 214, height / 497)
    readonly property string bodyPath: "M107.5,4.4 C115.0,4.4 121.8,4.5 130.0,4.8 C138.2,5.1 149.2,5.4 157.0,6.4 "
        + "C164.8,7.4 171.8,8.9 177.0,11.0 C182.2,13.1 185.1,15.7 188.0,19.0 C190.9,22.3 192.8,26.5 194.5,31.0 "
        + "C196.2,35.5 197.4,40.8 198.5,46.0 C199.6,51.2 200.4,56.7 201.2,62.0 C202.0,67.3 202.7,72.5 203.5,78.0 "
        + "C204.3,83.5 205.2,88.8 206.0,95.0 C206.8,101.2 207.7,107.5 208.3,115.0 "
        + "C209.0,122.5 209.5,130.8 209.9,140.0 C210.3,149.2 210.2,162.9 210.5,170.0 "
        + "C210.8,177.1 211.3,178.0 211.5,182.7 C211.6,187.3 211.4,193.2 211.3,198.0 "
        + "C211.3,202.8 211.3,207.3 211.2,211.7 C211.2,216.1 211.2,220.2 211.1,224.4 "
        + "C211.0,228.5 210.9,232.4 210.7,236.4 C210.5,240.3 210.2,244.2 210.0,248.0 "
        + "C209.8,251.8 209.5,252.5 209.3,259.5 C209.0,266.5 209.1,279.9 208.6,290.0 "
        + "C208.1,300.1 207.2,310.0 206.5,320.0 C205.8,330.0 205.0,340.0 204.3,350.0 "
        + "C203.6,360.0 202.9,370.0 202.2,380.0 C201.5,390.0 200.8,400.0 200.1,410.0 "
        + "C199.3,420.0 198.5,431.3 197.9,440.0 C197.3,448.7 196.8,456.3 196.4,462.0 "
        + "C196.0,467.7 195.9,470.8 195.5,474.0 C195.1,477.2 194.9,479.2 194.0,481.5 "
        + "C193.1,483.8 191.8,485.9 190.0,487.5 C188.2,489.1 186.0,490.4 183.0,491.3 "
        + "C180.0,492.2 179.2,492.5 172.0,492.9 C164.8,493.2 150.8,493.3 140.0,493.4 "
        + "C129.2,493.5 118.3,493.5 107.5,493.5 C96.7,493.5 85.8,493.5 75.0,493.4 "
        + "C64.2,493.3 50.2,493.2 43.0,492.9 C35.8,492.5 35.0,492.2 32.0,491.3 C29.0,490.4 26.8,489.1 25.0,487.5 "
        + "C23.2,485.9 21.9,483.8 21.0,481.5 C20.1,479.2 19.9,477.2 19.5,474.0 C19.1,470.8 19.0,467.7 18.6,462.0 "
        + "C18.2,456.3 17.7,448.7 17.1,440.0 C16.5,431.3 15.7,420.0 14.9,410.0 C14.2,400.0 13.5,390.0 12.8,380.0 "
        + "C12.1,370.0 11.4,360.0 10.7,350.0 C10.0,340.0 9.2,330.0 8.5,320.0 C7.8,310.0 6.9,300.1 6.4,290.0 "
        + "C5.9,279.9 6.0,266.5 5.7,259.5 C5.5,252.5 5.2,251.8 5.0,248.0 C4.8,244.2 4.5,240.3 4.3,236.4 "
        + "C4.1,232.4 4.0,228.5 3.9,224.4 C3.8,220.2 3.8,216.1 3.8,211.7 C3.7,207.3 3.7,202.8 3.7,198.0 "
        + "C3.6,193.2 3.4,187.3 3.5,182.7 C3.7,178.0 4.2,177.1 4.5,170.0 C4.8,162.9 4.7,149.2 5.1,140.0 "
        + "C5.5,130.8 6.0,122.5 6.7,115.0 C7.4,107.5 8.2,101.2 9.0,95.0 C9.8,88.8 10.7,83.5 11.5,78.0 "
        + "C12.3,72.5 13.0,67.3 13.8,62.0 C14.6,56.7 15.4,51.2 16.5,46.0 C17.6,40.8 18.8,35.5 20.5,31.0 "
        + "C22.2,26.5 24.1,22.3 27.0,19.0 C29.9,15.7 32.8,13.1 38.0,11.0 C43.2,8.9 50.2,7.4 58.0,6.4 "
        + "C65.8,5.4 76.8,5.1 85.0,4.8 C93.2,4.5 100.0,4.4 107.5,4.4 Z"
    readonly property string navyPath: "M107.5,7.0 C115.0,7.0 121.9,7.0 130.0,7.5 C138.1,8.0 148.4,8.7 156.0,10.0 "
        + "C163.6,11.3 170.8,13.3 175.5,15.5 C180.2,17.7 181.8,20.1 184.0,23.0 C186.2,25.9 187.6,28.8 189.0,33.0 "
        + "C190.4,37.2 191.6,42.7 192.5,48.0 C193.4,53.3 193.5,57.2 194.5,65.0 C195.5,72.8 197.4,85.0 198.5,95.0 "
        + "C199.6,105.0 200.3,115.0 201.0,125.0 C201.7,135.0 202.2,145.0 202.5,155.0 "
        + "C202.8,165.0 203.0,176.7 203.0,185.0 C203.0,193.3 203.0,198.3 202.5,205.0 "
        + "C202.0,211.7 201.0,218.3 200.0,225.0 C199.0,231.7 198.2,238.8 196.5,245.0 "
        + "C194.8,251.2 192.9,256.3 190.0,262.0 C187.1,267.7 182.0,273.7 179.0,279.0 "
        + "C176.0,284.3 175.0,289.5 172.0,294.0 C169.0,298.5 165.5,302.3 161.0,306.0 "
        + "C156.5,309.7 150.8,313.3 145.0,316.0 C139.2,318.7 132.2,320.8 126.0,322.0 "
        + "C119.8,323.2 113.8,323.7 107.5,323.5 C101.2,323.3 93.9,322.3 88.0,321.0 "
        + "C82.1,319.7 76.7,317.5 72.0,315.5 C67.3,313.5 64.3,312.4 60.0,309.0 C55.7,305.6 50.0,300.0 46.0,295.0 "
        + "C42.0,290.0 39.5,284.5 36.0,279.0 C32.5,273.5 27.9,267.7 25.0,262.0 C22.1,256.3 20.2,251.2 18.5,245.0 "
        + "C16.8,238.8 16.0,231.7 15.0,225.0 C14.0,218.3 13.0,211.7 12.5,205.0 C12.0,198.3 12.0,193.3 12.0,185.0 "
        + "C12.0,176.7 12.2,165.0 12.5,155.0 C12.8,145.0 13.3,135.0 14.0,125.0 C14.7,115.0 15.4,105.0 16.5,95.0 "
        + "C17.6,85.0 19.5,72.8 20.5,65.0 C21.5,57.2 21.6,53.3 22.5,48.0 C23.4,42.7 24.6,37.2 26.0,33.0 "
        + "C27.4,28.8 28.8,25.9 31.0,23.0 C33.2,20.1 34.8,17.7 39.5,15.5 C44.2,13.3 51.4,11.3 59.0,10.0 "
        + "C66.6,8.7 76.9,8.0 85.0,7.5 C93.1,7.0 100.0,7.0 107.5,7.0 Z M107.5,11.5 "
        + "C103.8,11.6 92.6,11.6 85.0,12.0 C77.4,12.4 68.2,13.0 62.0,14.0 C55.8,15.0 51.7,16.1 48.0,18.0 "
        + "C44.3,19.9 41.9,22.7 40.0,25.5 C38.1,28.3 37.5,31.2 36.5,35.0 C35.5,38.8 34.8,43.0 34.0,48.0 "
        + "C33.2,53.0 32.4,57.2 31.5,65.0 C30.6,72.8 29.3,85.8 28.5,95.0 C27.7,104.2 27.0,110.8 26.5,120.0 "
        + "C26.0,129.2 25.6,140.0 25.5,150.0 C25.4,160.0 25.7,170.8 26.0,180.0 C26.3,189.2 26.8,197.5 27.5,205.0 "
        + "C28.2,212.5 29.0,219.2 30.0,225.0 C31.0,230.8 32.0,235.5 33.5,240.0 C35.0,244.5 36.8,248.6 39.0,252.0 "
        + "C41.2,255.4 44.0,258.2 47.0,260.5 C50.0,262.8 53.7,264.8 57.0,266.0 C60.3,267.2 65.3,267.7 67.0,268.0 "
        + "C69.2,266.9 75.5,263.2 80.0,261.5 C84.5,259.8 89.4,258.8 94.0,258.0 "
        + "C98.6,257.2 103.0,257.0 107.5,257.0 C112.0,257.0 116.4,257.2 121.0,258.0 "
        + "C125.6,258.8 130.5,259.8 135.0,261.5 C139.5,263.2 145.8,266.9 148.0,268.0 "
        + "C149.7,267.7 154.7,267.2 158.0,266.0 C161.3,264.8 165.0,262.8 168.0,260.5 "
        + "C171.0,258.2 173.8,255.4 176.0,252.0 C178.2,248.6 180.0,244.5 181.5,240.0 "
        + "C183.0,235.5 184.0,230.8 185.0,225.0 C186.0,219.2 186.8,212.5 187.5,205.0 "
        + "C188.2,197.5 188.7,189.2 189.0,180.0 C189.3,170.8 189.6,160.0 189.5,150.0 "
        + "C189.4,140.0 189.0,129.2 188.5,120.0 C188.0,110.8 187.3,104.2 186.5,95.0 "
        + "C185.7,85.8 184.4,72.8 183.5,65.0 C182.6,57.2 181.8,53.0 181.0,48.0 C180.2,43.0 179.5,38.8 178.5,35.0 "
        + "C177.5,31.2 176.9,28.3 175.0,25.5 C173.1,22.7 170.7,19.9 167.0,18.0 C163.3,16.1 159.2,15.0 153.0,14.0 "
        + "C146.8,13.0 137.6,12.4 130.0,12.0 C122.4,11.6 111.2,11.6 107.5,11.5 Z"
    readonly property string lensPath: "M67,268 C69.2,266.9 75.5,263.2 80.0,261.5 C84.5,259.8 89.4,258.8 94.0,258.0 "
        + "C98.6,257.2 103.0,257.0 107.5,257.0 C112.0,257.0 116.4,257.2 121.0,258.0 "
        + "C125.6,258.8 130.5,259.8 135.0,261.5 C139.5,263.2 145.8,266.9 148.0,268.0 "
        + "C146.0,269.5 140.3,274.6 136.0,277.0 C131.7,279.4 126.8,281.3 122.0,282.5 "
        + "C117.2,283.7 112.3,284.0 107.5,284.0 C102.7,284.0 97.8,283.7 93.0,282.5 "
        + "C88.2,281.3 83.3,279.4 79.0,277.0 C74.7,274.6 69.0,269.5 67.0,268.0 Z"

    // Silver plastic: light in the middle, darker towards the edges.
    component Silver: LinearGradient {
        property bool dark: false
        x1: 0; y1: 0; x2: 214; y2: 0
        GradientStop { position: 0.0; color: dark ? "#7f858e" : "#9aa0a8" }
        GradientStop { position: 0.08; color: dark ? "#aab0b8" : "#c9cdd3" }
        GradientStop { position: 0.45; color: dark ? "#c6cad0" : "#e6e8eb" }
        GradientStop { position: 0.92; color: dark ? "#a6acb4" : "#c5c9cf" }
        GradientStop { position: 1.0; color: dark ? "#7a8089" : "#959ba3" }
    }

    Item {
        id: art
        width: 214
        height: 497
        x: (root.width - width * root.k) / 2
        y: (root.height - height * root.k) / 2
        transformOrigin: Item.TopLeft
        scale: root.k

        // Drag the phone to move the (frameless) window; right-click for the menu.
        DragHandler {
            target: null
            onActiveChanged: if (active) root.Window.window.startSystemMove()
        }
        TapHandler {
            acceptedButtons: Qt.RightButton
            onTapped: root.menuRequested(naviKey)
        }

        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer

            // Body
            ShapePath {
                strokeColor: "#70757d"
                strokeWidth: 1
                fillGradient: Silver {}
                PathSvg { path: root.bodyPath }
            }
            // Light from the top, shade at the bottom
            ShapePath {
                strokeColor: "transparent"
                fillGradient: LinearGradient {
                    x1: 0; y1: 0; x2: 0; y2: 497
                    GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.3) }
                    GradientStop { position: 0.25; color: Qt.rgba(1, 1, 1, 0.0) }
                    GradientStop { position: 0.8; color: Qt.rgba(0, 0, 0, 0.0) }
                    GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.14) }
                }
                PathSvg { path: root.bodyPath }
            }
            // Navy ring around the upper face, widening into the key area below the screen
            ShapePath {
                strokeColor: "#17224a"
                strokeWidth: 0.8
                fillRule: ShapePath.OddEvenFill
                fillGradient: LinearGradient {
                    x1: 20; y1: 10; x2: 190; y2: 320
                    GradientStop { position: 0.0; color: "#4a66a4" }
                    GradientStop { position: 0.45; color: "#2c417c" }
                    GradientStop { position: 1.0; color: "#18244e" }
                }
                PathSvg { path: root.navyPath }
            }
            // Navi key: a silver lens
            ShapePath {
                strokeColor: "#1a2446"
                strokeWidth: 1
                fillGradient: LinearGradient {
                    x1: 0; y1: 257; x2: 0; y2: 284
                    GradientStop { position: 0; color: naviKey.pressed ? "#aeb3bb" : "#c9cdd3" }
                    GradientStop { position: 1; color: naviKey.pressed ? "#c9cdd3" : "#eceef0" }
                }
                PathSvg { path: root.lensPath }
            }
            ShapePath {
                strokeColor: naviKey.pressed ? "#7fd0f5" : "#2da2d6"
                strokeWidth: 4.5
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                PathSvg { path: "M91,270.5 L124,270.5" }
            }
            // C key. Its outer edge, like the rocker's, is a piece of the navy outline.
            ShapePath {
                strokeColor: "#1a2446"
                strokeWidth: 1
                joinStyle: ShapePath.RoundJoin
                fillGradient: Silver { dark: cButton.pressed }
                PathSvg {
                    path: "M61.26,309.96 C60.85,309.66 60.43,309.34 60.00,309.00 C55.67,305.58 50.00,300.00 46.00,295.00 "
                        + "C42.00,290.00 39.50,284.50 36.00,279.00 C34.60,276.80 33.03,274.55 31.46,272.27 "
                        + "C33.0,271.8 37.2,269.8 40.5,269.6 C43.8,269.4 47.2,269.4 51.0,271.2 C54.8,273.0 59.2,277.3 63.0,280.3 "
                        + "C66.8,283.3 71.8,287.1 73.6,289.3 C75.4,291.5 74.8,291.4 73.8,293.6 C72.8,295.8 69.6,299.8 67.5,302.5 "
                        + "C65.4,305.2 62.3,308.7 61.3,310.0 Z"
                }
            }
            ShapePath {
                strokeColor: "#1c2233"
                strokeWidth: 1.8
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                PathSvg { path: "M57.5,284 C51,285.5 50.5,292.5 57,294" }
            }
            // Up/down rocker
            ShapePath {
                strokeColor: "#1a2446"
                strokeWidth: 1
                joinStyle: ShapePath.RoundJoin
                fillGradient: Silver { dark: rocker.pressed }
                PathSvg {
                    path: "M184.53,270.62 C182.52,273.50 180.50,276.33 179.00,279.00 C176.00,284.33 175.00,289.50 172.00,294.00 "
                        + "C169.00,298.50 165.50,302.33 161.00,306.00 C156.50,309.67 150.83,313.33 145.00,316.00 "
                        + "C139.57,318.48 133.21,320.46 127.32,321.73 C126.6,321.2 124.4,321.1 123.2,318.5 "
                        + "C122.0,315.9 121.0,309.3 120.4,306.0 C119.8,302.7 119.4,300.5 119.6,298.5 "
                        + "C119.8,296.5 118.4,296.6 121.8,294.2 C125.2,291.8 134.0,287.0 140.0,283.8 "
                        + "C146.0,280.6 152.7,277.4 158.0,275.2 C163.3,273.0 167.6,271.4 172.0,270.6 "
                        + "C176.4,269.8 182.4,270.6 184.5,270.6 Z"
                }
            }
            ShapePath {
                strokeColor: "#1c2233"
                strokeWidth: 1.8
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                joinStyle: ShapePath.RoundJoin
                PathSvg { path: "M159,281.5 L165.5,281.5 L165.5,287.5 M131,300.5 L131,307 L137.5,307" }
            }
        }

        // Earpiece: five dark slots in a shallow groove
        Rectangle {
            x: 104
            y: 20
            width: 7
            height: 68
            radius: 3.5
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Qt.rgba(0, 0, 0, 0.1) }
                GradientStop { position: 1; color: Qt.rgba(1, 1, 1, 0.35) }
            }
        }
        Repeater {
            model: 5
            delegate: Rectangle {
                required property int index
                x: 103.5
                y: 23.5 + index * 13.3
                width: 8
                height: 3.6
                radius: 1.8
                color: "#2a2d34"
            }
        }

        Text {
            x: 0
            width: 214
            y: 100
            horizontalAlignment: Text.AlignHCenter
            text: "KURZWAHL"
            color: "#1b2756"
            font.pixelSize: 11
            font.bold: true
            font.letterSpacing: 1
        }

        // The screen sits straight in the silver face
        Rectangle {
            id: glass
            x: 37.5
            y: 135
            width: 140
            height: 105
            radius: 7
            color: "#a9cfa6"
            border.color: "#7d8a85"
            border.width: 1.2
        }

        // Hit areas (the keys themselves are drawn above)
        AbstractButton {
            id: naviKey
            x: 68
            y: 256
            width: 80
            height: 28
            focusPolicy: Qt.NoFocus
            background: null
            onClicked: root.navi()
        }
        AbstractButton {
            id: cButton
            x: 36
            y: 270
            width: 40
            height: 38
            focusPolicy: Qt.NoFocus
            background: null
            onClicked: root.cKey()
            onPressAndHold: field.clear()
        }
        // Upper right end: up. Lower left end: down.
        MouseArea {
            id: rocker
            x: 120
            y: 272
            width: 60
            height: 49
            onClicked: mouse => root.scroll(mouse.x > width / 2 ? -1 : 1)
        }

        // Keypad: oval keys on a smile; the labels stay level while the keys tilt.
        Repeater {
            model: [
                { d: "1", l: "oo", x: 47.5, y: 337.5, r: 20, side: -1 }, { d: "2", l: "abc", x: 107.5, y: 343.5, r: 0, side: 0 }, { d: "3", l: "def", x: 167.5, y: 336, r: -20, side: 1 },
                { d: "4", l: "ghi", x: 49, y: 370.5, r: 22, side: -1 }, { d: "5", l: "jkl", x: 107.5, y: 378.5, r: 0, side: 0 }, { d: "6", l: "mno", x: 165.5, y: 370.5, r: -22, side: 1 },
                { d: "7", l: "pqrs", x: 52, y: 404, r: 20, side: -1 }, { d: "8", l: "tuv", x: 107.5, y: 413.5, r: 0, side: 0 }, { d: "9", l: "wxyz", x: 162.5, y: 404, r: -20, side: 1 },
                { d: "*", l: "+", x: 53.5, y: 438.5, r: 16, side: -1, ds: 20, ls: 12 }, { d: "0", l: "\u2423", x: 107.5, y: 446.5, r: 0, side: 0, ls: 13, lift: 5 }, { d: "#", l: "\u2302", x: 161, y: 437.5, r: -16, side: 1, ls: 11, lift: 3 }
            ]
            delegate: AbstractButton {
                id: key
                required property var modelData
                x: modelData.x - width / 2
                y: modelData.y - height / 2
                width: 45
                height: 26
                rotation: modelData.r
                focusPolicy: Qt.NoFocus
                onClicked: root.press(modelData.d)
                onPressAndHold: {
                    if (modelData.d === "0" && !root.inCall)
                        field.insert(field.length, "+");
                    else if (modelData.d === "1" && !root.current && root.phone.hasVoicemail)
                        root.phone.callVoicemail();
                }
                background: Shape {
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeColor: "#30353f"
                        strokeWidth: 1.5
                        // Dished keys: darker at the top, lighter towards the bottom.
                        fillGradient: LinearGradient {
                            x1: 8; y1: 0; x2: 37; y2: 26
                            GradientStop { position: 0; color: key.pressed ? "#6f757e" : "#8c929b" }
                            GradientStop { position: 0.55; color: key.pressed ? "#a3a8b0" : "#c9cdd2" }
                            GradientStop { position: 1; color: key.pressed ? "#c2c6cc" : "#eef0f2" }
                        }
                        PathSvg { path: "M1,13 A21.5,12 0 1,0 44,13 A21.5,12 0 1,0 1,13 Z" }
                    }
                }
                contentItem: Item {
                    // Left column: digit up left, letters down right. Right column: mirrored.
                    Item {
                        anchors.centerIn: parent
                        width: 36
                        height: 20
                        rotation: -key.modelData.r
                        Text {
                            x: key.modelData.side > 0 ? parent.width - width - 2 : key.modelData.side < 0 ? 2 : 3
                            y: (key.modelData.side === 0 ? 2 : -1) - (key.modelData.ds ? 3 : 0)
                            text: key.modelData.d
                            color: "#10131a"
                            font.pixelSize: key.modelData.ds || 14
                            font.bold: true
                        }
                        Text {
                            x: key.modelData.side > 0 ? 1 : parent.width - width - (key.modelData.side < 0 ? 1 : 2)
                            y: (key.modelData.side === 0 ? 7 : 9) - (key.modelData.lift || 0) - (key.modelData.ls ? 2 : 0)
                            text: key.modelData.l
                            color: "#10131a"
                            font.pixelSize: key.modelData.ls || 9
                            font.bold: true
                        }
                    }
                }
            }
        }
    }

    // The LCD, over the glass, unscaled.
    Lcd {
        x: art.x + (glass.x + 5) * root.k
        y: art.y + (glass.y + 6) * root.k
        width: (glass.width - 10) * root.k
        height: (glass.height - 12) * root.k
        squareDots: false
        paper: "#a9cfa6"
        ink: "#16261a"
        ops: root.scene()
    }
}
