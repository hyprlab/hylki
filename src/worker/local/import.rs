//! Importing mail into On This Computer (#552). The whole import is planned
//! at once (see [`import_plan`](crate::worker::import_plan)), then a batch is
//! stored each step between requests. A message whose Message-ID its folder
//! already holds is left out, so importing twice adds nothing.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;

use super::maildir::INBOX;
use super::LocalWorker;
use crate::i18n::i18n_f;
use crate::worker::import_plan::{message_id_of, plan, read_mail, ImportMail, MailSource};
use crate::worker::WorkerEvent;

/// Messages stored a step.
const BATCH: usize = 50;

/// One message to import, and the local folder it goes to.
struct Item {
    source: MailSource,
    dest: String,
}

/// An import under way.
#[derive(Default)]
pub(super) struct Import {
    queue: VecDeque<Item>,
    total: usize,
    stored: usize,
    /// Already in the folder, or in the import twice.
    held: usize,
    /// Marked as deleted by its mbox file.
    left_out: usize,
    failed: usize,
    /// The first failure's reason, for the report.
    error: Option<String>,
    /// The Message-IDs each folder holds, read when the first message for
    /// it comes up.
    known: HashMap<String, HashSet<String>>,
    dests: BTreeSet<String>,
}

impl Import {
    pub(super) fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

impl<E: Fn(WorkerEvent)> LocalWorker<E> {
    /// Plan an import of `sources`, message files and mail folders, behind
    /// any import under way. Everything goes into the folder `into`, or,
    /// with none, each message into the folder it was kept in.
    pub(super) fn on_import(&mut self, sources: Vec<PathBuf>, into: Option<String>) {
        let own = self.store.root().canonicalize().ok();
        for source in sources {
            let planned = if source
                .canonicalize()
                .ok()
                .is_some_and(|s| Some(&s) == own.as_ref())
            {
                Ok(Vec::new())
            } else {
                plan(&source)
            };
            match planned {
                Ok(items) => {
                    tracing::info!(
                        "local mail: importing {} message(s) from {}",
                        items.len(),
                        source.display()
                    );
                    self.import.total += items.len();
                    self.import.queue.extend(items.into_iter().map(|i| {
                        Item {
                            source: i.source,
                            dest: into
                                .clone()
                                .or(i.folder)
                                .unwrap_or_else(|| INBOX.to_string()),
                        }
                    }));
                }
                Err(e) => (self.emit)(WorkerEvent::error(i18n_f(
                    "Could not import {path}: {e}",
                    &[("path", &source.display().to_string()), ("e", &e)],
                ))),
            }
        }
    }

    /// Store the next batch; once the queue is empty, show what came in.
    pub(super) fn import_step(&mut self) {
        let mut import = std::mem::take(&mut self.import);
        self.store.hold_uid_files(true);
        for _ in 0..BATCH {
            let Some(item) = import.queue.pop_front() else {
                break;
            };
            if let Err(e) = self.import_one(&mut import, item) {
                import.failed += 1;
                tracing::warn!("local mail: a message could not be imported: {e}");
                import.error.get_or_insert(e.to_string());
            }
        }
        self.store.hold_uid_files(false);
        let done = import.stored + import.held + import.left_out + import.failed;
        if import.queue.is_empty() {
            tracing::info!(
                "local mail: imported {} message(s), {} already here, {} marked deleted, {} failed",
                import.stored,
                import.held,
                import.left_out,
                import.failed
            );
            (self.emit)(WorkerEvent::Status(String::new()));
            (self.emit)(WorkerEvent::MailImported {
                stored: import.stored,
                held: import.held,
                failed: import.failed,
                error: import.error.take(),
            });
            self.refresh_folders();
            for dest in &import.dests {
                if !self.unread_folders.contains(dest) {
                    self.unread_folders.push(dest.clone());
                }
            }
            self.import = Import::default();
            return;
        }
        (self.emit)(WorkerEvent::Status(i18n_f(
            "Importing {done} of {total} messages…",
            &[
                ("done", &done.to_string()),
                ("total", &import.total.to_string()),
            ],
        )));
        self.import = import;
    }

    /// Store one message unless its folder has it, and count it.
    fn import_one(&mut self, import: &mut Import, item: Item) -> std::io::Result<()> {
        let Some(ImportMail {
            raw,
            flags,
            keywords,
        }) = read_mail(&item.source)?
        else {
            import.left_out += 1;
            return Ok(());
        };
        if !import.known.contains_key(&item.dest) {
            let ids: HashSet<String> = if self.store.has_folder(&item.dest) {
                let folder_id = self.folder_id(&item.dest);
                self.read_folder(folder_id, &item.dest)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|m| m.message_id)
                    .filter(|id| !id.is_empty())
                    .collect()
            } else {
                HashSet::new()
            };
            import.known.insert(item.dest.clone(), ids);
        }
        if let Some(id) = message_id_of(&raw) {
            let known = import.known.entry(item.dest.clone()).or_default();
            if !known.insert(id) {
                import.held += 1;
                return Ok(());
            }
        }
        self.store.deliver(&item.dest, &raw, &flags, &keywords)?;
        import.stored += 1;
        import.dests.insert(item.dest);
        Ok(())
    }
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
