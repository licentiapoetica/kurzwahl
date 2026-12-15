import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Controls.impl
import "Util.js" as Util

Pane {
    id: root
    required property var phone
    signal addContactRequested(string number, string name)
    signal messageRequested(string number)
    padding: 0

    readonly property var history: Util.parse(phone.historyJson, [])
    readonly property var filtered: history.filter(c => (filter.currentIndex === 0 || (filter.currentIndex === 1 && c.type === 2)) && Util.matches(c, search.text))

    function icon(type) {
        return type === 0 ? "call-outgoing" : type === 2 ? "call-missed" : "call-incoming";
    }

    function typeText(type) {
        switch (type) {
        case 0: return qsTr("Outgoing");
        case 1: return qsTr("Incoming");
        case 2: return qsTr("Missed");
        default: return qsTr("Answered elsewhere");
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.margins: 6
            TextField {
                id: search
                Layout.fillWidth: true
                placeholderText: qsTr("Search calls")
                selectByMouse: true
            }
            ComboBox {
                id: filter
                model: [qsTr("All"), qsTr("Missed")]
            }
            ToolButton {
                icon.name: "edit-clear-history"
                icon.source: "icons/clear.svg"
                enabled: root.history.length > 0
                onClicked: confirmClear.open()
                ToolTip.visible: hovered
                ToolTip.text: qsTr("Clear history")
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
                text: qsTr("No calls")
                opacity: 0.6
            }

            delegate: ItemDelegate {
                id: row
                required property var modelData
                width: ListView.view.width
                onDoubleClicked: root.phone.call(modelData.number)

                contentItem: RowLayout {
                    spacing: 8
                    AbstractButton {
                        icon.name: root.icon(row.modelData.type)
                        icon.color: row.modelData.type === 2 ? "#da4453" : details.color
                        icon.width: 22
                        icon.height: 22
                        display: AbstractButton.IconOnly
                        focusPolicy: Qt.NoFocus
                        contentItem: IconImage {
                            name: parent.icon.name
                            color: parent.icon.color
                            sourceSize: Qt.size(22, 22)
                        }
                        ToolTip.visible: hovered
                        ToolTip.text: root.typeText(row.modelData.type)
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Label {
                            text: row.modelData.name || row.modelData.number
                            // The delegate's own palette.text is the selection colour in some
                            // styles (white on a light theme): follow the plain label below.
                            color: row.modelData.type === 2 ? "#da4453" : details.color
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        Label {
                            id: details
                            text: {
                                let parts = [Util.when(row.modelData.time)];
                                if (row.modelData.duration > 0)
                                    parts.push(Util.duration(row.modelData.duration));
                                if (row.modelData.name)
                                    parts.push(row.modelData.number);
                                if (row.modelData.info)
                                    parts.push(row.modelData.info);
                                return parts.join(" · ");
                            }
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
                        ToolTip.text: qsTr("Call back")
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
                        text: qsTr("Add to contacts…")
                        icon.name: "contact-new"
                        visible: root.phone.lookupName(row.modelData.number) === ""
                        height: visible ? implicitHeight : 0
                        onTriggered: root.addContactRequested(row.modelData.number, row.modelData.name)
                    }
                    MenuItem {
                        text: qsTr("Delete")
                        icon.name: "edit-delete"
                        onTriggered: root.phone.deleteHistory(row.modelData.id)
                    }
                }
            }
        }
    }

    Dialog {
        id: confirmClear
        title: qsTr("Clear call history?")
        anchors.centerIn: Overlay.overlay
        modal: true
        standardButtons: Dialog.Yes | Dialog.No
        Label {
            text: qsTr("All %n call(s) will be removed.", "", root.history.length)
        }
        onAccepted: root.phone.clearHistory()
    }
}
