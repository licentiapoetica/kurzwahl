import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import "Util.js" as Util

// Port of MicroSIP's SettingsDlg (+ feature codes, auto-answer options, commands).
Dialog {
    id: root
    required property var phone
    title: qsTr("Settings")
    modal: true
    anchors.centerIn: Overlay.overlay
    // A real top-level window, not limited by the small main window.
    popupType: Popup.Window
    width: 480
    height: 640
    standardButtons: Dialog.Save | Dialog.Cancel

    property var original: ({})
    property var local: ({})
    property var devices: []
    property var availableCodecs: []
    property var enabledCodecs: []

    function fields() {
        const out = [];
        const walk = item => {
            for (let i = 0; i < item.children.length; ++i) {
                const c = item.children[i];
                if (c.key !== undefined && typeof c.load === "function")
                    out.push(c);
                walk(c);
            }
        };
        walk(pages);
        return out;
    }

    onAboutToShow: {
        original = Util.parse(phone.settingsJson, {});
        local = Util.parse(phone.localAccountJson(), {});
        devices = Util.parse(phone.audioDevicesJson(), []);
        const codecs = Util.parse(phone.codecsJson(), { available: [], enabled: [] });
        enabledCodecs = codecs.enabled.filter(c => codecs.available.length === 0 || codecs.available.some(a => a.toLowerCase() === c.toLowerCase()));
        availableCodecs = codecs.available.filter(a => !enabledCodecs.some(e => e.toLowerCase() === a.toLowerCase()));
        fields().forEach(f => f.load(original));
        inputDevice.load(original);
        outputDevice.load(original);
        ringDevice.load(original);
        localName.text = local.displayName || "";
        localUser.text = local.username || "";
        tabs.currentIndex = 0;
    }

    onAccepted: {
        const s = Object.assign({}, original);
        fields().forEach(f => f.store(s));
        inputDevice.store(s);
        outputDevice.store(s);
        ringDevice.store(s);
        s.audioCodecs = enabledCodecs.join(" ");
        const l = Object.assign({}, local);
        l.displayName = localName.text.trim();
        l.username = localUser.text.trim();
        phone.saveSettings(JSON.stringify(s), JSON.stringify(l));
    }

    component DeviceCombo: ComboBox {
        required property string key
        required property bool capture
        Layout.fillWidth: true
        readonly property var choices: root.devices.filter(d => d.key !== "" && (capture ? d.inputs > 0 : d.outputs > 0))
        readonly property bool pipewire: root.devices.some(d => d.driver === "PipeWire")
        readonly property var names: [""].concat(choices.map(d => d.key))
        model: [pipewire ? qsTr("System default (PipeWire)") : qsTr("System default")].concat(choices.map(d => d.label))
        function load(s) {
            currentIndex = Math.max(0, names.indexOf(s[key] || ""));
        }
        function store(s) {
            s[key] = names[currentIndex] || "";
        }
    }

    component Heading: Label {
        font.bold: true
        Layout.columnSpan: 2
        Layout.topMargin: 6
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        TabBar {
            id: tabs
            Layout.fillWidth: true
            TabButton { text: qsTr("General") }
            TabButton { text: qsTr("Audio") }
            TabButton { text: qsTr("Calls") }
            TabButton { text: qsTr("Network") }
            TabButton { text: qsTr("Advanced") }
        }

        StackLayout {
            id: pages
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.topMargin: 8
            currentIndex: tabs.currentIndex

            // ---- General
            ScrollView {
                id: generalScroll
                contentWidth: availableWidth
                GridLayout {
                    width: generalScroll.availableWidth
                    columns: 2
                    Label { text: qsTr("Skin") }
                    SettingCombo { key: "skin"; values: ["", "sketch", "retro"]; model: [qsTr("System style"), qsTr("Sketch (hand-drawn dial pad)"), qsTr("Retro (monochrome candybar phone)")] }
                    SettingCheck { key: "minimized"; text: qsTr("Start hidden in the system tray"); Layout.columnSpan: 2 }
                    SettingCheck { key: "bringToFrontOnIncoming"; text: qsTr("Bring window to front on incoming call"); Layout.columnSpan: 2 }
                    SettingCheck { key: "alwaysOnTop"; text: qsTr("Always on top"); Layout.columnSpan: 2 }
                    SettingCheck { key: "localDtmf"; text: qsTr("Play key tones and sound effects"); Layout.columnSpan: 2 }
                    SettingCheck { key: "enableLog"; text: qsTr("Write a SIP log file"); Layout.columnSpan: 2 }
                    Heading { text: qsTr("Tabs") }
                    SettingCheck { key: "showContactsTab"; text: qsTr("Contacts"); Layout.columnSpan: 2 }
                    SettingCheck { key: "showCallsTab"; text: qsTr("Calls"); Layout.columnSpan: 2 }
                    SettingCheck { key: "disableMessaging"; inverted: true; text: qsTr("Chat (turns messaging on)"); Layout.columnSpan: 2 }
                    Heading { text: qsTr("Recording") }
                    Label { text: qsTr("Folder") }
                    RowLayout {
                        Layout.fillWidth: true
                        SettingText { id: recPath; key: "recordingPath"; placeholderText: qsTr("~/Recordings/Kurzwahl") }
                        ToolButton {
                            icon.name: "document-open-folder"
                            text: "…"
                            onClicked: folderDialog.open()
                        }
                    }
                    SettingCheck { key: "autoRecording"; text: qsTr("Record all calls automatically"); Layout.columnSpan: 2 }
                    SettingCheck { key: "recordingButton"; text: qsTr("Show record button"); Layout.columnSpan: 2 }
                    SettingCheck { key: "buttonConf"; text: qsTr("Show conference button"); Layout.columnSpan: 2 }
                    SettingCheck { key: "buttonAc"; text: qsTr("Show attended transfer button"); Layout.columnSpan: 2 }
                }
            }

            // ---- Audio
            ScrollView {
                id: audioScroll
                contentWidth: availableWidth
                GridLayout {
                    width: audioScroll.availableWidth
                    columns: 2
                    Label { text: qsTr("Microphone") }
                    DeviceCombo { id: inputDevice; key: "audioInputDevice"; capture: true }
                    Label { text: qsTr("Speaker") }
                    DeviceCombo { id: outputDevice; key: "audioOutputDevice"; capture: false }
                    Label { text: qsTr("Ring device") }
                    DeviceCombo { id: ringDevice; key: "audioRingDevice"; capture: false }
                    Label { text: qsTr("Ringtone") }
                    RowLayout {
                        Layout.fillWidth: true
                        SettingText { id: ringtone; key: "ringingSound"; placeholderText: qsTr("Built-in") }
                        ToolButton {
                            text: "…"
                            icon.name: "document-open"
                            onClicked: ringtoneDialog.open()
                        }
                    }
                    Label { text: qsTr("Ring volume") }
                    SettingSpin { key: "volumeRing"; from: 0; to: 100 }
                    Label { text: qsTr("Key tone volume") }
                    SettingSpin { key: "keyToneVolume"; from: 0; to: 100 }
                    SettingCheck { key: "micAmplification"; text: qsTr("Microphone amplification"); Layout.columnSpan: 2 }
                    SettingCheck { key: "ec"; text: qsTr("Echo cancellation"); Layout.columnSpan: 2 }
                    SettingCheck { key: "vad"; text: qsTr("Voice activity detection"); Layout.columnSpan: 2 }
                    SettingCheck { key: "opusStereo"; text: qsTr("Opus stereo"); Layout.columnSpan: 2 }
                    Button {
                        text: qsTr("Rescan devices")
                        icon.name: "view-refresh"
                        Layout.columnSpan: 2
                        onClicked: {
                            root.phone.refreshDevices();
                            root.devices = Util.parse(root.phone.audioDevicesJson(), []);
                        }
                    }

                    Heading { text: qsTr("Codecs (in order of preference)") }
                    RowLayout {
                        Layout.columnSpan: 2
                        Layout.fillWidth: true
                        ColumnLayout {
                            Layout.fillWidth: true
                            Label { text: qsTr("Available"); opacity: 0.7 }
                            ListView {
                                id: availList
                                Layout.fillWidth: true
                                Layout.preferredHeight: 150
                                clip: true
                                model: root.availableCodecs
                                delegate: ItemDelegate {
                                    required property var modelData
                                    required property int index
                                    width: ListView.view.width
                                    text: modelData
                                    highlighted: ListView.isCurrentItem
                                    onClicked: ListView.view.currentIndex = index
                                    onDoubleClicked: addCodec.clicked()
                                }
                            }
                        }
                        ColumnLayout {
                            ToolButton {
                                id: addCodec
                                icon.name: "go-next"
                                enabled: availList.currentIndex >= 0 && availList.currentIndex < root.availableCodecs.length
                                onClicked: {
                                    const c = root.availableCodecs[availList.currentIndex];
                                    root.availableCodecs = root.availableCodecs.filter(x => x !== c);
                                    root.enabledCodecs = root.enabledCodecs.concat([c]);
                                }
                            }
                            ToolButton {
                                id: removeCodec
                                icon.name: "go-previous"
                                enabled: enList.currentIndex >= 0 && enList.currentIndex < root.enabledCodecs.length
                                onClicked: {
                                    const c = root.enabledCodecs[enList.currentIndex];
                                    root.enabledCodecs = root.enabledCodecs.filter(x => x !== c);
                                    root.availableCodecs = root.availableCodecs.concat([c]);
                                }
                            }
                            ToolButton {
                                icon.name: "go-up"
                                enabled: enList.currentIndex > 0
                                onClicked: {
                                    const i = enList.currentIndex;
                                    const e = root.enabledCodecs.slice();
                                    [e[i - 1], e[i]] = [e[i], e[i - 1]];
                                    root.enabledCodecs = e;
                                    enList.currentIndex = i - 1;
                                }
                            }
                            ToolButton {
                                icon.name: "go-down"
                                enabled: enList.currentIndex >= 0 && enList.currentIndex < root.enabledCodecs.length - 1
                                onClicked: {
                                    const i = enList.currentIndex;
                                    const e = root.enabledCodecs.slice();
                                    [e[i + 1], e[i]] = [e[i], e[i + 1]];
                                    root.enabledCodecs = e;
                                    enList.currentIndex = i + 1;
                                }
                            }
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            Label { text: qsTr("Enabled"); opacity: 0.7 }
                            ListView {
                                id: enList
                                Layout.fillWidth: true
                                Layout.preferredHeight: 150
                                clip: true
                                model: root.enabledCodecs
                                delegate: ItemDelegate {
                                    required property var modelData
                                    required property int index
                                    width: ListView.view.width
                                    text: modelData
                                    highlighted: ListView.isCurrentItem
                                    onClicked: ListView.view.currentIndex = index
                                    onDoubleClicked: removeCodec.clicked()
                                }
                            }
                        }
                    }
                }
            }

            // ---- Calls
            ScrollView {
                id: callsScroll
                contentWidth: availableWidth
                GridLayout {
                    width: callsScroll.availableWidth
                    columns: 2
                    Label { text: qsTr("DTMF method") }
                    SettingCombo { key: "dtmfMethod"; values: [0, 1, 2, 3]; model: [qsTr("Auto"), qsTr("In-band"), "RFC 2833", "SIP INFO"] }
                    Label { text: qsTr("Auto answer") }
                    SettingCombo {
                        key: "autoAnswer"
                        values: ["", "button", "header", "all"]
                        model: [qsTr("Never"), qsTr("When enabled in the menu"), qsTr("When requested by the caller"), qsTr("Always")]
                    }
                    Label { text: qsTr("Auto answer delay (s)") }
                    SettingSpin { key: "autoAnswerDelay"; from: 0; to: 600 }
                    Label { text: qsTr("Only auto answer") }
                    SettingText { key: "autoAnswerNumber"; placeholderText: qsTr("numbers, wildcards, separated by ;") }
                    Label { text: qsTr("Deny incoming") }
                    SettingCombo {
                        key: "denyIncoming"
                        values: ["", "user", "domain", "userdomain", "remotedomain", "all"]
                        model: [qsTr("Never"), qsTr("Other user"), qsTr("Other domain"), qsTr("Other user or domain"), qsTr("Remote domain differs"), qsTr("All calls")]
                    }
                    Label { text: qsTr("Forwarding") }
                    SettingCombo {
                        key: "forwarding"
                        values: ["", "button", "all"]
                        model: [qsTr("Never"), qsTr("When enabled in the menu"), qsTr("Always")]
                    }
                    Label { text: qsTr("Forward to") }
                    SettingText { key: "forwardingNumber" }
                    Label { text: qsTr("Forward after (s)") }
                    SettingSpin { key: "forwardingDelay"; from: 0; to: 600 }
                    SettingCheck { key: "callWaiting"; text: qsTr("Call waiting"); Layout.columnSpan: 2 }
                    Label { text: qsTr("Max. concurrent calls") }
                    SettingSpin { key: "maxConcurrentCalls"; from: 0; to: 32 }
                    Label { text: qsTr("Hang up after (s)") }
                    SettingSpin { key: "autoHangUpTime"; from: 0; to: 86400 }

                    Heading { text: qsTr("Feature codes") }
                    SettingCheck { key: "enableFeatureCodeCp"; text: qsTr("Call pickup") }
                    SettingText { key: "featureCodeCp" }
                    SettingCheck { key: "enableFeatureCodeBt"; text: qsTr("Blind transfer via DTMF") }
                    SettingText { key: "featureCodeBt" }
                    SettingCheck { key: "enableFeatureCodeAt"; text: qsTr("Attended transfer via DTMF") }
                    SettingText { key: "featureCodeAt" }
                }
            }

            // ---- Network
            ScrollView {
                id: netScroll
                contentWidth: availableWidth
                GridLayout {
                    width: netScroll.availableWidth
                    columns: 2
                    Label { text: qsTr("Source port") }
                    SettingSpin { key: "sourcePort"; from: 0; to: 65535 }
                    Label { text: qsTr("RTP ports from") }
                    SettingSpin { key: "rtpPortMin"; from: 0; to: 65535 }
                    Label { text: qsTr("RTP ports to") }
                    SettingSpin { key: "rtpPortMax"; from: 0; to: 65535 }
                    SettingCheck { key: "rport"; text: qsTr("Use rport"); Layout.columnSpan: 2 }
                    SettingCheck { key: "enableStun"; text: qsTr("STUN server") }
                    SettingText { key: "stun"; placeholderText: "stun.example.com" }
                    SettingCheck { key: "dnsSrv"; text: qsTr("DNS SRV, name servers") }
                    SettingText { key: "dnsSrvNs"; placeholderText: "1.1.1.1; 9.9.9.9" }
                    Label { text: qsTr("User agent") }
                    SettingText { key: "userAgent"; placeholderText: "Kurzwahl/" + root.phone.version }

                    Heading { text: qsTr("Local account (direct IP calls)") }
                    SettingCheck { key: "enableLocalAccount"; text: qsTr("Enable alongside the SIP account"); Layout.columnSpan: 2 }
                    Label { text: qsTr("Display name") }
                    TextField { id: localName; Layout.fillWidth: true }
                    Label { text: qsTr("Username") }
                    TextField { id: localUser; Layout.fillWidth: true }
                }
            }

            // ---- Advanced: hooks
            ScrollView {
                id: advScroll
                contentWidth: availableWidth
                GridLayout {
                    width: advScroll.availableWidth
                    columns: 2
                    Label {
                        text: qsTr("Commands run on call events. The number is passed as the first argument.")
                        wrapMode: Text.Wrap
                        Layout.columnSpan: 2
                        Layout.fillWidth: true
                        opacity: 0.8
                    }
                    Label { text: qsTr("Outgoing call") }
                    SettingText { key: "cmdOutgoingCall" }
                    Label { text: qsTr("Incoming call") }
                    SettingText { key: "cmdIncomingCall" }
                    Label { text: qsTr("Ringing") }
                    SettingText { key: "cmdCallRing" }
                    Label { text: qsTr("Answered") }
                    SettingText { key: "cmdCallAnswer" }
                    Label { text: qsTr("Busy / declined") }
                    SettingText { key: "cmdCallBusy" }
                    Label { text: qsTr("Call started") }
                    SettingText { key: "cmdCallStart" }
                    Label { text: qsTr("Call ended") }
                    SettingText { key: "cmdCallEnd" }
                }
            }
        }
    }

    FolderDialog {
        id: folderDialog
        onAccepted: recPath.text = decodeURIComponent(selectedFolder.toString().replace(/^file:\/\//, ""))
    }
    FileDialog {
        id: ringtoneDialog
        nameFilters: [qsTr("WAV files (*.wav)")]
        onAccepted: ringtone.text = decodeURIComponent(selectedFile.toString().replace(/^file:\/\//, ""))
    }
}
