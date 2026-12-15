import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "Util.js" as Util

// Speed-dial buttons ("shortcuts" in MicroSIP).
GridLayout {
    id: root
    required property var shortcuts
    required property var phone
    signal messageRequested(string number)
    columns: 2
    rowSpacing: 4
    columnSpacing: 4

    readonly property var activeCall: Util.parse(phone.callsJson, []).find(c => c.state === "connected")

    function run(s) {
        const kind = s.type || "call";
        const call = root.activeCall;
        switch (kind) {
        case "message":
            root.messageRequested(s.number);
            return;
        case "dtmf":
            phone.dtmf(s.number);
            return;
        case "transfer":
            if (call)
                phone.transfer(call.id, s.number);
            return;
        case "attendedTransfer":
            if (call)
                phone.attendedTransfer(call.id, s.number);
            return;
        case "conference":
            if (phone.call(s.number))
                confTimer.start();
            return;
        case "callOrBT":
            call ? phone.transfer(call.id, s.number) : phone.call(s.number);
            return;
        case "callOrAT":
            call ? phone.attendedTransfer(call.id, s.number) : phone.call(s.number);
            return;
        case "callOrConference":
            if (phone.call(s.number) && call)
                confTimer.start();
            return;
        default:
            phone.call(s.number);
        }
    }

    // Joins the conference once the new call connected.
    Timer {
        id: confTimer
        interval: 1000
        repeat: true
        property int tries: 0
        onTriggered: {
            const connected = Util.parse(root.phone.callsJson, []).filter(c => c.state === "connected" || c.state === "hold");
            if (connected.length >= 2) {
                root.phone.conference();
                stop();
            } else if (++tries > 60) {
                stop();
            }
        }
        onRunningChanged: if (running) tries = 0
    }

    Repeater {
        model: root.shortcuts
        delegate: Button {
            required property var modelData
            Layout.fillWidth: true
            text: modelData.label || modelData.number
            onClicked: root.run(modelData)
            ToolTip.visible: hovered
            ToolTip.text: modelData.number + (modelData.presenceState ? " — " + Util.presenceText(modelData.presenceState) : "")
            Rectangle {
                visible: modelData.presence && modelData.presenceState !== "unknown"
                width: 8
                height: 8
                radius: 4
                color: Util.presenceColor(modelData.presenceState)
                anchors.left: parent.left
                anchors.leftMargin: 6
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }
}
