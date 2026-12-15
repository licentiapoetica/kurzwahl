import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "Util.js" as Util

Dialog {
    id: root
    required property var phone
    required property var calls
    property int callId: -1
    property bool attended: false

    function ask(id, isAttended) {
        callId = id;
        attended = isAttended;
        target.text = "";
        open();
        target.forceActiveFocus();
    }

    title: attended ? qsTr("Attended transfer") : qsTr("Transfer call")
    modal: true
    anchors.centerIn: Overlay.overlay
    width: Math.min(parent.width - 24, 320)
    standardButtons: Dialog.Ok | Dialog.Cancel

    readonly property var contacts: Util.parse(phone.contactsJson, []).filter(c => Util.matches(c, target.text)).slice(0, 30)
    readonly property var otherCalls: calls.filter(c => c.id !== callId && (c.state === "connected" || c.state === "hold"))

    onAccepted: {
        const n = target.text.trim();
        if (!n)
            return;
        if (attended)
            phone.attendedTransfer(callId, n);
        else
            phone.transfer(callId, n);
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 6
        Label {
            text: root.attended ? qsTr("The call is put on hold while you talk to the new party. Then press “Connect”.")
                                : qsTr("Transfer the call to:")
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        TextField {
            id: target
            Layout.fillWidth: true
            placeholderText: qsTr("Number or name")
            selectByMouse: true
            Keys.onReturnPressed: root.accept()
        }
        Label {
            visible: root.otherCalls.length > 0 && !root.attended
            text: qsTr("Or connect with another call:")
            Layout.fillWidth: true
        }
        Repeater {
            model: root.attended ? [] : root.otherCalls
            delegate: Button {
                required property var modelData
                Layout.fillWidth: true
                flat: true
                text: modelData.name || modelData.number
                icon.name: "system-users"
                onClicked: {
                    // Attended transfer between two existing calls.
                    root.phone.completeTransferBetween(root.callId, modelData.id);
                    root.close();
                }
            }
        }
        ListView {
            Layout.fillWidth: true
            Layout.preferredHeight: 160
            clip: true
            model: root.contacts
            delegate: ItemDelegate {
                required property var modelData
                width: ListView.view.width
                text: (modelData.name || modelData.number) + (modelData.name ? " — " + modelData.number : "")
                onClicked: target.text = modelData.number
                onDoubleClicked: {
                    target.text = modelData.number;
                    root.accept();
                }
            }
        }
    }
}
