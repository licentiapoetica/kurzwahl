import QtQuick
import QtQuick.Controls

Dialog {
    id: root
    property string version
    title: qsTr("About Kurzwahl")
    modal: true
    anchors.centerIn: Overlay.overlay
    width: Math.min(parent.width - 24, 340)
    standardButtons: Dialog.Close
    contentHeight: content.height

    // A plain Column with full-width labels: each label's height is its wrapped
    // height, so the dialog is exactly as tall as its text.
    Column {
        id: content
        width: root.availableWidth
        spacing: 8

        Image {
            anchors.horizontalCenter: parent.horizontalCenter
            source: "icons/kurzwahl.svg"
            sourceSize: Qt.size(64, 64)
        }
        Label {
            width: parent.width
            text: "Kurzwahl " + root.version
            font.bold: true
            font.pointSize: Qt.application.font.pointSize * 1.3
            horizontalAlignment: Text.AlignHCenter
        }
        Label {
            width: parent.width
            text: qsTr("A lightweight SIP softphone for Linux.")
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
        }
        Label {
            width: parent.width
            text: qsTr("by %1").arg("Kibi Kelburton")
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
        }
        Label {
            readonly property string url: "https://github.com/licentiapoetica/kurzwahl"
            width: parent.width
            text: "<a href=\"" + url + "\">github.com/licentiapoetica/kurzwahl</a>"
            textFormat: Text.StyledText
            linkColor: palette.link
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
            onLinkActivated: link => Qt.openUrlExternally(link)
            HoverHandler {
                cursorShape: Qt.PointingHandCursor
            }
        }
        Label {
            width: parent.width
            text: qsTr("A Rust and Qt 6 port of MicroSIP 3.23.7 (© 2011–2026 MicroSIP, www.microsip.org). SIP and media by PJSIP.")
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
            opacity: 0.8
        }
        Label {
            width: parent.width
            text: qsTr("Licensed under the GNU General Public License, version 2 or later.")
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
            opacity: 0.8
        }
    }
}
