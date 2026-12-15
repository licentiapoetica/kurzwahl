//! The `Phone` QObject: the only object QML talks to. It owns the
//! [`Controller`] and mirrors its state into properties. Lists are passed as
//! JSON strings, which QML turns into models with `JSON.parse`.

use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::app::controller::{Controller, UiAction};
use crate::core::contacts::Contact;
use crate::core::settings::{APP_VERSION, Account, Settings, Shortcut};
use crate::sip;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, started)]
        #[qproperty(bool, start_hidden)]
        #[qproperty(QString, debug_screenshot)]
        #[qproperty(QString, version)]
        #[qproperty(QString, status_text)]
        #[qproperty(QString, status_kind)]
        #[qproperty(QString, account_title)]
        #[qproperty(QString, accounts_json)]
        #[qproperty(bool, dnd)]
        #[qproperty(bool, auto_answer)]
        #[qproperty(bool, forwarding)]
        #[qproperty(bool, always_on_top)]
        #[qproperty(i32, voicemail_count)]
        #[qproperty(bool, voicemail_waiting)]
        #[qproperty(bool, has_voicemail)]
        #[qproperty(QString, calls_json)]
        #[qproperty(bool, has_calls)]
        #[qproperty(QString, history_json)]
        #[qproperty(QString, contacts_json)]
        #[qproperty(QString, messages_json)]
        #[qproperty(i32, unread_messages)]
        #[qproperty(bool, messaging_enabled)]
        #[qproperty(QString, shortcuts_json)]
        #[qproperty(bool, shortcuts_enabled)]
        #[qproperty(bool, shortcuts_bottom)]
        #[qproperty(i32, mic_volume)]
        #[qproperty(i32, speaker_volume)]
        #[qproperty(bool, mic_muted)]
        #[qproperty(bool, speaker_muted)]
        #[qproperty(QString, settings_json)]
        #[qproperty(QString, last_number)]
        #[qproperty(bool, recording_button)]
        #[qproperty(bool, conference_button)]
        #[qproperty(bool, attended_transfer_button)]
        type Phone = super::PhoneRust;

        #[qinvokable]
        fn start(self: Pin<&mut Phone>);
        #[qinvokable]
        fn shutdown(self: Pin<&mut Phone>);
        #[qinvokable]
        fn tick(self: Pin<&mut Phone>);
        #[qinvokable]
        fn reconnect(self: Pin<&mut Phone>);

        #[qinvokable]
        fn call(self: Pin<&mut Phone>, number: &QString) -> bool;
        #[qinvokable]
        fn redial(self: Pin<&mut Phone>);
        #[qinvokable]
        fn call_voicemail(self: Pin<&mut Phone>);
        #[qinvokable]
        fn pickup(self: Pin<&mut Phone>, number: &QString);
        #[qinvokable]
        fn answer(self: Pin<&mut Phone>, call_id: i32);
        #[qinvokable]
        fn decline(self: Pin<&mut Phone>, call_id: i32);
        #[qinvokable]
        fn ignore(self: Pin<&mut Phone>, call_id: i32);
        #[qinvokable]
        fn hangup(self: Pin<&mut Phone>, call_id: i32);
        #[qinvokable]
        fn hangup_all(self: Pin<&mut Phone>);
        #[qinvokable]
        fn toggle_hold(self: Pin<&mut Phone>, call_id: i32);
        #[qinvokable]
        fn toggle_record(self: Pin<&mut Phone>, call_id: i32);
        #[qinvokable]
        fn transfer(self: Pin<&mut Phone>, call_id: i32, number: &QString);
        #[qinvokable]
        fn attended_transfer(self: Pin<&mut Phone>, call_id: i32, number: &QString);
        #[qinvokable]
        fn complete_transfer(self: Pin<&mut Phone>, consult_call_id: i32);
        #[qinvokable]
        fn complete_transfer_between(self: Pin<&mut Phone>, call_id: i32, other_call_id: i32);
        #[qinvokable]
        fn conference(self: Pin<&mut Phone>);
        #[qinvokable]
        fn dtmf(self: Pin<&mut Phone>, digits: &QString);

        #[qinvokable]
        fn set_toggle(self: Pin<&mut Phone>, which: &QString, value: bool);
        #[qinvokable]
        fn set_skin(self: Pin<&mut Phone>, skin: &QString);
        #[qinvokable]
        fn set_volume(self: Pin<&mut Phone>, which: &QString, value: i32);
        #[qinvokable]
        fn toggle_mute(self: Pin<&mut Phone>, which: &QString);

        #[qinvokable]
        fn select_account(self: Pin<&mut Phone>, index: i32);
        #[qinvokable]
        fn account_json(self: &Phone, index: i32) -> QString;
        #[qinvokable]
        fn save_account(self: Pin<&mut Phone>, index: i32, json: &QString) -> i32;
        #[qinvokable]
        fn delete_account(self: Pin<&mut Phone>, index: i32);
        #[qinvokable]
        fn local_account_json(self: &Phone) -> QString;
        #[qinvokable]
        fn save_settings(self: Pin<&mut Phone>, settings_json: &QString, local_account_json: &QString);
        #[qinvokable]
        fn save_shortcuts(self: Pin<&mut Phone>, json: &QString, enabled: bool, bottom: bool);
        #[qinvokable]
        fn audio_devices_json(self: &Phone) -> QString;
        #[qinvokable]
        fn codecs_json(self: &Phone) -> QString;
        #[qinvokable]
        fn refresh_devices(self: Pin<&mut Phone>);
        #[qinvokable]
        fn import_microsip_ini(self: Pin<&mut Phone>, path: &QString);

        #[qinvokable]
        fn open_conversation(self: Pin<&mut Phone>, number: &QString);
        #[qinvokable]
        fn close_conversation(self: Pin<&mut Phone>, number: &QString);
        #[qinvokable]
        fn mark_read(self: Pin<&mut Phone>, number: &QString);
        #[qinvokable]
        fn send_message(self: Pin<&mut Phone>, number: &QString, text: &QString);

        #[qinvokable]
        fn save_contact(self: Pin<&mut Phone>, json: &QString, old_number: &QString);
        #[qinvokable]
        fn delete_contact(self: Pin<&mut Phone>, number: &QString);
        #[qinvokable]
        fn toggle_star(self: Pin<&mut Phone>, number: &QString);
        #[qinvokable]
        fn import_contacts(self: Pin<&mut Phone>, path: &QString);
        #[qinvokable]
        fn export_contacts(self: Pin<&mut Phone>, path: &QString);
        #[qinvokable]
        fn lookup_name(self: &Phone, number: &QString) -> QString;

        #[qinvokable]
        fn delete_history(self: Pin<&mut Phone>, id: i64);
        #[qinvokable]
        fn clear_history(self: Pin<&mut Phone>);
        #[qinvokable]
        fn import_history(self: Pin<&mut Phone>, path: &QString);
        #[qinvokable]
        fn export_history(self: Pin<&mut Phone>, path: &QString);

        #[qinvokable]
        fn format_duration(self: &Phone, seconds: i64) -> QString;
        #[qinvokable]
        fn debug_grab(self: &Phone, prefix: &QString);

        #[qsignal]
        fn notify(self: Pin<&mut Phone>, title: QString, text: QString);
        #[qsignal]
        fn incoming_call(self: Pin<&mut Phone>, call_id: i32, name: QString, number: QString);
        #[qsignal]
        fn bring_to_front(self: Pin<&mut Phone>);
        #[qsignal]
        fn show_conversation(self: Pin<&mut Phone>, number: QString);
        #[qsignal]
        fn message_received(self: Pin<&mut Phone>, name: QString, text: QString);
        #[qsignal]
        fn dial_requested(self: Pin<&mut Phone>, number: QString);
    }

    impl cxx_qt::Threading for Phone {}

    unsafe extern "C++" {
        include!("helpers.h");
        /// Picks the Quick Controls style, desktop file name and quit behaviour.
        #[cxx_name = "kwSetupApplication"]
        fn setup_application(desktop_file_name: &str);
        #[cxx_name = "kwGrabWindows"]
        fn grab_windows(prefix: &str);
    }
}

pub use qobject::setup_application;

#[derive(Default)]
pub struct PhoneRust {
    ctl: Option<Box<Controller>>,
    started: bool,
    start_hidden: bool,
    debug_screenshot: QString,
    version: QString,
    status_text: QString,
    status_kind: QString,
    account_title: QString,
    accounts_json: QString,
    dnd: bool,
    auto_answer: bool,
    forwarding: bool,
    always_on_top: bool,
    voicemail_count: i32,
    voicemail_waiting: bool,
    has_voicemail: bool,
    calls_json: QString,
    has_calls: bool,
    history_json: QString,
    contacts_json: QString,
    messages_json: QString,
    unread_messages: i32,
    messaging_enabled: bool,
    shortcuts_json: QString,
    shortcuts_enabled: bool,
    shortcuts_bottom: bool,
    mic_volume: i32,
    speaker_volume: i32,
    mic_muted: bool,
    speaker_muted: bool,
    settings_json: QString,
    last_number: QString,
    recording_button: bool,
    conference_button: bool,
    attended_transfer_button: bool,
}

fn q(s: impl AsRef<str>) -> QString {
    QString::from(s.as_ref())
}

/// Runs `$body` with the controller, then pushes changed state to QML.
macro_rules! with_ctl {
    ($self:ident, |$c:ident| $body:expr) => {{
        let out = match $self.as_mut().rust_mut().ctl.as_deref_mut() {
            Some($c) => Some($body),
            None => None,
        };
        $self.as_mut().sync();
        out
    }};
}

impl qobject::Phone {
    fn start(mut self: Pin<&mut Self>) {
        if self.ctl.is_some() {
            return;
        }
        self.as_mut().set_version(q(APP_VERSION));
        // Development aid: saves screenshots of each tab to `<prefix>-<n>.png`.
        if let Some(prefix) = std::env::var_os("KURZWAHL_SCREENSHOT") {
            self.as_mut().set_debug_screenshot(q(prefix.to_string_lossy()));
        }
        let thread = self.qt_thread();
        sip::set_event_sink(move |ev| {
            let _ = thread.queue(move |mut phone: Pin<&mut qobject::Phone>| {
                with_ctl!(phone, |c| c.handle_event(ev));
            });
        });
        let thread = self.qt_thread();
        crate::ipc::set_command_sink(move |cmd| {
            let _ = thread.queue(move |phone: Pin<&mut qobject::Phone>| phone.handle_command(cmd));
        });

        self.as_mut().rust_mut().ctl = Some(Box::new(Controller::new()));
        let res = with_ctl!(self, |c| c.start()).unwrap_or(Ok(()));
        if let Err(e) = res {
            with_ctl!(self, |c| c.actions.push(UiAction::Notify { title: "Kurzwahl".into(), text: e }));
        }
        let hidden = crate::ipc::start_minimized() || self.ctl.as_ref().is_some_and(|c| c.config.settings.minimized);
        self.as_mut().set_start_hidden(hidden);
        self.as_mut().set_started(true);
        for arg in crate::ipc::initial_commands() {
            self.as_mut().handle_command(arg);
        }
    }

    fn handle_command(mut self: Pin<&mut Self>, cmd: crate::ipc::Command) {
        match cmd {
            crate::ipc::Command::Show => self.as_mut().bring_to_front(),
            crate::ipc::Command::Dial(number) => {
                self.as_mut().bring_to_front();
                // Leave the number in the dial field only if the call could not be started.
                if !self.as_mut().call(&q(&number)) {
                    self.as_mut().dial_requested(q(&number));
                }
            }
            crate::ipc::Command::Answer => {
                let id = self.ctl.as_ref().and_then(|c| first_ringing(&c.calls_json()));
                if let Some(id) = id {
                    self.answer(id);
                }
            }
            crate::ipc::Command::HangupAll => self.hangup_all(),
        }
    }

    fn shutdown(mut self: Pin<&mut Self>) {
        if let Some(mut c) = self.as_mut().rust_mut().ctl.take() {
            c.save_config();
            c.stop();
        }
    }

    fn tick(mut self: Pin<&mut Self>) {
        with_ctl!(self, |c| c.tick());
    }

    fn reconnect(mut self: Pin<&mut Self>) {
        with_ctl!(self, |c| c.reconnect());
    }

    fn call(mut self: Pin<&mut Self>, number: &QString) -> bool {
        with_ctl!(self, |c| c.make_call(&number.to_string())).unwrap_or(false)
    }

    fn redial(mut self: Pin<&mut Self>) {
        with_ctl!(self, |c| c.redial());
    }

    fn call_voicemail(mut self: Pin<&mut Self>) {
        with_ctl!(self, |c| c.call_voicemail());
    }

    fn pickup(mut self: Pin<&mut Self>, number: &QString) {
        with_ctl!(self, |c| c.pickup(&number.to_string()));
    }

    fn answer(mut self: Pin<&mut Self>, call_id: i32) {
        with_ctl!(self, |c| c.answer(call_id));
    }

    fn decline(mut self: Pin<&mut Self>, call_id: i32) {
        with_ctl!(self, |c| c.decline(call_id));
    }

    fn ignore(mut self: Pin<&mut Self>, call_id: i32) {
        with_ctl!(self, |c| c.ignore(call_id));
    }

    fn hangup(mut self: Pin<&mut Self>, call_id: i32) {
        with_ctl!(self, |c| c.hangup(call_id));
    }

    fn hangup_all(mut self: Pin<&mut Self>) {
        with_ctl!(self, |c| c.hangup_all());
    }

    fn toggle_hold(mut self: Pin<&mut Self>, call_id: i32) {
        with_ctl!(self, |c| c.toggle_hold(call_id));
    }

    fn toggle_record(mut self: Pin<&mut Self>, call_id: i32) {
        with_ctl!(self, |c| c.toggle_record(call_id));
    }

    fn transfer(mut self: Pin<&mut Self>, call_id: i32, number: &QString) {
        with_ctl!(self, |c| c.transfer(call_id, &number.to_string()));
    }

    fn attended_transfer(mut self: Pin<&mut Self>, call_id: i32, number: &QString) {
        with_ctl!(self, |c| c.start_attended_transfer(call_id, &number.to_string()));
    }

    fn complete_transfer(mut self: Pin<&mut Self>, consult_call_id: i32) {
        with_ctl!(self, |c| c.complete_attended_transfer(consult_call_id));
    }

    fn complete_transfer_between(mut self: Pin<&mut Self>, call_id: i32, other_call_id: i32) {
        with_ctl!(self, |c| c.transfer_to_call(call_id, other_call_id));
    }

    fn conference(mut self: Pin<&mut Self>) {
        with_ctl!(self, |c| c.conference());
    }

    fn dtmf(mut self: Pin<&mut Self>, digits: &QString) {
        with_ctl!(self, |c| c.send_dtmf(&digits.to_string()));
    }

    fn set_toggle(mut self: Pin<&mut Self>, which: &QString, value: bool) {
        with_ctl!(self, |c| c.set_toggle(&which.to_string(), value));
    }

    fn set_skin(mut self: Pin<&mut Self>, skin: &QString) {
        with_ctl!(self, |c| c.set_skin(&skin.to_string()));
    }

    fn set_volume(mut self: Pin<&mut Self>, which: &QString, value: i32) {
        with_ctl!(self, |c| c.set_volume(&which.to_string(), value));
    }

    fn toggle_mute(mut self: Pin<&mut Self>, which: &QString) {
        with_ctl!(self, |c| c.toggle_mute(&which.to_string()));
    }

    fn select_account(mut self: Pin<&mut Self>, index: i32) {
        with_ctl!(self, |c| c.select_account(index));
    }

    fn account_json(&self, index: i32) -> QString {
        let acc = self
            .ctl
            .as_ref()
            .and_then(|c| if index > 0 { c.config.accounts.get(index as usize - 1).cloned() } else { None })
            .unwrap_or_default();
        q(serde_json::to_string(&acc).unwrap_or_default())
    }

    fn save_account(mut self: Pin<&mut Self>, index: i32, json: &QString) -> i32 {
        match serde_json::from_str::<Account>(&json.to_string()) {
            Ok(acc) => with_ctl!(self, |c| c.save_account(index, acc)).unwrap_or(-1),
            Err(e) => {
                self.as_mut().notify(q("Account"), q(format!("Invalid account data: {e}")));
                -1
            }
        }
    }

    fn delete_account(mut self: Pin<&mut Self>, index: i32) {
        with_ctl!(self, |c| c.delete_account(index));
    }

    fn local_account_json(&self) -> QString {
        let acc = self.ctl.as_ref().map(|c| c.config.account_local.clone()).unwrap_or_default();
        q(serde_json::to_string(&acc).unwrap_or_default())
    }

    fn save_settings(mut self: Pin<&mut Self>, settings_json: &QString, local_account_json: &QString) {
        let settings = serde_json::from_str::<Settings>(&settings_json.to_string());
        let local = serde_json::from_str::<Account>(&local_account_json.to_string());
        match (settings, local) {
            (Ok(s), Ok(l)) => {
                with_ctl!(self, |c| c.apply_settings(s, l));
            }
            (Err(e), _) | (_, Err(e)) => self.as_mut().notify(q("Settings"), q(format!("Invalid settings: {e}"))),
        }
    }

    fn save_shortcuts(mut self: Pin<&mut Self>, json: &QString, enabled: bool, bottom: bool) {
        match serde_json::from_str::<Vec<Shortcut>>(&json.to_string()) {
            Ok(list) => {
                with_ctl!(self, |c| c.set_shortcuts(list, enabled, bottom));
            }
            Err(e) => self.as_mut().notify(q("Speed dial"), q(format!("Invalid data: {e}"))),
        }
    }

    fn audio_devices_json(&self) -> QString {
        q(self.ctl.as_ref().map(|c| c.audio_devices_json()).unwrap_or_else(|| "[]".into()))
    }

    fn codecs_json(&self) -> QString {
        q(self.ctl.as_ref().map(|c| c.codecs_json()).unwrap_or_else(|| "{}".into()))
    }

    fn refresh_devices(mut self: Pin<&mut Self>) {
        with_ctl!(self, |c| c.refresh_devices());
    }

    fn import_microsip_ini(mut self: Pin<&mut Self>, path: &QString) {
        with_ctl!(self, |c| c.import_microsip_ini(&local_path(path)));
    }

    fn open_conversation(mut self: Pin<&mut Self>, number: &QString) {
        with_ctl!(self, |c| c.open_conversation(&number.to_string()));
    }

    fn close_conversation(mut self: Pin<&mut Self>, number: &QString) {
        with_ctl!(self, |c| c.close_conversation(&number.to_string()));
    }

    fn mark_read(mut self: Pin<&mut Self>, number: &QString) {
        with_ctl!(self, |c| c.mark_read(&number.to_string()));
    }

    fn send_message(mut self: Pin<&mut Self>, number: &QString, text: &QString) {
        with_ctl!(self, |c| c.send_message(&number.to_string(), &text.to_string()));
    }

    fn save_contact(mut self: Pin<&mut Self>, json: &QString, old_number: &QString) {
        match serde_json::from_str::<Contact>(&json.to_string()) {
            Ok(contact) => {
                with_ctl!(self, |c| c.save_contact(contact, &old_number.to_string()));
            }
            Err(e) => self.as_mut().notify(q("Contacts"), q(format!("Invalid contact: {e}"))),
        }
    }

    fn delete_contact(mut self: Pin<&mut Self>, number: &QString) {
        with_ctl!(self, |c| c.delete_contact(&number.to_string()));
    }

    fn toggle_star(mut self: Pin<&mut Self>, number: &QString) {
        with_ctl!(self, |c| c.toggle_star(&number.to_string()));
    }

    fn import_contacts(mut self: Pin<&mut Self>, path: &QString) {
        with_ctl!(self, |c| c.import_contacts(&local_path(path)));
    }

    fn export_contacts(mut self: Pin<&mut Self>, path: &QString) {
        with_ctl!(self, |c| c.export_contacts(&local_path(path)));
    }

    fn lookup_name(&self, number: &QString) -> QString {
        q(self.ctl.as_ref().and_then(|c| c.lookup_name(&number.to_string())).unwrap_or_default())
    }

    fn delete_history(mut self: Pin<&mut Self>, id: i64) {
        with_ctl!(self, |c| c.delete_history(id));
    }

    fn clear_history(mut self: Pin<&mut Self>) {
        with_ctl!(self, |c| c.clear_history());
    }

    fn import_history(mut self: Pin<&mut Self>, path: &QString) {
        with_ctl!(self, |c| c.import_history(&local_path(path)));
    }

    fn export_history(mut self: Pin<&mut Self>, path: &QString) {
        with_ctl!(self, |c| c.export_history(&local_path(path)));
    }

    fn debug_grab(&self, prefix: &QString) {
        qobject::grab_windows(&prefix.to_string());
    }

    fn format_duration(&self, seconds: i64) -> QString {
        q(crate::core::sipuri::format_duration(seconds, true))
    }

    /// Copies whatever the controller marked dirty into the Qt properties and
    /// emits queued UI actions.
    fn sync(mut self: Pin<&mut Self>) {
        let (dirty, actions) = {
            let mut rust = self.as_mut().rust_mut();
            let Some(c) = rust.ctl.as_deref_mut() else { return };
            (std::mem::take(&mut c.dirty), std::mem::take(&mut c.actions))
        };
        let c = self.ctl.as_deref().unwrap();
        let s = &c.config.settings;

        let status = dirty.status.then(|| (q(&c.reg_text), q(c.reg_kind), q(c.account_title())));
        let toggles = dirty.toggles.then_some((s.dnd, s.aa, s.fwd, s.always_on_top));
        let accounts = dirty.accounts.then(|| q(c.accounts_json()));
        let calls = dirty.calls.then(|| (q(c.calls_json()), c.has_calls(), q(c.last_number())));
        let history = dirty.history.then(|| q(c.history_json()));
        let contacts = dirty.contacts.then(|| q(c.contacts_json()));
        let messages = dirty.messages.then(|| (q(c.messages_json()), c.unread_total() as i32));
        let volume = dirty.volume.then_some((s.volume_input, s.volume_output, c.mic_muted, c.speaker_muted));
        let voicemail = dirty.voicemail.then(|| {
            let has = c.active_account().is_some_and(|a| !a.voicemail_number.is_empty());
            (c.voicemail_new, c.voicemail_waiting, has)
        });
        let shortcuts = dirty.shortcuts.then(|| (q(c.shortcuts_json()), s.enable_shortcuts, s.shortcuts_bottom));
        let settings = dirty.settings.then(|| {
            (
                q(serde_json::to_string(s).unwrap_or_default()),
                !s.disable_messaging,
                s.recording_button,
                s.button_conf,
                s.button_ac,
            )
        });

        if let Some((text, kind, title)) = status {
            self.as_mut().set_status_text(text);
            self.as_mut().set_status_kind(kind);
            self.as_mut().set_account_title(title);
        }
        if let Some((dnd, aa, fwd, top)) = toggles {
            self.as_mut().set_dnd(dnd);
            self.as_mut().set_auto_answer(aa);
            self.as_mut().set_forwarding(fwd);
            self.as_mut().set_always_on_top(top);
        }
        if let Some(v) = accounts {
            self.as_mut().set_accounts_json(v);
        }
        if let Some((json, has, last)) = calls {
            self.as_mut().set_calls_json(json);
            self.as_mut().set_has_calls(has);
            self.as_mut().set_last_number(last);
        }
        if let Some(v) = history {
            self.as_mut().set_history_json(v);
        }
        if let Some(v) = contacts {
            self.as_mut().set_contacts_json(v);
        }
        if let Some((json, unread)) = messages {
            self.as_mut().set_messages_json(json);
            self.as_mut().set_unread_messages(unread);
        }
        if let Some((mi, sp, mm, sm)) = volume {
            self.as_mut().set_mic_volume(mi);
            self.as_mut().set_speaker_volume(sp);
            self.as_mut().set_mic_muted(mm);
            self.as_mut().set_speaker_muted(sm);
        }
        if let Some((count, waiting, has)) = voicemail {
            self.as_mut().set_voicemail_count(count);
            self.as_mut().set_voicemail_waiting(waiting);
            self.as_mut().set_has_voicemail(has);
        }
        if let Some((json, enabled, bottom)) = shortcuts {
            self.as_mut().set_shortcuts_json(json);
            self.as_mut().set_shortcuts_enabled(enabled);
            self.as_mut().set_shortcuts_bottom(bottom);
        }
        if let Some((json, messaging, rec, conf, at)) = settings {
            self.as_mut().set_settings_json(json);
            self.as_mut().set_messaging_enabled(messaging);
            self.as_mut().set_recording_button(rec);
            self.as_mut().set_conference_button(conf);
            self.as_mut().set_attended_transfer_button(at);
        }

        for action in actions {
            match action {
                UiAction::Notify { title, text } => self.as_mut().notify(q(title), q(text)),
                UiAction::IncomingCall { call_id, name, number } => {
                    self.as_mut().incoming_call(call_id, q(name), q(number))
                }
                UiAction::BringToFront => self.as_mut().bring_to_front(),
                UiAction::OpenConversation { number } => self.as_mut().show_conversation(q(number)),
                UiAction::MessageReceived { name, text } => self.as_mut().message_received(q(name), q(text)),
            }
        }
    }
}

/// FileDialog hands out `file://` URLs.
fn local_path(path: &QString) -> String {
    let p = path.to_string();
    match p.strip_prefix("file://") {
        Some(rest) => crate::ipc::percent_decode(rest),
        None => p,
    }
}

fn first_ringing(calls_json: &str) -> Option<i32> {
    let v: serde_json::Value = serde_json::from_str(calls_json).ok()?;
    v.as_array()?
        .iter()
        .find(|c| c["ringing"].as_bool() == Some(true))
        .and_then(|c| c["id"].as_i64())
        .map(|id| id as i32)
}

#[cfg(test)]
mod tests {
    #[test]
    fn decode() {
        use cxx_qt_lib::QString;
        assert_eq!(super::local_path(&QString::from("file:///home/a%20b/c.csv")), "/home/a b/c.csv");
        assert_eq!(crate::ipc::percent_decode("/x%2"), "/x%2");
    }
}
