//! Dialing prefix and dial plan rewriting (port of MicroSIP's `FormatNumber`).
//!
//! Dial plan syntax: alternatives separated by `|`, optionally wrapped in `( )`.
//! `x` matches any digit, `.` repeats the previous element any number of times,
//! `<match:replace>` replaces the matched part, `<text>` inserts literal text.
//! Example: `(<00:+>xxxxx.|1xx|<:+49>[1-9]x.)`.
//! When a dial plan is set and no alternative matches, the number is rejected.

use regex::Regex;

use super::sipuri::{is_pstn_number, sanitize_number};

/// Applies `dialing_prefix` and `dial_plan` to a number the user typed.
/// Returns `None` when the dial plan rejects the number.
pub fn transform_number(number: &str, dialing_prefix: &str, dial_plan: &str) -> Option<String> {
    if number.contains('<') && number.contains('>') {
        return Some(number.to_string());
    }
    let mut formatted = number.to_string();
    if is_pstn_number(&formatted) {
        formatted = sanitize_number(&formatted);
        if !dialing_prefix.is_empty() && formatted.chars().count() > 3 {
            if let Some(rest) = formatted.strip_prefix('+') {
                formatted = rest.to_string();
            }
            formatted = format!("{dialing_prefix}{formatted}");
        }
    }
    if dial_plan.trim().is_empty() {
        return Some(formatted);
    }
    apply_dial_plan(&formatted, dial_plan)
}

pub fn apply_dial_plan(number: &str, dial_plan: &str) -> Option<String> {
    let plan = dial_plan.trim_matches(|c| c == ' ' || c == '(' || c == ')');
    for alternative in plan.split('|').filter(|a| !a.is_empty()) {
        let (pattern, replacements) = compile(alternative);
        let Ok(re) = Regex::new(&pattern) else {
            continue;
        };
        let Some(caps) = re.captures(number) else {
            continue;
        };
        if replacements.is_empty() {
            return Some(number.to_string());
        }
        let mut out = String::new();
        let mut prev = 0;
        for (i, replace) in replacements.iter().enumerate() {
            let m = caps.get(i + 1);
            let (start, end) = m.map(|m| (m.start(), m.end())).unwrap_or((prev, prev));
            out.push_str(&number[prev..start]);
            out.push_str(replace);
            prev = end;
        }
        out.push_str(&number[prev..]);
        return Some(out);
    }
    None
}

/// Converts one alternative to an anchored regex and the list of replacement strings
/// for its capture groups.
fn compile(alternative: &str) -> (String, Vec<String>) {
    let mut token = String::new();
    let mut replacements = Vec::new();
    let mut group: Option<String> = None;
    for c in alternative.chars() {
        match (&mut group, c) {
            (None, '<') => group = Some(String::new()),
            (Some(g), '>') => {
                let g = std::mem::take(g);
                group = None;
                match g.split_once(':') {
                    Some((m, r)) => {
                        token.push('(');
                        token.push_str(m);
                        token.push(')');
                        replacements.push(r.to_string());
                    }
                    // `<text>`: insert literal text, i.e. an empty match replaced by it.
                    None if !g.is_empty() => {
                        token.push_str("()");
                        replacements.push(g);
                    }
                    None => {}
                }
            }
            (Some(g), c) => g.push(c),
            (None, c) => token.push(c),
        }
    }
    let regex: String = token
        .chars()
        .map(|c| match c {
            '.' => "*".to_string(),
            'x' | 'X' => "[0-9]".to_string(),
            '+' => "\\+".to_string(),
            c => c.to_string(),
        })
        .collect();
    (format!("^{regex}$"), replacements)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix() {
        assert_eq!(transform_number("+49 30 1234", "0", "").unwrap(), "049301234");
        assert_eq!(transform_number("123", "0", "").unwrap(), "123");
        assert_eq!(transform_number("alice", "0", "").unwrap(), "alice");
    }

    #[test]
    fn plan_replace() {
        let plan = "(<00:+>xxxxx.|1xx|<:+49>[1-9]x.)";
        assert_eq!(apply_dial_plan("0049301234", plan).unwrap(), "+49301234");
        assert_eq!(apply_dial_plan("101", plan).unwrap(), "101");
        assert_eq!(apply_dial_plan("301234", plan).unwrap(), "+49301234");
        assert_eq!(apply_dial_plan("0", plan), None);
    }

    #[test]
    fn plan_literal_insert() {
        assert_eq!(apply_dial_plan("5555", "<9>xxxx").unwrap(), "95555");
    }
}
