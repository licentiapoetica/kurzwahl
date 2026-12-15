//! Events delivered from pjsua's worker threads to the UI thread. They carry only
//! owned data, so the UI never touches pjsip structures from a callback.

#[derive(Debug, Clone, Default)]
pub struct CallInfo {
    pub id: i32,
    /// True for calls we received.
    pub incoming: bool,
    pub local_info: String,
    pub remote_info: String,
    /// SIP Call-ID header value.
    pub sip_call_id: String,
    /// `pjsip_inv_state` (0 null … 6 disconnected).
    pub state: u32,
    pub state_text: String,
    pub last_status: i32,
    pub last_status_text: String,
    /// `pjsua_call_media_status` (0 none, 1 active, 2 local hold, 3 remote hold, 4 error).
    pub media_status: u32,
    pub conf_slot: i32,
    pub connect_duration: i64,
    /// Media is protected by SRTP.
    pub secure: bool,
}

/// Header values copied from an incoming INVITE.
#[derive(Debug, Clone, Default)]
pub struct IncomingHeaders {
    pub diversion: String,
    /// P-Asserted-Identity or Remote-Party-ID.
    pub asserted_identity: String,
    pub user_agent: String,
    pub x_autoanswer: String,
    pub call_info: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Unknown,
    Offline,
    Online,
    Away,
    Busy,
    OnThePhone,
    Ringing,
}

impl Presence {
    pub fn as_str(self) -> &'static str {
        match self {
            Presence::Unknown => "unknown",
            Presence::Offline => "offline",
            Presence::Online => "online",
            Presence::Away => "away",
            Presence::Busy => "busy",
            Presence::OnThePhone => "onthephone",
            Presence::Ringing => "ringing",
        }
    }
}

#[derive(Debug, Clone)]
pub enum SipEvent {
    RegState {
        acc_id: i32,
        code: i32,
        reason: String,
        expires: u32,
    },
    IncomingCall {
        info: CallInfo,
        headers: IncomingHeaders,
    },
    CallState {
        info: CallInfo,
        /// Reason header of the final response or CANCEL, if any.
        reason_header: String,
    },
    CallMedia {
        info: CallInfo,
    },
    Buddy {
        uri: String,
        presence: Presence,
        text: String,
    },
    Pager {
        from: String,
        mime: String,
        body: String,
    },
    PagerStatus {
        to: String,
        body: String,
        code: i32,
        reason: String,
    },
    Mwi {
        acc_id: i32,
        waiting: bool,
        new_messages: i32,
    },
    TransferStatus {
        call_id: i32,
        code: i32,
        text: String,
        is_final: bool,
    },
    CallReplaced {
        old_call: i32,
        new_call: i32,
    },
    PlayerEof {
        player: i32,
    },
}
