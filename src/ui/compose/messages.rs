//! What the composer is told, and what it tells its host.

use super::accounts_moved::AccountIds;
use super::host::HeaderFold;
use super::translate::TranslateHow;
use super::types::{Field, OwnMail, SigPlace};
use crate::config::ComposeFormat;
use crate::contacts::Suggestion;
use crate::models::DraftOrigin;
use crate::ui::drop_zones::DropChoice;
use crate::worker::OutgoingMessage;

#[derive(Debug)]
pub(crate) enum ComposeInput {
    Send,
    /// The OpenPGP send check answered, for these inputs: what it found
    /// (see `PgpCheck`), or what stops the send.
    PgpChecked {
        checked: Vec<String>,
        result: Result<super::pgp_check::PgpCheck, String>,
    },
    /// Send Later (#145): queue for this unix time, then send as usual.
    SendAt(i64),
    /// Open the date-and-time picker.
    PickSendTime,
    /// Forget the scheduled time: Send goes out at once again.
    ClearSendAt,
    /// A compact reply shows or hides its From/To/Subject rows (#154).
    ShowFields(bool),
    /// An account was removed while the composer is open: the others' ids.
    AccountsMoved(AccountIds),
    /// The pane crossed its width breakpoint: fold the toolbar into the ⋯
    /// menu, or spread it out again.
    SetFold(HeaderFold),
    /// The window went to the phone layout or left it.
    PhoneLayout,
    /// The folded toolbar's ⋯ button: the actions as a menu.
    OverflowMenu,
    /// Cloud attachments (#144): pick files to upload and share.
    CloudAttach,
    /// Files picked; ask which account and how, then upload.
    CloudPicked(Vec<std::path::PathBuf>),
    /// Files let go on one of the drop surfaces.
    DroppedFiles(DropChoice, Vec<std::path::PathBuf>),
    /// Upload these files to `account`, whose `expire_days` and `password`
    /// carry the user's choices for this upload; `link_password` is a
    /// password of their own for every link, else one is generated per
    /// file.
    CloudUpload {
        paths: Vec<std::path::PathBuf>,
        account: crate::services::cloud::CloudAccount,
        link_password: Option<String>,
    },
    /// [`ComposeInput::CloudUpload`] with the account's sign-in read from the
    /// keyring (`None`: not there).
    CloudUploadSignedIn {
        paths: Vec<std::path::PathBuf>,
        account: crate::services::cloud::CloudAccount,
        link_password: Option<String>,
        password: Option<String>,
    },
    /// One upload finished (in a thread): the link, or why not.
    CloudUploaded {
        name: String,
        result: Result<crate::services::cloud::ShareResult, String>,
    },
    /// Take a link back out of the body.
    RemoveCloudLink(usize),
    CopyCloudPasswords,
    /// Move the draft being edited to Trash and close without saving.
    DeleteDraft,
    /// The OpenPGP Sign toggle (#133).
    ToggleSign(bool),
    /// Pick what this message is written in.
    SetFormat(ComposeFormat),
    /// Rich text to plain text would take formatting, pictures or links
    /// out of the body: ask first (#424).
    AskPlain,
    /// Put the message in this format, now that nothing stands in the way.
    ApplyFormat(ComposeFormat),
    /// The header's format button: the four formats as a menu.
    FormatMenu,
    /// The Translate button (#327): read the quoted message's language
    /// first, so the menu can offer it.
    TranslateMenu,
    /// The quoted message's text came back: show the languages.
    ShowTranslateMenu(String),
    /// Type the From instead of picking it, or go back to the list (#347).
    CustomFrom(bool),
    /// Show Original or Show Translation: the translation was the last
    /// edit, so it is undone or done again, the subject with it (#327).
    TranslateToggle {
        original: bool,
    },
    /// Translate what was written (or the selection) into this language.
    TranslateTo(String),
    /// The editor handed over what is to be translated.
    TranslateBegun {
        found: String,
        target: String,
    },
    /// The translation came back, or failed.
    Translated {
        result: Result<Vec<String>, String>,
        how: TranslateHow,
        subject: Option<String>,
    },
    /// The body came back for a format change; put it in the new one.
    LoadAs {
        from: ComposeFormat,
        to: ComposeFormat,
        body: String,
    },
    /// Show or hide the rendered preview of a source message.
    TogglePreview(bool),
    /// The source came back for the preview; render it.
    ShowPreview(String),
    /// The OpenPGP Encrypt toggle; encrypting turns signing on too.
    ToggleEncrypt(bool),
    /// A recipient was added, removed or moved: their keys are looked up
    /// again once the typing settles.
    RecipientsChanged,
    /// The settled lookup, for the recipients as they were at this
    /// generation.
    LookUpKeys(u64),
    /// What the lookup found: each recipient's key, and whether badges are
    /// shown at all (the From has a key of its own). Sent once from what
    /// is on disk, and again after the network was asked.
    KeysFound {
        generation: u64,
        badges: bool,
        statuses: Vec<crate::mail::pgp::discovery::KeyStatus>,
    },
    /// The Send menu's read receipt check (#520).
    ToggleReceipt(bool),
    /// S/MIME (#478, #847): the Send menu's checks, and what gpgsm answers.
    Smime(super::smime::SmimeInput),
    /// The Send menu's importance, picked (#563).
    SetImportance(crate::models::Importance),
    /// The editor's HTML + plain text came back asynchronously — finish sending.
    SendBody(OutgoingFields),
    /// The empty subject check's Send Anyway: the attachment reminder is
    /// still to come (#726).
    SendUntitled(OutgoingFields),
    /// The attachment reminder's Send Anyway: send without asking again.
    SendAnyway(OutgoingFields),
    /// The empty subject check's Cancel: the cursor goes to the subject.
    FocusSubject,
    /// Mail Merge (#447): read the message, fields and all, for the dialog.
    MailMerge,
    /// The field palette, at the cursor in the subject or the body (#447).
    MergeFields(super::merge_fields::FieldTarget),
    /// The message came back from the editor: open the dialog.
    MergeBody(OutgoingFields),
    /// The dialog's Send: one message per row, each filled in.
    MergeSend {
        fields: OutgoingFields,
        letters: Vec<crate::mail::merge::Letter>,
        interval: Option<std::time::Duration>,
    },
    /// Save the current message to Drafts.
    SaveDraft,
    /// Save a copy of the message as a template (#360), and go on writing.
    SaveAsTemplate,
    /// Put a saved template into this message, at the caret or above the
    /// quoted original when the editor no longer has one.
    InsertTemplate,
    /// The app fetched the template picked for this composer.
    TemplateBody(String),
    /// The From account's signature, put in by hand (#385): at the caret,
    /// or before or after the text from the button's right-click menu.
    InsertSignature(SigPlace),
    /// The Insert Signature button was right-clicked.
    SignatureMenu,
    /// The Insert Signature button was clicked: one signature goes in at
    /// the caret, several are listed (#445).
    SignatureClicked,
    /// One of the From account's signatures (#445), by index, in place of
    /// the one in the message; `None` takes it out.
    UseSignature(Option<usize>),
    /// The editor content came back — finish saving the draft, or the copy
    /// kept as a template.
    SaveDraftBody {
        fields: OutgoingFields,
        as_template: bool,
    },
    /// The automatic save's tick (#340), then, once anything was edited,
    /// the fields and body read for it.
    AutoSave,
    AutoSaveRead,
    AutoSaveBody(OutgoingFields),
    /// Discard chosen for a message with something written in it: its
    /// fields and body are read first, for the app to offer Undo (#678).
    DiscardWritten,
    DiscardWrittenBody(OutgoingFields),
    /// An automatic save came back: whether it went through, and where the
    /// copy is now, to be replaced by the next save.
    Autosaved {
        saved: bool,
        origin: Option<DraftOrigin>,
    },
    /// Cancel, Escape or the window's close button: closes at once when
    /// nothing was written, else asks first (#290).
    Cancel,
    /// Ask whether to save the edited message to Drafts or discard it.
    ConfirmDiscard,
    /// The question was answered with Keep Editing.
    KeepEditing,
    /// Close without saving.
    Discard,
    /// The user clicked the inline/window toggle button.
    ToggleWindowed,
    /// The app moved this pane between inline and window; sync the button icon.
    SetWindowed(bool),
    /// Whether the inline header should carry the window decorations: off
    /// while the pane sits beneath the reader, whose header stays (#212).
    SetDecorations(bool),
    /// Put keyboard focus where writing starts, once the composer is on
    /// screen (opened, or moved between inline and window): see
    /// [`Compose::focus_initial`].
    FocusInitial,
    /// A recipient/subject field changed — mark dirty.
    MarkFieldsDirty,
    /// Save to Drafts only if edited, then close (used when superseded / on nav).
    SaveDraftIfDirty,
    AccountChanged,
    /// The From identity's OpenPGP keys, for Sign and Encrypt to list
    /// (#759), and the account's chosen one.
    OwnKeys {
        generation: u64,
        keys: Vec<crate::mail::pgp::KeyInfo>,
        account_key: Option<String>,
    },
    /// A key was picked from the list.
    ChoosePgpKey(String),
    /// List the keys under the Sign (or Encrypt) button.
    PgpKeyMenu { encrypt: bool },
    AttachFiles,
    /// Show a recipient row, with the field rows if a compact reply has
    /// them folded away, and put the cursor in it (#491).
    FocusField(Field),
    /// What an editing key does to the body, asked for by name.
    Body(super::keys::BodyEdit),
    AddAttachments(Vec<std::path::PathBuf>),
    RemoveAttachment(usize),
    OpenContacts,
    /// The given recipient field changed — refresh autocomplete.
    Suggest(Field),
    /// The accounts whose organization directory is searched (#410), and
    /// the addresses in the mail of those that suggest only their own.
    DirectoriesKnown {
        graph: Vec<crate::config::AccountConfig>,
        own_mail: OwnMail,
    },
    /// Contacts and mail history loaded off the UI thread.
    SuggestionsLoaded(Vec<Suggestion>),
    /// The typing paused: ask the directories, unless it went on since.
    DirectoryLookup {
        field: Field,
        token: String,
        generation: u64,
    },
    /// What the directories answered, and the failures not shown before.
    DirectoryResults {
        field: Field,
        token: String,
        generation: u64,
        matches: Vec<Suggestion>,
        failed: Vec<crate::contacts::directory::DirectoryFailure>,
    },
    /// Addresses just sent to from another composer: into this one's
    /// suggestions at once, without waiting for a reopen.
    AddSuggestions {
        account_id: u32,
        new: Vec<Suggestion>,
    },
    /// Arrow-key move of the autocomplete highlight (+1 down, -1 up).
    CompletionMove(i32),
    /// Accept the highlighted suggestion into the active field.
    CompletionAccept,
    /// Dismiss the autocomplete popover.
    CompletionClose,
    /// Ctrl+Z / Ctrl+Shift+Z (#200): step the composer's history back or
    /// forward — the body's text and the attachments, in one order.
    History {
        redo: bool,
    },
    /// Zoom the body one step in (1) or out (-1), or back to 100% (0).
    Zoom(i8),
    /// Ctrl+F: find in the text (#825). Inline, the main window's key.
    Find,
    /// The Light / Dark Mode switch: on draws the editor opposite the
    /// system's scheme.
    EditorDark(bool),
    /// Settings showed or hid the Light / Dark Mode switches.
    SetThemeSwitchShown(bool),
    /// Settings → Composing → Composer appearance changed (#746): the
    /// scheme to draw the editor in, `None` for the system's.
    SetEditorTheme(Option<bool>),
    /// The body's text history changed: WebKit gained or lost a step. The
    /// flag is whether it now has anything to take back.
    BodyHistory(bool),
    /// Showcase only (HYLKI_SHOWCASE_COMPOSE_UNDO): one step of the scripted
    /// history check. See [`Compose::showcase_history`].
    ShowcaseHistory(u8),
    /// Showcase only (HYLKI_SHOWCASE_COMPOSE_FROM): pick the From row's
    /// entry `n`, as a click would, so the signature swap can be captured.
    ShowcaseFrom(u32),
    /// An AI assistant asks what the composer holds (`crate::mcp`): its
    /// fields, and with `text` what is written in it.
    AssistantRead {
        text: bool,
        done: tokio::sync::oneshot::Sender<crate::mcp::OpenDraft>,
    },
    /// An AI assistant asks for this change: shown for the user to apply
    /// or reject, in place of one still waiting.
    AssistantEdit(crate::mcp::DraftEdit),
    /// The user applied the assistant's edit, or rejected it.
    ApplyAssistantEdit,
    RejectAssistantEdit,
    /// The editor has reloaded (a format change): the pending edit's diff
    /// drawn over it again.
    ReshowAssistantDiff,
}

/// A message as it stood when Send, Save or the automatic save read it:
/// the body from the editor (source text in Markdown and HTML), the rest
/// from the fields.
#[derive(Debug, Clone)]
pub(crate) struct OutgoingFields {
    pub(super) html: String,
    pub(super) text: String,
    pub(super) to: String,
    pub(super) cc: String,
    pub(super) bcc: String,
    pub(super) reply_to: String,
    pub(super) subject: String,
    pub(super) from_account_id: u32,
    pub(super) from_alias: Option<String>,
    /// How many times the accounts had changed when this was read (see
    /// [`super::Compose::current_from`]).
    pub(super) account_changes: usize,
}

#[derive(Debug)]
pub(crate) enum ComposeOutput {
    /// Send the message. Carries the composer's id, so the app knows which
    /// pane it came from.
    Send {
        id: u32,
        message: Box<OutgoingMessage>,
    },
    /// Mail Merge (#447): a message for each row, sent one after another,
    /// `interval` apart if the rate is limited.
    SendMerged {
        messages: Vec<OutgoingMessage>,
        interval: Option<std::time::Duration>,
    },
    /// Save the message to the Drafts folder (no send).
    SaveDraft(Box<OutgoingMessage>),
    /// Save the message to the Templates folder (#360), replacing the
    /// template at its `draft_origin` if it has one.
    SaveTemplate(Box<OutgoingMessage>),
    /// Ask the app to show its template picker for this composer.
    PickTemplate { id: u32 },
    /// Delete the draft this composer was opened from, and close it. The app
    /// moves the draft to Trash (undoable, like deleting it from the list).
    DeleteDraft { id: u32, origin: DraftOrigin },
    /// Ask the app to promote/demote this pane (inline ↔ window). Carries the id.
    ToggleWindow(u32),
    /// What this composer's history can do now, so the window that hosts it
    /// inline can label and enable its own Undo and Redo entries from the
    /// composer while the composer has focus (#200). `None` means that
    /// direction is empty.
    History {
        id: u32,
        undo: Option<String>,
        redo: Option<String>,
    },
    /// This pane is done (cancelled / sent / draft-saved / superseded). Carries
    /// the id so the app tears down the right host.
    Close(u32),
    /// Save the message to Drafts on the composer's own (#340), leaving it
    /// open.
    AutoSave {
        id: u32,
        message: Box<OutgoingMessage>,
    },
    /// Discarded, a new message that only automatic saves put in Drafts:
    /// take that copy out, and close.
    DiscardAutosave { id: u32, origin: DraftOrigin },
    /// What a discarded message held, sent just before it closes, so the
    /// app can bring it back (#678).
    Discarded(Box<OutgoingMessage>),
    /// The spelling languages were changed from the body's right-click
    /// menu (#365): the whole new setting, saved app-wide like the
    /// Settings switches.
    SetSpellcheckLangs(String),
    /// A directory could not be asked (#307): for the status bar, once per
    /// composer.
    DirectoryError(String),
    /// The contacts modal asked for Hylki's Contacts view.
    ShowContacts,
}
