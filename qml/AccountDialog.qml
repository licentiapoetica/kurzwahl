import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "Util.js" as Util

// Port of MicroSIP's AccountDlg.
Dialog {
    id: root
    required property var phone
    property int index: 0
    property var acc: ({})

    function edit(i) {
        index = i;
        acc = Util.parse(phone.accountJson(i), {});
        label.text = acc.label || "";
        server.text = acc.server || "";
        proxy.text = acc.proxy || "";
        username.text = acc.username || "";
        domain.text = acc.domain || "";
        authId.text = acc.authID || "";
        password.text = acc.password || "";
        displayName.text = acc.displayName || "";
        voicemail.text = acc.voicemailNumber || "";
        dialingPrefix.text = acc.dialingPrefix || "";
        dialPlan.text = acc.dialPlan || "";
        hideCid.checked = !!acc.hideCid;
        transport.currentIndex = Math.max(0, ["udp", "tcp", "tls"].indexOf(acc.transport || "udp"));
        srtp.currentIndex = Math.max(0, ["", "optional", "mandatory", "dtls", "dtls-sdes"].indexOf(acc.srtp || ""));
        publicAddr.text = acc.publicAddr || "";
        registerRefresh.value = acc.registerRefresh || 300;
        keepAlive.value = acc.keepAlive !== undefined ? acc.keepAlive : 15;
        publish.checked = !!acc.publish;
        ice.checked = !!acc.ice;
        allowRewrite.checked = !!acc.allowRewrite;
        disableTimer.checked = !!acc.disableSessionTimer;
        port.value = acc.port || 0;
        open();
    }

    title: index > 0 ? qsTr("Edit account") : qsTr("Add account")
    modal: true
    anchors.centerIn: Overlay.overlay
    // A real top-level window, not limited by the small main window.
    popupType: Popup.Window
    width: 440
    height: 640
    standardButtons: Dialog.Save | Dialog.Cancel

    footer: DialogButtonBox {
        Button {
            text: qsTr("Delete")
            visible: root.index > 0
            DialogButtonBox.buttonRole: DialogButtonBox.DestructiveRole
            onClicked: {
                root.phone.deleteAccount(root.index);
                root.close();
            }
        }
        Button {
            text: qsTr("Save")
            enabled: username.text.trim() !== "" || domain.text.trim() !== ""
            DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
        }
        Button {
            text: qsTr("Cancel")
            DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
        }
    }

    onAccepted: {
        const a = {
            label: label.text.trim(),
            server: server.text.trim(),
            proxy: proxy.text.trim(),
            username: username.text.trim(),
            domain: domain.text.trim(),
            port: port.value,
            authID: authId.text.trim(),
            password: password.text,
            displayName: displayName.text.trim(),
            dialingPrefix: dialingPrefix.text.trim(),
            dialPlan: dialPlan.text.trim(),
            hideCid: hideCid.checked,
            voicemailNumber: voicemail.text.trim(),
            srtp: ["", "optional", "mandatory", "dtls", "dtls-sdes"][srtp.currentIndex],
            transport: ["udp", "tcp", "tls"][transport.currentIndex],
            publicAddr: publicAddr.text.trim(),
            registerRefresh: registerRefresh.value,
            keepAlive: keepAlive.value,
            publish: publish.checked,
            ice: ice.checked,
            allowRewrite: allowRewrite.checked,
            disableSessionTimer: disableTimer.checked
        };
        phone.saveAccount(index, JSON.stringify(a));
    }

    ScrollView {
        id: scroll
        anchors.fill: parent
        contentWidth: availableWidth

        GridLayout {
            width: scroll.availableWidth
            columns: 2
            columnSpacing: 8

            Label { text: qsTr("Account name") }
            TextField { id: label; Layout.fillWidth: true; placeholderText: qsTr("optional") }
            Label { text: qsTr("SIP server") }
            TextField { id: server; Layout.fillWidth: true; placeholderText: qsTr("sip.example.com (empty: no registration)") }
            Label { text: qsTr("SIP proxy") }
            TextField { id: proxy; Layout.fillWidth: true; placeholderText: qsTr("optional; several separated by spaces") }
            Label { text: qsTr("Port") }
            SpinBox { id: port; from: 0; to: 65535; editable: true; Layout.fillWidth: true }
            Label { text: qsTr("Username") }
            TextField { id: username; Layout.fillWidth: true }
            Label { text: qsTr("Domain") }
            TextField { id: domain; Layout.fillWidth: true; placeholderText: qsTr("empty: same as the SIP server") }
            Label { text: qsTr("Login") }
            TextField { id: authId; Layout.fillWidth: true; placeholderText: qsTr("if different from the username") }
            Label { text: qsTr("Password") }
            TextField { id: password; Layout.fillWidth: true; echoMode: TextInput.Password }
            Label { text: qsTr("Display name") }
            TextField { id: displayName; Layout.fillWidth: true }
            Label { text: qsTr("Voicemail number") }
            TextField { id: voicemail; Layout.fillWidth: true }
            Label { text: qsTr("Dialing prefix") }
            TextField { id: dialingPrefix; Layout.fillWidth: true }
            Label { text: qsTr("Dial plan") }
            TextField { id: dialPlan; Layout.fillWidth: true; placeholderText: "(<00:+>xx.|1xx)" }
            CheckBox { id: hideCid; text: qsTr("Hide caller ID"); Layout.columnSpan: 2 }

            Label {
                text: qsTr("Connection")
                font.bold: true
                Layout.columnSpan: 2
                Layout.topMargin: 8
            }
            Label { text: qsTr("Transport") }
            ComboBox { id: transport; model: ["UDP", "TCP", "TLS"]; Layout.fillWidth: true }
            Label { text: qsTr("Media encryption") }
            ComboBox {
                id: srtp
                model: [qsTr("Disabled"), qsTr("SRTP optional"), qsTr("SRTP mandatory"), "DTLS-SRTP", "DTLS-SRTP + SDES"]
                Layout.fillWidth: true
            }
            Label { text: qsTr("Public address") }
            TextField { id: publicAddr; Layout.fillWidth: true; placeholderText: qsTr("auto") }
            Label { text: qsTr("Register refresh (s)") }
            SpinBox { id: registerRefresh; from: 30; to: 86400; editable: true; Layout.fillWidth: true }
            Label { text: qsTr("Keep alive (s)") }
            SpinBox { id: keepAlive; from: 0; to: 3600; editable: true; Layout.fillWidth: true }
            CheckBox { id: publish; text: qsTr("Publish presence"); Layout.columnSpan: 2 }
            CheckBox { id: ice; text: qsTr("ICE"); Layout.columnSpan: 2 }
            CheckBox { id: allowRewrite; text: qsTr("Allow IP rewrite (NAT)"); Layout.columnSpan: 2 }
            CheckBox { id: disableTimer; text: qsTr("Disable session timers"); Layout.columnSpan: 2 }
        }
    }
}
