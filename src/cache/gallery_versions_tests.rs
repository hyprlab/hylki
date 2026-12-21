//! Tests of the gallery's file versions (#841).

use super::gallery_versions::version_key;
use super::test_util::*;
use super::*;
use crate::models::{AttachmentMeta, FolderKind, GalleryItem, GallerySort};

fn grouped() -> GalleryQuery<'static> {
    GalleryQuery {
        folders: &[],
        account_id: None,
        tokens: &[],
        bucket: 0,
        sort: GallerySort::Newest,
        limit: 50,
        offset: 0,
        data_cap: 10,
        group_versions: true,
    }
}

/// Message `uid`, sent at `uid * 100`, as `id` in answer to `refs`, with
/// `files` of (name, size).
fn send(c: &Cache, folder: &str, uid: u32, id: &str, refs: &str, files: &[(&str, u64)]) {
    add_msg(c, folder, uid, &format!("P{uid}"), "S", i64::from(uid) * 100);
    c.conn
        .execute(
            "UPDATE messages SET message_id = ?1, references_ = ?2 \
             WHERE account_id = 1 AND folder_path = ?3 AND uid = ?4",
            rusqlite::params![id, refs, folder, uid],
        )
        .unwrap();
    let metas: Vec<AttachmentMeta> = files
        .iter()
        .enumerate()
        .map(|(i, (name, size))| AttachmentMeta {
            idx: i as u32,
            name: name.to_string(),
            mime: String::new(),
            size: *size,
            section: String::new(),
        })
        .collect();
    c.save_attachment_meta(1, folder, uid, &metas);
}

fn cache() -> Cache {
    let c = Cache::in_memory().unwrap();
    add_folder(&c, "INBOX", FolderKind::Inbox);
    add_folder(&c, "Sent", FolderKind::Sent);
    c
}

/// (name, uid, versions) of a page.
fn page(c: &Cache, q: &GalleryQuery) -> Vec<(String, u32, u32)> {
    let (items, total) = c.gallery_page_and_total(q);
    assert_eq!(items.len() as u32, total, "page and total agree");
    items
        .into_iter()
        .map(|i| (i.name, i.uid, i.versions))
        .collect()
}

fn uids(items: &[GalleryItem]) -> Vec<u32> {
    items.iter().map(|i| i.uid).collect()
}

#[test]
fn a_file_changed_along_a_conversation_shows_once_as_its_newest() {
    let c = cache();
    send(&c, "INBOX", 1, "a", "", &[("Plan.docx", 10)]);
    send(&c, "Sent", 2, "b", "a", &[("Plan_v2.docx", 20)]);
    send(&c, "INBOX", 3, "c", "a b", &[("plan (1).docx", 30), ("map.pdf", 5)]);
    assert_eq!(
        page(&c, &grouped()),
        [("plan (1).docx".into(), 3, 3), ("map.pdf".into(), 3, 1)]
    );
    let newest = c.gallery_page(&grouped()).remove(0);
    let all = c.gallery_versions(&grouped(), &newest.version_key);
    assert_eq!(uids(&all), [1, 2, 3], "oldest first");

    // Off, every attachment is listed.
    let off = GalleryQuery {
        group_versions: false,
        ..grouped()
    };
    assert_eq!(c.gallery_page(&off).len(), 4);
}

#[test]
fn the_same_name_in_another_conversation_is_another_file() {
    let c = cache();
    send(&c, "INBOX", 1, "a", "", &[("invoice.pdf", 10)]);
    send(&c, "INBOX", 2, "b", "", &[("invoice.pdf", 20)]);
    // No Message-ID to tell the conversation by.
    send(&c, "INBOX", 3, "", "", &[("invoice.pdf", 30)]);
    send(&c, "INBOX", 4, "", "", &[("invoice.pdf", 40)]);
    assert!(page(&c, &grouped()).iter().all(|(_, _, n)| *n == 1));
    assert_eq!(page(&c, &grouped()).len(), 4);
}

#[test]
fn copies_and_unchanged_files_are_not_versions() {
    let c = cache();
    send(&c, "INBOX", 1, "a", "", &[("plan.docx", 10)]);
    // The same message in a second folder, encoded a little differently.
    send(&c, "Sent", 1, "a", "", &[("plan.docx", 11)]);
    // Passed on as it was.
    send(&c, "INBOX", 2, "b", "a", &[("plan.docx", 10)]);
    assert_eq!(page(&c, &grouped()).len(), 1);
    send(&c, "INBOX", 3, "c", "a", &[("plan.docx", 20)]);
    // Back to the first one: a step in the history of its own.
    send(&c, "INBOX", 4, "d", "a", &[("plan.docx", 10)]);
    assert_eq!(page(&c, &grouped()), [("plan.docx".into(), 4, 3)]);
}

/// Two files of one message are two files, however alike their names.
#[test]
fn files_sent_together_stay_apart() {
    let c = cache();
    send(&c, "INBOX", 1, "a", "", &[("trip (1).jpg", 10), ("trip (2).jpg", 20)]);
    send(&c, "INBOX", 2, "b", "a", &[("trip (3).jpg", 30)]);
    assert_eq!(page(&c, &grouped()).len(), 3);
}

/// A search that finds one version keeps the file and its whole history.
#[test]
fn a_search_finds_a_file_by_any_version() {
    let c = cache();
    send(&c, "INBOX", 1, "a", "", &[("plan.docx", 10)]);
    send(&c, "INBOX", 2, "b", "a", &[("plan.docx", 20)]);
    send(&c, "INBOX", 3, "c", "", &[("other.docx", 20)]);
    let tokens = ["p1".to_string()];
    let folders = [(1, "INBOX".to_string())];
    let q = GalleryQuery {
        tokens: &tokens,
        folders: &folders,
        account_id: Some(1),
        bucket: crate::models::type_bucket("plan.docx"),
        ..grouped()
    };
    assert_eq!(page(&c, &q), [("plan.docx".into(), 2, 2)]);
    let key = c.gallery_page(&q).remove(0).version_key;
    assert_eq!(uids(&c.gallery_versions(&q, &key)), [1, 2]);
}

#[test]
fn a_folder_out_of_scope_adds_no_versions() {
    let c = cache();
    send(&c, "INBOX", 1, "a", "", &[("plan.docx", 10)]);
    send(&c, "Sent", 2, "b", "a", &[("plan.docx", 20)]);
    let folders = [(1, "INBOX".to_string())];
    let q = GalleryQuery {
        folders: &folders,
        ..grouped()
    };
    assert_eq!(page(&c, &q), [("plan.docx".into(), 1, 1)]);
}

#[test]
fn paging_covers_every_file_once() {
    let c = cache();
    for uid in 1..=20 {
        let root = format!("r{}", uid % 7);
        send(&c, "INBOX", uid, &format!("m{uid}"), &root, &[("f.docx", uid.into())]);
    }
    let mut seen = Vec::new();
    for offset in (0..12).step_by(3) {
        let q = GalleryQuery {
            limit: 3,
            offset,
            ..grouped()
        };
        seen.extend(uids(&c.gallery_page(&q)));
    }
    assert_eq!(seen, [20, 19, 18, 17, 16, 15, 14]);
}

#[test]
fn version_marks_are_left_out_of_the_name() {
    let key = |name| version_key("", "a", name);
    let plan = key("Project Plan.docx");
    assert!(plan.is_some());
    for name in [
        "project_plan.docx",
        "Project-Plan (2).docx",
        "Project Plan_v2.docx",
        "Project Plan v1.3.docx",
        "Project Plan rev 4 final.docx",
        "Project Plan 2026-03-14.docx",
        "Project Plan_20260314_edited (1).DOCX",
    ] {
        assert_eq!(key(name), plan, "{name}");
    }
    for name in ["Project Plan 2.docx", "Project Plan.pdf", "Project Planv2.docx"] {
        assert_ne!(key(name), plan, "{name}");
    }
    // Names that say nothing about the file, and signatures.
    for name in ["image001.png", "IMG_2041.jpg", "attachment (2).pdf", "smime.p7s", "7.pdf"] {
        assert_eq!(key(name), None, "{name}");
    }
    // Nothing but the mark: the name itself, in one piece.
    assert!(key("final.docx").is_some());
    assert_eq!(version_key("", "", "plan.docx"), None);
}

/// `cargo test --release -- --ignored --nocapture grouping_speed`
#[test]
#[ignore = "a measurement, not a check"]
fn grouping_speed() {
    let c = cache();
    c.conn.execute_batch("BEGIN").unwrap();
    for i in 0..60_000u32 {
        let (id, root) = (format!("m{i}@example.com"), format!("m{}@example.com", i / 4 * 4));
        let refs = if i % 4 == 0 { "" } else { root.as_str() };
        send(&c, "INBOX", i, &id, refs, &[("Quarter report_v2.docx", u64::from(i) + 1)]);
    }
    c.conn.execute_batch("COMMIT").unwrap();
    for group_versions in [false, true] {
        let q = GalleryQuery {
            group_versions,
            ..grouped()
        };
        let t = std::time::Instant::now();
        let (mut items, total) = c.gallery_page_and_total(&q);
        eprintln!("grouped={group_versions} page+total={:?} n={total}", t.elapsed());
        let first = items.remove(0);
        if group_versions {
            let t = std::time::Instant::now();
            assert_eq!(c.gallery_versions(&q, &first.version_key).len(), 4);
            eprintln!("versions={:?}", t.elapsed());
        }
    }
}
