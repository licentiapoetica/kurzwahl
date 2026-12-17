import QtQuick
import QtQuick.Controls
import QtQuick.Controls.impl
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
    minimumWidth: retro ? 150 : 300
    minimumHeight: retro ? 310 : 460
    title: phone.accountTitle && phone.accountTitle !== "Kurzwahl" ? "Kurzwahl – " + phone.accountTitle : "Kurzwahl"
    // The retro skin is the phone itself: no frame, transparent around it.
    flags: Qt.Window | (phone.alwaysOnTop ? Qt.WindowStaysOnTopHint : 0) | (retro ? Qt.FramelessWindowHint : 0)
    color: retro ? "transparent" : palette.window
    background: Rectangle {
        color: win.retro ? "transparent" : win.palette.window
    }

    // Square tabs with a highlight bar, instead of the style's rounded ones.
    // The desktop style paints the label inside its background, so both are replaced.
    component FlatTab: TabButton {
        id: tab
        padding: 6
        horizontalPadding: 10
        spacing: 6
        icon.width: 16
        icon.height: 16
        icon.color: tab.palette.windowText
        contentItem: IconLabel {
            spacing: tab.spacing
            mirrored: tab.mirrored
            display: tab.display
            icon: tab.icon
            text: tab.text
            font: tab.font
            color: tab.palette.windowText
        }
        /// Hidden tabs keep their index, so the pages below stay in step.
        property bool shown: true
        visible: shown
        width: shown ? implicitWidth : 0
        onShownChanged: if (!shown && checked) TabBar.tabBar.currentIndex = 0
        background: Rectangle {
            implicitHeight: 34
            color: tab.checked ? tab.palette.base
                 : tab.hovered ? Qt.alpha(tab.palette.highlight, 0.15) : tab.palette.window
            Rectangle {
                anchors { left: parent.left; right: parent.right; top: parent.top }
                height: 2
                color: tab.palette.highlight
                visible: tab.checked
            }
        }
    }

    property var calls: Util.parse(phone.callsJson, [])
    property var accounts: Util.parse(phone.accountsJson, [])
    property var settings: Util.parse(phone.settingsJson, {})
    readonly property bool trayAvailable: tray.available
    readonly property string skin: settings.skin || ""
    // A skin replaces the toolbar, tabs and call panel with its own phone.
    readonly property bool skinned: skin === "sketch" || skin === "retro"
    readonly property bool retro: skin === "retro"

    // Switching to the retro skin sizes the window like the phone; switching
    // back restores the previous size.
    property size sizeBeforeRetro: Qt.size(0, 0)
    property bool retroSized: false
    function fitWindowToSkin() {
        if (retro && !retroSized) {
            sizeBeforeRetro = Qt.size(width, height);
            width = 250;
            height = 580;
        } else if (!retro && retroSized) {
            // Started in the retro skin: there is no earlier size, use the default.
            const phoneSized = sizeBeforeRetro.width < 300;
            width = phoneSized ? 340 : sizeBeforeRetro.width;
            height = phoneSized ? 620 : sizeBeforeRetro.height;
        }
        retroSized = retro;
    }
    // A compositor decides about the frame when the window is mapped, so a window
    // that is already showing has to be mapped again to gain or lose it.
    onRetroChanged: {
        if (!phone.started)
            return;
        const shown = visible;
        if (shown)
            hide();
        fitWindowToSkin();
        if (shown)
            Qt.callLater(win.show);
    }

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
        fitWindowToSkin();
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

    // Development aid (KURZWAHL_SCREENSHOT=prefix[@delay-ms[@number | @skin:name]]): captures
    // every tab (with the number typed into the dial field), then quits.
    Timer {
        property int step: 0
        readonly property string prefix: phone.debugScreenshot.split("@")[0]
        readonly property int delay: parseInt(phone.debugScreenshot.split("@")[1] || "700")
        interval: step === 0 ? delay : 700
        repeat: true
        running: phone.debugScreenshot !== ""
        onTriggered: {
            const n = step++;
            const arg = phone.debugScreenshot.split("@")[2] || "";
            if (n === 0 && arg.startsWith("skin:")) {
                // "@skin:<name>" switches the skin while running instead of typing a number.
                phone.setSkin(arg.substring(5));
            } else if (n === 0 && arg) {
                dialpad.number = phone.debugScreenshot.split("@")[2];
                sketchPhone.number = dialpad.number;
                retroPhone.number = dialpad.number;
            }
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
            // The retro skin has no room for a banner strip: use the tray when possible.
            // Do not disturb keeps notices inside the window.
            if (!phone.dnd && tray.available && tray.visible && (!win.active || win.retro))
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
            sketchPhone.number = number;
            retroPhone.number = number;
        }
    }

    header: ToolBar {
        visible: !win.skinned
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
                ToolTip.text: phone.dnd ? qsTr("Do not disturb is on: incoming calls show here without ringing or popups. Click to turn it off.")
                                        : qsTr("Turn on do not disturb")
            }

            ToolButton {
                id: menuButton
                icon.name: "application-menu"
                onClicked: mainMenu.popup(menuButton, 0, menuButton.height)
                ToolTip.visible: hovered
                ToolTip.text: qsTr("Menu")
            }
        }
    }

    // The main menu: opened from the toolbar, or from a skin's own menu key.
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
        Menu {
            title: qsTr("Skin")
            MenuItem {
                text: qsTr("System style")
                checkable: true
                checked: !win.skinned
                onTriggered: phone.setSkin("")
            }
            MenuItem {
                text: qsTr("Sketch")
                checkable: true
                checked: win.skin === "sketch"
                onTriggered: phone.setSkin("sketch")
            }
            MenuItem {
                text: qsTr("Retro")
                checkable: true
                checked: win.skin === "retro"
                onTriggered: phone.setSkin("retro")
            }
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
            // The frameless retro skin has no window buttons.
            text: qsTr("Hide window")
            icon.name: "window-minimize"
            visible: win.retro
            height: visible ? implicitHeight : 0
            onTriggered: tray.available ? win.hide() : win.showMinimized()
        }
        MenuItem {
            text: qsTr("Quit")
            icon.name: "application-exit"
            onTriggered: win.quit()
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
            visible: phone.hasCalls && !win.skinned
            onTransferRequested: (callId, attended) => transferDialog.ask(callId, attended)
            onKeypadRequested: tabs.currentIndex = 0
        }

        SketchPhone {
            id: sketchPhone
            visible: win.skin === "sketch"
            Layout.fillWidth: true
            Layout.fillHeight: true
            phone: phone
            onMenuRequested: anchor => mainMenu.popup(anchor, 0, anchor.height)
        }

        RetroPhone {
            id: retroPhone
            visible: win.skin === "retro"
            Layout.fillWidth: true
            Layout.fillHeight: true
            phone: phone
            onMenuRequested: anchor => mainMenu.popup(anchor, 0, anchor.height)
        }

        TabBar {
            id: tabs
            // With only the dial pad left there is nothing to switch to.
            visible: !win.skinned && (contactsTab.shown || callsTab.shown || chatTab.shown)
            Layout.fillWidth: true
            currentIndex: 0
            FlatTab {
                icon.name: "phone"
                text: qsTr("Dial")
            }
            FlatTab {
                id: contactsTab
                shown: win.settings.showContactsTab !== false
                icon.name: "view-pim-contacts"
                text: qsTr("Contacts")
            }
            FlatTab {
                id: callsTab
                shown: win.settings.showCallsTab !== false
                icon.name: "view-history"
                text: qsTr("Calls")
            }
            FlatTab {
                icon.name: "dialog-messages"
                text: phone.unreadMessages > 0 ? qsTr("Chat (%1)").arg(phone.unreadMessages) : qsTr("Chat")
                id: chatTab
                font.bold: phone.unreadMessages > 0
                shown: phone.messagingEnabled
            }
        }

        StackLayout {
            visible: !win.skinned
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

    // One small always-on-top window per ringing call; none while do not disturb is on.
    Instantiator {
        model: phone.dnd ? [] : win.calls.filter(c => c.ringing)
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
