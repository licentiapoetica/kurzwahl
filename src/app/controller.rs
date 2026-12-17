//! Application logic: what MicroSIP's `MainDlg`, `MessagesDlg` and the
//! `on_*` handlers do, without any UI code. The Qt bridge calls into this and
//! mirrors the resulting state into QML properties.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::json;

use crate::core::calllog::{self, CallLog, CallRecord};
use crate::core::contacts::{self, Contact};
use crate::core::dialplan::transform_number;
use crate::core::settings::{Account, Config, Paths, Settings, Shortcut};
use crate::core::sipuri::{self, SipUri, remove_port, to_sip_uri, wild_match};
use crate::core::sounds::{self, Sound};
use crate::sip::{CallInfo, DtmfMethod, Engine, INVALID, IncomingHeaders, Presence, SipEvent};

// pjsip_inv_state
const INV_CALLING: u32 = 1;
const INV_INCOMING: u32 = 2;
const INV_EARLY: u32 = 3;
const INV_CONNECTING: u32 = 4;
const INV_CONFIRMED: u32 = 5;
const INV_DISCONNECTED: u32 = 6;
// pjsua_call_media_status
const MEDIA_ACTIVE: u32 = 1;
const MEDIA_LOCAL_HOLD: u32 = 2;
const MEDIA_REMOTE_HOLD: u32 = 3;

pub fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Something the UI should do in response to a state change.
#[derive(Debug, Clone, PartialEq)]
pub enum UiAction {
    Notify { title: String, text: String },
    IncomingCall { call_id: i32, name: String, number: String },
    BringToFront,
    OpenConversation { number: String },
    MessageReceived { name: String, text: String },
}

/// Which property groups need to be pushed to QML.
#[derive(Debug, Default, Clone, Copy)]
pub struct Dirty {
    pub status: bool,
    pub calls: bool,
    pub history: bool,
    pub contacts: bool,
    pub messages: bool,
    pub accounts: bool,
    pub toggles: bool,
    pub volume: bool,
    pub voicemail: bool,
    pub settings: bool,
    pub shortcuts: bool,
}

impl Dirty {
    fn all() -> Dirty {
        Dirty {
            status: true,
            calls: true,
            history: true,
            contacts: true,
            messages: true,
            accounts: true,
            toggles: true,
            volume: true,
            voicemail: true,
            settings: true,
            shortcuts: true,
        }
    }
}

#[derive(Debug, Clone)]
struct ActiveCall {
    id: i32,
    sip_call_id: String,
    number: String,
    name: String,
    remote_uri: String,
    incoming: bool,
    state: u32,
    state_text: String,
    last_status: i32,
    media_status: u32,
    connected_at: Option<Instant>,
    /// Was ever confirmed (answered).
    answered: bool,
    /// Rejected or forwarded automatically; not shown and not ringing.
    hidden: bool,
    in_conference: bool,
    recorder: i32,
    secure: bool,
    info: String,
    created: i64,
    auto_answer_at: Option<Instant>,
    forward_at: Option<Instant>,
    /// DTMF to send after connect; ',' waits one second.
    pending_dtmf: Vec<char>,
    dtmf_wait: u32,
    /// Attended transfer: the call this one consults for.
    consult_for: Option<i32>,
}

impl ActiveCall {
    fn ringing(&self) -> bool {
        self.incoming && !self.hidden && self.state < INV_CONNECTING && !self.answered
    }

    fn state_key(&self) -> &'static str {
        match self.state {
            INV_CALLING => "calling",
            INV_INCOMING => "incoming",
            INV_EARLY if self.incoming => "incoming",
            INV_EARLY => "ringing",
            INV_CONNECTING => "connecting",
            INV_CONFIRMED => match self.media_status {
                MEDIA_LOCAL_HOLD => "hold",
                MEDIA_REMOTE_HOLD => "remotehold",
                _ => "connected",
            },
            INV_DISCONNECTED => "disconnected",
            _ => "calling",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ChatMessage {
    incoming: bool,
    text: String,
    time: i64,
    /// "", "sending", or an error text.
    status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Conversation {
    number: String,
    uri: String,
    name: String,
    unread: u32,
    messages: Vec<ChatMessage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayerKind {
    Ring,
    Ringback,
    Effect,
}

pub struct Controller {
    pub paths: Paths,
    pub config: Config,
    engine: Option<Engine>,
    acc_id: i32,
    acc_local_id: i32,
    calls: BTreeMap<i32, ActiveCall>,
    call_log: Option<CallLog>,
    history: Vec<CallRecord>,
    contacts: Vec<Contact>,
    presence: HashMap<String, (Presence, String)>,
    conversations: Vec<Conversation>,
    players: Vec<(i32, PlayerKind)>,
    pub reg_text: String,
    pub reg_kind: &'static str,
    pub voicemail_new: i32,
    pub voicemail_waiting: bool,
    pub mic_muted: bool,
    pub speaker_muted: bool,
    pub dirty: Dirty,
    pub actions: Vec<UiAction>,
}

impl Controller {
    pub fn new() -> Controller {
        let paths = Paths::discover();
        let config = Config::load(&paths.config_file);
        let call_log = CallLog::open(&paths.calls_db())
            .map_err(|e| eprintln!("kurzwahl: call history unavailable: {e}"))
            .ok();
        let contacts = contacts::load(&paths.contacts_file());
        let mut c = Controller {
            paths,
            config,
            engine: None,
            acc_id: INVALID,
            acc_local_id: INVALID,
            calls: BTreeMap::new(),
            call_log,
            history: Vec::new(),
            contacts,
            presence: HashMap::new(),
            conversations: Vec::new(),
            players: Vec::new(),
            reg_text: String::new(),
            reg_kind: "offline",
            voicemail_new: 0,
            voicemail_waiting: false,
            mic_muted: false,
            speaker_muted: false,
            dirty: Dirty::all(),
            actions: Vec::new(),
        };
        c.reload_history();
        c
    }

    fn settings(&self) -> &Settings {
        &self.config.settings
    }

    pub fn save_config(&mut self) {
        if let Err(e) = self.config.save(&self.paths.config_file) {
            self.notify("Settings", &format!("Could not save settings: {e}"));
        }
    }

    fn notify(&mut self, title: &str, text: &str) {
        self.actions.push(UiAction::Notify { title: title.into(), text: text.into() });
    }

    // ---- lifecycle -------------------------------------------------------

    /// Starts pjsua and adds the accounts (MicroSIP's `PJCreate` + `PJAccountAdd`).
    pub fn start(&mut self) -> Result<(), String> {
        if self.engine.is_some() {
            return Ok(());
        }
        let log = self.settings().enable_log.then(|| self.paths.log_file().to_string_lossy().into_owned());
        let engine = Engine::start(&self.config.settings, self.config.local_account_enabled(), log.as_deref())?;
        Engine::set_codecs(&crate::core::settings::parse_codec_list(&self.settings().audio_codecs));
        Engine::set_sound_devices(&self.settings().audio_input_device, &self.settings().audio_output_device);
        self.engine = Some(engine);
        self.add_accounts();
        self.dirty = Dirty::all();
        Ok(())
    }

    pub fn stop(&mut self) {
        for (id, _) in std::mem::take(&mut self.players) {
            Engine::stop_player(id);
        }
        self.calls.clear();
        if let Some(engine) = self.engine.take() {
            engine.shutdown();
        }
        self.acc_id = INVALID;
        self.acc_local_id = INVALID;
        self.reg_kind = "offline";
        self.reg_text.clear();
        self.presence.clear();
        self.dirty.status = true;
        self.dirty.calls = true;
        self.dirty.contacts = true;
    }

    /// Applies changed settings by recreating the user agent, as MicroSIP does.
    pub fn restart(&mut self) {
        self.stop();
        if let Err(e) = self.start() {
            self.set_status("error", &e);
        }
    }

    fn add_accounts(&mut self) {
        let Some(engine) = self.engine.as_ref() else { return };
        if self.config.local_account_enabled() {
            match engine.add_account(&self.config.account_local, &self.config.settings, true) {
                Ok(id) => self.acc_local_id = id,
                Err(e) => eprintln!("kurzwahl: local account: {e}"),
            }
        }
        let account = self.config.active_account().cloned();
        match account {
            Some(acc) if acc.is_configured() => match engine.add_account(&acc, &self.config.settings, false) {
                Ok(id) => {
                    self.acc_id = id;
                    if acc.server.is_empty() {
                        self.set_status("online", "Online");
                        self.subscribe_presence();
                    } else {
                        self.set_status("connecting", "Connecting…");
                    }
                    let busy = self.config.settings.dnd;
                    if let Some(e) = self.engine.as_ref() {
                        e.set_online_status(id, true, busy);
                    }
                }
                Err(e) => self.set_status("error", &e),
            },
            _ => {
                if self.acc_local_id != INVALID {
                    self.set_status("local", "Local account (no server)");
                    self.subscribe_presence();
                } else {
                    self.set_status("offline", "No account configured");
                }
            }
        }
    }

    fn set_status(&mut self, kind: &'static str, text: &str) {
        self.reg_kind = kind;
        self.reg_text = text.to_string();
        self.dirty.status = true;
    }

    pub fn reconnect(&mut self) {
        if let Some(e) = &self.engine {
            Engine::handle_network_change();
            if self.acc_id != INVALID {
                e.reregister(self.acc_id);
            }
        }
    }

    pub fn active_account(&self) -> Option<&Account> {
        self.config.active_account()
    }

    fn account_for(&self, acc_id: i32) -> &Account {
        if acc_id == self.acc_local_id && acc_id != INVALID {
            &self.config.account_local
        } else {
            self.config.active_account().unwrap_or(&self.config.account_local)
        }
    }

    // ---- accounts --------------------------------------------------------

    pub fn select_account(&mut self, index: i32) {
        if index < 0 || index as usize > self.config.accounts.len() {
            return;
        }
        self.config.settings.account_id = index;
        self.save_config();
        self.restart();
        self.dirty.accounts = true;
    }

    /// Saves account `index` (1-based; 0 appends) and makes it active.
    pub fn save_account(&mut self, index: i32, mut account: Account) -> i32 {
        account.normalize();
        let idx = if index <= 0 || index as usize > self.config.accounts.len() {
            match self.config.accounts.iter().position(|a| a.same_identity(&account)) {
                Some(existing) => {
                    self.config.accounts[existing] = account;
                    existing as i32 + 1
                }
                None => {
                    self.config.accounts.push(account);
                    self.config.accounts.len() as i32
                }
            }
        } else {
            self.config.accounts[index as usize - 1] = account;
            index
        };
        self.config.settings.account_id = idx;
        self.save_config();
        self.restart();
        self.dirty.accounts = true;
        idx
    }

    pub fn delete_account(&mut self, index: i32) {
        if index <= 0 || index as usize > self.config.accounts.len() {
            return;
        }
        self.config.accounts.remove(index as usize - 1);
        let cur = self.config.settings.account_id;
        self.config.settings.account_id = if cur == index {
            if self.config.accounts.is_empty() { 0 } else { 1 }
        } else if cur > index {
            cur - 1
        } else {
            cur
        };
        self.save_config();
        self.restart();
        self.dirty.accounts = true;
    }

    pub fn accounts_json(&self) -> String {
        let list: Vec<_> = self
            .config
            .accounts
            .iter()
            .enumerate()
            .map(|(i, a)| json!({"index": i + 1, "title": a.title(), "active": self.config.settings.account_id == i as i32 + 1}))
            .collect();
        serde_json::to_string(&list).unwrap_or_default()
    }

    pub fn account_title(&self) -> String {
        match self.active_account() {
            Some(a) => {
                if !a.label.is_empty() {
                    a.label.clone()
                } else if !a.display_name.is_empty() {
                    a.display_name.clone()
                } else {
                    a.username.clone()
                }
            }
            None => String::new(),
        }
    }

    // ---- settings --------------------------------------------------------

    pub fn apply_settings(&mut self, settings: Settings, local: Account) {
        let restart = settings_need_restart(&self.config.settings, &settings) || local != self.config.account_local;
        self.config.settings = settings;
        self.config.account_local = local;
        self.save_config();
        if restart {
            self.restart();
        } else {
            Engine::set_codecs(&crate::core::settings::parse_codec_list(&self.settings().audio_codecs));
            self.route_audio();
        }
        self.dirty = Dirty::all();
    }

    pub fn set_shortcuts(&mut self, shortcuts: Vec<Shortcut>, enabled: bool, bottom: bool) {
        self.config.shortcuts = shortcuts;
        self.config.settings.enable_shortcuts = enabled;
        self.config.settings.shortcuts_bottom = bottom;
        self.save_config();
        self.subscribe_presence();
        self.dirty.shortcuts = true;
        self.dirty.settings = true;
    }

    pub fn set_toggle(&mut self, which: &str, value: bool) {
        match which {
            "dnd" => {
                self.config.settings.dnd = value;
                if let Some(e) = &self.engine {
                    e.set_online_status(self.acc_id, true, value);
                }
                // Silence or resume the ringtone of calls that are ringing right now.
                self.update_ringing();
            }
            "aa" => self.config.settings.aa = value,
            "fwd" => self.config.settings.fwd = value,
            "alwaysOnTop" => self.config.settings.always_on_top = value,
            _ => return,
        }
        self.save_config();
        self.dirty.toggles = true;
    }

    pub fn set_skin(&mut self, skin: &str) {
        let skin = match skin {
            "sketch" | "retro" => skin,
            _ => "",
        };
        if self.config.settings.skin != skin {
            self.config.settings.skin = skin.to_string();
            self.save_config();
            self.dirty.settings = true;
        }
    }

    pub fn set_volume(&mut self, which: &str, value: i32) {
        let value = value.clamp(0, 100);
        match which {
            "input" => {
                self.config.settings.volume_input = value;
                Engine::set_input_volume(value, self.mic_muted, self.settings().mic_amplification);
            }
            "output" => {
                self.config.settings.volume_output = value;
                Engine::set_output_volume(value, self.speaker_muted);
            }
            "ring" => self.config.settings.volume_ring = value,
            _ => return,
        }
        self.dirty.volume = true;
    }

    pub fn toggle_mute(&mut self, which: &str) {
        match which {
            "input" => {
                self.mic_muted = !self.mic_muted;
                Engine::set_input_volume(self.settings().volume_input, self.mic_muted, self.settings().mic_amplification);
            }
            _ => {
                self.speaker_muted = !self.speaker_muted;
                Engine::set_output_volume(self.settings().volume_output, self.speaker_muted);
            }
        }
        self.dirty.volume = true;
    }

    pub fn audio_devices_json(&self) -> String {
        if self.engine.is_none() {
            return "[]".into();
        }
        serde_json::to_string(&Engine::audio_devices()).unwrap_or_default()
    }

    pub fn codecs_json(&self) -> String {
        let available = if self.engine.is_some() { Engine::codecs() } else { Vec::new() };
        let enabled = crate::core::settings::parse_codec_list(&self.settings().audio_codecs);
        json!({"available": available, "enabled": enabled}).to_string()
    }

    // ---- dialing ---------------------------------------------------------

    /// Picks the account for a destination (MicroSIP's `SelectSIPAccount`).
    fn select_account_for(&self, number: &str) -> Option<i32> {
        let main_ok = self.acc_id != INVALID;
        let local_ok = self.acc_local_id != INVALID;
        if main_ok && local_ok {
            let uri = SipUri::parse(number);
            let domain = self.active_account().map(|a| a.domain.clone()).unwrap_or_default();
            if uri.domain != domain {
                let host = remove_port(&uri.domain);
                if host.eq_ignore_ascii_case("localhost") || sipuri::is_ip(host) {
                    return Some(self.acc_local_id);
                }
            }
            Some(self.acc_id)
        } else if main_ok {
            Some(self.acc_id)
        } else if local_ok {
            Some(self.acc_local_id)
        } else {
            None
        }
    }

    /// Turns user input into (account, SIP URI, DTMF commands) (MicroSIP's `FormatNumber`).
    fn resolve_destination(&self, input: &str, transform: bool) -> Result<(i32, String, String), String> {
        let input = input.trim();
        if input.is_empty() {
            return Err("Nothing to dial".into());
        }
        let (number, commands) = match input.find(',') {
            Some(pos) => (&input[..pos], input[pos..].to_string()),
            None => (input, String::new()),
        };
        let acc = self.select_account_for(number).ok_or("Not connected")?;
        let is_local = acc == self.acc_local_id;
        let account = self.account_for(acc);
        let formatted = if transform && !is_local {
            transform_number(number, &account.dialing_prefix, &account.dial_plan)
                .ok_or_else(|| format!("{number} is not allowed by the dial plan"))?
        } else {
            number.to_string()
        };
        let transport = self.engine.as_ref().and_then(|e| e.uri_transport(account));
        let uri = to_sip_uri(&formatted, &account.domain, transport);
        if !Engine::verify_uri(uri.trim_start_matches('<').trim_end_matches('>')) {
            return Err(format!("Invalid address: {uri}"));
        }
        Ok((acc, uri, commands))
    }

    pub fn make_call(&mut self, number: &str) -> bool {
        let Some(engine) = self.engine.as_ref() else {
            self.notify("Call", "The phone is not started");
            return false;
        };
        let (acc, uri, commands) = match self.resolve_destination(number, true) {
            Ok(v) => v,
            Err(e) => {
                self.notify("Call failed", &e);
                return false;
            }
        };
        if self.settings().max_concurrent_calls > 0
            && self.visible_call_count() as i32 >= self.settings().max_concurrent_calls
        {
            self.notify("Call failed", "Maximum concurrent calls reached");
            return false;
        }
        // Put the current call on hold first, as MicroSIP does.
        for c in self.calls.values() {
            if c.state == INV_CONFIRMED && c.media_status == MEDIA_ACTIVE && !c.in_conference {
                let _ = engine.hold(c.id);
            }
        }
        match engine.make_call(acc, &uri) {
            Ok(call_id) => {
                let info = Engine::call_info(call_id).unwrap_or_default();
                let parsed = SipUri::parse(&uri);
                let num = parsed.number();
                let name = self.lookup_name(&num).unwrap_or_default();
                let call = ActiveCall {
                    id: call_id,
                    sip_call_id: info.sip_call_id.clone(),
                    number: num.clone(),
                    name: name.clone(),
                    remote_uri: uri.clone(),
                    incoming: false,
                    state: INV_CALLING,
                    state_text: "Calling".into(),
                    last_status: 0,
                    media_status: 0,
                    connected_at: None,
                    answered: false,
                    hidden: false,
                    in_conference: false,
                    recorder: INVALID,
                    secure: false,
                    info: String::new(),
                    created: now_unix(),
                    auto_answer_at: None,
                    forward_at: None,
                    pending_dtmf: commands.chars().collect(),
                    dtmf_wait: 0,
                    consult_for: None,
                };
                self.calls.insert(call_id, call);
                self.record_call(call_id);
                self.config.settings.last_call_number = number.trim().to_string();
                self.save_config();
                let cmd = self.settings().cmd_outgoing_call.clone();
                run_hook(&cmd, &num);
                self.route_audio();
                self.dirty.calls = true;
                true
            }
            Err(e) => {
                self.notify("Call failed", &e);
                false
            }
        }
    }

    pub fn redial(&mut self) -> bool {
        let last = self.settings().last_call_number.clone();
        if last.is_empty() {
            return false;
        }
        self.make_call(&last)
    }

    pub fn call_voicemail(&mut self) -> bool {
        match self.active_account().map(|a| a.voicemail_number.clone()) {
            Some(n) if !n.is_empty() => self.make_call(&n),
            _ => {
                self.notify("Voicemail", "No voicemail number is set for this account");
                false
            }
        }
    }

    /// Directed call pickup using the feature code (default `**`).
    pub fn pickup(&mut self, number: &str) -> bool {
        let code = self.settings().feature_code_cp.clone();
        self.make_call(&format!("{code}{number}"))
    }

    pub fn last_number(&self) -> String {
        self.settings().last_call_number.clone()
    }

    // ---- call control ----------------------------------------------------

    pub fn answer(&mut self, call_id: i32) {
        let Some(engine) = self.engine.as_ref() else { return };
        // Hold other active calls.
        for c in self.calls.values() {
            if c.id != call_id && c.state == INV_CONFIRMED && c.media_status == MEDIA_ACTIVE && !c.in_conference {
                let _ = engine.hold(c.id);
            }
        }
        if let Err(e) = engine.answer(call_id, 200) {
            self.notify("Answer failed", &e);
        }
        if let Some(c) = self.calls.get_mut(&call_id) {
            c.auto_answer_at = None;
            c.forward_at = None;
            let number = c.number.clone();
            run_hook(&self.config.settings.cmd_call_answer, &number);
        }
        self.update_ringing();
        self.dirty.calls = true;
    }

    pub fn decline(&mut self, call_id: i32) {
        if let Some(engine) = self.engine.as_ref() {
            engine.hangup(call_id, 486, Some("Busy Here"));
        }
        if let Some(c) = self.calls.get_mut(&call_id) {
            c.hidden = true;
            let number = c.number.clone();
            run_hook(&self.config.settings.cmd_call_busy, &number);
        }
        self.update_ringing();
        self.dirty.calls = true;
    }

    /// Silences an incoming call without rejecting it.
    pub fn ignore(&mut self, call_id: i32) {
        if let Some(c) = self.calls.get_mut(&call_id) {
            c.hidden = true;
        }
        self.update_ringing();
        self.dirty.calls = true;
    }

    pub fn hangup(&mut self, call_id: i32) {
        if let Some(engine) = self.engine.as_ref() {
            engine.hangup(call_id, 0, None);
        }
    }

    pub fn hangup_all(&mut self) {
        if let Some(engine) = self.engine.as_ref() {
            engine.hangup_all();
        }
    }

    pub fn toggle_hold(&mut self, call_id: i32) {
        let Some(engine) = self.engine.as_ref() else { return };
        let Some(c) = self.calls.get(&call_id) else { return };
        let res = if c.media_status == MEDIA_LOCAL_HOLD {
            // Resuming one call holds the others (unless conferenced).
            for o in self.calls.values() {
                if o.id != call_id && o.state == INV_CONFIRMED && o.media_status == MEDIA_ACTIVE && !o.in_conference {
                    let _ = engine.hold(o.id);
                }
            }
            engine.unhold(call_id)
        } else {
            engine.hold(call_id)
        };
        if let Err(e) = res {
            self.notify("Hold", &e);
        }
    }

    pub fn toggle_record(&mut self, call_id: i32) {
        let Some(c) = self.calls.get(&call_id) else { return };
        if c.recorder != INVALID {
            Engine::stop_recording(c.recorder);
            let path = c.info.clone();
            if let Some(c) = self.calls.get_mut(&call_id) {
                c.recorder = INVALID;
            }
            self.notify("Recording saved", &path);
        } else {
            self.start_recording(call_id);
        }
        self.dirty.calls = true;
    }

    fn start_recording(&mut self, call_id: i32) {
        let Some(c) = self.calls.get(&call_id) else { return };
        let dir = if self.settings().recording_path.is_empty() {
            self.paths.default_recording_dir()
        } else {
            PathBuf::from(&self.settings().recording_path)
        };
        let _ = std::fs::create_dir_all(&dir);
        let stamp = format_stamp(now_unix());
        let who: String = c
            .number
            .chars()
            .map(|ch| if ch.is_alphanumeric() || ch == '+' || ch == '-' { ch } else { '_' })
            .collect();
        let path = dir.join(format!("{stamp} {who}.wav"));
        match Engine::start_recording(call_id, &path.to_string_lossy()) {
            Ok(id) => {
                if let Some(c) = self.calls.get_mut(&call_id) {
                    c.recorder = id;
                    c.info = path.to_string_lossy().into_owned();
                }
            }
            Err(e) => self.notify("Recording failed", &e),
        }
    }

    /// Blind transfer (REFER), or the DTMF feature code when that is enabled.
    pub fn transfer(&mut self, call_id: i32, number: &str) {
        if self.settings().enable_feature_code_bt {
            let code = format!("{}{}", self.settings().feature_code_bt, number.trim());
            self.send_dtmf_to(call_id, &code);
            return;
        }
        let uri = match self.resolve_destination(number, true) {
            Ok((_, uri, _)) => uri,
            Err(e) => {
                self.notify("Transfer failed", &e);
                return;
            }
        };
        if let Some(engine) = self.engine.as_ref()
            && let Err(e) = engine.transfer(call_id, &uri)
        {
            self.notify("Transfer failed", &e);
        }
    }

    /// Attended transfer: consult `number` while `call_id` is on hold, then
    /// `complete_attended_transfer` connects the two.
    pub fn start_attended_transfer(&mut self, call_id: i32, number: &str) {
        if self.settings().enable_feature_code_at {
            let code = format!("{}{}", self.settings().feature_code_at, number.trim());
            self.send_dtmf_to(call_id, &code);
            return;
        }
        let before: Vec<i32> = self.calls.keys().copied().collect();
        if self.make_call(number)
            && let Some(new_id) = self.calls.keys().copied().find(|k| !before.contains(k))
            && let Some(c) = self.calls.get_mut(&new_id)
        {
            c.consult_for = Some(call_id);
        }
    }

    pub fn complete_attended_transfer(&mut self, consult_call: i32) {
        let Some(original) = self.calls.get(&consult_call).and_then(|c| c.consult_for) else { return };
        if let Some(engine) = self.engine.as_ref()
            && let Err(e) = engine.transfer_replaces(original, consult_call)
        {
            self.notify("Transfer failed", &e);
        }
    }

    /// Connects two existing calls with each other (REFER with Replaces).
    pub fn transfer_to_call(&mut self, call_id: i32, other_call_id: i32) {
        if let Some(engine) = self.engine.as_ref()
            && let Err(e) = engine.transfer_replaces(call_id, other_call_id)
        {
            self.notify("Transfer failed", &e);
        }
    }

    /// Joins every connected call into one conference.
    pub fn conference(&mut self) {
        let Some(engine) = self.engine.as_ref() else { return };
        let ids: Vec<i32> = self
            .calls
            .values()
            .filter(|c| c.state == INV_CONFIRMED && !c.hidden)
            .map(|c| c.id)
            .collect();
        if ids.len() < 2 {
            self.notify("Conference", "A conference needs at least two connected calls");
            return;
        }
        for id in &ids {
            if let Some(c) = self.calls.get_mut(id) {
                c.in_conference = true;
                if c.media_status == MEDIA_LOCAL_HOLD {
                    let _ = engine.unhold(*id);
                }
            }
        }
        self.connect_conference();
        self.dirty.calls = true;
    }

    fn connect_conference(&self) {
        let slots: Vec<i32> = self
            .calls
            .values()
            .filter(|c| c.in_conference && c.state == INV_CONFIRMED)
            .map(|c| Engine::call_conf_port(c.id))
            .filter(|s| *s != INVALID)
            .collect();
        for a in &slots {
            for b in &slots {
                if a != b {
                    Engine::conf_connect(*a, *b);
                }
            }
        }
    }

    pub fn send_dtmf(&mut self, digits: &str) {
        let target = self
            .calls
            .values()
            .find(|c| c.state == INV_CONFIRMED && c.media_status == MEDIA_ACTIVE)
            .map(|c| c.id);
        match target {
            Some(id) => self.send_dtmf_to(id, digits),
            None => {
                let volume = self.key_tone_amplitude();
                if volume > 0
                    && let Some(e) = self.engine.as_mut()
                {
                    let _ = e.play_tones(digits, None, volume);
                }
            }
        }
    }

    fn send_dtmf_to(&mut self, call_id: i32, digits: &str) {
        let method = DtmfMethod::from_setting(self.settings().dtmf_method);
        let volume = self.key_tone_amplitude();
        let Some(engine) = self.engine.as_mut() else { return };
        if let Err(e) = engine.send_dtmf(call_id, digits, method) {
            self.notify("DTMF", &e);
            return;
        }
        if volume > 0 && method != DtmfMethod::InBand {
            let _ = engine.play_tones(digits, None, volume);
        }
    }

    /// Amplitude for local key tones, or 0 when they are switched off or turned all the way down.
    fn key_tone_amplitude(&self) -> i16 {
        let s = self.settings();
        if !s.local_dtmf {
            return 0;
        }
        (s.key_tone_volume.clamp(0, 100) * i16::MAX as i32 / 100) as i16
    }

    fn visible_call_count(&self) -> usize {
        self.calls.values().filter(|c| !c.hidden && c.state != INV_DISCONNECTED).count()
    }

    // ---- SIP events ------------------------------------------------------

    pub fn handle_event(&mut self, ev: SipEvent) {
        if self.engine.is_none() {
            return;
        }
        match ev {
            SipEvent::RegState { acc_id, code, reason, expires } => self.on_reg_state(acc_id, code, reason, expires),
            SipEvent::IncomingCall { info, headers } => self.on_incoming_call(info, headers),
            SipEvent::CallState { info, reason_header } => self.on_call_state(info, reason_header),
            SipEvent::CallMedia { info } => self.on_call_media(info),
            SipEvent::Buddy { uri, presence, text } => {
                let number = SipUri::parse(&uri).number();
                self.presence.insert(number, (presence, text));
                self.dirty.contacts = true;
                self.dirty.shortcuts = true;
            }
            SipEvent::Pager { from, body, mime } => self.on_pager(&from, &mime, &body),
            SipEvent::PagerStatus { to, body, code, reason } => {
                let number = SipUri::parse(&to).number();
                if let Some(conv) = self.conversations.iter_mut().find(|c| c.number == number)
                    && let Some(m) = conv.messages.iter_mut().rev().find(|m| !m.incoming && m.text == body)
                {
                    m.status = if (200..300).contains(&code) { String::new() } else { format!("{code} {reason}") };
                }
                self.dirty.messages = true;
            }
            SipEvent::Mwi { acc_id, waiting, new_messages } => {
                if acc_id == self.acc_id {
                    self.voicemail_waiting = waiting;
                    self.voicemail_new = new_messages;
                    self.dirty.voicemail = true;
                }
            }
            SipEvent::TransferStatus { call_id, code, text, is_final } => {
                if code / 100 == 2 {
                    self.hangup(call_id);
                    self.notify("Transfer", "Call transferred");
                } else if is_final && code >= 300 {
                    self.notify("Transfer failed", &format!("{code} {text}"));
                }
            }
            SipEvent::CallReplaced { old_call, new_call } => {
                if let Some(mut c) = self.calls.remove(&old_call) {
                    c.id = new_call;
                    self.calls.insert(new_call, c);
                }
                self.dirty.calls = true;
            }
            SipEvent::PlayerEof { player } => {
                if let Some(pos) = self.players.iter().position(|(id, _)| *id == player) {
                    self.players.remove(pos);
                    Engine::stop_player(player);
                }
            }
        }
    }

    fn on_reg_state(&mut self, acc_id: i32, code: i32, reason: String, expires: u32) {
        if acc_id != self.acc_id {
            return;
        }
        if (200..300).contains(&code) && expires > 0 {
            let was_online = self.reg_kind == "online";
            self.set_status("online", "Online");
            if !was_online {
                self.subscribe_presence();
            }
        } else if (200..300).contains(&code) {
            self.set_status("offline", "Unregistered");
        } else if code == 0 || code == 100 {
            self.set_status("connecting", "Connecting…");
        } else if code == 408 || code == 503 {
            let server = self.active_account().map(|a| a.server.clone()).unwrap_or_default();
            self.set_status("error", &format!("No response from {server} ({code})"));
        } else if code == 401 || code == 403 || code == 407 {
            self.set_status("error", &format!("Wrong username or password ({code})"));
        } else {
            let text = if reason.is_empty() { format!("Error {code}") } else { format!("{code} {reason}") };
            self.set_status("error", &text);
        }
    }

    /// Port of `MainDlg::onIncomingCall`: busy checks, deny rules, auto-answer,
    /// forwarding, then ringing.
    fn on_incoming_call(&mut self, info: CallInfo, headers: IncomingHeaders) {
        let s = self.config.settings.clone();
        let mut remote = SipUri::parse(&info.remote_info);
        if !headers.asserted_identity.is_empty() && headers.asserted_identity.contains('@') {
            let pai = SipUri::parse(&headers.asserted_identity);
            if !pai.user.is_empty() {
                remote.user = pai.user;
                if !pai.domain.is_empty() {
                    remote.domain = pai.domain;
                }
                remote.name = pai.name;
            }
        }
        let number = remote.number();
        let name = self.lookup_name(&number).unwrap_or_else(|| remote.name.clone());
        let mut info_text = String::new();
        if !headers.diversion.is_empty() {
            info_text = format!("Forwarded by {}", SipUri::parse(&headers.diversion).number());
        }
        let mut user_agent = headers.user_agent.clone();
        if let Some(pos) = user_agent.find(['~', '+', '-']).filter(|p| *p > 0) {
            user_agent.truncate(pos);
        }

        run_hook(&s.cmd_incoming_call, &number);

        let mut call = ActiveCall {
            id: info.id,
            sip_call_id: info.sip_call_id.clone(),
            number: number.clone(),
            name: name.clone(),
            remote_uri: info.remote_info.clone(),
            incoming: true,
            state: info.state,
            state_text: "Incoming call".into(),
            last_status: 0,
            media_status: 0,
            connected_at: None,
            answered: false,
            hidden: false,
            in_conference: false,
            recorder: INVALID,
            secure: false,
            info: info_text,
            created: now_unix(),
            auto_answer_at: None,
            forward_at: None,
            pending_dtmf: Vec::new(),
            dtmf_wait: 0,
            consult_for: None,
        };

        let engine = self.engine.as_ref().unwrap();
        let duplicate = self
            .calls
            .values()
            .any(|c| c.state != INV_DISCONNECTED && SipUri::parse(&c.remote_uri).aor() == remote.aor() && c.id != info.id);
        let active = self.calls.values().filter(|c| c.state != INV_DISCONNECTED).count();
        let local = SipUri::parse(&info.local_info);
        let account = self.active_account().cloned().unwrap_or_default();
        let has_account = s.account_id > 0;

        let reject_reason: Option<&str> = if duplicate {
            Some("Already in call with this contact")
        } else if (!s.call_waiting && active > 0) || (s.max_concurrent_calls > 0 && active as i32 >= s.max_concurrent_calls) {
            Some("Maximum concurrent calls reached")
        } else {
            match s.deny_incoming.as_str() {
                "all" => Some("Incoming calls blocked by user"),
                "user" if local.user != account.username => Some("Incoming calls blocked by user"),
                "domain" if has_account && local.domain != account.domain => Some("Incoming calls blocked by user"),
                "remotedomain" if has_account && remote.domain != account.domain => Some("Incoming calls blocked by user"),
                "userdomain"
                    if local.user != account.username
                        || (!account.domain.is_empty() && local.domain != account.domain) =>
                {
                    Some("Incoming calls blocked by user")
                }
                _ => None,
            }
        };

        if let Some(reason) = reject_reason {
            engine.hangup(info.id, 486, Some(reason));
            call.hidden = true;
            call.info = reason.to_string();
            self.calls.insert(info.id, call);
            self.record_call(info.id);
            run_hook(&s.cmd_call_busy, &number);
            return;
        }

        // Auto answer.
        let mut auto_answer = match s.auto_answer.as_str() {
            "all" => true,
            "button" => s.aa,
            "header" => false,
            _ => false,
        };
        let mut delay = s.auto_answer_delay;
        if s.auto_answer == "header" {
            let x = headers.x_autoanswer.to_lowercase();
            if x == "true" || x == "1" {
                auto_answer = true;
            } else {
                let ci = headers.call_info.to_lowercase();
                if ci.contains("auto answer") {
                    auto_answer = true;
                } else if let Some(pos) = ci.find("answer-after=") {
                    let digits: String = ci[pos + 13..].chars().take_while(|c| c.is_ascii_digit()).collect();
                    if let Ok(d) = digits.parse() {
                        delay = d;
                        auto_answer = true;
                    }
                }
            }
        }
        if auto_answer && !s.auto_answer_number.trim().is_empty() {
            auto_answer = s
                .auto_answer_number
                .split([';', '|'])
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .any(|p| wild_match(p, &remote.user));
        }

        // Forwarding.
        let forwarding = !s.forwarding_number.is_empty() && (s.forwarding == "all" || (s.forwarding == "button" && s.fwd));
        let now = Instant::now();
        let mut forward_now = false;
        if forwarding {
            if s.forwarding_delay > 0 {
                if !(auto_answer && delay > 0 && delay < s.forwarding_delay) {
                    call.forward_at = Some(now + std::time::Duration::from_secs(s.forwarding_delay as u64));
                }
            } else {
                forward_now = true;
            }
        }
        let mut answer_now = false;
        if auto_answer {
            if delay > 0 {
                call.auto_answer_at = Some(now + std::time::Duration::from_secs(delay as u64));
            } else {
                answer_now = true;
            }
        }

        self.config.settings.last_call_number = number.clone();
        let call_id = info.id;
        // Recorded in history once answered or ended, so a ringing call is not shown as missed.
        self.calls.insert(call_id, call);

        if forward_now && self.forward_call(call_id) {
            return;
        }
        if answer_now {
            self.answer(call_id);
            return;
        }
        let _ = self.engine.as_ref().unwrap().answer(call_id, 180);
        run_hook(&s.cmd_call_ring, &number);
        self.update_ringing();
        // Do not disturb: the call is listed in the main window, without sound or popups.
        if !s.dnd {
            self.actions.push(UiAction::IncomingCall { call_id, name: name.clone(), number: number.clone() });
            if s.bring_to_front_on_incoming {
                self.actions.push(UiAction::BringToFront);
            }
        }
        self.dirty.calls = true;
    }

    fn forward_call(&mut self, call_id: i32) -> bool {
        let target = self.settings().forwarding_number.clone();
        let uri = match self.resolve_destination(&target, true) {
            Ok((_, uri, _)) => uri,
            Err(_) => return false,
        };
        let ok = self.engine.as_ref().map(|e| e.redirect(call_id, &uri).is_ok()).unwrap_or(false);
        if ok && let Some(c) = self.calls.get_mut(&call_id) {
            c.hidden = true;
            c.info = format!("Forwarded to {target}");
        }
        if ok {
            self.record_call(call_id);
        }
        self.update_ringing();
        self.dirty.calls = true;
        ok
    }

    fn on_call_state(&mut self, info: CallInfo, reason_header: String) {
        let call_id = info.id;
        if !self.calls.contains_key(&call_id) {
            if info.state == INV_DISCONNECTED {
                return;
            }
            // Calls created by pjsua itself (e.g. transfer requests from the remote).
            let remote = SipUri::parse(&info.remote_info);
            let number = remote.number();
            let name = self.lookup_name(&number).unwrap_or(remote.name.clone());
            self.calls.insert(
                call_id,
                ActiveCall {
                    id: call_id,
                    sip_call_id: info.sip_call_id.clone(),
                    number,
                    name,
                    remote_uri: info.remote_info.clone(),
                    incoming: info.incoming,
                    state: info.state,
                    state_text: info.state_text.clone(),
                    last_status: info.last_status,
                    media_status: info.media_status,
                    connected_at: None,
                    answered: false,
                    hidden: false,
                    in_conference: false,
                    recorder: INVALID,
                    secure: false,
                    info: String::new(),
                    created: now_unix(),
                    auto_answer_at: None,
                    forward_at: None,
                    pending_dtmf: Vec::new(),
                    dtmf_wait: 0,
                    consult_for: None,
                },
            );
            self.record_call(call_id);
        }
        let s = self.config.settings.clone();
        let mut remote_hangup_sound = false;
        let mut finished = false;
        let mut answered_now = false;
        {
            let c = self.calls.get_mut(&call_id).unwrap();
            if c.sip_call_id.is_empty() {
                c.sip_call_id = info.sip_call_id.clone();
            }
            let prev = c.state;
            c.state = info.state;
            c.last_status = info.last_status;
            c.secure = info.secure;
            c.state_text = match info.state {
                INV_CALLING => "Calling…".into(),
                INV_EARLY if !c.incoming => {
                    if info.last_status_text.is_empty() { "Ringing".into() } else { info.last_status_text.clone() }
                }
                INV_CONNECTING => "Connecting…".into(),
                INV_CONFIRMED => "Connected".into(),
                INV_DISCONNECTED => {
                    if info.last_status >= 300 && info.last_status != 487 {
                        format!("{} {}", info.last_status, info.last_status_text)
                    } else {
                        "Call ended".into()
                    }
                }
                _ => c.state_text.clone(),
            };
            if info.state == INV_CONFIRMED && prev != INV_CONFIRMED {
                answered_now = true;
                c.answered = true;
                c.connected_at = Some(Instant::now() - std::time::Duration::from_secs(info.connect_duration as u64));
                c.auto_answer_at = None;
                c.forward_at = None;
                run_hook(&s.cmd_call_start, &c.number.clone());
            }
            if info.state == INV_DISCONNECTED {
                finished = true;
                if c.recorder != INVALID {
                    Engine::stop_recording(c.recorder);
                    c.recorder = INVALID;
                }
                if c.answered && !c.hidden && info.last_status != 487 {
                    remote_hangup_sound = true;
                }
                if c.incoming && !c.answered {
                    let lower = reason_header.to_lowercase();
                    if lower.contains("elsewhere") || lower.contains("cause=200") {
                        c.info = "Answered elsewhere".into();
                    }
                }
                run_hook(&s.cmd_call_end, &c.number.clone());
            }
        }

        if answered_now {
            self.record_call(call_id);
        }
        if finished {
            self.record_call(call_id);
            let c = self.calls.remove(&call_id).unwrap();
            if c.incoming && !c.answered && !c.hidden && c.info != "Answered elsewhere" {
                let who = if c.name.is_empty() { c.number.clone() } else { format!("{} ({})", c.name, c.number) };
                self.notify("Missed call", &who);
            } else if !c.incoming && c.last_status >= 300 && c.last_status != 487 {
                let reason = c.state_text.clone();
                self.notify("Call failed", &format!("{}: {reason}", c.number));
            }
            if self.calls.values().filter(|c| c.in_conference).count() < 2 {
                for o in self.calls.values_mut() {
                    o.in_conference = false;
                }
            }
            if remote_hangup_sound && s.local_dtmf {
                self.play(Sound::Hangup, PlayerKind::Effect);
            }
            // Held calls stay held when another call ends, as in MicroSIP.
        }
        self.update_ringback();
        self.update_ringing();
        self.dirty.calls = true;
    }

    fn on_call_media(&mut self, info: CallInfo) {
        let s = self.config.settings.clone();
        let mut auto_rec = false;
        if let Some(c) = self.calls.get_mut(&info.id) {
            let was_active = c.media_status == MEDIA_ACTIVE;
            c.media_status = info.media_status;
            c.secure = info.secure;
            if (info.media_status == MEDIA_ACTIVE || info.media_status == MEDIA_REMOTE_HOLD) && info.conf_slot != INVALID {
                Engine::conf_connect(info.conf_slot, 0);
                Engine::conf_connect(0, info.conf_slot);
                Engine::conf_rx_level(
                    info.conf_slot,
                    if self.speaker_muted { 0.0 } else { s.volume_output as f32 / 100.0 },
                );
                auto_rec = s.auto_recording && c.recorder == INVALID && !was_active && info.state == INV_CONFIRMED;
            }
        }
        self.connect_conference();
        if auto_rec {
            self.start_recording(info.id);
        }
        self.update_ringback();
        self.route_audio();
        self.dirty.calls = true;
    }

    fn on_pager(&mut self, from: &str, mime: &str, body: &str) {
        if self.settings().disable_messaging {
            return;
        }
        // Typing notifications and other non-text payloads are ignored.
        if !mime.is_empty() && !mime.starts_with("text/") {
            return;
        }
        let uri = SipUri::parse(from);
        let number = uri.number();
        let name = self.lookup_name(&number).unwrap_or(uri.name.clone());
        let conv = self.conversation_mut(&number, &name);
        conv.uri = format!("<sip:{}>", uri.aor().trim_start_matches('@'));
        conv.unread += 1;
        conv.messages.push(ChatMessage { incoming: true, text: body.to_string(), time: now_unix(), status: String::new() });
        self.play(Sound::MessageIn, PlayerKind::Effect);
        let display = if name.is_empty() { number.clone() } else { name };
        self.actions.push(UiAction::MessageReceived { name: display, text: body.to_string() });
        self.dirty.messages = true;
    }

    fn conversation_mut(&mut self, number: &str, name: &str) -> &mut Conversation {
        if let Some(pos) = self.conversations.iter().position(|c| c.number == number) {
            let conv = &mut self.conversations[pos];
            if conv.name.is_empty() && !name.is_empty() {
                conv.name = name.to_string();
            }
            return conv;
        }
        self.conversations.push(Conversation {
            number: number.to_string(),
            uri: String::new(),
            name: name.to_string(),
            unread: 0,
            messages: Vec::new(),
        });
        self.conversations.last_mut().unwrap()
    }

    pub fn open_conversation(&mut self, number: &str) {
        let number = number.trim();
        if number.is_empty() {
            return;
        }
        let name = self.lookup_name(number).unwrap_or_default();
        self.conversation_mut(number, &name);
        self.actions.push(UiAction::OpenConversation { number: number.to_string() });
        self.dirty.messages = true;
    }

    pub fn close_conversation(&mut self, number: &str) {
        self.conversations.retain(|c| c.number != number);
        self.dirty.messages = true;
    }

    pub fn mark_read(&mut self, number: &str) {
        if let Some(c) = self.conversations.iter_mut().find(|c| c.number == number)
            && c.unread > 0
        {
            c.unread = 0;
            self.dirty.messages = true;
        }
    }

    pub fn send_message(&mut self, number: &str, text: &str) {
        let text = text.trim_end();
        if text.is_empty() || self.engine.is_none() {
            return;
        }
        let existing_uri = self
            .conversations
            .iter()
            .find(|c| c.number == number)
            .map(|c| c.uri.clone())
            .filter(|u| !u.is_empty());
        let target = match existing_uri {
            Some(uri) => self.select_account_for(&uri).map(|acc| (acc, uri)),
            None => self.resolve_destination(number, true).ok().map(|(acc, uri, _)| (acc, uri)),
        };
        let status = match target {
            Some((acc, uri)) => match Engine::send_message(acc, uri.trim_start_matches('<').trim_end_matches('>'), text) {
                Ok(()) => "sending".to_string(),
                Err(e) => e,
            },
            None => "Not connected".to_string(),
        };
        let name = self.lookup_name(number).unwrap_or_default();
        let conv = self.conversation_mut(number, &name);
        conv.messages.push(ChatMessage { incoming: false, text: text.to_string(), time: now_unix(), status });
        self.play(Sound::MessageOut, PlayerKind::Effect);
        self.dirty.messages = true;
    }

    pub fn unread_total(&self) -> u32 {
        self.conversations.iter().map(|c| c.unread).sum()
    }

    pub fn messages_json(&self) -> String {
        serde_json::to_string(&self.conversations).unwrap_or_default()
    }

    // ---- timers ----------------------------------------------------------

    /// Called once per second.
    pub fn tick(&mut self) {
        if let Some(e) = self.engine.as_mut() {
            e.release_idle_tones();
        }
        let now = Instant::now();
        let mut answer = Vec::new();
        let mut forward = Vec::new();
        let mut hangup = Vec::new();
        let mut dtmf: Vec<(i32, String)> = Vec::new();
        let auto_hangup = self.settings().auto_hang_up_time;
        for c in self.calls.values_mut() {
            if c.auto_answer_at.is_some_and(|t| t <= now) {
                c.auto_answer_at = None;
                answer.push(c.id);
            }
            if c.forward_at.is_some_and(|t| t <= now) {
                c.forward_at = None;
                forward.push(c.id);
            }
            if let Some(at) = c.connected_at {
                if auto_hangup > 0 && now.duration_since(at).as_secs() >= auto_hangup as u64 {
                    hangup.push(c.id);
                }
                if !c.pending_dtmf.is_empty() && c.media_status == MEDIA_ACTIVE {
                    if c.dtmf_wait > 0 {
                        c.dtmf_wait -= 1;
                    } else {
                        let mut digits = String::new();
                        while let Some(&ch) = c.pending_dtmf.first() {
                            c.pending_dtmf.remove(0);
                            if ch == ',' {
                                if digits.is_empty() {
                                    continue;
                                }
                                c.dtmf_wait = 1;
                                break;
                            }
                            digits.push(ch);
                        }
                        if !digits.is_empty() {
                            dtmf.push((c.id, digits));
                        }
                    }
                }
            }
        }
        for id in answer {
            self.answer(id);
        }
        for id in forward {
            self.forward_call(id);
        }
        for id in hangup {
            self.hangup(id);
        }
        for (id, digits) in dtmf {
            self.send_dtmf_to(id, &digits);
        }
        if self.calls.values().any(|c| c.connected_at.is_some()) {
            self.dirty.calls = true;
        }
    }

    // ---- sounds ----------------------------------------------------------

    fn play(&mut self, sound: Sound, kind: PlayerKind) {
        if self.engine.is_none() {
            return;
        }
        let path = if sound == Sound::Ringtone && !self.settings().ringing_sound.is_empty() {
            PathBuf::from(&self.settings().ringing_sound)
        } else {
            sounds::ensure(&self.paths.cache_dir, sound)
        };
        let level = if kind == PlayerKind::Ring { self.settings().volume_ring as f32 / 100.0 } else { 1.0 };
        match Engine::play_file(&path.to_string_lossy(), sound.loops(), level) {
            Ok(id) => self.players.push((id, kind)),
            Err(e) => eprintln!("kurzwahl: cannot play {}: {e}", path.display()),
        }
    }

    fn stop_players(&mut self, kind: PlayerKind) {
        self.players.retain(|(id, k)| {
            if *k == kind {
                Engine::stop_player(*id);
                false
            } else {
                true
            }
        });
    }

    fn has_player(&self, kind: PlayerKind) -> bool {
        self.players.iter().any(|(_, k)| *k == kind)
    }

    /// Plays the ringtone while any call is ringing (call-waiting tone when already talking).
    fn update_ringing(&mut self) {
        let ringing = !self.settings().dnd && self.calls.values().any(|c| c.ringing());
        let talking = self.calls.values().any(|c| c.answered && c.state != INV_DISCONNECTED);
        if ringing && !self.has_player(PlayerKind::Ring) {
            self.route_audio();
            self.play(if talking { Sound::CallWaiting } else { Sound::Ringtone }, PlayerKind::Ring);
        } else if !ringing && self.has_player(PlayerKind::Ring) {
            self.stop_players(PlayerKind::Ring);
            self.route_audio();
        }
    }

    /// Local ringback for outgoing calls that are alerting without early media.
    fn update_ringback(&mut self) {
        let want = self
            .calls
            .values()
            .any(|c| !c.incoming && c.state == INV_EARLY && c.last_status == 180 && c.media_status != MEDIA_ACTIVE);
        if want && !self.has_player(PlayerKind::Ringback) {
            self.play(Sound::Ringback, PlayerKind::Ringback);
        } else if !want && self.has_player(PlayerKind::Ringback) {
            self.stop_players(PlayerKind::Ringback);
        }
    }

    /// Uses the ring device while only ringing, the call device otherwise.
    fn route_audio(&mut self) {
        if self.engine.is_none() {
            return;
        }
        let s = &self.config.settings;
        let talking = self.calls.values().any(|c| !c.hidden && (c.answered || !c.incoming));
        let ringing_only = !talking && self.calls.values().any(|c| c.ringing());
        let playback = if ringing_only && !s.audio_ring_device.is_empty() {
            &s.audio_ring_device
        } else {
            &s.audio_output_device
        };
        Engine::set_sound_devices(&s.audio_input_device, playback);
        Engine::set_input_volume(s.volume_input, self.mic_muted, s.mic_amplification);
    }

    pub fn refresh_devices(&mut self) {
        if self.engine.is_some() {
            Engine::refresh_devices();
            self.route_audio();
            self.dirty.settings = true;
        }
    }

    // ---- calls JSON ------------------------------------------------------

    pub fn calls_json(&self) -> String {
        let now = Instant::now();
        let list: Vec<_> = self
            .calls
            .values()
            .filter(|c| !c.hidden && c.state != INV_DISCONNECTED)
            .map(|c| {
                json!({
                    "id": c.id,
                    "number": c.number,
                    "name": c.name,
                    "state": c.state_key(),
                    "stateText": c.state_text,
                    "incoming": c.incoming,
                    "ringing": c.ringing(),
                    "duration": c.connected_at.map(|t| now.duration_since(t).as_secs()).unwrap_or(0),
                    "hold": c.media_status == MEDIA_LOCAL_HOLD,
                    "remoteHold": c.media_status == MEDIA_REMOTE_HOLD,
                    "conference": c.in_conference,
                    "recording": c.recorder != INVALID,
                    "secure": c.secure,
                    "info": c.info,
                    "consult": c.consult_for.is_some(),
                    "autoAnswerIn": c.auto_answer_at.map(|t| t.saturating_duration_since(now).as_secs()),
                })
            })
            .collect();
        serde_json::to_string(&list).unwrap_or_default()
    }

    pub fn has_calls(&self) -> bool {
        self.calls.values().any(|c| !c.hidden && c.state != INV_DISCONNECTED)
    }

    // ---- history ---------------------------------------------------------

    fn record_call(&mut self, call_id: i32) {
        let Some(c) = self.calls.get(&call_id) else { return };
        let Some(log) = self.call_log.as_ref() else { return };
        let kind = if !c.incoming {
            calllog::CALL_OUTGOING
        } else if c.answered {
            calllog::CALL_INCOMING
        } else if c.info == "Answered elsewhere" {
            calllog::CALL_ANSWERED_ELSEWHERE
        } else {
            calllog::CALL_MISSED
        };
        let duration = c.connected_at.map(|t| t.elapsed().as_secs() as i64).unwrap_or(0);
        let mut info = c.info.clone();
        if c.state == INV_DISCONNECTED && !c.answered && c.last_status >= 300 && c.last_status != 487 && info.is_empty() {
            info = c.state_text.clone();
        }
        let call_key = if c.sip_call_id.is_empty() { format!("local-{}-{}", c.created, c.id) } else { c.sip_call_id.clone() };
        let rec = CallRecord {
            id: 0,
            call_id: call_key,
            number: c.number.clone(),
            name: c.name.clone(),
            kind,
            time: c.created,
            duration,
            info,
        };
        if let Err(e) = log.upsert(&rec) {
            eprintln!("kurzwahl: cannot save call: {e}");
        }
        self.reload_history();
    }

    fn reload_history(&mut self) {
        if let Some(log) = &self.call_log {
            self.history = log.all().unwrap_or_default();
        }
        self.dirty.history = true;
    }

    pub fn history_json(&self) -> String {
        let list: Vec<_> = self
            .history
            .iter()
            .map(|r| {
                let name = if r.name.is_empty() { self.lookup_name(&r.number).unwrap_or_default() } else { r.name.clone() };
                json!({
                    "id": r.id, "number": r.number, "name": name, "type": r.kind,
                    "time": r.time, "duration": r.duration, "info": r.info,
                })
            })
            .collect();
        serde_json::to_string(&list).unwrap_or_default()
    }

    pub fn delete_history(&mut self, id: i64) {
        if let Some(log) = &self.call_log {
            let _ = log.delete(id);
        }
        self.reload_history();
    }

    pub fn clear_history(&mut self) {
        if let Some(log) = &self.call_log {
            let _ = log.clear();
        }
        self.reload_history();
    }

    pub fn export_history(&mut self, path: &str) {
        if let Some(log) = &self.call_log {
            match log.export_csv(std::path::Path::new(path)) {
                Ok(()) => self.notify("Export", &format!("Call history saved to {path}")),
                Err(e) => self.notify("Export failed", &e.to_string()),
            }
        }
    }

    pub fn import_history(&mut self, path: &str) {
        let res = self.call_log.as_ref().map(|log| log.import_from(std::path::Path::new(path)));
        match res {
            Some(Ok(n)) => self.notify("Import", &format!("{n} calls imported")),
            Some(Err(e)) => self.notify("Import failed", &e.to_string()),
            None => {}
        }
        self.reload_history();
    }

    // ---- contacts --------------------------------------------------------

    pub fn lookup_name(&self, number: &str) -> Option<String> {
        if number.is_empty() {
            return None;
        }
        let key = sipuri::sanitize_number(number);
        self.contacts
            .iter()
            .find(|c| {
                let cn = SipUri::parse(&c.number).number();
                cn == number || sipuri::sanitize_number(&cn) == key || c.number == number
            })
            .map(|c| c.display_name().to_string())
            .filter(|n| !n.is_empty())
    }

    pub fn contacts_json(&self) -> String {
        let mut sorted: Vec<&Contact> = self.contacts.iter().collect();
        sorted.sort_by(|a, b| {
            b.starred.cmp(&a.starred).then_with(|| a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase()))
        });
        let list: Vec<_> = sorted
            .into_iter()
            .map(|c| {
                let key = SipUri::parse(&c.number).number();
                let (p, text) = if c.presence {
                    self.presence.get(&key).cloned().unwrap_or((Presence::Unknown, String::new()))
                } else {
                    (Presence::Unknown, String::new())
                };
                let mut v = serde_json::to_value(c).unwrap_or_default();
                v["presenceState"] = json!(if c.presence { p.as_str() } else { "" });
                v["presenceText"] = json!(text);
                v
            })
            .collect();
        serde_json::to_string(&list).unwrap_or_default()
    }

    pub fn shortcuts_json(&self) -> String {
        let list: Vec<_> = self
            .config
            .shortcuts
            .iter()
            .map(|s| {
                let key = SipUri::parse(&s.number).number();
                let p = if s.presence {
                    self.presence.get(&key).map(|(p, _)| p.as_str()).unwrap_or("unknown")
                } else {
                    ""
                };
                let mut v = serde_json::to_value(s).unwrap_or_default();
                v["presenceState"] = json!(p);
                v
            })
            .collect();
        serde_json::to_string(&list).unwrap_or_default()
    }

    /// Adds or replaces the contact whose number is `old_number` (empty for new).
    pub fn save_contact(&mut self, contact: Contact, old_number: &str) {
        if contact.number.trim().is_empty() {
            self.notify("Contacts", "A contact needs a number");
            return;
        }
        let key = if old_number.is_empty() { contact.number.clone() } else { old_number.to_string() };
        match self.contacts.iter_mut().find(|c| c.number == key) {
            Some(existing) => *existing = contact,
            None => self.contacts.push(contact),
        }
        self.persist_contacts();
    }

    pub fn delete_contact(&mut self, number: &str) {
        self.contacts.retain(|c| c.number != number);
        self.persist_contacts();
    }

    pub fn toggle_star(&mut self, number: &str) {
        if let Some(c) = self.contacts.iter_mut().find(|c| c.number == number) {
            c.starred = !c.starred;
        }
        self.persist_contacts();
    }

    fn persist_contacts(&mut self) {
        if let Err(e) = contacts::save(&self.paths.contacts_file(), &self.contacts) {
            self.notify("Contacts", &format!("Could not save contacts: {e}"));
        }
        self.subscribe_presence();
        self.dirty.contacts = true;
        self.dirty.history = true;
    }

    pub fn import_contacts(&mut self, path: &str) {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                self.notify("Import failed", &e.to_string());
                return;
            }
        };
        let imported = if path.to_lowercase().ends_with(".xml") { contacts::parse_xml(&text) } else { contacts::parse_csv(&text) };
        let mut added = 0;
        for c in imported {
            if !self.contacts.iter().any(|e| e.number == c.number) {
                self.contacts.push(c);
                added += 1;
            }
        }
        self.persist_contacts();
        self.notify("Import", &format!("{added} contacts imported"));
    }

    pub fn export_contacts(&mut self, path: &str) {
        let data = if path.to_lowercase().ends_with(".xml") { contacts::to_xml(&self.contacts) } else { contacts::to_csv(&self.contacts) };
        match std::fs::write(path, data) {
            Ok(()) => self.notify("Export", &format!("Contacts saved to {path}")),
            Err(e) => self.notify("Export failed", &e.to_string()),
        }
    }

    /// Subscribes to presence of contacts and shortcuts flagged for it.
    fn subscribe_presence(&mut self) {
        if self.engine.is_none() {
            return;
        }
        Engine::remove_all_buddies();
        self.presence.clear();
        let mut numbers: Vec<String> = self.contacts.iter().filter(|c| c.presence).map(|c| c.number.clone()).collect();
        if self.settings().enable_shortcuts {
            numbers.extend(self.config.shortcuts.iter().filter(|s| s.presence).map(|s| s.number.clone()));
        }
        numbers.sort();
        numbers.dedup();
        for number in numbers {
            if let Ok((_, uri, _)) = self.resolve_destination(&number, false) {
                let _ = Engine::add_buddy(uri.trim_start_matches('<').trim_end_matches('>'));
            }
        }
        self.dirty.contacts = true;
    }

    /// Imports a MicroSIP.ini (settings, accounts, shortcuts).
    pub fn import_microsip_ini(&mut self, path: &str) {
        let ini = crate::core::settings::Ini::load(std::path::Path::new(path));
        if !ini.has_section("Settings") && !ini.has_section("Account1") {
            self.notify("Import failed", "This file does not look like a MicroSIP.ini");
            return;
        }
        let mut imported = Config::from_ini(&ini);
        let dropped = drop_windows_values(&mut imported.settings);
        let missing_pw = imported.accounts.iter().any(|a| a.password.is_empty() && !a.username.is_empty());
        self.config = imported;
        self.save_config();
        self.restart();
        self.dirty = Dirty::all();
        let mut text = String::from("Settings imported.");
        if missing_pw {
            text.push_str(" MicroSIP stores passwords encrypted, so please re-enter them in the account settings.");
        }
        if !dropped.is_empty() {
            text.push_str(&format!(" Windows-specific values were reset: {}.", dropped.join(", ")));
        }
        self.notify("Import", &text);
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Clears values from a Windows MicroSIP.ini that cannot work here: file paths,
/// sound device names and hook commands. Returns the names of what was reset.
fn drop_windows_values(s: &mut Settings) -> Vec<&'static str> {
    let is_windows_path = |p: &str| p.contains('\\') || p.as_bytes().get(1) == Some(&b':');
    let mut dropped = Vec::new();
    if is_windows_path(&s.ringing_sound) {
        s.ringing_sound.clear();
        dropped.push("ringtone");
    }
    if is_windows_path(&s.recording_path) {
        s.recording_path.clear();
        dropped.push("recording folder");
    }
    // Windows device names never match ALSA/PipeWire ones.
    let devices = [&mut s.audio_input_device, &mut s.audio_output_device, &mut s.audio_ring_device];
    if devices.iter().any(|d| !d.is_empty()) {
        devices.into_iter().for_each(String::clear);
        dropped.push("audio devices");
    }
    let hooks = [
        &mut s.cmd_outgoing_call,
        &mut s.cmd_incoming_call,
        &mut s.cmd_call_ring,
        &mut s.cmd_call_answer,
        &mut s.cmd_call_busy,
        &mut s.cmd_call_start,
        &mut s.cmd_call_end,
    ];
    if hooks.iter().any(|h| !h.is_empty()) {
        hooks.into_iter().for_each(String::clear);
        dropped.push("event commands");
    }
    dropped
}

/// Settings whose change requires recreating the pjsua instance.
fn settings_need_restart(a: &Settings, b: &Settings) -> bool {
    a.rport != b.rport
        || a.source_port != b.source_port
        || a.rtp_port_min != b.rtp_port_min
        || a.rtp_port_max != b.rtp_port_max
        || a.dns_srv != b.dns_srv
        || a.dns_srv_ns != b.dns_srv_ns
        || a.stun != b.stun
        || a.enable_stun != b.enable_stun
        || a.vad != b.vad
        || a.ec != b.ec
        || a.opus_stereo != b.opus_stereo
        || a.audio_codecs != b.audio_codecs
        || a.user_agent != b.user_agent
        || a.enable_log != b.enable_log
        || a.enable_local_account != b.enable_local_account
}

/// Runs a user-configured hook (`cmdIncomingCall` etc.) with the number as its argument.
fn run_hook(cmd: &str, number: &str) {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return;
    }
    let res = std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("{cmd} \"$1\""))
        .arg("kurzwahl-hook")
        .arg(number)
        .stdin(std::process::Stdio::null())
        .spawn();
    if let Err(e) = res {
        eprintln!("kurzwahl: hook `{cmd}` failed: {e}");
    }
}

/// `YYYY-MM-DD HH-MM-SS` in UTC, for recording file names.
fn format_stamp(t: i64) -> String {
    let secs = t.rem_euclid(86400);
    let days = t.div_euclid(86400);
    // Civil-from-days (Howard Hinnant).
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}-{:02}-{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp() {
        assert_eq!(format_stamp(0), "1970-01-01 00-00-00");
        assert_eq!(format_stamp(1_700_000_000), "2023-11-14 22-13-20");
    }

    /// Every `key: "…"` used by the settings dialog must be a field of `Settings`,
    /// otherwise the value would be silently dropped on save.
    #[test]
    fn qml_setting_keys_exist() {
        let json = serde_json::to_value(Settings::default()).unwrap();
        let qml = include_str!("../../qml/SettingsDialog.qml");
        let re = regex::Regex::new(r#"key: "([A-Za-z]+)""#).unwrap();
        let mut n = 0;
        for cap in re.captures_iter(qml) {
            assert!(json.get(&cap[1]).is_some(), "unknown settings key in QML: {}", &cap[1]);
            n += 1;
        }
        assert!(n > 40);
    }

    #[test]
    fn qml_account_keys_exist() {
        let json = serde_json::to_value(Account::default()).unwrap();
        let qml = include_str!("../../qml/AccountDialog.qml");
        let start = qml.find("const a = {").unwrap();
        let block = &qml[start..start + qml[start..].find("};").unwrap()];
        let re = regex::Regex::new(r"(?m)^\s+([A-Za-z]+):").unwrap();
        let mut n = 0;
        for cap in re.captures_iter(block) {
            assert!(json.get(&cap[1]).is_some(), "unknown account key in QML: {}", &cap[1]);
            n += 1;
        }
        assert_eq!(n, 22);
    }

    #[test]
    fn windows_values_dropped() {
        let mut s = Settings {
            ringing_sound: r"C:\Users\me\ring.wav".into(),
            recording_path: "D:/Rec".into(),
            audio_output_device: "Speakers (Realtek)".into(),
            cmd_call_end: "notepad.exe".into(),
            ..Default::default()
        };
        let dropped = drop_windows_values(&mut s);
        assert_eq!(dropped.len(), 4);
        assert!(s.ringing_sound.is_empty() && s.recording_path.is_empty());
        assert!(s.audio_output_device.is_empty() && s.cmd_call_end.is_empty());
        let mut clean = Settings::default();
        assert!(drop_windows_values(&mut clean).is_empty());
    }

    #[test]
    fn restart_detection() {
        let a = Settings::default();
        let mut b = a.clone();
        b.dnd = true;
        assert!(!settings_need_restart(&a, &b));
        b.source_port = 5070;
        assert!(settings_need_restart(&a, &b));
    }
}
