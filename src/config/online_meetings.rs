//! The accounts online meetings are made with, and the meetings made here
//! for events (#898), in online_meetings.toml. The sign-ins themselves are
//! in the keyring.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::{config_file, read_toml, save_private_toml};

/// A meeting service's account.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MeetingAccount {
    /// The service's id ("zoom").
    pub(crate) service: String,
    /// The app the sign-in runs as, where it is the user's own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) client_id: String,
    /// The address signed in with; empty while nobody is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) user: String,
}

/// A meeting made here for an event. Only these are changed or deleted with
/// their event: a link typed into one may be to a meeting others use too.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct KeptMeeting {
    pub(crate) service: String,
    pub(crate) user: String,
    pub(crate) id: String,
    /// The address people join at, which is how its event is found.
    pub(crate) link: String,
    /// What was added to the event's notes, to take it out again.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) note: String,
    /// What the service was last told: the name, and when (Unix seconds)
    /// and how long (minutes) where the meeting has a time of its own.
    #[serde(default)]
    pub(crate) topic: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) start: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) minutes: Option<u32>,
    /// Since when no event has it (Unix seconds): it is deleted once the
    /// change that did it can no longer be undone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) unused_since: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OnlineMeetingsFile {
    #[serde(default)]
    pub(crate) accounts: Vec<MeetingAccount>,
    #[serde(default)]
    pub(crate) meetings: Vec<KeptMeeting>,
}

impl OnlineMeetingsFile {
    /// The service's account, blank where there is none yet.
    pub(crate) fn account(&self, service: &str) -> MeetingAccount {
        self.accounts
            .iter()
            .find(|a| a.service == service)
            .cloned()
            .unwrap_or_else(|| MeetingAccount {
                service: service.to_string(),
                ..Default::default()
            })
    }

    pub(crate) fn set_account(&mut self, account: MeetingAccount) {
        self.accounts.retain(|a| a.service != account.service);
        if account.client_id.is_empty() && account.user.is_empty() {
            return;
        }
        self.accounts.push(account);
    }
}

fn path() -> Option<PathBuf> {
    config_file("online_meetings.toml")
}

pub(crate) fn load_online_meetings() -> OnlineMeetingsFile {
    read_toml(path()).unwrap_or_default()
}

/// Change the file, one change at a time: the calendar and the service's
/// threads both do.
pub(crate) fn update_online_meetings(change: impl FnOnce(&mut OnlineMeetingsFile)) {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let was = load_online_meetings();
    let mut file = was.clone();
    change(&mut file);
    if file != was {
        save_private_toml(path(), &file, "online_meetings.toml", true);
    }
}
