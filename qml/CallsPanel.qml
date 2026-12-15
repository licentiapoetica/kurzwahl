import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "Util.js" as Util

// Active calls with their controls (MicroSIP shows these in the Messages window).
Pane {
    id: root
    required property var calls
    required property var phone
    signal transferRequested(int callId, bool attended)
    signal keypadRequested
    padding: 6

    background: Rectangle {
        color: Qt.alpha(root.palette.highlight, 0.08)
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 6

        ListView {
            id: list
            Layout.fillWidth: true
            Layout.preferredHeight: contentHeight
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: root.calls
            boundsBehavior: Flickable.StopAtBounds
            delegate: Frame {
                id: card
                required property var modelData
                readonly property var c: modelData
                width: ListView.view.width
                padding: 8

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 4

                    RowLayout {
                        Layout.fillWidth: true
                        Avatar {
                            name: card.c.name || card.c.number
                        }
                        ColumnLayout {
                            spacing: 0
                            Layout.fillWidth: true
                            Label {
                                text: card.c.name || card.c.number
                                font.bold: true
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Label {
                                text: card.c.name ? card.c.number : ""
                                visible: text !== ""
                                opacity: 0.75
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Label {
                                text: {
                                    let parts = [];
                                    if (card.c.state === "connected" || card.c.state === "hold" || card.c.state === "remotehold")
                                        parts.push(Util.duration(card.c.duration));
                                    if (card.c.state === "hold")
                                        parts.push(qsTr("On hold"));
                                    else if (card.c.state === "remotehold")
                                        parts.push(qsTr("Held by remote"));
                                    else if (card.c.state !== "connected")
                                        parts.push(card.c.stateText);
                                    if (card.c.conference)
                                        parts.push(qsTr("Conference"));
                                    if (card.c.consult)
                                        parts.push(qsTr("Consultation"));
                                    if (card.c.info)
                                        parts.push(card.c.info);
                                    return parts.join(" · ");
                                }
                                font.pointSize: Qt.application.font.pointSize * 0.9
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                        Label {
                            text: "🔒"
                            visible: card.c.secure
                            ToolTip.visible: secureArea.containsMouse
                            ToolTip.text: qsTr("Media is encrypted (SRTP)")
                            MouseArea {
                                id: secureArea
                                anchors.fill: parent
                                hoverEnabled: true
                            }
                        }
                        Label {
                            text: card.c.recording ? "●" : ""
                            color: "#da4453"
                            visible: card.c.recording
                        }
                    }

                    // Ringing: answer / decline right here as well.
                    RowLayout {
                        visible: card.c.ringing
                        Layout.fillWidth: true
                        Button {
                            text: qsTr("Answer")
                            icon.name: "call-start"
                            highlighted: true
                            Layout.fillWidth: true
                            onClicked: root.phone.answer(card.c.id)
                        }
                        Button {
                            text: qsTr("Decline")
                            icon.name: "call-stop"
                            Layout.fillWidth: true
                            onClicked: root.phone.decline(card.c.id)
                        }
                    }

                    Flow {
                        visible: !card.c.ringing
                        Layout.fillWidth: true
                        spacing: 2
                        readonly property bool up: card.c.state === "connected" || card.c.state === "hold" || card.c.state === "remotehold"

                        ToolButton {
                            icon.name: card.c.hold ? "media-playback-start" : "media-playback-pause"
                            enabled: parent.up
                            checkable: true
                            checked: card.c.hold
                            onClicked: root.phone.toggleHold(card.c.id)
                            ToolTip.visible: hovered
                            ToolTip.text: card.c.hold ? qsTr("Resume") : qsTr("Hold")
                        }
                        ToolButton {
                            icon.name: root.phone.micMuted ? "microphone-sensitivity-muted" : "microphone-sensitivity-high"
                            checkable: true
                            checked: root.phone.micMuted
                            onClicked: root.phone.toggleMute("input")
                            ToolTip.visible: hovered
                            ToolTip.text: root.phone.micMuted ? qsTr("Unmute microphone") : qsTr("Mute microphone")
                        }
                        ToolButton {
                            icon.name: "input-dialpad"
                            icon.source: "icons/dialpad.svg"
                            enabled: parent.up
                            onClicked: root.keypadRequested()
                            ToolTip.visible: hovered
                            ToolTip.text: qsTr("Keypad (DTMF)")
                        }
                        ToolButton {
                            icon.name: "mail-forward"
                            enabled: parent.up
                            onClicked: root.transferRequested(card.c.id, false)
                            ToolTip.visible: hovered
                            ToolTip.text: qsTr("Transfer")
                        }
                        ToolButton {
                            icon.name: "system-users"
                            visible: root.phone.attendedTransferButton
                            enabled: parent.up && !card.c.consult
                            onClicked: root.transferRequested(card.c.id, true)
                            ToolTip.visible: hovered
                            ToolTip.text: qsTr("Attended transfer")
                        }
                        ToolButton {
                            text: qsTr("Connect")
                            icon.name: "go-next"
                            visible: card.c.consult
                            enabled: card.c.state === "connected" || card.c.state === "ringing"
                            onClicked: root.phone.completeTransfer(card.c.id)
                            ToolTip.visible: hovered
                            ToolTip.text: qsTr("Complete the transfer")
                        }
                        ToolButton {
                            icon.name: "media-record"
                            visible: root.phone.recordingButton
                            enabled: parent.up
                            checkable: true
                            checked: card.c.recording
                            onClicked: root.phone.toggleRecord(card.c.id)
                            ToolTip.visible: hovered
                            ToolTip.text: card.c.recording ? qsTr("Stop recording") : qsTr("Record")
                        }
                        Item {
                            width: 8
                            height: 1
                        }
                        Button {
                            icon.name: "call-stop"
                            text: qsTr("Hang up")
                            onClicked: root.phone.hangup(card.c.id)
                            palette.button: "#da4453"
                            palette.buttonText: "white"
                        }
                    }
                }
            }
        }

        RowLayout {
            visible: root.calls.length > 1
            Layout.fillWidth: true
            Button {
                text: qsTr("Conference")
                icon.name: "system-users"
                visible: root.phone.conferenceButton
                Layout.fillWidth: true
                onClicked: root.phone.conference()
            }
            Button {
                text: qsTr("Hang up all")
                icon.name: "call-stop"
                Layout.fillWidth: true
                onClicked: root.phone.hangupAll()
            }
        }
    }
}
