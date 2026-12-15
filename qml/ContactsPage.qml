import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "Util.js" as Util

Pane {
    id: root
    required property var phone
    required property var calls
    signal editRequested(var contact)
    signal transferRequested(int callId, string number)
    signal messageRequested(string number)
    padding: 0

    readonly property var contacts: Util.parse(phone.contactsJson, [])
    readonly property var filtered: contacts.filter(c => Util.matches(c, search.text))
    readonly property var activeCall: calls.find(c => c.state === "connected")

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.margins: 6
            TextField {
                id: search
                Layout.fillWidth: true
                placeholderText: qsTr("Search contacts")
                selectByMouse: true
                Keys.onReturnPressed: if (root.filtered.length === 1) root.phone.call(root.filtered[0].number)
            }
            ToolButton {
                icon.name: "contact-new"
                onClicked: root.editRequested({})
                ToolTip.visible: hovered
                ToolTip.text: qsTr("New contact")
            }
        }

        ListView {
            id: list
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: root.filtered
            ScrollBar.vertical: ScrollBar {}

            Label {
                anchors.centerIn: parent
                visible: list.count === 0
                text: root.contacts.length ? qsTr("No matches") : qsTr("No contacts yet")
                opacity: 0.6
            }

            delegate: ItemDelegate {
                id: row
                required property var modelData
                width: ListView.view.width
                onDoubleClicked: root.phone.call(modelData.number)
                onClicked: ListView.view.currentIndex = index
                required property int index
                highlighted: ListView.isCurrentItem

                contentItem: RowLayout {
                    spacing: 8
                    Avatar {
                        name: row.modelData.name || row.modelData.number
                        presence: row.modelData.presenceState || ""
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Label {
                            text: (row.modelData.starred ? "★ " : "") + (row.modelData.name || row.modelData.number)
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        Label {
                            text: row.modelData.number + (row.modelData.presenceState ? " · " + (row.modelData.presenceText || Util.presenceText(row.modelData.presenceState)) : "")
                            opacity: 0.7
                            font.pointSize: Qt.application.font.pointSize * 0.9
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                    ToolButton {
                        icon.name: "call-start"
                        onClicked: root.phone.call(row.modelData.number)
                        ToolTip.visible: hovered
                        ToolTip.text: qsTr("Call")
                    }
                    ToolButton {
                        icon.name: "overflow-menu"
                        icon.source: "icons/more.svg"
                        onClicked: menu.popup()
                    }
                }

                Menu {
                    id: menu
                    MenuItem {
                        text: qsTr("Call")
                        icon.name: "call-start"
                        onTriggered: root.phone.call(row.modelData.number)
                    }
                    MenuItem {
                        text: qsTr("Send message")
                        icon.name: "dialog-messages"
                        visible: root.phone.messagingEnabled
                        height: visible ? implicitHeight : 0
                        onTriggered: root.messageRequested(row.modelData.number)
                    }
                    MenuItem {
                        text: qsTr("Transfer current call here")
                        icon.name: "mail-forward"
                        visible: !!root.activeCall
                        height: visible ? implicitHeight : 0
                        onTriggered: root.transferRequested(root.activeCall.id, row.modelData.number)
                    }
                    MenuItem {
                        text: qsTr("Pick up call")
                        visible: row.modelData.presenceState === "ringing"
                        height: visible ? implicitHeight : 0
                        onTriggered: root.phone.pickup(row.modelData.number)
                    }
                    MenuSeparator {}
                    MenuItem {
                        text: row.modelData.starred ? qsTr("Remove from favorites") : qsTr("Add to favorites")
                        icon.name: "starred"
                        onTriggered: root.phone.toggleStar(row.modelData.number)
                    }
                    MenuItem {
                        text: qsTr("Edit…")
                        icon.name: "document-edit"
                        enabled: !row.modelData.directory
                        onTriggered: root.editRequested(row.modelData)
                    }
                    MenuItem {
                        text: qsTr("Copy number")
                        icon.name: "edit-copy"
                        onTriggered: {
                            clipboardHelper.text = row.modelData.number;
                            clipboardHelper.selectAll();
                            clipboardHelper.copy();
                        }
                    }
                    MenuItem {
                        text: qsTr("Delete")
                        icon.name: "edit-delete"
                        enabled: !row.modelData.directory
                        onTriggered: root.phone.deleteContact(row.modelData.number)
                    }
                }
            }
        }
    }

    TextEdit {
        id: clipboardHelper
        visible: false
    }
}
