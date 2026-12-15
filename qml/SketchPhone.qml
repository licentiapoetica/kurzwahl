import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "Util.js" as Util

// The "sketch" skin: a hand-drawn dial pad on white paper. The artwork comes
// from scripts/gen-sketch-skin.py.
Rectangle {
    id: root
    required property var phone
    property alias number: field.text
    signal menuRequested(Item anchor)

    color: "white"

    readonly property var calls: Util.parse(phone.callsJson, [])
    // The call the two handsets act on: a ringing one first, then the active one.
    readonly property var current: calls.find(c => c.ringing && c.incoming)
        || calls.find(c => c.state === "connected" && !c.hold)
        || calls[0] || null
    readonly property bool inCall: calls.some(c => c.state === "connected")
    readonly property var established: ["connected", "hold", "remotehold"]
    property string dtmfDigits: ""

    function press(key) {
        phone.dtmf(key); // DTMF in a call, otherwise the local key tone
        if (inCall)
            dtmfDigits = (dtmfDigits + key).slice(-12);
        else
            field.insert(field.length, key);
        field.forceActiveFocus();
    }

    function callOrAnswer() {
        if (current && current.ringing && current.incoming) {
            phone.answer(current.id);
            return;
        }
        const n = field.text.trim();
        if (!n) {
            field.text = phone.lastNumber;
            return;
        }
        if (phone.call(n))
            field.clear();
    }

    function hangUp() {
        if (!current)
            field.clear();
        else if (current.ringing && current.incoming)
            phone.decline(current.id);
        else
            phone.hangup(current.id);
    }

    function statusLine() {
        if (!current)
            return phone.statusText + (phone.dnd ? " · " + qsTr("Do not disturb") : "");
        let s = current.ringing && current.incoming ? qsTr("Incoming call…")
            : established.includes(current.state)
                ? Util.duration(current.duration) + (current.state === "hold" ? " · " + qsTr("on hold")
                    : current.state === "remotehold" ? " · " + qsTr("held by the other side") : "")
            : current.stateText;
        if (calls.length > 1)
            s += " · " + qsTr("%1 calls").arg(calls.length);
        if (dtmfDigits)
            s += " · " + dtmfDigits;
        return s;
    }

    // Ready to type as soon as the skin is shown.
    onVisibleChanged: if (visible) field.forceActiveFocus()
    Component.onCompleted: if (visible) field.forceActiveFocus()

    Connections {
        target: root.phone
        function onHasCallsChanged() {
            if (!root.phone.hasCalls)
                root.dtmfDigits = "";
        }
    }

    component SketchButton: AbstractButton {
        id: button
        required property string art
        property int fill: Image.PreserveAspectFit
        focusPolicy: Qt.NoFocus
        Layout.fillWidth: true
        Layout.fillHeight: true
        scale: pressed ? 0.92 : 1
        Behavior on scale {
            NumberAnimation { duration: 60 }
        }
        contentItem: Image {
            source: "skins/sketch/" + button.art + ".svg"
            sourceSize: Qt.size(Math.max(1, button.width), Math.max(1, button.height))
            fillMode: button.fill
            smooth: true
        }
        background: null
    }

    // An icon that toggles mute; a red scribble crosses it out while muted.
    component MuteButton: SketchButton {
        id: mute
        property bool muted
        Layout.fillWidth: false
        Layout.preferredWidth: height
        Image {
            anchors.fill: parent
            visible: mute.muted
            source: "skins/sketch/strike.svg"
            sourceSize: Qt.size(Math.max(1, width), Math.max(1, height))
            fillMode: Image.PreserveAspectFit
        }
    }

    // A hand-drawn slider: a wobbly outline, pencil hatching up to the value, a scribbled knob.
    component SketchSlider: Slider {
        id: slider
        property bool muted
        from: 0
        to: 100
        focusPolicy: Qt.NoFocus
        Layout.fillWidth: true
        Layout.fillHeight: true
        opacity: muted ? 0.4 : 1
        background: Item {
            x: slider.leftPadding
            y: slider.topPadding + (slider.availableHeight - height) / 2
            width: slider.availableWidth
            height: Math.min(24, slider.availableHeight * 0.8)
            Item {
                width: slider.visualPosition * parent.width
                height: parent.height
                clip: true
                Image {
                    width: slider.availableWidth
                    height: parent.height
                    source: "skins/sketch/track-fill.svg"
                    sourceSize: Qt.size(Math.max(1, width), Math.max(1, height))
                    fillMode: Image.Stretch
                }
            }
            Image {
                anchors.fill: parent
                source: "skins/sketch/track.svg"
                sourceSize: Qt.size(Math.max(1, width), Math.max(1, height))
                fillMode: Image.Stretch
            }
        }
        handle: Image {
            readonly property real size: Math.min(28, slider.availableHeight)
            x: slider.leftPadding + slider.visualPosition * (slider.availableWidth - width)
            y: slider.topPadding + (slider.availableHeight - height) / 2
            width: size
            height: size
            source: "skins/sketch/knob.svg"
            sourceSize: Qt.size(Math.max(1, width), Math.max(1, height))
            scale: slider.pressed ? 1.15 : 1
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 14
        anchors.topMargin: 18
        spacing: 10

        // Display and backspace
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 15
            Layout.fillHeight: true
            spacing: 6

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 4

                Image {
                    anchors.fill: parent
                    source: "skins/sketch/display.svg"
                    sourceSize: Qt.size(Math.max(1, width), Math.max(1, height))
                    fillMode: Image.Stretch
                }
                // Takes the keyboard input (typing, pasting); its own text is invisible
                // and the handwriting below draws it instead. Editing happens at the end.
                TextField {
                    id: field
                    anchors.fill: parent
                    background: null
                    color: "transparent"
                    selectionColor: "transparent"
                    selectedTextColor: "transparent"
                    cursorDelegate: Item {}
                    inputMethodHints: Qt.ImhDialableCharactersOnly
                    onTextChanged: cursorPosition = length
                    onCursorPositionChanged: if (cursorPosition !== length) cursorPosition = length
                    onAccepted: root.callOrAnswer()
                    Keys.onEscapePressed: root.hangUp()
                }

                Handwriting {
                    id: writing
                    anchors.left: parent.left
                    anchors.leftMargin: parent.width * 0.08
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.verticalCenterOffset: status.text ? -parent.height * 0.11 : 0
                    maxWidth: parent.width * 0.84
                    glyphHeight: parent.height * (status.text ? 0.42 : 0.5)
                    // While a call is up and nothing is typed, show who it is with.
                    text: field.text || (root.current ? (root.current.name || root.current.number) : "")
                    caret: field.activeFocus && !!field.text || field.activeFocus && !root.current
                }
                Label {
                    id: status
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.leftMargin: parent.width * 0.09
                    anchors.rightMargin: parent.width * 0.06
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: parent.height * 0.17
                    text: root.statusLine()
                    color: "#555555"
                    font.pixelSize: Math.max(10, parent.height * 0.15)
                    elide: Text.ElideRight
                }
            }
            SketchButton {
                art: "backspace"
                Layout.preferredWidth: 1
                onClicked: field.remove(field.length - 1, field.length)
                onPressAndHold: field.clear()
            }
        }

        // Call, hang up, menu
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 15
            Layout.fillHeight: true
            spacing: 6

            SketchButton {
                art: "call"
                Layout.preferredWidth: 9
                onClicked: root.callOrAnswer()
            }
            SketchButton {
                art: "hangup"
                Layout.preferredWidth: 11
                onClicked: root.hangUp()
            }
            Item {
                Layout.preferredWidth: 1
                Layout.fillWidth: true
            }
            SketchButton {
                id: gear
                art: "gear"
                Layout.preferredWidth: 8
                Layout.maximumHeight: parent.height * 0.9
                Layout.alignment: Qt.AlignVCenter
                onClicked: root.menuRequested(gear)
            }
        }

        GridLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: 70
            columns: 3
            rowSpacing: 8
            columnSpacing: 16

            Repeater {
                model: [["1", "1"], ["2", "2"], ["3", "3"], ["4", "4"], ["5", "5"], ["6", "6"],
                        ["7", "7"], ["8", "8"], ["9", "9"], ["*", "star"], ["0", "0"], ["#", "hash"]]
                delegate: SketchButton {
                    required property var modelData
                    art: "key-" + modelData[1]
                    fill: Image.Stretch
                    onClicked: root.press(modelData[0])
                    onPressAndHold: if (modelData[0] === "0" && !root.inCall) field.insert(field.length, "+")
                }
            }
        }

        // Speaker and microphone
        GridLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: 15
            Layout.topMargin: 4
            columns: 2
            rowSpacing: 2
            columnSpacing: 8

            MuteButton {
                art: "speaker"
                muted: root.phone.speakerMuted
                onClicked: root.phone.toggleMute("output")
            }
            SketchSlider {
                value: root.phone.speakerVolume
                muted: root.phone.speakerMuted
                onMoved: root.phone.setVolume("output", value)
            }
            MuteButton {
                art: "mic"
                muted: root.phone.micMuted
                onClicked: root.phone.toggleMute("input")
            }
            SketchSlider {
                value: root.phone.micVolume
                muted: root.phone.micMuted
                onMoved: root.phone.setVolume("input", value)
            }
        }
    }
}
