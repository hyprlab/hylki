use std::cell::RefCell;
use std::rc::Rc;

use super::super::maildir::tests::Scratch;
use super::super::maildir::Maildir;
use super::*;
use crate::cache::Cache;
use crate::worker::import_plan::tests::source_tree;

#[test]
fn an_import_stores_everything_once() {
    let dir = Scratch::new();
    let src = dir.path().join("evolution");
    source_tree(&src);
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    let store = Maildir::open(dir.path().join("local")).unwrap();
    let mut w = LocalWorker::new(
        1,
        crate::config::local_account(),
        store,
        Some(Cache::in_memory().unwrap()),
        move |e| sink.borrow_mut().push(e),
    );
    for _ in 0..2 {
        w.on_import(vec![src.clone()], None);
        while !w.import.is_empty() {
            w.import_step();
        }
    }
    assert_eq!(w.store.scan(INBOX).unwrap().len(), 2);
    let work = w.store.scan("Work.2025").unwrap();
    assert_eq!(work.len(), 1);
    assert_eq!(work[0].keywords, ["Urgent"]);
    assert!(work[0].has('F'));
    assert_eq!(w.store.scan("Nested/Deeper").unwrap().len(), 1);
    assert!(w.folder("Work.2025").is_some());
    let reports: Vec<(usize, usize, usize)> = events
        .borrow()
        .iter()
        .filter_map(|e| match e {
            WorkerEvent::MailImported {
                stored,
                held,
                failed,
                ..
            } => Some((*stored, *held, *failed)),
            _ => None,
        })
        .collect();
    assert_eq!(reports, [(4, 0, 0), (0, 4, 0)]);
    // Into one folder, whatever folders it was in.
    w.on_import(vec![src], Some("All".into()));
    w.import_step();
    assert_eq!(w.store.scan("All").unwrap().len(), 4);
    // Its own tree is not imported into itself.
    let own = w.store.root().to_path_buf();
    w.on_import(vec![own], None);
    assert!(w.import.is_empty());
}
