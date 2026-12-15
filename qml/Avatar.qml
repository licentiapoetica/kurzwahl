import QtQuick
import QtQuick.Controls
import "Util.js" as Util

// Initials badge with an optional presence dot.
Item {
    id: root
    property string name
    property string presence
    implicitWidth: 34
    implicitHeight: 34

    Rectangle {
        anchors.fill: parent
        radius: width / 2
        color: Qt.alpha(root.palette.highlight, 0.25)
        Label {
            anchors.centerIn: parent
            text: Util.initials(root.name)
            font.bold: true
        }
    }
    Rectangle {
        visible: root.presence !== "" && root.presence !== "unknown"
        width: 12
        height: 12
        radius: 6
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        color: Util.presenceColor(root.presence)
        border.color: root.palette.window
        border.width: 2
    }
}
