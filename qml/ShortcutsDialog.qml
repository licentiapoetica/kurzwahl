import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "Util.js" as Util

// Speed-dial editor (MicroSIP's ShortcutsDlg).
Dialog {
    id: root
    required property var phone
    title: qsTr("Speed dial")
    modal: true
    anchors.centerIn: Overlay.overlay
    // A real top-level window, not limited by the small main window.
    popupType: Popup.Window
    width: 480
    height: 520
    standardButtons: Dialog.Save | Dialog.Cancel

    readonly property var kinds: ["call", "message", "dtmf", "transfer", "attendedTransfer", "conference", "callOrBT", "callOrAT", "callOrConference"]
    readonly property var kindLabels: [qsTr("Call"), qsTr("Message"), qsTr("DTMF"), qsTr("Blind transfer"), qsTr("Attended transfer"), qsTr("Conference"), qsTr("Call or transfer"), qsTr("Call or attended transfer"), qsTr("Call or conference")]

    ListModel {
        id: items
    }

    onAboutToShow: {
        items.clear();
        Util.parse(phone.shortcutsJson, []).forEach(s => items.append({ label: s.label, number: s.number, kind: s.type || "call", presence: !!s.presence }));
        enabledBox.checked = phone.shortcutsEnabled;
        bottomBox.checked = phone.shortcutsBottom;
    }

    onAccepted: {
        const list = [];
        for (let i = 0; i < items.count; ++i) {
            const it = items.get(i);
            if (it.label.trim() || it.number.trim())
                list.push({ label: it.label.trim(), number: it.number.trim(), type: it.kind, presence: it.presence, number2: "", label2: "" });
        }
        phone.saveShortcuts(JSON.stringify(list), enabledBox.checked, bottomBox.checked);
    }

    ColumnLayout {
        anchors.fill: parent
        CheckBox {
            id: enabledBox
            text: qsTr("Show speed dial buttons")
        }
        CheckBox {
            id: bottomBox
            text: qsTr("Below the keypad")
            enabled: enabledBox.checked
        }
        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: items
            spacing: 4
            delegate: RowLayout {
                id: row
                required property int index
                required property string label
                required property string number
                required property string kind
                required property bool presence
                width: ListView.view.width
                TextField {
                    Layout.preferredWidth: 90
                    text: row.label
                    placeholderText: qsTr("Label")
                    onTextEdited: items.setProperty(row.index, "label", text)
                }
                TextField {
                    Layout.fillWidth: true
                    text: row.number
                    placeholderText: qsTr("Number")
                    onTextEdited: items.setProperty(row.index, "number", text)
                }
                ComboBox {
                    Layout.preferredWidth: 110
                    model: root.kindLabels
                    currentIndex: Math.max(0, root.kinds.indexOf(row.kind))
                    onActivated: i => items.setProperty(row.index, "kind", root.kinds[i])
                }
                CheckBox {
                    checked: row.presence
                    onToggled: items.setProperty(row.index, "presence", checked)
                    ToolTip.visible: hovered
                    ToolTip.text: qsTr("Show presence")
                }
                ToolButton {
                    icon.name: "edit-delete"
                    onClicked: items.remove(row.index)
                }
            }
        }
        Button {
            text: qsTr("Add")
            icon.name: "list-add"
            onClicked: items.append({ label: "", number: "", kind: "call", presence: false })
        }
    }
}
