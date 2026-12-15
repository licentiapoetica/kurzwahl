import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Inline, auto-hiding notification strip (used when no tray is available or the window is active).
Pane {
    id: root
    visible: false
    padding: 8

    function show(title, text) {
        titleLabel.text = title;
        textLabel.text = text;
        visible = true;
        hideTimer.restart();
    }

    background: Rectangle {
        color: Qt.alpha(root.palette.highlight, 0.18)
    }

    Timer {
        id: hideTimer
        interval: 6000
        onTriggered: root.visible = false
    }

    RowLayout {
        anchors.fill: parent
        spacing: 6
        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            Label {
                id: titleLabel
                font.bold: true
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
            Label {
                id: textLabel
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
        }
        ToolButton {
            icon.name: "window-close"
            onClicked: root.visible = false
        }
    }
}
