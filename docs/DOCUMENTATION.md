# Documentation

How to set up the parts of Hylki that need more than a switch. The
[README](../README.md) covers installing, [FEATURES.md](FEATURES.md) lists
what the app does, and [KEYBOARD_SHORTCUTS.md](KEYBOARD_SHORTCUTS.md) the
keyboard.

**Contents**

- [Configuration](#configuration)
- [GNOME Online Accounts](#gnome-online-accounts)
- [On This Computer](#on-this-computer)
- [OAuth (Google / Microsoft)](#oauth-google--microsoft)
- [Cloud attachments (Nextcloud, OneDrive, Dropbox, Seafile)](#cloud-attachments-nextcloud-onedrive-dropbox-seafile)
- [Address books](#address-books)
- [CardDAV accounts](#carddav-accounts)
- [LDAP directories](#ldap-directories)
- [Translating messages](#translating-messages)
- [Grammar checking](#grammar-checking)
- [Writing in Markdown or HTML](#writing-in-markdown-or-html)
- [OpenPGP (encrypted and signed mail)](#openpgp-encrypted-and-signed-mail)
- [S/MIME](#smime)
- [Send with Hylki from GNOME Files](#send-with-hylki-from-gnome-files)
- [Sender authentication](#sender-authentication)
- [Privacy](#privacy)

## Configuration

Add accounts from **Settings → Accounts** in the app. For a plain IMAP/SMTP
account you only need the server and an app-specific password. See
[`accounts.toml.example`](../accounts.toml.example) for the on-disk format:
passwords you enter there are migrated into the system keyring on first run and
removed from the file.

### A certificate in another name

Shared hosting often serves mail for many domains under one certificate in
the host's own name, so `mail.example.org` answers with a certificate for
`server12.hostingcompany.net` and the connection test reports that the names
differ. **Settings → Accounts → the account → Accept a certificate for
another name** waives that one check for the account's IMAP, POP3 and SMTP
connections; the certificate must still be valid and signed by a trusted
authority. Leave it off unless the test names this problem, and prefer
entering the host the certificate is actually for when you know it. Stored
on the account as `tls_accept_hostname_mismatch` in `accounts.toml`. The
connection test's text can be selected and copied.

### GNOME Online Accounts

Any mail account set up in *GNOME Settings → Online Accounts* can be
imported: Google, Microsoft 365 and plain **IMAP and SMTP** accounts alike.
They are listed on the first-run wizard's first account page, which can be
skipped, and under **Settings → Accounts → GNOME Online Accounts**, where a
switch brings one into Hylki. An account added in GNOME Settings while Hylki
is open joins the list as soon as GNOME announces it; the refresh button
beside **Add Account…** looks again at once.

GNOME keeps such an account's address, servers and password, and Hylki
follows it. The password is read from GNOME Online Accounts each time the
account connects, and server changes made in GNOME Settings are picked up
while Hylki runs, so nothing is typed twice. For an IMAP and SMTP account
Hylki also uses what GNOME records about each server: TLS from the start or
a STARTTLS upgrade, whatever the port, and a certificate accepted in GNOME
Settings although it does not verify, as a home server's self-signed one
does not. Stored on the account as the `security` table in `accounts.toml`.

#### Microsoft 365 shared mailboxes

A shared mailbox is opened with the sign-in of a Microsoft 365 account from
GNOME Online Accounts, with no sign-in of its own. Once such an account is
in Hylki, **Settings → Accounts → Shared Mailboxes** has **Add…**: type the
mailbox's address, and with more than one Microsoft 365 account pick the one
that opens it. The mailbox is opened once before it is added, so one the
account has no access to, or an address with no mailbox, is refused there.
It is then listed as an account of its own, with its own folders, and
appears in All Inboxes.

Graph cannot list the mailboxes an organization shares with someone, so the
address has to be typed. Reading needs Full Access to the mailbox in
Exchange, and sending from it needs Send As or Send on Behalf as well.
Accounts signed in within Hylki
cannot open a shared mailbox. Switching one off pauses it; **Remove** takes
it out of Hylki, and it can be added again. It is stored in `accounts.toml`
with `shared_mailbox = true` and the GNOME Online Accounts id of the account
it borrows the sign-in of, and goes when that account is removed from GNOME
Settings.

### JMAP (Stalwart, Fastmail)

A JMAP account (RFC 8620 and 8621) reads and sends mail over HTTPS, so it
needs one server address and no SMTP settings. The Provider list has three
JMAP entries:

- **Fastmail (JMAP)** fills in Fastmail's session URL and signs in with an
  API token rather than the account password. Make the token in Fastmail's
  settings, under Privacy & Security, with access to mail and to sending
  it, and enter it in the API Token row.
- **Stalwart (JMAP)** and **JMAP Server** take the server as a host name
  (`mail.example.org`, reached over HTTPS on 443, or the port in the Port
  row) or a full URL, and sign in with the username and password. Turn on
  **Sign in with an API token** for a server that takes a token instead.
  They differ only in the account's mark: Stalwart's logo, or a red JMAP
  tile.

For a host name, Hylki reads the session resource at `/.well-known/jmap`.
A URL with a path is tried as the session resource itself
(`https://api.fastmail.com/jmap/session`), then as a prefix with
`/.well-known/jmap` under it. The API, download, upload and push addresses
come from the session.

A server names itself in that session, with the host it was set up with.
When the address is entered as a URL with its scheme (`http://10.0.0.5:8080`,
say, for a server on a private network or behind a tunnel), Hylki uses that
origin in place of the one the server advertises for itself; a URL on a
different host, such as the separate one Fastmail serves attachments from,
is left as advertised.

Folders come with their roles from the server, so Sent, Drafts, Junk and
Trash need no detection. Read state, stars and tags are the server's own
keywords, a message keeps its id when it moves, and threading uses the
Message-ID, In-Reply-To and References headers the listing carries. Sending
goes through the server's `EmailSubmission`, which files the copy in Sent
(or the folder chosen under Sent copies) before the send is reported done.
New mail arrives over the server's EventSource push channel when push is
on for the account, with a poll as the fallback. Marking a message as spam
or not spam sets the `$junk` and `$notjunk` keywords the server's filter
learns from. The server's sending identities are offered in the composer's
From row (see [The From address](#the-from-address)), and an alias has no
SMTP settings of its own.

Tested against Stalwart, with a password and with a bearer token; Fastmail
speaks the same standard but has not been tried by hand. In `accounts.toml`
the account has `protocol = "jmap"`, the server in `imap_host`, and
`jmap_token = true` when it signs in with a token, which the keyring keeps
where a password would be. An account made from the JMAP Server entry has
`jmap_generic = true`.

### POP3 folders

A POP3 server has only an inbox. A POP3 account also has Trash, Archive and
Junk, and any folder made with **New Folder…**, all kept on this computer.
Deleting, archiving, marking as spam and moving mail between them happen
here, and can be undone. The mail stays on the server, and the next download
leaves it in the folder it was filed in.

A message leaves the server only when it is erased: **Empty Trash**, **Empty
Junk**, Shift+Delete, or deleting a folder without moving its mail to Trash.
When the server cannot be reached, nothing is erased and the mail stays where
it was. These folders live in Hylki's cache, so clearing the cache puts the
mail still on the server back in the inbox and loses the folders.

**Empty Junk automatically** and **Empty Trash automatically** erase mail from
the server too. They count the days from when a message came into the folder,
not from its own date.

### Folder order

An account's main folders (Inbox, Drafts, Sent, Archive, Junk, Trash) come
first, in that order, then its custom folders, each under its parent.
Folders kept inside the Inbox on the server (`INBOX.Ablage`, `INBOX/Lists`)
are listed under the Inbox row, with an arrow on it to fold them away, when
the account has folders outside the Inbox too, as Roundcube and Apple Mail
show them. A server that keeps every folder inside the Inbox (an `INBOX.`
prefix, as on Courier and some Dovecot setups) has them under **Folders**
instead, without the prefix. How
the custom folders are sorted is chosen in **Settings → Sidebar → Folder
order**, for every account:

- **Custom Order** (the default): by the name shown, with any folder you
  dragged kept where you put it. A folder that was never dragged, such as
  one created later, goes just after the sibling that comes before it by
  name.
- **Name (A to Z)** and **Name (Z to A)**: by the name shown, whatever was
  dragged. Gmail's `[Gmail]/Important` sorts as "Important", as it does in
  Thunderbird.
- **Full Path**: by the whole path on the server, the way Gmail on the web
  lists labels.

An account can have its own: **Folder order → Sort by** in the account's
settings (Settings → Accounts → the account), or the right-click menu
of the account's **Folders** heading in the sidebar. **Follow Settings** goes back
to the choice in Settings → Sidebar.

To put folders in an order of your own, drag them up or down the list.
While a folder is dragged, a line in the accent color shows the gap
between folders where it will land, indented to the level it lands at.
Dragging a custom folder puts its account in Custom Order, every other
folder staying where the previous sort showed it.

- In a gap among its own siblings, the folder only changes places.
- In a gap at another level, the folder is moved to that level on the
  server, the same move as dropping it on a folder, and then takes that
  place. Its sub-folders go with it.
- Over the middle third of a folder, that folder is outlined, and the
  dragged folder is moved inside it on the server.

The main folders only change places among themselves, and keep their order
whichever sort is chosen. Gmail lists some folders inside `[Gmail]`, which
is not a folder of its own; they are drawn at the top level, and only
folders already inside `[Gmail]` can be dropped among them. Renaming a
folder keeps its place.

The order is kept on this computer, in `sidebar.toml`, and an account's
own sort in `accounts.toml` as `folder_sort`; only a move to another level
changes anything on the server. IMAP has no folder order, so other mail
apps and Gmail on the web each keep their own. **Reset Folder Order**, in
the right-click menu of the account's header or its Folders heading, forgets
what was dragged. The item is there only once something has been.

The chevrons open and close the items in the sidebar. Clicking a folder
opens it and leaves its sub-folders as they were, and double-clicking it
opens or closes them as its chevron does. The Folders, Labels and Tags
headings of an account work the same way: a chevron or a double click opens or
closes the section, and a single click elsewhere on it does nothing.
Clicking Inboxes, Starred, Sent, Drafts,
Archive, Junk or Trash in the unified section, or Favorites, Filters, Tags
or Contacts, opens the combined list without showing each account's folder under it, and
double-clicking it opens or closes that list as its chevron does. An
account's header works the same way: its chevron, or a double click on the
header, opens or closes its folders, and a single click elsewhere on it
does nothing. **Settings → Sidebar → Fold accounts with one click** brings
back the single click anywhere on the header. In the icon rail, which has
no chevrons, a click on a section's icon opens or closes it, and a long
press or a double click opens or closes the unified rows. A click on an
account's avatar opens that account's Inbox, and a long press or a double
click opens or closes its folders; with **Fold accounts with one click** on,
a click opens or closes them instead.

**Settings → Sidebar → Unified → Show unified section** turns the unified
section off, as if there were one account, in every layout; **Open at
startup: All Inboxes** then opens the first account's Inbox. Favorites,
Filters and Tags across accounts go with it, and beside the account rail
the Inboxes button does; each account then lists its own Favorites, Tags
and filter folders in its section. With one account the whole group is
greyed out. The group's other switches choose
the unified section's rows. Inboxes, Starred, Sent, Drafts, Archive and Snoozed are on until switched
off, and Snoozed is listed only while mail is snoozed; Junk and Trash are off
until switched on. In the unified Junk and Trash, **Not
Spam** and **Move to Inbox** send each message to its own account's Inbox,
and the right-click menu of each account's row beneath has **Empty Junk…**
or **Empty Trash…**. The same item on the unified Junk or Trash row itself
empties that folder in every account in the unified section at once, after
a confirmation that lists them.

**Settings → Sidebar → Unified** has a switch each for Favorites, Filters
and Tags; off leaves it out of the unified section, in either layout. They
are rows of the unified section, above the accounts, with a chevron that
opens their list; with the account rail they are listed under the Inboxes
button. Clicking the name opens the combined view.

An account that keeps a star as a flag on each message, with no Starred
folder of its own (most servers but Gmail and Proton Bridge), has a
**Starred** row after its Inbox all the same. It lists the account's
starred mail wherever it is filed, as the account's row under the unified
Starred row does.

**Settings → Sidebar → Footer** holds what sits at the sidebar's foot, or
at the foot of the account rail's strip: **Attachments**, **Calendars**
(the same switch as the first in **Settings → Calendars**) and
**Contacts** (the same switch as the first in **Settings → Contacts**, which
takes Contacts out of the sidebar). While it is switched on it is always in
the footer. Without the account rail it is also the last row of the unified
section, its address books under it, or with no unified section, a row
below the folders. With the account rail it is a button of the rail's foot,
and while it is open the sidebar lists its address books instead of the
mail.

With the account rail, **Attachments** has the sidebar to itself in the same
way: under its search come the gallery's controls, which otherwise sit in
its footer (thumbnails or a list and their size, the account, the type, the
order, whether file versions are grouped, and the folders it pulls from),
with the count at the sidebar's foot. The size slider sets how many
thumbnails go in a row: six in the middle, up to eleven toward its start and
one at its end, fewer when the window is too narrow for them. With the rail,
each module's sidebar starts with its search, always shown:
<kbd>Ctrl+F</kbd> puts the cursor in it, and **Esc** empties it.

Each tag under Tags, in the unified section and in each account, shows how
many unread messages carry it. The count covers what the tag's view lists:
mail in Trash and Junk is left out, and a Gmail message under several labels
counts once. On Gmail, mail under the label named like the tag counts too,
including mail labelled in Gmail itself, which Hylki fetches when the
label's unread count changes.

### The account rail

The sidebar's layout is a strip down its left, the account rail. At its top are the Inboxes
button, a circle in the desktop's accent color ringed in its accounts'
colors, blending one into the next, which turns and glows in them under the
pointer; then a circle for each account, with its unread mail as a dot or a count. At its foot are Attachments, Calendars and Contacts, and the Outbox
while mail waits in it, and last, under a rule of their own, a button
that starts [Holo Mode](#holo-mode) and a gear that opens
Settings. Right-clicking Calendars, Contacts or Holo Mode, or holding it on a
touch screen, leads to its own page in Settings. The sidebar beside the strip lists only what is
picked there. Under Inboxes it lists the unified section, Favorites, Filters,
Tags and Smart Folders. Under an account it lists that account's folders, tags
and labels, with its name and address at the top and its right-click menu on
them.

Clicking an account opens the folder last open in it, its Inbox the first
time. Right-clicking its circle, or holding it on a touch screen,
opens the account's menu, as its header has in the classic layout. Clicking the item already picked goes back to its Inbox, or to All
Inboxes. When Hylki opens a folder by itself, from a notification or **Go to
Message**, the strip moves to that folder's account. Collapsed, the sidebar is
the strip alone, with Refresh at its head. **Settings → Sidebar → Refresh
button position** set to **Bottom of the sidebar** puts Refresh in the strip
above these two instead, folded or not, and the circles move up into its
place; the classic layout keeps it at the top, and the setting is greyed out there. Focus Mode keeps the strip and
folds the sidebar down to it while it is on.
**Settings → Sidebar → Show folders on long press in rail**, off by
default, makes the collapsed strip work as the classic icon rail does: a long press on an
account's circle lists its folders under it, and a long press on the
Inboxes button at the top lists each inbox of the accounts in All Inboxes.
Another long press folds the list. The account's own folders sit behind a
Folders row (Labels on Gmail), open or folded as in the sidebar, and a click
on that row shows or hides them. A click on a folder or an inbox in the list
opens it. On a touch screen, holding a circle opens its list rather than
the account's menu, which a right click still opens. The lists are only in
the collapsed strip, fold again when Hylki restarts, and the setting is
greyed out in the classic layout.
**Show Accounts** off (the main menu, <kbd>Ctrl+Shift+A</kbd> or **Settings →
Sidebar → Show accounts**) leaves the strip with the unified views alone, as
it leaves the sidebar with the unified section; it is greyed out, the
accounts shown, while there is no unified section to work from: one account,
or every unified row switched off. With the strip on, **Fold accounts with
one click** and the whole **Icon rail** group have no effect and are greyed
out; the collapsed state is always remembered. **Unread dots instead of
counts on rail**, in **Settings → Sidebar → Layout**, applies to both rails.
**Main Menu → Layout → Collapse Sidebar** (**Expand Sidebar** while it is
folded), or <kbd>F9</kbd>, does what the sidebar button does. While the
sidebar is folded, a **+** at the end of the message list's header starts a
new message. **Show New Message button**, in the same group (or **Main
Menu → Layout → New Message Button**, or <kbd>Ctrl+Shift+B</kbd>), puts a
button for it in the sidebar. Off, as a new install has it, the **+** stays
in the header whether the sidebar is folded or not. Right-clicking or
holding the **+** offers **New Message from Template…**, as the button does.
With **Show the sidebar when hovering its button**, in the same group, resting the
pointer on the sidebar button for half a second while the sidebar is folded
slides the full sidebar out over the panes, with the button on its edge
where it will be once the sidebar is open beside them; a click on it keeps
the sidebar open. A click before the half second opens it beside them
straight away. It is on by default. The rail is the
sidebar's layout for every install, an existing one included. **Main Menu →
Layout → Classic Layout**, <kbd>Ctrl+Shift+L</kbd>, or **Settings → Sidebar →
Classic layout** goes back to the sidebar from before it, with the accounts
in the sidebar and no strip; it is off by default.

Dragging the right edge of the sidebar beside the panes makes it wider, for
long folder, calendar or address book names, in either layout. It goes no
narrower than its usual width, and a double click on the edge puts that back;
the width is kept across restarts. The sidebar that slides out over the panes
from the rail has the same width, and in the phone layout the usual one; it
has no edge to drag. A widened sidebar folds to its rail at a wider window,
where it would leave the list and the reader less than their room.

### Favorites

Right-click any folder in the sidebar and choose **Add to Favorites** to list
it in the Favorites row of the unified section. Favorites can come from any account, keep the order they were
added in, and show their unread counts; the folder's glyph takes its
account's color. Clicking Favorites lists the mail of every favorite folder
together; its chevron, or a double click, opens or closes the list. **Remove from Favorites**, in the same
menu or on the favorite itself, takes it out, and the row goes when the last
one does. Favorites show for an account left out of All Inboxes too. With
a single account, or with the unified section switched off, each account
lists its own favorites under a Favorites heading in its section.

They are kept on this computer, in `sidebar.toml` as `favorites`. A folder
renamed or moved in Hylki stays a favorite under its new name; one deleted
leaves the list.

### Smart folders

A smart folder is a saved search. It lists the messages that match its
conditions and sits in a Smart Folders row at the end of the unified
section, each with its unread count. **Settings → Smart Folders → Add Smart
Folder…** makes one; so do **New Smart Folder…** in the row's right-click
menu and in the command palette. Right-clicking a smart folder edits or
deletes it. Deleting one takes only the search away, never the mail.

- **Icon:** an emoji (**Emoji…**) or a symbol (**Symbol…**) shown in place
  of the folder icon, in the sidebar and in Settings, so smart folders can
  be told apart when the sidebar is collapsed to icons. The emoji chooser's
  **Color / One Color** switch decides the emoji's look: in one color it
  takes the color of the text around it, like the icons.
- **Account:** one account, or all accounts, meaning those in the unified
  section.
- **Folders:** one kind of folder (Inbox, Sent, Drafts, Archive, Junk or
  Trash), or every folder but Trash and Junk.
- **Conditions:** starred or not, unread or read, with or without
  attachments, tagged or not tagged (with a tag, or any tag), a Gmail
  label, and the text conditions filters use: From address and name, To or
  Cc, Reply-To, the message preview, and whether the sender is in Contacts.
  Each text condition, the Gmail label included, can be turned around:
  **does not contain**, **is not**, **does not start with**, **does not
  end with**. A Gmail label with no text matches any label, so "Gmail
  label, does not contain" and no text finds mail with no label at all.
  **Condition matching** says whether all must match or any one may.

"Sent mail that is starred or tagged" is Folders: Sent, with Starred and
Tagged (any tag) as conditions and Any one may match. "Inbox mail not from
a shop" is Folders: Inbox, with From address, does not end with,
`@shop.example`. A smart folder
searches the mail on this computer, so it finds what has been synced, and
lists at most 5,000 messages per account. They are kept in
`smart_folders.toml`.

### Gmail labels

On a Gmail account, the labels Gmail has on a message show as pills beside
its tags, in the message list and the reader. Gmail's own labels, such as
Inbox, Important and Starred, are left out, as is the label of the folder
being read. Each label has a color of its own, picked from its name; a tag
named like the label sets the color instead. A label with the same name or keyword as a tag is that tag: it
shows as the tag, the tag's view in the sidebar lists the message, and
smart folders and the tag menus count it.

Tagging a message on a Gmail account puts a label named like the tag on it,
so Gmail's own apps show the tag too, and keeps the IMAP keyword other mail
programs read; taking the tag off removes both. A label Hylki has just made
appears as a folder after the next folder check, as every Gmail label does.
Labels are read with each sync of a folder's newest mail; mail synced
before Hylki read labels gets them once, in the background.

### Hiding folders

Right-click a folder in the sidebar and choose **Hide Folder** to take it out
of the sidebar and out of syncing: the folder is not listed, its unread count
is not fetched, and its mail is not indexed until it is shown again. Only
plain folders can be hidden; the folders holding a role (Sent, Drafts,
Trash, Junk, Archive) stay, since mail is filed into them. Hiding a folder
hides its sub-folders with it.

The hidden folders are listed under **Settings → Accounts → the account →
Hidden Folders**, each with a **Show** button that brings it back on Save.
They are stored on the account as `hidden_folders` in `accounts.toml`.

An Exchange server lists its calendar, contacts, tasks, notes and journal
folders over IMAP as if they were mail folders, along with Outbox, Sync
Issues, Conversation History and Scheduled. Hylki hides these the
first time it lists such an account, and only when the listing looks like
Exchange (at least two of Calendar, Contacts, Tasks and Journal at the top
level), so a "Notes" folder on any other server is left alone. The look is
taken once per account; a folder brought back from the Hidden Folders list
stays back.

### Deleting old messages

Right-click the Inbox or a folder of your own in the sidebar and choose
**Delete Old Messages…** to move the mail past an age to Trash: a number of
days, weeks, months or years. The dialog says how many messages would go now.

- With **Delete automatically** off, **Move to Trash** moves them this once.
- With it on, **Save** moves them and keeps doing so as more mail reaches that
  age. Open the dialog again to change the age, or switch **Delete
  automatically** off and choose **Turn Off** to stop; that moves nothing.

It is off for every folder until you switch it on, and works on every kind of
account and in [On This Computer](#on-this-computer).

Starred messages stay, however old. Read and unread messages go alike, and
only from that folder, not from its sub-folders. The messages can be taken
back out of Trash until it is emptied, by the mail service or by **Empty Trash
automatically**. On IMAP, JMAP and Microsoft accounts that setting counts from
when a message was received, so with a shorter time there than here, old mail
is erased soon after it reaches Trash. On Gmail, a message moved to Trash also
loses its other labels.

While Hylki runs, each folder with it on is checked about a minute after it
starts and then about every six hours. A message open in the reader is left
for a later check, and so is a folder whose account is offline. A hidden
folder is not checked.

The age counts from when the server received the message. For a POP3 account
and On This Computer it counts from the date shown in the list, and a message
without a date stays. A snoozed message that comes back still has its old
date: star it to keep it.

A folder renamed in Hylki keeps its age, and a deleted folder's age goes with
it. A folder renamed elsewhere counts as a new one, with no age. The ages are
stored in `privacy.toml` under `mail_ages`.

### Keeping an account out of All Inboxes

**Settings → Accounts → the account → Show in All Inboxes** decides whether
the account's mail is merged into the unified section at the top of the
sidebar. Switched off, the account's folders are left out of the unified
Inboxes, Starred, Sent, Drafts, Archive, Junk, Trash and Snoozed rows, their
account lists and unread counts, and the account's filter folders and tagged
mail are left out of the unified Filters and Tags. The account keeps its own section in
the sidebar, and a search still covers its mail.

The tray icon's count and new-mail notifications still include the
account. Clicking a notification for it opens the account's own Inbox.
With fewer than two accounts left in the unified section, it is not shown,
as with a single account, and **Open at startup: All Inboxes** opens the
first account's Inbox instead.
Stored on the account as `in_unified = false` in `accounts.toml`; without
the key an account is included.

### Moving mail to another account

**Move To** lists the folders of the account the mail is in first, then those
of every other account that can take mail, each under its account's name.
Dragging messages onto another account's folder in the sidebar does the same.

The message is copied into the other account with its read and starred state.
Only once that copy is stored is the original moved to its own account's
Trash (or erased, where the account has no Trash), so a move that fails leaves
the message where it was and says why.

**Undo** (Ctrl+Z) takes the original back out of its account's Trash and puts
the copy in the other account's Trash; Redo does the move again. A move from
or to an account without a Trash folder cannot be undone.

IMAP and JMAP accounts can receive mail this way, and so can
[On This Computer](#on-this-computer). A Microsoft account and a POP3 account
can be moved from but not into: Microsoft files a message added to a folder
as a draft, and a POP3 server has only an inbox.

### Copying mail to another folder

**Copy To…**, under **More** in a message's right-click menu in the list
and in the reader, opens the same picker as Move To. The message is stored again in
the folder picked, with its read and starred state, and the original stays
where it is. It works within an account and across accounts, into any
folder of an account that can receive mail (see above), and a copy is not
undone with Ctrl+Z.

### On This Computer

**Settings → Accounts → On This Computer → Add** adds folders kept on this
computer rather than on a server, as Evolution's account of the same name
does. It starts with a Trash, and an Inbox that is shown only while it
holds mail, as mail copied from an account goes to a folder named after
the account. Folders are made, renamed and
deleted as on any account, and mail comes in by being moved or copied there
from another account with **Move To** or **Copy To**, or by dragging it onto
one of its folders (see [Moving mail to another account](#moving-mail-to-another-account)).
Moving mail to a folder it does not have yet, such as Archive or Snoozed,
makes the folder.

Nothing is sent from it: it has no From address in the composer, and a reply
to a message filed there is sent from the account the message was addressed
to, or from the first account in the sidebar. Read receipts, invitation
answers and unsubscribe mail for its messages go out the same way.

Every message is rendered into the cache in the background, so a search
covers the whole archive, and clearing downloaded mail in **Settings →
System** leaves it alone. It is not in All Inboxes until
**Show in All Inboxes** is switched on. **Empty Junk automatically** and
**Empty Trash automatically** count the days from when a message was moved
into the folder.

#### Copying an account's mail automatically

**Settings → Accounts → the account → Syncing → Copy mail to On This
Computer** copies every message of the account into a folder named after it,
with the account's folders inside: Inbox, Sent and the rest. The account
downloads its mail in the background to do it, as **Keep mail cached**
does, and leaves out Trash, Junk and Drafts. New mail is copied within about
a minute of the account receiving it. While messages are being copied the
refresh button turns, and the status bar, when opened, says how many are
left. What is deleted or moved on the
server afterwards stays in the copy as it was, and a message moved to
another folder on the server is not copied again. Switching the setting on
adds On This Computer when there is none. Which messages are copied is
listed in `hylki-copied/` beside the folders.

#### Copies of sent mail

A POP3 account has no folders on its server, and an IMAP account may have
no Sent folder. A copy of the mail such an account sends goes to On This
Computer's Sent folder, and On This Computer is added when there is none.
With **Server saves its own copy of sent mail** on, no copy is made here.
When a server's Sent folder refuses the copy, Hylki keeps it and saves it
there the next time the account connects.

#### Importing from another program

**Settings → Accounts → On This Computer → Import** takes mail from
another program's folders. **Main Menu → Import Mail…** does the same for any
account (see [Importing mail files](#importing-mail-files)).

- **Maildir folders**: a Maildir tree, such as Evolution's own On This
  Computer folders in `~/.local/share/evolution/mail/local/` (where the
  picker opens when they are there) or Dovecot's. The tree's Inbox goes to
  the Inbox and every other folder to the folder of the same name, with its
  read, starred and replied state and Dovecot's tags.
- **Mbox files**: one or more mbox files, such as Thunderbird's, each into a
  folder named after the file. Thunderbird's `Name.sbd` directories become
  the folders above it, and its read, starred, replied and forwarded marks
  are kept. A message the file marks as deleted is left out.

A message whose Message-ID its folder already holds is left out, so an
import run twice adds nothing. The status bar counts the import as it goes,
and the folders appear when it is done.

#### Where the mail is kept

The folders are a Maildir++ tree in `~/.local/share/hylki/local-mail/`
(`~/.var/app/co.hyprlab.Hylki/data/hylki/local-mail/` in the Flatpak): the
Inbox at the top, every other folder a `.Name` directory beside it, a
sub-folder `.Parent.Child`. Each message is one file, read, starred and
replied to are letters in its name, and tags are listed in
`dovecot-keywords`, as Dovecot keeps them. Messages dropped into a folder's
`new` directory are found when the folder opens. Removing the account leaves
the folders where they are, and adding it again finds them.

### Previewing an attachment

A double click on a picture or a PDF in the attachment drawer shows it in
Hylki's full-window preview, and any other file opens in the program the
desktop has for it. Where the GNOME file previewer, Sushi, is installed,
**Space** on a highlighted file, or **Preview** in its right-click menu, shows
the other files in it, as GNOME Files does: text, office documents, audio,
video and fonts among them. The arrow keys there move through the drawer's
files, and **Space** or **Esc** closes it. **Space** on an attachment
beneath a message in the reader, reached with **Tab**, does the same, and
the arrow keys move through that message's files. The attachment gallery and
the composer have **Preview** in a file's right-click menu too. Without
Sushi, **Space** does what a double click does.

A click on a picture in a message's text shows it in the same preview. A
picture from the sender's server comes from the copy the reader already
shows, so nothing more is fetched. A picture that is a link follows the link
instead, and pictures under 48 pixels, such as icons, are left alone.

**Settings → Reading → Space shows pictures and PDFs in Sushi** sends
those to Sushi too, in the drawer and in the reader. Off, as it starts,
**Space** shows them in Hylki's own preview.

Hylki's preview prints the file it shows from its printer button or
**Ctrl+P**: a PDF as it is, a picture centred on one page. A click on the
picture or page zooms it, and a click on the dimmed area beside it closes the
preview.

Sushi is a package of the system: `sushi` in Fedora and Arch, `gnome-sushi`
in Debian and Ubuntu. The Flatpak reaches it on the session bus as
`org.gnome.NautilusPreviewer`.

### Previews in Attachments

The pictures and PDFs in **Attachments** show what is in them. A file that is not
on the computer yet is fetched once its thumbnail comes into view, with those a
little further on after that, and the icon of its kind stands in for it until it
is there. A file over 6 MB keeps the icon until you open it. The list view has
no thumbnails, so it fetches nothing. What is fetched is
kept as if you had opened it (see [Storage](#storage)), but nothing is marked
read. Offline, and on a metered connection when Settings asks to
[save data there](#offline-and-metered-connections), only files that are already on
the computer have a preview.

### File versions in Attachments

**Group file versions**, the switch under the sort order, or without the
account rail the button beside it, shows a file that was sent back and forth
in a conversation once, as its newest version. The
number of versions is on its thumbnail; in the list view it is a button that
folds the versions out, oldest first. In the preview, **Version 2 of 3** and
the arrows beside it go from one to the next, and a click on it lists who
sent each one, when, and its size. The buttons and the right-click menu act
on the newest version, and in the preview on the one shown. Off, as it
starts, every attachment has a place of its own.

Versions are files of one conversation with the same type and the same name,
apart from endings such as `(2)`, `_v3`, `final` or a date. A bare number is
part of the name: `invoice 1` and `invoice 2` are two files. A file passed on
unchanged is not a new version, nor is the copy of a message in another
folder. Two such files in one message stay apart, and so do names a camera
or a mail program makes up, such as `image001.png`. Only the folders
Attachments pulls from count, so turn on Sent to see your own versions.

### Deleting an attachment from the server

**Delete from Server…** in the right-click menu of a file in the attachment
drawer, or in the attachment gallery, takes that one file out of the message
on the server, to save space there. The rest of the message stays: its text,
its other files, where it is filed, its read, starred and tag state, and its
date. Hylki asks first, as the change reaches every device that reads the
account and cannot be undone. Save the file first if you want to keep a copy.
While the server works, the file shows pale red with "Deleting…" in place of
its buttons, then fades out; if the server refuses, it comes back as it was.

An IMAP or JMAP server cannot edit a message, so Hylki stores a copy without
the file and then deletes the original; the copy stands where the original
was. In place of the file the copy carries a short note in the format
Thunderbird uses, so Thunderbird shows it as a deleted attachment and Hylki
leaves it out of the list. A Microsoft account deletes the file from the
message itself.

It is refused where it would not save space or would break the message:

- **Gmail**, which keeps every message in All Mail as well, so the original
  would stay there, file and all.
- **POP3**, which has no way to change a message on the server.
- **A signed or encrypted message**, where removing a file breaks the
  signature or cannot be done at all.
- **A message that is nothing but the file**, which is better deleted whole.

### OAuth (Google / Microsoft)

**Microsoft** signs in with Hylki's own app, with or without GNOME Online
Accounts: pick *Microsoft 365 / Outlook* in the first-run wizard or in
Settings → Accounts, and sign in in the browser. The account's name and
address are filled in from the sign-in, and its mail is read and sent through
Microsoft Graph. This also works where GNOME Online Accounts cannot add the
account, as with personal accounts on GNOME 46 (Ubuntu 24.04, Linux Mint 22).

Personal accounts (outlook.com, hotmail.com, live.com) approve Hylki
themselves the first time. A work or school account may need its
organization's administrator to approve Hylki once for everyone, at
`https://login.microsoftonline.com/organizations/adminconsent?client_id=01cdc012-c8d8-4d03-822c-76696a01c14e`;
Hylki shows that link when Microsoft refuses a sign-in for want of approval.

An organization that has approved another mail app's registration, and not
Hylki's, can sign in with that one instead. The **Advanced** row on the
account's page takes its **Client ID**, a **Tenant** (`common`,
`organizations`, `consumers`, or the organization's directory ID or
domain), the **Scopes** it was approved for and its **Redirect URI**. Empty
rows keep Hylki's own. Scopes are Graph's short names, space-separated,
such as `Mail.ReadWrite Mail.Send User.Read`; `offline_access` is added if
it is missing. Hylki reads and sends mail, so only the mail scopes are used,
whatever else the list grants. A redirect URI that is not a `localhost`
address, such as Evolution's
`https://login.microsoftonline.com/common/oauth2/nativeclient`, makes the
sign-in run in a window of Hylki's instead of the browser, so the answer
can be caught; that window keeps nothing once it closes. Evolution's
registration is `20460e5d-ce91-49af-a3a5-70b6be7486d1` with that redirect.

An organization whose Conditional Access lets only a managed device sign in
refuses that window and any browser but its own. On a computer enrolled with
Microsoft's identity broker (`microsoft-identity-broker` from Intune, or
Himmelblau), Hylki asks the broker for a device sign-in cookie, as Evolution
does, and sends it with the sign-in page and with every token refresh. The
broker's account is the one with the address on the account's page, so enter
the address before signing in. Without a broker nothing changes. The
Flatpak is allowed to talk to the broker on the session bus
(`com.microsoft.identity.broker1`) for this alone.

**Google** signs in through **GNOME Online Accounts**. Add your Google account in
*GNOME Settings → Online Accounts*, then import it in Hylki. Official builds don't
bundle a Google OAuth client (Google's secret can't live in a public repo), so
GNOME Online Accounts is the standard path. You can also use your own OAuth client
(see below).

To use **your own** OAuth client (a fork, a self-hosted build, or to replace the
bundled ones), put it in `~/.config/hylki/oauth.toml`:

```toml
[google]
client_id = "your-client-id.apps.googleusercontent.com"
client_secret = "your-client-secret"

[microsoft]
client_id = "your-azure-application-client-id"  # public client, no secret

[dropbox]
client_id = "your-dropbox-app-key"  # public client, no secret
```

or via the `HYLKI_GOOGLE_CLIENT_ID` / `HYLKI_GOOGLE_CLIENT_SECRET`,
`HYLKI_MICROSOFT_CLIENT_ID` / `HYLKI_MICROSOFT_CLIENT_SECRET` and
`HYLKI_DROPBOX_CLIENT_ID` environment variables.

**Bundling a Google client at build time** (for maintainers): set the env vars
during the build and they're compiled in via `option_env!`:

```sh
HYLKI_GOOGLE_CLIENT_ID=... HYLKI_GOOGLE_CLIENT_SECRET=... cargo build --release
```

### Cloud attachments (Nextcloud, OneDrive, Dropbox, Seafile)

Settings → Cloud Storage holds the accounts the composer's upload button can
put files on. A file goes to the account's upload folder and a share link,
with the size and any expiry, is placed in the message above your signature.
Every kind of account can expire links after a number of days and protect
them with a download password, shown to you to pass on separately. The
account's settings are the defaults: the upload dialog in the composer
shows them for each upload, where the expiry can be changed or removed,
the password turned on or off, and a password of your own typed in place
of the generated one.

- **OneDrive:** through GNOME Online Accounts: add your Microsoft 365
  account under Settings → Online Accounts, then pick it in the cloud
  account's editor. GOA holds the sign-in and refreshes the token, so Hylki
  stores no password or key. Uploads go into the upload folder (made when
  missing) and are shared with "anyone with the link". **Link expiry and
  download passwords need a Microsoft 365 subscription or OneDrive for
  Business**: a free personal OneDrive refuses the link when either is
  set, so a new OneDrive account starts with both off, and the editor says
  so. The connection check finds out what the drive's plan allows and
  greys out the rows it rules out, with the reason, in the account's
  settings and in the upload dialog. Uploads and plain links work on any
  OneDrive. Google Drive is not offered: GNOME Online Accounts
  does not ask Google for Drive access on every system, and Hylki carries
  no Google client of its own.
- **Nextcloud, ownCloud, OpenCloud:** the server URL, your user name and an
  app password (made under *Security* in the server's personal settings).
  Uploads go over WebDAV; links come from the files-sharing API.
- **Behind Cloudflare** (Nextcloud-kind and Seafile accounts): a
  self-hosted server reached through a Cloudflare domain or tunnel cannot
  take a request over 100 MB, Cloudflare's proxy limit. Switch on *Server
  is behind Cloudflare* in the account's editor and files bigger than 90 MB
  go up in 90 MB pieces the server stitches back together (Nextcloud's
  chunked-upload endpoint, Seafile's resumable upload); smaller files go
  as one request as before.
- **Seafile:** the server URL, your e-mail and your password. If the
  account uses two-step verification, also enter the current code from your
  authenticator app: Hylki signs in with it once, gets an API token from the
  server and keeps that in the keyring instead of the password (Seafile's
  web interface shows no such token itself; one obtained another way, say
  from the `api2/auth-token/` endpoint, can be pasted in the password
  field). Uploads go into a library (made when missing, "Hylki" by default)
  and a folder inside it.
- **Dropbox:** sign in through your browser. Dropbox only lets a registered
  app sign in, so make one for yourself; it takes a minute and stays private:
  1. Open [dropbox.com/developers/apps](https://www.dropbox.com/developers/apps)
     signed in to your Dropbox and press **Create app**.
  2. Choose **Scoped access**, then the access type: **App folder** gives
     Hylki its own folder under *Apps* and nothing else, **Full Dropbox** puts
     uploads in the folder named in the account's settings.
  3. Give the app a name no one else has used ("Hylki for Jane", say) and
     press **Create app**.
  4. On the **Permissions** tab tick `account_info.read`,
     `files.content.write` and `sharing.write`, then press **Submit**.
  5. On the **Settings** tab, under *OAuth 2 → Redirect URIs*, enter
     `http://localhost:41597/` and press **Add**. The port is fixed because
     Dropbox matches redirect URIs exactly.
  6. Copy the **App key** from the top of the Settings tab.

  In Hylki, add a Dropbox account under Settings → Cloud Storage, paste the
  app key and press **Connect with Dropbox**; the browser opens, you approve
  the app, and the account's e-mail appears in the dialog. The app can stay
  in *Development* status, which allows your own account (Dropbox asks for a
  production review only past a few hundred users). A build can carry an app
  key of its own (the `[dropbox]` entry in `oauth.toml`, or
  `HYLKI_DROPBOX_CLIENT_ID` at build time), in which case the field can stay
  empty. Link passwords and expiry dates are a paid Dropbox feature; on a
  Basic plan leave both off, or the share step reports it.

### Address books

**Settings → Accounts → Contacts** lists every address book Hylki reads
contacts from, one row each, as the Mail group above it lists mail accounts: the Hylki book, the books
on this computer that GNOME Contacts and Evolution keep, each GNOME Online
Accounts account that keeps contacts (Google, Microsoft 365, Nextcloud,
iCloud), each [CardDAV account](#carddav-accounts) and each
[LDAP directory](#ldap-directories). A row names the account, what it holds,
and where it was set up: **Hylki**, **GOA** or **Evolution**.

A row's switch uses the address book in Hylki or leaves it out: of Contacts,
the composer's suggestions, sender pictures, the
[filters on Contacts](#filtering-on-contacts) and syncing. The switch is
Hylki's own; GNOME Contacts and Evolution go on using the book. An account
whose Contacts are switched off in GNOME Online Accounts has its switch
greyed out, and says so.

The arrow at the end of a row opens the address book's page. Its **Name**
field gives the account a name of its own in Hylki: in this list, and
under its address books in the sidebar's Contacts list, while GNOME
Contacts and Evolution keep the account's. An account's page lists its
address books, each with a name that can be changed the same way, as
**Rename…** in the sidebar does, and a switch of its own, under the
account's switch. A name left blank, applied, is the account's or the
book's own again. The Hylki book's page holds its import and export. A
GNOME Online Accounts account's page has **Open Online Accounts**, where its
sign-in is changed; a CardDAV account's and a directory's page is their form,
with **Remove**.

**Add Address Book…** offers a CardDAV server, iCloud, Nextcloud, Fastmail,
Yahoo and an LDAP directory, set up in Hylki, and Google and Microsoft 365,
which are added in GNOME Online Accounts and then listed here; the refresh
button beside it looks again for one just added there. Every kind but the
Hylki book is kept by Evolution Data Server; without it, the page says so.
**Save new contacts in**, at the foot of the page, sets the book a contact
made in Hylki goes to.

**Show names from Contacts**, on the same page, names a sender or recipient
whose address is in an address book by the name saved there, not the one
the message gives: in the message list, the reader and the new-mail
notification. A contact then reads the same on all their mail, and mail
that puts a contact's name on another address shows the name it gave,
which gives it away. Address books that fill themselves from mail
(Collected Addresses, Recently Contacted, Other Contacts) are not used for
this, and a contact saved without a name keeps the message's.

**Show the Reply-To sender**, below it, names mail by the first address in
its Reply-To header instead of From, when it has one: in the message list,
the reader and the new-mail notification. A web form sends from its own
address and puts whoever filled it in under Reply-To, so the list shows
that person. The reader's header still shows the From address after the
name, as "via no-reply@example.com". Mail from your own accounts, and mail
whose Reply-To is its From address, keep their sender. A mailing list that
sets Reply-To to its own address is named by the list. Mail downloaded by
an earlier version shows the Reply-To address in place of the name until
it is fetched again.

**Show the address behind a Duck Address**, below that, is for DuckDuckGo
Email Protection. Mail between a Duck Address and someone else goes through
a relay address that spells out the other person's address:
`brian_at_gmail.com_jane@duck.com` is brian@gmail.com writing to, or written
to from, jane@duck.com. With the switch on, the reader shows such an address
as brian@gmail.com with a `duck.com` mark after it; pointing at the mark
shows the relay address. The message list and notifications show it the
same way where the mail gives no name, and a saved contact for
brian@gmail.com names it. The sender's picture is looked up by
brian@gmail.com, and a recipient pill in the composer shows it with the
same mark. Clicking the address, Copy Address, replies and new messages
keep using the relay address, so the mail still goes through duck.com. The
switch is off by default. Searching for brian@gmail.com, `from:` and `to:`
included, finds the relay address however it is set.

A contact's photo is the sender's circle in the message list and in the
reader's message headers. Without one, the circle shows the sender's
Gravatar or their domain's logo when those are switched on in **Settings →
Privacy**, and otherwise their initials.

### The Hylki address book

Hylki keeps an address book of its own, the **Hylki Address Book**, beside
the address books of GNOME Contacts, which Evolution Data Server (EDS)
holds. It is there whether EDS is installed or not. Its contacts are
created, edited and deleted like any other, and their addresses and photos
are used for suggestions and avatars.

The Contacts view searches as the message list does. The search button in
the list's header, <kbd>Ctrl+F</kbd> or <kbd>/</kbd> shows the search field,
and <kbd>Esc</kbd>, or leaving the field empty, hides it and clears the
search. **Settings → Contacts → Keep the search field open** shows it at
all times. Searching for "group" or "groups" lists every group, whatever
its name. The button at the right of the header sorts the people by first
name, last name or email. Its **Show only** column keeps the groups alone,
or the people with a photo, an email address, a phone number, a street
address, a birthday or a company, or those in no group. The button turns
the accent color while a filter is on, and **Clear Filters** shows
everything again.

**Contacts** is a row of the sidebar's footer, or a button at the foot of
the account rail. Without the rail it is also the last row of the unified
section (below the folders with a single account), and its chevron opens
the address books beneath it. With the rail, the sidebar lists the address
books in place of the mail while Contacts is open, under a **Contacts**
heading, and a click on an account circle or the unified circle goes back
to the mail. The Hylki book comes first, then each account. The heading is
lit while every contact shows; a click on the Contacts button again while
Contacts is open shows them. Without the rail, a click on the **Contacts**
row shows every contact. An account with one address
book is that book's row, with the account or server it is kept by in
small type under its name; an account with several is a row of its own,
with how many contacts they hold together, and its books under it.
Every book shows how many contacts it holds, and its groups are under
it. An account or a book with groups folds and opens with the caret
beside it, as a folder with sub-folders does; the list, the accounts and
the books stay open or folded as they were left. Picking a book lists its
groups, by name, and then its contacts; picking an account lists the
groups and contacts of all its books. Picking a book opens Contacts on its contacts alone; picking a
group lists the group and then its people, with **Remove from Group** in
their right-click menu. An LDAP directory, under **Directories**, is
searched by typing. A book's right-click menu has **New Contact** and
**New Group**, made in that book, and **Rename…**, which gives the book
a name of its own in Hylki: in the sidebar, on its contacts' cards and
wherever Hylki names it, while GNOME Contacts and Evolution keep the
book's own. **Use Its Own Name**, in the same window, goes back to it. A
group's menu has **New Message**, **Edit Group** and **Delete Group…**.

Contacts dragged from the list onto a book in the sidebar are copied
there, and stay where they were. With <kbd>Ctrl</kbd> held as they are
dropped they move instead, after a question that names both books.
Dropped onto a group, they join it, copied first into the group's book
when it needs them (see [Contact groups](#contact-groups)). A drag takes
every contact selected with the one dragged. A book Hylki cannot write
to, and a group it cannot change, take no drop.

Several contacts are selected together with <kbd>Ctrl</kbd> or
<kbd>Shift</kbd> and a click, or <kbd>Ctrl+A</kbd> for the whole list. The
right-hand pane then lists them, with **Add to Group**, which puts them in
a group (those it can take: see [Contact groups](#contact-groups)), **Move
to…**, which asks for another address book and moves them there, and
**Delete…**; a right-click on one of them offers the same, with **Move to
Address Book…** for the move. A move adds each contact to the
book picked and removes it from the one it was in, locally and on the
server, with its photo; a group that names it by its card in the old book
loses it. Contacts in a book Hylki cannot write to are not moved. With a
group picked in the sidebar, the pane has **Remove from Group** for them
too.

A new contact, made with the **+** button, has an **Address
book** row at the top of its form that picks where it is saved; it starts on
the book picked in the sidebar, or on the default book when every book is
shown. A contact being edited can move to another book
from the same row, which then names the one it is in: saving asks first,
and moves it with its changes. A contact's right-click menu has **Move to
Address Book…** too, which lists the books it can go to; one picked and
**Move** pressed, the contact moves. It needs no address books in the
sidebar to drag onto. Several selected together move with **Move To…** (see
below). A move takes the contact out of its book and puts it in the other,
locally and on the server; a group in the old book that held the contact no
longer has it. A contact in a book Hylki cannot write to stays where it
is, and the menu item is unavailable when there is no other book to go to.

The contact form holds the photo, which **Change Photo…** replaces with an
image file (made at most 512 pixels a side and kept in the card) and
**Remove Photo** takes away; the name, nickname, organization, title and
birthday (a day and a month, the year if known); email addresses and phone
numbers, each with a label (Home, Work, Mobile, Fax); postal addresses, in
their parts; websites; and a note. No field is required: a card with only a
phone number, or only a company, is a contact, and one with no name is
listed by its email address, nickname, company or phone number, which the
list also shows under the name when there is no email address. Every card
in every book is listed, so someone kept in two books shows twice, each
with its book named.

The Hylki book's page in **Settings → Accounts → Contacts** shows how many contacts it
holds, and has **Import vCard or CSV files**, **Export as a vCard file** (one `.vcf`
file with every contact, which other apps can import) and **Delete all
contacts**, which asks first and leaves the other books alone. **Save new
contacts in**, on the same page as the list, sets the default book for
contacts made in Hylki, from the Contacts view or with **Add Sender to
Contacts**. Until it is set, a new contact goes to the first writable EDS
book, or to the Hylki book when there is none.

Importing reads `.vcf` and `.csv` files, from Settings or from **From
Files…** in the menu of the import button in the Contacts view's header.
Once the files are chosen, **Import Contacts** asks which address book they go to: the Hylki book or any EDS
book that can be written to. It starts on the book the Contacts view is
showing, and from Settings on the Hylki book. A `.vcf` file can hold many
contacts, in vCard 2.1, 3.0 or 4.0. A contact with the same ID as one
already in the book updates it, and one without an ID is matched by its
content, so importing a file into the same book twice adds nothing new. A
contact list in the file becomes a group (see
[Contact groups](#contact-groups)). Entries with neither a name nor an
address are skipped; truncated or oversized entries (over 5 MB) are counted
as damaged; a second card with the same ID in one file is skipped, so the
first is kept. Files over 50 MB are refused, and photos are used only when
they are inside the file: nothing is fetched from the web. A person who is
in both an EDS book and the Hylki book appears in each, with the book
named, and once in the composer's suggestions.

A CSV file's first row names its columns, and each column with a value in
it has a row in **Import Contacts**: its name, its first values, and the
contact field it fills, which can be changed to any other field or to **Do
not import**. Columns start matched by their names. The exports of Google
Contacts, Outlook and Thunderbird are matched as they are, and so are
columns named in English: Name or First Name and Last Name, Email, Phone,
Company, Job Title, Address or its parts (Street, City, Postal Code,
Country), Website, Birthday and Notes. A column of email addresses is
matched to Email whatever its name. A label column, such as Google's
"E-mail 1 - Label", gives the value after it its label (Home, Work, Mobile
or Fax). Under the file's name the window counts the contacts and groups
the file makes; it imports nothing until a column is matched to a name, an
email address or a phone number. Commas, semicolons and tabs all work as
the separator, and the file can be UTF-8, UTF-16 or Windows-1252. A row
with no name, address, phone number or company is skipped.

**From Thunderbird…**, in the same menu, reads Thunderbird's address books
where they are, with no export first: from `~/.thunderbird`, the
Thunderbird Flatpak's folder or the Snap's. **Import Contacts** lists each
book of each profile with its number of contacts and groups, each with a
switch; Collected Addresses, everyone Thunderbird has seen you write to,
starts switched off. When no profile is found, a folder chooser asks for
the profile folder, and an `abook.sqlite` file can be chosen with **From
Files…**. Thunderbird can stay open while it reads. Contacts keep
Thunderbird's IDs, so a second import updates them, and mailing lists
become groups. Thunderbird 78 or later is needed; photos on cards made
before Thunderbird 102 are not imported.

**From Mail…**, in the same menu, lists the people in the mail Hylki keeps
who are not in Contacts yet, each with the number of messages they are on,
sent or received, most first. Your own addresses are left out, and so are
no-reply senders, bounce addresses, the mail system's own, and senders
whose mail is only in Trash or Junk. Address books that fill themselves
from mail, such as Evolution's Collected Addresses, do not count as
Contacts here. **Look in** narrows the list to one account's mail, or to
one folder: its list has each account with its folders under it, and
typing finds one by name. The
search box filters by name and address, **Select All** and **Select None**
act on the people the search shows, and **Import** adds the ones ticked
to the book chosen in **Import into**, each with the name the mail gives
them, or the address when it gives none. Importing the same people again
adds nothing new.

Google's labels, Outlook's categories, or a column matched to **Groups**,
put each person in the group of that name, which is made when the book has
none. A book whose groups are Evolution lists, such as the Hylki book or
On This Computer, takes only the people with an email address into them; a
CardDAV book's groups take everyone. A Nextcloud book keeps the names as
categories on each contact, and a Google or Microsoft 365 book, which keeps
no groups, leaves them on each contact.

The book is the file `local_contacts.db` in Hylki's data folder, kept apart
from the mail cache, so clearing the cache leaves it alone.

### Contact groups

A group is a name for several people, such as a team or a club, that the
composer offers like a contact. Typing part of its name in To, Cc or Bcc
lists it among the suggestions with the number of people in it, and picking
it adds a pill for each of them. People already in that field are not added
twice.

A group can be set to **Send as Bcc**. Picking it in any field then puts its
people in Bcc, and opens the Bcc row, so they do not see each other's
addresses. To still needs at least one address, your own for example.

A group is listed in the sidebar under its address book, and picking it
lists its people (see [The Hylki address book](#the-hylki-address-book)).

**New Group**, under the **+** button in the Contacts view, makes a group in
the address book picked at the top of the form: the Hylki book, a book on
this computer, or a CardDAV book such as iCloud's. Google and Microsoft 365
keep no groups, so their books are not offered. Add people by typing part of a name or address and picking
from the matches under the field, or by typing or pasting addresses and
pressing <kbd>Return</kbd>. The matches are the composer's suggestions: your
contacts, and the addresses in the mail you have sent and received, marked
with a clock. <kbd>↓</kbd> and <kbd>↑</kbd> move through them and
<kbd>Return</kbd> adds the one highlighted. Anyone with an address can be in
a group, not only people in your contacts. A contact's right-click menu has **Add to Group**,
and a group's card has **New Message**, which writes to everyone in it. The
group's pencil, at the top of its card, changes its name, its people and the
Bcc switch, and its **Address book** moves it to another book: saving makes
the group there, with its people, and then removes it from the book it was
in. Moved into a CardDAV book, its people are copied there as contacts when
the book does not have them yet; moved into the Hylki book or one on this
computer, whose groups hold addresses, its people with no email address are
left out. The form says so when another book is picked.

The lists made in Evolution, kept in the books of Evolution Data Server, are
shown and offered too, and Evolution's **Hide addresses when sending mail to
this list** is the same as **Send as Bcc**. They can be changed in Hylki as
well.

A group in the Hylki book or on this computer is saved as an Evolution list,
so **Export as a vCard file** carries it to Evolution, and back. A group in
a CardDAV book is saved as Apple Contacts and iCloud save theirs, which
the Apple apps, Fastmail and DAVx⁵ read as groups too. Such a group holds
contacts of its own book. A contact of another book put in it with **Add
to Group** is copied to the group's book first, whole: phone numbers,
photo and all, and the original stays where it was. Someone the book
already has, by address (or, with no address, by name), is not copied
again. Someone added in the group's form by typing an address is added to
the book as a contact with their name and address. The groups made by Apple
Contacts and iCloud can be changed in Hylki the same way. Such a group can
hold people with no email address, known by a phone number for example:
they are listed in it as having none, and mail to the group goes to the
others. An Evolution list holds addresses, so a contact with none cannot
join one.
Send as Bcc is kept in the group, where other apps pass it over. A vCard 4
group (`KIND:group`) is shown and offered with the people it names in the
same book, but is changed in the app it came from. Groups are not counted as contacts in **Settings →
Contacts**, and the people in a group do not count as contacts for the
filters below.

A group in a Nextcloud book is saved the way Nextcloud keeps its own. It has
no card: it is a category on the card of each person in it, which the
Nextcloud Contacts app, DAVx⁵ and Thunderbird show as the group. The
categories on a Nextcloud book's contacts are listed as its groups.
Changing a group in Hylki changes its people's cards: someone added gets the
category, someone removed loses it, and renaming or deleting the group
renames it on, or takes it off, every card that has it. The people stay.
Like an Apple group, it holds contacts of its own book, copied there from
another book when they join, and can hold people with no email address. A
group with nobody in it has nothing to keep it, so a new one needs at least
one person. Send as Bcc is kept in Hylki, since a category cannot say it.
Hylki knows a Nextcloud book by its address, which has `/remote.php/` in it.

### Filtering on Contacts

A filter condition can be **Sender is in Contacts** or **Sender is not in
Contacts**, under **Settings → Filters**. They take no text. The sender's
address is looked up in the address books Evolution Data Server keeps and
in the Hylki book. Books that fill themselves from mail you exchange are
left out, so writing to someone once does not make them a contact: they are
recognised by an English name such as "Collected Addresses", "Recently
contacted" or "Other contacts", and a book named in another language may
still count. While any book cannot be read, or all of them are empty,
neither condition matches, so mail is not filed as coming from a stranger
by mistake. The books are read again in the background at most once a
minute and after a contact changes.

A version of Hylki from before these conditions reads them as a From
address condition with no text, which matches nothing.

### CardDAV accounts

**Add Address Book…** in Settings → Accounts → Contacts adds the address books on a
CardDAV server, such as Nextcloud, iCloud, Fastmail, Radicale or a mail
provider's, without GNOME Online Accounts or Evolution. Their contacts are listed in Contacts,
in the book list above them, and suggested in the composer; a contact added
or changed in Hylki is saved to the server.

Pick **CalDAV and CardDAV Server**, or the service by name: iCloud,
Fastmail and Yahoo fill in their server, and Nextcloud asks for yours. The
form asks for:

- **Server**: the server's address is enough for most services, such as
  `nextcloud.example.org`, and Hylki finds the address books on it. A full
  CardDAV address works too. A name without `https://` is taken as HTTPS;
  write `http://` for a server without TLS, such as one on your own network.
  For iCloud, use `contacts.icloud.com`.
- **Username** and **Password**. A service that signs in with two steps
  wants an app password made for Hylki: iCloud, Fastmail, and Nextcloud with
  two-factor sign-in among them.
- **Calendars**, on by default: the account's calendars are kept too, over
  CalDAV, and show in [Calendar](#calendar). iCloud, Fastmail and Yahoo keep
  calendars on a server of their own, which Hylki fills in; on other servers
  Evolution Data Server finds them on the same one.

Saving looks for the address books and says how many it found, or why it
found none (a password the server refused, a server it could not reach). The
account's row lists its address books by name, or what went wrong. Its page
has the form, the address books with a switch each, and **Remove**, which
removes the account and its address books from this computer, leaving the
server as it is.

Google and Microsoft 365 address books are added in GNOME Online Accounts
instead, which **Add Address Book…** points to: Google takes no password over
CardDAV, and Microsoft 365 has no CardDAV.

An account is kept by Evolution Data Server, the service GNOME Contacts and
Evolution keep their address books in, as one of Evolution's own collection
accounts. Hylki adds no CardDAV client of its own, so an account set up in
Evolution's collection accounts is listed here as well, and one added here
shows in Evolution and GNOME Contacts. Evolution Data Server keeps the
password in the keyring, signs in with it by itself and syncs the address
books. While Hylki runs it keeps every address book that syncs with a server
open, so they stay up to date on desktops with no GNOME Contacts to do it,
and opening Contacts fetches what changed if that was more than five minutes
ago. Away from GNOME, Evolution Data Server has to be installed: it is the
`evolution-data-server` package on every major distribution and runs without
GNOME. Without it, the page says so.

### Calendar

**Calendars** in the sidebar's footer shows the calendars in place of the
mail: every calendar Evolution Data Server keeps, which is GNOME Calendar's
and Evolution's, the ones of GNOME Online Accounts (Google, Microsoft 365,
Nextcloud), those of [CardDAV accounts](#carddav-accounts) with
**Calendars** on, and [CalDAV accounts](#caldav-accounts) set up here.
Without Evolution Data Server, Hylki keeps calendars of its own as `.ics`
files in `~/.local/share/hylki/calendars/`. The switch at the top of
**Settings → Calendars** turns the calendar off altogether: the row, the
day panel, the task panel and the reminders go. The launcher's **Calendar** action opens Hylki on it.

To make Hylki the desktop's calendar, choose **Hylki** under **Calendar** in
GNOME Settings → Apps → Default Apps. The calendar in the clock menu then
opens Hylki on its calendar, and an `.ics` file opened from Files, a browser
or another program shows its events and asks which calendar they go to, as
**Add Calendar → Import Events…** does.

The **day panel** shows one day's hours down the right of the window,
beside the mail, Contacts or the attachments, with **Coming Up** underneath:
the rest of today, then the week after. Settings → Calendars → Day Panel
hides the hours and sets how far ahead the list looks, from a week to 90
days. Another day's list starts the day after it. With the hours hidden the
panel is named **Coming Up** and always lists from now on, with no arrows,
and each day in the list has its own button that opens the calendar on that
day. The calendar button at the right of the reader's
toolbar, **Main Menu → Layout → Day Panel** or Ctrl+Shift+D shows and hides it; it
stays out of the way while the calendar itself is open. The arrows move it
a day at a time, the calendar button returns it to today, **+** adds an
event as the calendar's own **+** does (its **New Event…** on the panel's
day), and its last button opens the calendar on that day. Events are made, moved, opened and
answered in it as in the Day view.

The header switches between **Day**, **Week**, **Month**, **Year** and
**List**, and **Today**, the arrows and the keys below move through them.
The calendar button in the header opens the calendars, grouped by account,
each with a check that shows or hides it here; the button is tinted while
any is hidden, and **Show All** brings them back. With the account rail
the calendars are in the sidebar instead, under the search, with
**Show All** and **Add Calendar** at its
foot, and a click on an account circle goes back to the mail. A calendar's ⋯ button (or
a right-click) has **Show Only This Calendar**, its color, **Set Alias…**
(a name of your own shown in Hylki alone, stored as `aliases` in
`calendar.toml`), **Refresh**, and
for a calendar on this computer or a subscription its name and **Delete
Calendar…**. **Add Calendar** makes a calendar on this computer, subscribes
to a published calendar (a `webcal://` or `.ics` address, read again every
hour; one behind a password is given as `https://name:password@host/…`, and
the password goes to the keyring), imports an `.ics` file, or adds a
[CalDAV account](#caldav-accounts).

Making an event:

- Drag across the hours of a day, or across days in the all-day row or the
  month, and give it a title. **More Details…** opens the editor.
- Double-click an empty hour or day.
- The header's **+** reads a sentence: "Lunch with Sam tomorrow at 12:30"
  is an event called "Lunch with Sam" at 12:30 the next day. A day alone
  makes an all-day event. **New Event…** opens the editor.

Click an event for its details: when, how it repeats, where, the alerts,
the people invited and where each stands, the notes, and **Join Meeting**
when it links to Zoom, Google Meet, Teams, Webex, Jitsi or a similar
service. A meeting someone else organized has **Accept**, **Maybe** and
**Decline**, which mail the organizer the answer from your account and
keep it in your copy. For a repeating meeting they ask whether the answer is
for that event only, that one and the ones after it, or all of them.
Double-click, or **Edit**, for the editor.

Drag an event to move it, and drag its bottom edge to make it longer or
shorter; times snap to the quarter hour, and Ctrl and the wheel make the
hours taller or shorter. A change to a repeating event asks whether it is
for that event only, that one and the ones after it, or all of them. A
deleted event can be put back with **Undo** in the notice that follows.

The editor has the title, place, calendar, its color, start and end, **Repeat** (every
day, weekday, week, two weeks, month or year, or **Custom…** for every so
many days, weeks, months or years, on chosen weekdays, or on the first or
last Tuesday of the month), how a repeat ends, two alerts, whether the time
shows as busy or free, the status, **Private**, the people invited, a link
and notes. Moving an event to another calendar moves its whole series.
An event's **Color** is its calendar's until another is picked: one of the
palette's, or any color from the last disc. It is kept in the event (the
iCalendar `COLOR` property), where Evolution and other apps that read it
show it too. iCloud, Nextcloud and Fastmail keep it; Google, Microsoft 365
and Exchange drop it, so on their calendars the row is greyed out and says
so.
People added under **Invitees** get an invitation by mail when it is saved,
from the account whose address is the organizer's, and a notice when it is
cancelled. Their answers update the event when they come back to the
calendar's server.

Search (Ctrl+F) looks through the titles, places, notes and attendees of a
year back and two years ahead.

From the mail: **Add to Calendar** on an invitation adds it to the calendar
new events go to, and **Accept** or **Maybe** adds it with your answer on
it. **Create Event…** in a message's menu writes to the same calendars.

**Settings → Calendars** sets the first day of the week, whether Week shows
seven days or five, week numbers, whether events that have ended are drawn
faded, the working hours (shaded outside them), a new event's length, alert
and calendar, and whether declined meetings show. A declined meeting is drawn
faded and struck through. **Show reminders** decides who shows an event's alerts: **Automatic**
leaves them to Evolution Data Server's alarm service where it runs, as it
does on GNOME, and shows them here otherwise; **Always** and **Never** do
what they say.

### Tasks

The **task panel** shows the task lists down the right of the window, in
the day panel's place, beside the mail, Contacts, the attachments or the
calendar. The tasks button at the right of the reader's toolbar or of the
calendar's header, **Main Menu → Layout → Task Panel** or Ctrl+Shift+O
shows and hides it, and puts the day panel away while it shows.

The lists are the ones Evolution Data Server keeps in step with their
servers: Google Tasks and Microsoft To Do from GNOME Online Accounts (with
**Calendar** switched on for the account), Nextcloud and other CalDAV
servers, and lists on this computer. A change made here reaches the server
and the other apps that read it, Endeavour and Evolution among them, and a
change made elsewhere shows up here. **Refresh** in the panel's header asks
the servers for changes, and the accounts for lists made since; the panel
asks again every few minutes while it is open.

The list at the top of the panel picks one task list, or **All Tasks**.
The **Task Lists** button beside it shows and hides lists: a check for each
list, grouped by account, and one for each account that does all of its
lists. A hidden list is left out of **All Tasks**, the list at the top and
the task dialog. Right-click a list for **Show Only This List** or **Set
Alias…**; **Show All** brings every one back. The button is tinted while any list is hidden.
An account's switch in **Settings → Calendar** hides its task lists along
with its calendars, and the account's page there has a switch for each
list.
Tasks are grouped as **Overdue**, **Today**, **Tomorrow**, **This Week**,
**Later** and **No Due Date**, a subtask under its task unless it is due at
another time. Completed tasks are folded under **Completed** at the end, the
latest 100 listed.

- Type in the field at the top and press Enter to add a task to the list
  shown, or with **All Tasks** to the list used last. A day in the text sets
  the due date and is left out of the title: "Pay rent on Friday". **+**
  opens the full dialog, with the list, the due date and a note.
- The circle completes a task, and its subtasks with it; **Undo** in the
  notice that follows takes it back. A repeating task moves on to the next
  day it is due instead, except on Microsoft 365 and Exchange, whose
  servers do that themselves.
- A click opens a task to change its title, list, due date or note, or to
  delete it. A task with subtasks stays in its list, since the subtasks
  would lose it.
- The right-click menu sets the due date to today, tomorrow or a week from
  today, or takes it away, and deletes the task. **Delete** does too. A
  task with subtasks asks first and takes them with it.

**Settings → Calendars → Tasks → Show tasks in the calendar** puts each task
with a due date in the calendar's views and the day panel as well, beside
the events: in the all-day row and the month's cells on the day it is due,
and on the hour grid where it is due at a time. A task has a round check in
its list's color where an event has its stripe or dot. A task with no due
date stays in the task panel only.

- The check completes a task, as the panel's circle does, with **Undo**.
- A click shows its list, its due date and its note, with **Delete**,
  **Mark as Completed** and **Edit**. A double click or **Edit** opens the
  task dialog, and Delete or Backspace deletes the task selected.
- Dragging a task to another day moves its due date; on the hour grid it
  moves the time, and its start goes with it.
- The right-click menu sets the due date, completes and deletes the task.
  The menu on an empty day or time has **New Task Here**, due that day.

An open task whose day has gone by shows on today, its check red, while
**Show overdue tasks on today** is on; off, it stays on the day it was due.
**Show completed tasks** keeps completed tasks in the views, faded and
struck through. The lists hidden with the panel's **Task Lists** button are
hidden in the calendar too, and a search of the calendar finds tasks as
well. The task panel reads and writes the tasks for both, so what is done in
one shows in the other at once.

Tasks made from a message with **Create Task…** (see
[Events and tasks from mail](#events-and-tasks-from-mail)) go to the same
lists. Without Evolution Data Server there are no task lists.

### CalDAV accounts

**Settings → Accounts → Calendars** lists every account the calendars come
from, each with a badge for where it was set up: **GOA** for GNOME Online
Accounts, **Contacts** for a [CardDAV account](#carddav-accounts) with
**Calendars** on, **Evolution** for one set up in Evolution or GNOME
Calendar, and **Hylki** for a CalDAV account added here. Each account's
switch shows or hides all of its calendars in Hylki, as the calendar's
Calendars menu does; other apps go on showing them. Its page has a switch
for each calendar, and says where its sign-in is changed: **Open Online
Accounts** for GNOME Online Accounts, its page under **Contacts** on the
same Accounts page for a CardDAV account (**Back to Accounts**).

An account goes by the name given to it, here and wherever its calendars are
listed or picked. Without one it goes by its user name, followed by the server
when another account signs in with the same user name, or by the calendar
address when they share the server too, as with DavMail.

An account set up in two places, in GNOME Online Accounts and in Evolution
say, brings each of its calendars and task lists twice. Hylki asks whether to
show them once or twice, in the calendar or when this list is opened.
**Show Once** keeps the ones from GNOME Online Accounts where it is one of
the two, and those only the other has. In this list the other account then
says **Shown from** and the place: its switch shows all of its calendars
again, and the switches on its page one at a time. Two people's accounts that
share a calendar are left alone. Stored as `duplicates` in `calendar.toml`.

**On This Computer**, first in the list, holds the calendars and task lists
kept on this computer: the **Personal** calendar and task list Evolution
Data Server makes, which cannot be deleted, **Birthdays & Anniversaries**,
and calendars made with **Add Calendar**. Switched off, they are left out of
Hylki altogether: the calendar's list, the views, the task panel and the
calendars new events can go to. Other apps go on showing them. Stored as
`left_out` in `calendar.toml`. **Delete Calendar…** on the Personal
calendar says it cannot be deleted, and **Open Settings** opens this page.

Mail accounts set up in Hylki whose service keeps calendars (iCloud,
Fastmail, Yahoo, Google and Microsoft 365), but whose calendars no account
brings yet, are listed under **From Your Mail Accounts**. **Add…** opens the
add page for that service with the username filled in, or for Google and
Microsoft 365 points to GNOME Online Accounts.

**Add Account…** adds the calendars on a CalDAV server, apart from any mail
or Contacts account: for a calendar kept on another server than the mail,
or a Radicale or Baïkal server of your own. Pick **CalDAV Server**, or the service by name: iCloud,
Fastmail and Yahoo fill in their calendar server, and Nextcloud asks for
yours. Google and Microsoft 365 calendars come through GNOME Online
Accounts, which the page opens.

The form asks for the server, the username and the password, as a
[CardDAV account](#carddav-accounts) does: the server's address is enough
for most services, and a full CalDAV address works too. Saving looks for
the calendars and says how many it found, or why it found none. Each
account is listed with its calendars or its sign-in problem, and its switch
turns it on or off in Evolution Data Server. Its page changes the sign-in,
lists the calendars found, and **Remove** takes the account and its calendars out
of Evolution Data Server, which keeps them, without changing anything on the
server. The calendar's own **Add Calendar → Add CalDAV Account…** opens
the same page.

### LDAP directories

The directories the composer looks recipients up in are added in Settings →
Accounts → Contacts, with **Add Address Book…** → **LDAP Directory**, and listed there
with the other address books. Once three characters of a name or address are typed in
To, Cc or Bcc, each directory that is switched on is asked for people whose
name, surname or address starts with them, and the answers join the
suggestions from GNOME Contacts and your mail. Nothing is copied from the
directory to your machine.

The search in Contacts asks the directories the same way. The people they
hold are listed after your contacts, under **In Directories**, with the
directory's name beside each address. Selecting one shows the entry: an
address starts a message, and **Add to Contacts** copies the person into the
default address book. Each directory is also in the address book list above
the contacts, by name after the address books: picking it shows only the
people the search finds there. A directory switched on in Evolution is searched
without restarting Hylki.

A directory is an address book in Evolution Data Server, the service GNOME
Contacts and Evolution keep theirs in. Hylki adds no LDAP client of its own,
so a directory set up in Evolution is listed here as well, and one added
here shows in Evolution. Removing one removes it for both.

- **Server** and **Port**: 389 for StartTLS or no encryption, 636 for TLS
  (LDAPS). The port follows the encryption unless you set another. A server
  written as a URL, such as `ldaps://ldap.example.com:636`, sets the
  encryption and the port from it.
- **Encryption**: StartTLS checks the server's certificate against the
  system's trusted certificates, so a server with a self-signed one needs
  TLS (LDAPS), which Evolution Data Server connects to without that check.
- **Search base**: where in the directory people are, such as
  `ou=people,dc=example,dc=com`. **Search** takes the whole tree under it or
  only its first level.
- **Sign in as**: the entry to bind as, such as
  `cn=jane,ou=people,dc=example,dc=com`, and its password. Leave both empty
  for a directory that can be searched anonymously. The password is kept in
  the keyring and handed to Evolution Data Server when the directory asks
  for it. A directory set up in Evolution with its password remembered needs
  none in Hylki: Evolution Data Server signs in with the one Evolution
  stored.

Saving checks the connection and says whether the directory answered, or
why not (a password it refused, a server it could not reach or find, TLS
that could not start). The check gives up after 30 seconds. A directory
that fails during a search, such as one that needs a password neither
Hylki nor Evolution has, says why under **In Directories** in Contacts, once
in the status bar of each composer, and in its row in Settings → Accounts → Contacts. It is left alone for 30 seconds before it is asked again. The
console ([the status bar](#the-status-bar) with **Settings → System → Console
mode** on) records each directory's answer to a search: how many entries it
found and how many of them have an address, and **Export log** saves it. The Flatpak
reaches the desktop's Evolution Data Server, which has to be installed on
the system, as it is with GNOME.

### The Microsoft 365 directory

A Microsoft 365 account signed in within Hylki can suggest people from the
organization's directory as a recipient is typed, alongside LDAP
directories. Turn on **Search the organization directory** under Microsoft
365 in the account's settings, where the account's other Microsoft Graph
switches are too. Microsoft then asks to approve access to the directory (the
People.Read and User.ReadBasic.All permissions). Where an organization lets
only administrators approve apps, an administrator approves Hylki once, at
the link shown. Accounts added through GNOME Online Accounts cannot use it,
since GNOME holds their sign-in; add the account in Hylki with the Microsoft
365 / Outlook provider instead.

With **Suggest only from this account** on as well, a message written from
that account is offered only the organization's directory and the people in
the account's own mail. The directory's list includes the account's Outlook
contacts. GNOME Contacts, LDAP directories and the other accounts' mail are
left out, so a work account does not offer personal addresses.

### Translating messages

Settings → Translation sets up a translation service you have an account
with, under your own key:

| Service | What it needs | Notes |
| --- | --- | --- |
| DeepL | an API key | A free key (ending in `:fx`) covers 500,000 characters a month. |
| Google Cloud Translation | an API key | The Basic (v2) API; the project needs billing turned on, even for the free allowance. |
| Microsoft Translator | a key, and the resource's region | Leave the region empty for a global resource. |
| LibreTranslate | the server's address, and a key if it asks for one | Can run on your own computer or network, so messages never leave it. |

**Check the settings** translates a greeting to show that the service
answers. **Translate into** is Hylki's own language unless another is chosen.

A message is translated from the A文 button in its card's actions, or from
Translate in its right-click menu. The card then shows the translation, with a banner naming the service and the language
it came from, and **Show Original** in the banner or the menu switches back. The
subject is translated with it, in the heading above the message. A
translation is kept for
the rest of the session, so opening the message again costs nothing more.

What is sent is the message's text, a paragraph or a cell at a time, with
the bold, italics and links inside it but none of the sender's styling,
images or link addresses. The translation is put back where the text was, so
the message keeps its design; a plain-text message is shown as Reader View
shows it. Long messages go in pieces, and one with over about 120,000
characters to send is not sent.
Messages that arrived encrypted are never sent.

With **Offer to translate** on, a message in a language other than the one
translations go into shows a Translate button above it. Which language a
message is in is worked out on this computer; nothing is sent until the
button is pressed.

In the composer, the A文 button beside the format chooser translates what
you are writing: the selection if there is one, otherwise everything you
wrote above the quote and signature, which are left as they are. It offers
the language of the message you are answering first, recognised offline,
then the one you used last, then every other. When everything is
translated, the subject is too, unless the message is a reply or a forward,
whose subject is already the conversation's. The translation replaces your
text as one edit, so Ctrl+Z gives back what you wrote. Until you change the
text again, the same menu offers **Show Original**, which puts back what you
wrote, subject included, and then **Show Translation**. It works in rich
text, plain text, Markdown and HTML. A message set to be encrypted is never
sent for translation.

The settings are in `translation.toml`; the key is in the keyring.

### Signatures

An account's signature is written in the **Signatures** group of its
settings, in the same editor as a message; **Import File…** loads one from
an HTML or text file. **Edit HTML**, at the end of the editor's toolbar,
shows the signature as its HTML source to edit in place, and **Preview**
turns it back into the formatted signature. Scripts and style sheets are
removed from the source; inline styles, tables and pictures are kept.

**Add Signature** starts another, for writing in another language or a
shorter one for quick replies. Once there are two, a **Signature** chooser
picks the one being edited and a **Name** field names it. **Start messages
with this signature** marks the one new messages, replies and forwards open
with; with it off for all of them, a message opens without one. A signature
left empty is not saved.

With more than one, the composer's **Insert signature** button lists them
by name, with **No Signature** at the end. The one picked replaces the
signature in the message, in the same place; with none in the message, it
goes where a signature goes. Changing **From** to another account puts in
that account's own signature; an alias of the same account keeps the one
picked.

A signature's **Sender name** replaces the account's name in From while that
signature is in the message, so one mailbox can sign as different people
(empty keeps the account's name). It applies to the account's own address
only: an alias keeps its own name. The From row then shows even when the
account has a single address.

### Where the signature goes

In a reply or forward the account's signature is placed above the quoted
message, so it closes what you wrote rather than what the other person did.
**Settings → Composing → Signature in replies** moves it below the quoted
message instead, the placement Hylki had before 1.38. The setting applies
when a composer opens; a draft keeps its signature wherever it was saved.

The signature follows a blank line and nothing else. **Settings → Composing →
Separator line above the signature** puts the traditional `-- ` line (two
dashes and a space) between them, as Hylki did before 1.42. Thunderbird,
Evolution and Mutt use that line to show the signature dimmed and to leave it
out when they quote your message; Gmail, Apple Mail and Outlook ignore it.

**Edit as New** leaves the signature out, since the copied message already
has one. **Insert signature**, the button beside Translate at the end of the
formatting row, puts the From account's signature where the cursor is, on a
line of its own; with several it lists them, as above. Right-click the
button for **Insert Before the Text** or **Insert After the Text**, the top
or the end of the message, with the signature last picked or else the
default. A signature already in the message moves rather than doubling; one
inside a quoted message is left alone. The button is there only for an
account that has a signature.

### Replies and forwards

A reply or a forward opens in the reading pane, beside the message it
answers. **Settings → Composing → Reply and forward in the main window**,
switched off, opens them in a window of their own instead, as **Compose in
the main window** does for a new message.

A compose window stays above the main window. **Settings → Composing →
Keep compose windows above the main window**, switched off, lets the main
window come in front of it, so other mail can be read while a message is
being written.

A compose window opens at the size the last one was given, maximized if
that one was.

A reply opens with a line above the quoted message, "On Oct 25, 2026 at
14:03, Ada wrote:" in the app's language. **Settings → Composing → Reply
Header** changes it: `{name}`, `{address}`, `{date}` and `{time}` are
filled in from the original, so `{name} <{address}> wrote on {date}:` gives
"Ada <ada@example.org> wrote on Oct 25, 2026:". The date and time follow
**Date format** and **Clock** in **Settings → Date and Time**. The button at
the end of the row restores the default, which follows the language of the
app. A forward opens with the original's From, Date and Subject, in the
app's language too.

The quoted message keeps its layout: its colors, fonts, tables and the
pictures it carries inside itself look as they do in the reader, and go to
the recipient that way. Pictures on the sender's server show only when the
reader shows them for that message, so answering a message does not load
anything reading it did not. The recipient still gets them. In dark mode a
quoted message that sets its own colors keeps the light ground it was
designed for.

The quoted message opens folded behind a ••• button, since the reading pane
beside the composer shows it already. A click shows it, with the button
moved above it to fold it again. It is sent either way. A delete that would
reach the folded quote, such as Select All and Delete, opens it instead of
removing text that cannot be seen; the next one removes it. Markdown and
HTML source show the quote as source. **Settings → Composing → Fold quoted
text**, on by default, switched off, opens every quote in full.

To quote only part of a message, select the text in the reader, right-click
it and choose Reply, Reply All or Forward under **Quote Selection**. The
quote keeps paragraphs, lists, links, tables, bold and italics, without the
sender's colors, fonts and pictures, and opens unfolded. Text selected in an
older quote stays marked as one. A forward made this way leaves the
message's attachments out; **Forward** itself still takes them along. Every
other way to answer quotes the whole message, whatever is selected.

A message that was replied to shows a reply arrow in the message list, one
that was forwarded a forward arrow, and one that was both shows both. A
conversation's row shows them for its newest message in the folder. The
arrows are kept on the server, so a message answered from another client
shows them too. The arrow appears as soon as a reply or forward is sent,
and goes again if the send is undone or fails; a message that waits in the
Outbox, or is sent later, marks its original when it goes. IMAP keeps them as the `\Answered` flag and the `$Forwarded` keyword,
JMAP as `$answered` and `$forwarded`, and POP3 in Hylki only. Microsoft 365
keeps only the last thing done to a message, as Outlook shows it, so a
message replied to and then forwarded there shows the forward arrow alone.
Mail already downloaded shows its arrows once it is fetched again.

### Replies filed beside the original

A copy of a sent reply goes with the rest of sent mail unless the account
says otherwise. In **Settings → Accounts → the account → Special Folders**, **Save a copy
of replies in** has two other choices:

- **Folder of the original** files the copy of a reply in the folder of the
  message it answers, so a conversation kept in a project folder keeps your
  side of it there too. A reply to mail in the Inbox is filed in the Inbox.
- **Folder of the original, not the Inbox** does the same, but a reply to
  mail in the Inbox goes with sent mail.

The folder is the one the original is in when the reply is sent, so a
message moved while you were writing is followed. A reply goes with sent
mail when the original is in Sent, Drafts, Templates, Trash or Junk, when
it is no longer in the account, when it is in another account than the one
the reply is sent from, and when the folder will not take the copy. On
Gmail, a message under a label is answered into that label, not into All
Mail. Forwards and new messages are not affected.

It applies to IMAP and JMAP accounts. Microsoft 365 files its own copy in
Sent Items, POP3 has no folders to file it in, and with **Server saves its
own copy of sent mail** on, the server's copy is the only one.

### Drafts saved as you write

A message being written is saved to the Drafts folder on its own every 30
seconds while it changes, so a crash or a lost connection costs at most that
much. Nothing is saved before you have changed anything, so an untouched
reply leaves no draft. Each save replaces the one before, and **Save Draft**,
**Send** and **Send Later** replace or remove it as they would a draft you
saved. **Discard** on a new message removes the copy it left; on a draft you
had saved before, the last automatic save stays. A save that fails, offline
say, is tried again at the next one, without a message about it.

After **Discard**, **Undo Discard** in the main menu, or Ctrl+Z, opens the
message again in a composer as it was, as a new message. The last ten
discarded messages can be brought back this way until Hylki quits. With
**Settings → Composing → Undo after Discard** on, a notice at the foot of the
window also offers **Undo** for 15 seconds. A template's changes are
discarded without it.

### Undo Send

A message sent waits five seconds before it goes, with **Undo** on offer
in a notice at the foot of the window. **Esc** does the same as Undo
(the most recent message, when several wait), unless a text field or a
composer has the focus. Undo brings it back to the composer
it was written in: a reply to the split beside its conversation, if that
conversation is still open, anything else to a window. If it cannot be
sent, the status bar says why. **Settings →
Composing → Undo Send** sets the wait to 3, 5, 10, 20 or 30 seconds, or
**Off** to send at once. Send Later does not wait: a scheduled message can
be edited or removed in the Outbox until its time.

While it waits and while it is being sent, the message is listed in the
**Outbox**, where **Edit** and **Delete** bring it back to the composer and
**Send** sends it without waiting. Quitting Hylki before the wait is over
keeps it in the Outbox, and it is sent at the next start.

### Empty subject

A message with no subject, or one of spaces alone, is asked about at
**Send**: **Send Anyway** sends it, and **Cancel**, the default, puts the
cursor in the subject. **Settings → Composing → Ask before sending without
a subject** turns the question off. Mail Merge does not ask.

### Attachment reminder

When what you wrote mentions an attachment and nothing is attached,
**Send** asks first: **Send Anyway** sends the message as it is, and
**Cancel**, the default, goes back to it. The quoted original of a reply
or forward and the signature are not looked at, and a file uploaded to the
cloud or a picture put in the text counts as an attachment.

**Settings → Composing → Attachment Reminder** lists the words looked for,
separated by commas. A word in the message counts when it starts with one
of them, whatever its case: "attach" covers "attached" and "attachment",
"allegat" covers "allegato" and "allegati". The default list covers the
languages Hylki is translated into; the button beside the list puts it
back. An empty list never asks.

### Snoozing mail

**Snooze** puts a message away until a time you choose, then moves it back
to the folder it came from, unread. It is on the reader's toolbar, in a
message's right-click menu, and on <kbd>z</kbd> with single-key shortcuts
(<kbd>b</kbd> with Gmail's keys). The menu offers this evening, tomorrow
morning and afternoon, Saturday and Monday morning, and **Pick a date and
time…** for any other. A conversation's row snoozes the conversation, as
much of it as is in that folder; a card picked in the reader snoozes that
message alone.

The message waits in the account's **Snoozed** folder on the server, so a
phone or another mail program sees it leave the Inbox too. The folder is
made the first time something is snoozed; on Gmail it is a label. In the
Snoozed folder each message shows when it comes back in place of its date.
A time chosen there replaces the old one, and **Unsnooze** brings the
message back now. While any account's Snoozed folder holds mail, a
**Snoozed** row in the unified section lists it all together; **Settings →
Sidebar → Unified → Snoozed** turns it off. The folders are counted each time
Hylki checks for new mail, so mail snoozed on another computer brings the row
too. A reply that arrives in the conversation brings it back
early. **Undo** (Ctrl+Z) right after a snooze puts the message back where it
was.

The times are kept on this computer, in `snoozed.toml`, and Hylki moves the
mail back itself: snoozed mail comes back while Hylki is running, or as soon
as it starts after its time. Hylki on another computer does not know the
time, and leaves the message in the Snoozed folder; **Unsnooze** there moves
it to the Inbox.

A folder called Snoozed, at the top of the account or under the Inbox, is
taken for the role. Any other is chosen in the account's **Special
Folders**, under **Snoozed**. Drafts and templates cannot be snoozed, and
neither can mail on a POP3 account, which has no folder to keep it in.

### Templates

A template is a message kept to start new ones from. It lives in the
account's Templates folder, on the server, so another client that keeps
templates there, Thunderbird among them, sees the same ones.

- **Save as Template**, in the arrow beside **Save Draft**, keeps a copy of
  the message being written in Templates and leaves the composer open. The
  copy answers nothing: it carries no reply headers, and a message started
  from it begins a conversation of its own. An account with no Templates
  folder gets one the first time.
- A template opened in the Templates folder has a banner. **Use Template**,
  or a double-click on it in the list, opens a new message with its
  recipients, subject, text and files, sent from the address it was saved
  with. The template stays as it is.
- **Edit Template** opens the template itself, where a new message opens:
  in the reading pane, or in a window of its own with **Settings →
  Composing → Compose in the main window** switched off. **Save Template**
  puts the changed one back in its place, and nothing is saved on its own
  while it is open. Sending from it leaves the template in Templates.
- **New Message from Template…**, in the arrow at the end of **New
  Message** (on its right-click menu when the sidebar is folded to icons),
  or <kbd>Ctrl+Shift+N</kbd>, lists every account's templates to start
  from.
- **Insert Template**, in the composer's formatting row, puts a template's
  text into the message being written, where the cursor is. The recipients,
  the subject and the quoted original stay, so a reply can use a standard
  answer. The template's own signature is left out.

A folder called Templates is taken for the role, at the top of the account
or directly under the Inbox. Nothing on a server marks one otherwise, so a
folder by another name, "Vorlagen" say, is chosen in the account's
**Special Folders**, under **Templates**.

### Mail merge

**Mail Merge…**, in the menu beside **Send**, sends the message being
written once to each row of a CSV file, or to each member of a contact
group. A field written as `{{Field}}` anywhere in To, Cc, Bcc, Reply-To,
the subject or the text is replaced by that row's value:

```
Dear {{First Name}},

Your order {{Order}} has shipped.
```

The first row of the file names the fields. A field is matched to it by its
letters and digits alone, in any case, so `{{first name}}` and
`{{first_name}}` find a column called "First Name", and `{{E-mail}}` one
called "Email".
The file may be separated by commas, semicolons or tabs, as spreadsheets in
different languages save it, and be in UTF-8, UTF-16 or Windows-1252. A
contact group has the fields **Name**, **First Name**, **Last Name** and
**Email**.

Fields need not be typed. The braces button at the end of the To and
Subject rows, the same button in the body's toolbar, or
<kbd>Ctrl+Shift+M</kbd> opens a list of fields at the cursor, and a click
puts one in where the cursor was: the shortcut picks To or the Subject when
the cursor is in it, the body otherwise. The list has the columns of the CSV
file chosen last, under its name, and a contact group's fields. For To it
has only the fields that hold addresses, and the field goes in as a pill
marked with the braces. Address suggestions stay closed while a field is
typed there.

A draft or [template](#templates) keeps its fields, those in To, Cc and Bcc
too, so a merge can be saved and used again. Another mail app shows a field
there as an address at `hylki.invalid`, which reaches no one. **Send**
refuses a field in To, Cc or Bcc and points to **Mail Merge…**. **Choose a CSV File…** at its end picks another
file, which the **Mail Merge…** dialog then starts from too.

With To left empty, each message goes to the column whose values are email
addresses. To name the recipient too, write To yourself, for instance
`{{First Name}} {{Last Name}} <{{Email}}>`. Whatever is in Cc and Bcc goes
on every message.

The dialog lists the file's fields and steps through a preview of each
message, filled in. A field the message names that the file or group does
not have, a misspelled one or **Company** with a contact group say, is
listed with where it is written, and Send stays off until it is taken out of
the message or **Leave these fields empty** is switched on. A row without a
valid address is left out and counted.
**Send** then sends them all, one after another, from the From address
chosen, each with its own copy in Sent. There is no Undo Send for a merge:
the preview is the time to check. A toast counts the messages as they go,
and its **Stop** sends no more of them. A message that cannot go waits in the
Outbox, with the reason, and that includes one the server refuses, a
mistyped address or a sending limit reached, which in an ordinary message
comes back in a composer. When some did not go, the last toast has **Show
Outbox**.

**Limit sending rate**, at the foot of the dialog, sends at most a set number
of messages a minute or an hour, for a provider that limits how fast mail
may go out, and says how long the merge will take at that rate. The choice
is kept for the next merge. Quitting before a merge is done puts the
messages not yet sent in the Outbox, each scheduled at the rate if one is
set, and the next launch sends them from there. An encrypted message cannot be merged, since each
recipient would need their own key.

### Addresses as pills

Each address in To, Cc and Bcc is a pill, with its name when it has one and
the address under the pointer. A space after a whole address, <kbd>Return</kbd>
or a comma makes the pill, and the comma is not kept. A space after a name
does not, so a name can still be typed to find someone in the suggestions.
Addresses pasted as a list, separated by commas, semicolons or line breaks,
become a pill each.

<kbd>Backspace</kbd> on an empty field turns the last pill back into text to
edit, until the next space, <kbd>Return</kbd> or comma. A double click does the
same for any pill, and its × removes it. A pill that is not an email address
is red.

Pills are selected as files are: a click selects one, <kbd>Ctrl</kbd>+click
adds one to the selection or takes it out, and <kbd>Shift</kbd>+click selects
the pills between. Dragging the pointer over pills from beside them, or from
the empty text after them, selects them as dragging over text does, and
<kbd>Ctrl</kbd> adds them to the selection. A selection can take pills from
To, Cc and Bcc at once.

The selection can be dragged to another place in its field, or into another
field. While it is dragged, Cc and Bcc show if they were hidden, and a line
marks where it will go; a field it was not dropped in hides again. The
right-click menu moves the selection to the end of another field, edits a
single pill, or removes the selection.

From the keyboard, <kbd>Left</kbd> at the start of a field selects the last
pill, and <kbd>Ctrl+A</kbd> on an empty field selects them all. On a selected
pill, <kbd>Left</kbd> and <kbd>Right</kbd> select the next one, with
<kbd>Shift</kbd> to extend the selection, and <kbd>Right</kbd> past the last
goes back to the text. <kbd>Delete</kbd> or <kbd>Backspace</kbd> removes the
selection, <kbd>Return</kbd> edits the pill, and <kbd>Menu</kbd> or
<kbd>Shift+F10</kbd> opens the menu. <kbd>Tab</kbd> passes over the pills to
the next field.

### The From address

The From row lists each account's address and the aliases set up for it.
Its pencil turns the row into text, where any name and address can be typed
for this one message, a throwaway address or a `+tag` one, without making
it an alias; the arrow beside it goes back to the list. The message still
goes through the account picked in the list, and with one address that row
appears under **More**. A reply to mail sent to a `+tag` address of one of
your addresses starts from that address, and a draft saved from a typed
address opens with it. Whether the server accepts mail from an address it
does not know is up to the server: many refuse it, or rewrite it.

An alias can be the account's default From address: **Default From
address** in the alias's settings. A new message from the account starts
from it, and so does a reply to mail that was not sent to one of the
account's addresses, such as a mailing list's. A reply to mail sent to an
address still answers from that address, a forward of it goes on from that
address, and **Settings → Composing → Send
new messages from** still comes first when it names an address.

Several aliases can share one address under different names, such as a
manager and a director writing from one shared mailbox, and the account's own
address can have more names the same way. Mail from a shared address goes
through the account's own SMTP server: an alias with its own server needs an
address of its own.

The account's **Server saves its own copy of sent mail** only covers mail
that goes through the account's own SMTP server. Mail sent as an alias
through its own server gets a copy in the account's Sent folder, unless
**Server saves its own copy of sent mail** is on in that alias's settings,
for a server that files sent mail in the account itself.

A JMAP account lists the identities the server keeps for it as well, so an
alias made in the webmail is in the From row without setting it up again.
The message is sent as the identity with its address, or as a catch-all
identity for its domain (`*@example.org`) when there is one. The account's
page in Settings shows them under Send-as aliases, read-only: they are
changed where the server keeps them.

### Return and Shift+Return

In the rich text editor <kbd>Return</kbd> starts a new line in the same
paragraph, and <kbd>Shift+Return</kbd> ends the paragraph with a hard
return, which leaves a space before the next one. **Settings → Composing →
Return starts a new paragraph** swaps the two. In a list <kbd>Return</kbd>
still starts the next item, and pressed twice in a quote it still leaves the
quote. The setting applies when a composer opens. Markdown, HTML and plain
text are written as source, where <kbd>Return</kbd> is always a new line.

### Links

In the rich text editor a web address that starts with `http://`,
`https://` or `www.` becomes a link once it is typed: at the next space or
<kbd>Return</kbd>, when the cursor leaves it, or when the message is sent.
Editing the address changes where the link goes. <kbd>Ctrl</kbd> and a click
opens a link; a plain click puts the cursor in it.

<kbd>Ctrl+Z</kbd> right after the link appears takes it off and keeps the
address. So does **Remove Link** in the right-click menu, at any time and
for any link. An address whose link was taken off stays text while the
message is open. The menu also has **Open Link** and **Copy Link Address**.

### Pasting

**Settings → Composing → Paste as plain text**, on by default, makes
<kbd>Ctrl+V</kbd> paste the clipboard's text without its formatting. Cells
copied from a spreadsheet, such as LibreOffice Calc, are the exception: they
arrive as their table, with the fonts, colors, borders and column widths the
spreadsheet gave them, as other mail clients show them. A single cell
arrives as its value. With the setting off, <kbd>Ctrl+V</kbd> keeps the
formatting of whatever is pasted. Right-clicking the text offers **Paste
with Formatting** and **Paste as Plain Text** either way, and
<kbd>Ctrl+Shift+V</kbd> pastes the text alone, so cells arrive as text
separated by tabs.

### The formatting toolbar

The rich text editor's toolbar has bold, italic, underline, strikethrough,
bulleted and numbered lists, quote, link and Clear formatting, all of which
survive a switch to Markdown. The chevron after them shows or hides the
rest of what a mail can carry:

- **Paragraph style:** Normal, Heading 1 to 3 and Preformatted. The menu's
  label names the style the cursor is in.
- **Font:** Sans Serif, Serif or Monospace, which leave the recipient's
  client to pick its own font of each kind; the fonts most mail programs
  offer, such as Arial, Georgia, Verdana and Courier New, each with a
  fallback; or **Other Font…** for any font installed here, followed by its
  generic kind in case the recipient lacks it. Each font in the menu is shown
  in its own face. The last five fonts picked
  with **Other Font…** are listed at the foot of the menu. With nothing
  selected, the font applies to what is typed next.
- **Font size:** points from 8 to 36, or Default. With nothing selected, the
  size applies to what is typed next.
- **Text color and Highlight:** the GNOME palette and **Custom…** for any
  other color, plus Automatic and No highlight to take the color off again.
  Each button shows the color it last applied.
- **Decrease and Increase indent.** In a list, Increase indent nests the item
  under the one above it.
- **Insert emoji** (also <kbd>Ctrl+.</kbd>) and **Insert picture**, which puts
  pictures in the message at the cursor, as dropping or pasting them does.
  Every emoji chooser in Hylki, here and in any text field, has **Color /
  One Color** beside its search field: One Color puts the emoji in as an
  outline (followed by U+FE0E, the request for text presentation, which
  the recipient's mail program honours if it has a one-color emoji font).
  The last choice is remembered.

Colors, fonts and sizes go out as inline styles, which every mail client keeps.
Markdown has no words for them, so switching such a message to Markdown or
plain text leaves them out. **Settings → Composing → Formatting toolbar**
says whether a new message starts with these tools shown (Always expanded)
or hidden behind the chevron (Always collapsed, the default); the chevron
changes it for the message at hand. **Settings → Composing → Font** and
**Font size** set the font and size a rich-text message starts in, and they
are sent with it, so the recipient sees them too. They cover what you
write: the signature and the message quoted in a reply or forward keep their
own look, and text given its own font or size in the message keeps it. **Other Font…** in the Font list picks any
installed font. Default, for both, leaves the recipient's own font and size
in charge. **Settings → Composing → Default zoom** is the size the
composer shows a new message at, on screen only: Same as reading pane zoom, the
default, follows **Settings → Reading → Default zoom**. **Settings →
Composing → Composer appearance** draws the text of a new message light,
dark or as the system is, on screen only; the Light / Dark Mode switch in
the toolbar starts from it. When the composer is narrow, the
toolbar wraps onto a second row, the chevron staying beside the tools it
shows wherever the row has room for it.

### Spell checking

**Settings → Composing → Check spelling as you type** underlines misspelled
words in the subject and the message body. Right-clicking a word in the body
offers corrections.

**Settings → Composing → Languages** has a switch for the system language
and one for each dictionary the app can see, and any number of them can be
on. A word is underlined only when none of the chosen dictionaries knows it,
so a message can mix languages. Switching a dictionary on switches the
system language off, and switching the last one off switches it back on.
The system language is the session's own, or the nearest dictionary to it.

The **Spelling Language** submenu at the bottom of the body's right-click
menu has the same choices, ticked as they stand. A choice made there is
saved as the setting and applies to every open composer at once.

A word added under **Added words** goes into the first chosen language's
word list. The subject accepts it at once, and the message body after a
restart.

### Grammar checking

**Settings → Composing → Check grammar and style** marks what the checker
finds in what you write: a mistake with a wavy blue line, a matter of style
with a dotted one. Right-clicking a mark shows what is wrong at the top of
the menu, with the suggestions to put in its place and **Ignore**, which
leaves that problem alone in every composer until the app is closed. A
suggestion goes in as one edit, so Ctrl+Z takes it back.

The text is checked about a second after typing stops. The quoted message
and the signature are left out. It works in rich text and plain text; a
message written in Markdown or HTML is not checked.

**Checker** is what reads it. No checker ships with the app: the first two
are downloaded with the **Download** button under it, once, and run on this
computer, so nothing you write leaves it.

| Checker | Languages | Download | Notes |
| --- | --- | --- | --- |
| Harper | English | 14 MB | Fast and light. The one offered when every spelling language is English. |
| LanguageTool | Over 30 | 305 MB | LanguageTool and the Java runtime it needs. It starts when a composer opens, takes a few seconds to, uses about 1 GB of memory while it runs, and stops after 15 minutes without a check. |
| LanguageTool server | Over 30 | None | A server at an address, below. What you write is sent to it as you type. |

The downloads come from their publishers ([Harper](https://writewithharper.com)
from its GitHub releases, [LanguageTool](https://languagetool.org) from
languagetool.org, the [Eclipse Temurin](https://adoptium.net) Java runtime
from Adoptium's GitHub releases), and each is checked against the size and
SHA-256 the app expects before it is unpacked. They are kept in
`~/.local/share/hylki/grammar/`; **Remove** deletes them again.

**LanguageTool server** takes the server's address:

| Server | Address | Notes |
| --- | --- | --- |
| Your own | `http://localhost:8081`, or wherever it runs | Nothing leaves the computer or the network it runs on. |
| LanguageTool's free service | `https://api.languagetool.org` | No account. About 20 checks a minute, and 20,000 characters each. |
| LanguageTool Premium | `https://api.languagetoolplus.com` | Fill in **Username** with the account's email address, and **API key** with the key from the account page. |

A server of your own can be the LanguageTool server from
[languagetool.org](https://languagetool.org/dev), or a container image of
it, for example:

```sh
podman run -d --name languagetool -p 127.0.0.1:8081:8010 docker.io/erikvl87/languagetool
```

**Check the settings** sends a test sentence and names the server that
answered. When checking fails while you write, right-clicking the body says
why.

Each paragraph is checked in its own language, one of those chosen for
spelling in **Settings → Composing → Languages**, recognised on this
computer, so a message in French and English is checked as both. A
paragraph too short to tell goes with the one before it. Harper leaves the
paragraphs that are not in English alone. Misspelled words are left to the
spell checker while it is on, so they are not marked twice.

The settings are in `grammar.toml`; the API key is in the keyring.

### Writing in Markdown or HTML

A message can be written in any of four formats, chosen in **Settings →
Composing → Start new messages in** for new messages and switched for any single
message with the format button at the right-hand end of the composer's
formatting row, which wears the icon of the format it is set to and lists
the others, the current one in your accent colour:

- **Rich text:** the WYSIWYG editor with its formatting toolbar. The default.
  It is sent as HTML with a plain-text alternative, not as RTF.
- **Markdown:** you write Markdown, the recipient gets formatted mail.
- **HTML source:** you write the message's HTML by hand.
- **Plain text:** no formatting at all, sent as `text/plain` only.

Markdown and HTML source are written as *source*: a monospace field, the formatting
buttons gone from the row above it (they would go nowhere), and a **Preview**
toggle beside the format chooser that swaps the source for the message as it
will be sent. Nothing
is sent as source. Markdown is rendered to HTML when the message goes out,
and the Markdown you wrote travels as the plain-text alternative, so a
recipient whose client shows plain text gets something that still reads as
itself. Hand-written HTML gets a readable plain-text alternative made for it
the same way.

Switching format converts what is already in the message, so you can start a
reply in rich text and finish it in Markdown; the quoted original comes
across as `>` lines. Switching from rich text to plain text asks first when
the message holds formatting, pictures or links, which plain text removes
and switching back does not restore. **Settings → Composing → Ask before
switching to plain text** turns the question off.

**Settings → Composing → Reply in the original's format**, off by default,
answers mail in kind. A reply, a reply to all or a forward of a message
that came as plain text only, the way mailing lists and many of the people on
them send it, opens in plain text, the original quoted as `>` lines that keep
its indents. A message with formatting of its own opens in rich text when
**Start new messages in** is set to plain text, so the quote keeps its look;
with Markdown or HTML source chosen it opens in that, as both send formatted
mail. Drafts, templates and **Edit as New** open as they always have, and the
format button still switches any one message.

**The Markdown Hylki understands** is the dialect documented at
[markdownguide.org](https://www.markdownguide.org/): all of the basic
syntax, and all of the extended syntax:

| | |
| --- | --- |
| Basic | headings (both styles), bold, italic, blockquotes, ordered and unordered lists, code, horizontal rules, links (inline, reference and autolinks), images, hard line breaks, backslash escapes |
| Extended | tables with alignment, fenced code blocks with a language, footnotes, heading IDs (`{#id}`), definition lists, `~~strikethrough~~`, task lists, `:emoji:` shortcodes, `==highlighting==`, `~subscript~` and `^superscript^`, and bare URLs and email addresses turned into links |

Two notes on what that means in mail. The HTML Hylki writes carries its
styling as `style` attributes on the tags themselves, because a `<style>`
block is the first thing most webmail clients throw away, so tables really
do arrive with their borders. And anything you send, in Markdown or in HTML,
passes through a sanitizer on the way out: scripts, event handlers and style
sheets are removed, while tables, inline styles, images and everything
Markdown produces are kept. That is not a defence against you; it is a
defence for you, since a `<script>` in a message is at best stripped by the
recipient's client and at worst the reason the message lands in their spam
folder.

A draft saved from a Markdown or HTML message is stored as ordinary mail (a
formatted part and a plain-text one), so re-opening it puts you in your
default format. Switching that draft back to Markdown converts it, which for
a message that started life as Markdown lands very close to what you wrote.

### AI agents

An AI agent, such as Claude Code or Codex, can work with your mail through
the [Model Context Protocol](https://modelcontextprotocol.io) while Hylki runs.
It is off until you turn it on in **Settings → MCP**, and then nothing
is shared until you share it.

**Connecting.** Copy **Command for the agent** from that page and add it to
the agent as a local (stdio) MCP server. In Claude Code:

```sh
claude mcp add hylki -- hylki --mcp
```

The command is written for the way your copy of Hylki is installed, so use the
one on the page for a Flatpak or an AppImage. It connects to the running app
through a socket only your user can open. With Hylki closed or the switch off,
the agent is told so.

**What can be shared.** Each account has its own switch, off to start with. Once
on, it has these, each on its own:

| Switch | What it allows | At first |
| --- | --- | --- |
| See message lists | Senders, subjects, dates, previews and folders | On |
| Read message text | The text of a message, and searching it | On |
| Search on the mail server | Finds mail not downloaded yet, and needs **Read message text** | On |
| Read attachments | The files on a message; a PDF as its text, and pages without text as pictures. Also saving copies of them | Off |
| Prepare messages | New messages, replies and forwards, opened for you to check | On |
| Mark as read or unread | | Off |
| Add and remove stars | | Off |
| Add and remove tags | Only tags you already have | Off |
| Move and archive | Within the account, and to another account that has this on too | Off |
| Move to Trash | Mail already in Trash stays there | Off |
| See open conversation | The conversation you have open, in the main window or a message window | Off |
| Read and edit open drafts | Messages agents prepared that are still open | Off |
| Include drafts you started | The same for messages you are writing, unsaved text included | Off |

**Full access**, above these, turns on all of them for that account, in every
folder but Junk and Trash, folders you kept back included. Junk and Trash keep their own
switches under **Folders**, and turning them on there works with Full access too.
It can still move mail to Trash without seeing into it. It changes neither the
last three switches in the table, which are about what you are doing right now, nor
the contacts switches, nor what no setting allows, and your own choices come back
when you turn it off.

**Saving attachments.** An agent with **Read attachments** can have a file saved
as it was sent, to file an invoice say. Hylki writes it to a folder of its own,
`~/.cache/hylki/agent-files` (in the Flatpak,
`~/.var/app/co.hyprlab.Hylki/cache/hylki/agent-files`), and the agent moves it on
from there with whatever access to your files it has itself. Hylki never writes
where an agent says to. Copies left there are deleted a day later, or when Hylki next
runs.

**Moving to another account.** An agent can move mail from one account to
another when **Move and archive** is on in both. It works as
[Move To](#moving-mail-to-another-account) does: the message is copied, then the
original goes to its own account's Trash, and Undo brings it back. Hylki refuses
where the original would be erased instead, because it is in Trash already or its
account has no Trash folder. Microsoft 365 and POP3 accounts can be moved from but
not into.

**Suggested changes.** An agent allowed to edit a draft suggests a change, and
nothing changes until you press **Accept**. New and removed words show over the
text, and a bar above lists the recipients it adds or takes out, with Bcc and
addresses outside your own domains marked. Your signature and any quoted message
stay as they are. While a suggestion waits, the text is locked and Send asks you to
answer it first. Accepting puts plain text in place of what you wrote, and the bar
says so when that would remove formatting, links or pictures; Undo brings them back.
An agent can suggest a change to one draft once every ten seconds. A draft that is
encrypted, or that replies to or forwards encrypted mail, shows an agent only that it
is there, and takes no suggestions.

**Restore Defaults**, at the end of an account's list, puts its switches and
folders back to the table above and turns Full access off. The account stays shared.

Everything but starting a new message and working on an open draft needs **See
message lists**, since that is how a message is named. **Folders** on the same row keeps single folders back.
Junk and Trash are kept back until you allow them, as mail in them is the most
likely to carry instructions aimed at an agent.

An agent has two searches. One looks in what Hylki has downloaded, at once.
The other sends the search words to the account's mail server, which can take up
to a minute, and saves the headers of what it finds in Hylki's list. Neither
reads folders that are kept back. On This Computer and POP3 have no server to
ask.

**Contacts** has two switches of its own, off to start with: **Address books and
directories**, and **People in your mail**. The second draws on every account,
shared or not, because the addresses in your mail are kept together.

**What no setting allows.**

- Sending. A message an agent prepares opens in a composer, with a banner
  naming every recipient and setting apart Bcc and addresses outside your own
  domains. You check it and send it. While you are at work in Hylki it waits,
  with a toast and a notification, until you ask for it or leave the app. It
  saves to your Drafts folder meanwhile, as any composer does after 30 seconds.
- Erasing mail for good.
- Encrypted mail. An agent sees that a message is encrypted and who it is
  from, not its text or its files, and it cannot reply to it or forward it, even
  after you have opened it. Hylki never asks GnuPG on an agent's behalf.
- Reading or attaching files from your disk.

**Keeping an eye on it.** **Recent activity** lists what agents did, refused
calls included, with the program's name as it gives it. The list stays in memory
and is gone when Hylki quits. What an agent changes is in **Undo**, as if you
had done it. A switch you turn off holds from the agent's next call.

**Limits to keep in mind.** Mail is written by whoever sent it, and an agent
can be misled by what it reads. Hylki removes text a message hides with inline
styles before an agent sees it and tells the agent to treat mail as data,
but this does not catch everything, such as text colored like its background.
What you allow an agent to read can reach anything else that agent is
allowed to do, which Hylki has no say over. Any program running as your user can
use the connection while it is on: the name in Recent activity is its own word.

### OpenPGP (encrypted and signed mail)

Hylki can read OpenPGP-encrypted mail, check signatures, and sign and encrypt
what you send. It does this through **GnuPG** (`gpg`), the same program the
terminal command and other mail clients use, so your keys live in one place
(`~/.gnupg`) and every program on the computer sees the same keyring. Nothing
here needs a terminal.

**What you need**

- The Flatpak build carries GnuPG and is set up already. A source or RPM
  install needs the `gnupg2` package (on Fedora it is installed by default).
- The Flatpak uses the computer's gpg-agent when one is running. When none
  is, it starts its own, which is stopped again when Hylki quits. While it
  runs, gpg in a terminal uses it too. To have the computer's own agent there
  at all times, run `systemctl --user enable --now gpg-agent.socket` once.
- gpg-agent asks for a key's passphrase with its own prompt. Where it has none
  that works, as in the Flatpak on a desktop other than GNOME, Hylki asks in a
  window of its own, for OpenPGP keys and S/MIME certificates alike, and hands
  the passphrase to gpg-agent. That window names the key and can remember the
  passphrase in the keyring; whoever can unlock the keyring can then use the
  key. *Settings → Encryption* has **Forget Passphrase** beside such a key.
- A Flatpak that mounts `~/.gnupg` read-only, such as FlatPark's repackage
  of Hylki, cannot start that agent or import a key. Settings → Encryption,
  the message's OpenPGP details and a failed import then give the command
  that allows it,
  `flatpak override --user --filesystem=~/.gnupg co.hyprlab.Hylki`; restart
  Hylki after running it.
- Hylki never stores a decrypted message on disk: an encrypted message is
  decrypted for the reading pane each time you open it, and its body and
  attachments are kept out of the cache.

**1. Make a key for your address**

Open *Settings → Encryption*. The OpenPGP row says whether GnuPG was found. Under
*Your keys*, click **Generate…**, pick the address the key is for, choose how
long it lasts, and enter a passphrase twice. Hylki hands the passphrase to gpg
over a pipe and does not keep it; from then on gpg asks for it when the key is
used, and remembers it for a while (ten minutes by default, the normal
gpg-agent behaviour). The key is a signing key with an encryption subkey, so it
does both jobs.

If you already have a key, click **Import…** instead and pick the key file.

**2. Give people your public key**

Click the export button on your key's row and save the `.asc` file, then send
it to the people who should write to you encrypted, or upload it wherever your
provider publishes keys. The file holds only the public half; the secret half
never leaves your keyring.

**3. Get other people's keys**

Hylki needs a person's public key to encrypt to them and to check their
signature. There are four ways to get one, none of which need a terminal:

- A signed message from someone whose key you don't have shows an amber shield
  beside their name. Click it and choose **Fetch Sender's Key**. Hylki
  looks in the message itself first (many clients attach the key in an
  Autocrypt header), then asks the sender's provider (WKD), then the keyserver
  gpg is set up with. When none of them has the key, Hylki asks the provider
  again itself and then keys.openpgp.org, whichever keyserver gpg uses.
  A key from the message's Autocrypt header is taken only when the header
  names the sender's own address and the message shows as from a
  [verified sender](#sender-authentication). It goes into Hylki's own keyring
  of found keys, never yours (see below).
- A message with a key file attached shows an **Import OpenPGP key** button on
  that attachment.
- Under *Settings → Encryption → Other people's keys*, **Fetch by address…**
  looks a key up by email address the same way, and **Import…** reads a key
  file.
- A key someone sends you by any other route can be imported the same way.

Every key in the list shows its whole fingerprint, with the first and the last
group of four in bold, the parts people usually read out first.

Clicking a key, yours or someone else's, shows its details, as
`sq inspect --cert` prints them: the fingerprint, with a button that copies
it, the OpenPGP version (v4 or v6), how far the key is trusted and whether
GnuPG or Sequoia keeps it; each user ID and how far it is trusted; and every
key inside it, the primary key and each subkey, with its algorithm, what it
does (certifies, signs, encrypts, authenticates), when it was made and when
it expires, its fingerprint, and for your own keys whether its secret half is
at hand. Expired, revoked and invalid parts are dimmed.

Other people's keys are listed by name. The search field above the list finds
a key by name, address, key ID or fingerprint, and the menu beside it shows only the trusted keys, the ones not trusted yet, or
the expired and revoked ones. These keys are left out of the Settings search.

**4. Trust a key**

An imported key checks signatures, but until you have vouched for it the
shield stays amber and says the key is not trusted yet. Compare the key's
fingerprint with the one its owner gives you in person, on their website or
over another channel, then click **Trust…** on the key's row (or **Trust this
key…** in the shield's popover). The dialog shows the fingerprint, and a field
under it takes the one the owner gave you: paste it there and the dialog says
whether the two match, ignoring spaces, colons and case. While they differ,
**Trust** is unavailable. Hylki signs the key locally with your own,
which is what turns the shield green. Trusting a key you have not checked
lets an impostor's signature pass as theirs, so do check. The shield's popover
also shows the whole fingerprint of the key that signed a message.

Trust covers the addresses the key has when you give it. If a trusted key later
gains an address, its row offers **Trust…** again and the dialog names the new
address, and mail signed from that address stays amber until then.

**5. Send signed or encrypted mail**

The composer has two buttons beside Send: **Sign** and **Encrypt**. Sign adds
a signature others can check with your public key. Encrypt scrambles the
message to every recipient's key and your own, and turns Sign on too. If a
recipient has no key in your keyring, or your address has no key of its own,
Hylki says so before anything is sent. Replying to an encrypted message starts
with Encrypt on.

When a recipient's key is one you have not trusted yet (step 4), **Send**
names them and asks first: anyone can publish a key with any address on it.
**Send Anyway** encrypts to the key as it is and does not ask about that key
again; it asks again if the address gets a different key. Those keys are listed
under *Settings → Encryption → Unchecked keys you encrypt to*, where **Ask Again**
takes the answer back. Removing a key does the same. With several keys for one
address, the one you trusted is used.

Bcc recipients are encrypted to without their key IDs in the message, so the
To and Cc recipients cannot tell whose keys were Bcc'd. They can still see
that some were. gpg tries each secret key a recipient has on a hidden key ID, so
someone with several passphrase-protected keys may be asked for more than one.

An encrypted message carries its subject inside, where only the recipients
can read it, and "..." as the subject anyone else sees, as Thunderbird does.
Hylki and other mail programs that read subjects from there show the real one
once the message is decrypted. For recipients whose mail program shows only
"...", turn off **Hide the subject of encrypted mail** under the account's
*OpenPGP* group; that account's encrypted mail then goes with its subject
readable outside. Stored on the account as `plain_subject = true` in
`accounts.toml`. The message list shows "..." for encrypted
mail, because nothing decrypted is kept between visits; the reader, a message
window and a printout show the subject inside.

Each account uses the key whose address matches. To use another key for an
account, open the account in *Settings → Accounts* and choose it under
*OpenPGP*. *Settings → Encryption → Accounts* lists every account; clicking
one opens its editor at its *OpenPGP* and *S/MIME* groups.

To sign everything an account sends, turn on **Sign messages by default**
under the same *OpenPGP* group. New messages, replies and forwards from that
account then open with Sign on, and a reopened draft does too. Changing From
in the composer moves Sign to the new account's setting until you press Sign
yourself; after that the composer leaves it as you set it. Stored on the
account as `sign_by_default = true` in `accounts.toml`. When the address has
more than one key, the one signed with is the account's *Key*.

To encrypt whenever you can, turn on **Encrypt when every recipient has a
key** in the same group. Once every recipient has a key, in your keyring or
found through Autocrypt, WKD or keys.openpgp.org, the composer turns Encrypt
on, and Sign with it; adding a recipient without one turns Encrypt off
again, and Sign too if it came on with it.
A key passed on in someone else's mail, one
[not confirmed](#keys-learned-before-hylki-230), or one their recent mail no
longer carries does not count. Pressing Encrypt yourself ends this for the
message. Stored as `encrypt_with_keys = true`.

**Autocrypt, found keys and encrypted drafts**

Turn on **Send your key with your mail** under an account's *OpenPGP* group
and every message from it carries your public key in an `Autocrypt:` header
(Autocrypt Level 1). Hylki then also keeps the keys other people send that
way, and the keys passed on inside encrypted mail to several people
(Autocrypt gossip). A key in the header is taken only for the address the mail
is from. Both kinds are taken only from mail that passed the
[sender checks](#sender-authentication), as reported by a server Hylki knows
to check that account's mail. In an account you have just added, that server
is not known yet, so keys wait until it is. If your provider does not report
its checks, no keys are learned from that account's mail, and none ever are
from a message opened from a file.
**Encrypt by default** under it says you prefer encrypted mail:
when everyone you write to says the same, the composer turns Encrypt on by
itself. Stored as `autocrypt = true` and `autocrypt_mutual = true`.

Keys found this way, and keys found by looking a recipient up, go into a
keyring of Hylki's own (`discovered-keys` in Hylki's data folder), never
your GnuPG keyring: nobody vouched for them, and gpg would otherwise use them
for everything else too. Which key belongs to whom is kept in the cache.

Keys learned from mail before Hylki 2.3.0 are marked as not confirmed;
[here is why](#keys-learned-before-hylki-230).

Sending encrypted to a key the recipient sent with their mail, or one their
domain or keys.openpgp.org publishes, does not ask first. A key passed on by
someone else asks, and so does one not confirmed or a key in your keyring that
nobody vouched for. **Send Anyway** stops asking about it.

While you address a message, each recipient's pill shows a lock: green for a
key in your keyring, blue for one Hylki found (Autocrypt or WKD), amber for
one passed on by someone else, not confirmed or maybe out of date, and dim (red while
Encrypt is on) for none. Hovering says where the key came from. The pills
only show locks when your From address has a key of its own.

*Settings → Encryption → Finding keys* has two switches, both off to start
with. **Look up recipients' keys** asks each recipient's own domain (WKD) a
moment after you add them, which tells that domain that you are writing to
the address. **Also ask a keyserver** asks keys.openpgp.org for addresses WKD
has nothing for, which tells it who you write to.

A draft of a message set to be encrypted is saved encrypted to your key alone,
with its subject, recipients and Bcc inside, so neither the server nor the
cache holds its text. Opening it again asks for your passphrase if the agent
needs it, and the message opens with Encrypt on. This works for IMAP, JMAP and
Microsoft 365 accounts. Without a key of your own for the From address, the
draft is saved readable, as it was before.

**OpenPGP v6 keys**

GnuPG does not read keys made to the current OpenPGP standard (RFC 9580, "v6
keys"), which Sequoia-based programs such as `sq` and some mail clients make.
Hylki reads them itself, with the Sequoia library, and leaves every other key
to GnuPG:

- A v6 key you import, fetch or receive by Autocrypt goes into the shared
  certificate store that `sq` and `gpg-sq` use (`~/.local/share/pgp.cert.d`,
  or `$PGP_CERT_D`), not into `~/.gnupg`. Keys Hylki finds by itself go into a
  store beside its own keyring of found keys. The keys are listed under
  *Settings → Encryption* with the others.
- Signatures made with a v6 key are checked, in signed mail, in clear-signed
  text and inside encrypted mail.
- Mail to someone with a v6 key is signed by gpg as usual and encrypted by
  Hylki, to their key and yours, so your Sent copy still opens with GnuPG.
- **Trust…** on a v6 key records the check in Hylki's data folder
  (`checked-keys.toml`), since gpg cannot sign a key it cannot read. As with
  other keys, the check covers the addresses the key has at the time.

Keys that are only in Sequoia's stores are used from there as well, whatever
their version. `sq` makes v4 keys unless it is given `--profile rfc9580`, and
neither a key it makes nor a certificate `sq cert import` adds reaches GnuPG.
Hylki lists them under *Settings → Encryption* and treats them as it treats v6
keys: their signatures are checked, mail to them is encrypted by Hylki, and
**Trust…** records the check in `checked-keys.toml`. A key GnuPG has too is
left to GnuPG and listed once. The keys `sq` keeps in the store for its own
records, its trust root and the authorities it makes for where a key came
from, are not listed.

A key in the store that `sq` authenticates is trusted in Hylki as well, for
the addresses `sq` authenticates: one you linked with `sq pki link add`, or
one vouched for (`sq pki vouch add`) by a key you linked as an authority, as
your own keys are after `sq key generate --own-key`. Hylki reads this the way
`sq pki authenticate` does, so retracting a link in `sq` takes the trust away
here too. A check made with **Trust…** in Hylki stays whatever `sq` says, and
`sq` does not see it.

Your own keys of either kind are used from Sequoia's key store, the soft keys
that `sq key import` and `sq key generate` keep in
`~/.local/share/sequoia/keystore/softkeys` (or under `$SEQUOIA_HOME`):

- They are listed under *Settings → Encryption* with your GnuPG keys, marked
  "in Sequoia's key store", and can be chosen for an account like any other.
- They sign what you send and open mail encrypted to them. Hylki asks the key
  store to do it and keeps no copy of the secret key.
- A key with a password asks for it through gpg-agent, in the same pinentry
  dialog as your GnuPG keys, and the agent remembers it for as long as it
  remembers theirs. Where that dialog does not work, these keys need the
  computer's own agent, as above.
- Importing a v6 secret key in Hylki puts its secret half in the key store,
  where `sq` finds it too. Deleting the key under *Settings → Encryption* takes
  it out of the key store.

Hylki does not create v6 keys: make one with
`sq key generate --own-key --profile rfc9580`. GnuPG and the programs that use
it still do not see v6 keys, nor the keys that are only in Sequoia's stores.

When an address has more than one key of yours, for instance a GnuPG key and
a v6 key, turning on **Sign** or **Encrypt** in the composer lists them under
the button, as *OpenPGP Key*: each key's first user ID, with its whole
fingerprint under it, and on hover its version and algorithms ("OpenPGP v6 ·
Ed25519, X25519"), whether Sequoia's key store keeps it, and its other user
IDs. The one marked is the account's choice; picking
another signs this message with it and encrypts its Sent copy to it. To
change the key while Sign or Encrypt is on, right-click either button, or
hold it on a touchscreen. The button's tooltip names the key in use.

**Reading the result**

Beside a sender's name, a lock means the message was encrypted and a shield
means it was signed. Green: everything checks out against a trusted key.
Amber: a doubt, such as an unknown or untrusted key, or an expired one. Red:
a failure, such as a signature that does not match or a message that could not
be decrypted. Click the icon for the details.

A signature only shows who owns the key, so it stays amber when none of the
key's addresses is the message's From address, however much the key is
trusted: it reads **Signed by another address**, and the details say which
address the key lacks.

To have the result in words as well, switch on *Settings → Reading → Name the
OpenPGP result*. The icons then sit in a label that reads **Signed**,
**Encrypted**, **Encrypted and signed**, or what is wrong, such as **Bad
signature** or **Signed, unknown key**.

**If something goes wrong**

- *GnuPG was not found*: install the `gnupg2` package.
- *No passphrase prompt appears when you expect one*: gpg-agent remembers a
  passphrase for a while after you type it. `gpg-connect-agent reloadagent /bye`
  clears it, or shorten `default-cache-ttl` in `~/.gnupg/gpg-agent.conf`.
- *gpg-agent could not ask for the passphrase*: its own prompt does not work
  and `no-allow-loopback-pinentry` in `~/.gnupg/gpg-agent.conf` keeps Hylki
  from asking instead. Remove that line, then run
  `gpg-connect-agent reloadagent /bye`.
- *The passphrase prompt was cancelled*: cancelling the prompt answers for
  the whole conversation, so the other messages in it are not asked for
  again. Open the conversation again to be asked once more. Cancelled while
  sending, the message is not sent and goes back to its composer, and a mail
  merge stops. Hylki does not quit while a message waits for this passphrase.
- *Could not be decrypted*: the message was encrypted to a key you do not
  have. Ask the sender to use the public key you exported in step 2.
- *Nothing to encrypt with for an address*: that person's key is missing;
  see step 3.

#### Keys learned before Hylki 2.3.0

Hylki 1.49.0 to 2.2.0 could learn a key from forged mail. A mail server
reports its sender checks in a header, and Hylki took a key when that header
said the sender passed. A forger can write the same header. Most providers put
their own above it, but some add none, and Hylki then believed the forger's.
Mail pretending to be from someone you know could put the forger's key in
place of theirs. If you encrypted to that person afterwards, the forger's key
could open the message and theirs could not.

Hylki did not record which server had vouched for each key, so it cannot tell
a planted one from a real one. Since 2.3.0 every key it had learned from an
Autocrypt header, or with **Fetch Sender's Key** from the message itself, is
kept but marked as not confirmed:

- Its lock is amber, and hovering says that it is not yet confirmed.
- It does not turn Encrypt on by itself, except when you answer an encrypted
  message.
- Hylki asks before encrypting to it. **Send Anyway** is remembered for that
  key.
- A key that the recipient's domain or keys.openpgp.org published is used
  instead when Hylki has found one.

A key is confirmed when mail from that person arrives with a key and passes
the checks described above. If your provider does not report its checks, that
does not happen, and the key stays as it is. To settle it yourself, compare
fingerprints with that person by phone or in person, or get their key with
**Fetch by address…** under *Settings → Encryption → Other people's keys*.

Your own GnuPG keyring and the keys Hylki looked up are not affected. Keys
passed on by someone else always asked first, and still do.

If someone told you they could not open an encrypted message from you, and
your provider does not report sender checks, a planted key is one possible
reason. Compare fingerprints with them before sending anything sensitive
again. To see whether your provider reports checks, click the badge beside the
sender's name on a few messages and look for **Checked by** with your
provider's server.

### S/MIME

Hylki reads encrypted and signed S/MIME mail, and signs and encrypts the mail
you send with an S/MIME certificate, the kind a certificate authority
issues for an email address. It works through **gpgsm**, GnuPG's S/MIME
program, so the certificate lives beside your OpenPGP keys and gpg-agent asks
for its passphrase.

The Flatpak brings gpgsm along. Elsewhere it is a package of its own:
`gnupg2-smime` on Fedora, `gpgsm` on Debian and Ubuntu.

#### Reading

**Encrypted mail** is decrypted when you open it, with the certificate you
imported (step 1 below). Nothing decrypted is written to disk, and the list
shows a lock in place of a preview. Remote content in it is never loaded
unless the message was also signed: most S/MIME encryption does not notice
when a message is altered on its way, and a picture added to it could carry
its text to somebody else.

An answer to an encrypted message starts out encrypted too. A forward does not,
and the composer says so above the message.

**Signed mail** needs no certificate of your own. The label beside the sender
says what became of the signature, and clicking it gives the details:

- *Signed*: the message is as it was sent, and the certificate is the
  sender's and trusted.
- *Signed, certificate not trusted*: nobody on this computer vouches for the
  authority that issued the certificate.
- *Signed, certificate expired* or *revoked*. Mail kept for longer than its
  certificate was valid shows as expired; the details give the date it was
  signed.
- *Signed by another address*: the certificate is not for the address the
  message is from.
- *Bad signature*: the message is not what was signed.

Hylki trusts the certificate authorities your system trusts for email, and
those in gpgsm's `~/.gnupg/trustlist.txt`. A line there that starts with `!`
marks an authority as not trusted, also when the system trusts it. Debian and
Ubuntu keep one list of authorities for websites and email alike, so there it
is that one.

Whether a certificate has been revoked is looked up when a message signed by
it is on screen, from the address its authority gives, and only for a
certificate that is trusted. When that cannot be done, the signature stays
valid and the details say so.

The certificates in signed mail are kept in a keybox of Hylki's own, not in
yours.

#### Signing

**1. Put your certificate in gpgsm**

Export the certificate with its private key as a `.p12` file (from
Thunderbird: *Settings → Privacy & Security → Manage Certificates → Your
Certificates → Backup*), then import it:

```sh
gpgsm --import certificate.p12
```

If gpgsm answers *error parsing or decrypting the PKCS#12 file*, as gpgsm 2.4
does with a file Thunderbird or Firefox wrote, repack it with OpenSSL first and
import `repacked.p12`:

```sh
openssl pkcs12 -in certificate.p12 -nodes |
  openssl pkcs12 -export -keypbe AES-256-CBC -certpbe AES-256-CBC -macalg sha256 -out repacked.p12
```

gpgsm signs only with a certificate whose chain ends at a root it trusts. If
sending says the certificate *is not trusted*, `gpgsm --list-chain
your@address` names the root; check its fingerprint against your system's
certificate store and add it to `~/.gnupg/trustlist.txt` as `FINGERPRINT S`.

*Settings → Encryption → S/MIME* says whether gpgsm was found and lists the
certificates it has a private key for, with the name and address on each,
who issued it, its fingerprint and when it expires. Certificates are imported
and removed with gpgsm itself.

**2. Turn it on for the account**

In *Settings → Accounts*, open the account and turn on *S/MIME → Sign messages
by default*, or set `smime_sign = true` on the account in `accounts.toml`.

**3. Sending**

The menu beside *Send* then has *Sign with S/MIME*, ticked. Untick it to send
one message unsigned. The message is signed with the certificate for its From
address:

- An alias needs a certificate that names it. Without one, sending stops and
  says so, rather than signing with the account's certificate, which
  Outlook and Thunderbird flag as signed by someone other than the sender.
  Untick *Sign with S/MIME* to send it unsigned.
- With OpenPGP *Sign* or *Encrypt* on, the message goes out with OpenPGP
  only, and *Sign with S/MIME* is greyed out.
- Drafts are not signed, and neither is mail Hylki sends by itself: a
  filter's forward, a read receipt, an answer to an invitation.

Before it signs, gpgsm checks the certificate authority's revocation list.
When the list cannot be fetched or checked (offline, the authority's server is
down, or the certificate that signed the list is missing), the message is signed without that check, as Thunderbird does. A certificate
the list says is revoked is refused.

#### Encrypting

Tick *Encrypt with S/MIME* in the menu beside *Send*. It is there when gpgsm has
a certificate of your own for the address you write from (step 1 above), as
your copy in Sent is encrypted to it. A blue lock in the header then shows that
the message goes out encrypted. It is signed as well, unless you untick *Sign
with S/MIME*.

You need a certificate for everyone the message goes to. **It comes with any
signed message from them**, once you have opened it, or you can import one with
`gpgsm --import`. The lock on each recipient says whether there is one, who
issued it and until when it is valid. Hylki uses only certificates that allow
encryption, have not expired and come from an authority you trust, as for
[reading](#reading), and of several the one that is valid longest.

To have mail encrypted without ticking it each time, open the account in
*Settings → Accounts* and turn on *S/MIME → Encrypt when possible*, or set
`smime_encrypt_when_possible = true` on the account in `accounts.toml`.
*Encrypt with S/MIME* then comes on as soon as every recipient has a usable
certificate, and goes off again when you add someone who has none. Once you
tick or untick it yourself, it stays as you set it for that message.

**A certificate directory.** Many universities and companies publish their
people's certificates in an LDAP directory. Enter its address under
*Certificate directory* in the account's settings, with the base to search,
or set `smime_directory` on the account in `accounts.toml`:

```toml
smime_directory = "ldaps://ldap.example.edu/dc=example,dc=edu"
```

While a message is to be encrypted, or the account encrypts when possible,
the directory is asked for whoever has no usable certificate yet. The server
is then told those addresses; `ldaps://` keeps them from everybody else. What
it answers has to come from an authority you trust like any other certificate.
Hylki asks without signing in, so a directory that wants a password is not
supported.

*Settings → Encryption → S/MIME → Other People's Certificates* lists all that
Hylki has, with the issuer, the fingerprint and until when each is valid. A
contact's page shows theirs.

Before the message leaves, Hylki asks the authorities whether a certificate was
revoked, and goes ahead when one does not answer. If someone has no usable
certificate, nothing is sent: you are told who and why, and can go back, leave
that recipient out, or send the message unencrypted.

- **The subject is not encrypted**, as in Outlook and Thunderbird. Neither is
  who the message is from and to.
- **Bcc** recipients each get a message of their own. S/MIME writes into a
  message whom it is encrypted to, so in a shared one the others could tell.
  They are sent one after the other from the Outbox, and one that fails waits
  there by itself. The copy in Sent is encrypted to you alone and has the Bcc
  inside, where only you can read it.
- **With Microsoft 365** the server files what it sends, so Sent has a copy for
  each Bcc recipient, with their address readable on it.
- **Drafts** are encrypted to you alone, with their Bcc inside. Without a
  certificate of your own a draft is kept readable.
- A message goes out with OpenPGP or with S/MIME, not both. Mail merge, and
  mail Hylki sends by itself, is not encrypted.

**Troubleshooting**

- *No S/MIME certificate for an address*: for your own, gpgsm has no
  certificate that names it. `gpgsm --list-keys` shows the ones it has; see
  step 1. For somebody else's, ask them for a signed message.
- *The certificate directory could not be asked*: the server did not answer or
  refused. Check the address in the account's settings; some directories
  answer only inside the organization's network or VPN.
- *Is only for signing*: some authorities issue two certificates, and only the
  one for signing is known. The other one usually comes with signed mail too.
- *Has no private key*: the certificate was imported without its key. Import
  the `.p12` file as in step 1.
- *Encrypted to a certificate you do not have*: gpgsm has no private key the
  message was encrypted to. Import the certificate it was sent to, also when
  that is an old one, as in step 1.
- *The certificate that issued it is missing*: import your certificate
  authority's intermediate and root certificates with `gpgsm --import`.
- *Has expired* or *has been revoked*: the certificate authority issues a
  new certificate, which you import as in step 1.

### Dragging files into a message

Files dragged from a file manager over a composer bring up a card for each
place they can go, and the files go where they are let go:

- **Attach** sends them with the message.
- **Insert in Text** places the pictures in the message where the cursor is
  (at the top when the cursor is not in the text), and attaches any other
  file. It is offered when the files include a PNG, JPEG, GIF, WebP, BMP,
  SVG or AVIF picture of 32 MB or less, and only while the message is being
  written as rich text: plain text has nowhere to put a picture, and in
  Markdown or HTML the reference is yours to write.
- **Upload to Cloud** opens the upload dialog for the files, as the
  composer's cloud button does. It is offered when a cloud storage account
  is set up (see [Cloud attachments](#cloud-attachments-nextcloud-onedrive-dropbox-seafile)).

Letting go between the cards attaches the files. A composer in a window of
its own shows the cards too.

Dragged over the main window with no message being written in it, files
bring up the same cards side by side, each starting a new message: **Attach
to New Message**, **Insert in New Message** and **Share Link in New
Message**, offered on the same terms (Insert in New Message when new
messages start as rich text, in **Settings → Composing → Write messages
in**). Attach to New
Message asks about files over the size limit the way *Send with Hylki* does
(below). While a message is being written in the main window, files dropped
anywhere else in it go into that message. Folders are skipped.

### Send with Hylki from GNOME Files

Select files in GNOME Files (Nautilus), right-click, *Send with Hylki*: a new
message opens with them attached. The entry comes from a small extension that
Files loads, so it has to live outside the app, in your home folder.

**What you need**

- The `nautilus-python` bindings, which let Files load extensions written in
  Python: `sudo dnf install nautilus-python` on Fedora, `sudo apt install
  python3-nautilus` on Debian and Ubuntu, `sudo pacman -S python-nautilus` on
  Arch.
- Hylki 1.29 or newer, Flatpak or native.

**Installing it**

Open **Settings → System → GNOME Files** and click **Install**. Hylki writes
the extension to `~/.local/share/nautilus-python/extensions/hylki-nautilus.py`
and shows whether the installed copy is this version's. Then click
**Restart** (or run `nautilus -q`): Files closes its windows, and the next one
opens with the entry. Once Files has loaded the extension the row says so; if
it still says "not loaded" after a restart, the `nautilus-python` package is
the usual reason (a native install of Hylki checks for it and tells you; the
Flatpak cannot see the host's packages). Until Files has loaded the extension,
the group also shows the install command for your distribution, with a copy
button. **Remove** takes it out again the same way.

Without the app, the same file is in the repository at
`data/nautilus/hylki-nautilus.py`:

```sh
mkdir -p ~/.local/share/nautilus-python/extensions
curl -fsSL -o ~/.local/share/nautilus-python/extensions/hylki-nautilus.py \
  https://raw.githubusercontent.com/hyprlab/hylki/main/data/nautilus/hylki-nautilus.py
nautilus -q
```

The extension launches Hylki by its desktop id (`co.hyprlab.Hylki`, then the
beta's), so it works whichever way Hylki is installed. Folders are skipped;
files on a mounted share reach the app through their mount path.

Files also has its own *Email…* entry, which sends the selection to whatever
app handles `mailto:` links; if that is Hylki, it does the same thing without
the extension.

**What the files go into**

When the files arrive, Hylki asks what they are for: a **new message**, a
**draft** you pick from a list of every account's drafts, or a **reply** to a
message you pick (the one you are reading comes first; a search box narrows
the list by sender, subject or account). Files that together exceed the size
limit (20 MB by default) bring a second question when a cloud storage account
is set up: attach them anyway, or upload them and put download links in the
message instead. Each dialog has an *Always do this* box, and **Settings →
System → GNOME Files** holds the same choices, so the questions can be
skipped: what the files go into, what happens over the limit, and the limit
itself.

### Quoted text

When a reply ends with the message it answers, the reader folds that part
away behind a ••• button. It recognises the quotes Gmail, Outlook (web and
desktop), Apple Mail, Thunderbird, Yahoo and Hylki write, an "On … wrote:"
line before them, an "Original Message" divider, and the `>` lines of
plain-text mail. Once opened, the button sits where the quote begins and
folds it again. Nothing is folded when your reply comes after or between
quoted lines, so an answer written inline always shows in full.

### Folding messages in a conversation

A click on a message's header in a conversation folds it to a short card: a
line with the sender's circle and name, then a star, a paper plane or an
inbox for sent or received, a paperclip when it has files, and the day.
Under it comes the start of the message, in as many lines as **Settings →
Message List → Preview lines** asks for; the subject is the conversation's,
in the heading above. A click on the card opens it again; a double-click on
the header still opens the message in a window of its own. A click anywhere
else on a message, its text included, selects it, and the action keys act
on it. <kbd>Ctrl</kbd> and a click add a message to the selection or take it
out, and <kbd>Shift</kbd> and a click select every message from the first
selected to that one, without folding or opening it. Archive, Delete, Spam and Move act on the selected
messages alone, and the rest of the conversation stays open.

A message's header, or its folded card, drags it to a folder in the sidebar,
as its row in the message list does; with several selected, the drag carries
all of them. A drag across the message's text selects the text.

**Settings → Conversations → Fold earlier messages** decides how a
conversation opens: **Never** shows every message, **Messages already read**
folds what you have read, and **All but the newest** folds every message
except the newest, read or not. The newest always opens, and so does a
message you move to with `w` or `b`. Right-clicking anywhere in a
conversation offers **Expand All Messages** and **Collapse All Messages**
under **View**.
What you fold or open stays that way while the conversation is on screen,
and so does a message read while it is open.
Printing shows every message in full.

### Focus Mode

<kbd>Ctrl+Shift+F</kbd> or **Main Menu → Layout → Focus Mode** turns Focus Mode on and off.
**Settings → Focus Mode** holds everything about it. While it is on, that page
decides the message list's layout, column headings, avatars, preview lines,
subjects, stars and attachment icons, and Reader View, and the settings on the
other pages for the same things wait until it ends.

The sidebar keeps the layout it has, the account rail or the classic layout,
and everything set in **Settings → Sidebar**. **Fold the sidebar**, on by
default, folds it while Focus Mode is on: to the strip of account circles, or
to the icon rail in the classic layout. While the mode is on, the sidebar
button never opens the sidebar beside the panes: a click slides it out over
them, as resting the pointer on the button does, and it folds away again once
the pointer leaves it. The sidebar's heading reads **Focus Mode** in place of
the app's name, and turns into a **Disable** button under the pointer, which
ends the mode. When the mode ends the sidebar comes back as it was, and the
button opens it beside the panes again.

On a new install the message list uses the **Automatic** layout, with subjects,
stars and attachment icons hidden. An existing Focus Mode setup is left as it
is.

The toolbar is the one exception: with **Fold the reading pane's toolbar** off,
the toolbar is as arranged in **Settings → Appearance → Toolbar**. Colors, fonts,
dates and the columns of the single-line layout are the same in and out of Focus
Mode.

### Holo Mode

<kbd>Ctrl+Shift+M</kbd>, the button above Settings in the
[account rail](#the-account-rail) or **Main Menu → Layout → Holo Mode** takes the
window apart and turns the open message into a sheet of paper in a 3D scene. The
conversations after it in the list stand behind it, one behind the other. The
message in front is the reader itself: scroll it, click its links and use its
keys as usual.

- <kbd>↑</kbd> or <kbd>→</kbd> goes one message deeper into the stack, which is
  one further down the list. <kbd>↓</kbd> or <kbd>←</kbd> comes back out.
- The two arrows beside the paper do the same, and so does the mouse wheel:
  pushed away from you it goes to the next message, pulled back to the one
  before. Over the message in front the wheel only scrolls that message.
- The top of a message further back comes up under the pointer until its
  subject, sender and date can be read. A click on it brings it to the front.
- The three icons side by side under the arrows say how the messages stand, and
  the one in use stands upright: **List**, **Stack** or **Grid**. **Stack**, in
  the middle, goes back to the stack from either of the others.
- **List** hangs the messages in a list, with the open one large in the middle. See
  [the message list](#the-message-list-in-holo-mode) below.
- **Grid** brings up all the messages of the list side by
  side, each with its account and date at the top and the message itself below,
  as the reader shows it. In a conversation that is the newest one. The wheel, the scrollbar at the
  right or a finger scrolls them, and the two arrows go up and down by as many
  rows as the window shows. A click on one brings it to the front of the
  stack. The arrow keys, <kbd>Page Up</kbd>,
  <kbd>Page Down</kbd>, <kbd>Home</kbd> and <kbd>End</kbd> go from one to the
  next, and <kbd>Enter</kbd> opens it. <kbd>Esc</kbd> or another click on
  **Grid** goes back to the message you were on. The icons, the switch and
  the waves stand at the right meanwhile, with one arrow above them and the other
  below. In a narrow window they are in a row at the bottom, with an arrow at
  either end.
- The switch under those makes the messages dark, or light again. The
  mode always comes on as the window is, and the switch leaves **Settings →
  Appearance** alone: the window has its own look back when the mode ends. Other Hylki windows that are open
  meanwhile change along with it.
- The three waves under the switch send the messages and all the controls away,
  so that only the scene is left. Moving the mouse, a key, a click or the wheel
  brings them back. The **Relaxation timer** below does the same by itself.
- The handle on the left edge opens into a drawer when the pointer is on it, and
  <kbd>F9</kbd> does so from the keyboard: the account rail and, beside it, the
  folders of the account picked there. A click on an account opens its Inbox, and
  the button at the top All Inboxes. Any folder picked becomes the stack, and the
  drawer stays while the pointer is on it. It has the rail in the classic layout
  too.
- The buttons at the top right of a message reply, reply to all, forward, star,
  archive and delete. A draft has no buttons to answer it.
- A right-click, or a finger held on it, opens the same menu a message has in the
  window: on a message further back, on one in the list or the grid, on the
  message in front and on its header. It is for the message under the pointer, or
  its whole conversation, which stays where it is unless you answer it: then it
  comes to the front first. On the message in front, links, pictures and selected
  text add their own entries.
- The handle on the right edge opens into a drawer with all that can be done with
  the message in front: the same, and tag, snooze, move and the rest
  of the toolbar's actions. Their keys work too. It pushes the arrows and icons
  out of its way, and they spring back once it is shut. Where there is no room
  beside it they go out of sight until then.
- The handle on the top edge opens into the themes. A click on one changes what
  is behind the messages, and the drawer stays while the pointer is on it. Under
  them are **Resolution**, **Quality** and **Ray tracing**, the same as in
  Settings, and the scene follows at once. The **Settings** tile opens
  **Settings → Holo Mode** over the mode, which stays on.
- <kbd>Esc</kbd> or **Exit** at the bottom left puts the window together again.

#### The message list in Holo Mode

Each slip of the list says who wrote, when, what about and how it begins, with a
dot on unread mail and the star, paperclip and number of messages that the
message list has. The slip of the open message has your desktop's accent color and stands
forward.

- A click on a slip unfolds its message into the middle of the window, and the one
  before folds back into its own slip.
- <kbd>↓</kbd> or <kbd>→</kbd> opens the next message down the list, and
  <kbd>↑</kbd> or <kbd>←</kbd> the one above it. The two arrows at the right do
  the same: the upper one goes up the list.
- The wheel scrolls the list, wherever the pointer is beside the message, and so
  does the scrollbar that shows with the pointer over the list. Over the message
  the wheel scrolls that.
- What you scroll past collects in a pile at the top, and what is still to come
  lies on one at the bottom. A pile grows to about eight slips and no further.
  It opens up a little under the pointer, and a click on it scrolls on by a
  windowful.
- A click on the stack's icon, or another one on the list's own, brings the stack
  back. A click on **Grid** shows all the messages side by side, and another one
  there goes back to the list.

Holo Mode comes on the way you left it, with the list, the stack or the grid. While
something is being written the list is out of sight, as the stack is.

In a window narrower than 1060 pixels there is no room for both: there the icon
shows the list in place of the message, and a click or <kbd>Enter</kbd> on a slip
opens it and puts the list away again. <kbd>Esc</kbd> puts it away too.

#### Attachments, Calendars and Contacts in Holo Mode

The mode also takes in the other views of the window. Start it while one of them
is on screen, or click **Attachments**, **Calendars** or **Contacts** in the rail
of the drawer at the left, whose other column then has that view's search, filters or
calendars. The icons, the arrows, the keys and the wheel
work as they do for messages, a right-click opens the menu the item has in
the window, and the drawer at the right has its actions. Picking an account or a
folder goes back to the mail. When the mode ends the window shows what was in
front.

Messages, Attachments, Calendars and Contacts each keep the layout you last had
them in, **List**, **Stack**, **Grid** or **Events**, and have it again when you
come back to them, also the next time the mode comes on. Opening something from the
grid leaves the grid for the layout under it.

- **Attachments** has the grid at first, which has a tile for each file: its preview or
  the icon of its kind, its name, sender, date and size. A click brings the file to
  the front, where it is shown as large as the sheet allows, with **Open** and
  **Go to Message** under it. **List** has the files as cards beside the open one,
  each with its preview, name and sender: three abreast in most windows, two in a
  narrower one and four in a very wide one. They scroll and collect in piles as the
  message list does, a click opens one, and the four arrow keys go up, down
  and across. The search, the type, the account and the order
  picked in the drawer apply at once.
- **Calendars** has a sheet for each day, week, month or year, whichever view is
  picked at the top of the one in front. What
  is to come is behind it, and what has been comes back out. There are two icons here
  and not three, **Events** and **Grid**. In the
  grid each sheet says how many events there are and shows them. **Events**, which
  the calendar has at first, has a panel beside the sheet with the events of the
  day, week, month or year in front, one under the other, which begins at today.
  Click one for its details, with **Edit** under them, and right-click it for its
  menu. In a narrow window **Events** brings the panel up over the sheet, and
  <kbd>Esc</kbd> or another click puts it away. With the panel there is no **List**
  view in the mode: from that one it comes on with the month, and the window has the
  list again afterward unless you picked another view.
  The sheet in front is the calendar itself: click, drag and type in it as in the
  window. What a search finds is on a sheet of its own.
- **Contacts** has a sheet for each contact and group in the list, with the
  card on it. New contacts and changes are written on the sheet too, and
  a message to someone on one beside it.

#### Writing in Holo Mode

A reply, a forward or a new message is written on a sheet of its own beside the
message, or in front of it in a narrow window. The rest of the stack goes out of
sight meanwhile. Sending it sends the sheet off into the distance and brings the
stack back. <kbd>Esc</kbd> closes it, after asking when something has been
written, and leaving the mode takes it along into the window. A draft opens as a
page to read, with **Edit** on the right.

#### Pages drawn ahead

The messages next in each direction, and the ones side by side, are drawn before you get to them, so that a
page is there in full as it comes to the front. Only those near the ones in view
are, however long the list is. Being drawn ahead does not mark a message as read, sends no read
receipt and fetches no remote content, unless **Settings → Privacy → Pre-load
remote content for the next messages** is on. Text and attachments not on this
computer yet are not downloaded for it while Hylki
[saves data on a metered connection](#offline-and-metered-connections).

#### Themes and settings

**Settings → Holo Mode** has the seven themes:

- **Space:** thousands of stars and thin clouds of gas, which slowly change
  shape and go through the colors of your accounts. Dust drifts by. Going to
  the next message flies you further into it all, and going back flies you out
  again.
- **Meadow:** hills of grass and wildflowers before snowy mountains. The wind
  goes through the grass, and clouds drift over and throw their shadows on the
  hills. Butterflies of six kinds, swallowtails and peacocks among them, fly from
  flower to flower, sit on one for a while and open their wings to the sun.
- **Lagoon:** a beach at sunset, with swaying palms, waves that run up the sand,
  a coral reef under clear water and a small island farther out.
- **Winter Woods:** spruces, pines and birches deep in snow, with a low sun
  between them, a creek that is half frozen and a trail that leads away. Snow
  drifts down, and now and then a bough lets go of its load. Red cardinals and
  brown mourning doves sit on limbs and logs, feed on the snow and fly from one
  place to the next. On the snow they leave faint prints, which stay for three
  minutes and then fade. An owl comes for a minute or two, close to a trunk, and is
  gone again for longer.
- **Rainy Window:** mountains in the mist, out of focus behind a window. Drops
  gather on the glass and flow into one another. A heavy one runs down, takes
  others with it, and leaves a clear track and a bead here and there.
- **Rainforest:** palms, tree ferns, bananas, lianas and flowers along a brook,
  with moss on the stones and trees behind each other into the mist. The sun comes
  through the leaves in beams. The rain comes on and lets up again.
- **Coral Reef:** beams of light from the waves above on corals, sponges, sea
  fans and anemones that sway in the water. Fish, rays, turtles and white and
  pink jellyfish come and go. Two octopuses sit between the stones on the floor
  or on ledges in the reef, and creep or swim from one place to another. A few
  squid live between the corals and now and then come up close to you. Morays
  look out of the reef and sometimes swim a round over it. Sea horses hold on to
  corals and fans with their tails, and crabs walk on the sand.

All but Space are 3D scenes drawn while you look at them, not pictures. You stay
where you are in them as you go through your messages, while in Space the stars
rush past.

**Meadow**, **Lagoon**, **Winter Woods**, **Rainforest** and **Coral Reef** are far more work for the
graphics card than the others when **Quality** is **High** or **Ultra**, or when
**Automatic** has chosen **High**. Their pictures always have a graphics card
icon in the corner, which says **Ultra mode compatible**.

The first time you use one of these five, it takes up to a few seconds to put
together. Hylki then keeps it in `~/.cache/hylki/scenes/`, so that it comes up in a
fraction of that from then on. Such a scene takes 20 to 240 MB there and all of
them together at most 1 GB. Those you have not used for the longest go first, any
goes after two months, and a new version of Hylki makes its own. None are kept on
a disk with less than 10 GB free. You can delete the folder at any time.

The background stands still with power saver on. It also comes to rest while you
work in another app and while the window is minimized or completely covered, so
that it takes no work from the graphics card. When you come back it slowly starts
to move again.

**Relaxation timer** there clears the view when you leave the mode alone. After
three idle minutes, or as many as you set from 1 to 120, the messages and all
the controls sink away and only the scene is left. Moving the mouse, a key, a
click or the wheel brings everything back as it was, a reply being written
included. The key or click that does so does nothing else, except that a letter
typed into a reply is written there. Hylki waits while a menu, a dialog or
Settings is open. The timer is off until you turn it on.

Two switches under **Window** there are for its size, and off until you turn them
on. **Maximize the window when entering Holo Mode** makes it as large as the
screen allows before it comes apart; a window that is already maximized or
fullscreen stays as it is. **Return the window to its previous size when exiting**
undoes that once the window is back together, and also what you did to its size
yourself in the meantime. Hylki then starts with the previous size the next time,
even if you quit it in Holo Mode.

While Holo Mode is on, the system does not blank or lock the screen for lack of
input. It may again when the mode ends, while you work in another app, or while
the window is minimized or completely covered.

Three settings under **Background Rendering**, and in the drawer with the themes, decide how much work the scene is for
the graphics card. Messages, arrows and drawers always have every pixel of the
screen.

- **Resolution:** **Automatic (up to 1080p)** measures the graphics card as the
  scene starts and goes below 1080 lines on a slow one. **Native** has every pixel
  of the screen, and **1440p**, **1080p**, **720p** and **540p** as many lines as
  they say, but never more than the window. On a window taller than it is wide
  they count across.
- **Quality:** how much there is in the scene, such as stars, grass and leaves,
  and how many frames a second it is drawn at most.
  **Automatic** is **High**, except on a graphics card that is very slow, where it
  is **Medium**. **High** draws **Coral Reef** with finer corals and animals, and
  sunlight that the waves gather into a moving net; **Rainforest** with the
  veins of the leaves, moss, wet stones and a clear brook; **Lagoon**
  with real waves and foam, footprints in the sand and clouds the sun shines into;
  **Winter Woods** with every twig and its needles, furrowed bark and softer
  shadows; and **Meadow** with every blade and petal, seed heads and taller clouds.
  **Medium** has less of everything, and a simpler
  reef, forest, island, wood and meadow. **Ultra** has those five as on **High** with smoother
  shadows and finer waves, and ray tracing. It is for a strong graphics card and never picked by
  **Automatic**. The other themes look the same on **Ultra** as on **High**. With
  **Resolution** on automatic the scene gets fewer lines when the card cannot keep
  up.

  | Choice | Frames a second |
  | --- | --- |
  | **Automatic** | about 30, or up to 60 where it is **Medium** |
  | **Medium (60fps cap)** | up to about 60 |
  | **High (30fps cap)** | about 30 |
  | **High (60fps cap)** | up to about 60, for about twice the work |
  | **Ultra (no cap)** | as many as the screen shows and the card can draw |

  Both kinds of **High** look the same apart from that. A card that has no time for
  60 goes down to about 30.
- **Ray tracing:** in **Ultra**, shadows, the light that things throw on each
  other and what is mirrored in water and on wet leaves are traced on the graphics
  card. It is on by default and can only be changed while **Quality** is
  **Ultra**. It needs a card and a Vulkan driver with ray queries, such as AMD
  Radeon RX 6000, NVIDIA GeForce RTX or Intel Arc. Without them, or with the
  switch off, the same light is estimated, which takes less work.

A computer without a graphics card shows a finished picture of the theme instead,
1920 by 1080 pixels large, on which nothing moves. So does one with a very slow
card, unless both settings are on something other than automatic, and some scenes
are too much for it even then. In the picture the clouds of **Space** do not have
the colors of your accounts.

**Use Holo Mode** at the top of the page turns the mode off altogether. The button
leaves the account rail, the menu item is greyed out, and the shortcut and the
command palette no longer start it.

The paper has the light or dark look of the theme. The mode is never saved:
Hylki always starts with the ordinary window. With animations turned off in the desktop's settings
nothing flies, and each view simply takes the place of the one before. The mode
needs OpenGL 3.2 or OpenGL ES 3.0.

### The reader's toolbar

The ⋯ at the end of a message's header opens the same menu as a right click on
the message. It acts on that message, and has **Show Sender's Fonts and Colors**
under **View** while **Settings → Reading → Use my own font** or **Use my own
colors** is on, and **Show Plain Text** or **Show Formatted Text** (see
[Plain text](#plain-text)). The menu's first page holds replying, where the
message goes, then starring, read state and tags; **Create**, **View** and **More**
hold the rest.

The buttons above the message are in two groups. The left group, up to seven
buttons, stays on the bar at every width: Reply, Reply All, Forward, Star,
Archive, Spam and Delete by default. The right group folds into a ⋯ menu:
always while **Settings → Appearance → Always fold the right group into ⋯**
is on, as it is on a new install, and otherwise only when the pane is too
narrow for it.
**Settings → Appearance → Toolbar** moves buttons between the groups, or out
of the toolbar, by dragging them; right-clicking an empty part of the
toolbar opens it there.

### Going back to a message

Hylki remembers the messages read since it started, and the list each was
read in: a folder, a unified view, a tag or a smart folder. A message read
from a search is gone back to in its own folder. <kbd>Alt+←</kbd> goes back
to the message read before, list and all, and <kbd>Alt+→</kbd> forward
again, as in a browser; the mouse's back and forward buttons do the same.
<kbd>Ctrl+Tab</kbd> switches to the message read before, and a second press
comes back, so a message a notification opened doesn't lose the one you
were reading. <kbd>Ctrl+H</kbd> or <kbd>Ctrl+Shift+Tab</kbd> (<kbd>g</kbd>
<kbd>h</kbd> with Gmail keys) opens **Recently Read**, the last twelve messages
read, to pick one; the command palette has it too. A message moved since is found in the folder
it went to, when that folder has been opened.

**Go Back** can also sit in the toolbar: drag it in from **Settings →
Appearance → Toolbar**. A click goes back, and a right-click, or a finger
held on it, opens Recently Read.

**Settings → Message List → Show Recently Read button** puts a button for the
list beside the search button above the message list, where it stays with no
message open. The message closed last is then at the top of it.

### A message in its own window

Double-clicking a message in the list, or a message's header in a
conversation, opens it outside the main window. Its toolbar is the reader's:
the same buttons, Go Back aside, in the order **Settings → Appearance →
Toolbar** gives them, and the right-hand group folds into a ⋯ menu as it does in the main
window. Its files are in the attachment drawer under the
message, and on each message's card when those are switched on, and images
and PDFs open in the same full-window preview. A conversation opened this way
gathers the files of every message in it. Its Reader View switch changes
that window alone; the main window and the choice Hylki remembers stay as
they were. **Ctrl+F** finds in the message and **Ctrl+P** prints it.

**Settings → Reading → Mark as read when moved to Trash** marks unread mail
read on its way to Trash, so deleted mail does not stay unread there or in
your other mail apps. It covers mail you delete or drag to Trash, the original
of a message moved to another account, and mail that a filter, a blocked sender
or an AI assistant moves to Trash. Undo brings the mail back unread, and Redo
marks it read again. Drafts are left as they are. It is off by default, and
stored as `trash_mark_read` in `privacy.toml`.

Every message opened this way goes to the same window, on its own beside the
main one. Once it holds two, a sidebar lists them by sender and subject, in
the order they were opened, and a click shows one. Opening a message that is
there already goes to it. With **Settings → Reading → Open messages in one
window** off, each message has a window of its own. None of these windows is
kept above the main one.

- **Ctrl+Tab** and **Ctrl+Shift+Tab**, or **Ctrl+Page Down** and
  **Ctrl+Page Up**, go to the next message and the one before. **Alt+1** to
  **Alt+9** go to one by its place in the list.
- The button on a row, a middle click on it, **Ctrl+W** or **Esc** closes a
  message, and the window goes with the last one. A right-click on a row, or a
  finger held on it, also has **Close Others**. Closing the window closes
  every message in it.
- Archiving, deleting or moving a message closes it and shows the next.
- The sidebar button or **F9** hides the sidebar. In a narrow window it slides
  over the message instead of sitting beside it.

A message left behind another for five minutes gives its memory back, and is
drawn again where it was when you return to it. Switching the setting on
brings the messages already open into one window. Switching it off leaves them
there, and the next message opens in a window of its own.

### Message files (.eml, .msg and .mbox)

A message saved whole, as a `.eml` file or Outlook's `.msg`, opens in a
window of its own:
double-click it in GNOME Files (Hylki is offered for email files), pass it to
`hylki` on the command line, or pick **Main Menu → Open Message File…**
(**Ctrl+O**, also in the command palette). It is drawn as mail from a server
is, with its attachments in the drawer, and **Reply**, **Reply All** and
**Forward** write from the account in view. It belongs to no folder, so
there is nothing to star, move or delete. **Import…**, in the window's
toolbar and in its right-click menu, stores it in a folder of your choice, in
any account that takes mail, On This Computer included, marked read; the
window stays open. To import files without opening them, see
[Importing mail files](#importing-mail-files).

An mbox file, such as a conversation saved by Hylki or a Thunderbird folder,
opens the same way. Up to 50 messages show as one conversation, oldest
first. A bigger file opens as a list of its messages, newest first, with a
search over senders and subjects, and a message opens in a window of its
own when it is clicked. **Import All…**, in the toolbar of either window,
stores every message of the file in a folder, read and starred as the file
marks them. Messages the file marks as deleted are left out.

**Save as File…**, under **More** in a message's right-click menu in the list
or on its card, saves the message whole, as the server keeps it, under its subject with
`.eml` on the end. On a conversation's row it saves every message of the
conversation, oldest first, as one `.mbox` file, which On This Computer
imports again (see [Importing mail files](#importing-mail-files)). The command
palette's **Save as File…** saves the message or conversation open in the
reader. In a message window, the same menu also has **Copy To…**, or
**Import…** when the window shows a file.

A `.msg` keeps the headers the mail server sent when Outlook has them, and
otherwise its sender, recipients, subject and date are read from the file.
Its HTML or plain text, its attachments and the pictures in its text all
come through. A message whose text Outlook kept only as RTF shows no text,
and a message attached to it is left out.

### Importing mail files

**Main Menu → Import Mail…**, also in the command palette, takes mail saved as
files into an account. **Add Files…** picks `.eml`, `.msg` and mbox files, and
**Add Folders…** a Maildir tree or a folder of message files. Each one is
listed with the number of messages found in it.

- **Account** offers every account that takes mail: IMAP and JMAP accounts and
  On This Computer. A Microsoft 365 account can only file a message as a
  draft, and a POP3 account has no folders on its server, so neither is
  offered.
- **Folder** is the folder the mail lands in. When everything chosen comes
  from folders, such as a Maildir tree or mbox files, **Keep Folders** puts
  each message in the folder of the same name instead, and creates the ones
  the account does not have.

Messages keep their dates and are read, starred and replied to as they were.
Tags are kept on On This Computer only. A message its folder already holds,
by its Message-ID, is left out, so an import run twice adds nothing. Mail
imported into an Inbox goes through your filters as any other mail there
does, but shows no notification.

The status bar counts the import as it goes. While mail is still on its way
to an IMAP or JMAP account, choosing **Import Mail…** again offers to stop
it. What has been stored by then stays.

### Attached messages

Messages attached to a message, as in a mailing list digest or mail
forwarded as an attachment, are shown below its text, each in a box with its
own sender, subject, recipients and date, and its own files under its text.
They are in the attachment drawer as `.eml` files too. A click on a box's
header closes or opens it. A double click on the header, or the button at its
end, opens the message in a window of its own, where it can be answered and
copied to a folder.

The first 30 messages, or 4 MB of them, open by themselves, and the rest
show their header until clicked. A message attached to an attached one is
listed among that one's files. An encrypted message is shown only as a file,
as reading it can ask for a passphrase.

Remote content in attached messages is blocked or loaded with that of the
message they came with. Printing includes them.
**Settings → Conversations → Show attached messages in full** turns them off.

### Plain text

Most formatted mail also carries a plain-text version written by the
sender. **View → Show Plain Text** in a message's menu shows that version
in the message's card, and **Show Formatted Text** goes back.
<kbd>Ctrl+Shift+T</kbd> does the same for the message you are reading, or in
a conversation for the card selected, else the newest. A message sent
without a plain-text version shows the text of its formatted one. The choice
holds until Hylki is closed.

**Settings → Reading → Always display in plain text**, off by default, shows
every message that has a plain-text version as that version, and **Show
Formatted Text** brings back one message's formatting. Mail sent formatted alone stays
formatted. Changing the setting renders the messages read so far again the
next time they are opened: switched on, every formatted message, as which of
them have a plain-text version was not kept; switched off, only those shown
as plain text. Mail kept offline is downloaded again.

### One message light or dark

**Settings → Reading → Message appearance** draws every message light, dark
or as the system is. The message header has a switch beside Reader View
that draws the message on screen in the other scheme, for that message
alone, until Hylki is closed. The switch starts off for every message; on
draws the message opposite the theme. A message keeps the scheme chosen for
it when the theme changes afterwards, and the switch then reads off if the
message matches the new theme. In a conversation the choice follows the
message the conversation was opened on. It works in a message's own window
too. Turning off **Show Light / Dark Mode switch**, in the same group, hides
the switch.

### The account in the message header

Above the subject, the message header names the account the message is in,
in the account's color. **Settings → Reading → Show account in message
header** hides it, in the main window and in a message's own window. It is
stored as `account_chip` in `privacy.toml`.

### Sender authentication

Once the sender check is ready, a badge appears beside the sender's name.
Hover over it to read the verdict or click it to see the individual
results. When available, **Signed by** gives the DKIM signing domain and
**Checked by** names the server that reported a result.

SPF checks whether the sending server was allowed to send mail for a
domain. DKIM checks a digital signature. DMARC checks whether a domain
authenticated by either method matches the domain in the From address.
A blue badge confirms the From domain. It cannot tell you who wrote the
message or whether a link is safe.

Hylki reads the results from the message's `Authentication-Results`
headers. If they omit SPF, it looks for `Received-SPF`. For results Hylki
trusts, the first matching row gives the verdict before Hylki checks the
sender's name and reply address.

| DMARC | DKIM and SPF | Badge |
| --- | --- | --- |
| Passed | Any result | Blue, **Verified sender** |
| Failed | Any result | Red, **Possible forgery** |
| Missing or inconclusive | DKIM passed for the From domain | Blue, **Verified sender** |
| Missing or inconclusive | At least one failed and neither passed | Amber, **Check this sender** |
| Missing or inconclusive | Any other combination | Dimmed, **Sender not verified** |

For a message from `billing@example.org`, a DKIM signing domain of
`mail.example.org` counts as a match. If DMARC gave no answer and only
SPF passed, the badge stays dimmed, even if DKIM failed. It is also
dimmed when the server reported no checks.

Hylki counts `fail` and `softfail` as failures, and `permerror` too for
DKIM and SPF. For DMARC, `permerror` is inconclusive: it means the domain's
DMARC record could not be read, not that the message failed the check.
Results such as `none`, `neutral` and `temperror` are inconclusive for all
three.

**Possible forgery** and **Check this sender** also put a red banner above
the message. **Settings → Privacy → Warn when the addressing does not match**
hides it for **Check this sender**. It is stored as `show_spoof_banner` in
`privacy.toml`. A possible forgery always shows the banner.

**Why is the badge dimmed when all three checks passed?**

A sender can add an `Authentication-Results` header too. Hylki learns
which servers check mail for each account. Until it recognizes the
source, you can see the results but the badge says **Sender not verified**.

Hylki groups servers by domain, so `mx1.example.net` and `mx2.example.net`
count together. It trusts their results once both conditions hold.

- The servers have checked mail from at least three distinct sender domains.
- Those domains make up at least half of all the sender domains Hylki has
  seen for that account.

For example, with eight sender domains, the servers must have checked
mail from at least four. Each domain counts once. After a restart, Hylki
counts again as it loads mail, including cached messages. The badge can
turn blue while you read a message even though the results recorded on
it stay the same.

A message opened from a file belongs to no account, so Hylki cannot tell
who added its results. It never shows as verified.

**Why is the badge amber when DMARC passed?**

A message from `billing@example.org` can pass DMARC and still show
**Check this sender** if the display name claims another domain such as
`example.net`. Hylki also warns when a message from an organization's
own domain directs replies to a public mail service such as Gmail.
A different Return-Path alone does not change the badge.

### Mail wider than the reader

A message laid out wider than the reader, a 600-pixel newsletter or
signature in a reader on half a screen, is scaled down to fit it, however
narrow the reader, so nothing in it scrolls sideways. The narrower the
reader, the smaller its text. A wider window gives the message back its own
size. **Settings → Reading → Scale wide messages to fit the reading pane**, on by
default, turns this off, and a message wider than the reader then keeps its
own size and scrolls sideways. It is stored as `fit_wide_mail` in `privacy.toml`.

### Finding in a message

<kbd>Ctrl+F</kbd> with the message focused, or the magnifier in the reader's
toolbar, opens a find bar for the message or conversation shown.
<kbd>Enter</kbd> and the arrows step through the matches. <kbd>Esc</kbd>,
<kbd>Ctrl+F</kbd> again or the close button puts the bar away and hands the
keyboard back to the message, so the next <kbd>Ctrl+F</kbd> finds in it
again. **Settings → Reading → Find bar position** opens the bar at the top
of the message, the default, or at the bottom, where it leaves the message
where it is. A message in its own window follows the same setting.

### Printing

**Ctrl+P** prints the message or conversation in the reader, and
**Ctrl+Shift+P**, the printer button in the reader's toolbar or **Print
Preview** under **More** in the message's right-click menu shows it first, page by page,
as it will come out. The preview prints from its **Print…** button and
saves a PDF from **Save as PDF…**. A message opened in a window of its own
has the same printer button, menu entries and keys.

The printed page starts with the subject, sender, recipients and date, and
has a 15 mm margin on every side. **Settings → Reading → Printing** adds to
it:

- **Page numbers**, on by default: "Page 2 of 5" at the foot of every page.
- **Date printed**: the date and time of printing at the foot of every
  page, at the left.
- **Wider left margin**: 25 mm at the left, so punched holes miss the text.

The preview is laid out on the paper chosen the last time you printed, or
your language's default paper size before that.

### Events and tasks from mail

**Create Event…** and **Create Task…** under **Create** in a message's
right-click menu, in the list or the reader, open a dialog filled in from the message: its
subject as the title, and its sender, date and text as the notes. An event
starts at the next whole hour and lasts an hour, or takes whole days with
**All day**. **Alarm** and **Second alarm** each go off at the start or from
five minutes to a week before, and the ones picked last are picked again; a
task has no due date until **Due** is switched on.

The event or task is written to the calendar or task list chosen in the
dialog, from those in GNOME Online Accounts, Evolution or GNOME Calendar
(Evolution Data Server). Events show up in GNOME Calendar, Evolution and the
clock menu's agenda; tasks in the [task panel](#tasks), Endeavour and Evolution. Calendars that only
read, such as Birthdays & Anniversaries, are not offered, nor is the
Reminders list iCloud shows with a warning sign: Apple serves upgraded
reminders over no calendar protocol, so a task written there never reaches
the Reminders app. The last calendar and task list used are chosen first the
next time. Each is listed under its account's name in **Settings →
Contacts**, else the nickname of the mail account with the same address,
else the address.

With text selected in the reader, the right-click menu's **Create** has
**Create Event from Selection…** and **Create Task from Selection…** in their place. The
dialog then starts from the date and times written in the selection:
"Friday at 3pm", "Nov 20-22", "20/11/2026, 14:00-15:30", "tomorrow, 10-11am".
A short one-line selection becomes the title, without its date and times;
anything longer leaves the subject as the title. The selection goes in the
notes instead of the whole message. A day without a time makes an all-day
event, and a task's due date is switched on. Words such as "tomorrow" and
"Friday", and a date written without a year, count from the day the message
was sent. Month and weekday names are read in English and in the desktop's
language, and a date such as 03/04 in the order the desktop writes dates.
Hylki reads the dates by fixed rules, on this computer; whatever it did not
find stays at the dialog's usual default.

On a desktop without Evolution Data Server the dialog's button is **Open in
Calendar**: the event or task is handed as an `.ics` file to the application
that opens calendar files, as an invitation's **Add to Calendar** is.

### Message list layout

**Main Menu → Layout → Reading Pane** puts the reader **Right** of the list, **Below**
it or **Off**; <kbd>Ctrl+Alt+1</kbd>, <kbd>Ctrl+Alt+2</kbd> and
<kbd>Ctrl+Alt+3</kbd> do the same. Below or off, the window's close button moves
to the list's header, and replies, forwards and new messages open in a window
of their own. Below,
the toolbar stays at the top of the reader; drag the line between the list and
the reader to set the list's height, which Hylki remembers apart from its width
beside the reader, and the attachments start folded.

Off, the list takes the whole window and the toolbar moves to its header, at
the top of the window. It folds into its ⋯ menu there as it does in the reader,
and gives way to the selection bar while several rows are selected. Find, which
searches the reader, is left out; Print prints the selected message, or its
whole conversation. Clicking a row selects it and nothing more: the keys, the
right-click menu and the selection bar act on it, but it stays unread. A
double-click, **Enter** or, with Gmail's keys, **o** opens it in a window of
its own (see [A message in its own window](#a-message-in-its-own-window)),
which marks it read as **Settings → Reading → Mark as read** says. A
conversation opens whole, each message marked as its window scrolls through
it. Hylki remembers the choice.

The list keeps the width it is dragged to, or its height with the reader below.
A window too small for that narrows the list for the moment, and the list goes
back to it when the window grows again. **Settings → Message List → Resize the
list with the window** keeps the list's share of the window instead: a list
dragged to half the window stays half of it at any size.

**Settings → Message List → Layout** sets how the list shows a message.
**Cards** gives the sender, the subject and the start of the text lines of
their own. **Single line** puts them on one line in columns: the sender's
circle and name, the subject with the text dimmed after it, then tags, a
paperclip, the conversation's size and a short date. **Automatic** uses one
line while the list pane is dragged wider than about 600 pixels and cards
when it is narrower, and always one line with the reader below the list or
off. A new install starts on **Automatic**; an existing choice is kept. On one
line a row does not swipe, as sideways is how
the list scrolls to its columns; the right-click menu and keyboard shortcuts
do the same things.

A conversation's row names everyone who wrote in it by first name, each
once and you as "me": who started it first, then the others in the order
they last wrote, so the last name is who wrote last. When the row has no
room for them all, or more than five wrote, the middle gives way to an
ellipsis, as in "Ann … Carol, me", keeping as many of the latest as fit.
The name's tooltip lists everyone in full and who started the
conversation. The names of those with unread mail in the folder are bold. **Settings → Conversations → Show all senders**, on
by default, switched off, shows only who wrote last.

**Settings → Conversations → Group messages by conversation**, on by default,
switched off lists every message separately; <kbd>Ctrl+T</kbd> switches it
from the main window. The open message stays in view: when the list is
grouped, a reply's conversation opens, and when it is not, the reply does
again.

A conversation sits in the list by the newest message the folder holds.
With **Settings → Conversations → Show your own replies in the message
list** on, its row describes the newest message anywhere in the account,
usually your reply in Sent. **Move conversations up when you reply**, below
it and off by default, places the conversation by that reply too, so one you
answered today sits with today's mail. It applies when the list is sorted by
date, newest first, and reads the newest 5,000 messages of each account's
Sent folder.

With **Settings → Conversations → Expandable conversations** on, a
conversation's row opens out into its messages. On one line, **Show replies
as a tree**, on by default, puts each reply under the message it answers,
set in a step further at each level: a patch series reads with the replies
to each patch under that patch. A reply is placed by its References and
In-Reply-To headers; one whose parent is not in the list goes under the
nearest message it descends from, or under the conversation's row. A reply
with replies of its own has an arrow before its subject that folds them away
and opens them again, and the conversation's row has one for the whole
conversation, as its count does. Clicking a reply that has replies opens it
in the reader with them and none of the rest; one without opens alone, as
before. With the list focused, <kbd>→</kbd> opens a reply's folded replies
and <kbd>←</kbd> folds them, or, on a reply with none open, folds the
branch it is in and selects the message it answers. With single-key
shortcuts, <kbd>*</kbd> opens out every conversation in the list and
<kbd>\</kbd> folds them all; Gmail keys leave both without a key, as
<kbd>*</kbd> starts Gmail's selection shortcuts there. Cards keep a
conversation in time order, and
so does one line with the setting off. The setting is stored as
`thread_tree` in `privacy.toml`.

**Settings → Message List → Columns** chooses what a single line shows and
in what order: drag a column between **Shown** and **Not shown**, or along
the row. Any number of columns can be shown. The subject always stays, and
the conversation's size rides at its end. The columns are:

| Column | What it shows |
| --- | --- |
| Star | The star, lit when the message is starred |
| Replied | An arrow when the message was replied to, another when it was forwarded |
| Sender | Who it is from, or everyone who wrote in a conversation; in Sent, who it went to |
| Recipients | Who it went to |
| Correspondents | Everyone who wrote in the conversation, newest first, you as "me" |
| Subject | The subject, with the start of the text dimmed after it |
| Tags | The message's tags |
| Attachment | A paperclip when there are files attached |
| Importance | A red mark for high importance, a grey arrow for low |
| Account | The account the message is in |
| Due Date | When a Microsoft 365 follow-up flag falls due, red once it has passed |
| Date | When it arrived |

Importance comes from the `X-Priority`, `Importance` and `Priority`
headers, or from Microsoft 365. Mail already downloaded shows as normal
until it is fetched again. Only Microsoft 365 has a due date, so Due Date
takes room only in a list that holds Microsoft 365 mail. **Restore
Defaults** goes back to star, replied, sender, subject, tags, attachment
and date.

**Column headings**, in the same group, names the columns above the list.
Clicking a heading sorts the list by that column, and clicking it again
reverses the order; the sorted heading is in the accent color, with an
arrow. Correspondents sorts by the names the column shows, and Tags by tag
name with untagged mail last. The sort menu follows the headings.

The name, tags and date columns are resized by dragging a heading's edge,
where a line shows under the pointer: the right edge of a column left of
the subject, the left edge of one right of it. A double click there puts
the column back to its usual width, and **Restore Defaults** puts every
column back.

**Fit columns to the list**, in the same group and on until it is switched
off, narrows the name and tag columns in proportion when the list is too
narrow for the widths set; the dates keep theirs. Switched off, every
column keeps its width, the subject takes the room they leave, and a list
too narrow for them all scrolls sideways to the columns past its edge, the
headings with it.

A right-click on the headings offers **Customize Columns…**, which opens
Settings at **Message List → Columns**.

**Settings → Message List → Group by date**, on by default, divides the
list under headings: **Today**, **Yesterday**, **Last 7 days**, **Last 14
days** and **Older**, counted in calendar days on this computer's clock. The headings
show only while the list is sorted by date, newest or oldest first, and move
on at midnight. A conversation goes under the heading of the message that
places it in the sort, the newest for newest first and the oldest for oldest
first, and its replies stay with it when it is opened out. The headings work
in both layouts and in search results, and are not rows: the keyboard,
selection and swipes pass them by.

A click on a heading folds its section: the heading stays, with the number
of conversations under it and a dot when any of them is unread, and its mail
is out of the list until a click on the heading opens it again. With the list focused, <kbd>←</kbd> on
a message folds its section, and <kbd>→</kbd> or <kbd>Enter</kbd> on a
folded heading opens it; the arrow keys stop on a folded heading, which
opens nothing in the reader. Each folder, unified row, tag and smart folder
keeps the sections folded in it, as it keeps its sort. A message opened from
elsewhere, such as a notification, opens the section it is in.

**Settings → Message List → Tint tagged messages** washes the row of a
tagged message with its tag's color, in both layouts. A message with more
than one tag takes the color of the one listed first in **Settings → Tags**.
A selected row keeps the selection color. It is on unless switched off.

**Settings → Message List → Tags and labels under the text** puts a card's
tags, Gmail labels and folder pill on a line of their own under the
message's text, so the subject keeps the row's full width. It is off unless
switched on; a single-line list keeps them in its Tags column.

**Settings → Message List → Actions** puts buttons on the rows of the list:
Star, Archive and Delete unless changed. **Show actions in the message list**
turns them on or off: on for a new install, off after an update from a
version without them. With **Only on hover** on, the default, a row shows
them while the pointer is on it; off, every row shows them all the time.

**Position** sets where they go: **Right** for a new install, **Under the
text** after an update from a version without it. **Under the text** gives
them a line of their own: the row grows to make room, so they never cover the
date or the text, and shuts again when the pointer leaves. **Left** and
**Right** put them at that end of the row, so the list is no taller. On
hover they slide open there and push the text aside while the pointer is on
the row; shown all the time, they keep their room on every row and in the
headings, and the text has less width. A card stacks them in two rows, or
keeps them in one when it has no preview line; a single line keeps them in
one, and puts them under the text while the list is too narrow to have them
beside it. A row never grows as they open, so the rows under it stay still.

Below that, a sample row shows the buttons where the list will: drag an
action from **Not shown** onto the row to add it, along the row to move it,
or back to **Not shown** to take it off. A row shows up to eight, from Star,
Read/Unread, Archive, Delete, Spam, Reply, Reply All and Forward. Star and
Read/Unread show the message's state, Spam is Not Spam in Junk, and Drafts
leave out Read/Unread. A button acts on its row's message, or on the whole
conversation on a conversation's row, as a swipe does.

**Settings → Message List → Keep the search field open** shows the search
field with the list all the time, instead of only after the search button,
<kbd>Ctrl+F</kbd> or <kbd>/</kbd>. One click in it starts a search.
<kbd>Esc</kbd> clears it and returns to the list, and it stays where it is.
It is off unless switched on.

**Settings → Message List → Search field position** and **Selection bar
position** set where the search field and the bar for several selected
messages open: at the top of the list, the default, or at the bottom. At the top, each one pushes the
messages down when it opens; at the bottom, the list gets shorter from its
foot and the messages stay where they are. When both are on the same side,
the search field is the outer one, so selecting messages never moves it.

The button beside the search field sets where a search looks, and holding
the pointer over a choice in its popover says what that choice searches.
The choices run from the fewest folders to the most. **This folder** searches
only the folder on screen. **All folders (except Trash and Junk)** searches
every folder of every account except Trash and Junk, unless the list is
showing one of them, and **Everywhere** takes in Trash and Junk too. From a
single account's folder, **This account (except Trash and Junk)** and **This
account** keep to that account. With only one account, **Everywhere** would
search what **This account** does, and is not offered in its folders.

**Settings → Message List → Search starts in** sets the choice a folder
opens with: **Everywhere** unless changed. **This account** becomes
**Everywhere** in a view of several accounts, and **Everywhere** becomes
**This account** when there is only one account. The button changes it for
as long as the folder is open.

In all folders and everywhere, each result wears a pill with the name of the folder it is in, and a Gmail message filed under
several labels is one result: its Inbox copy, else a label's, else All
Mail's. Folders not opened since Hylki started are searched from the index
Hylki keeps of them, which covers mail archived to Gmail's All Mail.

#### What a search finds

Each word typed is looked for on its own, anywhere in the message and in any
order: `rossi mario` finds mail from Mario Rossi, and `rossi invoice` finds his
mail that mentions an invoice. Words in quotes, `"mario rossi"`, are found as
written. A word is found in the subject, the sender, the recipients (To, Cc and
Bcc, by address or by the name the person goes by in your mail), the preview,
and the message's text:

- **Mail on this computer:** the text of every message whose body is on disk
  (opened, fetched ahead, or kept offline, see
  [Storage](#storage)) is indexed, and a word is found as the start of a word,
  so `invo` finds "invoice" while it is being typed.
- **Mail on the server:** once typing pauses, each account's server is asked
  for the mail holding every word, in the folders the search covers, and what
  it finds joins the results. A spinner beside the search field shows while it
  answers. IMAP servers are searched a folder at a time (on Gmail, All Mail
  stands for every label), JMAP and Microsoft 365 servers in one request.
  Servers match whole words, and how a quoted phrase is matched is the
  server's own. POP3 has no server search; its mail is all on disk.

A few words narrow the search to one part of the message, and can be combined
with each other and with plain words:

| Typed | Finds mail |
| --- | --- |
| `from:ann` | from a sender whose name or address holds "ann" |
| `to:lee` | sent to, or copied to, someone whose name or address holds "lee" |
| `subject:report` | with "report" in the subject |
| `in:archive` | filed in a folder whose name holds "archive", in any account, whatever the button beside the field says |
| `has:attachment` | with attachments |
| `is:unread`, `is:read`, `is:starred` | unread, read, or starred |

A value with spaces goes in quotes: `from:"mario rossi"`. A colon in any other
word, such as `10:30` or `re:`, is searched for as written.

The sort and filter button in the list's header opens a popover of three
columns. **Show** at the top of the first chooses whom each message's row
names: its **Sender**, or its **Recipients** after "To:". Sent folders and
the Outbox name the recipients and every other folder the sender, until
the other is chosen; the choice is kept for the open folder, as its order
is, so a folder of sent mail imported elsewhere can name its recipients
too. **Sort by** orders the list by date, newest or oldest first, by
sender or subject, or puts unread or starred mail first. The order chosen
there or by a column heading is kept for the open folder, from one launch to
the next, and each folder, unified row, tag and smart folder has its own.
One where none was chosen uses the default, newest first. **Use for All
Folders** makes the open folder's order the default and drops the orders the
others kept. **Show only** holds the quick filters:

- **Unread** and **Starred**
- **Has Attachments**
- **Addressed to Me**: one of your addresses or aliases is in To or Cc
- **From Contacts**: the sender is in your Contacts, as for filter rules
- **High Importance**
- **Tagged**: the message has a tag or a Gmail label
- **Untagged**: the message has neither; turning on Tagged or Untagged turns
  the other off
- **Today**: it arrived since midnight on this computer's clock

In **Dates**, the list shows only the mail that arrived from the start of
the **From** day to the end of the **To** day, on this computer's clock.
Choosing **From** or **To** sets it to the day in blue on the calendar below
them, or moves the calendar to the day it already has; a click on a day then
sets it. A click on a day with neither chosen sets **From**. An end left at
**Any Date** is open, to show everything since, or up to, a day. **Clear
Dates** opens both ends again. Older mail is there as soon as the folder's
index has reached it.

A click turns a filter on or off and leaves the popover open, so an order
and several filters can be set at once; together the filters show only the
mail that matches all of them. While any is on the button is in the accent
color and its tooltip names them, with the dates. **Clear Filters** turns
them all off. They apply to whichever folder or search is shown, and last
until Hylki is closed. In Focus Mode they are under **Filter** and **Sort**
in the list's ⋯ menu; the dates are set in the popover only.

Clicking the unread dot on a row marks that message read without selecting
or opening it. A conversation's dot that is lit only for an unread reply
does not take the click.

The list puts its rows on screen a few hundred at a time as it is scrolled.
Once the pointer reaches the scrollbar, the rest of the folder joins them, so
the bar spans all of it, back to the oldest message. While the bar is
dragged in a list sorted by date, a label beside it names the month and year
of the rows in the middle of the view.

### On a phone

When the window is too narrow for the icon rail, the list and the reader side
by side, as on a Linux phone under Phosh or a desktop window made small,
Hylki shows one pane at a time. The window goes down to 360 pixels wide.

- The list fills the window. Its sidebar button opens the sidebar as a drawer
  over it, and picking a folder or a view closes the drawer again.
- Tapping or clicking a message opens it over the list. The back button at
  the start of the reader's header, <kbd>Esc</kbd>, <kbd>Alt+←</kbd> or the
  mouse's back button go back to the list.
- The reader's toolbar buttons move to a bar along its bottom edge. The
  buttons the toolbar folds into its ⋯ menu on a narrow reader stay there.
- Menus open as a sheet from the bottom of the window in place of a
  popover: the main menu, the ⋯ menus, a message's menu, the list's sort
  and filter, the search's folder choice, the composer's menus and every
  drop-down, in the window and in dialogs such as Settings. A
  submenu is a page of its own. Dragging the sheet down, or tapping the
  window above it, closes it. A touch held on a message in the list opens
  its menu.
- The remote content bar puts its buttons under its words, so it stays
  short.
- The attachments start folded, and the day panel is left out.
- Settings opens at the main window's size, one page at a time: its list
  of categories first, each opening over it with a back button.

The phone layout reads in the pane beside the list whatever **Main menu →
Reading Pane** says: a reply or a forward opens in the reader, as it does with
the reader on the right. The setting comes back as it was when the window
widens.

The other pages fit a phone too:

- **Calendar**: Day, Week, Month, Year and List move to a bar along the
  bottom edge. A narrow week names each day by its first letter or its date
  alone.
- **Contacts**: the list fills the window, and tapping a contact opens it
  over the list, with a back button, as a message opens. A new contact, an
  edit and a new message to a contact open there too.
- **Attachments**: thumbnails go two to a row, and the list view keeps the
  name and the size. The footer gives way to a sort and filter button beside
  the search, whose sheet holds the view, the account, the type, the order,
  **Group file versions** and the folders to pull from.

### Text size

**Settings → Appearance → Text size** makes Hylki's text smaller or larger
than the desktop's, from 90% to 150%: the sidebar, the message list,
Settings and the text of messages. Icons keep their size. Default follows
the desktop's own text scaling. Stored as `text_scale` in `privacy.toml`.

### App icon

**Settings → Appearance → App icon** puts one of five icons on the app's
launcher: the default, the same envelope on a blue, navy or yellow square,
or the classic icon. An icon set on the launcher some other way, with a menu
editor or by editing its `.desktop` file, is left alone when Hylki starts;
Settings says so above the gallery, and picking an icon there replaces it.

### Icons

Hylki draws its icons, and those of the buttons, arrows and checkmarks GTK
draws for it, from copies built into the app, so it looks the same on every
desktop whatever icon theme is set. **Settings → Appearance → Use the
desktop's icons** draws them from the desktop's icon theme instead, with
Hylki's copies standing in for any icon the theme lacks. It applies at once
and is stored as `desktop_icons` in `privacy.toml`.

### New and seen unread mail

A folder's unread count is in the accent color. With **Settings → Sidebar →
Highlight only new unread mail** on, it is only while mail has come into the
folder since you last looked at it; once you have opened the folder, the
count turns grey, however much is still unread, until more arrives. A folder
on screen counts as looked at, and so do the inboxes of All Inboxes while it
is open. Reading mail elsewhere lowers the mark with the count. What was
unread when the setting was turned on counts as seen. The marks are kept in
`state.toml`, and the setting is `seen_counts` in `privacy.toml`.

### Unread counts on folded folders

A folder folded over its sub-folders counts their unread mail with its own,
and an account's folded **Folders** heading counts the unread mail of every
folder under it, so mail a server-side filter files deep in the tree shows
without opening anything. Junk, Trash, Drafts and Sent are left out of these
sums. Opened again, each row shows its own count. With **Highlight only new
unread mail** on, the sum is in the accent color while any folder in it has
new mail.

### Unread counts on Trash and Junk

Trash and Junk wear no unread count in the sidebar, as Sent wears none: mail
there is on its way out. That holds for an account's own rows, Favorites and
the unified Trash and Junk rows. **Settings → Sidebar → Show unread counts on
Trash and Junk** gives them their chips back. It is off by default, and
stored as `trash_junk_unread` in `privacy.toml`. Neither folder ever counts
toward the tray icon, the app icon or a folded row, whatever the setting.

### Message totals

**Settings → Sidebar → Show message totals** puts how many messages each
folder holds beside its unread count, in gray; hovering the number says it in
words. The unified rows (Inboxes, Sent, Favorites, Filters and the others)
show the total of the folders listed under them, and each of those folders
its own. Drafts has none, since its count is already every draft, and the
icon rail shows none. The number is the server's: IMAP's STATUS and
EXAMINE (and an ESEARCH count, where the server has it, after each sync),
JMAP's `totalEmails`, Microsoft Graph's `totalItemCount`, and the files of an
On This Computer folder. For a POP3 account it is the mail Hylki has
downloaded. It is off by default, and stored as `message_totals` in
`privacy.toml`.

### Unread count on the app icon

Hylki puts a number on its icon in the dock or task manager. KDE Plasma's
task manager shows it, and so do the Dash to Dock and Dash to Panel
extensions for GNOME; GNOME's own dash has no badges. **Settings → System →
Unread count on the app icon** chooses what it counts:

- **All unread inbox mail**, the default: every unread message in every
  account's inbox, the same count as the tray icon's dot.
- **New since last in front**: only the inbox mail that arrived while the
  main window was not the active window, and is still unread. It is the mail
  a new-mail notification is raised for, less what a filter filed out of the
  inbox, whether or not notifications are on. Reading or deleting one of those messages, from a
  notification's buttons or on another device, takes it off the count, and
  the count goes back to none as soon as the main window is in front. It
  starts from none each time Hylki starts. The tray icon's dot still counts
  every unread inbox message.
- **Off**: no number.

Stored as `launcher_badge` (`off`, `all_unread` or `new_since_front`) in
`privacy.toml`; `launcher_count`, the on/off switch it replaced, is still
written for older versions and read when `launcher_badge` is absent.

### Renderer

**Settings → System → Renderer** chooses how the windows are drawn:
**Automatic** (GTK's own choice, Vulkan where it works), **Vulkan**,
**OpenGL** or **Software**. On older graphics hardware where Vulkan support
is incomplete (Intel HD 4000 and its generation, for instance), OpenGL or
Software can draw more reliably. The choice applies the next time Hylki
starts. A `GSK_RENDERER` set for the session wins over it, so this still
works:

```sh
flatpak override --user --env=GSK_RENDERER=gl co.hyprlab.Hylki
```

Left on **Automatic** on X11, Hylki checks before GTK starts that the X
server can attach its shared memory, which Mesa's software driver needs on
a display without a GPU, such as Xvnc. When it cannot, Hylki draws with
Software, and the log says `renderer: cairo, the X server cannot attach
shared memory`.

### Sensitivity labels

A message an organization has classified with Microsoft Purview, such as
Internal Use or Confidential, shows its label as a pill beside the sender's
name, with a tag icon. The label comes from the message's `msip_labels`
header, so it shows on any account, not only Microsoft 365. A tenant that
leaves the label's name out of the message shows the pill as **Labeled**.
Outlook's older Sensitivity setting (Personal, Private, Confidential) shows
the same way.

For a Microsoft 365 account signed in within Hylki, **Show sensitivity label
names**, under Microsoft 365 in the account's settings, names those labels from the
organization's own list, with the label's color on the tag icon and the
organization's description of the label in the pill's tooltip. Turning it
on asks Microsoft to approve reading the labels (the
InformationProtectionPolicy.Read permission). The list is read once a
session and again after an hour. It holds the labels published to you, so a
label from another organization stays **Labeled**. As with the directory,
an account added through GNOME Online Accounts cannot use it.

Hylki only shows the label: it does not apply the rules the organization
attached to it, and it cannot set a label on a message you write. A message
protected with encryption is a separate matter the label only names. Mail
downloaded before Hylki read labels shows its label once it is downloaded
again.

### Newsletters and list mail

The Unsubscribe banner on mail from a list asks before it leaves the list, and
can take the mail already received from that address to the Trash with it:
tick **Also delete the messages from …** in that dialog.

Where a list offers one-click unsubscribe (RFC 8058), Hylki sends the request
itself, with no page in between. It does so only over https, and only when
the mail provider's DKIM check covers the List-Unsubscribe header or nothing
about the sender looks wrong (no failed or suspicious sender check). Otherwise
the list's unsubscribe page opens in the browser instead, so a forged message
cannot have Hylki send a request in your name.

For the rest, each account's settings have **Move list mail to Trash**, under
Syncing: Inbox mail with an unsubscribe link (a List-Unsubscribe header) that
is older than 30, 60, 90 or 180 days goes to the Trash, checked at each sync
and at most every six hours. Starred mail stays, and so does anything without
the header, however old. It works for IMAP and JMAP accounts; Microsoft 365
offers no way to search for the header, so the choice is not shown there.

### Read receipts

A message can ask for a read receipt: a short message back to its sender
saying when it was opened. When one asks, a banner above its text says so,
with **Send Receipt** and **Ignore**. Either answer is remembered, and on IMAP
and JMAP accounts the message is marked `$MDNSent`, as Thunderbird and K-9
Mail mark it, so other mail apps do not ask again. Your own mail, and mail in
Sent, Drafts, Templates, Junk and Trash, never asks. Neither does mail
downloaded before Hylki read the request.

**Settings → Privacy → Send read receipts** chooses **Ask each time**,
**Always** or **Never**. **Always** sends the receipt when the message is
shown, except when it would go to an address other than the one the mail came
from (its Return-Path), or the message was not addressed to you in To or Cc:
those still ask, as RFC 8098 requires. **Never** sends none and shows no
banner.

The receipt goes from the address the message was sent to, with no copy in
Sent, as the `multipart/report` RFC 8098 describes: a sentence for the
person, and a report their mail app reads.

To ask for a receipt on a message you write, tick **Request a read receipt**
in the menu beside **Send**. **Settings → Composing → Request read receipts**
ticks it for every new message. Many mail apps send none, or only when the
person agrees.

Sent mail that asked for a receipt shows two grey checkmarks beside its date,
in the list and in the reader. They turn green when a receipt comes back, and
pointing at them says who opened the message and when; for mail to several
people, how many of them did. Hylki learns that a message asked for a receipt
when it reads the copy in Sent, so mail sent from another app shows the marks
once its Sent copy has been opened or fetched ahead.

A receipt that comes back is a message of its own. Once Hylki has read it, it
is marked read and moved out of the Inbox: **Settings → Composing → Returned
receipts** chooses **Move to Trash**, **Archive** or **Keep in Inbox**. A
receipt that is open in the reader is left where it is. Who read what is kept
on this computer, in `read_by.toml`, so another computer shows the marks only
for the receipts it reads itself. A receipt that says the message was deleted
unread does not turn the marks green, and stays in the Inbox.

A receipt that comes back also posts a desktop notification, "Read by" the
person, with the message's subject; clicking it opens the message. **Settings →
General → Read receipts** turns it off. With **Show sender and subject** off it
says only that a receipt came back, and receipts more than a day old, read for
the first time, post nothing.

### Importance

The menu beside **Send** has **Importance**: **High**, **Normal** or **Low**.
High and low send the `X-Priority` and `Importance` headers most mail apps
read; normal mail goes with no header, as most mail apps send it. A draft or a message in the Outbox keeps its
importance when it is opened again; a reply starts at normal.

Mail the sender marked high shows a red mark beside its paperclip and star,
and mail marked low a grey arrow, in the list's card layout and in its header
in the reader. On a single line the **Importance** column shows
it (see [Message list layout](#message-list-layout)), and the **High
Importance** quick filter lists only mail marked high.

### Storage

Messages and attachments that have been opened, fetched ahead for the newest
mail in each folder, or shown in Attachments, are kept on the computer so they open at once and
offline. **Settings → System → Storage** shows what they take up.
**Remove…** clears them all; **Keep downloaded mail** (Always, a year, 90 days
or 30 days) removes older ones a couple of minutes after Hylki starts and
every six hours after. Either way the list of every message stays, so the
message list and search are unchanged, and a removed message is fetched again
when it is opened. Nothing on the server changes. On a POP3 account both clear
only the inbox: mail in its other folders is kept, as it may no longer be on
the server (see [POP3 folders](#pop3-folders)).

**Keep mail cached**, in an account's Syncing settings, downloads every
message of a period ahead of being opened: the last week, month or year, or all
mail. It works on IMAP, JMAP, Microsoft 365 and POP3 accounts, including ones
from GNOME Online Accounts. The default, Newest messages, is the fetch ahead
described above. Trash, Junk and Drafts are left out, and so is OpenPGP mail,
which is only decrypted when opened. **Include attachments** keeps their files
too; a POP3 account always downloads a message whole, so it has no such
switch, and with a period chosen it downloads older mail than the newest 200
its sync lists, back to the period's start. The download runs
in the background once the account's index is complete, newest first, gives way
whenever a message is opened, and waits on a metered connection when Settings
asks to save data there. A server that refuses it, as Gmail does past its daily
limit, is asked again later, after an hour at most. **Keep downloaded mail**
does not remove mail inside an account's period, and **Remove…** clears it,
after which it is downloaded again. Stored as `offline_mail` and
`offline_attachments` in `accounts.toml`.

### Offline and metered connections

Hylki follows the desktop's network status (GNetworkMonitor, through the
network portal in the Flatpak). While there is no network it makes no
connections: the timed mail check, the push channels and Send Later wait, the
Refresh button turns orange, and its tooltip says why. The status bar does not
open by itself, but opened it explains the same. A message sent meanwhile
goes to the Outbox, and what waits there is sent for every kind of account
once the network is back. A server on the computer itself, such as Proton
Mail Bridge on `127.0.0.1`, is still reached. A desktop can report no
network when there is one (a network without a default route); clicking
Refresh then tries the servers anyway for a minute.

**Settings → General → Save data on metered connections**, on by default,
holds back the work done ahead of you while the connection is metered:
downloading the newest messages and attachments, indexing older mail for
search, previews in Attachments, watching folders other than the Inbox, and
fetching sender logos and Gravatar pictures. New mail still arrives, and whatever you open is
fetched. It all resumes once the connection is no longer metered. Stored as
`metered_save_data` in `privacy.toml`.

### Notifications

A new-mail notification opens the message when clicked. When it is about a
single message it also carries up to three buttons. **Mark as Read**,
**Archive**, **Delete** (to Trash, with the usual undo in the window) and
**Mark as Spam** act on the message without raising the window; **Reply**
and **Forward** open the message with the composer started. Settings →
General → Notification Buttons picks any three of the six (Mark as Read,
Archive and Delete to begin with); a notification that sums up several new
messages carries none. Stored as `notification_buttons` in `privacy.toml`.

A new-mail notification shows the sender's face: their contact photo, else
their Gravatar or their domain's icon when those Privacy switches are on, cut
to a circle as in the list. A summary of several messages shows the face of
the newest sender, the one its text names. A face not looked up yet is looked
for for up to four seconds before the notification goes up, which on most
connections takes a fraction of a second. Without one by then the notification
shows the domain's icon when one is stored, else the app's icon. With **Show
sender and subject** off it shows the app's icon. Outside the Flatpak the
picture is kept in `~/.cache/hylki/notifications/` for the desktop to read,
the newest 32 at most.

**Settings → General → Sound for new mail** plays a sound with each new-mail
notification. It is off until switched on. **Sound** picks one of GNOME's four
alert sounds (Click, Hum, String and Swing, built into Hylki) or **Custom
File**, which adds a **Choose…** button for a file of your own (any format
GStreamer can play, such as WAV, MP3, OGG or FLAC). Picking a sound plays it,
and so does the play button. A custom file is copied to
`~/.local/share/hylki/notification-sound/`, so the original can be moved or
deleted; the choice is stored in `sound.toml`. The desktop's own sound theme
is not offered: the Flatpak cannot read the host's sounds. Several accounts
receiving mail at once play the sound once. Like the notification, the sound
comes only while the window is in the background or closed: GNOME shows no
notification for the app in front. **Also play while Hylki is in front**
plays it then as well, without a notification. GNOME's own Alert Sound
setting has no say over it, None included. In a native install it is not
played while Do Not Disturb is on; the Flatpak cannot see Do Not Disturb, which the
desktop does not share with sandboxed apps. The desktop may play a sound of
its own for the notification as well; GNOME Settings → Notifications → Hylki →
Sound Alerts turns that one off.

#### Verification codes

A new message that delivers a one-time sign-in code ("Your verification code
is 482913", "Ihr Bestätigungscode lautet: 482913") has the code in its
notification, under the sender, and a **Copy Code** button in front of the
other buttons, taking the place of the third. With **Show sender and subject**
off the code is not shown, since GNOME draws notifications on the lock screen,
but the button is still there. When the code is only in the body, which
arrives a moment after the notification, the notification is posted again
with it, without a second sound. A notification that sums up several new
messages carries no code.

The message itself shows the code in a banner above it, with a **Copy Code**
button, for a day after it arrived.

The code is found on the computer, from the text already downloaded; nothing
is sent anywhere. A value counts when a label is bound to it ("code:", "is
your verification code", "enter the following code"), or when it stands near
enough words about signing in. Order and tracking numbers, amounts, postcodes,
phone numbers, dates and links are ruled out where they stand, so a code
elsewhere in the same message is still found. Grouped digits ("482 913") are
joined. Letters-only codes count only right after a label.

**Settings → General → Verification Codes** turns this off, and says what
copying from a notification does to the message afterwards: nothing (the
default), mark it as read, or move it to Trash (with the usual undo in the
window).

**Always notify about codes**, on by default, keeps the notification for mail
with a code when **Settings → General → Desktop notifications** is off. Only
mail with a code is notified then, with **Copy Code** as its only button and
without the new-mail sound; **Show sender and subject** still applies. When
the code is only in the body, the notification comes once the body is in,
for mail that arrived up to 15 minutes before and is still unread. With the
window in front there is none; the reader's banner shows the code. **Ignore senders** takes addresses and domains, separated by commas;
a domain covers its subdomains. Stored as `[verification_codes]` in
`privacy.toml`.

GNOME gives the clipboard only to the program whose window has the keyboard,
so **Copy Code** in a notification takes the keyboard for a moment to copy the
code, says **Code copied** in a pill at the top of the screen, and gives the
keyboard back to the window you were in; the main window stays where it was.
Should the desktop not let it have the keyboard, the pill stays for ten
seconds with the code and a **Copy** button, and a click on it copies the code.

### The status bar

Errors, and the console when **Settings → System → Console mode** is on, open
in a bar at the bottom of the window. **Settings → System → Status bar** puts
it at the top instead. <kbd>Ctrl+Shift+S</kbd>, or a long press on Refresh,
shows or hides it. Its buttons are, from the left, **Export log** (while the
console is open), the console, and the bar's own toggle. Stored as
`status_bar_top` in `privacy.toml`.

#### The send log

The console holds only what happened since Hylki started. What happens to
each message written is also kept in `send-log.tsv` in Hylki's data folder
(`~/.local/share/hylki/`, or `~/.var/app/co.hyprlab.Hylki/data/hylki/` in
the Flatpak), readable by you alone: Send pressed, Undo Send, sent, not
sent and why, held in the Outbox, discarded, and where the copy of a sent
message went. Each line has the time, the account, what happened, the
subject and the recipients. The file is cut back to its newest half when
it passes 512 KB. **Export log** includes its last 30 days, without
subjects and with addresses shortened to their domain.

### Updates

The Flatpak, the AppImage and the RPM and DEB packages from
hylki.hyprlab.co say when a newer version is out with a button: in the account rail, above
Settings; in the classic sidebar, a round one at the bottom right (an icon
row once the sidebar is collapsed). No dialog opens by itself. The button
opens a dialog with
**Update**, **Later** (the button stays) or **Skip This Version** (the
button goes until a newer version; **Check for Updates…** still offers that
one). **Release Notes** opens the version's release page. A build from
source, or a distribution's own package, never looks.

- **Flatpak:** the Flatpak portal watches the installed app and looks at
  the repository every 30 minutes. **Update** installs the newer build, and
  **Restart Now** starts it. The first time, the desktop asks whether Hylki
  may update itself; the answer is kept under the app's permissions in
  GNOME Settings. When GNOME
  Software has already installed it in the background, the dialog only
  offers the restart. An update that needs a new permission cannot be
  installed this way, and the dialog says to use Software or
  `flatpak update` instead. The portal reports builds, not version numbers,
  so its own reports name none. **Check for Updates…** does not wait for
  the portal: it compares the running build's commit (`/.flatpak-info`)
  with the one in the repository's summary, and reads the version from the
  apt repository, which every release publishes alongside the Flatpak.
- **AppImage:** once a day, Hylki reads the header of its channel's
  `.zsync` file, the same file AppImageUpdate reads, and compares the
  newest AppImage's SHA-1 with its own. **Update** downloads the new
  AppImage next to the old one as a hidden `.update` file, checks its length
  and SHA-1, and renames it over the old file, which needs write access to
  its folder. **Restart Now** starts it.
- **RPM and DEB:** once a day, Hylki reads the package index of each
  repository that dnf or apt has turned on (`/etc/yum.repos.d/hylki*.repo`,
  `/etc/apt/sources.list.d/hylki*.sources`), so a beta repository that is
  on counts too. Installing needs the administrator, so the dialog gives the
  command to run (`sudo dnf upgrade --refresh hylki`, or
  `sudo apt update && sudo apt install --only-upgrade hylki`) with
  **Copy Command**. GNOME Software installs it as well.

The burger menu shows **Check for Updates…**, and **Update Available…**,
**Updating…** or **Restart to Update…** while an update is pending. The
download's dialog can be hidden, and the button brings it back; when an
update has installed, the button says **Restart to Update**.
**Restart Now** stays unavailable while a message is being written.
**Settings → System → Check for updates** turns the daily check and the
button off; **Check for Updates…** still works. Stored as `update-checks`
in `~/.config/hylki/`, and a skipped version as `update-skipped`.

## Privacy

Hylki collects no telemetry and sends no analytics. Remote content in messages is
blocked by default to defeat tracking pixels. The only request Hylki makes
of its own server is the daily update check (see [Updates](#updates)), which
sends nothing but the request itself and can be turned off. Passwords and OAuth refresh tokens
live in the system keyring (secret-service), with an encrypted copy in Hylki's
own keychain, never in plain files.

**Where things live.** Settings are TOML files in `~/.config/hylki/`
(`accounts.toml`, `privacy.toml`, `filters.toml`, `tags.toml` and friends), the
mail index and cached messages in `~/.local/share/hylki/cache.db`, the web
views' caches and [Holo Mode](#holo-mode)'s scenes in `~/.cache/hylki/`, and account pictures in
`~/.local/share/avatars/`. A Flatpak install keeps the same layout under
`~/.var/app/co.hyprlab.Hylki/`. Nothing else on the computer is written to, and
`./uninstall.sh --purge` (or removing those directories) takes it all away.

Passwords and tokens are never in those files: they go to the system keyring
through the Secret Service. Decrypted OpenPGP messages are never cached at all.

**Hylki's keychain.** Every password, token and key Hylki puts in the system
keyring is also copied into an encrypted file,
`~/.local/share/hylki/keyrings/hylki.keyring`. Its own key is the entry
`keychain-key` in the system keyring, so the file, or a backup of it, is
unreadable without that keyring. The calendar and contact passwords Evolution
Data Server reads are not in it. The system keyring is still what Hylki goes
by, and the file is brought in step whenever a secret is read or saved, so
this version, an earlier one and the beta can be used on the same accounts.
The copy is there for a later version to take the passwords out of the system
keyring, where every app with access to it can read them; this version does
not protect them any further yet. When the file's key is lost, for example
because the login keyring was reset, Hylki puts the file aside as
`hylki.keyring.unreadable-…` and starts a new one at the next password it
reads or saves. The file can be deleted at any time.

**Settings → Privacy → Encrypt stored mail** encrypts the mail cache. It is
off by default. `cache.db` holds the message list, every message and
attachment that was opened or kept offline, the Outbox and the addresses
collected from mail, mail that a local bridge decrypted from end-to-end
encryption included. With the switch on, it is a SQLCipher 4 database
(AES-256, with an HMAC on every page) under a random 256-bit key, made the
first time and kept in the keyring as `cache-key` beside the passwords. A copy
of the file, or a backup of it, is unreadable without that keyring. Reads from
an encrypted cache are a little slower.

The switch takes effect at the next start. The cache is then encrypted in
place: an encrypted copy is made and checked against the original table by
table, and only then takes its place, so a failure leaves the original as it
was. A window shows how far it has got; it takes about a minute for every
2 GB, and quitting from it leaves the cache as it was. The unencrypted file is
then deleted, but as with any deleted file, the disk may keep its old blocks
until they are written over. Turning the switch off decrypts the cache the
same way at the next start.

Versions before 1.48.0-beta.3 cannot open an encrypted cache, and fail to
load mail. Before going back to one, turn **Encrypt stored mail** off and
restart Hylki once, which decrypts the cache. Otherwise delete
`~/.local/share/hylki/cache.db` (in the Flatpak,
`~/.var/app/co.hyprlab.Hylki/data/hylki/cache.db`), and the mail is downloaded
again.

An encrypted cache is never opened unencrypted instead. A window says so when
the keyring is slow to answer. When it is locked, or has not answered within a
minute and a half, holds no key, or holds one that does not open the cache,
Hylki asks before its window opens: **Try Again**, **Quit**, or **Reset
Cache…**, which deletes the cache and downloads the mail again. Mail that
exists only on this computer is then lost: a POP3 account's mail, and unsent
mail in the Outbox. When the keyring cannot be reached at all, **Store
Unencrypted…** takes the place of the reset: it turns the switch off and
deletes the encrypted cache it cannot open. The switch is stored as the
one-line file `cache-encryption` in `~/.config/hylki/`. The demo (`HYLKI_DEMO`)
never opens the cache and asks nothing.

**Settings → Backup → Export settings** writes a file only you can
read. It carries no passwords or tokens, and no OAuth client secret either:
importing it on the same computer keeps the secret already there, and on
another one, an account with its own OAuth client needs the secret typed in
again.

**Remote content** is loaded for one message by **Load** in the bar above
it, **Show Remote Content** in its right-click menu or <kbd>Ctrl+I</kbd>, the
key Evolution uses; the menu entry is there when Settings hides the bar.
Once allowed for a message, it is fetched by Hylki itself, with
no cookies and no Referer, and kept in `~/.cache/hylki/remote/` for a week, up
to 2 GB, so a message shown again does not fetch it again. **Settings →
Privacy → Pre-load remote content for the next messages** fetches it for the next
three rows in the list, and the one before, while a message is read: only
for mail whose remote content would load anyway, and not on a metered
connection when Settings asks to save data there. It is off by default,
because a sender's tracking pixel then reports a message as opened before you
open it. Stored as `remote_ahead` in `privacy.toml`.

**Links in messages** lose their tracking tags (`utm_source` and the other
`utm_` tags, `fbclid`, `gclid`, `mc_eid` and similar) before the browser opens
them, and **Copy Link Address** copies them without. A link wrapped by a
redirector that logs the click, such as Google's `/url` or Facebook's
`l.php`, opens at the address it carries, when that address is written in the
link itself; nothing is looked up to find it. Outlook Safe Links stay as they
are, because Microsoft Defender checks the address when the link is clicked.
**Settings → Privacy → Remove trackers from links** turns this off. Stored as
`clean_links` in `privacy.toml`.

The reader and the composer never look up the addresses of a message's links
ahead of a click (DNS prefetching), which would tell the sender's DNS server
that the message was opened.

**Attachments that are programs or scripts**, such as `.desktop`, `.sh`,
`.AppImage`, `.jar` or `.exe` files, or a file whose first bytes say it is
one whatever its name, are asked about before they open: opening one can run
it.

**Read receipts** are sent only when you press **Send Receipt**, unless
**Settings → Privacy → Send read receipts** is **Always**. See
[Read receipts](#read-receipts).

**Grammar checking** is off until switched on in Settings → Composing.
Harper and LanguageTool, once downloaded there, check on this computer and
send nothing. With a LanguageTool server chosen instead, what you write in
the composer goes to that server as you type, without the quote or the
signature. See [Grammar checking](#grammar-checking).

**Translation** is off until a service is chosen in Settings → Translation.
After that, a message's text goes to that service only when you press
Translate on it, and encrypted messages never do. See
[Translating messages](#translating-messages).
