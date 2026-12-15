//! SIP URI and phone number helpers (port of MicroSIP's `MSIP::ParseSIPURI`,
//! `BuildSIPURI`, `SanitizeNumber`, `IsPSTNNnmber`, `GetDuration`, `CMask`).

use std::net::{Ipv4Addr, Ipv6Addr};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SipUri {
    pub name: String,
    pub user: String,
    pub domain: String,
    /// `;params` or `?headers`, including the leading separator.
    pub suffix: String,
}

impl SipUri {
    /// Parses `"Name" <sip:user@domain;params>` and the shorter forms of it.
    pub fn parse(text: &str) -> SipUri {
        let mut uri = SipUri::default();
        let s = text.trim();
        let uri_text = match (s.find('<'), s.rfind('>')) {
            (Some(lt), Some(gt)) if gt > lt => {
                let mut name = s[..lt].trim();
                if name.len() >= 2 && name.starts_with('"') && name.ends_with('"') {
                    name = &name[1..name.len() - 1];
                }
                if !name.eq_ignore_ascii_case("unknown") {
                    uri.name = name.to_string();
                }
                &s[lt + 1..gt]
            }
            _ => s,
        };
        let mut uri_text = strip_prefix_ci(uri_text, "sip:");
        uri_text = strip_prefix_ci(uri_text, "sips:");
        let uri_text = if let Some(semi) = uri_text.find(';') {
            uri.suffix = uri_text[semi..].to_string();
            &uri_text[..semi]
        } else if let Some(q) = uri_text.find('?') {
            uri.suffix = uri_text[q..].to_string();
            &uri_text[..q]
        } else {
            uri_text
        };
        match uri_text.find('@') {
            Some(at) => {
                uri.user = uri_text[..at].to_string();
                uri.domain = uri_text[at + 1..].to_string();
            }
            None => uri.domain = uri_text.to_string(),
        }
        uri
    }

    /// `"name" <sip:user@domain;suffix>`
    #[cfg(test)]
    pub fn build(&self) -> String {
        let mut res = format!("<sip:{}@{}{}>", self.user, self.domain, self.suffix);
        if !self.name.is_empty() {
            res = format!("\"{}\" {}", self.name, res);
        }
        res
    }

    /// The user part, or the domain when there is no user (MicroSIP's `AddrToNumber`).
    pub fn number(&self) -> String {
        if self.user.is_empty() {
            self.domain.clone()
        } else {
            self.user.clone()
        }
    }

    /// `user@domain` without display name or parameters, for comparisons.
    pub fn aor(&self) -> String {
        format!("{}@{}", self.user, self.domain)
    }
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> &'a str {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        &s[prefix.len()..]
    } else {
        s
    }
}

pub fn remove_port(domain: &str) -> &str {
    // Keep bracketed IPv6 literals intact.
    if let Some(rest) = domain.strip_prefix('[') {
        return match rest.find(']') {
            Some(end) => &rest[..end],
            None => domain,
        };
    }
    match domain.find(':') {
        Some(pos) if domain.matches(':').count() == 1 => &domain[..pos],
        _ => domain,
    }
}

pub fn is_ip(host: &str) -> bool {
    !host.is_empty() && (host.parse::<Ipv4Addr>().is_ok() || host.parse::<Ipv6Addr>().is_ok())
}

/// Removes the punctuation people put into phone numbers.
pub fn sanitize_number(number: &str) -> String {
    number
        .chars()
        .filter(|c| !matches!(c, '.' | '-' | '(' | ')' | '/' | ' '))
        .collect()
}

/// True when `number` looks like a dialable telephone number rather than a SIP address.
pub fn is_pstn_number(number: &str) -> bool {
    let chars: Vec<char> = number.chars().collect();
    if chars.len() < 4 {
        return false;
    }
    chars.iter().enumerate().all(|(i, &c)| {
        c.is_ascii_digit()
            || matches!(c, '*' | '#' | '.' | '-' | '(' | ')' | '/' | ' ')
            || (i == 0 && c == '+')
    })
}

/// `m:ss` or `h:mm:ss`; empty for zero unless `zero` is set.
pub fn format_duration(sec: i64, zero: bool) -> String {
    if sec == 0 && !zero {
        return String::new();
    }
    let (h, m, s) = (sec / 3600, (sec % 3600) / 60, sec % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Shell-style wildcard match (`*` and `?`), case-insensitive, as used for the
/// auto-answer number filter.
pub fn wild_match(pattern: &str, text: &str) -> bool {
    fn rec(p: &[char], t: &[char]) -> bool {
        match (p.first(), t.first()) {
            (None, None) => true,
            (Some('*'), _) => rec(&p[1..], t) || (!t.is_empty() && rec(p, &t[1..])),
            (Some('?'), Some(_)) => rec(&p[1..], &t[1..]),
            (Some(a), Some(b)) => a.to_lowercase().eq(b.to_lowercase()) && rec(&p[1..], &t[1..]),
            _ => false,
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    rec(&p, &t)
}

/// Removes `;transport=`, `;ttl=` and `;maddr=` parameters and appends
/// `;transport=tcp|tls` for the given transport (MicroSIP's `AddTransportSuffix`).
pub fn add_transport_suffix(address: &str, transport: Option<&str>) -> String {
    let mut address = address.to_string();
    for param in ["transport", "ttl", "maddr"] {
        let pattern = format!(";{param}");
        let mut pos = 0;
        while let Some(found) = address[pos..].find(&pattern).map(|p| p + pos) {
            let after = found + pattern.len();
            if let Some(ch) = address[after..].chars().next()
                && ch != '='
                && ch != ';'
            {
                pos = after;
                continue;
            }
            match address[after..].find(';') {
                Some(end) => address.replace_range(found..after + end, ""),
                None => address.truncate(found),
            }
            pos = found;
        }
    }
    let suffix = match transport {
        Some("tcp") => ";transport=tcp",
        Some("tls") => ";transport=tls",
        _ => "",
    };
    if !suffix.is_empty() {
        match address.find('?') {
            Some(q) => address.insert_str(q, suffix),
            None => address.push_str(suffix),
        }
    }
    address
}

/// Turns a number or partial address into `<sip:...>` (MicroSIP's `GetSIPURI`).
pub fn to_sip_uri(input: &str, domain: &str, transport: Option<&str>) -> String {
    let mut s = input.trim().to_string();
    if !s.to_lowercase().contains("sip:") {
        s = format!("sip:{s}");
    }
    if !s.contains('@') && !domain.is_empty() {
        let at = format!("@{domain}");
        match s.find(';').or_else(|| s.find('?')) {
            Some(pos) => s.insert_str(pos, &at),
            None => s.push_str(&at),
        }
    }
    if let Some(stripped) = s.strip_suffix('>') {
        let body = add_transport_suffix(stripped, transport);
        format!("{body}>")
    } else {
        format!("<{}>", add_transport_suffix(&s, transport))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_full() {
        let u = SipUri::parse("\"Alice Smith\" <sip:alice@example.com;transport=tcp>");
        assert_eq!(u.name, "Alice Smith");
        assert_eq!(u.user, "alice");
        assert_eq!(u.domain, "example.com");
        assert_eq!(u.suffix, ";transport=tcp");
        assert_eq!(
            u.build(),
            "\"Alice Smith\" <sip:alice@example.com;transport=tcp>"
        );
    }

    #[test]
    fn parse_bare() {
        let u = SipUri::parse("sip:100@10.0.0.1:5060");
        assert_eq!(u.user, "100");
        assert_eq!(u.domain, "10.0.0.1:5060");
        assert_eq!(SipUri::parse("Unknown <sip:1@x>").name, "");
        assert_eq!(SipUri::parse("<sip:pbx.local>").number(), "pbx.local");
    }

    #[test]
    fn numbers() {
        assert!(is_pstn_number("+49 (30) 1234-56"));
        assert!(!is_pstn_number("alice"));
        assert!(!is_pstn_number("12"));
        assert!(!is_pstn_number("12+3456"));
        assert_eq!(sanitize_number("+49 (30) 1234-56"), "+4930123456");
        assert_eq!(format_duration(65, false), "1:05");
        assert_eq!(format_duration(3725, false), "1:02:05");
        assert_eq!(format_duration(0, false), "");
    }

    #[test]
    fn wildcards() {
        assert!(wild_match("10*", "1001"));
        assert!(wild_match("1?01", "1001"));
        assert!(!wild_match("20*", "1001"));
    }

    #[test]
    fn transport_suffix() {
        assert_eq!(
            add_transport_suffix("sip:a@b;transport=udp;lr", Some("tcp")),
            "sip:a@b;lr;transport=tcp"
        );
        assert_eq!(add_transport_suffix("sip:a@b;transportx=1", None), "sip:a@b;transportx=1");
        assert_eq!(to_sip_uri("100", "pbx.example", None), "<sip:100@pbx.example>");
        assert_eq!(to_sip_uri("100;x=1", "pbx", Some("tls")), "<sip:100@pbx;x=1;transport=tls>");
        assert_eq!(remove_port("example.com:5060"), "example.com");
        assert!(is_ip(remove_port("192.168.1.1:5060")));
    }
}
