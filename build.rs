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
    "qml/Handwriting.qml",
    "qml/HistoryPage.qml",
    "qml/Lcd.qml",
    "qml/MessagesPage.qml",
    "qml/RetroPhone.qml",
    "qml/SnakeGame.qml",
    "qml/RingingWindow.qml",
    "qml/SettingCheck.qml",
    "qml/SettingCombo.qml",
    "qml/SettingSpin.qml",
    "qml/SettingText.qml",
    "qml/SettingsDialog.qml",
    "qml/SketchPhone.qml",
    "qml/ShortcutsDialog.qml",
    "qml/ShortcutsGrid.qml",
    "qml/TransferDialog.qml",
];

const RESOURCES: &[&str] = &[
    "qml/Util.js",
    "qml/LcdFont.js",
    "qml/icons/kurzwahl.svg",
    "qml/icons/dialpad.svg",
    "qml/icons/more.svg",
    "qml/icons/clear.svg",
];

/// Fixed resources plus every skin's artwork (qml/skins/<skin>/*.svg).
fn resources() -> Vec<String> {
    println!("cargo:rerun-if-changed=qml/skins");
    let mut files: Vec<String> = RESOURCES.iter().map(|s| s.to_string()).collect();
    for skin in std::fs::read_dir("qml/skins").into_iter().flatten().flatten() {
        println!("cargo:rerun-if-changed={}", skin.path().display());
        let mut art: Vec<String> = std::fs::read_dir(skin.path())
            .into_iter()
            .flatten()
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e == "svg"))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        art.sort();
        files.extend(art);
    }
    files
}

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("Kurzwahl").qml_files(QML_FILES))
        .files(["src/ui/phone.rs"])
        .qrc_resources(resources())
        .qt_module("Widgets")
        .qt_module("Quick")
        .qt_module("QuickControls2")
        .include_dir("src/native")
        .cpp_file("src/native/helpers.cpp")
        .build();
}
