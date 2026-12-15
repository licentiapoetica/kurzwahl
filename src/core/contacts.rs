//! Address book stored as `Contacts.xml`, in the same format MicroSIP uses:
//! `<contacts><contact name=".." number=".." presence="1" .../></contacts>`.

use std::path::Path;

use quick_xml::events::{BytesDecl, BytesStart, Event};
use quick_xml::{Reader, Writer};
use serde::{Deserialize, Serialize};

use super::calllog::csv_row;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Contact {
    pub name: String,
    pub number: String,
    pub firstname: String,
    pub lastname: String,
    pub phone: String,
    pub mobile: String,
    pub email: String,
    pub address: String,
    pub city: String,
    pub state: String,
    pub zip: String,
    pub comment: String,
    pub id: String,
    pub info: String,
    /// Subscribe to this contact's presence (BLF).
    pub presence: bool,
    pub starred: bool,
    /// Came from the remote users directory; read-only.
    pub directory: bool,
}

const ATTRS: [&str; 14] = [
    "name", "number", "firstname", "lastname", "phone", "mobile", "email", "address", "city",
    "state", "zip", "comment", "id", "info",
];

impl Contact {
    fn field_mut(&mut self, key: &str) -> Option<&mut String> {
        Some(match key {
            "name" => &mut self.name,
            "number" => &mut self.number,
            "firstname" => &mut self.firstname,
            "lastname" => &mut self.lastname,
            "phone" => &mut self.phone,
            "mobile" => &mut self.mobile,
            "email" => &mut self.email,
            "address" => &mut self.address,
            "city" => &mut self.city,
            "state" => &mut self.state,
            "zip" => &mut self.zip,
            "comment" => &mut self.comment,
            "id" => &mut self.id,
            "info" => &mut self.info,
            _ => return None,
        })
    }

    fn field(&self, key: &str) -> &str {
        match key {
            "name" => &self.name,
            "number" => &self.number,
            "firstname" => &self.firstname,
            "lastname" => &self.lastname,
            "phone" => &self.phone,
            "mobile" => &self.mobile,
            "email" => &self.email,
            "address" => &self.address,
            "city" => &self.city,
            "state" => &self.state,
            "zip" => &self.zip,
            "comment" => &self.comment,
            "id" => &self.id,
            "info" => &self.info,
            _ => "",
        }
    }

    pub fn display_name(&self) -> &str {
        if self.name.is_empty() { &self.number } else { &self.name }
    }
}

pub fn parse_xml(text: &str) -> Vec<Contact> {
    let mut reader = Reader::from_str(text);
    let mut out = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == "contact" => {
                let mut c = Contact::default();
                for attr in e.attributes().flatten() {
                    let key: String = attr.key.as_ref().to_string();
                    let value = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0).map(|v| v.into_owned()).unwrap_or_default();
                    match key.as_str() {
                        "presence" => c.presence = value == "1",
                        "starred" => c.starred = value == "1",
                        "directory" => c.directory = value == "1",
                        k => {
                            if let Some(f) = c.field_mut(k) {
                                *f = value;
                            }
                        }
                    }
                }
                if !c.number.is_empty() {
                    out.push(c);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

pub fn to_xml(contacts: &[Contact]) -> String {
    let mut w = Writer::new_with_indent(Vec::new(), b'\t', 1);
    let _ = w.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)));
    let _ = w.write_event(Event::Start(BytesStart::new("contacts")));
    for c in contacts.iter().filter(|c| !c.directory) {
        let mut el = BytesStart::new("contact");
        for key in ATTRS {
            el.push_attribute((key, c.field(key)));
        }
        el.push_attribute(("presence", if c.presence { "1" } else { "0" }));
        el.push_attribute(("starred", if c.starred { "1" } else { "0" }));
        el.push_attribute(("directory", "0"));
        let _ = w.write_event(Event::Empty(el));
    }
    let _ = w.write_event(Event::End(quick_xml::events::BytesEnd::new("contacts")));
    String::from_utf8(w.into_inner()).unwrap_or_default()
}

pub fn load(path: &Path) -> Vec<Contact> {
    std::fs::read_to_string(path).map(|t| parse_xml(&t)).unwrap_or_default()
}

pub fn save(path: &Path, contacts: &[Contact]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("xml.tmp");
    std::fs::write(&tmp, to_xml(contacts))?;
    std::fs::rename(tmp, path)
}

/// CSV import. Recognizes a header row naming `name`/`number` (and the other
/// fields); without a header, the first column is the name and the second the number.
pub fn parse_csv(text: &str) -> Vec<Contact> {
    let rows: Vec<Vec<String>> = text.lines().filter(|l| !l.trim().is_empty()).map(split_csv_line).collect();
    let Some(first) = rows.first() else {
        return Vec::new();
    };
    let lower: Vec<String> = first.iter().map(|h| h.trim().to_lowercase()).collect();
    let has_header = lower.iter().any(|h| h == "number" || h == "name");
    let columns: Vec<String> = if has_header {
        lower
    } else {
        vec!["name".into(), "number".into()]
    };
    rows.iter()
        .skip(usize::from(has_header))
        .filter_map(|row| {
            let mut c = Contact::default();
            for (i, col) in columns.iter().enumerate() {
                let v = row.get(i).cloned().unwrap_or_default();
                match col.as_str() {
                    "presence" => c.presence = v == "1",
                    "starred" => c.starred = v == "1",
                    k => {
                        if let Some(f) = c.field_mut(k) {
                            *f = v;
                        }
                    }
                }
            }
            (!c.number.is_empty()).then_some(c)
        })
        .collect()
}

pub fn to_csv(contacts: &[Contact]) -> String {
    let mut out = csv_row(&["name", "number", "firstname", "lastname", "phone", "mobile", "email", "address", "city", "state", "zip", "comment", "presence", "starred"]);
    for c in contacts.iter().filter(|c| !c.directory) {
        out.push_str(&csv_row(&[
            &c.name, &c.number, &c.firstname, &c.lastname, &c.phone, &c.mobile, &c.email,
            &c.address, &c.city, &c.state, &c.zip, &c.comment,
            if c.presence { "1" } else { "0" },
            if c.starred { "1" } else { "0" },
        ]));
    }
    out
}

fn split_csv_line(line: &str) -> Vec<String> {
    let delim = if !line.contains(',') && line.contains(';') { ';' } else { ',' };
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == delim && !quoted => fields.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    fields.push(cur);
    fields.into_iter().map(|f| f.trim().to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_roundtrip() {
        let c = vec![Contact {
            name: "Bob & Co <x>".into(),
            number: "200".into(),
            presence: true,
            ..Default::default()
        }];
        let xml = to_xml(&c);
        assert_eq!(parse_xml(&xml), c);
    }

    #[test]
    fn microsip_xml() {
        let xml = r#"<?xml version="1.0"?><contacts>
            <contact name="Alice" number="101" presence="1" starred="0" directory="0" />
            <contact name="NoNumber" number="" /></contacts>"#;
        let c = parse_xml(xml);
        assert_eq!(c.len(), 1);
        assert!(c[0].presence);
    }

    #[test]
    fn csv() {
        let c = parse_csv("Name,Number,Email\n\"Smith, J\",123,j@x\n");
        assert_eq!(c[0].name, "Smith, J");
        assert_eq!(c[0].email, "j@x");
        let c = parse_csv("Alice;101\n");
        assert_eq!(c[0].number, "101");
        assert_eq!(parse_csv(&to_csv(&c))[0].name, "Alice");
    }
}
