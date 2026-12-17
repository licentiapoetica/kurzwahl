//! Settings and accounts, stored as an INI file that uses MicroSIP's section and
//! key names (`[Settings]`, `[Account1]`, `[Shortcuts]`), so an existing
//! `MicroSIP.ini` can be imported as-is.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const APP_NAME: &str = "Kurzwahl";
pub const APP_ID: &str = "kurzwahl";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_CODECS: &str = "opus/48000/2 G722/16000/1 PCMA/8000/1 PCMU/8000/1";

/// Minimal ordered INI document.
#[derive(Debug, Default, Clone)]
pub struct Ini {
    sections: Vec<(String, Vec<(String, String)>)>,
}

impl Ini {
    pub fn parse(text: &str) -> Ini {
        let mut ini = Ini::default();
        let mut current: Option<usize> = None;
        for line in text.lines() {
            let line = line.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                ini.sections.push((name.to_string(), Vec::new()));
                current = Some(ini.sections.len() - 1);
            } else if let (Some(idx), Some((k, v))) = (current, line.split_once('=')) {
                ini.sections[idx].1.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
        ini
    }

    pub fn load(path: &Path) -> Ini {
        // MicroSIP writes UTF-16LE when non-ASCII text is present.
        match fs::read(path) {
            Ok(bytes) if bytes.starts_with(&[0xff, 0xfe]) => {
                let (pairs, _) = bytes[2..].as_chunks::<2>();
                let units: Vec<u16> = pairs.iter().map(|c| u16::from_le_bytes(*c)).collect();
                Ini::parse(&String::from_utf16_lossy(&units))
            }
            Ok(bytes) => Ini::parse(&String::from_utf8_lossy(&bytes)),
            Err(_) => Ini::default(),
        }
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections
            .iter()
            .find(|(s, _)| s.eq_ignore_ascii_case(section))
            .and_then(|(_, kv)| kv.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)))
            .map(|(_, v)| v.as_str())
    }

    pub fn has_section(&self, section: &str) -> bool {
        self.sections.iter().any(|(s, _)| s.eq_ignore_ascii_case(section))
    }

    pub fn set(&mut self, section: &str, key: &str, value: impl ToString) {
        let idx = match self.sections.iter().position(|(s, _)| s == section) {
            Some(i) => i,
            None => {
                self.sections.push((section.to_string(), Vec::new()));
                self.sections.len() - 1
            }
        };
        let kv = &mut self.sections[idx].1;
        let value = value.to_string().replace(['\r', '\n'], " ");
        match kv.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = value,
            None => kv.push((key.to_string(), value)),
        }
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (name, kv) in &self.sections {
            out.push_str(&format!("[{name}]\n"));
            for (k, v) in kv {
                out.push_str(&format!("{k}={v}\n"));
            }
            out.push('\n');
        }
        out
    }

    /// Writes atomically with mode 0600, since the file holds SIP passwords.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("ini.tmp");
        {
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)?;
            f.write_all(self.to_text().as_bytes())?;
            f.sync_all()?;
        }
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
        fs::rename(tmp, path)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Account {
    pub label: String,
    pub server: String,
    pub proxy: String,
    pub username: String,
    pub domain: String,
    pub port: i32,
    #[serde(rename = "authID")]
    pub auth_id: String,
    pub password: String,
    pub display_name: String,
    pub dialing_prefix: String,
    pub dial_plan: String,
    pub hide_cid: bool,
    pub voicemail_number: String,
    /// "", "optional", "mandatory", "dtls", "dtls-sdes"
    pub srtp: String,
    /// "udp", "tcp", "tls"
    pub transport: String,
    pub public_addr: String,
    pub register_refresh: i32,
    pub keep_alive: i32,
    pub publish: bool,
    pub ice: bool,
    pub allow_rewrite: bool,
    pub disable_session_timer: bool,
}

impl Default for Account {
    fn default() -> Self {
        Account {
            label: String::new(),
            server: String::new(),
            proxy: String::new(),
            username: String::new(),
            domain: String::new(),
            port: 0,
            auth_id: String::new(),
            password: String::new(),
            display_name: String::new(),
            dialing_prefix: String::new(),
            dial_plan: String::new(),
            hide_cid: false,
            voicemail_number: String::new(),
            srtp: String::new(),
            transport: "udp".into(),
            public_addr: String::new(),
            register_refresh: 300,
            keep_alive: 15,
            publish: false,
            ice: false,
            allow_rewrite: false,
            disable_session_timer: false,
        }
    }
}

impl Account {
    /// The label shown in menus.
    pub fn title(&self) -> String {
        if !self.label.is_empty() {
            self.label.clone()
        } else if !self.domain.is_empty() {
            format!("{}@{}", self.username, self.domain)
        } else {
            self.username.clone()
        }
    }

    pub fn effective_display_name(&self) -> String {
        if self.hide_cid {
            "Anonymous".into()
        } else {
            self.display_name.clone()
        }
    }

    /// Fills in the domain from the SIP server when it was left empty. Without a
    /// domain the account's identity would be a bare `sip:user`, which registrars
    /// such as the FRITZ!Box silently ignore.
    pub fn normalize(&mut self) {
        self.server = self.server.trim().to_string();
        self.domain = self.domain.trim().to_string();
        if self.domain.is_empty() && !self.server.is_empty() {
            let server = self.server.strip_prefix("sip:").or_else(|| self.server.strip_prefix("sips:"));
            let server = server.unwrap_or(&self.server);
            self.domain = server.split(';').next().unwrap_or_default().to_string();
        }
    }

    /// Same user on the same server: saving it again should update, not add.
    pub fn same_identity(&self, other: &Account) -> bool {
        self.username == other.username && self.server == other.server && self.domain == other.domain
    }

    pub fn is_configured(&self) -> bool {
        !self.username.is_empty() || !self.domain.is_empty()
    }

    fn load(ini: &Ini, section: &str) -> Account {
        let d = Account::default();
        let s = |k: &str| ini.get(section, k).unwrap_or("").to_string();
        let i = |k: &str, def: i32| ini.get(section, k).and_then(|v| v.parse().ok()).unwrap_or(def);
        let b = |k: &str| ini.get(section, k) == Some("1");
        // MicroSIP encrypts the password when `passwordSize` is present; that
        // cannot be decoded here, so such passwords must be re-entered.
        let password = if ini.get(section, "passwordSize").is_some() {
            String::new()
        } else {
            s("password")
        };
        let transport = s("transport");
        Account {
            label: s("label"),
            server: s("server"),
            proxy: s("proxy"),
            username: s("username"),
            domain: s("domain"),
            port: i("port", 0),
            auth_id: s("authID"),
            password,
            display_name: s("displayName"),
            dialing_prefix: s("dialingPrefix"),
            dial_plan: s("dialPlan"),
            hide_cid: b("hideCID"),
            voicemail_number: s("voicemailNumber"),
            srtp: s("SRTP"),
            transport: if transport.is_empty() { d.transport } else { transport },
            public_addr: s("publicAddr"),
            register_refresh: i("registerRefresh", d.register_refresh),
            keep_alive: i("keepAlive", d.keep_alive),
            publish: b("publish"),
            ice: b("ICE"),
            allow_rewrite: b("allowRewrite"),
            disable_session_timer: b("disableSessionTimer"),
        }
    }

    fn save(&self, ini: &mut Ini, section: &str) {
        let b = |v: bool| if v { "1" } else { "0" };
        ini.set(section, "label", &self.label);
        ini.set(section, "server", &self.server);
        ini.set(section, "proxy", &self.proxy);
        ini.set(section, "username", &self.username);
        ini.set(section, "domain", &self.domain);
        ini.set(section, "port", self.port);
        ini.set(section, "authID", &self.auth_id);
        ini.set(section, "password", &self.password);
        ini.set(section, "displayName", &self.display_name);
        ini.set(section, "dialingPrefix", &self.dialing_prefix);
        ini.set(section, "dialPlan", &self.dial_plan);
        ini.set(section, "hideCID", b(self.hide_cid));
        ini.set(section, "voicemailNumber", &self.voicemail_number);
        ini.set(section, "transport", &self.transport);
        ini.set(section, "publicAddr", &self.public_addr);
        ini.set(section, "SRTP", &self.srtp);
        ini.set(section, "registerRefresh", self.register_refresh);
        ini.set(section, "keepAlive", self.keep_alive);
        ini.set(section, "publish", b(self.publish));
        ini.set(section, "ICE", b(self.ice));
        ini.set(section, "allowRewrite", b(self.allow_rewrite));
        ini.set(section, "disableSessionTimer", b(self.disable_session_timer));
    }
}

/// A speed-dial button. Encoded as `label;number;type;number2;presence;label2`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Shortcut {
    pub label: String,
    pub number: String,
    /// call, message, dtmf, transfer, attendedTransfer, conference, ...
    #[serde(rename = "type")]
    pub kind: String,
    pub number2: String,
    pub presence: bool,
    pub label2: String,
}

impl Shortcut {
    pub fn decode(s: &str) -> Shortcut {
        let parts: Vec<&str> = s.split(';').collect();
        let get = |i: usize| parts.get(i).map(|s| s.to_string()).unwrap_or_default();
        Shortcut {
            label: get(0),
            number: get(1),
            kind: if parts.len() > 2 { get(2) } else { "call".into() },
            number2: get(3),
            presence: get(4) == "1",
            label2: get(5),
        }
    }

    pub fn encode(&self) -> String {
        format!(
            "{};{};{};{};{};{}",
            self.label,
            self.number,
            self.kind,
            self.number2,
            if self.presence { 1 } else { 0 },
            self.label2
        )
    }
}

macro_rules! settings_struct {
    ($( $(#[$meta:meta])* $field:ident : $ty:ty = $key:literal, $default:expr; )*) => {
        /// Global preferences (`[Settings]` section).
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase", default)]
        pub struct Settings {
            $( $(#[$meta])* pub $field: $ty, )*
        }

        impl Default for Settings {
            fn default() -> Self {
                Settings { $( $field: $default, )* }
            }
        }

        impl Settings {
            fn load_section(ini: &Ini) -> Settings {
                let d = Settings::default();
                Settings {
                    $( $field: match ini.get("Settings", $key) {
                        Some(v) => IniValue::from_ini(v, &d.$field),
                        None => d.$field.clone(),
                    }, )*
                }
            }

            fn save_section(&self, ini: &mut Ini) {
                $( ini.set("Settings", $key, IniValue::to_ini(&self.$field)); )*
            }
        }
    };
}

trait IniValue: Sized {
    fn from_ini(v: &str, default: &Self) -> Self;
    fn to_ini(&self) -> String;
}

impl IniValue for String {
    fn from_ini(v: &str, _: &Self) -> Self {
        v.to_string()
    }
    fn to_ini(&self) -> String {
        self.clone()
    }
}

impl IniValue for i32 {
    fn from_ini(v: &str, default: &Self) -> Self {
        v.parse().unwrap_or(*default)
    }
    fn to_ini(&self) -> String {
        self.to_string()
    }
}

impl IniValue for bool {
    fn from_ini(v: &str, default: &Self) -> Self {
        match v {
            "" => *default,
            v => v.parse::<i32>().map(|n| n != 0).unwrap_or(*default),
        }
    }
    fn to_ini(&self) -> String {
        if *self { "1" } else { "0" }.into()
    }
}

settings_struct! {
    account_id: i32 = "accountId", 0;
    ringing_sound: String = "ringingSound", String::new();
    /// Look of the main window: "" (system style), "sketch" (hand-drawn dial pad) or
    /// "retro" (monochrome candybar phone).
    skin: String = "skin", String::new();
    volume_ring: i32 = "volumeRing", 100;
    audio_ring_device: String = "audioRingDevice", String::new();
    audio_output_device: String = "audioOutputDevice", String::new();
    audio_input_device: String = "audioInputDevice", String::new();
    mic_amplification: bool = "micAmplification", false;
    sw_level_adjustment: bool = "swLevelAdjustment", false;
    audio_codecs: String = "audioCodecs", DEFAULT_CODECS.into();
    vad: bool = "VAD", false;
    ec: bool = "EC", true;
    force_codec: bool = "forceCodec", false;
    opus_stereo: bool = "opusStereo", false;
    /// Off by default: SIP MESSAGE chat is rarely used, and also hides the Chat tab.
    disable_messaging: bool = "disableMessaging", true;
    show_contacts_tab: bool = "showContactsTab", true;
    show_calls_tab: bool = "showCallsTab", true;
    rport: bool = "rport", true;
    source_port: i32 = "sourcePort", 0;
    rtp_port_min: i32 = "rtpPortMin", 0;
    rtp_port_max: i32 = "rtpPortMax", 0;
    dns_srv_ns: String = "dnsSrvNs", String::new();
    dns_srv: bool = "dnsSrv", false;
    stun: String = "STUN", String::new();
    enable_stun: bool = "enableSTUN", false;
    recording_path: String = "recordingPath", String::new();
    auto_recording: bool = "autoRecording", false;
    recording_button: bool = "recordingButton", true;
    button_ac: bool = "buttonAC", true;
    button_conf: bool = "buttonCONF", true;
    /// 0 auto, 1 in-band, 2 RFC 2833, 3 SIP INFO
    dtmf_method: i32 = "DTMFMethod", 0;
    /// "button", "all", "header", ""
    auto_answer: String = "autoAnswer", "button".into();
    auto_answer_delay: i32 = "autoAnswerDelay", 0;
    auto_answer_number: String = "autoAnswerNumber", String::new();
    /// "button", "all", ""
    forwarding: String = "forwarding", "button".into();
    forwarding_number: String = "forwardingNumber", String::new();
    forwarding_delay: i32 = "forwardingDelay", 0;
    feature_code_cp: String = "featureCodeCP", "**".into();
    feature_code_bt: String = "featureCodeBT", "##".into();
    feature_code_at: String = "featureCodeAT", "*2".into();
    enable_feature_code_cp: bool = "enableFeatureCodeCP", true;
    enable_feature_code_bt: bool = "enableFeatureCodeBT", false;
    enable_feature_code_at: bool = "enableFeatureCodeAT", false;
    /// "all", "user", "domain", "remotedomain", "userdomain", "". MicroSIP's "button"
    /// (reject while do not disturb is on) acts as "": do not disturb rings silently.
    deny_incoming: String = "denyIncoming", String::new();
    /// "call" or "message": what double-click / Enter does
    default_action: String = "defaultAction", String::new();
    local_dtmf: bool = "localDTMF", true;
    /// Loudness of the dial pad's local key tones, 0–100 (100 is the loudest that does not clip).
    key_tone_volume: i32 = "keyToneVolume", 40;
    enable_log: bool = "enableLog", false;
    bring_to_front_on_incoming: bool = "bringToFrontOnIncoming", true;
    enable_local_account: bool = "enableLocalAccount", false;
    call_waiting: bool = "callWaiting", true;
    user_agent: String = "userAgent", String::new();
    auto_hang_up_time: i32 = "autoHangUpTime", 0;
    max_concurrent_calls: i32 = "maxConcurrentCalls", 0;
    cmd_outgoing_call: String = "cmdOutgoingCall", String::new();
    cmd_incoming_call: String = "cmdIncomingCall", String::new();
    cmd_call_ring: String = "cmdCallRing", String::new();
    cmd_call_answer: String = "cmdCallAnswer", String::new();
    cmd_call_busy: String = "cmdCallBusy", String::new();
    cmd_call_start: String = "cmdCallStart", String::new();
    cmd_call_end: String = "cmdCallEnd", String::new();
    minimized: bool = "minimized", false;
    volume_output: i32 = "volumeOutput", 100;
    volume_input: i32 = "volumeInput", 100;
    active_tab: i32 = "activeTab", 0;
    fwd: bool = "FWD", false;
    aa: bool = "AA", false;
    dnd: bool = "DND", false;
    always_on_top: bool = "alwaysOnTop", false;
    enable_shortcuts: bool = "enableShortcuts", false;
    shortcuts_bottom: bool = "shortcutsBottom", false;
    last_call_number: String = "lastCallNumber", String::new();
    main_w: i32 = "mainW", 0;
    main_h: i32 = "mainH", 0;
}

/// Everything persisted in the INI file.
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub settings: Settings,
    /// Index 0 is `[Account1]`.
    pub accounts: Vec<Account>,
    /// The serverless peer-to-peer account (`[Settings]` keys in MicroSIP, `[AccountLocal]` here).
    pub account_local: Account,
    pub shortcuts: Vec<Shortcut>,
}

impl Config {
    pub fn from_ini(ini: &Ini) -> Config {
        let settings = Settings::load_section(ini);
        let mut settings = settings;
        let mut accounts: Vec<Account> = Vec::new();
        let mut id = 1;
        while ini.has_section(&format!("Account{id}")) {
            let mut account = Account::load(ini, &format!("Account{id}"));
            account.normalize();
            // Merge exact duplicates and keep the active selection pointing at the survivor.
            match accounts.iter().position(|a| *a == account) {
                Some(existing) => {
                    if settings.account_id == id {
                        settings.account_id = existing as i32 + 1;
                    } else if settings.account_id > id {
                        settings.account_id -= 1;
                    }
                }
                None => accounts.push(account),
            }
            id += 1;
        }
        let account_local = if ini.has_section("AccountLocal") {
            Account::load(ini, "AccountLocal")
        } else {
            Account::default()
        };
        let mut shortcuts = Vec::new();
        let mut i = 0;
        while let Some(v) = ini.get("Shortcuts", &i.to_string()) {
            let sc = Shortcut::decode(v);
            if !sc.label.is_empty() || !sc.number.is_empty() {
                shortcuts.push(sc);
            }
            i += 1;
        }
        let mut config = Config { settings, accounts, account_local, shortcuts };
        if config.settings.account_id < 0 || config.settings.account_id as usize > config.accounts.len() {
            config.settings.account_id = if config.accounts.is_empty() { 0 } else { 1 };
        }
        config
    }

    pub fn to_ini(&self) -> Ini {
        let mut ini = Ini::default();
        self.settings.save_section(&mut ini);
        for (i, acc) in self.accounts.iter().enumerate() {
            acc.save(&mut ini, &format!("Account{}", i + 1));
        }
        self.account_local.save(&mut ini, "AccountLocal");
        for (i, sc) in self.shortcuts.iter().enumerate() {
            ini.set("Shortcuts", &i.to_string(), sc.encode());
        }
        ini
    }

    pub fn load(path: &Path) -> Config {
        Config::from_ini(&Ini::load(path))
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        self.to_ini().save(path)
    }

    /// The active account (`accountId` is 1-based; 0 means "local account only").
    pub fn active_account(&self) -> Option<&Account> {
        match self.settings.account_id {
            0 => None,
            n => self.accounts.get(n as usize - 1),
        }
    }

    pub fn local_account_enabled(&self) -> bool {
        self.settings.enable_local_account || self.settings.account_id == 0
    }
}

/// XDG locations used by the application.
#[derive(Debug, Clone)]
pub struct Paths {
    pub config_file: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl Paths {
    pub fn discover() -> Paths {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        let xdg = |var: &str, fallback: &str| {
            std::env::var_os(var)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(fallback))
                .join(APP_ID)
        };
        let paths = Paths {
            config_file: xdg("XDG_CONFIG_HOME", ".config").join(format!("{APP_ID}.ini")),
            data_dir: xdg("XDG_DATA_HOME", ".local/share"),
            cache_dir: xdg("XDG_CACHE_HOME", ".cache"),
        };
        let _ = fs::create_dir_all(&paths.data_dir);
        let _ = fs::create_dir_all(&paths.cache_dir);
        paths
    }

    pub fn calls_db(&self) -> PathBuf {
        self.data_dir.join("calls.db")
    }

    pub fn contacts_file(&self) -> PathBuf {
        self.data_dir.join("Contacts.xml")
    }

    pub fn log_file(&self) -> PathBuf {
        self.data_dir.join(format!("{APP_ID}.log"))
    }

    pub fn default_recording_dir(&self) -> PathBuf {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        home.join("Recordings").join(APP_NAME)
    }
}

/// Used by the codec settings page: the order the user enabled codecs in.
pub fn parse_codec_list(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_accounts_merged_and_domain_filled() {
        let mut text = String::from("[Settings]\naccountId=4\n");
        for n in 1..=4 {
            text.push_str(&format!("[Account{n}]\nserver=192.168.178.1\nusername=kurzwahl\ndomain=\npassword=x\n"));
        }
        text.push_str("[Account5]\nserver=sip:pbx.example.com;transport=tcp\nusername=other\n");
        let config = Config::from_ini(&Ini::parse(&text));
        assert_eq!(config.accounts.len(), 2);
        assert_eq!(config.settings.account_id, 1);
        assert_eq!(config.accounts[0].domain, "192.168.178.1");
        assert_eq!(config.accounts[1].domain, "pbx.example.com");
    }

    #[test]
    fn roundtrip() {
        let mut c = Config::default();
        c.accounts.push(Account {
            username: "100".into(),
            domain: "pbx.example".into(),
            password: "secret".into(),
            ..Default::default()
        });
        c.settings.account_id = 1;
        c.settings.dnd = true;
        c.shortcuts.push(Shortcut {
            label: "Reception".into(),
            number: "200".into(),
            kind: "call".into(),
            presence: true,
            ..Default::default()
        });
        let text = c.to_ini().to_text();
        let back = Config::from_ini(&Ini::parse(&text));
        assert_eq!(back.accounts, c.accounts);
        assert_eq!(back.settings, c.settings);
        assert_eq!(back.shortcuts, c.shortcuts);
    }

    #[test]
    fn microsip_ini_import() {
        let ini = Ini::parse(
            "[Settings]\naccountId=1\nEC=0\naudioCodecs=PCMA/8000/1\nDND=1\n\
             [Account1]\nlabel=Work\nserver=sip.example.com\nusername=42\npassword=AAA\npasswordSize=3\n",
        );
        let c = Config::from_ini(&ini);
        assert_eq!(c.active_account().unwrap().label, "Work");
        assert_eq!(c.active_account().unwrap().password, "");
        assert_eq!(c.active_account().unwrap().register_refresh, 300);
        assert!(!c.settings.ec);
        assert!(c.settings.dnd);
        assert!(c.settings.call_waiting);
        assert_eq!(c.settings.audio_codecs, "PCMA/8000/1");
    }
}
