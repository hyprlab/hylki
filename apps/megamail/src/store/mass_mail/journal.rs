//! One private source snapshot, followed by small write-ahead records. The worker
//! may receive a message only after its Sending record has reached disk.
use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use super::{MassCampaignRun, RecipientSendState::*};
use megamail_core::config::write_private_file;
use serde::{Deserialize, Serialize};

type Wake = futures::channel::mpsc::UnboundedSender<()>;

#[derive(Serialize, Deserialize)]
pub(crate) enum Progress {
    Row(usize, super::RecipientSendState),
    Cancel,
    RetryFailed,
}

impl MassCampaignRun {
    pub(crate) fn apply(&mut self, change: &Progress) -> Result<(), String> {
        match change {
            Progress::Row(idx, state) => {
                let row = self.statuses.get_mut(*idx).ok_or("Invalid campaign row")?;
                match (&*row, state) {
                    (Queued, Sending { .. })
                    | (Sending { .. }, Sent | Failed(_) | Outbox | Unconfirmed(_) | Skipped) => {
                        row.clone_from(state);
                    }
                    (Sending { .. }, Queued) => {
                        self.next_idx = self.next_idx.min(*idx);
                        *row = Queued;
                    }
                    _ => return Err("Invalid campaign delivery transition".into()),
                }
            }
            Progress::Cancel => {
                self.cancelled = true;
                self.paused = false;
                for row in &mut self.statuses {
                    if *row == Queued {
                        *row = Skipped;
                    }
                }
            }
            Progress::RetryFailed => {
                for row in &mut self.statuses {
                    if matches!(row, Failed(_)) {
                        *row = Queued;
                    }
                }
                self.next_idx = 0;
                self.cancelled = false;
                self.paused = false;
            }
        }
        Ok(())
    }

    fn recover(file: File) -> Result<Self, String> {
        let mut reader = BufReader::new(file);
        let mut line = Vec::new();
        reader
            .read_until(b'\n', &mut line)
            .map_err(|e| e.to_string())?;
        if !line.ends_with(b"\n") {
            return Err("Incomplete campaign source".into());
        }
        let mut run: Self = serde_json::from_slice(&line).map_err(|e| e.to_string())?;
        if run.statuses.len() != run.draft.mass_recipients.len()
            || run.account_id.to_string() != run.draft.account_id
            || run
                .statuses
                .iter()
                .zip(&run.draft.mass_recipients)
                .any(|(s, r)| *s != if r.excluded { Skipped } else { Queued })
        {
            return Err("Invalid campaign source".into());
        }
        let mut committed = line.len() as u64;
        loop {
            line.clear();
            let n = reader
                .read_until(b'\n', &mut line)
                .map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            if !line.ends_with(b"\n") {
                // No dispatch was acknowledged for an incomplete record. If the
                // result tore, the preceding Sending still becomes unconfirmed.
                reader
                    .get_ref()
                    .set_len(committed)
                    .map_err(|e| e.to_string())?;
                break;
            }
            run.apply(&serde_json::from_slice(&line).map_err(|e| e.to_string())?)?;
            committed += n as u64;
        }
        for row in &mut run.statuses {
            if matches!(row, Sending { .. }) {
                *row = Unconfirmed("Interrupted during delivery. Check Sent and Outbox.".into());
            }
        }
        // Editor IDs and worker request IDs belong only to the previous session.
        run.draft.id = format!("recovered-campaign-{}", run.nonce);
        run.paused = run.statuses.contains(&Queued);
        Ok(run)
    }
}

pub(crate) struct CampaignJournal {
    path: PathBuf,
    _lock: File,
    writer: Option<Sender<Progress>>,
    pub ready: Receiver<Result<u64, String>>,
}

impl CampaignJournal {
    pub fn open(path: PathBuf, wake: Wake) -> Result<(Self, Option<MassCampaignRun>), String> {
        // Lock a stable inode across atomic source replacements and desktop instances.
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_added_extension("lock"))
            .map_err(|e| e.to_string())?;
        lock.try_lock()
            .map_err(|e| format!("Cannot lock campaign for delivery: {e}"))?;
        let mut journal = Self {
            path,
            _lock: lock,
            writer: None,
            ready: channel().1,
        };
        let run = match File::options().read(true).write(true).open(&journal.path) {
            Ok(file) => {
                let run = MassCampaignRun::recover(file)?;
                journal.start_writer(wake)?;
                Some(run)
            }
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        Ok((journal, run))
    }

    pub fn begin(&mut self, run: &MassCampaignRun, wake: Wake) -> Result<(), String> {
        let mut source = serde_json::to_string(run).map_err(|e| e.to_string())?;
        source.push('\n');
        write_private_file(&self.path, &source)
            .map_err(|e| format!("Cannot save campaign: {e}"))?;
        self.start_writer(wake)
    }

    fn start_writer(&mut self, wake: Wake) -> Result<(), String> {
        let mut file = File::options()
            .append(true)
            .open(&self.path)
            .map_err(|e| e.to_string())?;
        let (tx, rx) = channel::<Progress>();
        let (ready, events) = channel();
        std::thread::Builder::new()
            .name("campaign-journal".into())
            .spawn(move || {
                for change in rx {
                    let result = serde_json::to_vec(&change)
                        .map_err(std::io::Error::other)
                        .and_then(|mut line| {
                            line.push(b'\n');
                            file.write_all(&line)
                        })
                        .and_then(|_| file.sync_data());
                    if let Err(e) = result {
                        let _ = ready.send(Err(format!("Cannot save campaign progress: {e}")));
                        let _ = wake.unbounded_send(());
                        break;
                    }
                    if let Progress::Row(_, Sending { request_id }) = change {
                        let _ = ready.send(Ok(request_id));
                        let _ = wake.unbounded_send(());
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        self.writer = Some(tx);
        self.ready = events;
        Ok(())
    }

    pub fn record(&self, change: Progress) -> Result<(), String> {
        self.writer
            .as_ref()
            .ok_or("Campaign has no source")?
            .send(change)
            .map_err(|_| "Campaign journal stopped".into())
    }
}
