import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    id: root
    property string version
    title: qsTr("About Kurzwahl")
    modal: true
    anchors.centerIn: Overlay.overlay
    width: Math.min(parent.width - 24, 340)
    standardButtons: Dialog.Close

    ColumnLayout {
        anchors.fill: parent
        spacing: 8
        Image {
            source: "icons/kurzwahl.svg"
            sourceSize: Qt.size(64, 64)
            Layout.alignment: Qt.AlignHCenter
        }
        Label {
            text: "Kurzwahl " + root.version
            font.bold: true
            font.pointSize: Qt.application.font.pointSize * 1.3
            Layout.alignment: Qt.AlignHCenter
        }
        Label {
            text: qsTr("A lightweight SIP softphone for Linux.")
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
            Layout.fillWidth: true
        }
        Label {
            text: qsTr("A Rust and Qt 6 port of MicroSIP 3.23.7 (© 2011–2026 MicroSIP, www.microsip.org). SIP and media by PJSIP.")
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
            opacity: 0.8
            Layout.fillWidth: true
        }
        Label {
            text: qsTr("Licensed under the GNU General Public License, version 2 or later.")
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
            opacity: 0.8
            Layout.fillWidth: true
        }
    }
}
