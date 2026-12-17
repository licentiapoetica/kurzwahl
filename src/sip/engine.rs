//! Safe(ish) wrapper around pjsua. Everything here runs on the UI thread, which is
//! also the thread that created pjsua; pjsua's own worker thread only runs the
//! callbacks in `callbacks.rs`.

use std::ffi::{CStr, CString};
use std::ptr;

use pjsua_sys as pj;

use super::callbacks;
use super::pipewire;
use super::events::CallInfo;
use crate::core::settings::{Account, Settings};
use crate::core::sipuri::add_transport_suffix;

pub const INVALID: i32 = -1;

pub fn status_text(status: pj::pj_status_t) -> String {
    let mut buf = [0 as std::ffi::c_char; 256];
    unsafe {
        let s = pj::pj_strerror(status, buf.as_mut_ptr(), buf.len() as _);
        pj::pj_to_string(&s)
    }
}

fn check(status: pj::pj_status_t) -> Result<(), String> {
    if status == pj::PJ_SUCCESS as pj::pj_status_t {
        Ok(())
    } else {
        Err(status_text(status))
    }
}

/// Owns the C strings referenced by `pj_str_t` values passed to pjsua.
/// `CString` keeps its bytes on the heap, so the pointers stay valid while the
/// vector grows.
#[derive(Default)]
struct Strs(Vec<CString>);

impl Strs {
    fn pj(&mut self, s: &str) -> pj::pj_str_t {
        let c = CString::new(s.replace('\0', "")).unwrap_or_default();
        let out = pj::pj_str_t {
            ptr: c.as_ptr() as *mut _,
            slen: c.as_bytes().len() as _,
        };
        self.0.push(c);
        out
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AudioDevice {
    pub id: i32,
    /// What is stored in the settings: the PipeWire `node.name`, the ALSA PCM name,
    /// or "" for the default device.
    pub key: String,
    /// Human-readable name for the settings dialog.
    pub label: String,
    /// The pjmedia device name (an ALSA PCM).
    pub name: String,
    pub driver: String,
    pub inputs: u32,
    pub outputs: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DtmfMethod {
    Auto,
    InBand,
    Rfc2833,
    SipInfo,
}

impl DtmfMethod {
    pub fn from_setting(v: i32) -> DtmfMethod {
        match v {
            1 => DtmfMethod::InBand,
            2 => DtmfMethod::Rfc2833,
            3 => DtmfMethod::SipInfo,
            _ => DtmfMethod::Auto,
        }
    }
}

pub struct Engine {
    transport_udp: i32,
    transport_udp_local: i32,
    transport_tcp: i32,
    transport_tls: i32,
    tonegen: *mut pj::pjmedia_port,
    tonegen_slot: i32,
    pool: *mut pj::pj_pool_t,
}

impl Engine {
    /// Creates, configures and starts pjsua (MicroSIP's `PJCreateRaw`).
    pub fn start(s: &Settings, local_account: bool, log_file: Option<&str>) -> Result<Engine, String> {
        unsafe {
            check(pj::pjsua_create())?;
            match Self::init(s, local_account, log_file) {
                Ok(engine) => Ok(engine),
                Err(e) => {
                    pj::pjsua_destroy();
                    Err(e)
                }
            }
        }
    }

    unsafe fn init(s: &Settings, local_account: bool, log_file: Option<&str>) -> Result<Engine, String> {
        unsafe {
            let mut strs = Strs::default();
            (*ptr::addr_of_mut!(pj::pjsip_sip_cfg_var)).endpt.disable_rport = if s.rport { 0 } else { 1 };

            let mut ua: pj::pjsua_config = std::mem::zeroed();
            let mut media: pj::pjsua_media_config = std::mem::zeroed();
            let mut log: pj::pjsua_logging_config = std::mem::zeroed();
            pj::pjsua_config_default(&mut ua);
            pj::pjsua_media_config_default(&mut media);
            pj::pjsua_logging_config_default(&mut log);

            let ua_string = if s.user_agent.is_empty() {
                format!("{}/{}", crate::core::settings::APP_NAME, crate::core::settings::APP_VERSION)
            } else {
                s.user_agent.clone()
            };
            ua.user_agent = strs.pj(&ua_string);
            callbacks::install(&mut ua.cb);
            ua.srtp_secure_signaling = 0;

            if s.enable_stun {
                for (i, srv) in split_list(&s.stun).take(ua.stun_srv.len()).enumerate() {
                    ua.stun_srv[i] = strs.pj(srv);
                    ua.stun_srv_cnt = i as u32 + 1;
                }
            }
            if s.dns_srv {
                for (i, ns) in split_list(&s.dns_srv_ns).take(ua.nameserver.len()).enumerate() {
                    ua.nameserver[i] = strs.pj(ns);
                    ua.nameserver_count = i as u32 + 1;
                }
            }

            media.enable_ice = 0;
            media.no_vad = if s.vad { 0 } else { 1 };
            media.ec_tail_len = if s.ec && !s.opus_stereo { 200 } else { 0 };
            let (rate, channels) = media_format_for_codecs(&s.audio_codecs, s.ec);
            media.clock_rate = rate;
            media.snd_clock_rate = 0;
            media.channel_count = if s.opus_stereo { 2 } else { channels };

            log.console_level = if std::env::var_os("KURZWAHL_DEBUG").is_some() { 5 } else { 1 };
            if let Some(path) = log_file {
                let _ = std::fs::rename(path, format!("{path}.1"));
                log.log_filename = strs.pj(path);
                log.level = 5;
            } else {
                log.level = log.console_level;
            }

            check(pj::pjsua_init(&ua, &log, &media))?;
            check(pj::pjsua_start())?;

            let mut engine = Engine {
                transport_udp: INVALID,
                transport_udp_local: INVALID,
                transport_tcp: INVALID,
                transport_tls: INVALID,
                tonegen: ptr::null_mut(),
                tonegen_slot: INVALID,
                pool: ptr::null_mut(),
            };
            engine.create_transports(s, local_account);
            if engine.transport_udp == INVALID && engine.transport_tcp == INVALID {
                return Err("Could not open any SIP transport (network unavailable?)".into());
            }
            engine.pool = pj::pjsua_pool_create(c"kurzwahl".as_ptr(), 1024, 1024);
            // For tests and machines without sound hardware.
            if std::env::var_os("KURZWAHL_NULL_AUDIO").is_some() {
                pj::pjsua_set_null_snd_dev();
            } else {
                Self::configure_audio_backend();
            }
            Ok(engine)
        }
    }

    unsafe fn create_transports(&mut self, s: &Settings, local: bool) {
        unsafe {
            let mut cfg: pj::pjsua_transport_config = std::mem::zeroed();
            pj::pjsua_transport_config_default(&mut cfg);
            let create = |kind: pj::pjsip_transport_type_e, port: u32, cfg: &mut pj::pjsua_transport_config| {
                cfg.port = port;
                let mut id = INVALID;
                if pj::pjsua_transport_create(kind, cfg, &mut id) == 0 { Some(id) } else { None }
            };
            let udp = pj::PJSIP_TRANSPORT_UDP;
            if s.source_port > 0 {
                self.transport_udp = create(udp, s.source_port as u32, &mut cfg)
                    .or_else(|| create(udp, 0, &mut cfg))
                    .unwrap_or(INVALID);
                if local {
                    self.transport_udp_local = if s.source_port == 5060 {
                        self.transport_udp
                    } else {
                        create(udp, 5060, &mut cfg).unwrap_or(self.transport_udp)
                    };
                }
            } else {
                if local {
                    self.transport_udp_local = create(udp, 5060, &mut cfg).unwrap_or(INVALID);
                }
                self.transport_udp = create(udp, 0, &mut cfg).unwrap_or(INVALID);
                if self.transport_udp_local == INVALID {
                    self.transport_udp_local = self.transport_udp;
                }
            }
            let tcp_port = if local { 5060 } else { 0 };
            self.transport_tcp = create(pj::PJSIP_TRANSPORT_TCP, tcp_port, &mut cfg)
                .or_else(|| create(pj::PJSIP_TRANSPORT_TCP, 0, &mut cfg))
                .unwrap_or(INVALID);
            let tls_port = if local { 5061 } else { 0 };
            self.transport_tls = create(pj::PJSIP_TRANSPORT_TLS, tls_port, &mut cfg)
                .or_else(|| create(pj::PJSIP_TRANSPORT_TLS, 0, &mut cfg))
                .unwrap_or(INVALID);
        }
    }

    pub fn transport_available(&self, transport: &str) -> bool {
        match transport {
            "tcp" => self.transport_tcp != INVALID,
            "tls" => self.transport_tls != INVALID,
            _ => self.transport_udp != INVALID,
        }
    }

    /// The transport parameter to add to URIs for this account, if any.
    pub fn uri_transport<'a>(&self, account: &'a Account) -> Option<&'a str> {
        match account.transport.as_str() {
            t @ ("tcp" | "tls") if self.transport_available(t) => Some(t),
            _ => None,
        }
    }

    /// Host of the first UDP transport, used as the domain of the local account.
    pub fn local_host(&self) -> String {
        unsafe {
            let mut info: pj::pjsua_transport_info = std::mem::zeroed();
            let id = if self.transport_udp_local != INVALID { self.transport_udp_local } else { self.transport_udp };
            if pj::pjsua_transport_get_info(id, &mut info) == 0 {
                pj::pj_to_string(&info.local_name.host)
            } else {
                String::new()
            }
        }
    }

    /// Port of MicroSIP's `PJAccountConfig` + `PJAccountAddRaw`.
    pub fn add_account(&self, account: &Account, s: &Settings, is_local: bool) -> Result<i32, String> {
        unsafe {
            let mut strs = Strs::default();
            let mut cfg: pj::pjsua_acc_config = std::mem::zeroed();
            pj::pjsua_acc_config_default(&mut cfg);
            let transport = self.uri_transport(account);

            cfg.ka_interval = account.keep_alive.max(0) as u32;
            if s.rtp_port_min > 0 {
                cfg.rtp_cfg.port = s.rtp_port_min as u32;
                if s.rtp_port_max > s.rtp_port_min {
                    cfg.rtp_cfg.port_range = (s.rtp_port_max - s.rtp_port_min) as u32;
                }
            }
            if account.disable_session_timer {
                cfg.use_timer = pj::PJSUA_SIP_TIMER_INACTIVE;
            }
            if account.register_refresh > 0 {
                cfg.reg_timeout = account.register_refresh as u32;
            }
            match account.srtp.as_str() {
                "optional" => cfg.use_srtp = pj::PJMEDIA_SRTP_OPTIONAL,
                "mandatory" => cfg.use_srtp = pj::PJMEDIA_SRTP_MANDATORY,
                "dtls-sdes" => {
                    cfg.use_srtp = pj::PJMEDIA_SRTP_MANDATORY;
                    cfg.enable_rtcp_mux = 1;
                    cfg.srtp_opt.keying_count = 2;
                    cfg.srtp_opt.keying[0] = pj::PJMEDIA_SRTP_KEYING_DTLS_SRTP;
                    cfg.srtp_opt.keying[1] = pj::PJMEDIA_SRTP_KEYING_SDES;
                }
                "dtls" => {
                    cfg.use_srtp = pj::PJMEDIA_SRTP_MANDATORY;
                    cfg.enable_rtcp_mux = 1;
                    cfg.srtp_opt.keying_count = 1;
                    cfg.srtp_opt.keying[0] = pj::PJMEDIA_SRTP_KEYING_DTLS_SRTP;
                }
                _ => cfg.use_srtp = pj::PJMEDIA_SRTP_DISABLED,
            }
            if (!s.enable_stun || s.stun.is_empty()) && !account.public_addr.is_empty() {
                cfg.rtp_cfg.public_addr = strs.pj(&account.public_addr);
            }
            cfg.ice_cfg_use = pj::PJSUA_ICE_CONFIG_USE_CUSTOM;
            cfg.ice_cfg.enable_ice = account.ice as i32;
            cfg.allow_via_rewrite = account.allow_rewrite as i32;
            cfg.allow_sdp_nat_rewrite = account.allow_rewrite as i32;
            cfg.allow_contact_rewrite = if account.allow_rewrite { 2 } else { 0 };
            cfg.contact_rewrite_method =
                (pj::PJSUA_CONTACT_REWRITE_ALWAYS_UPDATE | pj::PJSUA_CONTACT_REWRITE_UNREGISTER) as i32;
            cfg.publish_enabled = account.publish as i32;
            cfg.mwi_enabled = (!account.voicemail_number.is_empty()) as i32;

            match account.transport.as_str() {
                "tcp" if is_local && self.transport_tcp != INVALID => cfg.transport_id = self.transport_tcp,
                "tls" if is_local && self.transport_tls != INVALID => cfg.transport_id = self.transport_tls,
                "udp" | "" if is_local && self.transport_udp_local != INVALID => {
                    cfg.transport_id = self.transport_udp_local
                }
                "udp" | "" if self.transport_udp != INVALID => cfg.transport_id = self.transport_udp,
                _ => {}
            }

            let auth_user = if account.auth_id.is_empty() { &account.username } else { &account.auth_id };
            cfg.cred_count = 1;
            cfg.cred_info[0].username = strs.pj(auth_user);
            cfg.cred_info[0].realm = strs.pj("*");
            cfg.cred_info[0].scheme = strs.pj("Digest");
            cfg.cred_info[0].data_type = pj::PJSIP_CRED_DATA_PLAIN_PASSWD as i32;
            cfg.cred_info[0].data = strs.pj(&account.password);

            for (i, proxy) in account.proxy.split_whitespace().take(cfg.proxy.len()).enumerate() {
                let mut p = format!("sip:{proxy}");
                if account.port > 0 {
                    p.push_str(&format!(":{}", account.port));
                }
                cfg.proxy[i] = strs.pj(&add_transport_suffix(&p, transport));
                cfg.proxy_cnt = i as u32 + 1;
            }

            let mut id_uri = String::new();
            let display = account.effective_display_name();
            if !display.is_empty() {
                id_uri.push_str(&format!("\"{}\" ", display.replace('"', "")));
            }
            if is_local {
                let domain = if account.domain.is_empty() { self.local_host() } else { account.domain.clone() };
                if account.username.is_empty() {
                    id_uri.push_str(&format!("<sip:{domain}>"));
                } else {
                    id_uri.push_str(&format!("<sip:{}@{}>", account.username, domain));
                }
                cfg.priority -= 1;
                cfg.sip_stun_use = pj::PJSUA_STUN_USE_DISABLED;
                cfg.media_stun_use = pj::PJSUA_STUN_USE_DISABLED;
                cfg.register_on_acc_add = 0;
            } else {
                id_uri.push_str(&crate::core::sipuri::to_sip_uri(&account.username, &account.domain, None));
                if account.server.is_empty() {
                    cfg.register_on_acc_add = 0;
                } else {
                    let mut reg = format!("sip:{}", account.server);
                    if account.port > 0 && account.proxy.is_empty() && !account.server.contains(':') {
                        reg.push_str(&format!(":{}", account.port));
                    }
                    cfg.reg_uri = strs.pj(&add_transport_suffix(&reg, transport));
                }
            }
            cfg.id = strs.pj(&id_uri);

            let mut acc_id = INVALID;
            check(pj::pjsua_acc_add(&cfg, 1, &mut acc_id))?;
            Ok(acc_id)
        }
    }

    pub fn reregister(&self, acc_id: i32) {
        unsafe {
            if pj::pjsua_acc_is_valid(acc_id) != 0 {
                pj::pjsua_acc_set_registration(acc_id, 1);
            }
        }
    }

    /// Publishes presence; `busy` maps DND to the RPID "busy" activity.
    pub fn set_online_status(&self, acc_id: i32, online: bool, busy: bool) {
        unsafe {
            if pj::pjsua_acc_is_valid(acc_id) == 0 {
                return;
            }
            let mut strs = Strs::default();
            let mut el: pj::pjrpid_element = std::mem::zeroed();
            el.type_ = pj::PJRPID_ELEMENT_TYPE_PERSON;
            el.activity = if busy { pj::PJRPID_ACTIVITY_BUSY } else { pj::PJRPID_ACTIVITY_UNKNOWN };
            el.note = strs.pj(if !online { "Offline" } else if busy { "Busy" } else { "Online" });
            pj::pjsua_acc_set_online_status2(acc_id, online as i32, &el);
        }
    }

    pub fn verify_uri(uri: &str) -> bool {
        let Ok(c) = CString::new(uri) else { return false };
        uri.len() < 900 && unsafe { pj::pjsua_verify_sip_url(c.as_ptr()) } == 0
    }

    pub fn make_call(&self, acc_id: i32, uri: &str) -> Result<i32, String> {
        unsafe {
            let mut strs = Strs::default();
            let dst = strs.pj(uri);
            let mut opt: pj::pjsua_call_setting = std::mem::zeroed();
            pj::pjsua_call_setting_default(&mut opt);
            opt.aud_cnt = 1;
            opt.vid_cnt = 0;
            let mut call_id = INVALID;
            check(pj::pjsua_call_make_call(acc_id, &dst, &opt, ptr::null_mut(), ptr::null(), &mut call_id))?;
            Ok(call_id)
        }
    }

    pub fn answer(&self, call_id: i32, code: u32) -> Result<(), String> {
        unsafe {
            if code == 200 {
                let mut opt: pj::pjsua_call_setting = std::mem::zeroed();
                pj::pjsua_call_setting_default(&mut opt);
                opt.aud_cnt = 1;
                opt.vid_cnt = 0;
                check(pj::pjsua_call_answer2(call_id, &opt, code, ptr::null(), ptr::null()))
            } else {
                check(pj::pjsua_call_answer(call_id, code, ptr::null(), ptr::null()))
            }
        }
    }

    /// Forwards an incoming call with `302 Moved Temporarily` (MicroSIP's MSIP_ACTION_FORWARD).
    pub fn redirect(&self, call_id: i32, contact: &str) -> Result<(), String> {
        unsafe {
            let mut strs = Strs::default();
            let mut ci: pj::pjsua_call_info = std::mem::zeroed();
            let diversion = if pj::pjsua_call_get_info(call_id, &mut ci) == 0 {
                pj::pj_to_string(&ci.local_info)
            } else {
                String::new()
            };
            // The header list is intrusive and self-referential: keep everything boxed
            // and alive until pjsua has copied it.
            let mut msg: Box<pj::pjsua_msg_data> = Box::new(std::mem::zeroed());
            pj::pjsua_msg_data_init(&mut *msg);
            let mut contact_hdr: Box<pj::pjsip_generic_string_hdr> = Box::new(std::mem::zeroed());
            let mut diversion_hdr: Box<pj::pjsip_generic_string_hdr> = Box::new(std::mem::zeroed());
            let (mut n1, mut v1) = (strs.pj("Contact"), strs.pj(contact));
            pj::pjsip_generic_string_hdr_init2(&mut *contact_hdr, &mut n1, &mut v1);
            let list = &mut msg.hdr_list as *mut pj::pjsip_hdr as *mut pj::pj_list_type;
            pj::pj_list_insert_before(list, &mut *contact_hdr as *mut _ as *mut pj::pj_list_type);
            if !diversion.is_empty() {
                let (mut n2, mut v2) = (strs.pj("Diversion"), strs.pj(&diversion));
                pj::pjsip_generic_string_hdr_init2(&mut *diversion_hdr, &mut n2, &mut v2);
                pj::pj_list_insert_before(list, &mut *diversion_hdr as *mut _ as *mut pj::pj_list_type);
            }
            check(pj::pjsua_call_answer(call_id, 302, ptr::null(), &*msg))
        }
    }

    /// Hangs up with `code` (0 lets pjsua choose: 603 for incoming, CANCEL/BYE otherwise).
    pub fn hangup(&self, call_id: i32, code: u32, reason: Option<&str>) {
        unsafe {
            if pj::pjsua_call_is_active(call_id) == 0 {
                return;
            }
            let mut strs = Strs::default();
            let reason = reason.map(|r| strs.pj(r));
            let reason_ptr = reason.as_ref().map(|r| r as *const _).unwrap_or(ptr::null());
            pj::pjsua_call_hangup(call_id, code, reason_ptr, ptr::null());
        }
    }

    pub fn hangup_all(&self) {
        unsafe { pj::pjsua_call_hangup_all() }
    }

    pub fn hold(&self, call_id: i32) -> Result<(), String> {
        unsafe { check(pj::pjsua_call_set_hold(call_id, ptr::null())) }
    }

    pub fn unhold(&self, call_id: i32) -> Result<(), String> {
        unsafe {
            let mut opt: pj::pjsua_call_setting = std::mem::zeroed();
            pj::pjsua_call_setting_default(&mut opt);
            opt.aud_cnt = 1;
            opt.vid_cnt = 0;
            opt.flag = pj::PJSUA_CALL_UNHOLD;
            check(pj::pjsua_call_reinvite2(call_id, &opt, ptr::null()))
        }
    }

    pub fn transfer(&self, call_id: i32, uri: &str) -> Result<(), String> {
        unsafe {
            let mut strs = Strs::default();
            let dst = strs.pj(uri);
            check(pj::pjsua_call_xfer(call_id, &dst, ptr::null()))
        }
    }

    pub fn transfer_replaces(&self, call_id: i32, dest_call_id: i32) -> Result<(), String> {
        unsafe {
            check(pj::pjsua_call_xfer_replaces(
                call_id,
                dest_call_id,
                pj::PJSUA_XFER_NO_REQUIRE_REPLACES,
                ptr::null(),
            ))
        }
    }

    pub fn send_dtmf(&mut self, call_id: i32, digits: &str, method: DtmfMethod) -> Result<(), String> {
        let send = |m: pj::pjsua_dtmf_method| unsafe {
            let mut strs = Strs::default();
            let mut p: pj::pjsua_call_send_dtmf_param = std::mem::zeroed();
            pj::pjsua_call_send_dtmf_param_default(&mut p);
            p.method = m;
            p.duration = 160;
            p.digits = strs.pj(digits);
            check(pj::pjsua_call_send_dtmf(call_id, &p))
        };
        match method {
            DtmfMethod::Rfc2833 => send(pj::PJSUA_DTMF_METHOD_RFC2833),
            DtmfMethod::SipInfo => send(pj::PJSUA_DTMF_METHOD_SIP_INFO),
            DtmfMethod::InBand => self.play_tones(digits, Some(call_id), 0),
            DtmfMethod::Auto => {
                send(pj::PJSUA_DTMF_METHOD_RFC2833).or_else(|_| send(pj::PJSUA_DTMF_METHOD_SIP_INFO))
            }
        }
    }

    /// Plays DTMF tones locally (key click feedback) and, with `call`, into that call.
    /// `volume` is the tone amplitude (1–32767), or 0 for pjmedia's default.
    pub fn play_tones(&mut self, digits: &str, call: Option<i32>, volume: i16) -> Result<(), String> {
        unsafe {
            if self.tonegen.is_null() {
                let rate = 16000;
                check(pj::pjmedia_tonegen_create(self.pool, rate, 1, rate / 50, 16, 0, &mut self.tonegen))?;
                check(pj::pjsua_conf_add_port(self.pool, self.tonegen, &mut self.tonegen_slot))?;
            }
            let slot = self.tonegen_slot;
            pj::pjsua_conf_connect(slot, 0);
            if let Some(call) = call {
                let port = pj::pjsua_call_get_conf_port(call);
                if port != INVALID {
                    pj::pjsua_conf_connect(slot, port);
                }
            }
            let tones: Vec<pj::pjmedia_tone_digit> = digits
                .chars()
                .filter(|c| c.is_ascii_digit() || matches!(c, '*' | '#' | 'A'..='D' | 'a'..='d'))
                .map(|c| pj::pjmedia_tone_digit {
                    digit: c.to_ascii_uppercase() as std::ffi::c_char,
                    on_msec: 160,
                    off_msec: 50,
                    volume,
                })
                .collect();
            if tones.is_empty() {
                return Ok(());
            }
            check(pj::pjmedia_tonegen_play_digits(self.tonegen, tones.len() as u32, tones.as_ptr(), 0))
        }
    }

    /// Disconnects the tone generator once it has finished, so an idle sound
    /// device can be closed again.
    pub fn release_idle_tones(&mut self) {
        unsafe {
            if self.tonegen.is_null() || pj::pjmedia_tonegen_is_busy(self.tonegen) != 0 {
                return;
            }
            let mut sinks = [0 as pj::pjsua_conf_port_id; 64];
            let mut count = sinks.len() as u32;
            let mut info: pj::pjsua_conf_port_info = std::mem::zeroed();
            if pj::pjsua_conf_get_port_info(self.tonegen_slot, &mut info) == 0 {
                count = count.min(info.listener_cnt);
                sinks[..count as usize].copy_from_slice(&info.listeners[..count as usize]);
                for sink in &sinks[..count as usize] {
                    pj::pjsua_conf_disconnect(self.tonegen_slot, *sink);
                }
            }
        }
    }

    pub fn call_info(call_id: i32) -> Option<CallInfo> {
        unsafe {
            let mut ci: pj::pjsua_call_info = std::mem::zeroed();
            if pj::pjsua_call_get_info(call_id, &mut ci) != 0 {
                return None;
            }
            let mut secure = false;
            for m in &ci.media[..(ci.media_cnt as usize).min(ci.media.len())] {
                if m.type_ == pj::PJMEDIA_TYPE_AUDIO && m.status == pj::PJSUA_CALL_MEDIA_ACTIVE {
                    let mut tinfo: pj::pjmedia_transport_info = std::mem::zeroed();
                    if pj::pjsua_call_get_med_transport_info(call_id, m.index, &mut tinfo) == 0 {
                        for spc in tinfo.spc_info.iter().take(tinfo.specific_info_cnt as usize) {
                            if spc.type_ == pj::PJMEDIA_TRANSPORT_TYPE_SRTP {
                                // pjmedia_srtp_info.active is the first field of the buffer.
                                let active = *(spc.buffer.as_ptr() as *const pj::pj_bool_t);
                                secure |= active != 0;
                            }
                        }
                    }
                }
            }
            Some(CallInfo {
                id: ci.id,
                incoming: ci.role == pj::PJSIP_ROLE_UAS,
                local_info: pj::pj_to_string(&ci.local_info),
                remote_info: pj::pj_to_string(&ci.remote_info),
                sip_call_id: pj::pj_to_string(&ci.call_id),
                state: ci.state,
                state_text: pj::pj_to_string(&ci.state_text),
                last_status: ci.last_status as i32,
                last_status_text: pj::pj_to_string(&ci.last_status_text),
                media_status: ci.media_status,
                conf_slot: ci.conf_slot,
                connect_duration: ci.connect_duration.sec as i64,
                secure,
            })
        }
    }

    pub fn calls() -> Vec<i32> {
        unsafe {
            let mut ids = [0 as pj::pjsua_call_id; 64];
            let mut count = ids.len() as u32;
            if pj::pjsua_enum_calls(ids.as_mut_ptr(), &mut count) != 0 {
                return Vec::new();
            }
            ids[..count as usize].to_vec()
        }
    }

    pub fn call_conf_port(call_id: i32) -> i32 {
        unsafe { pj::pjsua_call_get_conf_port(call_id) }
    }

    pub fn conf_connect(src: i32, dst: i32) {
        unsafe {
            if src != INVALID && dst != INVALID {
                pj::pjsua_conf_connect(src, dst);
            }
        }
    }

    /// Level of audio flowing out of `slot` into the bridge (1.0 = unchanged).
    pub fn conf_rx_level(slot: i32, level: f32) {
        unsafe {
            if slot != INVALID {
                pj::pjsua_conf_adjust_rx_level(slot, level);
            }
        }
    }

    /// Microphone volume, 0..=100 with MicroSIP's amplification curve above 50.
    pub fn set_input_volume(value: i32, mute: bool, amplify: bool) {
        let level = if mute {
            0.0
        } else if amplify && value > 50 {
            (50.0 + ((value - 50) as f32).powf(1.7)) / 100.0
        } else {
            value as f32 / 100.0
        };
        Self::conf_rx_level(0, level);
    }

    /// Speaker volume of every call.
    pub fn set_output_volume(value: i32, mute: bool) {
        let level = if mute { 0.0 } else { value as f32 / 100.0 };
        for call in Self::calls() {
            Self::conf_rx_level(Self::call_conf_port(call), level);
        }
    }

    // ---- audio devices ---------------------------------------------------

    /// Registers PipeWire's sinks and sources as the only audio devices when
    /// PipeWire runs; otherwise lets pjmedia enumerate ALSA as usual.
    pub fn configure_audio_backend() {
        if std::env::var_os("KURZWAHL_NULL_AUDIO").is_some() {
            return;
        }
        unsafe {
            if pipewire::available() {
                let max = pj::PJMEDIA_AUD_DEV_MAX_DEVS as usize - 1;
                let nodes: Vec<pipewire::Node> = pipewire::nodes().into_iter().take(max).collect();
                let names: Vec<CString> = std::iter::once(pipewire::DEFAULT_PCM.to_string())
                    .chain(nodes.iter().map(|n| n.pcm()))
                    .map(|n| CString::new(n).unwrap_or_default())
                    .collect();
                let mut ptrs: Vec<*const std::os::raw::c_char> = names.iter().map(|n| n.as_ptr()).collect();
                pj::pjmedia_aud_alsa_set_devices(ptr::null_mut(), ptrs.len() as u32, ptrs.as_mut_ptr());
                // The default PCM must open both ways, or PipeWire's ALSA plugin is missing.
                let usable = Self::raw_audio_devices()
                    .iter()
                    .any(|d| d.name == pipewire::DEFAULT_PCM && d.inputs > 0 && d.outputs > 0);
                if usable {
                    pipewire::set_active(Some(nodes));
                    return;
                }
                eprintln!("kurzwahl: PipeWire is running but its ALSA plugin (pipewire-alsa) is not usable; falling back to ALSA");
            }
            pipewire::set_active(None);
            pj::pjmedia_aud_alsa_set_devices(ptr::null_mut(), 0, ptr::null_mut());
        }
    }

    fn raw_audio_devices() -> Vec<AudioDevice> {
        unsafe {
            let mut infos: Vec<pj::pjmedia_aud_dev_info> = vec![std::mem::zeroed(); 64];
            let mut count = infos.len() as u32;
            if pj::pjsua_enum_aud_devs(infos.as_mut_ptr(), &mut count) != 0 {
                return Vec::new();
            }
            infos[..count as usize]
                .iter()
                .map(|d| {
                    let name = CStr::from_ptr(d.name.as_ptr()).to_string_lossy().into_owned();
                    AudioDevice {
                        id: d.id,
                        key: name.clone(),
                        label: name.clone(),
                        name,
                        driver: CStr::from_ptr(d.driver.as_ptr()).to_string_lossy().into_owned(),
                        inputs: d.input_count,
                        outputs: d.output_count,
                    }
                })
                .collect()
        }
    }

    /// The selectable devices. With PipeWire: its default plus each sink (output
    /// only) and source (input only), labelled with their descriptions.
    pub fn audio_devices() -> Vec<AudioDevice> {
        let raw = Self::raw_audio_devices();
        let Some(nodes) = pipewire::active() else {
            return raw;
        };
        raw.into_iter()
            .filter_map(|mut d| {
                d.driver = "PipeWire".into();
                if d.name == pipewire::DEFAULT_PCM {
                    d.key.clear();
                    d.label = "PipeWire default".into();
                } else {
                    let node = pipewire::node_for_pcm(&nodes, &d.name)?;
                    d.key = node.name.clone();
                    d.label = node.description.clone();
                    if node.sink {
                        d.inputs = 0;
                    } else {
                        d.outputs = 0;
                    }
                }
                Some(d)
            })
            .collect()
    }

    /// Resolves a stored device key to a pjmedia id. Empty or unknown keys
    /// (e.g. an unplugged headset) mean the default device.
    pub fn device_id(key: &str, capture: bool) -> i32 {
        let usable = |d: &&AudioDevice| if capture { d.inputs > 0 } else { d.outputs > 0 };
        let devices = Self::audio_devices();
        if !key.is_empty()
            && let Some(d) = devices.iter().filter(usable).find(|d| d.key == key)
        {
            return d.id;
        }
        // With PipeWire, its default PCM; otherwise not pjmedia's own default,
        // which is just the first ALSA device (usually `sysdefault`, opening the
        // card directly) but a sound-server PCM.
        let preferred = if pipewire::active().is_some() {
            &[pipewire::DEFAULT_PCM][..]
        } else {
            &["pulse", "default"][..]
        };
        preferred
            .iter()
            .find_map(|want| devices.iter().filter(usable).find(|d| d.name == *want))
            .map(|d| d.id)
            .unwrap_or(if capture {
                pj::PJMEDIA_AUD_DEFAULT_CAPTURE_DEV
            } else {
                pj::PJMEDIA_AUD_DEFAULT_PLAYBACK_DEV
            })
    }

    pub fn set_sound_devices(capture: &str, playback: &str) {
        if std::env::var_os("KURZWAHL_NULL_AUDIO").is_some() {
            return;
        }
        unsafe {
            let cap = Self::device_id(capture, true);
            let play = Self::device_id(playback, false);
            let (mut cur_cap, mut cur_play) = (0, 0);
            if pj::pjsua_get_snd_dev(&mut cur_cap, &mut cur_play) == 0
                && cur_cap == cap
                && cur_play == play
                && pj::pjsua_snd_is_active() != 0
            {
                return;
            }
            let mut p: pj::pjsua_snd_dev_param = std::mem::zeroed();
            pj::pjsua_snd_dev_param_default(&mut p);
            p.capture_dev = cap;
            p.playback_dev = play;
            p.mode = pj::PJSUA_SND_DEV_NO_IMMEDIATE_OPEN;
            pj::pjsua_set_snd_dev2(&p);
        }
    }

    /// Re-scans audio hardware (after hotplug).
    pub fn refresh_devices() {
        Self::configure_audio_backend();
        if pipewire::active().is_none() {
            unsafe {
                pj::pjmedia_aud_dev_refresh();
            }
        }
    }

    // ---- codecs ----------------------------------------------------------

    pub fn codecs() -> Vec<String> {
        unsafe {
            let mut infos: Vec<pj::pjsua_codec_info> = vec![std::mem::zeroed(); 64];
            let mut count = infos.len() as u32;
            if pj::pjsua_enum_codecs(infos.as_mut_ptr(), &mut count) != 0 {
                return Vec::new();
            }
            infos[..count as usize].iter().map(|c| pj::pj_to_string(&c.codec_id)).collect()
        }
    }

    /// Enables exactly the codecs in `enabled`, in that priority order.
    pub fn set_codecs(enabled: &[String]) {
        unsafe {
            let mut strs = Strs::default();
            for codec in Self::codecs() {
                let id = strs.pj(&codec);
                pj::pjsua_codec_set_priority(&id, pj::PJMEDIA_CODEC_PRIO_DISABLED as u8);
            }
            let available = Self::codecs();
            let mut prio: u8 = 255;
            for codec in enabled {
                if let Some(real) = available.iter().find(|c| c.eq_ignore_ascii_case(codec)) {
                    let id = strs.pj(real);
                    pj::pjsua_codec_set_priority(&id, prio);
                    prio = prio.saturating_sub(1).max(1);
                }
            }
        }
    }

    // ---- sound files -----------------------------------------------------

    /// Starts a WAV player connected to the speaker; returns its id.
    pub fn play_file(path: &str, looped: bool, level: f32) -> Result<i32, String> {
        unsafe {
            let mut strs = Strs::default();
            let file = strs.pj(path);
            let mut id = INVALID;
            let opts = if looped { 0 } else { pj::PJMEDIA_FILE_NO_LOOP };
            check(pj::pjsua_player_create(&file, opts, &mut id))?;
            if !looped {
                let mut port: *mut pj::pjmedia_port = ptr::null_mut();
                if pj::pjsua_player_get_port(id, &mut port) == 0 {
                    pj::pjmedia_wav_player_set_eof_cb2(port, ptr::null_mut(), Some(callbacks::on_player_eof));
                }
            }
            let slot = pj::pjsua_player_get_conf_port(id);
            pj::pjsua_conf_adjust_rx_level(slot, level);
            pj::pjsua_conf_connect(slot, 0);
            Ok(id)
        }
    }

    pub fn stop_player(id: i32) {
        unsafe {
            if id != INVALID {
                pj::pjsua_player_destroy(id);
            }
        }
    }

    pub fn start_recording(call_id: i32, path: &str) -> Result<i32, String> {
        unsafe {
            let mut strs = Strs::default();
            let file = strs.pj(path);
            let mut id = INVALID;
            check(pj::pjsua_recorder_create(&file, 0, ptr::null_mut(), -1, 0, &mut id))?;
            let rec = pj::pjsua_recorder_get_conf_port(id);
            let call = pj::pjsua_call_get_conf_port(call_id);
            Self::conf_connect(call, rec);
            Self::conf_connect(0, rec);
            Ok(id)
        }
    }

    pub fn stop_recording(id: i32) {
        unsafe {
            if id != INVALID {
                pj::pjsua_recorder_destroy(id);
            }
        }
    }

    // ---- presence and messaging -------------------------------------------

    pub fn add_buddy(uri: &str) -> Result<i32, String> {
        unsafe {
            let mut strs = Strs::default();
            let mut cfg: pj::pjsua_buddy_config = std::mem::zeroed();
            pj::pjsua_buddy_config_default(&mut cfg);
            cfg.uri = strs.pj(uri);
            cfg.subscribe = 1;
            let mut id = INVALID;
            check(pj::pjsua_buddy_add(&cfg, &mut id))?;
            Ok(id)
        }
    }

    pub fn remove_all_buddies() {
        unsafe {
            let mut ids = [0 as pj::pjsua_buddy_id; 256];
            let mut count = ids.len() as u32;
            if pj::pjsua_enum_buddies(ids.as_mut_ptr(), &mut count) == 0 {
                for id in &ids[..count as usize] {
                    pj::pjsua_buddy_del(*id);
                }
            }
        }
    }

    pub fn send_message(acc_id: i32, to: &str, body: &str) -> Result<(), String> {
        unsafe {
            let mut strs = Strs::default();
            let to = strs.pj(to);
            let content = strs.pj(body);
            let mime = strs.pj("text/plain");
            check(pj::pjsua_im_send(acc_id, &to, &mime, &content, ptr::null(), ptr::null_mut()))
        }
    }

    pub fn handle_network_change() {
        unsafe {
            let mut p: pj::pjsua_ip_change_param = std::mem::zeroed();
            pj::pjsua_ip_change_param_default(&mut p);
            pj::pjsua_handle_ip_change(&p);
        }
    }

    pub fn shutdown(self) {
        drop(self);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        callbacks::set_enabled(false);
        unsafe {
            pj::pjsua_call_hangup_all();
            if self.tonegen_slot != INVALID {
                pj::pjsua_conf_remove_port(self.tonegen_slot);
            }
            if !self.tonegen.is_null() {
                pj::pjmedia_port_destroy(self.tonegen);
            }
            if !self.pool.is_null() {
                pj::pj_pool_release(self.pool);
            }
            pj::pjsua_destroy();
        }
    }
}

fn split_list(s: &str) -> impl Iterator<Item = &str> {
    s.split([';', ',']).map(str::trim).filter(|t| !t.is_empty())
}

/// Picks the conference bridge clock rate and channel count for the enabled codecs.
fn media_format_for_codecs(codecs: &str, ec: bool) -> (u32, u32) {
    let mut rate = 8000;
    let mut channels = 1;
    for codec in codecs.split_whitespace() {
        let mut parts = codec.split('/');
        let name = parts.next().unwrap_or("");
        let is_opus = name.eq_ignore_ascii_case("opus");
        let r: u32 = if is_opus { 48000 } else { parts.next().and_then(|r| r.parse().ok()).unwrap_or(8000) };
        rate = rate.max(r);
        if !ec && !is_opus && parts.next() == Some("2") {
            channels = 2;
        }
    }
    (rate.min(48000), channels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_format() {
        assert_eq!(media_format_for_codecs("PCMA/8000/1 PCMU/8000/1", true), (8000, 1));
        assert_eq!(media_format_for_codecs("G722/16000/1 PCMA/8000/1", true), (16000, 1));
        assert_eq!(media_format_for_codecs("opus/48000/2", true), (48000, 1));
        assert_eq!(media_format_for_codecs("L16/44100/2", false), (44100, 2));
    }
}
