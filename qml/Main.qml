import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import QtCore
import Qt.labs.platform as Platform
import Kurzwahl
import "Util.js" as Util

ApplicationWindow {
    id: win
    width: 340
    height: 620
    minimumWidth: 300
    minimumHeight: 460
    title: phone.accountTitle && phone.accountTitle !== "Kurzwahl" ? "Kurzwahl – " + phone.accountTitle : "Kurzwahl"
    flags: phone.alwaysOnTop ? (Qt.Window | Qt.WindowStaysOnTopHint) : Qt.Window

    property var calls: Util.parse(phone.callsJson, [])
    property var accounts: Util.parse(phone.accountsJson, [])
    property var settings: Util.parse(phone.settingsJson, {})
    readonly property bool trayAvailable: tray.available

    Phone {
        id: phone
    }

    // Window geometry, stored in ~/.config/kurzwahl/kurzwahl.conf
    Settings {
        category: "window"
        property alias x: win.x
        property alias y: win.y
        property alias width: win.width
        property alias height: win.height
    }

    Component.onCompleted: {
        phone.start();
        if (!phone.startHidden || !tray.available)
            win.show();
    }

    function bringToFront() {
        win.show();
        win.raise();
        win.requestActivate();
    }

    function quit() {
        phone.shutdown();
        Qt.quit();
    }

    function dial(number) {
        if (number && phone.call(number))
            tabs.currentIndex = 0;
    }

    function openConversation(number) {
        phone.openConversation(number);
    }

    onClosing: close => {
        if (tray.available) {
            close.accepted = false;
            win.hide();
        } else {
            quit();
        }
    }

    Timer {
        interval: 1000
        repeat: true
        running: phone.started
        onTriggered: phone.tick()
    }

    // Development aid (KURZWAHL_SCREENSHOT=prefix[@delay-ms]): captures every tab, then quits.
    Timer {
        property int step: 0
        readonly property string prefix: phone.debugScreenshot.split("@")[0]
        readonly property int delay: parseInt(phone.debugScreenshot.split("@")[1] || "700")
        interval: step === 0 ? delay : 700
        repeat: true
        running: phone.debugScreenshot !== ""
        onTriggered: {
            const n = step++;
            if (n > 0)
                phone.debugGrab(prefix + "-" + (n - 1));
            if (n < 4)
                tabs.currentIndex = n;
            else if (n === 4)
                settingsDialog.open();
            else if (n === 5) {
                settingsDialog.close();
                aboutDialog.open();
            } else
                win.quit();
        }
    }

    Connections {
        target: phone
        function onNotify(title, text) {
            if (tray.available && tray.visible && !win.active)
                tray.showMessage(title, text);
            else
                banner.show(title, text);
        }
        function onIncomingCall(callId, name, number) {
            if (tray.available && !win.visible)
                tray.showMessage(qsTr("Incoming call"), name ? name + " (" + number + ")" : number);
        }
        function onBringToFront() {
            win.bringToFront();
        }
        function onShowConversation(number) {
            tabs.currentIndex = 3;
            messagesPage.select(number);
            win.bringToFront();
        }
        function onMessageReceived(name, text) {
            if (!win.active && tray.available)
                tray.showMessage(qsTr("Message from %1").arg(name), text);
        }
        function onDialRequested(number) {
            dialpad.number = number;
        }
    }

    header: ToolBar {
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 8
            spacing: 6

            Rectangle {
                width: 10
                height: 10
                radius: 5
                color: Util.statusColor(phone.statusKind)
                Layout.alignment: Qt.AlignVCenter
            }

            ColumnLayout {
                spacing: 0
                Layout.fillWidth: true
                Label {
                    text: phone.accountTitle || "Kurzwahl"
                    font.bold: true
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                Label {
                    text: phone.dnd ? qsTr("%1 · Do not disturb").arg(phone.statusText) : phone.statusText
                    font.pointSize: Qt.application.font.pointSize * 0.85
                    opacity: 0.75
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }

            ToolButton {
                // Plain bell: calls ring. Crossed-out bell: do not disturb is on.
                icon.name: phone.dnd ? "notifications-disabled" : "notifications"
                checkable: true
                checked: phone.dnd
                onToggled: phone.setToggle("dnd", checked)
                ToolTip.visible: hovered
                ToolTip.text: phone.dnd ? qsTr("Do not disturb is on: incoming calls are rejected. Click to turn it off.")
                                        : qsTr("Turn on do not disturb")
                visible: (win.settings.denyIncoming || "button") === "button"
            }

            ToolButton {
                icon.name: "application-menu"
                onClicked: mainMenu.popup()
                ToolTip.visible: hovered
                ToolTip.text: qsTr("Menu")
                Menu {
                    id: mainMenu
                    Menu {
                        title: qsTr("Accounts")
                        Repeater {
                            model: win.accounts
                            delegate: MenuItem {
                                required property var modelData
                                text: modelData.title || qsTr("Account %1").arg(modelData.index)
                                checkable: true
                                checked: modelData.active
                                onTriggered: phone.selectAccount(modelData.index)
                            }
                        }
                        MenuItem {
                            text: qsTr("Local account only")
                            checkable: true
                            checked: !win.accounts.some(a => a.active)
                            onTriggered: phone.selectAccount(0)
                        }
                        MenuSeparator {}
                        MenuItem {
                            text: qsTr("Add account…")
                            icon.name: "list-add"
                            onTriggered: accountDialog.edit(0)
                        }
                    }
                    MenuItem {
                        text: qsTr("Edit account…")
                        icon.name: "document-edit"
                        enabled: win.accounts.some(a => a.active)
                        onTriggered: accountDialog.edit(win.accounts.find(a => a.active).index)
                    }
                    MenuItem {
                        text: qsTr("Settings…")
                        icon.name: "configure"
                        onTriggered: settingsDialog.open()
                    }
                    MenuItem {
                        text: qsTr("Speed dial…")
                        icon.name: "phone"
                        onTriggered: shortcutsDialog.open()
                    }
                    MenuSeparator {}
                    MenuItem {
                        text: qsTr("Do not disturb")
                        checkable: true
                        checked: phone.dnd
                        onTriggered: phone.setToggle("dnd", checked)
                    }
                    MenuItem {
                        text: qsTr("Auto answer")
                        checkable: true
                        checked: phone.autoAnswer
                        enabled: (win.settings.autoAnswer || "button") === "button"
                        onTriggered: phone.setToggle("aa", checked)
                    }
                    MenuItem {
                        text: qsTr("Call forwarding")
                        checkable: true
                        checked: phone.forwarding
                        enabled: (win.settings.forwarding || "button") === "button" && !!win.settings.forwardingNumber
                        onTriggered: phone.setToggle("fwd", checked)
                    }
                    MenuItem {
                        text: qsTr("Always on top")
                        checkable: true
                        checked: phone.alwaysOnTop
                        onTriggered: phone.setToggle("alwaysOnTop", checked)
                    }
                    MenuSeparator {}
                    Menu {
                        title: qsTr("Import / export")
                        MenuItem {
                            text: qsTr("Import MicroSIP settings…")
                            onTriggered: fileDialogs.openFile(qsTr("Import MicroSIP.ini"), [qsTr("INI files (*.ini)"), qsTr("All files (*)")], p => phone.importMicrosipIni(p))
                        }
                        MenuItem {
                            text: qsTr("Import contacts…")
                            onTriggered: fileDialogs.openFile(qsTr("Import contacts"), [qsTr("Contacts (*.csv *.xml)"), qsTr("All files (*)")], p => phone.importContacts(p))
                        }
                        MenuItem {
                            text: qsTr("Export contacts…")
                            onTriggered: fileDialogs.saveFile(qsTr("Export contacts"), "contacts.csv", [qsTr("CSV (*.csv)"), qsTr("MicroSIP XML (*.xml)")], p => phone.exportContacts(p))
                        }
                        MenuItem {
                            text: qsTr("Import call history…")
                            onTriggered: fileDialogs.openFile(qsTr("Import call history"), [qsTr("Call database (*.db *.sqlite)"), qsTr("All files (*)")], p => phone.importHistory(p))
                        }
                        MenuItem {
                            text: qsTr("Export call history…")
                            onTriggered: fileDialogs.saveFile(qsTr("Export call history"), "calls.csv", [qsTr("CSV (*.csv)")], p => phone.exportHistory(p))
                        }
                    }
                    MenuItem {
                        text: qsTr("Reconnect")
                        icon.name: "view-refresh"
                        onTriggered: phone.reconnect()
                    }
                    MenuItem {
                        text: qsTr("About Kurzwahl")
                        icon.name: "help-about"
                        onTriggered: aboutDialog.open()
                    }
                    MenuItem {
                        text: qsTr("Quit")
                        icon.name: "application-exit"
                        onTriggered: win.quit()
                    }
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        Banner {
            id: banner
            Layout.fillWidth: true
        }

        CallsPanel {
            Layout.fillWidth: true
            Layout.maximumHeight: win.height * 0.55
            calls: win.calls
            phone: phone
            visible: phone.hasCalls
            onTransferRequested: (callId, attended) => transferDialog.ask(callId, attended)
            onKeypadRequested: tabs.currentIndex = 0
        }

        TabBar {
            id: tabs
            Layout.fillWidth: true
            currentIndex: 0
            TabButton {
                icon.name: "phone"
                text: qsTr("Dial")
            }
            TabButton {
                icon.name: "view-pim-contacts"
                text: qsTr("Contacts")
            }
            TabButton {
                icon.name: "view-history"
                text: qsTr("Calls")
            }
            TabButton {
                icon.name: "dialog-messages"
                text: phone.unreadMessages > 0 ? qsTr("Chat (%1)").arg(phone.unreadMessages) : qsTr("Chat")
                font.bold: phone.unreadMessages > 0
                visible: phone.messagingEnabled
                width: visible ? implicitWidth : 0
            }
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: tabs.currentIndex

            DialpadPage {
                id: dialpad
                phone: phone
                onMessageRequested: number => win.openConversation(number)
            }
            ContactsPage {
                phone: phone
                onEditRequested: (contact) => contactDialog.edit(contact)
                onTransferRequested: (callId, number) => phone.transfer(callId, number)
                onMessageRequested: number => win.openConversation(number)
                calls: win.calls
            }
            HistoryPage {
                phone: phone
                onAddContactRequested: (number, name) => contactDialog.edit({ number: number, name: name })
                onMessageRequested: number => win.openConversation(number)
            }
            MessagesPage {
                id: messagesPage
                phone: phone
            }
        }
    }

    // One small always-on-top window per ringing call.
    Instantiator {
        model: win.calls.filter(c => c.ringing)
        delegate: RingingWindow {
            required property var modelData
            call: modelData
            phone: phone
            showMessageButton: phone.messagingEnabled
            onMessageRequested: number => win.openConversation(number)
        }
    }

    AccountDialog {
        id: accountDialog
        phone: phone
    }
    SettingsDialog {
        id: settingsDialog
        phone: phone
    }
    ContactDialog {
        id: contactDialog
        phone: phone
    }
    TransferDialog {
        id: transferDialog
        phone: phone
        calls: win.calls
    }
    ShortcutsDialog {
        id: shortcutsDialog
        phone: phone
    }
    AboutDialog {
        id: aboutDialog
        version: phone.version
    }

    QtObject {
        id: fileDialogs
        property var callback: null
        function openFile(title, filters, cb) {
            callback = cb;
            openDialog.title = title;
            openDialog.nameFilters = filters;
            openDialog.open();
        }
        function saveFile(title, name, filters, cb) {
            callback = cb;
            saveDialog.title = title;
            saveDialog.nameFilters = filters;
            saveDialog.selectedFile = name;
            saveDialog.open();
        }
    }
    FileDialog {
        id: openDialog
        fileMode: FileDialog.OpenFile
        onAccepted: fileDialogs.callback(selectedFile.toString())
    }
    FileDialog {
        id: saveDialog
        fileMode: FileDialog.SaveFile
        onAccepted: fileDialogs.callback(selectedFile.toString())
    }

    Platform.SystemTrayIcon {
        id: tray
        visible: phone.started
        icon.name: phone.hasCalls ? "call-start" : ""
        icon.source: Qt.resolvedUrl("icons/kurzwahl.svg")
        tooltip: "Kurzwahl – " + phone.statusText + (phone.dnd ? " · " + qsTr("Do not disturb") : "") + (phone.unreadMessages ? "\n" + qsTr("%n unread message(s)", "", phone.unreadMessages) : "")
        onActivated: reason => {
            if (reason === Platform.SystemTrayIcon.Context)
                return;
            if (win.visible && win.active)
                win.hide();
            else
                win.bringToFront();
        }
        menu: Platform.Menu {
            Platform.MenuItem {
                text: qsTr("Show Kurzwahl")
                onTriggered: win.bringToFront()
            }
            Platform.MenuItem {
                text: qsTr("Do not disturb")
                checkable: true
                checked: phone.dnd
                onTriggered: phone.setToggle("dnd", checked)
            }
            Platform.MenuItem {
                text: qsTr("Hang up all calls")
                visible: phone.hasCalls
                onTriggered: phone.hangupAll()
            }
            Platform.MenuSeparator {}
            Platform.MenuItem {
                text: qsTr("Quit")
                onTriggered: win.quit()
            }
        }
    }
}
