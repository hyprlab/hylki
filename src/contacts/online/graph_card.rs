//! A Microsoft 365 contact as a vCard, and the changes made to that card as
//! the fields Microsoft Graph takes. Graph keeps contacts as fields of its
//! own, so only what differs between the card it gave and the one it gets
//! is sent, and a field Hylki does not show is never touched.

use serde_json::{json, Map, Value};

use crate::contacts::details::{parse_vcard_fields, ContactDetails, Labeled, Postal};
use crate::contacts::vcard::escape_vcard_value;

/// The fields of a contact that make its card.
pub(super) const FIELDS: &str = "id,displayName,givenName,middleName,surname,title,generation,\
    nickName,companyName,department,jobTitle,emailAddresses,businessPhones,homePhones,mobilePhone,\
    homeAddress,businessAddress,otherAddress,birthday,personalNotes,businessHomePage,categories";

/// The year Outlook gives a birthday that has none.
const NO_YEAR: &str = "1604";

/// The UID of a contact's card. Graph's own IDs are long, and tell upper
/// from lower case.
pub(super) fn uid(id: &str) -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(id.as_bytes());
    let hex: String = hash.iter().take(16).map(|b| format!("{b:02x}")).collect();
    format!("graph-{hex}")
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().map(str::trim).unwrap_or_default()
}

fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a str> {
    v[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// The card of a contact.
pub(super) fn card(v: &Value) -> String {
    let e = escape_vcard_value;
    let mut out = vec![
        "BEGIN:VCARD".to_string(),
        "VERSION:3.0".to_string(),
        format!("UID:{}", uid(text(v, "id"))),
    ];
    let mut put = |name: &str, value: &str| {
        if !value.is_empty() {
            out.push(format!("{name}:{}", e(value)));
        }
    };
    let (given, surname) = (text(v, "givenName"), text(v, "surname"));
    let mut shown = text(v, "displayName").to_string();
    if shown.is_empty() {
        shown = [given, text(v, "middleName"), surname]
            .iter()
            .filter(|p| !p.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
    }
    put("FN", &shown);
    put("NICKNAME", text(v, "nickName"));
    put("TITLE", text(v, "jobTitle"));
    put(
        "NOTE",
        v["personalNotes"].as_str().unwrap_or_default().trim_end(),
    );
    put("URL", text(v, "businessHomePage"));
    for a in v["emailAddresses"].as_array().into_iter().flatten() {
        put("EMAIL", text(a, "address"));
    }
    put("TEL;TYPE=CELL", text(v, "mobilePhone"));
    for p in list(v, "businessPhones") {
        put("TEL;TYPE=WORK", p);
    }
    for p in list(v, "homePhones") {
        put("TEL;TYPE=HOME", p);
    }
    let parts = [
        surname,
        given,
        text(v, "middleName"),
        text(v, "title"),
        text(v, "generation"),
    ];
    if parts.iter().any(|p| !p.is_empty()) {
        out.push(format!("N:{}", parts.map(e).join(";")));
    }
    let (company, department) = (text(v, "companyName"), text(v, "department"));
    if !company.is_empty() || !department.is_empty() {
        out.push(format!("ORG:{};{}", e(company), e(department)));
    }
    for (key, kind) in ADDRESSES {
        let a = &v[key];
        let parts =
            ["street", "city", "state", "postalCode", "countryOrRegion"].map(|k| text(a, k));
        if parts.iter().any(|p| !p.is_empty()) {
            let line = parts.map(|p| e(&p.replace("\r\n", "\n"))).join(";");
            out.push(format!("ADR{kind}:;;{line}"));
        }
    }
    if let Some(day) = text(v, "birthday").get(..10) {
        out.push(match day.strip_prefix(NO_YEAR) {
            Some(rest) => format!("BDAY:-{rest}"),
            None => format!("BDAY:{day}"),
        });
    }
    let categories: Vec<String> = list(v, "categories").map(e).collect();
    if !categories.is_empty() {
        out.push(format!("CATEGORIES:{}", categories.join(",")));
    }
    out.push("END:VCARD".to_string());
    out.join("\r\n") + "\r\n"
}

/// Graph's places for an address, and how a card marks each.
const ADDRESSES: [(&str, &str); 3] = [
    ("businessAddress", ";TYPE=WORK"),
    ("homeAddress", ";TYPE=HOME"),
    ("otherAddress", ""),
];

fn address(p: Option<&Postal>) -> Value {
    let Some(p) = p else {
        return json!({"street": "", "city": "", "state": "", "postalCode": "", "countryOrRegion": ""});
    };
    // Graph has no place for a flat or a box of its own.
    let street = [&p.pobox, &p.extended, &p.street]
        .into_iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    json!({
        "street": street,
        "city": p.locality.trim(),
        "state": p.region.trim(),
        "postalCode": p.code.trim(),
        "countryOrRegion": p.country.trim(),
    })
}

/// The numbers under the labels Graph has places for: the mobile one, those
/// at home, and any other as a business number, which takes several.
fn phones(all: &[Labeled]) -> (String, Vec<&str>, Vec<&str>) {
    let (mut mobile, mut home, mut business) = (String::new(), Vec::new(), Vec::new());
    for p in all {
        match p.label.as_str() {
            "Mobile" if mobile.is_empty() => mobile = p.value.clone(),
            "Home" => home.push(p.value.as_str()),
            _ => business.push(p.value.as_str()),
        }
    }
    (mobile, home, business)
}

/// A birthday as Graph keeps one: a day at a time that is that day in every
/// zone Outlook shows it in.
fn birthday(raw: &str) -> Value {
    match crate::contacts::details::birthday_parts(raw) {
        Some((year, month, day)) => {
            let year = year.map_or(NO_YEAR.to_string(), |y| format!("{y:04}"));
            json!(format!("{year}-{month:02}-{day:02}T11:59:00Z"))
        }
        None => Value::Null,
    }
}

/// The raw parts of a card's name and the organization's second part, which
/// the Contacts page does not keep apart.
fn property(card: &str, name: &str) -> Vec<String> {
    use crate::contacts::vcard::{
        property_name, split_unescaped, split_vcard_line, unescape_vcard_text, unfold_vcard,
    };
    unfold_vcard(card)
        .lines()
        .filter_map(split_vcard_line)
        .find(|(p, _)| property_name(p).eq_ignore_ascii_case(name))
        .map(|(_, v)| {
            split_unescaped(v.trim(), ';')
                .into_iter()
                .map(|p| unescape_vcard_text(p).trim().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// The fields to send for `card`: those that differ from `before`, the card
/// Graph gave, or all there are for a new contact.
pub(super) fn fields(card: &str, before: Option<&str>) -> Value {
    let new = parse_vcard_fields(card).unwrap_or_default();
    let old = before.and_then(parse_vcard_fields).unwrap_or_default();
    let fresh = before.is_none();
    let mut out = Map::new();
    if fresh || new.name != old.name {
        let n = property(card, "N");
        let part = |i: usize| n.get(i).cloned().unwrap_or_default();
        out.insert("surname".into(), json!(part(0)));
        out.insert("givenName".into(), json!(part(1)));
        out.insert("middleName".into(), json!(part(2)));
        if fresh {
            out.insert("title".into(), json!(part(3)));
            out.insert("generation".into(), json!(part(4)));
        }
    }
    let mut plain = |key: &str, new: &str, old: &str| {
        if new.trim() != old.trim() {
            out.insert(key.into(), json!(new.trim()));
        }
    };
    plain("nickName", &new.nickname, &old.nickname);
    plain("companyName", &new.org, &old.org);
    plain("jobTitle", &new.title, &old.title);
    plain("personalNotes", &new.note, &old.note);
    let first = |c: &ContactDetails| c.urls.first().cloned().unwrap_or_default();
    plain("businessHomePage", &first(&new), &first(&old));
    // The form writes the company alone: a department not in the new card
    // was not taken off, only not shown.
    let department = |c: &str| property(c, "ORG").get(1).cloned().unwrap_or_default();
    let (d, had) = (department(card), before.map(department).unwrap_or_default());
    if !d.is_empty() {
        plain("department", &d, &had);
    }
    let addresses =
        |c: &ContactDetails| -> Vec<String> { c.emails.iter().map(|e| e.value.clone()).collect() };
    if addresses(&new) != addresses(&old) {
        let all: Vec<Value> = new
            .emails
            .iter()
            .map(|e| json!({"address": e.value, "name": new.name}))
            .collect();
        out.insert("emailAddresses".into(), json!(all));
    }
    let (now, had) = (phones(&new.phones), phones(&old.phones));
    if now.0 != had.0 {
        out.insert("mobilePhone".into(), json!(now.0));
    }
    if now.1 != had.1 {
        out.insert("homePhones".into(), json!(now.1));
    }
    if now.2 != had.2 {
        out.insert("businessPhones".into(), json!(now.2));
    }
    let places = |c: &ContactDetails| -> [Option<Postal>; 3] {
        let mut slots: [Option<Postal>; 3] = [None, None, None];
        for p in &c.postal {
            let at = match p.label.as_str() {
                "Work" => 0,
                "Home" => 1,
                _ => 2,
            };
            // Two of one kind: the second goes where there is room.
            if let Some(at) = [at, 2, 1, 0].into_iter().find(|i| slots[*i].is_none()) {
                slots[at] = Some(p.clone());
            }
        }
        slots
    };
    let (now, had) = (places(&new), places(&old));
    for (i, (key, _)) in ADDRESSES.iter().enumerate() {
        let (now, had) = (now[i].as_ref(), had[i].as_ref());
        if address(now) != address(had) {
            out.insert((*key).into(), address(now));
        }
    }
    if new.birthday_raw != old.birthday_raw {
        out.insert("birthday".into(), birthday(&new.birthday_raw));
    }
    // Graph makes the name shown up anew from what it is sent, unless told.
    if !out.is_empty() {
        out.insert("displayName".into(), json!(new.name));
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contacts::{patched_vcard, ContactEdit};

    fn ann() -> Value {
        json!({
            "id": "AAMk=1", "displayName": "Ann Marie Lee", "givenName": "Ann",
            "middleName": "Marie", "surname": "Lee", "title": "Dr.", "generation": null,
            "nickName": "Annie", "companyName": "Acme; Sons", "department": "Sales",
            "jobTitle": "Lead", "personalNotes": "Likes\nlists\n",
            "emailAddresses": [{"name": "Ann", "address": "ann@x.org"}, {"address": "a@y.org"}],
            "businessPhones": ["1", "2"], "homePhones": ["3"], "mobilePhone": "4",
            "homeAddress": {"street": "1 Road", "city": "Town", "postalCode": "123"},
            "businessAddress": {}, "otherAddress": {},
            "birthday": "1604-04-12T11:59:00Z", "businessHomePage": "https://x.org",
            "categories": ["Blue category"]
        })
    }

    /// What the contact form saves when nothing was typed.
    fn untouched(card: &str) -> ContactEdit {
        let c = parse_vcard_fields(card).unwrap();
        ContactEdit {
            name: c.name.clone(),
            nickname: c.nickname.clone(),
            org: c.org.clone(),
            title: c.title.clone(),
            note: c.note.clone(),
            emails: c.emails.clone(),
            phones: c.phones.clone(),
            urls: c.urls.clone(),
            addresses: c.postal.clone(),
            birthday: c.birthday_raw.clone(),
            ..Default::default()
        }
    }

    #[test]
    fn a_contact_reads_as_a_card() {
        let card = card(&ann());
        let c = parse_vcard_fields(&card).unwrap();
        assert_eq!(
            (c.name.as_str(), c.org.as_str()),
            ("Ann Marie Lee", "Acme; Sons")
        );
        assert_eq!(c.eds_uid, uid("AAMk=1"));
        assert_eq!(c.birthday_raw, "--04-12");
        assert_eq!(c.emails.len(), 2);
        let phones: Vec<_> = c
            .phones
            .iter()
            .map(|p| (p.label.as_str(), p.value.as_str()))
            .collect();
        assert_eq!(
            phones,
            [("Mobile", "4"), ("Work", "1"), ("Work", "2"), ("Home", "3")]
        );
        assert_eq!(c.postal[0].locality, "Town");
    }

    #[test]
    fn a_save_with_nothing_changed_sends_nothing() {
        let before = card(&ann());
        let after = patched_vcard(&before, &untouched(&before));
        assert_eq!(fields(&after, Some(&before)), json!({}));
    }

    #[test]
    fn only_what_changed_is_sent() {
        let before = card(&ann());
        let mut e = untouched(&before);
        e.org = "Beta".into();
        e.phones.retain(|p| p.label != "Home");
        e.birthday = "1985-04-12".into();
        let sent = fields(&patched_vcard(&before, &e), Some(&before));
        assert_eq!(
            sent,
            json!({"displayName": "Ann Marie Lee", "companyName": "Beta", "homePhones": [],
                   "birthday": "1985-04-12T11:59:00Z"})
        );
        let mut e = untouched(&before);
        e.name = "Ann Li".into();
        e.birthday = String::new();
        e.addresses.clear();
        let sent = fields(&patched_vcard(&before, &e), Some(&before));
        assert_eq!(sent["displayName"], "Ann Li");
        assert_eq!(
            (&sent["givenName"], &sent["surname"]),
            (&json!("Ann"), &json!("Li"))
        );
        assert!(sent["birthday"].is_null() && sent.get("birthday").is_some());
        assert_eq!(sent["homeAddress"]["street"], "");
        assert!(sent.get("title").is_none() && sent.get("department").is_none());
    }

    #[test]
    fn a_new_contact_sends_what_it_has() {
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Bob Ray\r\nN:Ray;Bob;;;\r\nORG:Acme;Lab\r\n\
                    TEL;TYPE=CELL:1\r\nTEL;TYPE=CELL:2\r\nADR;TYPE=HOME:;Flat 2;1 Road;Town;;9;\r\n\
                    ADR;TYPE=HOME:;;2 Road;Town;;9;\r\nEND:VCARD\r\n";
        let sent = fields(card, None);
        assert_eq!(sent["givenName"], "Bob");
        assert_eq!(sent["department"], "Lab");
        assert_eq!(
            (&sent["mobilePhone"], &sent["businessPhones"]),
            (&json!("1"), &json!(["2"]))
        );
        assert_eq!(sent["homeAddress"]["street"], "Flat 2\n1 Road");
        assert_eq!(sent["otherAddress"]["street"], "2 Road");
        assert!(sent.get("birthday").is_none() && sent.get("emailAddresses").is_none());
    }
}
