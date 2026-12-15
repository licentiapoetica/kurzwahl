import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "Util.js" as Util

// SIP MESSAGE chats (MicroSIP's Messages window).
Pane {
    id: root
    required property var phone
    padding: 0

    property string current: ""
    readonly property var conversations: Util.parse(phone.messagesJson, [])
    readonly property var conversation: conversations.find(c => c.number === current)

    function select(number) {
        current = number;
        phone.markRead(number);
        input.forceActiveFocus();
    }

    onConversationChanged: if (conversation && conversation.unread > 0 && root.visible) phone.markRead(current)

    StackLayout {
        anchors.fill: parent
        currentIndex: root.conversation ? 1 : 0

        // Conversation list
        ColumnLayout {
            spacing: 0
            RowLayout {
                Layout.fillWidth: true
                Layout.margins: 6
                TextField {
                    id: newNumber
                    Layout.fillWidth: true
                    placeholderText: qsTr("Start a chat with…")
                    selectByMouse: true
                    Keys.onReturnPressed: startButton.clicked()
                }
                ToolButton {
                    id: startButton
                    icon.name: "mail-message-new"
                    enabled: newNumber.text.trim() !== ""
                    onClicked: {
                        root.phone.openConversation(newNumber.text.trim());
                        newNumber.clear();
                    }
                }
            }
            ListView {
                id: convList
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                model: root.conversations
                Label {
                    anchors.centerIn: parent
                    visible: convList.count === 0
                    text: qsTr("No conversations")
                    opacity: 0.6
                }
                delegate: ItemDelegate {
                    id: conv
                    required property var modelData
                    width: ListView.view.width
                    onClicked: root.select(modelData.number)
                    contentItem: RowLayout {
                        spacing: 8
                        Avatar {
                            name: conv.modelData.name || conv.modelData.number
                        }
                        ColumnLayout {
                            spacing: 0
                            Layout.fillWidth: true
                            Label {
                                text: conv.modelData.name || conv.modelData.number
                                font.bold: conv.modelData.unread > 0
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Label {
                                readonly property var last: conv.modelData.messages.length ? conv.modelData.messages[conv.modelData.messages.length - 1] : null
                                text: last ? (last.incoming ? "" : qsTr("You: ")) + last.text : ""
                                opacity: 0.7
                                elide: Text.ElideRight
                                maximumLineCount: 1
                                Layout.fillWidth: true
                            }
                        }
                        Label {
                            visible: conv.modelData.unread > 0
                            text: conv.modelData.unread
                            font.bold: true
                            color: root.palette.highlight
                        }
                    }
                }
            }
        }

        // Chat view
        ColumnLayout {
            spacing: 0
            ToolBar {
                Layout.fillWidth: true
                RowLayout {
                    anchors.fill: parent
                    ToolButton {
                        icon.name: "go-previous"
                        onClicked: root.current = ""
                    }
                    Label {
                        text: root.conversation ? (root.conversation.name || root.conversation.number) : ""
                        font.bold: true
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                    ToolButton {
                        icon.name: "call-start"
                        onClicked: root.phone.call(root.current)
                        ToolTip.visible: hovered
                        ToolTip.text: qsTr("Call")
                    }
                    ToolButton {
                        icon.name: "window-close"
                        onClicked: {
                            const n = root.current;
                            root.current = "";
                            root.phone.closeConversation(n);
                        }
                        ToolTip.visible: hovered
                        ToolTip.text: qsTr("Close conversation")
                    }
                }
            }
            ListView {
                id: chat
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 6
                topMargin: 6
                bottomMargin: 6
                model: root.conversation ? root.conversation.messages : []
                onCountChanged: Qt.callLater(positionViewAtEnd)
                ScrollBar.vertical: ScrollBar {}
                delegate: Item {
                    id: msg
                    required property var modelData
                    width: ListView.view.width
                    height: bubble.height
                    Rectangle {
                        id: bubble
                        anchors.right: msg.modelData.incoming ? undefined : parent.right
                        anchors.left: msg.modelData.incoming ? parent.left : undefined
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        width: Math.min(msgText.implicitWidth, msg.width * 0.78) + 16
                        height: msgCol.implicitHeight + 12
                        radius: 8
                        color: msg.modelData.incoming ? root.palette.alternateBase : Qt.alpha(root.palette.highlight, 0.3)
                        Column {
                            id: msgCol
                            x: 8
                            y: 6
                            width: parent.width - 16
                            Label {
                                id: msgText
                                width: parent.width
                                text: msg.modelData.text
                                wrapMode: Text.Wrap
                                textFormat: Text.PlainText
                            }
                            Label {
                                text: Util.when(msg.modelData.time) + (msg.modelData.status === "sending" ? " · " + qsTr("sending…") : msg.modelData.status ? " · " + msg.modelData.status : "")
                                font.pointSize: Qt.application.font.pointSize * 0.75
                                opacity: 0.65
                                color: msg.modelData.status && msg.modelData.status !== "sending" ? "#da4453" : root.palette.text
                            }
                        }
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.margins: 6
                ScrollView {
                    Layout.fillWidth: true
                    Layout.maximumHeight: 100
                    TextArea {
                        id: input
                        placeholderText: qsTr("Message")
                        wrapMode: TextEdit.Wrap
                        Keys.onReturnPressed: event => {
                            if (event.modifiers & Qt.ShiftModifier) {
                                event.accepted = false;
                            } else {
                                sendButton.clicked();
                            }
                        }
                    }
                }
                ToolButton {
                    id: sendButton
                    icon.name: "document-send"
                    enabled: input.text.trim() !== ""
                    onClicked: {
                        root.phone.sendMessage(root.current, input.text);
                        input.clear();
                    }
                    ToolTip.visible: hovered
                    ToolTip.text: qsTr("Send")
                }
            }
        }
    }
}
