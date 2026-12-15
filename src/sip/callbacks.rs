//! pjsua callbacks. They run on pjsua's worker thread, copy what they need into
//! a [`SipEvent`] and hand it to the sink installed by the UI.

use std::ffi::CStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use pjsua_sys as pj;

use super::engine::Engine;
use super::events::{IncomingHeaders, Presence, SipEvent};

type Sink = Box<dyn Fn(SipEvent) + Send + Sync>;

static SINK: OnceLock<Mutex<Option<Sink>>> = OnceLock::new();
static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn set_event_sink(sink: impl Fn(SipEvent) + Send + Sync + 'static) {
    *SINK.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(Box::new(sink));
    ENABLED.store(true, Ordering::SeqCst);
}

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::SeqCst);
}

fn emit(ev: SipEvent) {
    if !ENABLED.load(Ordering::SeqCst) {
        return;
    }
    if let Some(m) = SINK.get()
        && let Ok(guard) = m.lock()
        && let Some(sink) = guard.as_ref()
    {
        sink(ev);
    }
}

pub fn install(cb: &mut pj::pjsua_callback) {
    cb.on_reg_state2 = Some(on_reg_state2);
    cb.on_call_state = Some(on_call_state);
    cb.on_call_media_state = Some(on_call_media_state);
    cb.on_incoming_call = Some(on_incoming_call);
    cb.on_buddy_state = Some(on_buddy_state);
    cb.on_pager2 = Some(on_pager2);
    cb.on_pager_status2 = Some(on_pager_status2);
    cb.on_mwi_info = Some(on_mwi_info);
    cb.on_call_transfer_status = Some(on_call_transfer_status);
    cb.on_call_replaced = Some(on_call_replaced);
}

unsafe fn pjs(s: *const pj::pj_str_t) -> String {
    if s.is_null() { String::new() } else { unsafe { pj::pj_to_string(&*s) } }
}

/// Value of the first header called `name` in a received message.
unsafe fn header(rdata: *mut pj::pjsip_rx_data, name: &CStr) -> String {
    unsafe {
        if rdata.is_null() || (*rdata).msg_info.msg.is_null() {
            return String::new();
        }
        let n = pj::pj_str_from(name);
        let hdr = pj::pjsip_msg_find_hdr_by_name((*rdata).msg_info.msg, &n, std::ptr::null_mut())
            as *const pj::pjsip_generic_string_hdr;
        if hdr.is_null() { String::new() } else { pj::pj_to_string(&(*hdr).hvalue) }
    }
}

unsafe fn body(rdata: *mut pj::pjsip_rx_data) -> String {
    unsafe {
        if rdata.is_null() || (*rdata).msg_info.msg.is_null() {
            return String::new();
        }
        let b = (*(*rdata).msg_info.msg).body;
        if b.is_null() || (*b).data.is_null() {
            return String::new();
        }
        let bytes = std::slice::from_raw_parts((*b).data as *const u8, (*b).len as usize);
        String::from_utf8_lossy(bytes).into_owned()
    }
}

unsafe extern "C" fn on_reg_state2(acc_id: pj::pjsua_acc_id, _info: *mut pj::pjsua_reg_info) {
    unsafe {
        let mut ai: pj::pjsua_acc_info = std::mem::zeroed();
        if pj::pjsua_acc_get_info(acc_id, &mut ai) != 0 {
            return;
        }
        emit(SipEvent::RegState {
            acc_id,
            code: ai.status as i32,
            reason: pj::pj_to_string(&ai.status_text),
            expires: ai.expires,
        });
    }
}

unsafe extern "C" fn on_call_state(call_id: pj::pjsua_call_id, e: *mut pj::pjsip_event) {
    let Some(info) = Engine::call_info(call_id) else { return };
    let mut reason_header = String::new();
    unsafe {
        if !e.is_null()
            && (*e).type_ == pj::PJSIP_EVENT_TSX_STATE
            && (*e).body.tsx_state.type_ == pj::PJSIP_EVENT_RX_MSG
        {
            reason_header = header((*e).body.tsx_state.src.rdata, c"Reason");
        }
    }
    emit(SipEvent::CallState { info, reason_header });
}

unsafe extern "C" fn on_call_media_state(call_id: pj::pjsua_call_id) {
    if let Some(info) = Engine::call_info(call_id) {
        emit(SipEvent::CallMedia { info });
    }
}

unsafe extern "C" fn on_incoming_call(_acc: pj::pjsua_acc_id, call_id: pj::pjsua_call_id, rdata: *mut pj::pjsip_rx_data) {
    let Some(info) = Engine::call_info(call_id) else { return };
    let headers = unsafe {
        let mut pai = header(rdata, c"P-Asserted-Identity");
        if pai.is_empty() {
            pai = header(rdata, c"Remote-Party-ID");
        }
        IncomingHeaders {
            diversion: header(rdata, c"Diversion"),
            asserted_identity: pai,
            user_agent: header(rdata, c"User-Agent"),
            x_autoanswer: header(rdata, c"X-AUTOANSWER"),
            call_info: header(rdata, c"Call-Info"),
        }
    };
    emit(SipEvent::IncomingCall { info, headers });
}

unsafe extern "C" fn on_buddy_state(buddy_id: pj::pjsua_buddy_id) {
    unsafe {
        let mut bi: pj::pjsua_buddy_info = std::mem::zeroed();
        if pj::pjsua_buddy_get_info(buddy_id, &mut bi) != 0 {
            return;
        }
        let text = pj::pj_to_string(&bi.status_text);
        let mut presence = match bi.status {
            pj::PJSUA_BUDDY_STATUS_OFFLINE => Presence::Offline,
            pj::PJSUA_BUDDY_STATUS_ONLINE => match bi.rpid.activity {
                pj::PJRPID_ACTIVITY_AWAY => Presence::Away,
                pj::PJRPID_ACTIVITY_BUSY => Presence::Busy,
                _ => Presence::Online,
            },
            _ => Presence::Unknown,
        };
        if bi.status == pj::PJSUA_BUDDY_STATUS_ONLINE {
            if text == "On the phone" {
                presence = Presence::OnThePhone;
            } else if text.starts_with("Ring") {
                presence = Presence::Ringing;
            }
        }
        emit(SipEvent::Buddy { uri: pj::pj_to_string(&bi.uri), presence, text });
    }
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn on_pager2(
    _call_id: pj::pjsua_call_id,
    from: *const pj::pj_str_t,
    _to: *const pj::pj_str_t,
    _contact: *const pj::pj_str_t,
    mime_type: *const pj::pj_str_t,
    body: *const pj::pj_str_t,
    _rdata: *mut pj::pjsip_rx_data,
    _acc_id: pj::pjsua_acc_id,
) {
    unsafe {
        emit(SipEvent::Pager { from: pjs(from), mime: pjs(mime_type), body: pjs(body) });
    }
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn on_pager_status2(
    _call_id: pj::pjsua_call_id,
    to: *const pj::pj_str_t,
    body: *const pj::pj_str_t,
    _user_data: *mut std::ffi::c_void,
    status: pj::pjsip_status_code,
    reason: *const pj::pj_str_t,
    _tdata: *mut pj::pjsip_tx_data,
    _rdata: *mut pj::pjsip_rx_data,
    _acc_id: pj::pjsua_acc_id,
) {
    unsafe {
        emit(SipEvent::PagerStatus {
            to: pjs(to),
            body: pjs(body),
            code: status as i32,
            reason: pjs(reason),
        });
    }
}

unsafe extern "C" fn on_mwi_info(acc_id: pj::pjsua_acc_id, mwi: *mut pj::pjsua_mwi_info) {
    let text = unsafe { if mwi.is_null() { String::new() } else { body((*mwi).rdata) } };
    let (waiting, new_messages, _old) = parse_mwi(&text);
    emit(SipEvent::Mwi { acc_id, waiting, new_messages });
}

/// Parses an RFC 3842 message-summary body.
pub fn parse_mwi(text: &str) -> (bool, i32, i32) {
    let mut waiting = false;
    let (mut new, mut old) = (0, 0);
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let v = v.trim();
        if k.trim().eq_ignore_ascii_case("Messages-Waiting") {
            waiting = v.eq_ignore_ascii_case("yes");
        } else if k.trim().eq_ignore_ascii_case("Voice-Message") {
            let counts = v.split_whitespace().next().unwrap_or("");
            if let Some((n, o)) = counts.split_once('/') {
                new = n.parse().unwrap_or(0);
                old = o.parse().unwrap_or(0);
            }
        }
    }
    (waiting || new > 0, new, old)
}

unsafe extern "C" fn on_call_transfer_status(
    call_id: pj::pjsua_call_id,
    st_code: std::ffi::c_int,
    st_text: *const pj::pj_str_t,
    final_: pj::pj_bool_t,
    p_cont: *mut pj::pj_bool_t,
) {
    unsafe {
        emit(SipEvent::TransferStatus { call_id, code: st_code, text: pjs(st_text), is_final: final_ != 0 });
        // Stop watching the transfer once it succeeded; the UI hangs up the original call.
        if !p_cont.is_null() && st_code / 100 == 2 {
            *p_cont = 0;
        }
    }
}

unsafe extern "C" fn on_call_replaced(old_call: pj::pjsua_call_id, new_call: pj::pjsua_call_id) {
    emit(SipEvent::CallReplaced { old_call, new_call });
}

pub unsafe extern "C" fn on_player_eof(port: *mut pj::pjmedia_port, _user: *mut std::ffi::c_void) {
    // The player id is not passed to the callback; find it by its media port.
    unsafe {
        for id in 0..pj::PJSUA_MAX_PLAYERS as i32 {
            let mut p: *mut pj::pjmedia_port = std::ptr::null_mut();
            if pj::pjsua_player_get_port(id, &mut p) == 0 && p == port {
                emit(SipEvent::PlayerEof { player: id });
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn mwi() {
        let body = "Messages-Waiting: yes\r\nMessage-Account: sip:*97@pbx\r\nVoice-Message: 2/8 (0/0)\r\n";
        assert_eq!(super::parse_mwi(body), (true, 2, 8));
        assert_eq!(super::parse_mwi("Messages-Waiting: no\r\n"), (false, 0, 0));
    }
}
