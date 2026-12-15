//! Kurzwahl: a SIP softphone for Linux. Rust/Qt 6 port of MicroSIP.
mod app;
mod core;
mod ipc;
mod sip;
mod ui;

use cxx_qt_lib::{QQmlApplicationEngine, QString, QUrl};
use cxx_qt_lib_extras::QApplication;

use crate::core::settings::{APP_ID, APP_NAME, APP_VERSION};

fn usage() {
    println!(
        "{APP_NAME} {APP_VERSION} - SIP softphone\n\n\
         Usage: kurzwahl [OPTIONS] [NUMBER | sip:URI | tel:NUMBER]\n\n\
         Options:\n  \
           --answer      answer the ringing call\n  \
           --hangupall   hang up all calls\n  \
           --minimized   start hidden in the system tray\n  \
           --version     print the version\n  \
           --help        show this help\n\n\
         If Kurzwahl is already running, the request is passed to it."
    );
}

fn main() {
    let args = ipc::parse_args(std::env::args().skip(1));
    if args.help {
        usage();
        return;
    }
    if args.version {
        println!("{APP_NAME} {APP_VERSION}");
        return;
    }
    if ipc::forward_or_listen(&args) {
        return;
    }

    let mut app = QApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from(APP_ID));
        app.as_mut().set_application_display_name(&QString::from(APP_NAME));
        app.as_mut().set_application_version(&QString::from(APP_VERSION));
        app.as_mut().set_organization_name(&QString::from(APP_ID));
    }
    ui::phone::setup_application(APP_ID);

    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        // Without this a QML error would leave an invisible process running.
        engine
            .as_mut()
            .on_object_creation_failed(|_, url| {
                eprintln!(
                    "kurzwahl: the user interface ({url}) failed to load; Qt's messages are above \
                     or in the system journal"
                );
                ipc::cleanup();
                std::process::exit(1);
            })
            .release();
        engine.load(&QUrl::from("qrc:/qt/qml/Kurzwahl/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
    drop(engine);
    ipc::cleanup();
}
