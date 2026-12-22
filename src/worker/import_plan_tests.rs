use super::super::local::maildir::tests::Scratch;
use super::*;

const MBOX: &str = "From a@x Tue Jul  1 10:52:37 2025\n\
From: a@x\n\
Subject: one\n\
Message-ID: <one@x>\n\
Status: RO\n\
\n\
Hello\n\
>From the archive\n\
\n\
From b@x Tue Jul  1 10:53:00 2025\n\
From: b@x\n\
Subject: two\n\
Message-ID: <two@x>\n\
X-Mozilla-Status: 0005\n\
\n\
Body two\n\
\n\
From c@x Tue Jul  1 10:54:00 2025\n\
From: c@x\n\
Subject: gone\n\
X-Mozilla-Status: 0009\n\
\n\
Deleted\n";

#[test]
fn an_mbox_splits_on_its_from_lines_and_reads_its_flags() {
    let dir = Scratch::new();
    let file = dir.path().join("Lists.mbox");
    std::fs::write(&file, MBOX).unwrap();
    let items = plan_mbox(&file).unwrap();
    assert_eq!(items.len(), 3);
    assert!(items.iter().all(|i| i.folder.as_deref() == Some("Lists")));
    let ImportMail { raw, flags, .. } = read_mail(&items[0].source).unwrap().unwrap();
    let text = String::from_utf8(raw).unwrap();
    assert!(text.starts_with("From: a@x\n"));
    assert!(text.ends_with("Hello\nFrom the archive\n"), "{text:?}");
    assert_eq!(flags, "S");
    let flags = read_mail(&items[1].source).unwrap().unwrap().flags;
    assert_eq!(flags, "FS");
    // Thunderbird's expunged flag: left out.
    assert!(read_mail(&items[2].source).unwrap().is_none());
}

/// A conversation saved as a file (#398) reads back message for message.
#[test]
fn a_saved_conversation_imports_byte_for_byte() {
    let one = b"From: a@x\r\nSubject: one\r\n\r\nFrom here\r\n>From there\r\n".to_vec();
    let two = b"From: b@x\nSubject: two\n\nFrom me\n".to_vec();
    let dir = Scratch::new();
    let file = dir.path().join("Plans.mbox");
    std::fs::write(
        &file,
        crate::mail::message_file::mbox_of(&[(0, one.clone()), (60, two.clone())]),
    )
    .unwrap();
    let items = plan_mbox(&file).unwrap();
    assert_eq!(items.len(), 2);
    let raw = read_mail(&items[0].source).unwrap().unwrap().raw;
    assert_eq!(raw, one);
    let raw = read_mail(&items[1].source).unwrap().unwrap().raw;
    assert_eq!(raw, two);
}

#[test]
fn thunderbird_folders_nest_by_their_sbd_directories() {
    let dir = Scratch::new();
    assert_eq!(mbox_folder(&dir.path().join("Inbox")), INBOX);
    assert_eq!(
        mbox_folder(&dir.path().join("Work.sbd/Projects.sbd/Old")),
        "Work/Projects/Old"
    );
    assert_eq!(mbox_folder(&dir.path().join("Lists.mbox")), "Lists");
}

/// A tree the way Evolution and Dovecot keep it, a folder nested on disk,
/// and a message waiting to be expunged.
pub(in crate::worker) fn source_tree(root: &Path) {
    let msg = |id: &str| format!("From: a@x\r\nSubject: s\r\nMessage-ID: <{id}>\r\n\r\nb\r\n");
    for d in [
        "cur",
        "new",
        "tmp",
        ".Work_2E2025/cur",
        ".Trash/cur",
        "Nested/cur",
        "Nested/Deeper/cur",
    ] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    std::fs::write(root.join("cur/1.a.h:2,S"), msg("in@x")).unwrap();
    std::fs::write(root.join("new/2.b.h"), msg("new@x")).unwrap();
    std::fs::write(root.join(".Work_2E2025/cur/3.c.h:2,Fa"), msg("work@x")).unwrap();
    std::fs::write(root.join(".Work_2E2025/dovecot-keywords"), "0 Urgent\n").unwrap();
    std::fs::write(root.join(".Trash/cur/4.d.h:2,ST"), msg("gone@x")).unwrap();
    std::fs::write(root.join("Nested/Deeper/cur/5.e.h:2,"), msg("deep@x")).unwrap();
}

#[test]
fn a_maildir_tree_is_planned_folder_by_folder() {
    let dir = Scratch::new();
    let root = dir.path().join("evolution");
    source_tree(&root);
    let items = plan_maildir(&root).unwrap();
    let mut got: Vec<(String, String, Vec<String>)> = items
        .iter()
        .map(|i| match &i.source {
            MailSource::File {
                flags, keywords, ..
            } => (i.folder.clone().unwrap(), flags.clone(), keywords.clone()),
            _ => unreachable!(),
        })
        .collect();
    got.sort();
    assert_eq!(
        got,
        [
            ("INBOX".into(), String::new(), vec![]),
            ("INBOX".into(), "S".into(), vec![]),
            ("Nested/Deeper".into(), String::new(), vec![]),
            ("Work.2025".into(), "F".into(), vec!["Urgent".to_string()]),
        ]
    );
}

/// A folder that is no Maildir gives the mail files in it, and
/// Thunderbird's nested folders; anything else is passed over.
#[test]
fn a_folder_of_files_gives_the_messages_in_it() {
    let dir = Scratch::new();
    let root = dir.path().join("export");
    std::fs::create_dir_all(root.join("Work.sbd")).unwrap();
    let one = "From: a@x\nSubject: one\nMessage-ID: <One@x>\n\nb\n";
    std::fs::write(root.join("one.eml"), one).unwrap();
    // As Evolution saves a message.
    std::fs::write(root.join("two.eml"), format!("From a@x Tue\n{one}")).unwrap();
    std::fs::write(root.join("Work"), MBOX).unwrap();
    std::fs::write(root.join("Work.msf"), "// index").unwrap();
    std::fs::write(root.join("Empty"), "").unwrap();
    std::fs::write(root.join("notes.txt"), "From: me").unwrap();
    std::fs::write(root.join("Work.sbd/Old"), MBOX).unwrap();
    let items = plan(&root).unwrap();
    let mut count = std::collections::BTreeMap::new();
    for i in &items {
        *count.entry(i.folder.as_deref()).or_insert(0) += 1;
    }
    assert_eq!(
        count.into_iter().collect::<Vec<_>>(),
        [(None, 2), (Some("Work"), 3), (Some("Work/Old"), 3)]
    );
    let mail = read_mail(&plan(&root.join("one.eml")).unwrap()[0].source)
        .unwrap()
        .unwrap();
    assert_eq!(
        (mail.raw.as_slice(), mail.flags.as_str()),
        (one.as_bytes(), "S")
    );
    assert_eq!(exact_message_id(&mail.raw).as_deref(), Some("One@x"));
    assert_eq!(message_id_of(&mail.raw).as_deref(), Some("one@x"));
    assert!(plan(&root.join("notes.txt")).is_err());
    assert!(plan(&root.join("Empty")).unwrap().is_empty());
}

#[test]
fn only_a_date_a_server_would_take_is_kept() {
    let dated = |d: &str| sent_at(format!("Subject: s\nDate: {d}\n\nb\n").as_bytes());
    assert_eq!(dated("Tue, 1 Jul 2025 11:52:37 +0200"), Some(1_751_363_557));
    assert_eq!(dated("Tue, 1 Jul 2098 11:52:37 +0200"), None);
    assert_eq!(dated("Wed, 1 Jan 1969 11:52:37 +0200"), None);
    assert_eq!(sent_at(b"Subject: s\n\nb\n"), None);
}
