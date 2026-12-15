import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    id: root
    required property var phone
    property var contact: ({})
    property string oldNumber: ""

    function edit(c) {
        contact = Object.assign({}, c || {});
        oldNumber = (c && c.name !== undefined && c.presenceState !== undefined) ? c.number : "";
        name.text = contact.name || "";
        number.text = contact.number || "";
        email.text = contact.email || "";
        comment.text = contact.comment || "";
        presence.checked = !!contact.presence;
        starred.checked = !!contact.starred;
        open();
        name.forceActiveFocus();
    }

    title: oldNumber ? qsTr("Edit contact") : qsTr("New contact")
    modal: true
    anchors.centerIn: Overlay.overlay
    width: Math.min(parent.width - 24, 340)
    standardButtons: Dialog.Save | Dialog.Cancel
    Component.onCompleted: standardButton(Dialog.Save).enabled = Qt.binding(() => number.text.trim() !== "")

    onAccepted: {
        const c = Object.assign({}, contact);
        delete c.presenceState;
        delete c.presenceText;
        c.name = name.text.trim();
        c.number = number.text.trim();
        c.email = email.text.trim();
        c.comment = comment.text;
        c.presence = presence.checked;
        c.starred = starred.checked;
        phone.saveContact(JSON.stringify(c), oldNumber);
    }

    GridLayout {
        anchors.fill: parent
        columns: 2
        Label { text: qsTr("Name") }
        TextField { id: name; Layout.fillWidth: true; selectByMouse: true }
        Label { text: qsTr("Number") }
        TextField { id: number; Layout.fillWidth: true; selectByMouse: true; placeholderText: qsTr("100 or sip:user@host") }
        Label { text: qsTr("E-mail") }
        TextField { id: email; Layout.fillWidth: true; selectByMouse: true }
        Label { text: qsTr("Notes") }
        TextField { id: comment; Layout.fillWidth: true; selectByMouse: true }
        CheckBox {
            id: presence
            text: qsTr("Show presence (subscribe)")
            Layout.columnSpan: 2
        }
        CheckBox {
            id: starred
            text: qsTr("Favorite")
            Layout.columnSpan: 2
        }
    }
}
