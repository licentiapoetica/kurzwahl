import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Small always-on-top popup for an incoming call (MicroSIP's RinginDlg).
ApplicationWindow {
    id: win
    required property var call
    required property var phone
    property bool showMessageButton: true
    signal messageRequested(string number)

    width: 300
    height: content.implicitHeight + 24
    flags: Qt.Window | Qt.WindowStaysOnTopHint | Qt.Dialog
    title: qsTr("Incoming call")
    visible: true
    Component.onCompleted: {
        x = Screen.virtualX + Screen.desktopAvailableWidth - width - 24;
        y = Screen.virtualY + Screen.desktopAvailableHeight - height - 24;
        requestActivate();
    }
    onClosing: phone.ignore(call.id)

    ColumnLayout {
        id: content
        anchors.fill: parent
        anchors.margins: 12
        spacing: 8

        RowLayout {
            spacing: 10
            Avatar {
                name: win.call.name || win.call.number
                implicitWidth: 44
                implicitHeight: 44
            }
            ColumnLayout {
                spacing: 0
                Layout.fillWidth: true
                Label {
                    text: win.call.name || win.call.number
                    font.bold: true
                    font.pointSize: Qt.application.font.pointSize * 1.2
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                Label {
                    text: win.call.name ? win.call.number : qsTr("Incoming call")
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                Label {
                    text: win.call.info
                    visible: text !== ""
                    opacity: 0.7
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                Label {
                    visible: win.call.autoAnswerIn !== null && win.call.autoAnswerIn !== undefined
                    text: qsTr("Answering automatically in %1 s").arg(win.call.autoAnswerIn)
                    opacity: 0.7
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Button {
                text: qsTr("Answer")
                icon.name: "call-start"
                Layout.fillWidth: true
                palette.button: "#27ae60"
                palette.buttonText: "white"
                onClicked: win.phone.answer(win.call.id)
            }
            Button {
                text: qsTr("Decline")
                icon.name: "call-stop"
                Layout.fillWidth: true
                palette.button: "#da4453"
                palette.buttonText: "white"
                onClicked: win.phone.decline(win.call.id)
            }
        }
        RowLayout {
            Layout.fillWidth: true
            Button {
                text: qsTr("Silence")
                flat: true
                icon.name: "audio-volume-muted"
                Layout.fillWidth: true
                onClicked: win.phone.ignore(win.call.id)
            }
            Button {
                text: qsTr("Message")
                flat: true
                icon.name: "dialog-messages"
                visible: win.showMessageButton
                Layout.fillWidth: true
                onClicked: {
                    win.messageRequested(win.call.number);
                    win.phone.decline(win.call.id);
                }
            }
        }
    }
}
