//! Answers given from the reader that are remembered: the lists
//! unsubscribed from (unsubscribed.toml), the invitations answered
//! (invites.toml), the answers to meetings made here (guest_answers.toml) and
//! the read receipts sent or declined (receipts.toml).
//! Also the receipts that came back for mail sent (read_by.toml), and the
//! unchecked OpenPGP keys the composer was told to use (accepted_keys.toml)
//! and which keys' passphrases are in the keyring (passphrases.toml).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::{config_file, read_toml, save_plain_toml, save_private_toml};

/// A mailing list the user has unsubscribed from through the reader's
/// button, so a later message from the same list can say so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct UnsubscribedList {
    /// [`crate::models::Unsubscribe::key`]: the List-Id, or the From address.
    pub(crate) key: String,
    /// Who the mail came from, for the record.
    #[serde(default)]
    pub(crate) name: String,
    /// Unix seconds of the request.
    #[serde(default)]
    pub(crate) at: i64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct UnsubscribedFile {
    #[serde(default)]
    lists: Vec<UnsubscribedList>,
}

fn unsubscribed_path() -> Option<PathBuf> {
    config_file("unsubscribed.toml")
}

/// The lists left through the reader's Unsubscribe button, newest last.
pub(crate) fn load_unsubscribed() -> Vec<UnsubscribedList> {
    read_toml::<UnsubscribedFile>(unsubscribed_path())
        .unwrap_or_default()
        .lists
}

pub(crate) fn save_unsubscribed(lists: &[UnsubscribedList]) {
    let file = UnsubscribedFile {
        lists: lists.to_vec(),
    };
    save_plain_toml(unsubscribed_path(), &file);
}

/// How many answered invitations are remembered. An invitation is
/// answered far more often than a mailing list is left, and the file is
/// read at every start — the oldest fall off rather than growing it
/// without end. A meeting whose answer has been forgotten simply offers
/// the buttons again.
const INVITE_ANSWER_LIMIT: usize = 500;

/// A meeting invitation answered through the reader's buttons (#223), so
/// the card says so when the message is opened again. The organizer's
/// calendar is the record that counts; this is only what the reader shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct InviteAnswer {
    /// [`crate::models::Invite::key`]: the event's UID, plus the occurrence
    /// when the answer was to one of a series.
    pub(crate) key: String,
    /// The `PARTSTAT` sent: ACCEPTED, TENTATIVE or DECLINED.
    pub(crate) status: String,
    /// Unix seconds of the answer.
    #[serde(default)]
    pub(crate) at: i64,
    /// What the meeting was called, for the record.
    #[serde(default)]
    pub(crate) summary: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct InviteAnswerFile {
    #[serde(default)]
    answers: Vec<InviteAnswer>,
}

fn invites_path() -> Option<PathBuf> {
    config_file("invites.toml")
}

/// The invitations answered through the reader, newest last.
pub(crate) fn load_invite_answers() -> Vec<InviteAnswer> {
    read_toml::<InviteAnswerFile>(invites_path())
        .unwrap_or_default()
        .answers
}

pub(crate) fn save_invite_answers(answers: &[InviteAnswer]) {
    let kept = answers.len().saturating_sub(INVITE_ANSWER_LIMIT);
    let file = InviteAnswerFile {
        answers: answers[kept..].to_vec(),
    };
    save_plain_toml(invites_path(), &file);
}

/// How many answers of other people are remembered, oldest dropped first.
const GUEST_ANSWER_LIMIT: usize = 1000;

/// The last answer someone mailed to a meeting made here (#899), so an
/// older one opened after it does not take its place on the event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GuestAnswer {
    /// The event's UID, plus the occurrence's moment when the answer was to
    /// one of a series.
    pub(crate) key: String,
    pub(crate) email: String,
    /// Unix seconds the answer was given at.
    #[serde(default)]
    pub(crate) at: i64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct GuestAnswerFile {
    #[serde(default)]
    answers: Vec<GuestAnswer>,
}

fn guest_answers_path() -> Option<PathBuf> {
    config_file("guest_answers.toml")
}

/// The answers other people gave, newest last.
pub(crate) fn load_guest_answers() -> Vec<GuestAnswer> {
    read_toml::<GuestAnswerFile>(guest_answers_path())
        .unwrap_or_default()
        .answers
}

pub(crate) fn save_guest_answers(answers: &[GuestAnswer]) {
    let kept = answers.len().saturating_sub(GUEST_ANSWER_LIMIT);
    let file = GuestAnswerFile {
        answers: answers[kept..].to_vec(),
    };
    save_plain_toml(guest_answers_path(), &file);
}

/// How many answered receipt requests are remembered, oldest dropped
/// first. The server keeps its own mark where it can (`$MDNSent`); this
/// covers the accounts that keep none, and the moment before a sync.
const RECEIPT_ANSWER_LIMIT: usize = 1000;

/// A request for a read receipt (#520) that was answered, so it is not
/// asked about again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ReceiptAnswer {
    /// The Message-ID of the message that asked, bare.
    pub(crate) key: String,
    /// Whether a receipt was sent; false when the request was ignored.
    #[serde(default)]
    pub(crate) sent: bool,
    /// Unix seconds of the answer.
    #[serde(default)]
    pub(crate) at: i64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct ReceiptAnswerFile {
    #[serde(default)]
    answers: Vec<ReceiptAnswer>,
}

fn receipts_path() -> Option<PathBuf> {
    config_file("receipts.toml")
}

/// The receipt requests answered, newest last.
pub(crate) fn load_receipts() -> Vec<ReceiptAnswer> {
    read_toml::<ReceiptAnswerFile>(receipts_path())
        .unwrap_or_default()
        .answers
}

pub(crate) fn save_receipts(answers: &[ReceiptAnswer]) {
    let kept = answers.len().saturating_sub(RECEIPT_ANSWER_LIMIT);
    let file = ReceiptAnswerFile {
        answers: answers[kept..].to_vec(),
    };
    save_plain_toml(receipts_path(), &file);
}

/// How many sent messages waiting for a receipt, and how many receipts
/// that came back, are remembered, oldest dropped first.
const READ_BY_LIMIT: usize = 2000;

/// A read receipt that came back (#520): the message `key` was shown to
/// `by` at `at`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ReadBy {
    /// The Message-ID of the message read, bare.
    pub(crate) key: String,
    /// The address it was shown to.
    #[serde(default)]
    pub(crate) by: String,
    /// Unix seconds.
    #[serde(default)]
    pub(crate) at: i64,
}

/// The mail sent that asked for a read receipt, and the receipts that
/// came back. The receipt mail itself is filed away once it is read, so
/// this is the only record of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ReadByFile {
    /// Message-IDs, bare, newest last.
    #[serde(default)]
    pub(crate) asked: Vec<String>,
    /// Newest last.
    #[serde(default)]
    pub(crate) read: Vec<ReadBy>,
}

fn read_by_path() -> Option<PathBuf> {
    config_file("read_by.toml")
}

pub(crate) fn load_read_by() -> ReadByFile {
    read_toml::<ReadByFile>(read_by_path()).unwrap_or_default()
}

pub(crate) fn save_read_by(file: &ReadByFile) {
    let asked = file.asked.len().saturating_sub(READ_BY_LIMIT);
    let read = file.read.len().saturating_sub(READ_BY_LIMIT);
    let file = ReadByFile {
        asked: file.asked[asked..].to_vec(),
        read: file.read[read..].to_vec(),
    };
    save_plain_toml(read_by_path(), &file);
}

/// An unchecked OpenPGP key the user chose to encrypt to anyway. The address
/// goes with the fingerprint, so a different key turning up for the address
/// asks again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AcceptedKey {
    /// Lowercased.
    pub(crate) addr: String,
    pub(crate) fingerprint: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct AcceptedKeysFile {
    #[serde(default)]
    pub(super) keys: Vec<AcceptedKey>,
}

fn accepted_keys_path() -> Option<PathBuf> {
    config_file("accepted_keys.toml")
}

/// The keys **Send Anyway** was answered for.
pub(crate) fn load_accepted_keys() -> Vec<AcceptedKey> {
    read_toml::<AcceptedKeysFile>(accepted_keys_path())
        .unwrap_or_default()
        .keys
}

/// Remember these keys beside those already accepted. Who someone writes to
/// encrypted stays owner-only.
pub(crate) fn accept_keys(new: &[AcceptedKey]) {
    let mut keys = load_accepted_keys();
    for key in new {
        if !keys.contains(key) {
            keys.push(key.clone());
        }
    }
    let file = AcceptedKeysFile { keys };
    save_private_toml(accepted_keys_path(), &file, "accepted_keys.toml", true);
}

/// Keep only the accepted keys `keep` says to: Send asks about the others again.
pub(crate) fn retain_accepted_keys(keep: impl Fn(&AcceptedKey) -> bool) {
    let mut keys = load_accepted_keys();
    keys.retain(keep);
    let file = AcceptedKeysFile { keys };
    save_private_toml(accepted_keys_path(), &file, "accepted_keys.toml", true);
}

/// The keys whose passphrase the user had remembered, by fingerprint. The
/// passphrases are in the keyring; this says which to ask it for, as some
/// keyrings ask their user about every read (#466).
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct PassphrasesFile {
    #[serde(default)]
    kept: Vec<String>,
}

fn passphrases_path() -> Option<PathBuf> {
    config_file("passphrases.toml")
}

fn kept_passphrases() -> Vec<String> {
    read_toml::<PassphrasesFile>(passphrases_path())
        .unwrap_or_default()
        .kept
}

/// Whether the passphrase of the key with this fingerprint is in the keyring.
pub(crate) fn keeps_passphrase(fingerprint: &str) -> bool {
    kept_passphrases()
        .iter()
        .any(|f| f.eq_ignore_ascii_case(fingerprint))
}

/// Note that it is there, or no longer is.
pub(super) fn note_passphrase(fingerprint: &str, kept: bool) {
    let mut file = PassphrasesFile {
        kept: kept_passphrases(),
    };
    file.kept.retain(|f| !f.eq_ignore_ascii_case(fingerprint));
    if kept {
        file.kept.push(fingerprint.to_string());
    }
    save_private_toml(passphrases_path(), &file, "passphrases.toml", true);
}
