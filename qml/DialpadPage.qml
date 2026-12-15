import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "Util.js" as Util

Pane {
    id: root
    required property var phone
    property alias number: field.text
    signal messageRequested(string number)

    readonly property var calls: Util.parse(phone.callsJson, [])
    readonly property bool inCall: calls.some(c => c.state === "connected")
    readonly property var shortcuts: Util.parse(phone.shortcutsJson, [])
    readonly property var suggestions: {
        const t = field.text.trim().toLowerCase();
        if (t.length < 2 || root.inCall)
            return [];
        const seen = {};
        const out = [];
        const add = (name, number) => {
            if (!number || seen[number] || out.length >= 8)
                return;
            if ((name || "").toLowerCase().indexOf(t) >= 0 || number.toLowerCase().indexOf(t) >= 0) {
                seen[number] = true;
                out.push({ name: name, number: number });
            }
        };
        Util.parse(phone.contactsJson, []).forEach(c => add(c.name, c.number));
        Util.parse(phone.historyJson, []).forEach(c => add(c.name, c.number));
        return out.filter(s => s.number !== field.text.trim());
    }

    function press(key) {
        if (root.inCall) {
            phone.dtmf(key);
            dtmfLabel.text = (dtmfLabel.text + key).slice(-24);
        } else {
            phone.dtmf(key); // local key tone
            field.insert(field.cursorPosition, key);
        }
        field.forceActiveFocus();
    }

    function callNow() {
        const n = field.text.trim();
        if (!n) {
            if (phone.lastNumber)
                field.text = phone.lastNumber;
            return;
        }
        if (phone.call(n))
            field.clear();
    }

    Connections {
        target: root.phone
        function onHasCallsChanged() {
            if (!root.phone.hasCalls)
                dtmfLabel.text = "";
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 8

        ShortcutsGrid {
            visible: root.phone.shortcutsEnabled && !root.phone.shortcutsBottom && root.shortcuts.length > 0
            Layout.fillWidth: true
            shortcuts: root.shortcuts
            phone: root.phone
            onMessageRequested: n => root.messageRequested(n)
        }

        TextField {
            id: field
            Layout.fillWidth: true
            placeholderText: root.inCall ? qsTr("Keypad sends DTMF") : qsTr("Number or SIP address")
            font.pointSize: Qt.application.font.pointSize * 1.4
            horizontalAlignment: Text.AlignHCenter
            inputMethodHints: Qt.ImhDialableCharactersOnly
            selectByMouse: true
            Keys.onReturnPressed: root.callNow()
            Keys.onEnterPressed: root.callNow()
            Keys.onDownPressed: if (suggestionsPopup.visible) suggestionList.forceActiveFocus()
            onTextEdited: suggestionsPopup.visible = root.suggestions.length > 0 && activeFocus

            Popup {
                id: suggestionsPopup
                y: field.height
                width: field.width
                padding: 0
                height: Math.min(suggestionList.contentHeight, 240)
                ListView {
                    id: suggestionList
                    anchors.fill: parent
                    clip: true
                    model: root.suggestions
                    delegate: ItemDelegate {
                        required property var modelData
                        width: ListView.view.width
                        text: modelData.name ? modelData.name + " — " + modelData.number : modelData.number
                        onClicked: {
                            field.text = modelData.number;
                            suggestionsPopup.close();
                            field.forceActiveFocus();
                        }
                        Keys.onReturnPressed: clicked()
                    }
                }
            }
        }

        Label {
            id: dtmfLabel
            visible: text !== ""
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            opacity: 0.8
        }

        FontMetrics {
            id: textMetrics
        }

        GridLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            columns: 3
            rowSpacing: 6
            columnSpacing: 6
            Repeater {
                model: [["1", ""], ["2", "ABC"], ["3", "DEF"], ["4", "GHI"], ["5", "JKL"], ["6", "MNO"], ["7", "PQRS"], ["8", "TUV"], ["9", "WXYZ"], ["*", ""], ["0", "+"], ["#", ""]]
                delegate: Button {
                    id: key
                    required property var modelData
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.minimumHeight: 38
                    Layout.preferredHeight: 52
                    // Grow the digits with the key, within sensible limits.
                    readonly property real digitSize: Math.max(textMetrics.height * 1.3,
                        Math.min(height * 0.42, width * 0.3, textMetrics.height * 3.2))
                    contentItem: Item {
                        Column {
                            anchors.centerIn: parent
                            spacing: -key.digitSize * 0.08
                            Label {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: key.modelData[0]
                                font.pixelSize: key.digitSize
                                font.weight: Font.Light
                            }
                            Label {
                                anchors.horizontalCenter: parent.horizontalCenter
                                // A blank line on 1, * and # keeps every digit at the same height.
                                text: key.modelData[1] || " "
                                readonly property real size: Math.max(textMetrics.height * 0.6, key.digitSize * 0.3)
                                font.pixelSize: size
                                font.letterSpacing: size * 0.12
                                opacity: 0.6
                            }
                        }
                    }
                    onClicked: root.press(modelData[0])
                    onPressAndHold: if (modelData[0] === "0" && !root.inCall) field.insert(field.cursorPosition, "+")
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            ToolButton {
                icon.name: "dialog-messages"
                visible: root.phone.messagingEnabled
                enabled: field.text.trim() !== ""
                onClicked: root.messageRequested(field.text.trim())
                ToolTip.visible: hovered
                ToolTip.text: qsTr("Send message")
            }
            Button {
                Layout.fillWidth: true
                Layout.preferredHeight: 44
                icon.name: "call-start"
                text: field.text.trim() === "" && root.phone.lastNumber ? qsTr("Redial") : qsTr("Call")
                palette.button: "#27ae60"
                palette.buttonText: "white"
                onClicked: root.callNow()
            }
            ToolButton {
                icon.name: "edit-clear"
                enabled: field.text !== ""
                onClicked: field.remove(field.cursorPosition - 1, field.cursorPosition)
                onPressAndHold: field.clear()
                ToolTip.visible: hovered
                ToolTip.text: qsTr("Delete (hold to clear)")
                autoRepeat: true
            }
        }

        RowLayout {
            Layout.fillWidth: true
            visible: root.phone.hasVoicemail
            Button {
                Layout.fillWidth: true
                flat: true
                icon.name: "mail-message-new"
                text: root.phone.voicemailCount > 0 ? qsTr("Voicemail (%1 new)").arg(root.phone.voicemailCount)
                                                    : root.phone.voicemailWaiting ? qsTr("Voicemail (new)") : qsTr("Voicemail")
                font.bold: root.phone.voicemailWaiting
                onClicked: root.phone.callVoicemail()
            }
        }

        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: 2
            rowSpacing: 0
            ToolButton {
                icon.name: root.phone.speakerMuted ? "audio-volume-muted" : "audio-volume-high"
                checkable: true
                checked: root.phone.speakerMuted
                onClicked: root.phone.toggleMute("output")
                ToolTip.visible: hovered
                ToolTip.text: qsTr("Speaker")
            }
            Slider {
                Layout.fillWidth: true
                from: 0
                to: 100
                value: root.phone.speakerVolume
                onMoved: root.phone.setVolume("output", value)
            }
            ToolButton {
                icon.name: root.phone.micMuted ? "microphone-sensitivity-muted" : "microphone-sensitivity-high"
                checkable: true
                checked: root.phone.micMuted
                onClicked: root.phone.toggleMute("input")
                ToolTip.visible: hovered
                ToolTip.text: qsTr("Microphone")
            }
            Slider {
                Layout.fillWidth: true
                from: 0
                to: 100
                value: root.phone.micVolume
                onMoved: root.phone.setVolume("input", value)
            }
        }

        ShortcutsGrid {
            visible: root.phone.shortcutsEnabled && root.phone.shortcutsBottom && root.shortcuts.length > 0
            Layout.fillWidth: true
            shortcuts: root.shortcuts
            phone: root.phone
            onMessageRequested: n => root.messageRequested(n)
        }
    }
}
