import QtQuick

// Draws text with the sketch skin's handwritten glyphs (digits, *, #, +), picking
// one of three variants per position so repeated digits are not identical.
// Characters without a glyph fall back to the normal font.
Item {
    id: root
    property string text
    property real glyphHeight: 30
    property real maxWidth: 200
    property bool caret: false

    readonly property string glyphChars: "0123456789*#+"
    readonly property var names: ({ "*": "star", "#": "hash", "+": "plus" })
    // Glyph images are 40×56; neighbours overlap a little, like handwriting.
    readonly property real advance: 0.714 - 0.12
    // Shrink long numbers so they still fit the display.
    readonly property real size: Math.max(8, Math.min(glyphHeight, maxWidth / Math.max(1, text.length * advance + 0.5)))

    implicitWidth: row.width + (caret ? size * 0.3 : 0)
    implicitHeight: size
    width: implicitWidth
    height: implicitHeight

    Row {
        id: row
        spacing: -root.size * 0.12

        Repeater {
            model: root.text.split("")
            delegate: Item {
                id: cell
                required property string modelData
                required property int index
                readonly property bool drawn: root.glyphChars.indexOf(modelData) >= 0
                width: drawn ? root.size * 0.714 : letter.implicitWidth + root.size * 0.14
                height: root.size

                Image {
                    visible: cell.drawn
                    anchors.fill: parent
                    source: cell.drawn
                        ? "skins/sketch/char-" + (root.names[cell.modelData] || cell.modelData) + "-"
                          + ((cell.index * 7 + cell.modelData.charCodeAt(0)) % 3) + ".svg"
                        : ""
                    sourceSize: Qt.size(Math.max(1, width), Math.max(1, height))
                }
                Text {
                    id: letter
                    visible: !cell.drawn
                    anchors.centerIn: parent
                    text: cell.modelData
                    color: "#111111"
                    font.pixelSize: root.size * 0.62
                }
            }
        }
    }

    // A pencil-stroke caret after the last character.
    Rectangle {
        id: caretMark
        x: row.width + root.size * 0.08
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(2, root.size * 0.06)
        height: root.size * 0.72
        radius: width / 2
        rotation: 4
        color: "#111111"
        visible: root.caret && blink.on

        Timer {
            id: blink
            property bool on: true
            interval: 530
            repeat: true
            running: root.caret
            onRunningChanged: on = true
            onTriggered: on = !on
        }
    }
}
