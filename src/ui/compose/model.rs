//! The composer's model: everything one open composer holds.

use super::attachments::AttachThumbs;
use super::types::{CloudLink, ComposeAccount, ComposeUndoEntry, Field, OwnMail};
use crate::config::{ComposeFormat, SignaturePosition};
use crate::contacts::Suggestion;
use crate::models::DraftOrigin;
use crate::ui::drop_zones::DropZones;
use crate::ui::rich_editor::RichEditor;

pub(crate) struct Compose {
    pub(super) accounts: Vec<ComposeAccount>,
    /// The rich-text (HTML) body editor.
    pub(super) editor: RichEditor,
    /// Signature currently appended to the body (so it can be swapped out).
    pub(super) current_sig: String,
    /// Whether signatures go in under a `-- ` line (Settings, read when the
    /// composer opens).
    pub(super) sig_dashes: bool,
    /// Where that signature sits against a quoted original (#237), so a
    /// signature added on an account switch lands in the same place.
    pub(super) signature_position: SignaturePosition,
    /// Files to attach.
    pub(super) attachments: Vec<std::path::PathBuf>,
    /// Thumbnails of the attached pictures and PDFs by path (#299), kept
    /// so a chip rebuild does not read and decode the file again. `None`
    /// is a file that would not decode.
    pub(super) attach_thumbs: AttachThumbs,
    /// The surfaces shown while files are dragged over the composer, set up
    /// once the view exists.
    pub(super) drop_zones: Option<std::rc::Rc<DropZones>>,
    /// When editing a queued Outbox message, the row this replaces once sent.
    pub(super) outbox_origin: Option<u32>,
    /// Recipient suggestions, filtered as the user types.
    pub(super) suggestions: Vec<Suggestion>,
    /// The Microsoft 365 accounts whose organization directory is searched
    /// too (#410), found once the composer opens. The LDAP directories are
    /// not: one switched on in Evolution while the composer is open counts
    /// as well (#307), and [`crate::contacts::directory::search`] keeps the list.
    pub(super) graph_directories: std::sync::Arc<Vec<crate::config::AccountConfig>>,
    /// The accounts that suggest only from their directory and their own
    /// mail (#410), with the addresses in that mail.
    pub(super) own_mail: OwnMail,
    /// The account the From row has picked, which decides whether
    /// `own_mail` narrows the suggestions.
    pub(super) from_account: u32,
    /// The accounts' new ids, for each time one was removed while this was
    /// open: a question or a body on its way still has the old ones.
    pub(super) account_changes: Vec<super::accounts_moved::AccountIds>,
    /// The identity the From row was left on when the accounts changed: the
    /// row says it changed, which it did not.
    pub(super) from_settled: Option<super::accounts_moved::IdentityKey>,
    /// What the directories answered for the recipient being typed.
    pub(super) directory_matches: Vec<Suggestion>,
    /// Bumped on every keystroke, so a slow directory's answer to an
    /// earlier fragment is dropped.
    pub(super) directory_generation: u64,
    /// The directory failures this composer has put in the status bar. A
    /// directory that keeps failing says so once here, not at every pause
    /// in the typing, and still once in the next composer (#307).
    pub(super) directory_errors_shown: std::collections::HashSet<String>,
    /// Shared autocomplete popover and which field it's currently attached to.
    pub(super) completion: gtk::Popover,
    pub(super) completion_field: Option<Field>,
    /// The list inside the popover + the keyboard-highlighted row, for arrow-key nav.
    pub(super) completion_list: Option<gtk::ListBox>,
    pub(super) completion_selected: usize,
    pub(super) completion_count: usize,
    /// Whether the popover is showing (read synchronously by the key handler).
    pub(super) completion_open: std::rc::Rc<std::cell::Cell<bool>>,
    /// Threading headers carried from the message being replied to.
    pub(super) in_reply_to: String,
    pub(super) references: String,
    pub(super) forwards: String,
    /// When editing an existing draft, its origin (replaced on save/send).
    pub(super) draft_origin: Option<DraftOrigin>,
    /// Editing a template (#360), kept at `draft_origin`: Save puts it back,
    /// and Send leaves it where it is.
    pub(super) template: bool,
    /// Stable id the app uses to track this composer across host moves.
    pub(super) compose_id: u32,
    /// Currently shown as a standalone window (drives the toggle-button icon).
    pub(super) windowed: bool,
    /// Whether this composer offers the inline/window toggle at all.
    pub(super) can_toggle: bool,
    pub(super) compact: bool,
    /// Whether the inline header carries the window decorations (see
    /// `ComposeInit::decorations`).
    pub(super) decorations: bool,
    /// A compact reply's field rows, revealed by the header button (#154)
    /// or from the start by the preference.
    pub(super) fields_shown: bool,
    /// The From is typed, in `custom_from_row`, not picked (#347).
    pub(super) custom_from: bool,
    /// The pane is too narrow for the full toolbar: everything but Cancel,
    /// Send and the fields chevron folds into the ⋯ menu (like the reader's
    /// header), so the window controls at the end never leave the canvas.
    pub(super) narrow: bool,
    /// Narrower still, a phone's width with longer labels than English: the
    /// save actions fold into the ⋯ menu too and Cancel is an icon.
    pub(super) tight: bool,
    /// The breakpoint of `tight`, set once the narrow header is measured.
    pub(super) tight_fold: adw::Breakpoint,
    /// A recipient/subject field was edited since open (body edits are tracked
    /// separately by the editor itself). Used for save-if-dirty.
    pub(super) fields_dirty: bool,
    /// The save-or-discard question is on screen (or about to be), so a
    /// second Escape in the moment before it appears asks nothing twice.
    pub(super) asking_discard: bool,
    /// OpenPGP (#133): sign the message; encrypt it to every recipient.
    pub(super) sign: bool,
    pub(super) encrypt: bool,
    /// It quotes or copies a message that arrived encrypted.
    pub(super) from_encrypted: bool,
    /// Ask for a read receipt (#520).
    pub(super) request_receipt: bool,
    /// S/MIME (#478, #847): sign and encrypt, instead of OpenPGP.
    pub(super) smime: super::smime::SmimeState,
    /// How important the message is marked (#563).
    pub(super) importance: crate::models::Importance,
    /// The OpenPGP send check is running on a worker thread.
    pub(super) pgp_checking: bool,
    /// What the last passing OpenPGP check covered (From, key, encrypt,
    /// recipients); a Send with the same passes straight on.
    pub(super) pgp_cleared: Option<Vec<String>>,
    /// Sign was set by hand, so it no longer follows the From account's
    /// default (#267).
    pub(super) sign_touched: bool,
    /// The state the composer itself last put the Sign toggle in, until its
    /// `toggled` arrives: that one is not the user's.
    pub(super) sign_expected: Option<bool>,
    /// Encrypt was set by hand, so Autocrypt's recommendation no longer
    /// turns it on.
    pub(super) encrypt_touched: bool,
    /// The state the composer itself last put the Encrypt toggle in, until
    /// its `toggled` arrives (as `sign_expected`).
    pub(super) encrypt_expected: Option<bool>,
    /// Encrypt was turned on by the recipients' keys, not by the user:
    /// `Some(whether Sign was on before)`. It goes off again when a
    /// recipient without a key is added.
    pub(super) auto_encrypt: Option<bool>,
    /// It answers an encrypted message, which Autocrypt's recommendation
    /// counts.
    pub(super) reply_to_encrypted: bool,
    /// Each recipient's OpenPGP key, by lowercased address, as last looked
    /// up; what the pills' badges show.
    pub(super) key_statuses:
        std::collections::HashMap<String, crate::mail::pgp::discovery::KeyStatus>,
    /// Bumped by every change to the recipients: a lookup's answer counts
    /// only for the recipients it was asked about.
    pub(super) key_generation: u64,
    /// The badges are shown: the From has an OpenPGP key of its own.
    pub(super) key_badges: bool,
    /// The keys Hylki found for recipients outside the user's keyring, as
    /// the last passing send check resolved them: (address, fingerprint).
    pub(super) peer_keys: Vec<(String, String)>,
    /// The OpenPGP key this message is signed with (#759), over the
    /// account's; the From identity's keys when there are two or more to
    /// choose from; and the generation that list's answer has to match.
    pub(super) pgp_key_choice: Option<String>,
    pub(super) own_keys: Vec<crate::mail::pgp::KeyInfo>,
    pub(super) pgp_keys_generation: u64,
    /// What this message is written in. Plain text hides the
    /// formatting toolbar and sends no HTML part (#180); Markdown and HTML
    /// are written as source and converted on the way out.
    pub(super) format: ComposeFormat,
    /// The body's zoom, shown at the start of the format bar while it is
    /// not 100%; see [`super::format::zoom_chip`].
    pub(super) zoom_chip: gtk::Label,
    /// The editor's Light / Dark Mode switch; see [`super::format::theme_switch`].
    pub(super) theme_switch: gtk::Box,
    /// The format chooser and preview toggle, which live at the end of the
    /// editor's formatting row rather than in the header.
    pub(super) format_btn: gtk::Button,
    /// Translate what is being written (#327), beside the format chooser;
    /// shown only with a translation service set up.
    pub(super) translate_btn: gtk::Button,
    /// Insert Signature (#385), beside Translate: Edit as New leaves the
    /// signature out, and this puts it back by hand. With several (#445)
    /// it lists them. Shown only while the From account has one.
    pub(super) signature_btn: gtk::Button,
    /// A translation is out: the button waits and the body is locked.
    pub(super) translating: bool,
    /// Saving on its own (#340): a save on its way, what the last one held
    /// (a hash of the fields and body), whether the Drafts copy is one only
    /// these saves made (so Discard removes it), and whether they have
    /// stopped (the copy could not be found again to replace it).
    pub(super) autosaving: bool,
    pub(super) autosaved: Option<u64>,
    pub(super) autosave_pending: Option<u64>,
    pub(super) autosave_made: bool,
    pub(super) autosave_off: bool,
    /// The subject as written and as translated with the body, so Show
    /// Original and Show Translation can swap it back and forth (#327).
    pub(super) tr_subject: Option<(String, String)>,
    pub(super) preview_btn: gtk::ToggleButton,
    /// The preview toggle's icon-and-label insides, kept only so the label
    /// can be dropped in a pane too narrow to carry it.
    pub(super) preview_content: adw::ButtonContent,
    /// Send Later (#145): when set, Send queues the message for this time.
    pub(super) send_at: Option<i64>,
    /// Cloud attachments (#144): the accounts files can be uploaded to, the
    /// links already placed in the body, and how many uploads are running.
    pub(super) cloud_accounts: Vec<crate::services::cloud::CloudAccount>,
    pub(super) cloud_links: Vec<CloudLink>,
    pub(super) cloud_busy: u32,
    /// Download passwords made for this message's links, to pass on
    /// separately: (file name, password).
    pub(super) cloud_passwords: Vec<(String, String)>,
    /// The composer's own undo history (#200): the body's typing and
    /// formatting, and the attachments alongside it. Ctrl+Z takes the top
    /// one, applies it, and puts what reverses it onto `redo_stack` — the
    /// same shape as the message list's history. See
    /// [`Compose::push_history`] for the one place the two kinds of change
    /// are ordered against each other.
    pub(super) undo_stack: Vec<ComposeUndoEntry>,
    pub(super) redo_stack: Vec<ComposeUndoEntry>,
    /// An AI assistant prepared the message (`crate::mcp`).
    pub(super) by_assistant: bool,
    /// The user's own domains, which the assistant's bars do not flag.
    pub(super) own_domains: Vec<String>,
    /// The banner over an assistant's message, filled again when an edit
    /// to its recipients is applied.
    pub(super) assistant_banner: Option<gtk::Box>,
    /// An edit an assistant asked for, waiting for the user; the bar that
    /// shows it; and what the user did with the last one.
    pub(super) assistant_edit: Option<crate::mcp::DraftEdit>,
    /// The line on the edit bar that says accepting loses more than the
    /// diff can show.
    pub(super) edit_loss: Option<gtk::Label>,
    pub(super) edit_bar: gtk::Box,
    pub(super) last_edit: Option<crate::mcp::EditOutcome>,
}
