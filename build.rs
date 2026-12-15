use cxx_qt_build::{CxxQtBuilder, QmlModule};

const QML_FILES: &[&str] = &[
    "qml/Main.qml",
    "qml/AboutDialog.qml",
    "qml/AccountDialog.qml",
    "qml/Avatar.qml",
    "qml/Banner.qml",
    "qml/CallsPanel.qml",
    "qml/ContactDialog.qml",
    "qml/ContactsPage.qml",
    "qml/DialpadPage.qml",
    "qml/HistoryPage.qml",
    "qml/MessagesPage.qml",
    "qml/RingingWindow.qml",
    "qml/SettingCheck.qml",
    "qml/SettingCombo.qml",
    "qml/SettingSpin.qml",
    "qml/SettingText.qml",
    "qml/SettingsDialog.qml",
    "qml/ShortcutsDialog.qml",
    "qml/ShortcutsGrid.qml",
    "qml/TransferDialog.qml",
];

const RESOURCES: &[&str] = &[
    "qml/Util.js",
    "qml/icons/kurzwahl.svg",
    "qml/icons/dialpad.svg",
    "qml/icons/more.svg",
    "qml/icons/clear.svg",
];

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("Kurzwahl").qml_files(QML_FILES))
        .files(["src/ui/phone.rs"])
        .qrc_resources(RESOURCES)
        .qt_module("Widgets")
        .qt_module("Quick")
        .qt_module("QuickControls2")
        .include_dir("src/native")
        .cpp_file("src/native/helpers.cpp")
        .build();
}
