# Changelog

## 2.3.0-beta.6 — 2026-12-24

An .ics file's events are shown before they are imported, calendars can have
an alias, and Recently Read can have a button above the message list. A forged
message can no longer replace a contact's encryption key, and the badge for
the sender's authenticity judges signatures and DMARC records better.

- **New: a Recently Read button above the messages** (#824, requested by
  3v1n0). **Settings → Message List → Show Recently Read button** puts one
  beside the search button, so the last messages read are at hand when none is
  open too. It is off by default.
- **New: see what an .ics file holds before importing it** (#862, requested by
  rsx-xp). The import dialog now shows each event's title, time and place, and
  how often it repeats. A file with one event shows its description too.
- **New: give a calendar an alias** (#878, requested by c-s-1). Right-click a
  calendar or a task list and choose **Set Alias…** to have Hylki show a name
  of your own for it, in the lists and wherever a calendar is picked. The
  server keeps its own name.
- **Fix: calendars of different accounts under one heading** (#878, reported
  by c-s-1). Accounts that sign in with the same user name were listed as one,
  as with DavMail. Each now has a heading of its own: the name given to the
  account, or the user name with the server or its address where several
  accounts share it. Settings and the calendar pickers use the same names.
- **Fix: printing that failed said nothing** (#875, reported by
  johanneskoester). When a message or an attachment cannot be printed, a
  dialog now says so with the reason, which is in the log too.
- **Fix: a tag on a reply just sent was lost** (#873, reported by amadeusp).
  A tag or a star given to a reply in its conversation before its copy was
  back from Sent did not reach the server. It now goes to the copy once that
  arrives.
- **Fix: your own picture on a conversation you answered.** With **Show your
  own replies in the message list** on, a reply put your account's picture on
  the conversation's row. The row now keeps the picture of the other person
  who wrote last. With **Show all senders** off, the row names only who wrote
  last and still shows their picture.
- **Fix: a click beside a previewed attachment zoomed it** (#874, reported by
  johanneskoester). A click on the dimmed area now closes the preview. One on
  the picture or page still zooms.
- **Fix: choosing a calendar closed the New Event popover** (#863, reported by
  rsx-xp). Picking a calendar with a long name made the popover grow, and it
  closed with no event made. It now keeps its size.
- **Fix: some .ics files could not be imported into a Google calendar** (#865,
  reported by rsx-xp). A file whose event has properties with nothing in them
  (`RRULE:`, `GEO:`) was refused with "HTTP error code 400 (Bad Request)".
  Hylki now leaves empty and unreadable lines out. A file holding a task
  beside its events also imports: the events go in, and the task is left out.
- **Fix: a forged message could replace a contact's encryption key.** With
  **Send your key with your mail** on, Hylki learns other people's OpenPGP keys
  from their mail when the mail server says the sender is genuine. If your
  provider adds no such report, a forger could write one, and your mail to that
  contact could then be encrypted to the forger's key. A key is now learned
  only on the word of a server Hylki knows to check your mail. **Keys learned
  from mail so far are kept but marked as not confirmed**: they no longer turn
  Encrypt on by themselves when you start a message, and Hylki asks once before
  encrypting to one. A key is confirmed when that person's next checked mail
  carries it. Your own keyring and keys found by looking up an address are not
  affected. Versions 1.49.0 to 2.2.0 could learn a forged key. See
  [Keys learned before Hylki 2.3.0](docs/DOCUMENTATION.md#keys-learned-before-hylki-230).
- **Fix: Hylki could quit when every display went away** (PR #872 by Edwin
  Krisnha). On Wayland, closing the lid or unplugging the only monitor could
  crash WebKitGTK, which draws the messages, and Hylki with it. It depended on
  timing, so it did not happen every time.
- **Fix: "Sender not verified" on mail that was signed properly** (PR #867 by
  inryoku). A message signed by both its sender and a mailing service could show
  that badge, depending on which signature the mail server listed last. Any
  signature by the sender's own domain now counts, and the badge's details list
  each one with its result. A result written with spaces, like `dmarc = pass`,
  is read too. Mail Hylki has already checked keeps its badge until it is
  downloaded again. What each badge means is in
  [Sender authentication](docs/DOCUMENTATION.md#sender-authentication)
  (PR #866 by inryoku).
- **Fix: "Possible forgery" on mail from a domain with a broken DMARC record**
  (PR #868 by inryoku). The mail server reports that as an error, not as a
  failed check. The other checks now decide which badge the message gets, and a
  check that really failed still shows the red warning.
- **Fix: unrelated senders under one suffix counted as the same** (PR #869 by
  inryoku). Schools under `ed.jp`, say, or sites under `github.io` were treated
  as one sender, so a signature from one could verify mail from another. Hylki
  now tells domains apart by the public suffix list, as browsers do.

- **Translations:** German (PR #871 by Samuel Edlmeier), Brazilian Portuguese
  (PR #870 by Sobeitnow) and Simplified Chinese (PR #876 by lancelee25), 3250
  of 3259 strings translated each.

## 2.3.0-beta.5 — 2026-12-23

The shortcuts held with Ctrl or Alt can be changed too, Recently Read opens
with Ctrl+H, and folders open again through DavMail.

- **New: change the shortcuts held with Ctrl or Alt too.** **Settings → System
  → Customize Shortcuts** covered the single keys only. An action can now also
  have a key held with <kbd>Ctrl</kbd> or <kbd>Alt</kbd>, or a function key,
  and actions like Focus Mode, Print and the command palette are in the list.
  Give **Archive** <kbd>Ctrl+E</kbd>, say. These work with single-key shortcuts
  off as well. Copy, paste, undo, Quit and the composer's own keys stay as they
  are.
- **New: Recently Read opens with <kbd>Ctrl+H</kbd>** (#824, requested by
  3v1n0), as history does in a browser. <kbd>Ctrl+Shift+Tab</kbd> still works.
- **New: the reply keys work in a message's own window.** <kbd>Ctrl+R</kbd>,
  <kbd>Ctrl+Shift+R</kbd> and <kbd>Ctrl+N</kbd> did nothing there.
- **Fix: folders and messages did not open through DavMail** (#846, reported by
  johanneskoester). With DavMail's keepalive on, a folder of more than 500
  messages, or a large message that was slow to load, gave "the server's reply
  could not be read".

- **Translations:** German (PR #860 by Samuel Edlmeier) and Brazilian
  Portuguese (PR #861 by Sobeitnow), 3234 of 3250 strings translated each.

## 2.3.0-beta.4 — 2026-12-23

Mail files imported into any account, old messages moved to Trash by age, and
messages opened in one window by default. AI agents can save attachments and
move mail between accounts. Fixes for passphrases on KDE, names in replies,
downloads that were never removed, and fonts in the Flatpak.

- **New: agents can save attachments as files** (#848, requested by
  remiceres). An AI agent connected over MCP could only read a PDF's text. One
  allowed to read attachments can now also save the file as it was sent. It goes
  to a folder of Hylki's own, where the agent moves it from, and is deleted after
  a day.
- **New: agents can move mail between accounts** (#849, requested by
  remiceres). An AI agent connected over MCP can file a message from one
  account into a folder of another when **Move and archive** is on for both in
  **Settings → MCP**. The original goes to its own account's Trash, and Undo
  brings it back. Microsoft 365 and POP3 accounts can be moved from but not
  into.
- **New: delete a folder's old messages** (#842, requested by c-s-1).
  Right-click the Inbox or a folder of your own and choose **Delete Old
  Messages…** to have mail past a number of days, weeks, months or years move
  to Trash, just once or, with **Delete automatically** on, from then on. The
  dialog says how many messages would go now, and starred messages stay. It
  works on every kind of account, POP3 and On This Computer included.
- **New: import mail files into any account.** **Main Menu → Import Mail…**
  takes `.eml`, `.msg` and mbox files, Maildir trees and folders of message
  files, and asks which account and folder they go to, or keeps the folders
  they came in. Dates and read, starred and replied marks are kept, and a
  message the folder already holds is left out. A message file opens in its
  own window as before, and its **Copy To…** button is now **Import…**, with
  every account that takes mail in the list.

- **Changed: messages open in one window by default.** Opening a second
  message adds it to the window of the first, with a sidebar that lists them.
  This is now on for everyone; **Settings → Reading → Open messages in one
  window** switches it off. Switching it on brings the message windows already
  open into one.
- **Faster: syncing big folders** (PR #855 by inryoku). Saving a folder's
  message list again is about 30 times faster: 60,000 messages took almost 6
  seconds in a test and now take 0.2. While that ran nothing else could be
  saved, so another folder's unread count could be lost.

- **Fix: Junk and Trash never emptied themselves on POP3 accounts.** **Empty
  Junk automatically** and **Empty Trash automatically** could be set but did
  nothing. They now erase that mail, from the server too, once it has been in
  the folder for the days you chose. Mail already there counts from the first
  check after this update.
- **Fix: messages ignored your font settings in the Flatpak** (#859, reported
  by macthecadillac). The reader and the composer now use the fonts chosen in
  `~/.config/fontconfig`, as the rest of the window can. The system-wide
  `/etc/fonts/local.conf` is still out of a Flatpak's reach.
- **Fix: a renamed folder showed an empty list.** Renaming the open folder
  could leave its message list blank until another folder was opened,
  most often in On This Computer. The mail was still there.
- **Fix: replies and the reader lost people's names** (PR #857 by glemco). A
  message's To, Cc and Bcc showed addresses alone, and **Reply** and **Reply
  All** addressed people without their names. Both now say
  `Name <address>`, "Doe, Jane" included. Mail already in the list gets its
  names when its folder syncs again. A filter rule whose **Recipients
  contains** some text now finds it in the names too.
- **Fix: message windows stayed above the main window.** A message in a
  window of its own, or the list of a big mbox file, could not go behind the
  main window. They are now independent windows.
- **Fix: the first account had no name in Move To and Copy To.** With several
  accounts, the folders at the top of the list had no heading.
- **Fix: Keep downloaded mail removed nothing** (PR #854 by inryoku). With a
  limit chosen in **Settings → System → Storage** and every account on Newest
  messages, the cleanup failed each time. It now works, so the first one, a
  couple of minutes after Hylki starts, may remove a lot of old downloads at
  once; they are fetched again when opened. When the account list cannot be
  read, nothing is removed.
- **Fix: removing downloads could lose POP3 mail for good.** Mail filed into
  Archive, Trash or another folder of a POP3 account stays there after the
  server drops it, so the download may be the only copy. **Keep downloaded
  mail** and **Remove…** in **Settings → System → Storage** now leave those
  folders alone and clear only the account's inbox.
- **Fix: five GTK warnings in the log at every start** (PR #856 by inryoku).
  Hylki asked for pages before they were there. Nothing looked wrong on
  screen.
- **Fix: Contacts in the launcher's menu opened the mail.** With Hylki closed,
  **Contacts** in the app icon's right-click menu, or `hylki --contacts`,
  started on All Inboxes. It now starts on Contacts.
- **Fix: no passphrase prompt on KDE and other desktops** (#847, reported by
  c-s-1). In the Flatpak, with no gpg-agent running on the computer, the
  agent's own prompt needs GNOME Shell and failed without it, so mail
  encrypted to a key or certificate with a passphrase stayed shut and nothing
  could be signed. Hylki now asks in a window of its own when gpg-agent
  cannot, for S/MIME and OpenPGP. The window can remember the passphrase in
  the keyring, and **Settings → Encryption** has **Forget Passphrase** beside
  such a key.
- **Fix: a cancelled passphrase asked for again and again when sending**
  (#847). Cancelling the prompt for the key to sign a message with brought it
  back twice. The message now goes back to its composer at once, and a mail
  merge stops.
- **Fix: the Mail Merge dialog ran off the bottom of the screen** (#447). On a
  small screen, choosing a file made the dialog grow past the bottom edge and
  took its Send button along. It now stays inside its window: it opens
  centred again when it needs more room, and what still does not fit scrolls
  above the buttons.
- **Fix: the wrong reason for encrypted mail that would not open** (#847,
  reported by c-s-1). A message encrypted to several people was called
  "Encrypted to a certificate you do not have" when your certificate had
  failed for another reason, such as a wrong passphrase. OpenPGP mail said
  the key was not in your keyring after a wrong passphrase too.
- **Fix: gpg in a terminal failing after Hylki was used** (#847, reported by
  c-s-1). A gpg-agent the Flatpak started for itself went on running after
  Hylki quit and answered the computer's gpg without a way to ask for
  passphrases. It is stopped when Hylki quits, with the other GnuPG services
  that kept the Flatpak running, and so is the one Hylki checks S/MIME
  signatures with, outside the Flatpak too.

- **Translations:** Portuguese and Brazilian Portuguese (PR #852 by Paulo
  Fino), 3186 of 3241 strings translated each; French (PR #853 by
  frenchy82), 3186 of 3241; Spanish (PR #858 by Miguel Angel Nieto), 3225 of
  3241.

## 2.3.0-beta.3 — 2026-12-21

S/MIME mail read and encrypted, a file's versions grouped in Attachments,
mail marked as read on its way to Trash, and passwords copied into a keychain
of Hylki's own. Fixes for S/MIME signing, calendars listed twice, and
passwords on Fedora 45.

- **New: read encrypted and signed S/MIME mail** (#847, requested by
  c-s-1). A message encrypted to your certificate is decrypted when you
  open it, and gpg-agent asks for the passphrase then. The signature on a
  signed message is checked and shown beside the sender, as OpenPGP's is:
  valid, altered, by a certificate that has expired, was revoked or is not
  trusted, or by somebody other than the sender. Text that was wrapped up
  with its signature, which used to arrive as a `smime.p7m` file, is shown.
  The certificate authorities your system trusts for email are trusted,
  beside those in gpgsm's `trustlist.txt`.
- **New: encrypt mail with S/MIME** (#847, requested by c-s-1). The menu
  beside Send has Encrypt with S/MIME when you have a certificate for the
  address you write from, and an answer to an encrypted message starts with
  it on. Recipients' certificates come from the signed mail they sent you,
  and the lock on each recipient says whether there is one. A message that
  cannot be encrypted to everyone is not sent until you say what to do. The
  copy in Sent and drafts are encrypted too; the subject is not. Bcc
  recipients each get a message of their own, as S/MIME would show the others
  who they are.
- **New: encrypt with S/MIME when possible** (#847, requested by c-s-1). With
  this on in the account's settings, a message is encrypted whenever
  everyone it goes to has a certificate.
- **New: find S/MIME certificates in a directory** (#847, requested by
  c-s-1). An account can have the address of its organization's LDAP
  directory, which is asked for recipients whose certificate is missing.
- **New: see other people's S/MIME certificates** (#847, requested by c-s-1).
  Settings → Encryption lists them, and a contact's page shows theirs.
- **New: mark mail as read when it goes to Trash** (PR #850 by Gabriele
  Monaco). With **Settings → Reading → Mark as read when moved to Trash** on,
  unread mail is marked read on its way to Trash, whether you delete it, drag
  it there or move it to another account, or a filter, a blocked sender or an
  AI assistant puts it there. Undo brings it back unread. Drafts are left as
  they are. It is off by default.
- **New: file versions in Attachments** (#841, requested by johanneskoester).
  A file sent back and forth in a conversation, changed each time, can show
  once, as its newest version, with the number of versions on it. The list
  folds them out under it, and the preview steps from one to the next, with
  who sent each and when. Turn it on with **Group file versions**
  by the sort order; it is off by default.

- **Passwords are also kept in a keychain of Hylki's own** (#829, PR #839 by
  Guillaume Fourrier). Each password, sign-in token and key Hylki has in the
  system keyring is copied into an encrypted file, whose own key is in the
  keyring. The keyring still holds them all and is what Hylki goes by, so
  nothing changes in use, and an earlier version or the beta can be run on
  the same accounts. It prepares for a later version that takes the
  passwords out of the keyring, where every app with access to it can read
  them.

- **Fix: an encrypted message in the Outbox opened empty.** Editing one now
  decrypts it first, with OpenPGP as well.
- **Fix: a password now and then not read or not saved on Fedora 45.** The
  keyring service Fedora 45 came with fails about one request in 200.
  Hylki tries such a request a second time. Updating Fedora fixes the
  service itself.
- **Fix: signing with S/MIME said there was no certificate when there was
  one** (#843, reported by c-s-1). With GnuPG's newer key storage, a
  certificate that has the address only in its subject was not found. Hylki
  now picks the certificate for the From address itself: one meant for
  signing, still valid and the last to expire, so a renewed certificate
  beside the old one no longer stops the message. An address that is only
  part of the certificate's address no longer counts as a match.
- **Fix: S/MIME errors name the problem** (#844, requested by c-s-1). A
  certificate without its private key and a missing issuer certificate have
  messages of their own. A revocation check that fails for lack of a
  certificate no longer stops the message, as one that fails for lack of a
  connection already did not; a revoked certificate is still refused.
  gpgsm's last line is in the exported log.
- **Fix: Google calendars listed twice** (#845, reported by
  johanneskoester). An account set up both in GNOME Online Accounts and in
  Evolution, or added here as a CalDAV account as well, showed every
  calendar and task list twice. Hylki now asks once whether to show them
  once or twice. Shown once, a calendar only one of the two has stays.
  The switches in **Settings → Accounts → Calendars** change it later.
- **Fix: files inside an OpenPGP-encrypted message** are listed on
  Microsoft 365, JMAP, POP3 and On This Computer too. Only IMAP accounts
  looked inside; the others listed the encrypted file itself.

- **Translations:** German (PR #851 by Samuel Edlmeier), 3122 of 3186 strings
  translated.

## 2.3.0-beta.2 — 2026-12-20

Messages opened in one window with a sidebar, list actions that can stay on
show and sit beside the text, and typed web addresses made into links. Fixes
for the list shaking under a held scrollbar, the composer's dark flash,
Reply All to some mailing lists, and Reader View showing hidden text.

- **New: typed web addresses become links.** An address starting with
  `http://`, `https://` or `www.` typed in a rich text message or a
  signature becomes a link at the next space or <kbd>Return</kbd>, or when
  the message is sent. <kbd>Ctrl+Z</kbd> right after takes the link off and
  keeps the address. Right-clicking a link has **Open Link**, **Copy Link
  Address** and **Remove Link**, and <kbd>Ctrl</kbd> and a click opens it.
- **New: open messages in one window** (#835, requested by doodoobug-dot).
  With **Settings → Reading → Open messages in one window** on, messages
  opened from the list share a window instead of having one each, and a
  sidebar switches between them once there are two. <kbd>Ctrl+Tab</kbd> and
  <kbd>Ctrl+Shift+Tab</kbd> go to the next and the one before,
  <kbd>Alt+1</kbd> to <kbd>Alt+9</kbd> to one by its place,
  <kbd>Ctrl+W</kbd> closes the message on show and <kbd>F9</kbd> hides the
  sidebar. The window can go behind the main one. It is off by default.
- **New: the message list's actions can stay on show, and sit beside the
  text** (#838, requested by c-s-1). **Settings → Message List → Hover
  Actions** is now **Actions**. With **Only on hover** off, every row shows
  its buttons all the time. **Position** puts them under the text as before,
  or at the left or right of the row, where they slide open beside the text
  instead of making the row taller. A new install has them at the right; an
  update keeps them under the text until the setting is changed.

- **Changed: a new install has no New Message button in the sidebar.** The
  **+** in the message list's header starts a new message. An install from
  before keeps its button as it was; **Settings → Sidebar → Show New Message
  button** switches it either way.

- **Fix: Reply All left out some mailing lists** (#836). A list that puts its own
  address in From, with the author in Reply-To, was taken for the sender and
  dropped, so the answer went to the author alone. The list is now in Cc.
- **Fix: the message body flashed dark as the composer opened** (#831,
  reported by samuel-edlmeier). The text area faded in before its first
  frame was drawn and showed black for a moment, longer on slower machines.
  It now fades in once the text has been drawn. The first preview of a
  Markdown or HTML message flashed the same way and no longer does.
- **Fix: Add CalDAV Account… opened Settings without a close button** (#830,
  reported by samuel-edlmeier). Chosen in the calendar before **Settings →
  Accounts** had been shown, it showed the list of accounts instead of the
  form, and leaving the page asked to save an account that could not be seen.
  The form now opens, with its back and close buttons. Settings closed on
  such a form opens on the list again, not on the form under a second header.
- **Fix: the list shook while its scrollbar was held** (#832, reported by
  samuel-edlmeier). In a long list the rows jumped up and down for as long
  as the scrollbar was held still. The month shown beside it could also be
  one the list was not at.
- **Fix: Reader View showed text the message hides** (#826, reported by
  rsx-xp). Text a message sets at a zero font size, which it never shows,
  appeared in Reader View: in one booking confirmation, stray `%%=` and
  `=%%` between the details of the stay. Reader View now leaves it out, as
  the message's own layout does.
- **Fix: the sidebar changed width while Attachments loaded** (#840,
  reported by johanneskoester). Beside the account rail, the sidebar grew
  and shrank with the number in "Indexing N messages…" at its foot. That
  status now has a line of its own above the count.

- **Translations:** Italian (PR #837 by Gabriele Monaco), reviewed
  throughout, 2812 of 3111 strings translated.

## 2.3.0-beta.1 — 2026-12-18

Back, forward and Ctrl+Tab through the messages read, replies as a tree in the
one-line list, Ctrl+T to switch conversation grouping, find in the composer,
and compose windows that keep their size. All Inboxes opens with every
account at launch and comes back whole after a reconnect.

- **New: compose windows keep their size** (#828, requested by c-s-1). A
  compose window opens at the size the last one was given, maximized if
  that one was, instead of the same size every time.
- **New: go back to the message you were reading** (#824, requested by
  3v1n0). <kbd>Alt+←</kbd> and <kbd>Alt+→</kbd>, and the mouse's back and
  forward buttons, step back and forward through the messages read, each in
  the list it was read in. <kbd>Ctrl+Tab</kbd> switches to the message read
  before and back again, so a message opened from a notification is one key
  away from the one it interrupted. <kbd>Ctrl+Shift+Tab</kbd> (<kbd>g</kbd>
  <kbd>h</kbd> with Gmail keys) and the command palette open **Recently
  Read**, the last twelve. A **Go Back** button, its right-click opening the
  same list, can be added in **Settings → Appearance → Toolbar**.
- **New: replies as a tree in the one-line list** (#820, requested by
  glemco). An opened-out conversation puts each reply under the message it
  answers, set in a step per level, so the replies to each patch of a
  series sit under that patch. An arrow before a reply's subject folds its
  replies away and opens them again; <kbd>→</kbd> and <kbd>←</kbd> do the
  same with the list focused. Clicking a reply that has replies opens it in
  the reader with them and no others. <kbd>*</kbd> opens out every
  conversation in the list and <kbd>\</kbd> folds them all. **Settings →
  Conversations → Show replies as a tree** is on by default; cards keep
  time order.
- **New: switch conversation grouping with a key** (PR #834 by Gabriele
  Monaco). <kbd>Ctrl+T</kbd>, or the command palette, lists every message
  separately and groups them by conversation again, as **Settings →
  Conversations → Group messages by conversation** does. The list keeps the
  open message in view instead of going back to the top: a reply's
  conversation opens when the list is grouped, and the reply itself when it
  is not.
- **New: find in the message you are writing** (#825, requested by 3v1n0).
  <kbd>Ctrl+F</kbd> in the composer, inline or in its own window, opens a
  find bar above the text instead of the message list's search. Matches are
  marked as in the reader, case ignored, starting from the cursor;
  <kbd>Enter</kbd> goes to the next one. <kbd>Esc</kbd> closes the bar and
  leaves the match selected. Markdown and HTML messages are searched too.

- **Fix: All Inboxes opened with some accounts missing** (PR #833 by
  inryoku). At launch the list could open on the first account to report and
  fill in the others seconds later, moving the rows about. It now opens with
  the cached mail of every account.
- **Fix: the open folder was lost when the accounts reconnected** (#833).
  After an account was saved, removed or switched on or off, or instant new
  mail was switched, All Inboxes filled in one account at a time. With the
  account rail, an account's own folder stayed empty for eight seconds and
  then gave way to All Inboxes. The view now comes back as it was. When its
  account is gone, All Inboxes opens at once.
- **Fix: the cache was checked and cleaned each time it was opened** (PR #833
  by inryoku). This read the whole message list once for every account at
  launch and again while the app ran. It is now done once per launch.

## 2.2.0 — 2026-12-17

Everything from 2.2.0-beta.1 to 2.2.0-beta.8. A task panel with the task
lists of Google Tasks, Microsoft To Do, CalDAV and this computer, and tasks
in the calendar's views; single-key shortcuts that can be changed; replies
that move their conversation up the list; an emoji or a symbol for a smart
folder and Color or One Color in every emoji chooser; Settings → Encryption
with key details, and keys `sq` authenticates trusted. Declined meetings are
struck through, a meeting is organized by its calendar's account, and new
mail reaches the list with the tray number. Security fixes: connections
outside IMAP, POP3 and SMTP no longer trust a distrusted certificate
authority, a removed account's last message can no longer land on the
account in its place, a long one-line message can no longer stop the
window, and the libraries Hylki uses carry their own fixes. Czech is a new
language.

- **New: an emoji or a symbol for a smart folder** (#821, requested by
  3v1n0). The smart folder editor has an **Icon** row with **Emoji…** and
  **Symbol…**; the choice takes the place of the folder icon in the sidebar
  and in **Settings → Smart Folders**, so smart folders can be told apart
  when the sidebar is collapsed to icons. **Symbol…** offers 73 of the
  symbolic icons Hylki carries. The choosers are built only when opened:
  the symbol grid is dropped as soon as it closes, and the emoji chooser and
  its glyphs about ten seconds after the editor closes. Stored as `emoji`
  and `icon` in `smart_folders.toml`.

- **New: Color or One Color in every emoji chooser** (#821). The emoji
  chooser of the text fields, the composer, an account's emoji and a smart
  folder's emoji has a **Color / One Color** switch beside its search
  field. One Color shows the emoji as outlines, from the bundled Noto Emoji
  font, and puts them in followed by U+FE0E, Unicode's request for text
  presentation, so the look goes with the emoji: an account's or a smart
  folder's one-color emoji is drawn in the color of the text around it, and
  other programs that honour the request show it the same way. The last
  choice is remembered.

- **Fix: connections outside IMAP, POP3 and SMTP trusted certificates
  from a distrusted authority.** JMAP and Microsoft 365 mail, sign-in
  tokens, remote images, one-click unsubscribe, cloud storage, update
  checks and the grammar download check certificates against a list built
  into the app instead of the system's. That list still trusted emSign ECC
  Root CA - G3, whose intermediate keys are public, and the check accepted
  chains through them. Both are updated. Reported privately by
  [Daniel Pedersen](https://github.com/daniielp).

- **Fix: after an account was removed, the account that took its place
  could show the removed account's message.** Accounts after a removed one
  move up a place and their cached mail moves with them. A message the
  removed account was still saving at that moment could land on the
  account now in its place, at a message in the same folder with the same
  number, and be shown and quoted there. A connection that is no longer
  its account's now saves nothing, and what it still reports is not shown.
  If the cached mail cannot be moved, it is not shown until it can be,
  and an error says so. Reported privately by
  [inryoku](https://github.com/yukionr).

- **Fix: security fixes in the libraries that send mail, read JSON and
  URLs, and parse OpenPGP armor.** Among them: a reply forged during
  STARTTLS by someone on the network was accepted, and mail to an address
  with a quoted local part, such as `"bob smith"@example.org`, could go to
  a different address.

- **New: a reply moves its conversation up the list** (#809, requested by
  frederiksemmel). **Settings → Conversations → Move conversations up when
  you reply**, off by default and greyed until **Show your own replies in
  the message list** is on, places a conversation by your newest reply in
  Sent when that is later than anything the folder holds, so its position
  matches the time its row shows. It applies when the list is sorted by
  date, newest first, and the date headings follow. The reply times come
  from each account's newest 5,000 sent messages in the cache, read again
  after every sync. Stored as `thread_sort_replies` in `privacy.toml`.

- **Fix: cancelling the passphrase prompt in an encrypted conversation
  asked again for every message** (#792, reported by ProjectMoon). Each
  message is decrypted on its own, and gpg-agent remembers a passphrase
  typed but not a cancel. After a cancel, Hylki now runs gpg with
  `--pinentry-mode error` until you open something again: messages the
  agent can decrypt without asking still decrypt, and the rest say the
  prompt was cancelled instead of that the key is not in your keyring.
  Opening the conversation again asks once.

- **Fix: importing a key into a read-only ~/.gnupg said only "secret keys
  read: 1"** (#792, reported by ProjectMoon). A failed import showed the
  last line gpg printed, which is its count of the keys it read. It now
  shows the first thing gpg says went wrong, such as "no writable keyring
  found". In a Flatpak whose `~/.gnupg` is read-only, as FlatPark's is,
  importing from Settings → Encryption or from an attachment opens a dialog
  that says so and gives the `flatpak override` command, with a Copy button.

- **Fix: the update dialog opened with empty space around its text.** With
  three buttons, libadwaita sized the dialog for the buttons stacked and then
  opened it with them in a row. Message dialogs now take the height of the
  width they open at, and the update dialog's Release Notes is a link under
  the version line instead of a button.

- **Fix: Up from the bottom of a reply went to the top of the message**
  (#812, reported by andreamoro). With the quote folded, moving below the
  last line put the caret past the hidden quote, next to the ••• button,
  where Up found no line above it and typing went under the quote. The
  caret now stays at the end of the last line that shows.

- **Fix: a declined meeting looked like one that had ended** (#816,
  requested by jecogeo). Declined meetings were only drawn faded, the look
  **Dim past events** gives every event that is over. They are now struck
  through as well, in every view and in the day panel, as cancelled events
  are. **Settings → Calendar → Show declined meetings** hides them.

- **Fix: a deleted occurrence of a meeting you were invited to came back**
  (#815, reported by jecogeo). Google lets a guest change only their own
  answer to a meeting: taking one date out of the series, which is how an
  occurrence is deleted, was dropped without an error and the occurrence
  came back after the Deleted toast. In a Google calendar, **Only This
  Event** and **This and Following** on a repeating meeting someone else
  organizes now decline those occurrences, one by one, mail the organizer
  the decline, and hide them, even with declined meetings shown. **Undo**
  shows them again. The hidden occurrences are kept as `dropped` in
  `calendar.toml`. **All Events** still deletes the series. Calendars
  whose server schedules meetings itself (iCloud, Microsoft 365) delete as
  before. On any calendar, an event that a server puts back within a
  minute of being deleted now brings an error that names it, instead of
  coming back silently.

- **Fix: a meeting was organized and sent by the first mail account**
  (#814, reported by jecogeo). A meeting with invitees took the first
  account in Settings → Accounts as its organizer, whichever calendar it was
  made in, so the invitation went out from that account and Google listed
  the calendar's own account as an attendee. The organizer is now the
  account of the calendar the meeting is saved in, by the address that
  calendar schedules as, and the invitation goes out from that account; a
  calendar on this computer still takes the first account. Hylki also no
  longer mails invitations for a calendar whose server sends them itself
  (iCloud, Microsoft 365, Exchange and other servers that save schedules),
  as Evolution does, so attendees get one each.

- **Fix: mail that only talks about verification codes offered one to
  copy.** A GitHub notice whose subject mentioned verification codes raised
  a Copy Code notification for four characters of an ID in it: two
  verification words anywhere in a message were enough for any run of four
  to eight letters and digits near them. A value no label binds now counts
  only when it stands alone on its line, as an unlabelled code does, so an
  issue number, a reference or a piece of an ID in the middle of a
  sentence is never one. "Use 482913 to sign in" and "the following code
  to proceed: 9X3K21" now bind the value they hand over.

- **Fix: a message with a long body on one line could stop the window for
  minutes.** The verification code search runs when a message arrives and
  when it is opened, and parts of it read the text again for every number,
  link or `&` in it. On a body with no line break the time grew with the
  square of its size: about a minute for 90 kB. The search now reads at
  most the first 30,000 characters of a line, looks for the sentence
  around a value no more than 300 characters either way, and looks for the
  end of an HTML entity no further than its longest name; a body made for
  it now takes well under a second. Reported privately, with the fix, by
  [James Reilly](https://github.com/hanthor).

- **New: change the single-key shortcuts** (#803, requested by jecogeo).
  **Settings → System → Customize Shortcuts**, also opened by Customize… in
  the Ctrl+? list, lists every action a single key can run, with its key, and a click on one asks for its new key. A key
  another action has is named, and Return or Replace moves it; Backspace or
  Remove Key leaves the action without one. Each changed action has a button
  for its default key, and Restore Defaults puts them all back. Hylki's keys
  and Gmail's keep their own changes. Actions that had a key in one scheme
  only, such as Mark as read, Move to a folder and Tags, can have one in the
  other. The digits, the arrows and the Ctrl keys do not change. The menus'
  key hints and the Ctrl+? list follow the changes, and that list now shows
  the Ctrl keys for a message under Gmail keys too. Stored as `key_changes`
  in `privacy.toml`.

- **New: tasks in the calendar** (#783, requested by davidgmccall).
  **Settings → Calendars → Tasks → Show tasks in the calendar**, off by
  default, puts each task with a due date in the Day, Week, Month and List
  views and the day panel, beside the events: in the all-day row and the
  month's cells on the day it is due, and on the hour grid where it is due at
  a time. A task has a round check in its list's color where an event has
  its stripe or dot. The check completes it, with Undo; a click shows its
  list, due date and note, with Delete, Mark as Completed and Edit; a double
  click or Edit opens the task dialog; dragging it moves the due date, or the
  due time on the hour grid, its start along with it. Its right-click menu
  sets the due date, completes and deletes it, and the menu on an empty day
  has **New Task Here**. An open task whose day has gone by shows on today
  with a red check (**Show overdue tasks on today**, on by default); off, it
  stays on its own day. **Show completed tasks**, off by default, keeps
  completed ones, faded and struck through. Lists hidden in the task panel
  are hidden here too, and a search finds tasks as well. The task panel
  reads and writes the tasks for both, so a change in either shows in the
  other at once. Stored as `calendar_tasks`, `calendar_done_tasks` and
  `overdue_today` in `calendar.toml`.

- **Greyed-out sidebar settings say why.** In Settings → Sidebar, a setting
  the layout in use has no use for shows "Disabled when classic layout is
  enabled" or "Disabled when standard layout is enabled" under the pointer:
  Refresh button position and Show folders on long press in rail in the
  classic layout, Fold accounts with one click and the Icon rail group in
  the standard one.

- **New: folders under the collapsed account rail's circles.** **Settings →
  Sidebar → Show folders on long press in rail**, off by default,
  brings back what a long press did in the collapsed classic sidebar: held, an account's
  circle lists its folders under it, the account's own folders behind a
  Folders row, and the Inboxes button lists each inbox. Another long press
  folds the list. On a touch screen a hold opens the list in place of the
  account's menu. Only in the collapsed strip. Stored as `rail_hold_lists`
  in `privacy.toml`.

- **New: the calendars on this computer can be left out** (#800, requested
  by andreamoro). Settings → Accounts → Calendars lists **On This
  Computer** first, with the Personal calendar and task list that
  Evolution Data Server makes and that cannot be deleted. Switched off, its
  calendars and task lists are gone from the calendar's list, the views,
  the task panel and New Events → Calendar, and new events go to another
  calendar. Its page has a switch for each. Stored as `left_out` in
  `calendar.toml`. **Delete Calendar…** on the Personal calendar, which
  failed without a word, now says it cannot be deleted and opens that page.

- **New: the task panel** (#783, requested by davidgmccall). The task lists
  of Google Tasks, Microsoft To Do, CalDAV servers and this computer, which
  Evolution Data Server keeps in step with their servers, down the right of
  the window in the day panel's place, beside the mail, Contacts or the
  calendar. A tasks button in the reader's toolbar and the calendar's
  header, Main Menu → Layout → Task Panel and Ctrl+Shift+O show it. Tasks
  are grouped by when they are due, subtasks under their task, completed
  ones folded at the end. A line typed at the top adds a task, a day in it
  setting the due date; the circle completes one, with Undo; a click opens
  it to change its title, list, due date or note. A repeating task moves on
  to its next due day when completed, except on Microsoft 365 and Exchange,
  which do that themselves. Stored as `task_panel` and `task_list` in
  `calendar.toml`.

- **New: task lists can be hidden** (#783, requested by davidgmccall). A
  Task Lists button in the task panel's header shows and hides each list,
  or every list of an account at once, with Show All and Show Only This
  List. Hidden lists are left out of All Tasks, the list picker and the
  task dialog. An account's switch in Settings → Calendar hides its task
  lists along with its calendars, and the account's page lists a switch
  for each. Stored as `hidden_tasks` in `calendar.toml`. The task panel is
  no narrower than its header with every button showing.

- **Fix: the day and task panels cut off the window's controls** (#783). In
  a window too narrow for the panel beside the panes, the panel stayed
  docked and pushed the window's controls and its own buttons past the
  right edge, instead of floating over the panes. Dragging the panel wider
  did the same. The panel now floats as soon as it does not fit, and its
  edge stops where the window has no more room.

- **Fix: Save as File on a long conversation gave no sign it was working**
  (#398, reported by 3v1n0). The save dialog opens only once every message
  is fetched from its server, which for a long conversation takes several
  seconds. A save still fetching after half a second now shows a toast that
  counts the messages as they come, with Cancel, and goes when the dialog
  opens.

- **Fix: new mail reached the list seconds after the tray number** (#805,
  reported by infosun). The sync that new mail starts fetched the folder's
  newest 50 messages again with their previews, which on Gmail took two
  seconds or more while the tray number already showed the mail. When the
  only change since the folder's last load is new mail, the sync now takes
  the window's flags and fetches only the new messages, so the list follows
  the tray number within about a second.

- **Fix: HTML event notes showed their tags** (#223, reported by 3v1n0).
  Google Calendar and others store an event's notes as HTML, and the event
  popover showed `<br>`, `<i>` and `<a href=…>` as text. The popover now
  draws bold, italic, underline, links, line breaks and lists, and the links
  open in the browser; web addresses in plain notes are links too. The edit
  dialog shows HTML notes as their text, and saves the original HTML unless
  the notes are changed.

- **Fix: opening an invitation's .ics attachment could fail with "os error
  2"** (#804, reported by andreamoro). A calendar file opened from a message
  went to the desktop's calendar application, and when that was Hylki it
  came back as a path that was not always there to read. It now goes
  straight to Import Events in Hylki's calendar, which asks which calendar
  takes it. On a system with no calendar here at all, it still opens in the
  desktop's calendar application. An .ics opened from Files with Hylki as
  the calendar application is read the moment it arrives, before the copy
  handed in can go.

- **Fix: a read-only ~/.gnupg failed as a missing key** (#792, reported by
  BlauerHunger). FlatPark repackages Hylki's .deb as a Flatpak of its own
  that mounts `~/.gnupg` read-only, and an override can do the same. With
  no gpg-agent on the host, the sandbox's gpg cannot start one there, so
  decryption failed with "not in your keyring" and your own keys were
  listed among other people's. Hylki now says so in the message's OpenPGP
  details, under Settings → Encryption and in a signing or encryption
  error, names FlatPark when the build is theirs, and gives the
  `flatpak override --user --filesystem=~/.gnupg` command that lifts it,
  with a Copy button.

- **New: keys `sq` authenticates are trusted** (#759). A key in Sequoia's
  certificate store that you linked with `sq pki link add`, or that a key
  you linked as an authority vouches for, is trusted in Hylki for the
  addresses `sq` authenticates, without a second check under Settings →
  Encryption. The certifications are read with Sequoia's web of trust
  (`sequoia-wot`), as `sq pki authenticate` reads them, so a retracted
  link stops counting. A check made with Trust… in Hylki still stands by
  itself.

- **New: key details** (#759, requested by andrzejczerniak). Clicking a key
  under Settings → Encryption, one of your own or someone else's, shows
  what `sq inspect --cert` prints: the fingerprint with a copy button, the
  OpenPGP version, the trust and whether GnuPG or Sequoia keeps it, each
  user ID with its trust, and the primary key and every subkey with its
  algorithm, usage, dates, fingerprint and, for your own, whether its
  secret half is at hand. gpg's keys are read from `--with-colons
  --with-subkey-fingerprint`, Sequoia's from the certificate.

- **New: the composer's key list says which key is which** (#759). With
  more than one key for the From address, the list under Sign and Encrypt
  shows each key's first user ID with its whole fingerprint under it, and
  on hover its OpenPGP version, algorithms, whether Sequoia's key store
  keeps it, and its other user IDs. Menu entries can carry a second line
  for this (`MenuEntry::subtitle_markup`), shown as the subtitle on the
  phone's sheet.

- **New: Settings → Encryption** (#759). The OpenPGP page is now
  Encryption. It lists every account first, each opening its editor at its
  OpenPGP and S/MIME groups, and ends with an S/MIME group that says whether
  gpgsm was found and lists the certificates it has a private key for
  (`gpgsm --with-colons --list-secret-keys`): name and address, issuer,
  fingerprint and expiry. The messages that pointed to Settings → OpenPGP
  point here.

- **New: Coming Up on its own** (#791, requested by CDrummond). With
  Settings → Calendars → Show the day's hours off, the day panel is named
  Coming Up, lists from now on without the day buttons or a second Coming
  Up heading, and each day in the list has its own Open in Calendar button
  that opens the calendar on that day. The header's button stays only
  while the list is empty.

- **Fix: task dates moved by the panel's time zone** (PR #796 by inryoku).
  Moving a task's due date earlier could leave it starting after it was
  due when the start was in another time zone, and across a change to or
  from summer time the deadline could land on the day before or after the
  one picked. Completing an overdue repeating task stored in UTC could
  skip today's occurrence when the panel was ahead of UTC. The due date now
  stays on the day picked in the panel, the start is moved to the latest
  day that keeps its own time and zone, and the next occurrence is found
  from the panel's midnight.

- **Translations:** Japanese (PRs #794, #798 and #818 by inryoku), 3032 of
  3090 strings translated. German (PRs #806, #819 and #823 by Samuel
  Edlmeier), 3089 of 3090. Czech (PRs #807, #808 and #811 by Radomil
  Martinec), new, 3032 of 3090. French (PRs #810 and #817 by frenchy82), 3032
  of 3090.

## 2.2.0-beta.8 — 2026-12-17

Smart folders can show an emoji or a symbol in place of the folder icon,
and every emoji chooser offers Color or One Color. Connections outside IMAP,
POP3 and SMTP no longer trust a distrusted certificate authority, a removed
account's last message can no longer land on the account in its place, and
the libraries that send mail and read JSON, URLs and OpenPGP armor carry
their security fixes. German is brought up to date.

- **New: an emoji or a symbol for a smart folder** (#821, requested by
  3v1n0). The smart folder editor has an **Icon** row with **Emoji…** and
  **Symbol…**; the choice takes the place of the folder icon in the sidebar
  and in **Settings → Smart Folders**, so smart folders can be told apart
  when the sidebar is collapsed to icons. **Symbol…** offers 73 of the
  symbolic icons Hylki carries. The choosers are built only when opened:
  the symbol grid is dropped as soon as it closes, and the emoji chooser and
  its glyphs about ten seconds after the editor closes. Stored as `emoji`
  and `icon` in `smart_folders.toml`.

- **New: Color or One Color in every emoji chooser** (#821). The emoji
  chooser of the text fields, the composer, an account's emoji and a smart
  folder's emoji has a **Color / One Color** switch beside its search
  field. One Color shows the emoji as outlines, from the bundled Noto Emoji
  font, and puts them in followed by U+FE0E, Unicode's request for text
  presentation, so the look goes with the emoji: an account's or a smart
  folder's one-color emoji is drawn in the color of the text around it, and
  other programs that honour the request show it the same way. The last
  choice is remembered.

- **Fix: connections outside IMAP, POP3 and SMTP trusted certificates
  from a distrusted authority.** JMAP and Microsoft 365 mail, sign-in
  tokens, remote images, one-click unsubscribe, cloud storage, update
  checks and the grammar download check certificates against a list built
  into the app instead of the system's. That list still trusted emSign ECC
  Root CA - G3, whose intermediate keys are public, and the check accepted
  chains through them. Both are updated. Reported privately by
  [Daniel Pedersen](https://github.com/daniielp).

- **Fix: after an account was removed, the account that took its place
  could show the removed account's message.** Accounts after a removed one
  move up a place and their cached mail moves with them. A message the
  removed account was still saving at that moment could land on the
  account now in its place, at a message in the same folder with the same
  number, and be shown and quoted there. A connection that is no longer
  its account's now saves nothing, and what it still reports is not shown.
  If the cached mail cannot be moved, it is not shown until it can be,
  and an error says so. Reported privately by
  [inryoku](https://github.com/yukionr).

- **Fix: security fixes in the libraries that send mail, read JSON and
  URLs, and parse OpenPGP armor.** Among them: a reply forged during
  STARTTLS by someone on the network was accepted, and mail to an address
  with a quoted local part, such as `"bob smith"@example.org`, could go to
  a different address.

- **Translations:** German (PR #823 by Samuel Edlmeier), 3089 of 3090
  strings translated.

## 2.2.0-beta.7 — 2026-12-16

Declined meetings are struck through, an occurrence deleted from a Google
meeting you were invited to stays deleted, and a meeting is organized by
its calendar's account. Up below a folded quote stays in the reply, and
verification codes are found only where a message hands one over, without
stopping the window on a long one-line message. Czech, French, Japanese and
German are brought up to date.

- **Fix: Up from the bottom of a reply went to the top of the message**
  (#812, reported by andreamoro). With the quote folded, moving below the
  last line put the caret past the hidden quote, next to the ••• button,
  where Up found no line above it and typing went under the quote. The
  caret now stays at the end of the last line that shows.

- **Fix: a declined meeting looked like one that had ended** (#816,
  requested by jecogeo). Declined meetings were only drawn faded, the look
  **Dim past events** gives every event that is over. They are now struck
  through as well, in every view and in the day panel, as cancelled events
  are. **Settings → Calendar → Show declined meetings** hides them.

- **Fix: a deleted occurrence of a meeting you were invited to came back**
  (#815, reported by jecogeo). Google lets a guest change only their own
  answer to a meeting: taking one date out of the series, which is how an
  occurrence is deleted, was dropped without an error and the occurrence
  came back after the Deleted toast. In a Google calendar, **Only This
  Event** and **This and Following** on a repeating meeting someone else
  organizes now decline those occurrences, one by one, mail the organizer
  the decline, and hide them, even with declined meetings shown. **Undo**
  shows them again. The hidden occurrences are kept as `dropped` in
  `calendar.toml`. **All Events** still deletes the series. Calendars
  whose server schedules meetings itself (iCloud, Microsoft 365) delete as
  before. On any calendar, an event that a server puts back within a
  minute of being deleted now brings an error that names it, instead of
  coming back silently.

- **Fix: a meeting was organized and sent by the first mail account**
  (#814, reported by jecogeo). A meeting with invitees took the first
  account in Settings → Accounts as its organizer, whichever calendar it was
  made in, so the invitation went out from that account and Google listed
  the calendar's own account as an attendee. The organizer is now the
  account of the calendar the meeting is saved in, by the address that
  calendar schedules as, and the invitation goes out from that account; a
  calendar on this computer still takes the first account. Hylki also no
  longer mails invitations for a calendar whose server sends them itself
  (iCloud, Microsoft 365, Exchange and other servers that save schedules),
  as Evolution does, so attendees get one each.

- **Fix: mail that only talks about verification codes offered one to
  copy.** A GitHub notice whose subject mentioned verification codes raised
  a Copy Code notification for four characters of an ID in it: two
  verification words anywhere in a message were enough for any run of four
  to eight letters and digits near them. A value no label binds now counts
  only when it stands alone on its line, as an unlabelled code does, so an
  issue number, a reference or a piece of an ID in the middle of a
  sentence is never one. "Use 482913 to sign in" and "the following code
  to proceed: 9X3K21" now bind the value they hand over.

- **Fix: a message with a long body on one line could stop the window for
  minutes.** The verification code search runs when a message arrives and
  when it is opened, and parts of it read the text again for every number,
  link or `&` in it. On a body with no line break the time grew with the
  square of its size: about a minute for 90 kB. The search now reads at
  most the first 30,000 characters of a line, looks for the sentence
  around a value no more than 300 characters either way, and looks for the
  end of an HTML entity no further than its longest name; a body made for
  it now takes well under a second. Reported privately, with the fix, by
  [James Reilly](https://github.com/hanthor).

- **Translations:** Czech (PR #811 by Radomil Martinec), 3032 of 3033
  strings translated. French (PR #817 by frenchy82), 3032 of 3033. Japanese
  (PR #818 by inryoku), 3032 of 3033. German (PR #819 by Samuel Edlmeier),
  complete, 3033 of 3033.

## 2.2.0-beta.6 — 2026-12-15

A reply can move its conversation up the list, and a cancelled passphrase
prompt asks once instead of for every message. Czech and French are
brought up to date.

- **New: a reply moves its conversation up the list** (#809, requested by
  frederiksemmel). **Settings → Conversations → Move conversations up when
  you reply**, off by default and greyed until **Show your own replies in
  the message list** is on, places a conversation by your newest reply in
  Sent when that is later than anything the folder holds, so its position
  matches the time its row shows. It applies when the list is sorted by
  date, newest first, and the date headings follow. The reply times come
  from each account's newest 5,000 sent messages in the cache, read again
  after every sync. Stored as `thread_sort_replies` in `privacy.toml`.

- **Fix: cancelling the passphrase prompt in an encrypted conversation
  asked again for every message** (#792, reported by ProjectMoon). Each
  message is decrypted on its own, and gpg-agent remembers a passphrase
  typed but not a cancel. After a cancel, Hylki now runs gpg with
  `--pinentry-mode error` until you open something again: messages the
  agent can decrypt without asking still decrypt, and the rest say the
  prompt was cancelled instead of that the key is not in your keyring.
  Opening the conversation again asks once.

- **Fix: importing a key into a read-only ~/.gnupg said only "secret keys
  read: 1"** (#792, reported by ProjectMoon). A failed import showed the
  last line gpg printed, which is its count of the keys it read. It now
  shows the first thing gpg says went wrong, such as "no writable keyring
  found". In a Flatpak whose `~/.gnupg` is read-only, as FlatPark's is,
  importing from Settings → Encryption or from an attachment opens a dialog
  that says so and gives the `flatpak override` command, with a Copy button.

- **Fix: the update dialog opened with empty space around its text.** With
  three buttons, libadwaita sized the dialog for the buttons stacked and then
  opened it with them in a row. Message dialogs now take the height of the
  width they open at, and the update dialog's Release Notes is a link under
  the version line instead of a button.

- **Translations:** Czech (PR #808 by Radomil Martinec), 3027 of 3032
  strings translated. French (PR #810 by frenchy82), 3027 of 3032.

## 2.2.0-beta.5 — 2026-12-14

The single-key shortcuts can be changed, new mail reaches the list with the
tray number, and HTML event notes are drawn instead of showing their tags.
Czech is a new language.

- **New: change the single-key shortcuts** (#803, requested by jecogeo).
  **Settings → System → Customize Shortcuts**, also opened by Customize… in
  the Ctrl+? list, lists every action a single key can run, with its key,
  and a click on one asks for its new key. A key another action has is
  named, and Return or Replace moves it; Backspace or Remove Key leaves the
  action without one. Each changed action has a button for its default key,
  and Restore Defaults puts them all back. Hylki's keys and Gmail's keep
  their own changes. Actions that had a key in one scheme only, such as Mark
  as read, Move to a folder and Tags, can have one in the other. The digits,
  the arrows and the Ctrl keys do not change. The menus' key hints and the
  Ctrl+? list follow the changes, and that list now shows the Ctrl keys for
  a message under Gmail keys too. Stored as `key_changes` in `privacy.toml`.

- **Fix: Save as File on a long conversation gave no sign it was working**
  (#398, reported by 3v1n0). The save dialog opens only once every message
  is fetched from its server, which for a long conversation takes several
  seconds. A save still fetching after half a second now shows a toast that
  counts the messages as they come, with Cancel, and goes when the dialog
  opens.

- **Fix: new mail reached the list seconds after the tray number** (#805,
  reported by infosun). The sync that new mail starts fetched the folder's
  newest 50 messages again with their previews, which on Gmail took two
  seconds or more while the tray number already showed the mail. When the
  only change since the folder's last load is new mail, the sync now takes
  the window's flags and fetches only the new messages, so the list follows
  the tray number within about a second.

- **Fix: HTML event notes showed their tags** (#223, reported by 3v1n0).
  Google Calendar and others store an event's notes as HTML, and the event
  popover showed `<br>`, `<i>` and `<a href=…>` as text. The popover now
  draws bold, italic, underline, links, line breaks and lists, and the links
  open in the browser; web addresses in plain notes are links too. The edit
  dialog shows HTML notes as their text, and saves the original HTML unless
  the notes are changed.

- **Fix: opening an invitation's .ics attachment could fail with "os error
  2"** (#804, reported by andreamoro). A calendar file opened from a message
  went to the desktop's calendar application, and when that was Hylki it
  came back as a path that was not always there to read. It now goes
  straight to Import Events in Hylki's calendar, which asks which calendar
  takes it. On a system with no calendar here at all, it still opens in the
  desktop's calendar application. An .ics opened from Files with Hylki as
  the calendar application is read the moment it arrives, before the copy
  handed in can go.

- **Translations:** Czech (PR #807 by Radomil Martinec), new, 3000 of 3027
  strings translated. German (PR #806 by Samuel Edlmeier), complete, 3027 of
  3027.

## 2.2.0-beta.4 — 2026-12-13

Tasks can show in the calendar's views, the calendars on this computer
can be left out, and the collapsed account rail lists an account's
folders on a long press. Also the fix in 2.1.3.

- **New: tasks in the calendar** (#783, requested by davidgmccall).
  **Settings → Calendars → Tasks → Show tasks in the calendar**, off by
  default, puts each task with a due date in the Day, Week, Month and List
  views and the day panel, beside the events: in the all-day row and the
  month's cells on the day it is due, and on the hour grid where it is due at
  a time. A task has a round check in its list's color where an event has
  its stripe or dot. The check completes it, with Undo; a click shows its
  list, due date and note, with Delete, Mark as Completed and Edit; a double
  click or Edit opens the task dialog; dragging it moves the due date, or the
  due time on the hour grid, its start along with it. Its right-click menu
  sets the due date, completes and deletes it, and the menu on an empty day
  has **New Task Here**. An open task whose day has gone by shows on today
  with a red check (**Show overdue tasks on today**, on by default); off, it
  stays on its own day. **Show completed tasks**, off by default, keeps
  completed ones, faded and struck through. Lists hidden in the task panel
  are hidden here too, and a search finds tasks as well. The task panel
  reads and writes the tasks for both, so a change in either shows in the
  other at once. Stored as `calendar_tasks`, `calendar_done_tasks` and
  `overdue_today` in `calendar.toml`.
- **New: the calendars on this computer can be left out** (#800, requested
  by andreamoro). Settings → Accounts → Calendars lists **On This
  Computer** first, with the Personal calendar and task list that
  Evolution Data Server makes and that cannot be deleted. Switched off, its
  calendars and task lists are gone from the calendar's list, the views,
  the task panel and New Events → Calendar, and new events go to another
  calendar. Its page has a switch for each. Stored as `left_out` in
  `calendar.toml`. **Delete Calendar…** on the Personal calendar, which
  failed without a word, now says it cannot be deleted and opens that page.
- **New: folders under the collapsed account rail's circles.** **Settings
  → Sidebar → Show folders on long press in rail**, off by default, brings
  back what a long press did in the collapsed classic sidebar: held, an
  account's circle lists its folders under it, the account's own folders
  behind a Folders row, and the Inboxes button lists each inbox. Another
  long press folds the list. On a touch screen a hold opens the list in
  place of the account's menu. Only in the collapsed strip. Stored as
  `rail_hold_lists` in `privacy.toml`.
- **New: greyed-out sidebar settings say why.** In Settings → Sidebar, a setting
  the layout in use has no use for shows "Disabled when classic layout is
  enabled" or "Disabled when standard layout is enabled" under the pointer:
  Refresh button position and Show folders on long press in rail in the
  classic layout, Fold accounts with one click and the Icon rail group in
  the standard one.
- **Fix: a read-only ~/.gnupg failed as a missing key** (#792, reported by
  BlauerHunger). FlatPark repackages Hylki's .deb as a Flatpak of its own
  that mounts `~/.gnupg` read-only, and an override can do the same. With
  no gpg-agent on the host, the sandbox's gpg cannot start one there, so
  decryption failed with "not in your keyring" and your own keys were
  listed among other people's. Hylki now says so in the message's OpenPGP
  details, under Settings → Encryption and in a signing or encryption
  error, names FlatPark when the build is theirs, and gives the
  `flatpak override --user --filesystem=~/.gnupg` command that lifts it,
  with a Copy button.

## 2.1.3 — 2026-12-13

A patch release with one fix: Outlook and Microsoft 365 accounts after a
suspend.

- **Fix: Outlook and Microsoft 365 accounts failed to sync after a
  suspend** (#790, reported by CDrummond). An account signed in through
  Hylki remembered each access token's expiry on a clock that stops while
  the machine sleeps, so after waking it kept sending a token that had run
  out, and Graph answered "401: AuthenticationException" for up to an
  hour. The expiry now follows the wall clock, and a token Graph turns
  down is dropped so the next sync asks Microsoft for a new one.

## 2.2.0-beta.3 — 2026-12-13

Task lists can be hidden, and the day and task panels float when the
window has no room for them. Also every fix in 2.1.2.

- **New: task lists can be hidden** (#783, requested by davidgmccall). A
  Task Lists button in the task panel's header shows and hides each list,
  or every list of an account at once, with Show All and Show Only This
  List. Hidden lists are left out of All Tasks, the list picker and the
  task dialog. An account's switch in Settings → Calendar hides its task
  lists along with its calendars, and the account's page lists a switch
  for each. Stored as `hidden_tasks` in `calendar.toml`. The task panel is
  no narrower than its header with every button showing.
- **Fix: the day and task panels cut off the window's controls** (#783). In
  a window too narrow for the panel beside the panes, the panel stayed
  docked and pushed the window's controls and its own buttons past the
  right edge, instead of floating over the panes. Dragging the panel wider
  did the same. The panel now floats as soon as it does not fit, and its
  edge stops where the window has no more room.
- **Fix: task dates moved by the panel's time zone** (PR #796 by inryoku).
  Moving a task's due date earlier could leave it starting after it was
  due when the start was in another time zone, and across a change to or
  from summer time the deadline could land on the day before or after the
  one picked. Completing an overdue repeating task stored in UTC could
  skip today's occurrence when the panel was ahead of UTC. The due date now
  stays on the day picked in the panel, the start is moved to the latest
  day that keeps its own time and zone, and the next occurrence is found
  from the panel's midnight.

- **Translations:** Japanese (PRs #794 and #798 by inryoku), 2974 of 2980
  strings translated.

## 2.1.2 — 2026-12-13

A patch release with fixes from the 2.2.0 betas and since: Sequoia's v4
keys, Microsoft sign-in prompts, passphrases in the Flatpak, previews,
the keyboard after a sidebar click, month view clicks, Settings pages
that came back, and the reason a send failed.

- **Fix: v4 keys in Sequoia's stores were not seen** (#759, reported by
  andrzejczerniak). Hylki took only v6 keys from Sequoia's certificate
  store and key store, and left every v4 key there to GnuPG. `sq` makes v4
  keys unless given `--profile rfc9580`, and neither a key it makes nor a
  certificate `sq cert import` adds reaches GnuPG, so a second key of your
  own and other people's keys were missing. Every key in the stores that
  GnuPG does not have is now listed and used from there: your own sign
  and open mail encrypted to them, and other people's take encrypted mail
  and have their signatures checked. A key GnuPG has too stays GnuPG's,
  and the trust root and authorities `sq` keeps in the store for itself
  are not listed.
- **Fix: Microsoft accounts asked to sign in again when nothing had
  expired** (#790, reported by CDrummond). An account added with Hylki's
  own Microsoft sign-in showed "Microsoft did not accept the saved
  sign-in" whenever a token renewal failed for any reason, a network not
  yet up or a keyring still locked at login included. Only a refusal from
  Microsoft asks for a new sign-in now, with Microsoft's reason (its
  AADSTS code) in the bar and the full answer in the log; anything else
  says the renewal is tried again at the next sync, and the bar clears
  once one gets through. An account's renewals also take turns: mail,
  calendar and the directory each renewed it at once at startup, and the
  replacement refresh token kept was whichever came back last.
- **Fix: the Flatpak could not open encrypted mail when no gpg-agent was
  running** (#792, reported by BlauerHunger). On a desktop that starts
  gpg-agent only when something first uses gpg, as Fedora and its
  derivatives do, the sandbox's gpg started its own agent, which could not
  show the passphrase prompt: messages failed with "not in your keyring"
  and your own keys were listed among other people's. The Flatpak may now
  use GNOME Shell's password prompt (`org.gnome.keyring.SystemPrompter`),
  and Hylki leaves the sandbox's session bus to an agent it starts itself.
  On other desktops, enable the host's agent with
  `systemctl --user enable --now gpg-agent.socket`.
- **Fix: previews that open with dashes went blank at every start** (PR
  #799 by inryoku). A startup cleanup meant for previews an old build had
  cached as a MIME boundary also cleared any preview beginning with two
  dashes, such as a separator line or a signature, until the folder synced
  again. Only a preview whose first word holds a boundary's `=_`, or which a
  MIME header follows, is cleared now.
- **Fix: the keyboard stayed in the sidebar after a folder click** (PR #797
  by Peter Hagen). A click or tap on a folder, a tag or another mail view
  in the sidebar left the keyboard on its row, so Ctrl+A and the
  single-key shortcuts did not reach the message list. The list takes the
  keyboard back after such a pick. Moving through the sidebar with the
  arrow keys keeps it there.
- **Fix: a click below the messages did nothing** (PR #797 by Peter
  Hagen). A plain click in the empty space under the last row now clears
  the selection, as the bulk bar's button does.
- **Fix: a click on an empty day in a short month row opened its events**
  (PR #795 by inryoku). In a row too short for event lines, the right half
  of every day answered as the "N more" link, even with nothing hidden, so
  a double click there did not make an event. Only the date and the count
  answer clicks now, the count fits beside or below the date, and it
  shortens to `+2` where the full text has no room. The weekday header
  grows with the font.
- **Fix: Settings → Accounts kept going back to an address book's page**
  (#801, reported by andreamoro). After an address book's page was left
  with its back button or a swipe, the next return to the accounts list
  pushed that page back on top, from any other account's page too, and
  only another category, such as Tags, got out of it. A page now comes
  back on a reload only while it is still showing.
- **Fix: a click on the Settings category already shown did nothing**
  (#801). With an account, address book, calendar, tag, filter or smart
  folder page open over a category, a click on that category's own row in
  the sidebar now goes back to it, asking first about a form, as a click
  on another category does. In the one-pane layout it opens the category
  again.
- **Fix: a smart folder's page stayed open after a click on another
  category.** It did not ask about its changes and was still there on the
  next visit to Smart Folders. It now asks first and closes, as a tag's
  page does.
- **Fix: a failed send's reason went before it could be read** (#802,
  reported by frenchy82). The status bar showed why a message was not
  sent, an attachment over the server's size limit for one, for five
  seconds and cut to one line, after the composer had already closed. A
  failed send now keeps the bar down with its whole text until its close
  button is pressed. A message going out while offline still only says it
  waits in the Outbox.
- **Fix: an Outbox message did not say why it was not sent** (#802). The
  reason was only at the end of the list row's one line. The message now
  opens with it.

- **Translations:** Japanese (PR #798 by inryoku), 2917 of 2925 strings
  translated.

## 2.2.0-beta.2 — 2026-12-12

- **New: key details** (#759, requested by andrzejczerniak). Clicking a key
  under Settings → Encryption, one of your own or someone else's, shows
  what `sq inspect --cert` prints: the fingerprint with a copy button, the
  OpenPGP version, the trust and whether GnuPG or Sequoia keeps it, each
  user ID with its trust, and the primary key and every subkey with its
  algorithm, usage, dates, fingerprint and, for your own, whether its
  secret half is at hand. gpg's keys are read from `--with-colons
  --with-subkey-fingerprint`, Sequoia's from the certificate.
- **New: the composer's key list says which key is which** (#759). With
  more than one key for the From address, the list under Sign and Encrypt
  shows each key's first user ID with its whole fingerprint under it, and
  on hover its OpenPGP version, algorithms, whether Sequoia's key store
  keeps it, and its other user IDs. Menu entries can carry a second line
  for this (`MenuEntry::subtitle_markup`), shown as the subtitle on the
  phone's sheet.
- **New: Settings → Encryption** (#759). The OpenPGP page is now
  Encryption. It lists every account first, each opening its editor at its
  OpenPGP and S/MIME groups, and ends with an S/MIME group that says whether
  gpgsm was found and lists the certificates it has a private key for
  (`gpgsm --with-colons --list-secret-keys`): name and address, issuer,
  fingerprint and expiry. The messages that pointed to Settings → OpenPGP
  point here.
- **Fix: Microsoft accounts asked to sign in again when nothing had
  expired** (#790, reported by CDrummond). An account added with Hylki's
  own Microsoft sign-in showed "Microsoft did not accept the saved
  sign-in" whenever a token renewal failed for any reason, a network not
  yet up or a keyring still locked at login included. Only a refusal from
  Microsoft asks for a new sign-in now, with Microsoft's reason (its
  AADSTS code) in the bar and the full answer in the log; anything else
  says the renewal is tried again at the next sync, and the bar clears
  once one gets through. An account's renewals also take turns: mail,
  calendar and the directory each renewed it at once at startup, and the
  replacement refresh token kept was whichever came back last.
- **New: Coming Up on its own** (#791, requested by CDrummond). With
  Settings → Calendars → Show the day's hours off, the day panel is named
  Coming Up, lists from now on without the day buttons or a second Coming
  Up heading, and each day in the list has its own Open in Calendar button
  that opens the calendar on that day. The header's button stays only
  while the list is empty.
- **Fix: the Flatpak could not open encrypted mail when no gpg-agent was
  running** (#792, reported by BlauerHunger). On a desktop that starts
  gpg-agent only when something first uses gpg, as Fedora and its
  derivatives do, the sandbox's gpg started its own agent, which could not
  show the passphrase prompt: messages failed with "not in your keyring"
  and your own keys were listed among other people's. The Flatpak may now
  use GNOME Shell's password prompt (`org.gnome.keyring.SystemPrompter`),
  and Hylki leaves the sandbox's session bus to an agent it starts itself.
  On other desktops, enable the host's agent with
  `systemctl --user enable --now gpg-agent.socket`.

## 2.2.0-beta.1 — 2026-12-11

- **New: the task panel** (#783, requested by davidgmccall). The task lists
  of Google Tasks, Microsoft To Do, CalDAV servers and this computer, which
  Evolution Data Server keeps in step with their servers, down the right of
  the window in the day panel's place, beside the mail, Contacts or the
  calendar. A tasks button in the reader's toolbar and the calendar's
  header, Main Menu → Layout → Task Panel and Ctrl+Shift+O show it. Tasks
  are grouped by when they are due, subtasks under their task, completed
  ones folded at the end. A line typed at the top adds a task, a day in it
  setting the due date; the circle completes one, with Undo; a click opens
  it to change its title, list, due date or note. A repeating task moves on
  to its next due day when completed, except on Microsoft 365 and Exchange,
  which do that themselves. Stored as `task_panel` and `task_list` in
  `calendar.toml`.
- **Fix: v4 keys in Sequoia's stores were not seen** (#759, reported by
  andrzejczerniak). Hylki took only v6 keys from Sequoia's certificate
  store and key store, and left every v4 key there to GnuPG. `sq` makes v4
  keys unless given `--profile rfc9580`, and neither a key it makes nor a
  certificate `sq cert import` adds reaches GnuPG, so a second key of your
  own and other people's keys were missing. Every key in the stores that
  GnuPG does not have is now listed and used from there: your own sign
  and open mail encrypted to them, and other people's take encrypted mail
  and have their signatures checked. A key GnuPG has too stays GnuPG's,
  and the trust root and authorities `sq` keeps in the store for itself
  are not listed.
- **New: keys `sq` authenticates are trusted** (#759). A key in Sequoia's
  certificate store that you linked with `sq pki link add`, or that a key
  you linked as an authority vouches for, is trusted in Hylki for the
  addresses `sq` authenticates, without a second check under Settings →
  OpenPGP. The certifications are read with Sequoia's web of trust
  (`sequoia-wot`), as `sq pki authenticate` reads them, so a retracted
  link stops counting. A check made with Trust… in Hylki still stands by
  itself.

## 2.1.1 — 2026-12-11

A patch release: Check for Updates in the Flatpak, calendar text that
keeps its size with the app's text size, the one-minute mail check
named in every language, and the Japanese translation.

- **New: Check for Updates in the Flatpak.** The burger menu's Check for
  Updates… now shows in the Flatpak as well, and looks at the repository
  at once instead of waiting up to 30 minutes for the Flatpak portal. It
  compares the running build with the repository's and names the new
  version.
- **Fix: month view drew events over the date at larger text sizes**
  (#787, PR #788 by inryoku). The calendar applied the display's DPI to
  its text twice, so its text grew faster than the rest of the app's with
  Settings → Appearance → Text size, and the month grid's rows had a fixed
  height. Calendar text now has the same size as the app's own in every
  view, about a quarter smaller than before at the default size, and month
  rows are measured from it; a row too short for an event puts "N more"
  beside the date.
- **Fix: the one-minute mail check showed `{n}` in some languages** (PR
  #789 by inryoku). "Every minute" is also the calendar's recurrence label,
  which a language with one plural form translates with the count in it.
  Settings now fills in the count.

- **Translations:** Japanese (PR #789 by inryoku), new, all 2923
  strings translated.

## 2.1.0 — 2026-12-11

Everything from 2.1.0-beta.1 to 2.1.0-beta.6. OpenPGP v6 keys through
Sequoia, update alerts, attached messages shown in full, Quote Selection,
Ctrl+I for remote content, a wider sidebar with Refresh at its foot if
wanted, Hylki as the desktop's calendar application, event colors, a longer
Coming Up, answers that cover chosen occurrences of a repeating meeting and
a fix for a crash when opening a reply in the Flatpak.

- **Fix: notifications for mail waiting at startup had no face** (#693,
  reported by wokawoka). A notification waited a second and a half for its
  sender's face. At startup that lookup stood in line behind the list's own,
  one for every sender in it, and the notification went up with the app's
  icon. It now goes ahead of them, and on a slow connection the notification
  waits up to four seconds instead. When the wait still runs out, the
  notification shows the domain's icon if one is stored. Mail read on
  another device during that wait is no longer announced. Through the
  Flatpak on Plasma, a notification posted again for the same account no
  longer leaves the earlier one on screen beside it.

- **New: Ctrl+I loads remote content** (#785, requested by TiemenSch). The
  key loads the blocked remote content of the message being read, as the
  bar's **Load** does, in the main window and a message's own, as in
  Evolution. A composer keeps Ctrl+I for italic.

- **Fix: switching the calendar's view forgot the day panel** opened since
  the calendar was first shown, at the next start.

- **New: attached messages shown in full** (#778, requested by adri99-net).
  Messages attached to a message, as in a mailing list digest or mail
  forwarded as an attachment, are shown below it, each with its own header
  and files. A click on a header closes or opens that message, and a double
  click opens it in its own window. Up to 30 messages or 4 MB open by
  themselves; the rest show their header. They follow the remote content
  choice of the message they came with, and print with it. Encrypted ones
  stay files. Settings → Conversations → **Show attached messages in full**
  turns it off. Stored as `attached_messages` in `privacy.toml`.

- **New: Refresh at the bottom of the sidebar** (#780, requested by polgiron).
  Settings → Sidebar → Layout has **Refresh button position**. At the bottom,
  Refresh is in the account rail above Settings, with the sidebar open,
  folded or slid out over the panes, and the account circles move up into
  its place at the top. The top stays the default, and the classic layout keeps it there.
  Stored as `refresh_bottom` in `privacy.toml`.

- **Fix: the main menu button went missing from a folded sidebar** when the
  classic layout was turned on or off while it was folded, until the sidebar
  was opened.

- **Fix: an answer to a repeating meeting covered the whole series** (#777,
  reported by 3v1n0). Accept, Maybe and Decline in the calendar now ask
  whether the answer is for that event only, that one and the ones after it,
  or all of them, and the reply to the organizer names the occurrences. An
  answer for all of them includes occurrences that were moved or changed.
  For "this and following" the series takes the new answer and the earlier
  occurrences, up to the last 100, are written out with the one they had.
  An answer mailed for a single occurrence, from the reader too, now names
  it in its own time zone; without it the organizer's calendar could miss
  the occurrence.

- **Fix: a crash when opening a reply in the Flatpak** (#774, reported by
  3v1n0). WebKit starts its processes through the Flatpak portal on the host
  and ends the whole app when one fails to start (WebKit bug 305344). The
  Flatpak now has its own `flatpak-spawn` ahead of the runtime's, which keeps
  WebKit waiting and tries up to three more times. Each failure and its
  reason goes to the log, and so into a crash report.

- **New: quoting only the selected text** (#775, requested by 3v1n0). With
  text selected in a message, its right-click menu has **Quote Selection**
  with Reply, Reply All and Forward. The quote keeps paragraphs, lists,
  links, tables and emphasis, and leaves out colors, pictures and text that
  does not show. It opens unfolded, text from an earlier quote stays a quote
  within it, and the forward attaches none of the message's files. The
  toolbar, the keys and the menu's own Reply quote the whole message as
  before.

- **New: more in Coming Up** (#773, requested by CDrummond). The day
  panel's list starts with what is left of today, events that have ended
  dropping out as they end. Settings → Calendars → Day Panel has **Show the
  day's hours**, which off leaves the panel to the list, and **Coming Up
  shows**, from 1 week to 90 days. Stored as `day_panel_hours` and
  `coming_up_days` in `calendar.toml`. The panel's header has a New Event
  button, the calendar's quick add, whose **New Event…** opens the editor
  on the panel's day.

- **Changed: the calendar's views switch at once**, without the crossfade.

- **New: update alerts.** The Flatpak, the AppImage and the RPM and DEB
  packages show a button above Settings in the account rail (at the bottom
  right of the classic sidebar) when a newer version is out. It opens a
  dialog with Update, Later and Skip This Version, and the burger menu has
  Check for Updates. The Flatpak updates through the Flatpak portal's update
  monitor, and offers only the restart when GNOME Software installed the
  update already. The AppImage compares its SHA-1 with its channel's
  `.zsync` header, downloads the new AppImage beside itself, checks it and
  renames it over itself. The packages read the index of each enabled
  `hylki` dnf or apt repository and give the command that installs the
  update. Restart Now goes through the restart helper. Settings → System →
  Check for updates turns the daily check off.

- **New: encrypting whenever every recipient has a key** (#759). An
  account's *OpenPGP* group has **Encrypt when every recipient has a key**:
  Encrypt turns on once each recipient has a key in the keyring, from
  Autocrypt, WKD or keys.openpgp.org, and off again when a recipient without
  one is added, unless Encrypt was pressed by hand. Stored as
  `encrypt_with_keys = true` in `accounts.toml`.

- **Fix: no password prompt for a locked key in the Flatpak** (#759). gpg,
  gpgsm and gpg-connect-agent passed the sandbox's session bus address
  (`/run/flatpak/bus`) on to the host's gpg-agent, so pinentry could not
  reach the desktop, fell back to a terminal and failed with "Inappropriate
  ioctl for device". Variables that name a path inside the sandbox are now
  left out, and the agent uses its own.

- **New: comparing fingerprints** (#759). The keys under Settings → OpenPGP
  show their whole fingerprint instead of the key ID, the first and last
  groups of four in bold, and the reader's OpenPGP details show the signing
  key's. Both Trust dialogs have a field for the fingerprint the key's owner
  gave: it says whether the two match, ignoring spaces, colons and case, and
  Trust is unavailable while they differ.

- **New: OpenPGP v6 keys** (#759). GnuPG does not read keys made to RFC 9580,
  so Hylki reads them with Sequoia and leaves every other key to GnuPG.
  Signatures made with a v6 key are checked in signed, clear-signed and
  encrypted mail (gpg decrypts, and stops at a v6 signature, so the signed
  message inside is taken from `gpg --unwrap`). Mail to a v6 key is signed by
  gpg and encrypted by Sequoia, to the user's own key as well, in a format
  gpg still reads. The keys are kept in the certificate store `sq` and
  `gpg-sq` share (`~/.local/share/pgp.cert.d`, or beside a gpg home that is
  not the default), and Trust on one is recorded in `checked-keys.toml` in
  Hylki's data folder. Found keys (Autocrypt, WKD, keyservers) go into a store
  beside Hylki's keyring of found keys, with the user ids for their address
  only. The user's own v6 keys are used from Sequoia's key store, the soft
  keys `sq` keeps in `~/.local/share/sequoia/keystore/softkeys`, through the
  store's own backend: they are listed with the GnuPG keys, sign, decrypt
  mail sent to them, and a v6 secret key imported in Hylki goes there. A
  locked key's password is asked for with gpg-agent's `GET_PASSPHRASE`, so
  it is the same pinentry and the agent caches it. When the From address has
  more than one key of the user's, turning on Sign or Encrypt lists them
  under the button, and a right click on either lists them again.
  Building now needs libclang, for Sequoia's OpenSSL bindings. See
  [OpenPGP v6 keys](docs/DOCUMENTATION.md#openpgp-encrypted-and-signed-mail).

- **New: a wider sidebar** (#769, requested by scotthews). Dragging the
  docked sidebar's right edge makes it wider, for long folder, calendar and
  address book names; it goes no narrower than its usual width, and a double
  click on the edge puts that back. The width is kept across restarts. The
  sidebar that slides out over the list from the rail has the same width,
  and in the phone layout the usual one. A widened sidebar folds to its rail
  at a wider window, where it would squeeze the panes.

- **Fix: window buttons on the left with the account rail** (#770). The
  desktop's window buttons came before the sidebar header's column over the
  rail, pushing Refresh and the column's line off the rail. They now sit
  after the line, left of the title, and the floating sidebar of a narrow
  window shows them in the same place. A click in its header within half a
  second of resting on the sidebar button opening it goes nowhere: it was
  meant for the button the panel slid over, and landed on Close.

- **Fix: the full sidebar flashed when a window widened out of the phone
  layout.** The first frame after the phone layout ended measured the panes
  as the phone lays them out, so the sidebar docked beside them for a frame
  before going back to its rail. The width is now measured once the panes
  are laid out for the desktop, and the sidebar keeps its rail, floating out
  over the panes, until there is room for it.

- **Fix: list previews on iCloud.** A server that once rejected the preview
  items in a summary fetch was remembered as rejecting them for good, so its
  rows showed a blank line where the text goes. The rejection now lasts a
  week and is then tried again, and one saved by an earlier version is tried
  again at the next launch. A row with no text to show no longer keeps the
  empty line under its subject.

- **Fix: moving, deleting or tagging thousands of messages at once.** As
  Mark as Read already did in 2.0.0, Archive, Delete, Mark as Spam, Not
  Spam, Move to Inbox, Move To, a drag onto a folder, Snooze, Delete
  Permanently and a tag put on or taken off now change the list at once and
  go to the server in chunks of 500 (20 on Microsoft 365), two at a time per
  account, so a message opened meanwhile waits for one chunk at most. The
  status bar counts, as in "Moving messages to Trash: 5500 of 20000…". A
  chunk the server refuses stops the rest, says how many messages were left
  where they were, and the folder shows what the server holds. The list
  dropped each moved message on its own and held the window for minutes at
  20,000; the server took the whole move as one request, ahead of everything
  else on the account; and a tag went one message at a time. Copy To and a
  move to another account read and store four messages at a time instead of
  asking for all of them at once. A folder that thousands of messages were
  moved into is indexed again the next time it is opened: it showed only its
  newest 200 until Hylki was restarted.

- **Changed: Trash and Junk have no unread count in the sidebar.** Mail
  there is on its way out, so, like Sent, they wear no chip, in an account's
  folders, Favorites or the unified Trash and Junk rows.
  **Settings → Sidebar → Show unread counts on Trash and Junk** brings the
  chips back. See
  [Unread counts on Trash and Junk](docs/DOCUMENTATION.md#unread-counts-on-trash-and-junk).

- **Changed: Empty Trash in Every Account lists the accounts in two
  columns**, each account on the left and its count on the right, where they
  were one centered line each with the count run on after the name. The
  Empty Trash and Empty Junk questions put "This cannot be undone." on a line
  of its own, and a dialog heading that fits on one line no longer sits in
  the room of two.

- **Fix: an account rail item named itself after a dialog closed.** Cancel
  on the Empty Trash question could leave the hover label of the last
  account in the rail showing until the next click. The label now shows only
  when the pointer moves over an item, not when GTK reports an enter it
  makes up itself as a dialog lets go of the pointer.

- **New: an event's own color** (#756, requested by rsx-xp). The event
  editor has a Color row under Calendar: the calendar's color by default, a
  palette color or any color, saved as the event's `COLOR`. Google,
  Microsoft 365 and Exchange drop the color when the event is saved, so there
  the row is greyed out and says which provider does not support it.
  iCloud, Nextcloud and Fastmail keep it.

- **New: past events are dimmed** (#760, requested by rsx-xp). Events that
  have ended are drawn faded, as declined meetings are, in the day, week and
  month views and the agenda. **Settings → Calendars → Appearance → Dim past
  events**, on by default, turns it off.

- **Fix: an event's popover selected its title** (#761). Clicking an event
  showed its title highlighted as if it could be edited, and typing did
  nothing. The popover now gives the focus to Edit.

- **Fix: the week view's hours jumped between weeks.** A week with more
  all-day rows than the one before made the strip above the hours taller and
  pushed the hours down the screen. The view now keeps the hours where they
  were.

- **Fix: the month view's day popover squeezed its titles** (#762). The
  popover stayed 320 pixels wide with a wide time column, which left each
  title a few letters a line. It now grows to fit its titles, up to a width
  where long ones wrap.

- **New: Hylki as the desktop's calendar application** (#767, requested by
  frenchy82). A second, hidden launcher (`co.hyprlab.Hylki.Calendar.desktop`,
  `hylki --calendar %U`) registers `text/calendar`, so GNOME Settings offers
  Hylki under Default Apps → Calendar. The calendar in GNOME Shell's clock
  menu then opens Hylki on its calendar: the Shell starts the calendar
  application with no arguments, which the main launcher would answer with
  the mail. An `.ics` file opened with Hylki, or any file that starts with
  `BEGIN:VCALENDAR`, goes to the calendar's Import Events question instead
  of a new message's attachments, waiting for the calendars to be listed when
  it starts the app.

- **Fix: `hylki --calendar` opened on the mail.** Started that way, or from
  the launcher's Calendar or Attachments action, Hylki showed the view and
  then went back to All Inboxes when the sidebar was first filled. The
  sidebar now starts on the view asked for.

- **Translations:** Brazilian Portuguese (PRs #758 and #768 by Jeferson
  Araujo): the dialogs for changing or deleting a repeating event, and the
  calendar's week and working-hours settings. German (PRs #763, #776,
  #779, #781 and #786 by Samuel Edlmeier), Simplified Chinese (PR #764 by
  lancelee25, and PR #772 by Leo Huo for the OpenPGP prompts), French (PRs
  #782 and #784 by frenchy82) and Spanish (PR #766 by Miguel Angel Nieto)
  updated, with 2923, 2884, 2922 and 2868 of 2923 translated.

## 2.1.0-beta.6 — 2026-12-11

- **Fix: notifications for mail waiting at startup had no face** (#693,
  reported by wokawoka). A notification waited a second and a half for its
  sender's face. At startup that lookup stood in line behind the list's own,
  one for every sender in it, and the notification went up with the app's
  icon. It now goes ahead of them, and on a slow connection the notification
  waits up to four seconds instead. When the wait still runs out, the
  notification shows the domain's icon if one is stored. Mail read on
  another device during that wait is no longer announced. Through the
  Flatpak on Plasma, a notification posted again for the same account no
  longer leaves the earlier one on screen beside it.

- **New: Ctrl+I loads remote content** (#785, requested by TiemenSch). The
  key loads the blocked remote content of the message being read, as the
  bar's **Load** does, in the main window and a message's own, as in
  Evolution. A composer keeps Ctrl+I for italic.

- **Translations:** German (PR #786 by Samuel Edlmeier) and French (PR #784
  by frenchy82) updated, with 2923 and 2922 of 2923 strings translated.

## 2.1.0-beta.5 — 2026-12-10

- **Fix: switching the calendar's view forgot the day panel** opened since
  the calendar was first shown, at the next start.

- **New: attached messages shown in full** (#778, requested by adri99-net).
  Messages attached to a message, as in a mailing list digest or mail
  forwarded as an attachment, are shown below it, each with its own header
  and files. A click on a header closes or opens that message, and a double
  click opens it in its own window. Up to 30 messages or 4 MB open by
  themselves; the rest show their header. They follow the remote content
  choice of the message they came with, and print with it. Encrypted ones
  stay files. Settings → Conversations → **Show attached messages in full**
  turns it off. Stored as `attached_messages` in `privacy.toml`.

- **New: Refresh at the bottom of the sidebar** (#780, requested by polgiron).
  Settings → Sidebar → Layout has **Refresh button position**. At the bottom,
  Refresh is in the account rail above Settings, with the sidebar open,
  folded or slid out over the panes, and the account circles move up into
  its place at the top. The top stays the default, and the classic layout keeps it there.
  Stored as `refresh_bottom` in `privacy.toml`.

- **Fix: the main menu button went missing from a folded sidebar** when the
  classic layout was turned on or off while it was folded, until the sidebar
  was opened.

- **Fix: an answer to a repeating meeting covered the whole series** (#777,
  reported by 3v1n0). Accept, Maybe and Decline in the calendar now ask
  whether the answer is for that event only, that one and the ones after it,
  or all of them, and the reply to the organizer names the occurrences. An
  answer for all of them includes occurrences that were moved or changed.
  For "this and following" the series takes the new answer and the earlier
  occurrences, up to the last 100, are written out with the one they had.
  An answer mailed for a single occurrence, from the reader too, now names
  it in its own time zone; without it the organizer's calendar could miss
  the occurrence.

- **Fix: a crash when opening a reply in the Flatpak** (#774, reported by
  3v1n0). WebKit starts its processes through the Flatpak portal on the host
  and ends the whole app when one fails to start (WebKit bug 305344). The
  Flatpak now has its own `flatpak-spawn` ahead of the runtime's, which keeps
  WebKit waiting and tries up to three more times. Each failure and its
  reason goes to the log, and so into a crash report.

- **Translations:** German (PRs #779 and #781 by Samuel Edlmeier) and French
  (PR #782 by frenchy82) updated, with 2920 and 2915 of 2922 strings
  translated.

## 2.1.0-beta.4 — 2026-12-09

- **New: quoting only the selected text** (#775, requested by 3v1n0). With
  text selected in a message, its right-click menu has **Quote Selection**
  with Reply, Reply All and Forward. The quote keeps paragraphs, lists,
  links, tables and emphasis, and leaves out colors, pictures and text that
  does not show. It opens unfolded, text from an earlier quote stays a quote
  within it, and the forward attaches none of the message's files. The
  toolbar, the keys and the menu's own Reply quote the whole message as
  before.

- **New: more in Coming Up** (#773, requested by CDrummond). The day
  panel's list starts with what is left of today, events that have ended
  dropping out as they end. Settings → Calendars → Day Panel has **Show the
  day's hours**, which off leaves the panel to the list, and **Coming Up
  shows**, from 1 week to 90 days. Stored as `day_panel_hours` and
  `coming_up_days` in `calendar.toml`. The panel's header has a New Event
  button, the calendar's quick add, whose **New Event…** opens the editor
  on the panel's day.

- **Changed: the calendar's views switch at once**, without the crossfade.

- **Translations:** German (PR #776 by Samuel Edlmeier) updated, with 2914 of
  2915 strings translated.

## 2.1.0-beta.3 — 2026-12-08

- **New: update alerts.** The Flatpak, the AppImage and the RPM and DEB
  packages show a button above Settings in the account rail (at the bottom
  right of the classic sidebar) when a newer version is out. It opens a
  dialog with Update, Later and Skip This Version, and the burger menu has
  Check for Updates. The Flatpak updates through the Flatpak portal's update
  monitor, and offers only the restart when GNOME Software installed the
  update already. The AppImage compares its SHA-1 with its channel's
  `.zsync` header, downloads the new AppImage beside itself, checks it and
  renames it over itself. The packages read the index of each enabled
  `hylki` dnf or apt repository and give the command that installs the
  update. Restart Now goes through the restart helper. Settings → System →
  Check for updates turns the daily check off.

- **New: encrypting whenever every recipient has a key** (#759). An
  account's *OpenPGP* group has **Encrypt when every recipient has a key**:
  Encrypt turns on once each recipient has a key in the keyring, from
  Autocrypt, WKD or keys.openpgp.org, and off again when a recipient without
  one is added, unless Encrypt was pressed by hand. Stored as
  `encrypt_with_keys = true` in `accounts.toml`.

- **Changed: the OpenPGP key is chosen from Sign and Encrypt** (#759). When
  the From address has more than one key of the user's, turning on Sign or
  Encrypt lists them under the button, and a right click on either lists
  them again. The Send menu no longer lists them.

- **Fix: no password prompt for a locked key in the Flatpak** (#759). gpg,
  gpgsm and gpg-connect-agent passed the sandbox's session bus address
  (`/run/flatpak/bus`) on to the host's gpg-agent, so pinentry could not
  reach the desktop, fell back to a terminal and failed with "Inappropriate
  ioctl for device". Variables that name a path inside the sandbox are now
  left out, and the agent uses its own.

## 2.1.0-beta.2 — 2026-12-08

- **New: comparing fingerprints** (#759). The keys under Settings → OpenPGP
  show their whole fingerprint instead of the key ID, the first and last
  groups of four in bold, and the reader's OpenPGP details show the signing
  key's. Both Trust dialogs have a field for the fingerprint the key's owner
  gave: it says whether the two match, ignoring spaces, colons and case, and
  Trust is unavailable while they differ.

- **New: the user's own OpenPGP v6 keys** (#759). They are used from
  Sequoia's key store, the soft keys `sq` keeps in
  `~/.local/share/sequoia/keystore/softkeys`, through the store's own
  backend: they are listed with the GnuPG keys, sign, decrypt mail sent to
  them, and a v6 secret key imported in Hylki goes there. A locked key's
  password is asked for with gpg-agent's `GET_PASSPHRASE`, so it is the same
  pinentry and the agent caches it. When the From address has more than one
  key of the user's, the Send menu lists them for the message.

- **New: a wider sidebar** (#769, requested by scotthews). Dragging the
  docked sidebar's right edge makes it wider, for long folder, calendar and
  address book names; it goes no narrower than its usual width, and a double
  click on the edge puts that back. The width is kept across restarts. The
  sidebar that slides out over the list from the rail has the same width,
  and in the phone layout the usual one. A widened sidebar folds to its rail
  at a wider window, where it would squeeze the panes.

- **New: Hylki as the desktop's calendar application** (#767, requested by
  frenchy82). A second, hidden launcher (`co.hyprlab.Hylki.Beta.Calendar.desktop`,
  `hylki --calendar %U`) registers `text/calendar`, so GNOME Settings offers
  Hylki under Default Apps → Calendar. The calendar in GNOME Shell's clock
  menu then opens Hylki on its calendar. An `.ics` file opened with Hylki,
  or any file that starts with `BEGIN:VCALENDAR`, goes to the calendar's
  Import Events question instead of a new message's attachments.

- **Fix: window buttons on the left with the account rail** (#770). The
  desktop's window buttons came before the sidebar header's column over the
  rail, pushing Refresh and the column's line off the rail. They now sit
  after the line, left of the title, and the floating sidebar of a narrow
  window shows them in the same place. A click in its header within half a
  second of resting on the sidebar button opening it goes nowhere: it was
  meant for the button the panel slid over, and landed on Close.

- **Fix: the full sidebar flashed when a window widened out of the phone
  layout.** The sidebar now keeps its rail, floating out over the panes,
  until there is room for it.

- **Fix: `hylki --calendar` opened on the mail.** Started that way, or from
  the launcher's Calendar or Attachments action, Hylki showed the view and
  then went back to All Inboxes when the sidebar was first filled.

- **Translations:** Simplified Chinese (PR #764 by lancelee25, and PR #772
  by Leo Huo for the OpenPGP prompts) complete, all 2884 strings. German
  (PR #763 by Samuel Edlmeier) and Spanish (PR #766 by Miguel Angel Nieto)
  updated, with 2868 of 2884 translated. Brazilian Portuguese (PR #768 by
  Jeferson Araujo): the calendar's week and working-hours settings.

## 2.1.0-beta.1 — 2026-12-06

- **New: OpenPGP v6 keys** (#759). GnuPG does not read keys made to RFC 9580,
  so Hylki reads them with Sequoia and leaves every other key to GnuPG.
  Signatures made with a v6 key are checked in signed, clear-signed and
  encrypted mail (gpg decrypts, and stops at a v6 signature, so the signed
  message inside is taken from `gpg --unwrap`). Mail to a v6 key is signed by
  gpg and encrypted by Sequoia, to the user's own key as well, in a format
  gpg still reads. The keys are kept in the certificate store `sq` and
  `gpg-sq` share (`~/.local/share/pgp.cert.d`, or beside a gpg home that is
  not the default), and Trust on one is recorded in `checked-keys.toml` in
  Hylki's data folder. Found keys (Autocrypt, WKD, keyservers) go into a store
  beside Hylki's keyring of found keys, with the user ids for their address
  only. The user's own keys stay in GnuPG. Building now needs libclang, for
  Sequoia's OpenSSL bindings. See
  [OpenPGP v6 keys](docs/DOCUMENTATION.md#openpgp-encrypted-and-signed-mail).

- **Fix: list previews on iCloud.** A server that once rejected the preview
  items in a summary fetch was remembered as rejecting them for good, so its
  rows showed a blank line where the text goes. The rejection now lasts a
  week and is then tried again, and one saved by an earlier version is tried
  again at the next launch. A row with no text to show no longer keeps the
  empty line under its subject.

- **Fix: moving, deleting or tagging thousands of messages at once.** As
  Mark as Read already did in 2.0.0, Archive, Delete, Mark as Spam, Not
  Spam, Move to Inbox, Move To, a drag onto a folder, Snooze, Delete
  Permanently and a tag put on or taken off now change the list at once and
  go to the server in chunks of 500 (20 on Microsoft 365), two at a time per
  account, so a message opened meanwhile waits for one chunk at most. The
  status bar counts, as in "Moving messages to Trash: 5500 of 20000…". A
  chunk the server refuses stops the rest, says how many messages were left
  where they were, and the folder shows what the server holds. The list
  dropped each moved message on its own and held the window for minutes at
  20,000; the server took the whole move as one request, ahead of everything
  else on the account; and a tag went one message at a time. Copy To and a
  move to another account read and store four messages at a time instead of
  asking for all of them at once. A folder that thousands of messages were
  moved into is indexed again the next time it is opened: it showed only its
  newest 200 until Hylki was restarted.

- **Changed: Trash and Junk have no unread count in the sidebar.** Mail
  there is on its way out, so, like Sent, they wear no chip, in an account's
  folders, Favorites or the unified Trash and Junk rows.
  **Settings → Sidebar → Show unread counts on Trash and Junk** brings the
  chips back. See
  [Unread counts on Trash and Junk](docs/DOCUMENTATION.md#unread-counts-on-trash-and-junk).

- **Changed: Empty Trash in Every Account lists the accounts in two
  columns**, each account on the left and its count on the right, where they
  were one centered line each with the count run on after the name. The
  Empty Trash and Empty Junk questions put "This cannot be undone." on a line
  of its own, and a dialog heading that fits on one line no longer sits in
  the room of two.

- **Fix: an account rail item named itself after a dialog closed.** Cancel
  on the Empty Trash question could leave the hover label of the last
  account in the rail showing until the next click. The label now shows only
  when the pointer moves over an item, not when GTK reports an enter it
  makes up itself as a dialog lets go of the pointer.

- **New: an event's own color** (#756, requested by rsx-xp). The event
  editor has a Color row under Calendar: the calendar's color by default, a
  palette color or any color, saved as the event's `COLOR`. Google,
  Microsoft 365 and Exchange drop the color when the event is saved, so there
  the row is greyed out and says which provider does not support it.
  iCloud, Nextcloud and Fastmail keep it.

- **New: past events are dimmed** (#760, requested by rsx-xp). Events that
  have ended are drawn faded, as declined meetings are, in the day, week and
  month views and the agenda. **Settings → Calendars → Appearance → Dim past
  events**, on by default, turns it off.

- **Fix: an event's popover selected its title** (#761). Clicking an event
  showed its title highlighted as if it could be edited, and typing did
  nothing. The popover now gives the focus to Edit.

- **Fix: the week view's hours jumped between weeks.** A week with more
  all-day rows than the one before made the strip above the hours taller and
  pushed the hours down the screen. The view now keeps the hours where they
  were.

- **Fix: the month view's day popover squeezed its titles** (#762). The
  popover stayed 320 pixels wide with a wide time column, which left each
  title a few letters a line. It now grows to fit its titles, up to a width
  where long ones wrap.

- **Translations:** Brazilian Portuguese (PR #758 by Jeferson Araujo): the
  dialogs for changing or deleting a repeating event.

## 2.0.0 — 2026-12-04

Everything from 1.51.0-beta.1 to 2.0.0-beta.5. A major release because the
account rail becomes the sidebar's layout on every install, existing ones
included; Classic layout goes back to the old one. Also a calendar beside the
mail with CalDAV accounts, a one-pane layout for phones, verification codes
with Copy Code, mbox files, plain text in the reader, conversation rows that
name everyone who wrote, and the Danish translation.

- **New: the account rail.** The sidebar's layout is now a strip of
  account circles down the left of the sidebar, under an Inboxes button
  ringed in its accounts' colors, which turns and glows under the
  pointer, with Attachments,
  Calendars, Contacts and the Outbox at its foot. The sidebar then lists
  only what is picked in the strip: one account's folders, tags and labels,
  or the unified views. Clicking an account opens the folder last open in
  it. Collapsed, the sidebar is the strip alone. It is the layout for every
  install, existing ones included, with no dialog on the first launch.
  **Main Menu → Layout → Classic Layout**, Ctrl+Shift+L or **Settings →
  Sidebar → Classic layout**, off by default, goes back to the old layout.
  See [The account rail](docs/DOCUMENTATION.md#the-account-rail).

- **Changed: the collapsed sidebar is 64px wide**, the account rail's own
  width, in place of 80px, with the account rail or without it.

- **Changed: the sidebar keeps one width** as the window is resized, the
  320px with the account rail and 256px without it, in place of a fifth
  of the window's.
  Below the width that leaves the list and the reader their room beside
  it, the sidebar goes to its rail, as it did below 1094px.

- **Changed: Settings → Accounts.** Mail Accounts is now **Accounts**, and
  lists every account by type: **Mail**, then **Contacts** (the address
  books, CardDAV accounts and LDAP directories that were in Settings →
  Contacts) and **Calendars** (the accounts that were in Settings →
  Calendars). Their pages open over Accounts. Settings → Contacts and
  Settings → Calendars keep their other settings.

- **Changed: Message List, Conversations, Reading and Composing in
  Settings are split into groups** in place of one long list each:
  Avatars and Tags, Search and Selection and Swipe Actions; Message List,
  Reading Pane and Attachments; Message Header, Fonts and Colors and Plain
  Text; Composer, Formatting, Replies and Signatures, Sending and Read
  Receipts. The settings themselves are unchanged.

- **Changed: Show Accounts works with the account rail**, hiding the
  account circles and leaving the unified views. It is greyed out, the
  accounts shown, only while there is no unified section to work from: one
  account, or every unified row off. Settings → Sidebar calls it **Show
  accounts**.

- **Changed: Contacts has an on/off switch**, at the top of Settings →
  Contacts as Calendars has, and in Settings → Sidebar → Footer. A
  placement left at Off becomes the switch, off.

- **Changed: the attachments gallery's controls are in the sidebar beside
  the account rail.** While Attachments is open, the sidebar shows the view,
  account, type, sort and folder controls under its search, with the count
  at its foot. Without the rail the gallery keeps its footer
  and search bar.

- **Changed: the modules' searches are the top of their sidebar beside the
  account rail.** Attachments, the calendar and Contacts each have a search
  field there, always shown, in place of a heading with the module's name;
  Ctrl+F puts the cursor in it and Esc empties it.

- **Changed: Attachments and Contacts have no title in the header.** The
  rail and the sidebar already say which is open.

- **Changed: Favorites, Filters and Tags have a switch each** in
  Settings → Sidebar → Unified, in place of the Off placement; a section
  placed Off is switched off. They are always rows of the unified section,
  above the accounts: the Sections group, with its placements and Section
  style, is gone.

- **New: Settings → Sidebar → Unified → Show unified section** turns the
  unified section off, as with one account, in every layout. Favorites,
  Filters and Tags across accounts go with it, and beside the account rail
  the Inboxes button does; each account then lists its own Favorites, Tags
  and filter folders. Off, the group's other switches are greyed out; with
  one account, the whole group is, the new switch included.

- **New: a Starred row for every account.** An account that keeps a star
  as a flag, with no Starred folder (most servers but Gmail and Proton
  Bridge), has one after its Inbox all the same, listing its starred mail
  wherever it is filed, whatever the unified section shows.

- **Changed: a new account gets a color of its own.** It is picked at
  random from the desktop's accent colors, one no other account wears
  while any is left, until it is changed in the account's settings. An
  account opened in its settings without a color shows the one the sidebar
  gives it, so saving it no longer turns it blue.

- **Changed: the gallery's size slider sets how many thumbnails go in a
  row.** It starts in the middle at six, goes up to eleven, and down to one
  that fills the width. PDF thumbnails render at twice the width so a large
  one stays sharp.

- **Changed: a folded folder counts the unread mail it hides** (#722). A
  folder folded over its sub-folders adds their unread counts to its own,
  and a folded Folders heading shows the unread count of every folder under
  it. Junk, Trash, Drafts and Sent are left out.

- **Changed: a new-mail notification for several messages shows the
  newest sender's face** (#693), the sender its text names, in place of the
  app's icon. Mail waiting when Hylki starts is announced this way, so those
  notifications had no face.

- **New: verification codes** (#723, PR #733 by Slomo). A new message that
  delivers a one-time sign-in code has the code in its notification, with a
  **Copy Code** button in place of the third button, and the message shows
  it in a banner with **Copy Code** for a day after it arrived. The code is
  found on the computer, from text already downloaded. **Settings →
  General → Verification Codes** turns it off, says what a copy from a
  notification does to the message (nothing, mark it as read, or move it
  to Trash) and lists senders to ignore. Detection is adapted from the
  Vericode add-on for Thunderbird (MIT). See
  [Verification codes](docs/DOCUMENTATION.md#verification-codes).

- **New: verification codes are notified with desktop notifications off.**
  **Settings → General → Verification Codes → Always notify about codes**,
  on by default, posts a notification for new mail with a code, with **Copy
  Code** and no sound, while **Desktop notifications** keeps every other one
  away. A code that is only in the body is notified once the body is in, up
  to 15 minutes after the mail arrived.

- **Changed: Copy Code in a notification says Code copied in a pill at the
  top of the screen**, drawn as a toast, in place of a window in the middle
  of it.

- **New: POP3 accounts have folders** (PR #736 by lancelee25): Trash, Archive
  and Junk, and any folder made with New Folder, kept on this computer.
  Deleting a message on a POP3 account failed with "No Trash folder
  available", and Archive and Junk had nowhere to go. Delete now moves mail to
  Trash, and a message leaves the server when Trash or Junk is emptied or it
  is deleted with Shift+Delete. See [POP3 folders](docs/DOCUMENTATION.md#pop3-folders).

- **Fixed: Empty Trash counted more mail than the sidebar showed** (#676,
  reported by DarkStarCrashes123). Mail moved to Trash or Junk was taken
  off its old folder's total at once but added to the new folder's only
  when the server next counted it, so Trash could read 90 while Empty
  Trash, counting on the server, said 96. A move now adds to its
  destination's total as it is sent, Undo counts both folders again, and
  the Empty question opens with the sidebar's number; the server's count,
  when it arrives, sets both.

- **Fixed: a JMAP server's own identities were missing from Settings**
  (#742, reported by Michael-Zebratrix). OpenPGP's **Generate** and
  **Settings → Composing → Send new messages from** listed only accounts
  and their aliases; they now list the server's identities too, and follow
  account changes made while Settings is open.

- **Fixed: Hylki closed when the message list changed under date headings**
  (#449, reported by 3v1n0). Switching to a folder or All Inboxes, or a
  rebuild after new mail, could change which heading the rows on screen
  sat under without telling GTK until the list's length changed, and GTK
  4.22 aborted when it walked a heading that was no longer there. The
  list now tells GTK of each change in the order it makes them. GTK 4.24
  did not abort.

- **Fixed: the Appearance icon took 28 MB.** It carried nine full-size
  pictures left over from the tool that drew it, none of them visible,
  which GTK decoded at startup. It is now the drawing alone, and looks the
  same.

- **Fixed: Hylki held about 200 MB for an emoji chooser nobody opened.**
  Settings was built at startup with the account editor's emoji chooser in
  it, and a chooser draws every emoji there is when it is made. Choosers
  are now made when first opened, and five minutes after the last one
  closed they are let go of with the glyphs they drew, which with a color
  emoji font such as Noto Color Emoji came to 200 to 600 MB.

- **Fixed: Save as File on a conversation saved one of its messages**
  (#398). A conversation's row in the list saved its first message alone.
  It now saves every message of the conversation, oldest first, as one mbox
  file, which **Settings → Accounts → On This Computer → Import** reads
  back. The
  command palette has **Save as File…** too, for the message or
  conversation open in the reader.

- **New: mbox files open in Hylki** (#398, requested by 3v1n0). A `.mbox`
  file, such as a conversation saved with Save as File, or a Thunderbird
  folder, opens from GNOME Files, the command line or **Open Message
  File…**. Up to 50 messages show as one conversation, oldest first; a
  bigger file opens as a searchable list of its messages, each rendered
  when it is opened. The file is read off the main loop, so a folder of
  thousands opens without the window stopping. **Copy All To…** stores
  every message in a folder of any account, read and starred as the file
  marks them. Messages the file marks as deleted are left out.

- **New: Open Message File… in the main menu, and Ctrl+O** (#398). It was
  only in the command palette.

- **New: plain text in the reader** (#747, requested by 3v1n0). A message
  sent with both a formatted and a plain-text version has **Show Plain
  Text** under **View** in its menu, which shows the plain-text version in
  its card, and **Show Formatted Text** goes back; Ctrl+Shift+T switches
  between them. A message sent without one shows the text of its
  formatted version. **Settings → Reading → Always display in plain
  text**, off by default, shows every message that has a plain-text
  version as that version. Off, messages render as before, once
  each. See [Plain text](docs/DOCUMENTATION.md#plain-text).

- **New: subscribing to a calendar behind a password** (PR #751 by
  bjesus). A `webcal://` or `.ics` address with a user name and password
  in it, as in `https://name:password@example.com/calendar.ics`, now signs
  in with them. The user name is kept with the calendar and the password
  in the keyring, not in the address, and deleting the calendar removes
  the password.

- **New: hiding the sidebar's New Message button** (#750, requested by
  neonmaus). **Settings → Sidebar → Show New Message button**, on by
  default, **Main Menu → Layout → New Message Button** or Ctrl+Shift+B
  turn it off, and the **+** at the end of the message list's header,
  until now shown only while the sidebar is folded, is then always there
  to start a new message. Right-clicking or holding the **+** offers
  **New Message from Template…**, as the button does. In a composer,
  Ctrl+Shift+B still goes to Bcc.

- **New: a conversation's row names everyone who wrote in it** (#752,
  requested by 3v1n0), in place of only who wrote last: by first name, who
  started it first, then the others in the order they last wrote, as in
  "Ann, Bob, me". When the row has no room for them all, or more than five
  wrote, the middle gives way to an ellipsis, "Ann … Carol, me", keeping
  as many of the latest as fit, and the tooltip names everyone in full and
  who started it. Those with unread mail in the folder are in bold. **Settings → Conversations →
  Show all senders**, on by default, switched off, goes back to the last
  sender alone. See
  [Message list layout](docs/DOCUMENTATION.md#message-list-layout).

- **Fixed: marking thousands of messages read froze the window.** Mark
  as Read on a folder, or read and star changes on a selection of 100
  messages or more, now change the list, the counts and the reader at
  once, and go to the server in chunks of 500 (20 on Microsoft 365), two
  at a time per account, so opening a message or another folder waits
  for one chunk at most. The refresh button spins and the status bar
  counts, as in "Marking messages as read: 5500 of 20000…", until the
  last is stored. A chunk the server refuses stops the rest, says how
  many messages were left unchanged, and the folder shows what the
  server holds. Each chunk is one silent IMAP STORE and one cache
  transaction; a whole-folder Mark as Read no longer has the server
  answer for every message.

- **Fixed: Ctrl+A selected only part of a long list.** It took only the
  rows put on screen so far, 5,948 of an Archive of 20,867 unread
  filtered to Unread. Ctrl+A and the * keys now select through to the end
  of the list.

- **Fixed: Reply to a message you sent was addressed to you** (#749,
  reported by martin-ribot). It now goes to the message's To recipients,
  or its first Cc recipient when it had no To, as Reply All already did.
  A message sent only to yourself is still answered to you.

- **Fixed: a forward started from the account's address** (#157). Mail
  sent to one of the account's aliases is now forwarded from that alias,
  as a reply to it is answered from it.

- **Fixed: a reply edited in the Outbox went out as a new conversation**
  (#741). Opening a queued message from the Outbox dropped its In-Reply-To
  and References headers, so the edited reply was not threaded under the
  message it answered, and mailing list archives filed it under the
  conversation's first message. The edited message now keeps both.

- **Fixed: NetEase accounts (163.com, 126.com, yeah.net) opened no folder**
  (PR #735 by lancelee25). The server answered "Unsafe Login" to every folder
  until the client had identified itself, though signing in and listing the
  folders worked. Hylki now sends the IMAP ID command (RFC 2971) after
  signing in to a server that offers it.

- **Fixed: an idle Hylki wrote to its cache all day** (#737, fixed by
  jeremylanger), as much as 3 GB an hour with no mail arriving. Every sync
  saved again the headers the cache already held, and each save rewrote the
  message's index entries even when nothing had changed. A header that has
  not changed is now left alone.

- **Fixed: the gallery's Folders popover clipped its list's corners as it
  scrolled.**

- **Fixed: the sidebar button showed the mail, not the Attachments
  controls, in a narrow window.** With the account rail, the sidebar that
  slides out over a narrow window now shows the gallery's controls while
  Attachments is open, and the searches of Attachments, the calendar and
  Contacts, as the docked sidebar does.

- **Fixed: the collapsed sidebar was narrower than the account rail at a
  text scale under 1.0**, cutting off the strip's circles. The sidebar's
  widths are now measured in pixels: collapsed, it is always the strip's
  64px, and expanded, the folders' share still follows the text size.

- **Fixed: snapping the window to half the screen opened Attachments.**
  Narrowing the window hid the widget that had the keyboard focus, GTK
  moved the focus on to the rail's Attachments button, and a sidebar list
  took a row getting the focus for a click. The sidebar's lists now open a
  view only for a click, a touch, a key or the app's own choice.

- **Fixed: no folders on servers that send attributes such as
  `\ArchiveInbox`** (#730). The IMAP parser read `\ArchiveInbox` as
  `\Archive` and failed the whole folder list ("Could not list folders"),
  as on Active24 (imap.websupport.cz). Attributes that begin with a
  standard one's name are now left out of LIST replies before they are
  read; Hylki uses none of them.

- **Fixed: Working Hours and the list's date range ended "An" in German**
  (#734), the recipient's word, in place of "Bis". "From" and "To" for a
  time span are now strings of their own for translators, with the context
  "time range", apart from a message's sender and recipients. Every other
  language keeps the words it had until its translator changes them.

- **Fixed: a GLib critical in the log on every read of a desktop setting**
  (#732), `g_variant_get_variant: assertion failed`. Values from the
  settings portal are now unboxed only while they are boxed.

- **Fixed: Calendar and Contacts docked the full sidebar in a narrow
  window**, such as one tiled to half the screen, where the mail and
  Attachments keep the rail and float the sidebar over the page. The width
  at which the sidebar goes to its rail followed the page on show, and
  theirs are far narrower than the mail's. It now goes by the mail's
  whichever page is up.

- **Fixed: typing in a Markdown or HTML source message took seconds per
  key when it held a picture** (#738), such as one quoted from the message
  replied to. The picture's base64 sat in the field as one line of
  megabytes, which WebKit laid out again on every key. The field now shows
  a short `hylki-inline:` address in its place, and the picture goes back
  in whenever the text is read: to send, to save a draft, to preview or to
  switch format.

- **Changed: the calendar list has no More button on each calendar.** Its menu
  is on a right click, or a touch held on the calendar.

- **New: the calendar's loading spinner says what it is reading.** Its
  tooltip names the calendars still loading, or the calendar list.

- **New: New Message in the list's header while the sidebar is folded.**
  A **+** after the sort and filter button starts a new message, as the
  sidebar's New Message does. It is not there while the sidebar is open.

- **Fixed: the list's sort and filter button stood off the pane's edge.**
  The hidden Focus Mode button still took a gap beside it; the button now
  sits as far from the edge as the sidebar button does from the other.

- **New: Settings → Composing → Composer appearance** (#746): Light, Dark
  or System, the default, for the text of a new message on screen. It sets
  where the composer's Light / Dark Mode switch starts, and changing it
  redraws open composers too. The message sent is not affected.

- **New: Settings in the account rail.** A gear at the foot of the
  strip, under a rule of its own, opens Settings, as **Main Menu →
  Settings** does.

- **Fixed: Settings took up to half a second to open**, and Hylki paused
  for about 300ms soon after launch to build it ahead of time. Each page of
  Settings is now built the first time it is shown.

- **Changed: the account rail names an item the moment the pointer is on
  it**, beside the strip, in place of a tooltip after a wait: an account's
  name and address, or Inboxes, Outbox, Attachments, Calendars or Contacts.

- **Changed: the reader cuts from one message to the next** in place of
  an 80ms fade, and from the empty pane to the first message.

- **New: a touch held on anything with a right-click menu opens it**, as
  it already did on a message in the list (#728): folders, accounts and the
  unified rows in the sidebar, Favorites, contacts and address books,
  calendars, events and the calendar's grid, files in the gallery, the
  attachment drawer and the composer, recipients, and the list's column
  headings. The card's menu in the reader is placed by where the touch
  began.

- **Changed: the collapsed account rail has no New Message button.** It is
  in the sidebar the rail floats out, and on Ctrl+N.

- **Fixed: the floating sidebar's header ignored the account rail.** Refresh
  now sits centred over the strip, and the strip's line runs up to the top
  edge, as in the docked sidebar.

- **New: the sidebar slides out from its button.** Resting the pointer on
  the folded sidebar's button for half a second floats the full sidebar
  over the panes, with the button on its edge to keep it open; it folds
  again once the pointer leaves. **Settings → Sidebar → Layout → Show the
  sidebar when hovering its button**, on for every install, replaces
  expanding on hover over the rail. F9 and **Main Menu → Layout → Collapse
  Sidebar** do what the button does.

- **Changed: Focus Mode keeps the sidebar's layout.** The account rail or
  the classic layout and Settings → Sidebar stay as they are; **Fold the
  sidebar** folds it while the mode is on, and the button only slides it
  out over the panes. The sidebar's heading reads Focus Mode and turns into
  a Disable button under the pointer.

- **New: the account rail's circles have the account menu**, on a right
  click or a touch held, as the account's heading has in the classic
  layout.

- **Changed: On This Computer shows a computer icon** in its circle, in
  the sidebar, the account rail and Settings, in place of initials (#552).
  A picture or emoji picked for it still comes first.

- **Fixed: calendar search missed events more than a year back** (#739).
  It covered a year back and two ahead, and stopped at 300 results. It now
  reads every event; a series that repeats for ever stops two years ahead.
  Upcoming events come first, then past ones, latest first, and a date
  outside this year shows the year.

- **Fixed: the About window opened with a scroll bar.** It now takes the
  height of its page, up to the screen's.

- **Changed: the calendar's calendars are in the sidebar beside the
  account rail.** While the calendar is open, the sidebar lists them under
  its search in place of the mail, with Show All and Add Calendar
  at its foot, and the header's Calendars button is hidden. Without the
  rail the popover stays.

- **Changed: Contacts has a fixed place in the sidebar.** It is always in
  the footer. Without the account rail it is also the last unified row,
  its address books under it, or below the folders with a single account.
  With the rail, the sidebar lists the address books in place of the mail
  while Contacts is open. The Contacts placement setting and the address
  book dropdown over the contact list are gone.

- **Changed: Settings → Sidebar is regrouped.** **Layout** (the account
  rail, accounts in the sidebar, the view at startup, remembering the
  layout, showing the sidebar from its button and unread dots on both rails),
  **Folders**, **Unified** (with Favorites, Filters and Tags), a new
  **Footer** group with Attachments, Calendars and Contacts side by side,
  and **Icon rail**, greyed out while the account rail is on. The Calendars
  switch there is the same one as in Settings → Calendars. The icon rail's
  Attachments, Calendars and Contacts are spaced as the account rail's.

- **Changed: Main Menu → Layout.** Account Rail, Show Accounts, Reading
  Pane, Day Panel, Focus Mode and Fullscreen are now in a Layout submenu of
  the main menu, under Settings.

- **New: compose windows can go behind the main window** (#729). A compose
  window stays above the main window, so going back to it to read other
  mail left the message being written on top. **Settings → Composing → Keep
  compose windows above the main window**, on by default, switched off lets
  it stack like any other window. Open compose windows follow it at once.

- **New: Calendar** (#715). **Calendars** in the sidebar's footer shows
  every calendar Evolution Data Server keeps (GNOME Calendar's, GNOME
  Online Accounts', CalDAV accounts set up here), or calendars of Hylki's
  own without it, in day, week, month, year and list views. Events are made
  by dragging, by double-clicking or by a sentence typed into quick add,
  moved and stretched by dragging, and edited in full: repeats by any rule,
  with changes to one occurrence, the ones after it or all of them, alerts,
  busy or free, invitees, notes. Invitations go out by mail, answers to
  them are mailed from the calendar, and **Add to Calendar** and **Accept**
  on an invitation in the reader write it to the calendar. Calendars can be
  made, subscribed to by address, imported from `.ics`, recolored, hidden
  and searched. **Settings → Calendars** sets the week, working hours,
  new-event defaults and reminders, which show here where the desktop's
  alarm service does not run, and its first switch turns the calendar off
  altogether. Keys are in [Keyboard shortcuts](docs/KEYBOARD_SHORTCUTS.md#calendar).

- **New: the day panel** (#715). One day's hours down the right of the
  window, with the week ahead under them, beside the mail, Contacts or the
  attachments. The calendar button at the right of the reader's toolbar,
  **Main Menu → Layout → Day Panel** or Ctrl+Shift+D shows and hides it.

- **New: CalDAV accounts** (#715). The account form in Settings → Contacts
  (now **CalDAV and CardDAV Server**) has a **Calendars** switch, on by
  default, that keeps the account's calendars too, from the service's
  calendar server for iCloud, Fastmail and Yahoo. **Settings → Calendars →
  Accounts** lists every account the calendars come from (GNOME Online
  Accounts, CardDAV accounts, Evolution's), each with a badge, a switch
  that shows or hides its calendars and a page with a switch per calendar,
  and adds a CalDAV server alone with presets for iCloud, Fastmail,
  Nextcloud and Yahoo. Mail accounts whose service keeps calendars nobody
  has added yet are offered under **From Your Mail Accounts**.

- **New: Send asks about an empty subject** (#726). A message with no
  subject, or spaces alone, asks "Send Without a Subject?" first. **Send
  Anyway** sends it, after the attachment reminder if that applies, and
  **Cancel** puts the cursor in the subject, showing the field rows of a
  compact reply. **Settings → Composing → Ask before sending without a
  subject** turns it off; it is on by default.

- **New: message totals in the sidebar** (#720). **Settings → Sidebar →
  Show message totals** shows how many messages each folder holds beside
  its unread count, in gray, as the server counts them, and each unified
  row the total of the folders under it. The count is
  cached with the folder list, kept current by the same checks that keep
  the unread counts current, and lowered at once when mail is moved out.
  It is off by default.

- **New: a layout for phones** (#728). A window too narrow for the icon
  rail, the list and the reader side by side, as on a Linux phone under
  Phosh, shows one pane at a time and goes down to 360 pixels wide. The
  sidebar opens as a drawer from the list's sidebar button, a tapped
  message opens over the list with a back button in its header, and the
  reader's toolbar moves to a bar along its bottom edge. Menus, the main
  menu among them, open as a sheet from the bottom of the window, and a touch
  held on a message opens its menu. Esc, Alt+← and the
  mouse's back button go back to the list. The calendar puts its views in
  a bar along the bottom, a tapped contact opens over the contacts list,
  and the attachments gallery shows two thumbnails to a row. See
  [On a phone](docs/DOCUMENTATION.md#on-a-phone).

- **Changed: the account rail marks the open item at the window's edge**,
  with a bar beside it in place of a highlight behind it. A shorter bar
  shows beside the item under the pointer.

- **Fixed: opening the day panel in a window on half a screen switched to
  the phone layout** (#715). Where the panes have no room for it, the panel
  now floats over them and a click beside it puts it away.

- **Translations:** Danish (PR #753 by Anders), new. German (PRs #731,
  #745 and #755 by Samuel Edlmeier) and French (PRs #740, #743 and #754 by
  frenchy82) updated. Each has 2848 of 2854 strings translated.

## 2.0.0-beta.5 — 2026-12-04

- **Fixed: marking thousands of messages read froze the window.** Mark
  as Read on a folder, or read and star changes on a selection of 100
  messages or more, now change the list, the counts and the reader at
  once, and go to the server in chunks of 500 (20 on Microsoft 365), two
  at a time per account, so opening a message or another folder waits
  for one chunk at most. The refresh button spins and the status bar
  counts, as in "Marking messages as read: 5500 of 20000…", until the
  last is stored. A chunk the server refuses stops the rest, says how
  many messages were left unchanged, and the folder shows what the
  server holds. Each chunk is one silent IMAP STORE and one cache
  transaction; a whole-folder Mark as Read no longer has the server
  answer for every message.

- **Fixed: Ctrl+A selected only part of a long list.** It took only the
  rows put on screen so far, 5,948 of an Archive of 20,867 unread
  filtered to Unread. Ctrl+A and the * keys now select through to the end
  of the list.

- **Translations:** Danish (PR #753 by Anders), new. German (PR #755 by
  Samuel Edlmeier) and French (PR #754 by frenchy82) updated. Each has 2848
  of 2854 strings translated.

## 2.0.0-beta.4 — 2026-12-03

- **New: mbox files open in Hylki** (#398, requested by 3v1n0). A `.mbox`
  file, such as a conversation saved with Save as File, or a Thunderbird
  folder, opens from GNOME Files, the command line or **Open Message
  File…**. Up to 50 messages show as one conversation, oldest first; a
  bigger file opens as a searchable list of its messages, each rendered
  when it is opened. The file is read off the main loop, so a folder of
  thousands opens without the window stopping. **Copy All To…** stores
  every message in a folder of any account, read and starred as the file
  marks them. Messages the file marks as deleted are left out.

- **New: Open Message File… in the main menu, and Ctrl+O** (#398). It was
  only in the command palette.

- **New: plain text in the reader** (#747, requested by 3v1n0). A message
  sent with both a formatted and a plain-text version has **Show Plain
  Text** under **View** in its menu, which shows the plain-text version in
  its card, and **Show Formatted Text** goes back; Ctrl+Shift+T switches
  between them. A message sent without one shows the text of its
  formatted version. **Settings → Reading → Always display in plain
  text**, off by default, shows every message that has a plain-text
  version as that version. Off, messages render as before, once
  each. See [Plain text](docs/DOCUMENTATION.md#plain-text).

- **New: subscribing to a calendar behind a password** (PR #751 by
  bjesus). A `webcal://` or `.ics` address with a user name and password
  in it, as in `https://name:password@example.com/calendar.ics`, now signs
  in with them. The user name is kept with the calendar and the password
  in the keyring, not in the address, and deleting the calendar removes
  the password.

- **New: hiding the sidebar's New Message button** (#750, requested by
  neonmaus). **Settings → Sidebar → Show New Message button**, on by
  default, **Main Menu → Layout → New Message Button** or Ctrl+Shift+B
  turn it off, and the **+** at the end of the message list's header,
  until now shown only while the sidebar is folded, is then always there
  to start a new message. Right-clicking or holding the **+** offers
  **New Message from Template…**, as the button does. In a composer,
  Ctrl+Shift+B still goes to Bcc.

- **New: a conversation's row names everyone who wrote in it** (#752,
  requested by 3v1n0), in place of only who wrote last: by first name, who
  started it first, then the others in the order they last wrote, as in
  "Ann, Bob, me". When the row has no room for them all, or more than five
  wrote, the middle gives way to an ellipsis, "Ann … Carol, me", keeping
  as many of the latest as fit, and the tooltip names everyone in full and
  who started it. Those with unread mail in the folder are in bold. **Settings → Conversations →
  Show all senders**, on by default, switched off, goes back to the last
  sender alone. See
  [Message list layout](docs/DOCUMENTATION.md#message-list-layout).

- **Changed: Copy Code in a notification says Code copied in a pill at the
  top of the screen**, drawn as a toast, in place of a window in the middle
  of it.

- **Changed: Message List, Conversations, Reading and Composing in
  Settings are split into groups** in place of one long list each:
  Avatars and Tags, Search and Selection and Swipe Actions; Message List,
  Reading Pane and Attachments; Message Header, Fonts and Colors and Plain
  Text; Composer, Formatting, Replies and Signatures, Sending and Read
  Receipts. The settings themselves are unchanged.

- **Fixed: Reply to a message you sent was addressed to you** (#749,
  reported by martin-ribot). It now goes to the message's To recipients,
  or its first Cc recipient when it had no To, as Reply All already did.
  A message sent only to yourself is still answered to you.

## 2.0.0-beta.3 — 2026-12-02

- **New: Settings in the account rail.** A gear at the foot of the
  strip, under a rule of its own, opens Settings, as **Main Menu →
  Settings** does.

- **New: New Message in the list's header while the sidebar is folded.**
  A **+** after the sort and filter button starts a new message, as the
  sidebar's New Message does. It is not there while the sidebar is open.

- **New: Settings → Composing → Composer appearance** (#746): Light, Dark
  or System, the default, for the text of a new message on screen. It sets
  where the composer's Light / Dark Mode switch starts, and changing it
  redraws open composers too. The message sent is not affected.

- **New: verification codes are notified with desktop notifications off.**
  **Settings → General → Verification Codes → Always notify about codes**,
  on by default, posts a notification for new mail with a code, with **Copy
  Code** and no sound, while **Desktop notifications** keeps every other one
  away. A code that is only in the body is notified once the body is in, up
  to 15 minutes after the mail arrived.

- **New: the calendar's loading spinner says what it is reading.** Its
  tooltip names the calendars still loading, or the calendar list.

- **Fixed: Hylki closed when the message list changed under date headings**
  (#449, reported by 3v1n0). Switching to a folder or All Inboxes, or a
  rebuild after new mail, could change which heading the rows on screen
  sat under without telling GTK until the list's length changed, and GTK
  4.22 aborted when it walked a heading that was no longer there. The
  list now tells GTK of each change in the order it makes them. GTK 4.24
  did not abort.

- **Fixed: Empty Trash counted more mail than the sidebar showed** (#676,
  reported by DarkStarCrashes123). Mail moved to Trash or Junk was taken
  off its old folder's total at once but added to the new folder's only
  when the server next counted it, so Trash could read 90 while Empty
  Trash, counting on the server, said 96. A move now adds to its
  destination's total as it is sent, Undo counts both folders again, and
  the Empty question opens with the sidebar's number; the server's count,
  when it arrives, sets both.

- **Fixed: a JMAP server's own identities were missing from Settings**
  (#742, reported by Michael-Zebratrix). OpenPGP's **Generate** and
  **Settings → Composing → Send new messages from** listed only accounts
  and their aliases; they now list the server's identities too, and follow
  account changes made while Settings is open.

- **Fixed: Settings took up to half a second to open**, and Hylki paused
  for about 300ms soon after launch to build it ahead of time. Each page of
  Settings is now built the first time it is shown.

- **Fixed: the list's sort and filter button stood off the pane's edge.**
  The hidden Focus Mode button still took a gap beside it; the button now
  sits as far from the edge as the sidebar button does from the other.

- **Translations:** German (PR #745 by Samuel Edlmeier), 2821 of 2822
  strings translated. French (PR #743 by frenchy82), 2817 of 2822 strings
  translated.

## 2.0.0-beta.2 — 2026-12-01

- **New: the sidebar slides out from its button.** Resting the pointer on
  the folded sidebar's button for half a second floats the full sidebar
  over the panes, with the button on its edge to keep it open; it folds
  again once the pointer leaves. **Settings → Sidebar → Layout → Show the
  sidebar when hovering its button**, on for every install, replaces
  expanding on hover over the rail. F9 and **Main Menu → Layout → Collapse
  Sidebar** do what the button does.

- **New: the account rail's circles have the account menu**, on a right
  click or a touch held, as the account's heading has in the classic
  layout.

- **New: a touch held on anything with a right-click menu opens it**, as
  it already did on a message in the list (#728): folders, accounts and the
  unified rows in the sidebar, Favorites, contacts and address books,
  calendars, events and the calendar's grid, files in the gallery, the
  attachment drawer and the composer, recipients, and the list's column
  headings. The card's menu in the reader is placed by where the touch
  began.

- **New: POP3 accounts have folders** (PR #736 by lancelee25): Trash, Archive
  and Junk, and any folder made with New Folder, kept on this computer.
  Deleting a message on a POP3 account failed with "No Trash folder
  available", and Archive and Junk had nowhere to go. Delete now moves mail to
  Trash, and a message leaves the server when Trash or Junk is emptied or it
  is deleted with Shift+Delete. See [POP3 folders](docs/DOCUMENTATION.md#pop3-folders).

- **Changed: Focus Mode keeps the sidebar's layout.** The account rail or
  the classic layout and Settings → Sidebar stay as they are; **Fold the
  sidebar** folds it while the mode is on, and the button only slides it
  out over the panes. The sidebar's heading reads Focus Mode and turns into
  a Disable button under the pointer.

- **Changed: the account rail names an item the moment the pointer is on
  it**, beside the strip, in place of a tooltip after a wait: an account's
  name and address, or Inboxes, Outbox, Attachments, Calendars or Contacts.

- **Changed: the collapsed account rail has no New Message button.** It is
  in the sidebar the rail floats out, and on Ctrl+N.

- **Changed: the calendar list has no More button on each calendar.** Its menu
  is on a right click, or a touch held on the calendar.

- **Changed: the reader cuts from one message to the next** in place of
  an 80ms fade, and from the empty pane to the first message.

- **Changed: On This Computer shows a computer icon** in its circle, in
  the sidebar, the account rail and Settings, in place of initials (#552).
  A picture or emoji picked for it still comes first.

- **Changed: the sidebar is 320px wide beside the account rail again**, and
  256px without it, in place of the 300px and 236px of 2.0.0-beta.1.

- **Fixed: calendar search missed events more than a year back** (#739).
  It covered a year back and two ahead, and stopped at 300 results. It now
  reads every event; a series that repeats for ever stops two years ahead.
  Upcoming events come first, then past ones, latest first, and a date
  outside this year shows the year.

- **Fixed: a reply edited in the Outbox went out as a new conversation**
  (#741). Opening a queued message from the Outbox dropped its In-Reply-To
  and References headers, so the edited reply was not threaded under the
  message it answered, and mailing list archives filed it under the
  conversation's first message. The edited message now keeps both.

- **Fixed: a forward started from the account's address** (#157). Mail
  sent to one of the account's aliases is now forwarded from that alias,
  as a reply to it is answered from it.

- **Fixed: Save as File on a conversation saved one of its messages**
  (#398). A conversation's row in the list saved its first message alone.
  It now saves every message of the conversation, oldest first, as one mbox
  file, which **Settings → Accounts → On This Computer → Import** reads
  back. The
  command palette has **Save as File…** too, for the message or
  conversation open in the reader.

- **Fixed: NetEase accounts (163.com, 126.com, yeah.net) opened no folder**
  (PR #735 by lancelee25). The server answered "Unsafe Login" to every folder
  until the client had identified itself, though signing in and listing the
  folders worked. Hylki now sends the IMAP ID command (RFC 2971) after
  signing in to a server that offers it.

- **Fixed: an idle Hylki wrote to its cache all day** (#737, fixed by
  jeremylanger), as much as 3 GB an hour with no mail arriving. Every sync
  saved again the headers the cache already held, and each save rewrote the
  message's index entries even when nothing had changed. A header that has
  not changed is now left alone.

- **Fixed: typing in a Markdown or HTML source message took seconds per
  key when it held a picture** (#738), such as one quoted from the message
  replied to. The picture's base64 sat in the field as one line of
  megabytes, which WebKit laid out again on every key. The field now shows
  a short `hylki-inline:` address in its place, and the picture goes back
  in whenever the text is read: to send, to save a draft, to preview or to
  switch format.

- **Fixed: Hylki held about 200 MB for an emoji chooser nobody opened.**
  Settings was built at startup with the account editor's emoji chooser in
  it, and a chooser draws every emoji there is when it is made. Choosers
  are now made when first opened, and five minutes after the last one
  closed they are let go of with the glyphs they drew, which with a color
  emoji font such as Noto Color Emoji came to 200 to 600 MB.

- **Fixed: the Appearance icon took 28 MB.** It carried nine full-size
  pictures left over from the tool that drew it, none of them visible,
  which GTK decoded at startup. It is now the drawing alone, and looks the
  same.

- **Fixed: Calendar and Contacts docked the full sidebar in a narrow
  window**, such as one tiled to half the screen, where the mail and
  Attachments keep the rail and float the sidebar over the page. The width
  at which the sidebar goes to its rail followed the page on show, and
  theirs are far narrower than the mail's. It now goes by the mail's
  whichever page is up.

- **Fixed: the floating sidebar's header ignored the account rail.** Refresh
  now sits centred over the strip, and the strip's line runs up to the top
  edge, as in the docked sidebar.

- **Fixed: the About window opened with a scroll bar.** It now takes the
  height of its page, up to the screen's.

- **Translations:** French (PR #740 by frenchy82), 2806 of 2817 strings
  translated.

## 2.0.0-beta.1 — 2026-11-30

The release that 1.51.0-beta.1 to beta.3 were building toward is 2.0.0: the
account rail replaces the sidebar's layout on every existing install.

- **Changed: the account rail is the layout for every install**, existing
  ones included, with no dialog on the first launch. The old layout is
  **Main Menu → Layout → Classic Layout**, Ctrl+Shift+L or **Settings →
  Sidebar → Classic layout**, off by default. The Inboxes button turns and
  glows under the pointer.

- **New: verification codes** (#723, PR #733 by Slomo). A new message that
  delivers a one-time sign-in code has the code in its notification, with a
  **Copy Code** button in place of the third button, and the message shows
  it in a banner with **Copy Code** for a day after it arrived. The code is
  found on the computer, from text already downloaded. **Settings →
  General → Verification Codes** turns it off, says what a copy from a
  notification does to the message (nothing, mark it as read, or move it
  to Trash) and lists senders to ignore. Detection is adapted from the
  Vericode add-on for Thunderbird (MIT). See
  [Verification codes](docs/DOCUMENTATION.md#verification-codes).

- **New: Settings → Sidebar → Unified → Show unified section** turns the
  unified section off, as with one account, in every layout. Favorites,
  Filters and Tags across accounts go with it, and beside the account rail
  the Inboxes button does; each account then lists its own Favorites, Tags
  and filter folders. Off, the group's other switches are greyed out; with
  one account, the whole group is, the new switch included.

- **New: a Starred row for every account.** An account that keeps a star
  as a flag, with no Starred folder (most servers but Gmail and Proton
  Bridge), has one after its Inbox all the same, listing its starred mail
  wherever it is filed, whatever the unified section shows.

- **Changed: Favorites, Filters and Tags have a switch each** in
  Settings → Sidebar → Unified, in place of the Off placement; a section
  placed Off is switched off. They are always rows of the unified section,
  above the accounts: the Sections group, with its placements and Section
  style, is gone.

- **Changed: the sidebar keeps one width** as the window is resized, the
  300px with the account rail and 236px without it, in place of a fifth
  of the window's. Below the width that leaves the list and the reader
  their room beside it, the sidebar goes to its rail, as it did below
  1094px.

- **Changed: the modules' searches are the top of their sidebar beside the
  account rail.** Attachments, the calendar and Contacts each have a search
  field there, always shown, in place of a heading with the module's name;
  Ctrl+F puts the cursor in it and Esc empties it. Attachments and Contacts
  have no title in the header: the rail and the sidebar already say which
  is open.

- **Changed: a folded folder counts the unread mail it hides** (#722). A
  folder folded over its sub-folders adds their unread counts to its own,
  and a folded Folders heading shows the unread count of every folder under
  it. Junk, Trash, Drafts and Sent are left out.

- **Changed: a new-mail notification for several messages shows the
  newest sender's face** (#693), the sender its text names, in place of the
  app's icon. Mail waiting when Hylki starts is announced this way, so those
  notifications had no face.

- **Fixed: snapping the window to half the screen opened Attachments.**
  Narrowing the window hid the widget that had the keyboard focus, GTK
  moved the focus on to the rail's Attachments button, and a sidebar list
  took a row getting the focus for a click. The sidebar's lists now open a
  view only for a click, a touch, a key or the app's own choice.

- **Fixed: Working Hours and the list's date range ended "An" in German**
  (#734), the recipient's word, in place of "Bis". "From" and "To" for a
  time span are now strings of their own for translators, with the context
  "time range", apart from a message's sender and recipients. Every other
  language keeps the words it had until its translator changes them.

- **Fixed: a GLib critical in the log on every read of a desktop setting**
  (#732), `g_variant_get_variant: assertion failed`. Values from the
  settings portal are now unboxed only while they are boxed.

## 1.51.0-beta.3 — 2026-11-29

- **Fixed: the sidebar button showed the mail, not the Attachments
  controls, in a narrow window.** With the account rail, the sidebar that
  slides out over a narrow window now shows the gallery's controls while
  Attachments is open, and the search buttons of Attachments, the calendar
  and Contacts on their headings, as the docked sidebar does.

- **Fixed: the collapsed sidebar was narrower than the account rail at a
  text scale under 1.0**, cutting off the strip's circles. The sidebar's
  widths are now measured in pixels: collapsed, it is always the strip's
  64px, and expanded, the folders' share still follows the text size.

## 1.51.0-beta.2 — 2026-11-29

- **New: the account rail.** **Main Menu → Layout → Account Rail**,
  Ctrl+Shift+L or **Settings → Sidebar → Account rail** puts a strip of
  account circles down the left of the sidebar, under an Inboxes button
  ringed in its accounts' colors, with Attachments,
  Calendars, Contacts and the Outbox at its foot. The sidebar then lists
  only what is picked in the strip: one account's folders, tags and labels,
  or the unified views. Clicking an account opens the folder last open in
  it. Collapsed, the sidebar is the strip alone. It is the layout for every
  install; the first launch of an existing one says where the old layout
  is, with **Use Old Layout** to go back at once. Set aside while Focus Mode
  is on. See [The account rail](docs/DOCUMENTATION.md#the-account-rail).

- **Changed: the collapsed sidebar is 64px wide**, the account rail's own
  width, in place of 80px, with the account rail or without it.

- **Changed: Settings → Accounts.** Mail Accounts is now **Accounts**, and
  lists every account by type: **Mail**, then **Contacts** (the address
  books, CardDAV accounts and LDAP directories that were in Settings →
  Contacts) and **Calendars** (the accounts that were in Settings →
  Calendars). Their pages open over Accounts. Settings → Contacts and
  Settings → Calendars keep their other settings.

- **Changed: Show Accounts works with the account rail**, hiding the
  account circles and leaving the unified views. It is greyed out, the
  accounts shown, only while there is no unified section to work from: one
  account, or every unified row off. Settings → Sidebar calls it **Show
  accounts**.

- **Changed: Contacts has an on/off switch**, at the top of Settings →
  Contacts as Calendars has, and in Settings → Sidebar → Footer. A
  placement left at Off becomes the switch, off.

- **Changed: the attachments gallery's controls are in the sidebar beside
  the account rail.** While Attachments is open, the sidebar shows the view,
  account, type, sort and folder controls under an Attachments heading,
  with the count at its foot. Without the rail the gallery keeps its footer
  and search bar.

- **Changed: the modules' searches slide down under their sidebar heading
  beside the account rail.** Attachments, the calendar and Contacts open it
  from the magnifying glass on their sidebar heading, or with Ctrl+F, as the
  message list does.

- **Changed: Favorites, Filters and Tags have a switch each** in
  Settings → Sidebar → Unified, in place of the Off placement; a section
  placed Off is switched off. The placements, which only the old layout
  uses, are greyed out while the account rail is on.

- **Changed: a new account gets a color of its own.** It is picked at
  random from the desktop's accent colors, one no other account wears
  while any is left, until it is changed in the account's settings. An
  account opened in its settings without a color shows the one the sidebar
  gives it, so saving it no longer turns it blue.

- **Changed: the gallery's size slider sets how many thumbnails go in a
  row.** It starts in the middle at six, goes up to eleven, and down to one
  that fills the width. PDF thumbnails render at twice the width so a large
  one stays sharp.

- **Changed: the calendar's calendars are in the sidebar beside the
  account rail.** While the calendar is open, the sidebar lists them under
  a Calendar heading in place of the mail, with Show All and Add Calendar
  at its foot, and the header's Calendars button is hidden. Without the
  rail the popover stays.

- **Changed: Contacts has a fixed place in the sidebar.** It is always in
  the footer. Without the account rail it is also the last unified row,
  its address books under it, or below the folders with a single account.
  With the rail, the sidebar lists the address books in place of the mail
  while Contacts is open. The Contacts placement setting and the address
  book dropdown over the contact list are gone.

- **Changed: Settings → Sidebar is regrouped.** **Layout** (the account
  rail, accounts in the sidebar, the view at startup, remembering the
  layout, expanding on hover and unread dots, which apply to both rails),
  **Folders**, **Unified**, **Sections** (Favorites, Filters, Tags), a new
  **Footer** group with Attachments, Calendars and Contacts side by side,
  and **Icon rail**, greyed out while the account rail is on. The Calendars
  switch there is the same one as in Settings → Calendars. The icon rail's
  Attachments, Calendars and Contacts are spaced as the account rail's.

- **Changed: Main Menu → Layout.** Account Rail, Show Accounts, Reading
  Pane, Day Panel, Focus Mode and Fullscreen are now in a Layout submenu of
  the main menu, under Settings.

- **Changed: the account rail marks the open item at the window's edge**,
  with a bar beside it in place of a highlight behind it. A shorter bar
  shows beside the item under the pointer.

- **Fixed: the gallery's Folders popover clipped its list's corners as it
  scrolled.**

- **Fixed: no folders on servers that send attributes such as
  `\ArchiveInbox`** (#730). The IMAP parser read `\ArchiveInbox` as
  `\Archive` and failed the whole folder list ("Could not list folders"),
  as on Active24 (imap.websupport.cz). Attributes that begin with a
  standard one's name are now left out of LIST replies before they are
  read; Hylki uses none of them.

- **Fixed: opening the day panel in a window on half a screen switched to
  the phone layout** (#715). Where the panes have no room for it, the panel
  now floats over them and a click beside it puts it away.

- **Translations:** German (PR #731 by Samuel Edlmeier), 2815 of 2817
  strings translated.

## 1.51.0-beta.1 — 2026-11-28

- **New: compose windows can go behind the main window** (#729). A compose
  window stays above the main window, so going back to it to read other
  mail left the message being written on top. **Settings → Composing → Keep
  compose windows above the main window**, on by default, switched off lets
  it stack like any other window. Open compose windows follow it at once.

- **New: Calendar** (#715). **Calendars** in the sidebar's footer shows
  every calendar Evolution Data Server keeps (GNOME Calendar's, GNOME
  Online Accounts', CalDAV accounts set up here), or calendars of Hylki's
  own without it, in day, week, month, year and list views. Events are made
  by dragging, by double-clicking or by a sentence typed into quick add,
  moved and stretched by dragging, and edited in full: repeats by any rule,
  with changes to one occurrence, the ones after it or all of them, alerts,
  busy or free, invitees, notes. Invitations go out by mail, answers to
  them are mailed from the calendar, and **Add to Calendar** and **Accept**
  on an invitation in the reader write it to the calendar. Calendars can be
  made, subscribed to by address, imported from `.ics`, recolored, hidden
  and searched. **Settings → Calendars** sets the week, working hours,
  new-event defaults and reminders, which show here where the desktop's
  alarm service does not run, and its first switch turns the calendar off
  altogether. Keys are in [Keyboard shortcuts](docs/KEYBOARD_SHORTCUTS.md#calendar).

- **New: the day panel** (#715). One day's hours down the right of the
  window, with the week ahead under them, beside the mail, Contacts or the
  attachments. The calendar button at the right of the reader's toolbar,
  **Main Menu → Day Panel** or Ctrl+Shift+D shows and hides it.

- **New: CalDAV accounts** (#715). The account form in Settings → Contacts
  (now **CalDAV and CardDAV Server**) has a **Calendars** switch, on by
  default, that keeps the account's calendars too, from the service's
  calendar server for iCloud, Fastmail and Yahoo. **Settings → Calendars →
  Accounts** lists every account the calendars come from (GNOME Online
  Accounts, CardDAV accounts, Evolution's), each with a badge, a switch
  that shows or hides its calendars and a page with a switch per calendar,
  and adds a CalDAV server alone with presets for iCloud, Fastmail,
  Nextcloud and Yahoo. Mail accounts whose service keeps calendars nobody
  has added yet are offered under **From Your Mail Accounts**.

- **New: Send asks about an empty subject** (#726). A message with no
  subject, or spaces alone, asks "Send Without a Subject?" first. **Send
  Anyway** sends it, after the attachment reminder if that applies, and
  **Cancel** puts the cursor in the subject, showing the field rows of a
  compact reply. **Settings → Composing → Ask before sending without a
  subject** turns it off; it is on by default.

- **New: message totals in the sidebar** (#720). **Settings → Sidebar →
  Show message totals** shows how many messages each folder holds beside
  its unread count, in gray, as the server counts them, and each unified
  row the total of the folders under it. The count is
  cached with the folder list, kept current by the same checks that keep
  the unread counts current, and lowered at once when mail is moved out.
  It is off by default.

- **New: a layout for phones** (#728). A window too narrow for the icon
  rail, the list and the reader side by side, as on a Linux phone under
  Phosh, shows one pane at a time and goes down to 360 pixels wide. The
  sidebar opens as a drawer from the list's sidebar button, a tapped
  message opens over the list with a back button in its header, and the
  reader's toolbar moves to a bar along its bottom edge. Menus, the main
  menu among them, open as a sheet from the bottom of the window, and a touch
  held on a message opens its menu. Esc, Alt+← and the
  mouse's back button go back to the list. The calendar puts its views in
  a bar along the bottom, a tapped contact opens over the contacts list,
  and the attachments gallery shows two thumbnails to a row. See
  [On a phone](docs/DOCUMENTATION.md#on-a-phone).

## 1.50.1 — 2026-11-27

A patch release with four fixes and a translation: mail in Sent leads
with its recipients, the reader's web process ends when the window is
hidden, popover and window edges blend at a fractional scale, and the
account chevron no longer lights up on its own.

- **Fixed: who sent mail went to was hidden behind a chip** (#724). A
  message in Sent named only you in its header, with the To line folded
  behind a "1 recipient" chip. A card of mail filed in Sent now leads with
  its recipients and the first one's circle, and your account and its seal
  sit on a From line below. A recipient is named by the address book, else
  by the name you last wrote to them under, with the address beside it.
  Addresses in card headers no longer wear angle brackets.

- **Fixed: closing the window into the background kept the reader's
  WebKit processes** (#727). With Run in Background on, the hidden window
  held its web process and the last message it showed, a few hundred MB,
  for as long as Hylki ran. That process now ends when the window is
  hidden, and the open message is rendered again when the window comes
  back. WebKit's network process stays while Hylki runs.

- **Fixed: a grey line along the edge of popovers and windows at 125 %.**
  At a fractional display scale the compositor drew the row of pixels at a
  popover's or a floating window's edge without blending it, a dark line
  over a light window. While a monitor has a fractional scale, popovers and
  windows that are not maximized now leave their edges to be blended.

- **Fixed: the account chevron lit up inside a lit header.** With a
  click on the account header set to fold it, the whole header lights up
  for the click, and the chevron inside it no longer takes a highlight of
  its own.

- **Translations:** Italian (#725 by Jimmy), 2263 of 2590 strings
  translated.

## 1.50.0 — 2026-11-26

Everything from 1.50.0-beta.1 to 1.50.0-beta.6: S/MIME signing, Microsoft
365 shared mailboxes, unread counts on the Tags rows with an Untagged filter,
actions under a message row on hover, pictures in a message opened in the
lightbox, a choice of where a search starts, the sender's face on
notifications, the address behind a Duck Address, crash reports, contacts
picked from the mail or imported from Thunderbird, a shorter right-click menu
and plainer interface text throughout.

- **Fixed: smart folder and tag counts changed seconds after a mark.**
  Marking mail read or unread, tagging it or marking a folder read now moves
  the counts on the Smart Folders and Tags rows at once, as the folder counts
  already did. They used to wait for the server to take the mark and for a
  recount of the cache, and a recount that ran before the mark reached the
  cache put the old number back for a moment.

- **New: unread counts on the Tags rows, and an Untagged filter** (#717,
  requested by bstegmaier75). Each tag under Tags, in the unified section
  and in each account, shows how many unread messages carry it, counted as
  the tag's view lists them: Trash and Junk left out, and a Gmail message
  under several labels counted once. On Gmail, mail under the label named
  like the tag counts too, and the tag's view lists it, including mail
  labelled in Gmail itself. Sort and filter → Show only has
  Untagged beside Tagged, for mail with no tag; turning one on turns the
  other off.

- **Changed: the interface text, after a review of every string.** About
  190 strings are shorter or plainer: no restated titles, no em dashes, and
  "Hylki" only where the app has to name itself. Apostrophes are curly,
  contractions are written out ("cannot", "could not"), dialog headings use
  header capitals, and Settings paths are written `Settings → OpenPGP`.
  Things with two names now have one (Copy Address, Restore Defaults, Trash
  and Junk, Hylki Address Book). Counts take a plural form, so the Outbox no
  longer says "1 minutes ago" and the gallery no longer says "Indexing 1
  messages…". The Outbox's "(no recipients)" and "(no subject)" and the
  Linux Mint keyring help can now be translated. The template has 2,590
  strings, down from 2,629. Strings that changed only in punctuation or
  capitals keep their translations; about 164 per language need a look.

- **New: a picture in a message opens in the lightbox** (#713, by
  adriadam10). A click on a picture in a message body shows it over the
  whole window, as an attached one shows, to zoom in on, save or print. A
  remote picture is shown from the copy the reader already loaded, so the
  click fetches nothing. A picture inside a link still follows the link, and
  icons and spacers smaller than 48 pixels are left alone.

- **Fixed: mail wider than the reader was cut off at its edge** (#712, fixed
  by adriadam10). The reader widens a message to its widest part, so one
  600-pixel signature laid every line of the mail out at 600 pixels, and in a
  narrow reader (a window on half a screen) the end of each line was out of
  sight, there only by scrolling sideways. Mail wider than the reader is now
  scaled down to fit it, however narrow the reader, and nothing scrolls
  sideways. Settings → Reading → Scale message width to fit reader, on by
  default, turns it off.

- **New: the address behind a Duck Address** (#708, requested by
  somepaulo). Settings → Contacts → Show the address behind a Duck Address
  shows a DuckDuckGo Email Protection relay address such as
  `brian_at_gmail.com_jane@duck.com` as brian@gmail.com, with a `duck.com`
  mark whose tooltip holds the relay address: in the reader's sender and
  recipient lines, in the composer's recipient pills, and in the list and
  notifications where the mail gives no name. The sender's picture and a
  saved contact's name go by the address behind it. Replies, Copy Address
  and new messages still use the relay address. Off by default. Search
  finds a relay address by the address behind it, with `from:` and `to:`
  too, whether the switch is on or off.

- **New: crash reports** (#449, requested by 3v1n0). A crash, a GTK abort
  among them, writes a report to stderr and to `crash.log` in Hylki's data
  folder (`~/.var/app/co.hyprlab.Hylki/data/hylki/` in the Flatpak): the
  signal, GLib's assertion message, the last panic, a backtrace of the
  thread that crashed and the last 400 lines of the log. Settings → System →
  Export log includes the newest report. GLib and GTK warnings and criticals
  are in the log too. Release builds keep their symbol table, so the
  backtrace names Hylki's functions; the process still ends with the
  original signal and leaves its core dump as before.

- **New: S/MIME signing** (#478, requested by keithvassallomt; PR #705 by
  Adrià). An account can sign the mail it sends with an S/MIME certificate: Settings → Accounts → S/MIME → Sign messages by default, or
  `smime_sign = true` in `accounts.toml`. The menu beside Send then has Sign
  with S/MIME, ticked, to untick for one message. Signing goes through gpgsm,
  so the certificate is imported into GnuPG and gpg-agent asks for its
  passphrase. The message goes out as `multipart/signed` with an
  `application/pkcs7-signature` part, in the same layout as OpenPGP's. It is
  signed with the certificate for the From address; an alias without one
  stops the send with a message saying so. When the certificate authority's
  revocation list cannot be fetched, the message is signed without that
  check; a revoked certificate is refused. Mail signed or encrypted with
  OpenPGP, drafts and mail the app sends by itself are not signed with
  S/MIME. Reading S/MIME mail and encrypting with it are not supported yet.

- **New: actions under a message row on hover** (#702, started by
  BastianC). Pointing at a row opens a line of buttons under its text, Star,
  Archive and Delete unless changed, and the row grows to hold them rather
  than covering the date. It is on for a new install and off after an
  update. Settings → Message List → Hover Actions switches them on or off and
  chooses up to eight from Star, Read/Unread, Archive, Delete,
  Spam, Reply, Reply All and Forward, by dragging them onto a sample row
  that shows the result as it changes. Star and Read/Unread follow the
  message's state, and Spam is Not Spam in Junk.

- **New: Microsoft 365 shared mailboxes** (#701, requested by valderys).
  Settings → Accounts → Shared Mailboxes adds a shared mailbox by its address,
  opened with the sign-in of a Microsoft 365 account from GNOME Online
  Accounts. It is checked once before it is added and then listed as an
  account of its own, read and sent from over Microsoft Graph under
  `/users/{address}`. A send refused for want of the Send As right says so.
  Accounts signed in within Hylki do not ask for the shared-mailbox
  permissions and cannot add one.

- **New: choose where a search starts** (#699, requested by bjesus).
  Settings → Message List → Search starts in sets the choice the scope
  picker opens on in each folder: This folder, This account (except Trash and
  Junk), This account or Everywhere, the default. A search used to start in
  all folders from an Inbox and in the folder itself elsewhere. This account
  becomes Everywhere in a view of several accounts. The info button beside each choice in the
  picker is gone: holding the pointer over a choice shows what it searches.
  The picker lists its choices from the fewest folders to the most, and with
  only one account it leaves out Everywhere, which searched what This account
  does; Settings leaves it out too. The choices' names are in sentence case.

- **New: the sender's face on new-mail notifications** (#693, requested by
  wokawoka). A notification about one message shows the sender's contact
  photo, Gravatar or domain icon, round as in the list, in place of the app's
  icon. It follows the Gravatar and sender-logo switches, waits up to a second
  and a half for a face not looked up yet, and is left off a summary of
  several messages and when Show sender and subject is off. Works on GNOME and Plasma,
  in the Flatpak and outside it.

- **Fixed: the composer was cut off at the window's edge in a narrow reader**
  (#711, fixed by adriadam10). In languages whose labels are longer than English,
  such as Spanish, the folded composer header needs more than the reader's
  441-pixel floor, so with the window tiled to half the screen the composer
  ran past the right edge, its body text with it. While a composer covers
  the reader or a contact card, that pane now goes no narrower than the
  composer, and the list gives up the difference.

- **Fixed: the account ring around avatars in All Inboxes was cut at the
  sides** (#706, reported by user839292874). On GTK 4.18 and older, as on
  Debian 13, the ring drawn outside each avatar lost its left and right
  edges.

- **Fixed: a second u scrolled the list to the top** (#392, reported by
  3v1n0). With the Gmail-style keys, u with no message open now leaves the
  list on the row the keyboard is on, or on the one last read.

- **Fixed: tags and smart folders showed no messages** (#714, reported by
  bstegmaier75). With Show in All Inboxes off for every account, the Tags
  rows above the accounts and a smart folder set to no account looked in no
  account at all. They now cover every account when none is in All Inboxes.

- **Fixed: a blank password marked the server as wrong** (#716, reported by
  perdakovich). When an account would not save, the account editor turned
  the incoming server row red whatever field was missing. It now marks the
  empty field itself: the incoming server, or the username or password for
  incoming or outgoing mail.

- **Fixed: a message dated centuries ahead** (#709, reported by
  user839292874). A message whose Date header lies more than a day in the
  future, such as one that showed as 12 Jan 2612, is dated by when the IMAP
  server received it. Such a date also kept the message at the top of the
  list. A message already in the cache takes the new date when the folder's
  newest messages are synced again, or after Reset Cache for an older one.

- **Fixed: the date filter's calendar looked out of place** (#696, fixed by
  José Miguel Sarasola). The calendar in the Dates column of the sort and
  filter popover kept GtkCalendar's boxed look: a dark fill, a frame, square
  filled arrows and an underlined today. It is now drawn like the rows beside
  it, with no frame or fill, flat rounded arrows, dimmed day names, round days
  that tint under the pointer, and today in the accent color. The Snooze and
  Send Later date and time picker and the date popovers of Create Event and
  Create Task have the same calendar, and the picker's hour and minute show
  two digits (13:00, not 13:0).

- **New: a shorter right-click menu on messages** (#692). The menu of a
  message in the list and of a card in the reader keeps replying, filing
  (Spam, Move To…, Archive, Snooze, Delete), then starring, read state and
  tags on its first page. **Create** holds Create Event…, Create Task…, Create
  Filter from Message… and Add Sender to Contacts. **More** holds Edit as
  New Message, Copy To…, View Source and Save as File…, and on a card the
  two print entries. A card's **View** holds remote content, the sender's
  fonts and colors, and Expand All and Collapse All. Translate stays on the
  first page when a service is set up. In the Inbox the card menu went from
  26 entries to 15, and the list's from 19 to 13.

- **New: contacts picked from the mail** (#677, requested by
  DarkStarCrashes123). **From Mail…** in the Contacts view's import menu
  lists everyone in the cached mail who is not a contact yet, with how many
  messages each is on, most first. The list can be searched, narrowed to
  one account or one folder, and ticked person by person or all at once; **Import** adds
  the ones ticked to the book chosen. Your own addresses, no-reply and
  bounce senders, and senders found only in Trash or Junk are left out.

- **New: contacts imported straight from Thunderbird** (#681, requested by
  DarkStarCrashes123). The Contacts view's import button is a menu, and
  **From Thunderbird…** finds Thunderbird's profiles (its own folder, the
  Flatpak's and the Snap's) and lists each address book with a switch in
  **Import Contacts**, Collected Addresses off. Cards keep Thunderbird's
  IDs, so importing again updates them, and mailing lists become groups.
  Without a profile in those places a folder chooser asks for it, and
  **From Files…** takes an `abook.sqlite`. The Flatpak reads the
  Thunderbird Flatpak's folder, read-only.

- **New: Empty Trash and Empty Junk say how many messages they erase**
  (#676, requested by DarkStarCrashes123): "47 messages will be erased from
  the server". The number comes from the cache at once, and the server's
  count replaces it when it answers, in the open question too. The count
  goes ahead of folder syncs already queued for the account, so a slow
  server answers it sooner. Emptying every account's Trash or Junk from the
  unified row gives the total and each account's own count.

- **Fixed: opening a folder held a slow server for seconds** (#676,
  reported by DarkStarCrashes123). Each open of a folder and each refresh
  fetched the newest 50 messages' headers and previews again and listed
  every message in the folder, 6 to 7 seconds on Yahoo, and a move or an
  Empty Trash count waited behind it. A folder with no mail added or removed
  since its last load now has only its flags read, about a second.

- **Fixed: a move or delete waited behind folder fetches** (#676, reported
  by DarkStarCrashes123). Yahoo took 20 to 60 seconds to fetch a folder's
  newest 50 messages, and a delete queued behind a few of those fetches
  reached Trash minutes later. Moves, deletes, Spam and Not Spam, Undo and
  Empty Trash now go ahead of queued folder fetches and refresh ticks. They
  never pass another change, and never cut a fetch short.

- **Fixed: folder watchers set off Yahoo's login limit** (#676). Every
  folder opened gets a connection that watches it for changes, and each is
  a login: ten in eight minutes made Yahoo refuse the next with "[LIMIT]
  LOGIN Rate limit hit.", and a refused login on the main connection fails
  a move. A watcher now logs in only while the account has had fewer than
  five logins in ten minutes, and waits 15 minutes after a server says it
  is limiting logins. The main connection is never held back.

- **Translations:** Dutch (PR #704 by BastianC), new, 2372 of 2590
  strings translated. Simplified Chinese (#155 by lancelee25), new, 2372 of
  2590. Turkish (PR #710 by f4646), new, 2393 of 2590. Portuguese (Portugal)
  and Portuguese (Brazil) (PR #707 by Paulo Fino), 2403 of 2590 each. German
  (PRs #718 and #719 by Samuel Edlmeier) and French (PR #721 by frenchy82),
  complete at 2590.

## 1.50.0-beta.6 — 2026-11-26

- **Fixed: a move or delete waited behind folder fetches** (#676, reported
  by DarkStarCrashes123). Yahoo took 20 to 60 seconds to fetch a folder's
  newest 50 messages, and a delete queued behind a few of those fetches
  reached Trash minutes later. Moves, deletes, Spam and Not Spam, Undo and
  Empty Trash now go ahead of queued folder fetches and refresh ticks. They
  never pass another change, and never cut a fetch short.

- **Fixed: folder watchers set off Yahoo's login limit** (#676). Every
  folder opened gets a connection that watches it for changes, and each is
  a login: ten in eight minutes made Yahoo refuse the next with "[LIMIT]
  LOGIN Rate limit hit.", and a refused login on the main connection fails
  a move. A watcher now logs in only while the account has had fewer than
  five logins in ten minutes, and waits 15 minutes after a server says it
  is limiting logins. The main connection is never held back.

- **Translations:** French (PR #721 by frenchy82) caught up with the text
  review, complete.

## 1.50.0-beta.5 — 2026-11-26

- **New: unread counts on the Tags rows, and an Untagged filter** (#717,
  requested by bstegmaier75). Each tag under Tags, in the unified section
  and in each account, shows how many unread messages carry it, counted as
  the tag's view lists them: Trash and Junk left out, and a Gmail message
  under several labels counted once. On Gmail, mail under the label named
  like the tag counts too, and the tag's view lists it, including mail
  labelled in Gmail itself. Sort and filter → Show only has
  Untagged beside Tagged, for mail with no tag; turning one on turns the
  other off.

- **Changed: the interface text, after a review of every string.** About
  190 strings are shorter or plainer: no restated titles, no em dashes, and
  "Hylki" only where the app has to name itself. Apostrophes are curly,
  contractions are written out ("cannot", "could not"), dialog headings use
  header capitals, and Settings paths are written `Settings → OpenPGP`.
  Things with two names now have one (Copy Address, Restore Defaults, Trash
  and Junk, Hylki Address Book). Counts take a plural form, so the Outbox no
  longer says "1 minutes ago" and the gallery no longer says "Indexing 1
  messages…". The Outbox's "(no recipients)" and "(no subject)" and the
  Linux Mint keyring help can now be translated. The template has 2,590
  strings, down from 2,629. Strings that changed only in punctuation or
  capitals keep their translations; about 164 per language need a look.

- **Changed: the Empty Trash count shows at once** (#676, requested by
  DarkStarCrashes123). The question takes the number from the cache at once,
  and the server's count replaces it when it answers. The count goes ahead of
  folder syncs already queued for the account, so a slow server answers it
  sooner.

- **Fixed: smart folder and tag counts changed seconds after a mark.**
  Marking mail read or unread, tagging it or marking a folder read now moves
  the counts on the Smart Folders and Tags rows at once, as the folder counts
  already did. They used to wait for the server to take the mark and for a
  recount of the cache, and a recount that ran before the mark reached the
  cache put the old number back for a moment.

- **Fixed: opening a folder held a slow server for seconds** (#676,
  reported by DarkStarCrashes123). Each open of a folder and each refresh
  fetched the newest 50 messages' headers and previews again and listed
  every message in the folder, 6 to 7 seconds on Yahoo, and a move or an
  Empty Trash count waited behind it. A folder with no mail added or removed
  since its last load now has only its flags read, about a second.

- **Translations:** German (PRs #718 and #719 by Samuel Edlmeier) caught up
  with the text review, complete.

## 1.50.0-beta.4 — 2026-11-25

- **New: a picture in a message opens in the lightbox** (#713, by
  adriadam10). A click on a picture in a message body shows it over the
  whole window, as an attached one shows, to zoom in on, save or print. A
  remote picture is shown from the copy the reader already loaded, so the
  click fetches nothing. A picture inside a link still follows the link, and
  icons and spacers smaller than 48 pixels are left alone.

- **Fixed: mail wider than the reader was cut off at its edge** (#712, fixed
  by adriadam10). The reader widens a message to its widest part, so one
  600-pixel signature laid every line of the mail out at 600 pixels, and in a
  narrow reader (a window on half a screen) the end of each line was out of
  sight, there only by scrolling sideways. Mail wider than the reader is now
  scaled down to fit it, however narrow the reader, and nothing scrolls
  sideways. Settings → Reading → Scale message width to fit reader, on by
  default, turns it off.

- **Fixed: the composer was cut off at the window's edge in a narrow reader**
  (#711, fixed by adriadam10). In languages whose labels are longer than English,
  such as Spanish, the folded composer header needs more than the reader's
  441-pixel floor, so with the window tiled to half the screen the composer
  ran past the right edge, its body text with it. While a composer covers
  the reader or a contact card, that pane now goes no narrower than the
  composer, and the list gives up the difference.

- **Fixed: tags and smart folders showed no messages** (#714, reported by
  bstegmaier75). With Show in All Inboxes off for every account, the Tags
  rows above the accounts and a smart folder set to no account looked in no
  account at all. They now cover every account when none is in All Inboxes.

- **Fixed: a blank password marked the server as wrong** (#716, reported by
  perdakovich). When an account would not save, the account editor turned
  the incoming server row red whatever field was missing. It now marks the
  empty field itself: the incoming server, or the username or password for
  incoming or outgoing mail.

- **Translations:** Turkish (PR #710 by f4646), new, 2617 of 2629 strings
  translated.

## 1.50.0-beta.3 — 2026-11-24

- **New: the address behind a Duck Address** (#708, requested by
  somepaulo). Settings → Contacts → Show the address behind a Duck Address
  shows a DuckDuckGo Email Protection relay address such as
  `brian_at_gmail.com_jane@duck.com` as brian@gmail.com, with a `duck.com`
  mark whose tooltip holds the relay address: in the reader's sender and
  recipient lines, in the composer's recipient pills, and in the list and
  notifications where the mail gives no name. The sender's picture and a
  saved contact's name go by the address behind it. Replies, Copy Address
  and new messages still use the relay address. Off by default. Search
  finds a relay address by the address behind it, with `from:` and `to:`
  too, whether the switch is on or off.

- **New: crash reports** (#449, requested by 3v1n0). A crash, a GTK abort
  among them, writes a report to stderr and to `crash.log` in Hylki's data
  folder (`~/.var/app/co.hyprlab.Hylki/data/hylki/` in the Flatpak): the
  signal, GLib's assertion message, the last panic, a backtrace of the
  thread that crashed and the last 400 lines of the log. Settings → System →
  Export log includes the newest report. GLib and GTK warnings and criticals
  are in the log too. Release builds keep their symbol table, so the
  backtrace names Hylki's functions; the process still ends with the
  original signal and leaves its core dump as before.

- **Fixed: the account ring around avatars in All Inboxes was cut at the
  sides** (#706, reported by user839292874). On GTK 4.18 and older, as on
  Debian 13, the ring drawn outside each avatar lost its left and right
  edges.

- **Fixed: a second u scrolled the list to the top** (#392, reported by
  3v1n0). With the Gmail-style keys, u with no message open now leaves the
  list on the row the keyboard is on, or on the one last read.

- **Fixed: a message dated centuries ahead** (#709, reported by
  user839292874). A message whose Date header lies more than a day in the
  future, such as one that showed as 12 Jan 2612, is dated by when the IMAP
  server received it. Such a date also kept the message at the top of the
  list. A message already in the cache takes the new date when the folder's
  newest messages are synced again, or after Reset Cache for an older one.

- **Translations:** Portuguese (Portugal) and Portuguese (Brazil) completed
  again (PR #707 by Paulo Fino), 2627 of 2628 strings each. Simplified
  Chinese (#155 by lancelee25), new, 2596 of 2628 strings translated.

## 1.50.0-beta.2 — 2026-11-23

- **New: S/MIME signing** (#478, requested by keithvassallomt; PR #705 by
  Adrià). An account can sign the mail it sends with an S/MIME certificate: Settings → Accounts → S/MIME → Sign messages by default, or
  `smime_sign = true` in `accounts.toml`. The menu beside Send then has Sign
  with S/MIME, ticked, to untick for one message. Signing goes through gpgsm,
  so the certificate is imported into GnuPG and gpg-agent asks for its
  passphrase. The message goes out as `multipart/signed` with an
  `application/pkcs7-signature` part, in the same layout as OpenPGP's. It is
  signed with the certificate for the From address; an alias without one
  stops the send with a message saying so. When the certificate authority's
  revocation list cannot be fetched, the message is signed without that
  check; a revoked certificate is refused. Mail signed or encrypted with
  OpenPGP, drafts and mail the app sends by itself are not signed with
  S/MIME. Reading S/MIME mail and encrypting with it are not supported yet.

- **New: actions under a message row on hover** (#702, started by
  BastianC). Pointing at a row opens a line of buttons under its text, Star,
  Archive and Delete unless changed, and the row grows to hold them rather
  than covering the date. It is on for a new install and off after an
  update. Settings → Message List → Hover Actions switches them on or off and
  chooses up to eight from Star, Read/Unread, Archive, Delete,
  Spam, Reply, Reply All and Forward, by dragging them onto a sample row
  that shows the result as it changes. Star and Read/Unread follow the
  message's state, and Spam is Not Spam in Junk.

- **New: Microsoft 365 shared mailboxes** (#701, requested by valderys).
  Settings → Accounts → Shared Mailboxes adds a shared mailbox by its address,
  opened with the sign-in of a Microsoft 365 account from GNOME Online
  Accounts. It is checked once before it is added and then listed as an
  account of its own, read and sent from over Microsoft Graph under
  `/users/{address}`. A send refused for want of the Send As right says so.
  Accounts signed in within Hylki do not ask for the shared-mailbox
  permissions and cannot add one.

- **Changed: the search scopes are ordered and in sentence case** (#699,
  requested by bjesus). The picker lists its choices from the fewest folders
  to the most, and with only one account it leaves out Everywhere, which
  searched what This account does; Settings leaves it out too. The choices'
  names are in sentence case.

- **Fixed: the Empty Trash count was often missing right after a launch**
  (#676, reported by DarkStarCrashes123). The count waits behind whatever the
  account is doing, often longer than the question waited for it. The
  question now opens after 800 ms and takes the number in when it arrives.

- **Fixed: no window and a busy processor when starting in All Inboxes**
  (#700, reported by mbetrifork), as in 1.49.2.

- **Translations:** Dutch (PR #704 by BastianC), new, 2596 of 2627 strings
  translated.

## 1.49.2 — 2026-11-23

A patch release with one fix: the window appears when Hylki starts in All
Inboxes.

- **Fixed: no window and a busy processor when starting in All Inboxes**
  (#700, reported by mbetrifork). Showing the search scope in its menu turned
  that scope's radio on, and the radio sent the scope back to the list. Two
  different scopes sent in a row then echoed each other forever, so the
  window never appeared and later launches timed out handing off to it. The
  menu no longer sends back a scope it is only showing.

## 1.50.0-beta.1 — 2026-11-22

- **New: choose where a search starts** (#699, requested by bjesus).
  Settings → Message List → Search starts in sets the choice the scope
  picker opens on in each folder: This folder, This Account (Except Trash &
  Junk), This Account or Everywhere, the default. A search used to start in
  all folders from an Inbox and in the folder itself elsewhere. This Account
  becomes Everywhere in a view of several accounts. The info button beside each choice in the
  picker is gone: holding the pointer over a choice shows what it searches.

- **New: the sender's face on new-mail notifications** (#693, requested by
  wokawoka). A notification about one message shows the sender's contact
  photo, Gravatar or domain icon, round as in the list, in place of the app's
  icon. It follows the Gravatar and sender-logo switches, waits up to a second
  and a half for a face not looked up yet, and is left off a summary of
  several messages and when Show sender and subject is off. Works on GNOME and Plasma,
  in the Flatpak and outside it.

- **Fixed: the date filter's calendar looked out of place** (#696, fixed by
  José Miguel Sarasola). The calendar in the Dates column of the sort and
  filter popover kept GtkCalendar's boxed look: a dark fill, a frame, square
  filled arrows and an underlined today. It is now drawn like the rows beside
  it, with no frame or fill, flat rounded arrows, dimmed day names, round days
  that tint under the pointer, and today in the accent color. The Snooze and
  Send Later date and time picker and the date popovers of Create Event and
  Create Task have the same calendar, and the picker's hour and minute show
  two digits (13:00, not 13:0).

- **New: a shorter right-click menu on messages** (#692). The menu of a
  message in the list and of a card in the reader keeps replying, filing
  (Spam, Move To…, Archive, Snooze, Delete), then starring, read state and
  tags on its first page. **Create** holds Create Event…, Create Task…, Create
  Filter from Message… and Add Sender to Contacts. **More** holds Edit as
  New Message, Copy To…, View Source and Save as File…, and on a card the
  two print entries. A card's **View** holds remote content, the sender's
  fonts and colors, and Expand All and Collapse All. Translate stays on the
  first page when a service is set up. In the Inbox the card menu went from
  26 entries to 15, and the list's from 19 to 13.

- **New: contacts picked from the mail** (#677, requested by
  DarkStarCrashes123). **From Mail…** in the Contacts view's import menu
  lists everyone in the cached mail who is not a contact yet, with how many
  messages each is on, most first. The list can be searched, narrowed to
  one account or one folder, and ticked person by person or all at once; **Import** adds
  the ones ticked to the book chosen. Your own addresses, no-reply and
  bounce senders, and senders found only in Trash or Junk are left out.

- **New: contacts imported straight from Thunderbird** (#681, requested by
  DarkStarCrashes123). The Contacts view's import button is a menu, and
  **From Thunderbird…** finds Thunderbird's profiles (its own folder, the
  Flatpak's and the Snap's) and lists each address book with a switch in
  **Import Contacts**, Collected Addresses off. Cards keep Thunderbird's
  IDs, so importing again updates them, and mailing lists become groups.
  Without a profile in those places a folder chooser asks for it, and
  **From Files…** takes an `abook.sqlite`. The Flatpak reads the
  Thunderbird Flatpak's folder, read-only.

- **New: Empty Trash and Empty Junk say how many messages they erase**
  (#676, requested by DarkStarCrashes123). The question asks the server for
  the folder's count first: "47 messages will be erased from the server".
  Emptying every account's Trash or Junk from the unified row gives the
  total and each account's own count. A server that does not answer within
  a second and a half leaves the question as it was, without a number.

## 1.49.1 — 2026-11-22

A patch release with eight fixes: a message is kept in the Outbox until the
server takes it and goes ahead of background downloads, the window opens
when GNOME Online Accounts or the desktop portal does not answer, m toggles
a whole conversation, conversations open in On This Computer, and Fetch the
sender's key asks WKD and keys.openpgp.org.

- **Fixed: a message could be lost when Hylki was closed before it went**
  (#678, reported by DarkStarCrashes123). A message waited in memory between
  Send and the server taking it, and on a slow server it could wait behind
  minutes of other work; closing Hylki then lost it. Every message is now
  written to the Outbox when Send is pressed and leaves it once the server
  accepts it, so a failure, a quit or a crash leaves it there to be sent.
  While a message is on its way the Outbox does not list it: the Outbox
  appears only when a message could not be sent. A message the server
  refused stays in the Outbox with the reason, where Edit opens it.

- **Fixed: a message could take minutes to send** (#678). Sending waited
  behind folder syncs, flag checks and drafts downloaded in the background,
  which on Yahoo with large drafts was two minutes. A message being sent now
  goes ahead of them.

- **Fixed: m marked an unread conversation unread** (#679, reported by
  mbetrifork). Opening a conversation reads its newest message, and **m**
  toggled that message alone, so the first press made it unread while the
  others stayed unread. On a conversation's row **m** now toggles the whole
  conversation: any unread message makes it all read. A card picked in the
  reader still toggles that card.

- **Fixed: "entity not found" opening a conversation in On This Computer**
  (#689, reported by samuel-edlmeier). With the empty Inbox left out of
  the folder list, the cache numbered the folders one off from the ids
  the app knew, so a conversation's messages in other folders were looked
  for in the wrong one. The cache now keeps each folder's own id.

- **Fixed: no window when GNOME Online Accounts or the desktop portal does
  not answer** (#691, reported by thopanX). Startup asked GNOME Online
  Accounts for its accounts, and the date column asked the settings portal
  for the clock format, on the main thread with no time limit. One that never
  answered held the window from ever appearing, and every later launch timed
  out handing off to that instance. GOA now has 5 seconds at startup, and its
  accounts are left as they are without an answer. Portal calls give up
  after 2 seconds and are not tried again for 5 minutes. A launch that finds
  an instance that does not answer says so, with the command that ends it,
  instead of waiting a second time. The Background portal's calls take
  the same path, with their argument types fixed by José Miguel Sarasola
  (#694).

- **Fixed: Fetch the sender's key found nothing for many addresses** (#690,
  by James Reilly). gpg asks only the keyserver it is set up with,
  keyserver.ubuntu.com by default, which lacks many keys, and its WKD lookup
  refuses a redirect to another host. edward-en@fsf.org fails both ways.
  When gpg finds nothing, **Fetch the sender's key** and **Fetch by
  address…** now ask the provider's WKD again through Hylki's own HTTPS
  client, then keys.openpgp.org by address and by key id. A key found by
  address keeps only the user ids for that address and has to name it. One
  found by key id has to carry that id.

- **Fixed: message dialogs drawn near twice GNOME's width.** A large
  heading wider than the dialog never wraps, and libadwaita then sized the
  dialog to the body's single line. Every message dialog now lets its
  heading wrap and keeps GNOME's narrow width.

- **Fixed: a new account showed the storage row of the last account
  opened** in Settings → Accounts. The row is hidden until the account is
  saved and its server can be asked.

## 1.49.1-beta.1 — 2026-11-19

- **Fixed: a message could be lost when Hylki was closed before it went**
  (#678, reported by DarkStarCrashes123). A message waited in memory between
  Send and the server taking it, and on a slow server it could wait behind
  minutes of other work; closing Hylki then lost it. Every message is now
  written to the Outbox when Send is pressed and leaves it once the server
  accepts it, so a failure, a quit or a crash leaves it there to be sent.
  While a message is on its way the Outbox does not list it: the Outbox
  appears only when a message could not be sent. A message the server
  refused stays in the Outbox with the reason, where Edit opens it.

- **Fixed: a message could take minutes to send** (#678). Sending waited
  behind folder syncs, flag checks and drafts downloaded in the background,
  which on Yahoo with large drafts was two minutes. A message being sent now
  goes ahead of them.

## 1.49.0 — 2026-11-19

Everything from 1.49.0-beta.1 to 1.49.0-beta.4: Autocrypt, the message source
in the reader with find, contacts imported from CSV files, events and tasks
made from selected text, smart folders with negative and Gmail label
conditions, a send log with Undo after Discard, a Light / Dark Mode switch in
the composer, and plain text sent wrapped as format=flowed.

- **Fixed: the mail worker stopped on an address with Japanese text right
  after it** (#684, reported by mjoach). An address such as `example.jpも`,
  its domain followed by a letter of another script, stopped the account's
  connection, and messages being sent stayed on Sending… and were lost at
  quit. The domain now ends where the other script starts. If an account's
  connection stops all the same, its sends move to the Outbox and the
  connection starts again, up to three times in ten minutes.

- **Fixed: web links ran on into Chinese, Japanese, Korean or Thai text**
  (#684). Those scripts follow a link without a space, so their letters and
  full-width punctuation became part of the URL. They now end a link, and a
  link may start right after them, in the reader, Markdown and pasted text.

- **Fixed: a message could take a long time to open** (#680, reported by
  DarkStarCrashes123). Checks of a view's flags and tags, and drafts fetched
  in the background, kept the connection ahead of the message clicked. The
  message clicked now goes first. A draft over 8 MB is also fetched once,
  not again on every listing of its folder.

- **Fixed: m marked the conversation's first message, not the picked card**
  (#679, reported by mbetrifork). With a card picked in the reader, m marks
  that card read or unread, as the toolbar button does.

- **Fixed: an account header showed a hover when a click on it does
  nothing.** With Fold accounts with one click off in Settings → Sidebar,
  only the chevron lights up.

- **Fixed: the New Event and New Task dialogs cut calendar names short**
  (#685, reported by rsx-xp). The Calendar and Task list pickers, and the
  alarm pickers, show each name whole; a long name picked is shortened in
  the row and shown whole in its tooltip.

- **Fixed: message list previews showed HTML** (#683, reported by Khaitu).
  A plain-text part written with HTML entities, such as a marketing
  preheader of `&zwnj;` repeated, reached the list as written, and so did a
  server's preview of one on JMAP and Microsoft 365. A preview is now words
  only: tags, comments and a tag cut off by the fetch are removed and every
  entity is decoded, wherever the text came from. Rows already cached are
  shown cleaned and read again from an IMAP server when their folder syncs.

- **Added: a send log kept across restarts** (#678). Each message written
  leaves a line in `send-log.tsv` in Hylki's data folder for what happened
  to it: Send pressed, Undo Send, sent, not sent and why, held in the
  Outbox, discarded, and where its copy went. Export log includes the last
  30 days of it, without subjects and with addresses shortened.

- **Added: Undo after discarding a message** (#678). Discard in the
  composer's Save the message? dialog goes on the window's Undo history:
  Undo Discard in the main menu, or Ctrl+Z, opens the message again as it
  was. Settings → Composing → Undo after Discard, off by default, also shows
  a notice with Undo for 15 seconds.

- **Added: F5 checks for new mail** (#678), as the Refresh button does, in
  every key map. The shortcuts list and the command palette show it.

- **Fixed: mail sent from a POP3 account, or one with no Sent folder, kept
  no copy** (#678). A copy now goes to On This Computer's Sent folder, and
  On This Computer is added when there is none. An account whose server
  files its own copy of sent mail is left as it was.

- **Fixed: a sent message could be left with no copy** (#678). When the
  server would not take the copy into Sent, Hylki showed an error but kept
  nothing, and deleted the message's draft as after any send. The copy is
  now kept on this computer and saved to Sent when Hylki next connects, and
  the draft stays if the copy cannot be kept. The account's connection also
  no longer panics when it drops right after an edited draft is sent.

- **Fixed: replies sent from another computer joined their conversation
  only after Sent was opened** (#675). Hylki listed Sent at startup and
  when it was opened, so a reply sent elsewhere later stayed out of the
  conversation and the message list's thread. Sent is now listed again
  whenever the periodic check sees it change: by its next message number on
  IMAP, by its message count on Microsoft 365 and JMAP. On IMAP this
  includes the folder chosen for copies of sent mail.

- **Added: tooltips for cut subjects and previews** (#673, requested by
  3v1n0). Hovering a subject or preview that the message list cuts short
  shows its whole text in a tooltip: the full subject, and all of the
  preview Hylki keeps for the message, a few hundred characters. Text that
  fits shows no tooltip.

- **Added: Light / Dark Mode switch in the composer** (#671, by Fabio
  Rotondo). The editor's toolbar has the switch the reader has. It shows the
  text being written, its source and its preview in the other scheme, for
  that composer alone. The message sent is not affected. Settings → Reading
  → Light / Dark Mode switch shows or hides both switches, open composers
  included.

- **Fixed: Purelymail folders could fail to open** (#672, reported by
  rimmer). Purelymail can list flags with two backslashes, such as `\\Seen`,
  beside the real ones. They are not valid IMAP, and the parser failed the
  whole response on them, so the folder did not open and its mail did not
  sync. Hylki now leaves these flags out of the server's flag lists before
  reading them. They are not read as the flag they resemble: a message only
  shows as read, starred or answered when the server sets the real flag.
  Message text passes through untouched.

- **Added: events and tasks from selected text** (#637, requested by
  adri99-net). With text selected in the reader, the right-click menu offers
  **Create Event from Selection…** and **Create Task from Selection…**. The
  dialog starts from the date, start and end times, or range of days written
  in the selection ("Friday at 3pm", "Nov 20-22", "20/11, 14:00-15:30"),
  takes a short selection without its date as the title, and puts the
  selection in the notes. A day without a time makes an all-day event.
  Relative words and dates without a year count from the message's date.
  Month and weekday names are read in English and the desktop's language.
  The dates are read by fixed rules on this computer, with no language model.

- **Added: smart folders with negative conditions** (#639, requested by
  3v1n0). A text condition can now be **does not contain**, **is not**,
  **does not start with** or **does not end with**, and **No attachments**
  and **Not tagged** join the conditions. A new **Gmail label** condition
  finds mail by its labels, or with no text any label, so it can also find
  mail that has none. On Gmail, the copy of a message filed under a label
  now counts as having it, so "Not tagged Work" leaves out mail under Work.

- **Added: mail can be named by its Reply-To sender** (#641, requested by
  somepaulo). **Settings → Contacts → Show the Reply-To sender** names a
  message by the first address in its Reply-To header instead of From, in
  the message list, the reader and notifications, so a web form's mail
  shows the person who filled it in. The reader's header follows the name
  with "via" and the From address. Mail from your own accounts, and mail
  whose Reply-To repeats From, keep their sender. Off by default. A search
  for a sender now also finds the Reply-To name and address.

- **Added: the message source opens in the reader, with find**
  (#658, requested by samuel-edlmeier). View Source shows the source in
  place of the message, in the main window's reader or a message's own
  window, under a **Message Source** bar. **Show Message**, Esc or Ctrl+U
  again goes back to the message, as does opening another one. Ctrl+F finds
  in the source with the reader's find bar: matches are marked as you type,
  and Enter, Ctrl+G and the arrows step through them with a count. With the
  reading pane off, or for a message that is not open, the source still
  opens in a window of its own, which has the same find bar.

- **Added: the date sections of the message list fold** (#659, requested
  by samuel-edlmeier). A click on **Today**, **Yesterday** or another
  heading folds its section to the heading, which shows how many
  conversations it holds and a dot when any is unread, and a click on it
  again opens it. With the list focused, Left folds the section of the message the
  keyboard is on, once its conversation is folded, and Right or Enter on a
  folded heading opens it. Each folder, unified row, tag and smart folder
  keeps the sections folded in it.

- **Added: any folder's list can name the recipients instead of the
  sender** (#657, requested by samuel-edlmeier). **Show → Sender** or
  **Recipients** in the list's sort and filter popover, or in its ⋯ menu in
  Focus Mode, is kept for the open folder, unified row, tag or smart folder,
  as its sort is. Sent folders and the Outbox still name the recipients
  until Sender is chosen. The Outbox now always does, where it used to keep
  whatever the folder before it showed.

- **Added: contacts can be imported from CSV files, into any address
  book** (#655). The import in Settings → Contacts and in the Contacts view
  takes `.csv` files as well as `.vcf`, and opens **Import Contacts**, which
  asks for the address book (the Hylki book or any writable EDS book) and
  shows each CSV column with its first values and the contact field it
  fills. Columns start matched from the exports of Google Contacts, Outlook
  and Thunderbird, or from English names such as Name, Email and Phone, and
  any of them can be matched by hand. Labels and categories become contact
  groups in the book's own kind of group.

- **Changed: contacts move to another address book from a dialog.**
  **Move to Address Book…** in a contact's right-click menu, in the menu of
  several selected together, and **Move to…** in their pane open a dialog
  that lists the books they can go to, each under its account; one picked
  and **Move** pressed, they move, with no second question. It replaces the
  submenus of book names, and needs no address books in the sidebar to drag
  onto. The menu item stays in the menu, unavailable, when there is no other
  book to go to.

- **Fixed: a message with large attachments or pictures was slow to open**
  (#608, by Valentin Morice). A conversation with a 19 MB attachment opened
  in 150 ms instead of 360 ms, and one with megabytes of pictures in its
  body in 260 ms instead of 760 ms. Attachments are asked for once per
  opening and shared instead of copied, the attachment drawer is built once
  and renders each thumbnail once, and pictures carried in a message's body
  are served apart from its page. Logging at the info level no longer writes
  an attachment out byte by byte.

- **Added: an alias can be its account's default From address** (#157,
  requested by 3v1n0). **Default From address** in an alias's settings
  makes new messages from the account start from that alias, and replies to
  mail sent to none of the account's addresses. A reply to one of its
  addresses still answers from it. The alias list marks the default.

- **Added: Autocrypt** (#602, by James Reilly). Two switches in an
  account's settings, both off to start with: one sends the account's
  OpenPGP key with its mail, the other says the account prefers encrypted
  mail. With the first on, keys others send that way are kept, and so are
  the keys passed on in encrypted mail to several people (gossip). A key is
  taken only from mail that passes the sender check, and only for the
  address it came from. When everyone on a message prefers encrypted mail,
  Encrypt turns on by itself. Found keys stay in a keyring of their own,
  never the user's GnuPG keyring. Encrypting to a key from Autocrypt or WKD
  does not ask first; a key passed on by someone else is asked about, as a
  key in the keyring nobody vouched for is.

- **Added: each recipient shows whether they have an OpenPGP key** (#602,
  by James Reilly), and where it came from. **Settings → OpenPGP → Look up
  recipients' keys** asks each recipient's own domain (WKD) as they are
  added, and **Also ask a keyserver** asks keys.openpgp.org; both are off to
  start with.

- **Fixed: drafts of encrypted messages were saved readable** (#603, by
  James Reilly) on the server and in the cache. A draft of a message set to
  be encrypted is now encrypted to the user's own key, with its subject and
  recipients inside, and decrypted when opened again, with Encrypt on.
  Without a key of the user's own it is still saved readable.

- **Added: Space previews a reader card's attachment** (#625, requested by
  3v1n0). On an attachment chip beneath a message, **Space** shows the file
  as **Space** in the attachment drawer does: a picture or a PDF in Hylki's
  preview, any other file in the GNOME file previewer, whose arrow keys move
  through that message's files. **Enter** still opens it. **Tab** reaches the
  chips now: it used to stop on the message body, which reached none of its
  links, and then went back to the top of the reader. The focus token Hylki
  hands the previewer carries the time of the key press that asked for it.
  **Settings → Reading → Space shows pictures and PDFs in Sushi**
  sends those to the previewer too, in the drawer and the reader; it is off
  to start with, and greyed out where Sushi is not installed.

- **Changed: Reply in the original's format also answers formatted mail in
  rich text** (#646, requested by 3v1n0). With the setting on and new
  messages starting in plain text, a reply or forward to a message with
  formatting of its own opens in rich text, so its quote keeps its look.
  Plain-text mail is still answered in plain text. The switch now sits
  under **Start new messages in**.

- **Changed: plain text is sent wrapped** (#606, requested by 3v1n0). The
  text part of every message goes out as `format=flowed` (RFC 3676), as
  Thunderbird and Apple Mail send it: lines of at most 72 characters, each
  broken after a space, so a reader that knows flowed text joins them again
  and one that doesn't still gets lines of a readable length. Hard line
  breaks, quotes, the signature separator, Markdown code blocks and long
  links stay whole. A saved plain-text draft reopens with its paragraphs
  joined.

- **Changed: address completion suggests the people written to most
  first.** Anyone the user has sent mail to comes before an address that
  only matches the typing, and the most written to before the rest, so a
  newsletter no longer outranks a person. Mail sent is counted from the
  Sent folders (mail from one of the user's addresses or aliases) and from
  each send. A word inside a name now matches as well as its start.

- **Changed: the contributors and translators are on a Credits page** of
  the About dialog, opened from a **Credits** row under **Release Notes**,
  instead of over sixty rows on its main page.

- **Translations:** German (PRs #668, #674, #682 and #686 by Samuel
  Edlmeier), 2571 of 2576 strings translated. Russian (PR #670 by Ilya
  Semenkovich), 2564 of 2576 strings translated. French (PR #687 by
  frenchy82), complete at 2576.

## 1.49.0-beta.4 — 2026-11-19

- **Fixed: the mail worker stopped on an address with Japanese text right
  after it** (#684, reported by mjoach). An address such as `example.jpも`,
  its domain followed by a letter of another script, stopped the account's
  connection, and messages being sent stayed on Sending… and were lost at
  quit. The domain now ends where the other script starts. If an account's
  connection stops all the same, its sends move to the Outbox and the
  connection starts again, up to three times in ten minutes.

- **Fixed: web links ran on into Chinese, Japanese, Korean or Thai text**
  (#684). Those scripts follow a link without a space, so their letters and
  full-width punctuation became part of the URL. They now end a link, and a
  link may start right after them, in the reader, Markdown and pasted text.

- **Fixed: a message could take a long time to open** (#680, reported by
  DarkStarCrashes123). Checks of a view's flags and tags, and drafts fetched
  in the background, kept the connection ahead of the message clicked. The
  message clicked now goes first. A draft over 8 MB is also fetched once,
  not again on every listing of its folder.

- **Fixed: m marked the conversation's first message, not the picked card**
  (#679, reported by mbetrifork). With a card picked in the reader, m marks
  that card read or unread, as the toolbar button does.

- **Fixed: a translated "today" written with an apostrophe was not read in
  selected text** (#637), such as French "aujourd’hui", so Create Event
  from Selection missed the date.

- **Fixed: an account header showed a hover when a click on it does
  nothing.** With Fold accounts with one click off in Settings → Sidebar,
  only the chevron lights up.

- **Fixed: the New Event and New Task dialogs cut calendar names short**
  (#685, reported by rsx-xp). The Calendar and Task list pickers, and the
  alarm pickers, show each name whole; a long name picked is shortened in
  the row and shown whole in its tooltip.

- **Fixed: message list previews showed HTML** (#683, reported by Khaitu).
  A plain-text part written with HTML entities, such as a marketing
  preheader of `&zwnj;` repeated, reached the list as written, and so did a
  server's preview of one on JMAP and Microsoft 365. A preview is now words
  only: tags, comments and a tag cut off by the fetch are removed and every
  entity is decoded, wherever the text came from. Rows already cached are
  shown cleaned and read again from an IMAP server when their folder syncs.

- **Translations:** German (PR #686 by Samuel Edlmeier), 2571 of 2576
  strings translated. French (PR #687 by frenchy82), complete at 2576.

## 1.49.0-beta.3 — 2026-11-18

- **Added: a send log kept across restarts** (#678). Each message written
  leaves a line in `send-log.tsv` in Hylki's data folder for what happened
  to it: Send pressed, Undo Send, sent, not sent and why, held in the
  Outbox, discarded, and where its copy went. Export log includes the last
  30 days of it, without subjects and with addresses shortened.

- **Added: Undo after discarding a message** (#678). Discard in the
  composer's Save the message? dialog goes on the window's Undo history:
  Undo Discard in the main menu, or Ctrl+Z, opens the message again as it
  was. Settings → Composing → Undo after Discard, off by default, also shows
  a notice with Undo for 15 seconds.

- **Added: F5 checks for new mail** (#678), as the Refresh button does, in
  every key map. The shortcuts list and the command palette show it.

- **Fixed: mail sent from a POP3 account, or one with no Sent folder, kept
  no copy** (#678). A copy now goes to On This Computer's Sent folder, and
  On This Computer is added when there is none. An account whose server
  files its own copy of sent mail is left as it was.

- **Fixed: a sent message could be left with no copy** (#678). When the
  server would not take the copy into Sent, Hylki showed an error but kept
  nothing, and deleted the message's draft as after any send. The copy is
  now kept on this computer and saved to Sent when Hylki next connects, and
  the draft stays if the copy cannot be kept. The account's connection also
  no longer panics when it drops right after an edited draft is sent.

- **Fixed: replies sent from another computer joined their conversation
  only after Sent was opened** (#675). Hylki listed Sent at startup and
  when it was opened, so a reply sent elsewhere later stayed out of the
  conversation and the message list's thread. Sent is now listed again
  whenever the periodic check sees it change: by its next message number on
  IMAP, by its message count on Microsoft 365 and JMAP. On IMAP this
  includes the folder chosen for copies of sent mail.

- **Translations:** German (PR #682 by Samuel Edlmeier), 2567 of 2571
  strings translated.

## 1.49.0-beta.2 — 2026-11-17

- **Added: tooltips for cut subjects and previews** (#673, requested by
  3v1n0). Hovering a subject or preview that the message list cuts short
  shows its whole text in a tooltip: the full subject, and all of the
  preview Hylki keeps for the message, a few hundred characters. Text that
  fits shows no tooltip.

- **Added: Light / Dark Mode switch in the composer** (#671, by Fabio
  Rotondo). The editor's toolbar has the switch the reader has. It shows the
  text being written, its source and its preview in the other scheme, for
  that composer alone. The message sent is not affected. Settings → Reading
  → Light / Dark Mode switch shows or hides both switches, open composers
  included.

- **Fixed: Purelymail folders could fail to open** (#672, reported by
  rimmer). Purelymail can list flags with two backslashes, such as `\\Seen`,
  beside the real ones. They are not valid IMAP, and the parser failed the
  whole response on them, so the folder did not open and its mail did not
  sync. Hylki now leaves these flags out of the server's flag lists before
  reading them. They are not read as the flag they resemble: a message only
  shows as read, starred or answered when the server sets the real flag.
  Message text passes through untouched.

- **Added: events and tasks from selected text** (#637, requested by
  adri99-net). With text selected in the reader, the right-click menu offers
  **Create Event from Selection…** and **Create Task from Selection…**. The
  dialog starts from the date, start and end times, or range of days written
  in the selection ("Friday at 3pm", "Nov 20-22", "20/11, 14:00-15:30"),
  takes a short selection without its date as the title, and puts the
  selection in the notes. A day without a time makes an all-day event.
  Relative words and dates without a year count from the message's date.
  Month and weekday names are read in English and the desktop's language.
  The dates are read by fixed rules on this computer, with no language model.

- **Added: smart folders with negative conditions** (#639, requested by
  3v1n0). A text condition can now be **does not contain**, **is not**,
  **does not start with** or **does not end with**, and **No attachments**
  and **Not tagged** join the conditions. A new **Gmail label** condition
  finds mail by its labels, or with no text any label, so it can also find
  mail that has none. On Gmail, the copy of a message filed under a label
  now counts as having it, so "Not tagged Work" leaves out mail under Work.

- **Added: mail can be named by its Reply-To sender** (#641, requested by
  somepaulo). **Settings → Contacts → Show the Reply-To sender** names a
  message by the first address in its Reply-To header instead of From, in
  the message list, the reader and notifications, so a web form's mail
  shows the person who filled it in. The reader's header follows the name
  with "via" and the From address. Mail from your own accounts, and mail
  whose Reply-To repeats From, keep their sender. Off by default. A search
  for a sender now also finds the Reply-To name and address.

- **Changed: contacts move to another address book from a dialog.**
  **Move to Address Book…** in a contact's right-click menu, in the menu of
  several selected together, and **Move to…** in their pane open a dialog
  that lists the books they can go to, each under its account; one picked
  and **Move** pressed, they move, with no second question. It replaces the
  submenus of book names, and needs no address books in the sidebar to drag
  onto. The menu item stays in the menu, unavailable, when there is no other
  book to go to.

- **Translations:** German (PRs #668 and #674 by Samuel Edlmeier),
  complete. Russian (PR #670 by Ilya Semenkovich), 2564 of 2566 strings
  translated.

## 1.48.4 — 2026-11-17

A patch release with one fix: sending a message no longer runs the system
out of memory on the NVIDIA driver.

- **Fixed: sending a new message could run the system out of memory on
  NVIDIA** (#669, reported by glw907). The composer that covers the reader
  slid in and out by stretching instead of moving: on the last frames of
  its slide its editor was millions of pixels tall, and WebKit made a
  drawing surface that size. On the proprietary NVIDIA driver that surface
  fell back to shared memory, about 30 GB for one send. The composer now
  keeps the pane's size and moves over it, and its WebView stays the same
  size throughout.

## 1.48.3 — 2026-11-16

A patch release with three fixes and a French update: contacts moved to a
Nextcloud address book leave the Hylki book, shared mailboxes nest under
their parents in the Folders tree, and address book names show whole in
their dropdowns.

- **Fixed: contacts moved to a Nextcloud book stayed in the Hylki book**
  (#652, reported by 7system7). Evolution Data Server keeps a server's
  address book read-only for a moment after it opens, until it has
  connected, and refuses every write in that time with "Permission
  denied". When no other app held the book open, a move, copy or edit into
  it failed that way, so moved contacts stayed where they were and showed
  again beside the next import. A write now waits up to 10 seconds for its
  book to become writable, and a book gets 5 seconds before it counts as
  read-only, so a Nextcloud book that had not been opened yet is no longer
  missing from the books contacts can go to.

- **Fixed: shared mailboxes drew at the top of Folders with no parent**
  (#664, by Peter Hagen). On Dovecot servers, mailcow among them, a shared
  mailbox such as `Shared/user@dom/INBOX` showed as a lone "Inbox", because
  the levels above it cannot be opened and the server lists them as
  containers only. The Folders tree now draws those levels as rows of their
  own, so the mailbox nests as Shared, then user@dom, then INBOX. The rows
  fold like any parent but cannot be selected, dragged, dropped into or
  right-clicked. Gmail's own `[Gmail]` container is left out, so its labels
  stay where they were.

- **Fixed: address book names cut off in their dropdowns** (#663, by Peter
  Hagen). Settings → Contacts → **Save new contacts in** and the **Address
  book** row of the contact and group editors now list every book's name
  whole, so two books of one CardDAV account that share a long prefix can be
  told apart. The row's own value keeps its width and shows the whole name as
  a tooltip. The address book picker above the contact list shows the
  checkmark on the picked book, like the others.

- **Translations:** French (PR #660 by frenchy82), 2498 of 2503 strings
  translated.

## 1.49.0-beta.1 — 2026-11-15

- **Added: the message source opens in the reader, with find**
  (#658, requested by samuel-edlmeier). View Source shows the source in
  place of the message, in the main window's reader or a message's own
  window, under a **Message Source** bar. **Show Message**, Esc or Ctrl+U
  again goes back to the message, as does opening another one. Ctrl+F finds
  in the source with the reader's find bar: matches are marked as you type,
  and Enter, Ctrl+G and the arrows step through them with a count. With the
  reading pane off, or for a message that is not open, the source still
  opens in a window of its own, which has the same find bar.

- **Added: the date sections of the message list fold** (#659, requested
  by samuel-edlmeier). A click on **Today**, **Yesterday** or another
  heading folds its section to the heading, which shows how many
  conversations it holds and a dot when any is unread, and a click on it
  again opens it. With the list focused, Left folds the section of the message the
  keyboard is on, once its conversation is folded, and Right or Enter on a
  folded heading opens it. Each folder, unified row, tag and smart folder
  keeps the sections folded in it.

- **Added: any folder's list can name the recipients instead of the
  sender** (#657, requested by samuel-edlmeier). **Show → Sender** or
  **Recipients** in the list's sort and filter popover, or in its ⋯ menu in
  Focus Mode, is kept for the open folder, unified row, tag or smart folder,
  as its sort is. Sent folders and the Outbox still name the recipients
  until Sender is chosen. The Outbox now always does, where it used to keep
  whatever the folder before it showed.

- **Added: contacts can be imported from CSV files, into any address
  book** (#655). The import in Settings → Contacts and in the Contacts view
  takes `.csv` files as well as `.vcf`, and opens **Import Contacts**, which
  asks for the address book (the Hylki book or any writable EDS book) and
  shows each CSV column with its first values and the contact field it
  fills. Columns start matched from the exports of Google Contacts, Outlook
  and Thunderbird, or from English names such as Name, Email and Phone, and
  any of them can be matched by hand. Labels and categories become contact
  groups in the book's own kind of group.

- **Fixed: a message with large attachments or pictures was slow to open**
  (#608, by Valentin Morice). A conversation with a 19 MB attachment opened
  in 150 ms instead of 360 ms, and one with megabytes of pictures in its
  body in 260 ms instead of 760 ms. Attachments are asked for once per
  opening and shared instead of copied, the attachment drawer is built once
  and renders each thumbnail once, and pictures carried in a message's body
  are served apart from its page. Logging at the info level no longer writes
  an attachment out byte by byte.

- **Added: an alias can be its account's default From address** (#157,
  requested by 3v1n0). **Default From address** in an alias's settings
  makes new messages from the account start from that alias, and replies to
  mail sent to none of the account's addresses. A reply to one of its
  addresses still answers from it. The alias list marks the default.

- **Added: Autocrypt** (#602, by James Reilly). Two switches in an
  account's settings, both off to start with: one sends the account's
  OpenPGP key with its mail, the other says the account prefers encrypted
  mail. With the first on, keys others send that way are kept, and so are
  the keys passed on in encrypted mail to several people (gossip). A key is
  taken only from mail that passes the sender check, and only for the
  address it came from. When everyone on a message prefers encrypted mail,
  Encrypt turns on by itself. Found keys stay in a keyring of their own,
  never the user's GnuPG keyring. Encrypting to a key from Autocrypt or WKD
  does not ask first; a key passed on by someone else is asked about, as a
  key in the keyring nobody vouched for is.

- **Added: each recipient shows whether they have an OpenPGP key** (#602,
  by James Reilly), and where it came from. **Settings → OpenPGP → Look up
  recipients' keys** asks each recipient's own domain (WKD) as they are
  added, and **Also ask a keyserver** asks keys.openpgp.org; both are off to
  start with.

- **Fixed: drafts of encrypted messages were saved readable** (#603, by
  James Reilly) on the server and in the cache. A draft of a message set to
  be encrypted is now encrypted to the user's own key, with its subject and
  recipients inside, and decrypted when opened again, with Encrypt on.
  Without a key of the user's own it is still saved readable.

- **Added: Space previews a reader card's attachment** (#625, requested by
  3v1n0). On an attachment chip beneath a message, **Space** shows the file
  as **Space** in the attachment drawer does: a picture or a PDF in Hylki's
  preview, any other file in the GNOME file previewer, whose arrow keys move
  through that message's files. **Enter** still opens it. **Tab** reaches the
  chips now: it used to stop on the message body, which reached none of its
  links, and then went back to the top of the reader. The focus token Hylki
  hands the previewer carries the time of the key press that asked for it.
  **Settings → Reading → Space shows pictures and PDFs in Sushi**
  sends those to the previewer too, in the drawer and the reader; it is off
  to start with, and greyed out where Sushi is not installed.

- **Changed: Reply in the original's format also answers formatted mail in
  rich text** (#646, requested by 3v1n0). With the setting on and new
  messages starting in plain text, a reply or forward to a message with
  formatting of its own opens in rich text, so its quote keeps its look.
  Plain-text mail is still answered in plain text. The switch now sits
  under **Start new messages in**.

- **Changed: plain text is sent wrapped** (#606, requested by 3v1n0). The
  text part of every message goes out as `format=flowed` (RFC 3676), as
  Thunderbird and Apple Mail send it: lines of at most 72 characters, each
  broken after a space, so a reader that knows flowed text joins them again
  and one that doesn't still gets lines of a readable length. Hard line
  breaks, quotes, the signature separator, Markdown code blocks and long
  links stay whole. A saved plain-text draft reopens with its paragraphs
  joined.

- **Fixed: shared mailboxes drew at the top of Folders with no parent**
  (#664, by Peter Hagen). On Dovecot servers, mailcow among them, a shared
  mailbox such as `Shared/user@dom/INBOX` showed as a lone "Inbox", because
  the levels above it cannot be opened and the server lists them as
  containers only. The Folders tree now draws those levels as rows of their
  own, so the mailbox nests as Shared, then user@dom, then INBOX. The rows
  fold like any parent but cannot be selected, dragged, dropped into or
  right-clicked. Gmail's own `[Gmail]` container is left out, so its labels
  stay where they were.

- **Fixed: address book names cut off in their dropdowns** (#663, by Peter
  Hagen). Settings → Contacts → **Save new contacts in** and the **Address
  book** row of the contact and group editors now list every book's name
  whole, so two books of one CardDAV account that share a long prefix can be
  told apart. The row's own value keeps its width and shows the whole name as
  a tooltip. The address book picker above the contact list shows the
  checkmark on the picked book, like the others.

- **Changed: address completion suggests the people written to most
  first.** Anyone the user has sent mail to comes before an address that
  only matches the typing, and the most written to before the rest, so a
  newsletter no longer outranks a person. Mail sent is counted from the
  Sent folders (mail from one of the user's addresses or aliases) and from
  each send. A word inside a name now matches as well as its start.

- **Changed: the contributors and translators are on a Credits page** of
  the About dialog, opened from a **Credits** row under **Release Notes**,
  instead of over sixty rows on its main page.

- **Translations:** French (PR #660 by frenchy82), 2487 of 2549 strings
  translated.

## 1.48.2 — 2026-11-15

A patch release with two fixes: OpenPGP signatures stay valid when the
message passes through a Microsoft Exchange server, and the composer no
longer flickers on the NVIDIA driver.

- **Fixed: signed mail sent through Exchange arrived with a bad signature**
  (#666, reported by Roblexander). Exchange rewrites a message's MIME on the
  way out and leaves a blank line before the boundary that ends the signed
  part, which hands that part a line break its signature never covered.
  Hylki now writes the signed part the way Evolution does, ending with that
  line break and signing it, so there is nothing left for the server to
  change. Mail already sent the old way still shows a bad signature.

- **Fixed: the composer flickered and garbled its text on NVIDIA** (#665,
  by reqhald). The rich text editor and its preview were the only WebViews
  with a transparent background, and a transparent WebView keeps an alpha
  channel in its surface, which the proprietary NVIDIA driver draws as
  flicker and garbled text. They now paint the theme's ground, as the
  reader does, and follow it when the theme changes.

## 1.48.1 — 2026-11-13

A patch release with the fixes since 1.48.0: the app no longer aborts after a
new-mail sound, addresses in plain-text mail are links, Nextcloud contact
groups work, a message opened from a file can be saved, and the reader's
attachment icons and chips follow the theme.

- **Fixed: the app aborted after a new-mail sound** (#644 and #661, reported
  by samuel-edlmeier). GTK's media player gave even a sound a video output
  that shares GDK's EGL display on Wayland, and GStreamer closed that display
  when the sound was let go. With the OpenGL renderer the next frame failed
  to draw and the app aborted; with the Vulkan renderer it aborted later, the
  first time something else needed GL, such as sending a reply from the
  reading pane. The sound now plays through GStreamer's `playbin` with audio
  only, which never touches GL.

- **Fixed: account settings hints can be translated** (#656, reported by
  samuel-edlmeier). The hints under "Save a copy of sent mail in", "Save a
  copy of replies in" and the GNOME Online Accounts switch were never in
  the translation template, so they stayed in English in every language.

- **Fixed: a message opened from a file can be saved and imported** (#398,
  reported by 3v1n0). In the window of a `.eml` or `.msg` file, or of a
  message attached to another, Save as File and View Source did nothing,
  as there was no server to ask; they now use the file's own bytes. Its
  right-click menu has Copy To…, which stores the message in a folder of
  any account that takes mail, and no longer offers Star, Archive, Delete
  and the rest. Message windows of mail on a server gain Copy To… too.

- **Fixed: addresses in plain-text mail are links** (#653, reported by
  3v1n0). Email addresses, Matrix IDs (`@name:server.org`, opened through
  matrix.to) and fediverse handles (`@name@server.org`, opened on their
  server) in plain-text mail are now links, as web addresses were. The
  Markdown composer read a fediverse handle as an `@` in front of an email
  address; it links it as a handle now. Cache v25 drops the plain bodies
  holding an `@` once, so mail already read renders again.

- **Fixed: contact groups in Nextcloud books** (#652, reported by 7system7).
  Nextcloud keeps a group as a category on each member's card, not as a
  card of its own, so Hylki listed none of its groups, and a group made in
  Hylki showed in Nextcloud as a contact. The categories on a
  Nextcloud book's contacts are now its groups in Hylki, and making,
  changing, renaming or deleting a group there changes the categories on
  its people's cards. Send as Bcc for such a group is kept in Hylki.

- **Fixed: the file previewer could open without focus on X11** (#625).
  The focus token Hylki hands the GNOME file previewer from the attachment
  drawer carries the time of the Space press that asked for it, where it
  used to take the display's last user time.

- **Fixed: attachment icons in the reader kept fixed colors** (#651,
  reported by yioannides). A PDF's icon now wears the theme's error color,
  as the importance mark does since #619, and the other file types take the
  GNOME palette: shade 1 in a dark scheme, shade 5 in a light one, the steps
  that keep 3:1 contrast on a card. Archives are brown, since no yellow step
  reads on white; audio and video share purple, a calendar shares blue, and
  an image is grey like any other file. The attachment drawer, the gallery
  and the lightbox use the same colors.

- **Changed: the reader's outlined chips are filled** (#651). An attachment
  is a pair of filled buttons, open and save, the folder chip on a card is a
  filled pill, and an invitation's answer buttons lose their outline, in
  the style of the recipients chip and the Unsubscribe button (#342).
  Their fills mix from the theme's own foreground, so in light mode they
  are as light as a selected sidebar row.

## 1.48.0 — 2026-11-12

Everything from 1.48.0-beta.1 to 1.48.0-beta.7: AI agents that reach your mail
over MCP as far as you allow, an encrypted mail cache, templates inserted from
the composer, attachments previewed in the GNOME file previewer, a sort kept
for each folder, trackers taken off links, warnings before opening a program
or encrypting to a key nobody has trusted, a narrower window, and faster mail
on large Gmail accounts.

- **Fixed: a search from one account's folder looked in every account**
  (#649, reported by rsx-xp). From an account's folder the scope picker now
  offers **This Account** and **This Account (Except Trash & Junk)**, the
  default, and both look only in that account, on disk and on the server.
  From a unified view the scopes are unchanged, and **Everywhere** covers
  every account.

- **Fixed: Enter and a paste left the new line below the composer's edge**
  (#645). WebKit scrolls to the caret only after its own typing, not after
  the editing commands the composer's Enter and paste handlers run, so the
  caret could end up out of sight. The composer now scrolls to it.

- **Fixed: Shift+click could not extend a selection of a message's text**
  (#643). The click picked a range of cards and cleared the selection
  WebKit had just extended. When the body holds a selection, a Shift+click
  is now left to the text.

- **Fixed: the app could crash as a message opened on Wayland** (#650). The
  sender's initials circle was drawn through the GPU renderer of the first
  window, which can be a hidden one, as after opening the window from the
  tray; a hidden window has no surface to draw to, and the app aborted. The
  circle is now drawn without the GPU.

- **Fixed: the hint shown when no spelling dictionaries are installed was
  missing** (#650). The line in **Settings → Composing** was dropped
  because of the markup in its text.

- **Fixed: the message list stayed narrow after the window grew** (#648,
  reported by MisterPerson42). A window too small for the list's width
  narrowed the list, and that narrower width was kept, so the list had to be
  dragged wide again after maximizing. The list now goes back to the width it
  was dragged to, and with the reader below the list, to its height.

- **Added: Resize the list with the window** (#648). **Settings → Message
  List → Resize the list with the window**, off by default, keeps the list's
  share of the window instead of its width as the window resizes. Turned on,
  the list keeps the share it has at that moment; a drag sets a new one.

- **Added: attachments preview in the GNOME file previewer** (#625). Where
  Sushi is installed, Space on a file in the attachment drawer, or Preview
  in the right-click menu of a file in the drawer, the attachment gallery or
  the composer, shows it in Sushi over Hylki's window, as Space does in GNOME
  Files. The arrow keys there step through the drawer's files. Pictures and
  PDFs keep Hylki's own preview, and Enter opens a file as a double click
  does. The Flatpak gains `--talk-name=org.gnome.NautilusPreviewer` for it.

- **Added: Contacts and Attachments in the launcher's menu** (by
  ChrisLauinger77, #626). Right-clicking Hylki's icon in the dock or app grid
  now offers **Contacts** and **Attachments** beside **New Message**, opening
  the window on that view. From a terminal, `hylki --contacts` and
  `hylki --attachments` do the same, and hand over to the window already
  open.

- **Added: the mail cache can be encrypted on disk** (by hanthor, #601).
  **Settings → Privacy → Encrypt stored mail**, off by default, makes
  `cache.db`, which holds every message and attachment kept on the computer,
  a SQLCipher database under a random key kept in the keyring. The cache is
  converted at the next start, in a window that shows its progress, and left
  as it was if that fails or is quit. A keyring that is locked, or a key that
  is missing or wrong, never opens the cache unencrypted: Hylki asks to try
  again, quit, or reset the cache, and shows a window while the keyring is
  slow to answer. Versions before this one cannot open an encrypted cache, so
  turning it on asks first and says to turn it off before going back to one.

- **Added: Ask before switching to plain text can be turned off.**
  **Settings → Composing → Ask before switching to plain text**, on by
  default, is the question asked when a message holding formatting,
  pictures or links is switched from rich text to plain text. Off, the
  message switches at once.

- **Changed: the window goes narrower** (#624). The window's minimum width
  was 904 pixels whatever the layout, which kept it from tiling to half of a
  laptop screen. It now follows what is on show: about 520 pixels with the
  reader below the list, about 810 with the reader beside the list, where a
  message being written has room for its buttons, and about 780 with the
  reader off and the toolbar in the list's header. The Attachments
  page no longer holds the window wide while the mail is showing.

- **Fixed: a message opened while mail was being archived or marked read
  waited for all of it** (#296). Each account's server connection takes one
  request at a time, and a message's text was kept behind every move and
  read or star change queued before it; on a slow server a run of them held
  the reader on its spinner for a minute or more. The text is now fetched
  first, unless one of those changes moves that very message. Each change
  also no longer selects its folder again when it is already open, which
  cost 2 to 3 seconds apiece on a large Gmail inbox. Undoing a delete of
  many messages finds them again 50 at a time instead of one by one, which
  took nine minutes for 425 messages on Gmail. A message moved or deleted
  on another device says so in the reader at once, instead of being asked
  for six times over 20 seconds and ending in an error.

- **Fixed: large Gmail accounts were slow in other ways too** (#296). The
  unread count of a folder is now asked of the server as a number where it
  can give one (ESEARCH), instead of as the list of every unread message:
  for a Gmail All Mail with 234,000 unread messages that list was about
  1.5 MB, fetched again on every change. A page of conversations finds its
  members in other folders with one pass over the cache instead of one per
  conversation, which took a page of 205 conversations from about 9 seconds
  to under a tenth of a second on an 87,000-message cache. A message opened
  while the account is still connecting is fetched first on the new
  connection, rather than after a second connect. How the server's folders
  nest is read once per run instead of at every reconnect, and its
  capabilities once per connection instead of before every move. Read and
  star changes to one message that queue up while the server is busy are
  sent as the last one only.

- **Fixed: the single-key shortcuts did nothing in Drafts** (#392, reported
  by 3v1n0). Selecting a draft opened it in the reading pane and put the
  keyboard in the editor, so the next key was typed into the draft, and the
  action keys found no message to act on. A draft selected from the list now
  leaves the keyboard on the list, and the keys act on it; o, Enter or a
  click moves into the editor. A draft deleted or moved while its editor is
  open closes the editor without saving it back.

- **Fixed: Gmail's x dropped the conversation picked with the pointer**
  (#392, reported by 3v1n0). With a conversation opened by a click, j to
  another and x, only the second ended up selected. Both are now.

- **Fixed: a message was marked read before it had loaded** (#638). A
  message opened while its text was still being fetched was marked read at
  once, or two seconds later with **Settings → Reading → Mark as read** set
  to **After two seconds**, whether or not the text had come. It is now marked once
  the text shows, and the two seconds count from then. In a conversation, a
  message still saying Loading… is no longer marked as it scrolls past, and
  the count for each message starts once its text is drawn.

- **Fixed: Open at startup and the window size were forgotten after a
  logout** (#642). The window size was saved only when the window closed,
  so a logout, a restart or an update, or a resize after closing to the
  background, lost it; it is now saved a second after it changes. The view
  set under **Settings → Sidebar → Open at startup** waited five seconds
  from launch for its account, and a slow start (a login, the first start
  after an update) ran that out and opened All Inboxes, which then replaced
  the remembered view. The wait now starts once the account is listed, and a
  stand-in view is never remembered. Settings files are written beside the
  old one and then put in its place, so a write cut short by a logout no
  longer leaves an empty file that resets every remembered setting.

- **Fixed: mail sent as an alias with its own SMTP server was kept
  nowhere** (#640). With **Server saves its own copy of sent mail** on, Hylki
  saved no copy of anything it sent, but the server only sees mail that
  leaves through the account's SMTP. Mail sent as an alias through the
  alias's own server now gets Hylki's copy in Sent, or beside the message it
  answers, as the account's settings say.

- **Added: Server saves its own copy of sent mail for each alias** (#647,
  requested by 3v1n0). An alias with its own SMTP server has the switch in
  its settings, off by default. On, mail sent as that alias gets no copy
  from Hylki, whatever the account's switch says. The account's sent copy
  rows stay available while an alias still needs Hylki's copy.

- **Fixed: Ctrl+P in an attachment's preview printed the message** (#632).
  With a PDF or a picture open in Hylki's full-window preview, Ctrl+P now
  prints that file, as does a new printer button beside Open and Download. A
  PDF goes to the printer as it is; a picture is centred on one page inside
  15 mm margins, shrunk to fit and never enlarged past its size on screen.
  The same applies in a message's own window.

- **Fixed: a narrow reader was drawn past the window's edge when a message
  had attachments** (#624). The attachment drawer's header needs about 560
  pixels with its thumbnail size slider, and a narrower reader lost its ⋯,
  the window's close button and the right side of the message. The slider
  now folds away while the reader is too narrow for it.

- **Fixed: a name with a part in parentheses got a bracket for an initial**
  (#627). libadwaita takes the first character of the first and last word,
  so "Foo Bar (Baz)" showed "F(" and ".Foo" showed ".". Initials now skip
  anything in parentheses and the punctuation a word starts with, as
  libadwaita merge request 1848 proposes, so those read "FB" and "F". This
  covers the message list, the reader's cards, the account circles, the
  contacts window, the contact picker and the drag card. A name that is
  nothing but a parenthesis keeps its letters.

- **Fixed: cells copied from a spreadsheet pasted as a picture** (#623).
  LibreOffice Calc, like Word and other office programs, puts a picture of
  the selection on the clipboard beside the cells, and the composer always
  took the picture. When the clipboard's HTML holds text, the paste now uses
  it. A copied picture still pastes as a picture.
  The cells arrive as a table that looks as it does in other mail clients:
  the font, colors, borders and column widths the spreadsheet set, which
  Calc keeps partly in a stylesheet the paste used to drop, are written onto
  the table, so they go out with the message too. Ctrl+V pastes
  them as a table even with **Paste as plain text** on, the default, where it
  used to give tab-separated text; a single cell still arrives as its value,
  and Ctrl+Shift+V or **Paste as Plain Text** gives the text. In a
  dark composer the table shows on the white it was made on, a double line
  is drawn as two, and the typing goes on below the table.
  While the caret is in a table, faint lines mark the cells that have no
  borders of their own, so such a table can be filled in. The lines are not
  part of the message and go when the caret leaves the table.

- **Fixed: indented text lost its indent in the composer** (#635). Text
  pasted without formatting, and a plain-text draft opened again, lost the
  spaces at the start of each line and had other runs of spaces cut to one,
  so an indented list was sent flat. Indents, runs of spaces and tabs (as
  spaces to the next stop of eight) now stay as they were, on screen and in
  what is sent. Plain text pasted into rich text no longer becomes a
  paragraph a line, which put an empty line under every line of the text
  part, and of the message when switched to plain text.

- **Fixed: a plain-text draft opened again in rich text** (#634). A message
  written in plain text came back in the composer's default format when its
  draft was opened, when Undo Send was pressed, when it was edited in the
  Outbox, and when it was used as a template or with Edit as New. A message
  with no HTML part now opens in plain text, whatever the default.

- **Fixed: saving a draft could leave a second copy in Drafts** (#634). An
  automatic save that began just before Save, Send or Discard reached the
  server after the composer had closed, with no draft to replace. The copy
  it made stayed beside the saved one, or the clean-up that followed
  removed the saved one instead. A closing composer now saves nothing more
  on its own.

- **Fixed: a message attached to another opened the Send file dialog**
  (#622). An attached message the sender gave no file name was listed as
  `attachment-1`, a blank file, and opening it handed it to the desktop,
  which passed it back to Hylki as a file to attach. Attached messages are
  now listed under their subject with `.eml` and open in a message window of
  their own. A file with no suffix that starts with mail headers, as one
  saved from an older version does, is read as a message too.

- **Fixed: mail a filter sends to Trash or Junk still raised a new mail
  notification** (#621, by Fabio Rotondo). A filter that moves a new message
  into Trash or Junk now gives no notification and no sound for it, as the
  tray icon already showed no new mail. Mail filed into any other folder is
  still announced.

- **Fixed: plain-text mail stopped a third of the way across the reader**
  (#606). Thunderbird, Apple Mail and Evolution send plain text as
  `format=flowed` (RFC 3676): lines broken at about 72 characters, with a
  space before each break so the reader can join them again. Hylki showed the
  breaks as they arrived. The lines of a paragraph are now joined and wrap to
  the pane, quoted paragraphs included; lines the sender ended without the
  space stay as written. Plain-text messages already read are rendered again
  the next time they are opened.

- **Fixed: the remote picture cache could delete other programs' files**
  (#614). Outside Flatpak the cache was kept in `~/.cache/remote` rather than
  `~/.cache/hylki/remote`, and its weekly trim removed every file in that
  folder. It now lives in `~/.cache/hylki/remote`, and a trim touches only the
  files the cache wrote. Hylki's own entries are cleared out of the old
  folder, which goes only if nothing else is left in it.

- **Fixed: a Microsoft account could stop checking for mail after a
  suspend** (#618, reported by jorgegarciaavila). Requests to Microsoft Graph
  and to Microsoft's sign-in had no read deadline, so a download whose
  connection died while the computer slept waited for it forever, and every
  later check and Refresh queued behind it until the account was switched off
  and on. A request now fails after a minute without an answer (half a minute
  for a sign-in renewal), and the next check connects again. Each request
  opens its own connection: 1.48.0-beta.4 kept connections for the next
  request, and the HTTP library drops the deadline from a kept one, so a
  connection that died during a suspend could still hold the account.

- **Fixed: choosing a CSV file from the merge field button stopped the window
  responding** (#617, reported by samuel-edlmeier). The field list tried to
  open again by itself once the file was chosen. GNOME refuses a popup that
  no click in the window asked for, and the window was left waiting on a list
  that was never shown, ignoring every click and key until Hylki was
  restarted. The file is now only remembered, and its columns are in the list
  the next time the button is clicked.

- **Fixed: the warning before deleting a conversation was always in
  English** (#620, reported by samuel-edlmeier). Its text was missing from
  `po/hylki.pot`, as were the dialog shown when the desktop portal cannot open
  an attachment and the two Microsoft sign-in errors. All four can now be
  translated. The warning also names Settings rather than Preferences, the
  name the window has.

- **Added: Insert Template in the composer** (#610, by FLASH911). A button in
  the formatting row puts a saved template's text into the message being
  written, at the cursor, so a reply can use a standard answer and keep its
  recipients, subject and quote. The template's own signature is left out.
  The button shows only when an account has a Templates folder.

- **Added: several names on one send-as address** (#610, by FLASH911). A
  shared mailbox can send as, say, a manager and a director: aliases may now
  repeat an address, or the account's own, under another name. Such an
  address goes through the account's own SMTP server, since an alias's server
  is chosen by address. A draft reopens on the name it was saved with.

- **Added: a signature can name the sender** (#610, by FLASH911). The
  signature editor's **Sender name** replaces the account's name in From
  while that signature is in the message. It applies to the account's own
  address; aliases keep their names.

- **Changed: Save as Template says where the template went.** The composer
  stays open after the save, so nothing showed that it had worked. A
  notification now names the Templates folder and the account once the server
  has the copy.

- **Changed: one message fades into the next in the reading pane.** Since
  #570 the pane cut from one message to the next; the old message now fades
  out over the new one in 80 ms.

- **Fixed: sent and deleted drafts stayed in Drafts with Aster Mail** (#604,
  reported by czinehuba). Aster Bridge refuses to move a draft to Trash once
  its server no longer has the draft. A draft it will not move is now marked
  deleted and erased in place, and a refusal that names a reason other than
  TRYCREATE no longer makes the app create the folder and try again.

- **Changed: the status bar is always blue.** It took the desktop accent
  color, so a pink or green accent turned it pink or green. It is now
  `#3383e0` whatever the accent, and still turns amber for an error or while
  offline.

- **Fixed: the high-importance mark in the reader was a fixed red** (#619,
  reported by yioannides). The mark beside a message's date was always
  `#e01b24`, in light and dark alike, while the message list draws it in the
  theme's error color. The reader now uses the same color as the list. The
  sender check, the OpenPGP chip and a returned read receipt in a message's
  header now take the theme's error, warning and success colors too, as they
  do in the toolbar.

- **Fixed: a wide gap between the recipients chip and the date** (#616,
  reported by yioannides). Since 1.47.0 a message's header kept room for a
  star and a paperclip even when it had neither, which left about 56 px of
  blank space before the date. That room is now kept only while another
  message in the conversation is starred or has files, so the marks of its
  cards still line up.

- **Fixed: Add to Calendar could close the app** (#611, by FLASH911). An
  invitation is handed to the calendar under a file name made from its title,
  cut to 60 characters. The cut was made in bytes, so a long title in Russian,
  Greek or any other non-Latin script could fall inside a character, and the
  app crashed. It is now cut in characters.

- **Fixed: Cut, Copy, Delete, Select All and Insert Emoji in the composer's
  right-click menu** (#611, by FLASH911) were in the system's language rather
  than the one chosen in Hylki. They now follow Hylki's.

- **Translations:** German (PRs #578, #628 and #636 by Samuel Edlmeier),
  2488 of 2498 strings translated. Spanish (PR #629 by Daniel Miguel), 2487.
  Portuguese (Portugal) and Portuguese (Brazil) (PR #633 by Paulo Fino), 2488
  each. Russian (PR #611 by FLASH911), 2435. French (PR #615 by frenchy82),
  2418.

- **Added: trackers come off links** (#599, by James Reilly). A link opened or
  copied from a message loses its tracking tags (`utm_source` and the like,
  `fbclid`, `gclid`, `mc_eid`), and Google, Facebook and YouTube redirects
  open at the address written inside them, with nothing looked up. Outlook
  Safe Links are left alone. **Settings → Privacy → Remove trackers from
  links** turns it off. The reader and the composer also turn DNS prefetching
  off explicitly.

- **Fixed: a forged message could send a one-click unsubscribe** (#596, by
  James Reilly). The request now goes only to an https address, as RFC 8058
  requires, and only when the mail provider's DKIM check covers the
  List-Unsubscribe header or the sender check finds nothing wrong. Otherwise
  the list's page opens in the browser.

- **Added: a warning before opening a program or a script** (#598, by James
  Reilly). An attachment such as a `.desktop`, `.sh`, `.AppImage`, `.jar` or
  `.exe` file, or one whose first bytes say it is a program whatever its name,
  asks before it opens.

- **Fixed: Bcc recipients' OpenPGP keys showed in encrypted mail** (#595, by
  James Reilly). Every copy of an encrypted message named the key of each
  recipient, so the To and Cc could tell whose keys were Bcc'd. A Bcc
  recipient's key is now in the message without its key ID.

- **Fixed: a signature from someone else's key showed green** (#595, by James
  Reilly). A good signature by a trusted key whose addresses do not include the
  message's From address now shows amber, **Signed by another address**, and
  the details name the address the key lacks. An address added to a key after
  it was trusted stays amber, **Signed, key not trusted**, until the key is
  trusted again.

- **Fixed: trusting a key did nothing with an imported key of your own** (#595).
  gpg ignored the signature of a secret key imported from another computer, so
  the key stayed untrusted after **Key trusted.** Your key now gets the trust a
  generated one has when you sign with it.

- **Added: a warning before encrypting to a key you have not trusted** (#595, by
  James Reilly). **Send** names the recipients whose keys nobody has vouched
  for and asks before the message goes. **Send Anyway** sends it and does not
  ask about that key again until the address gets a different one, or **Ask
  Again** takes the answer back under *Settings → OpenPGP*. When an address has
  several keys, the trusted one is used.

- **Fixed: the settings export carried OAuth client secrets** (#597, by James
  Reilly). An account's own OAuth client secret is now left out. Importing the
  file on the same computer keeps the secret already there; on another one, an
  account with its own OAuth client needs the secret typed in again.

- **Fixed: exports and local mail files were left readable by other users** (#600,
  by James Reilly). The log exports and the settings export are written owner-only,
  also over an existing file. The remote-content cache and the On This Computer
  folders are owner-only; older files in them are protected by their folder.

- **Fixed: opened attachments were never cleared under Flatpak** (#600, by James
  Reilly). The startup purge cleared `/tmp` while the Flatpak staged them in the
  runtime directory. A second launch no longer clears them while Hylki is running,
  in any package.

- **Added: Esc takes back a message waiting out its Undo Send delay** (#607, by
  Fabio Rotondo). Outside a text field or composer it does the same as Undo, for
  the most recent message when several wait. With none waiting it goes back to
  the list as before. The notice's close button still only hides the notice.

- **Changed: a new install starts on the Automatic list layout.** Beside the
  reader that is cards at the list's starting width. Below the list or with the
  reader off, it is single lines. An existing install keeps its layout.

- **Fixed: Cards turned into single lines with the reading pane below the list
  or off** (#475, reported by fhangel). The Layout setting now holds in every
  reading pane position; Automatic stays on single lines there, as the list has
  the window's width.

- **Changed: Focus Mode has its own page in Settings, and its own layout.** While
  it is on, Settings → Focus Mode alone decides the sidebar, the message list's
  layout, avatars, preview lines and subjects, and Reader View, in place of the
  settings on the other pages. Favorites, Filters and Tags sit above the accounts
  and can each be switched off there. The switches moved from Settings →
  Appearance. The list's two preview switches became one Preview lines choice,
  and hovering the rail no longer slides the sidebar out unless switched on there.

- **Changed: the message list can be dragged narrower**, down to 290 pixels from
  348. The selection bar's buttons draw tighter below 344 pixels so they all
  still fit.

- **Fixed: rows with avatars switched off held their text above the middle of
  the highlight.** It is now centered, in and out of Focus Mode.

- **Removed: the actions palettes on message rows and message cards.** The ⋯ on
  a card opens the same menu as a right click, and a row is acted on with its
  right-click menu, swipes and keyboard shortcuts. Rows no longer carry a ⋯, and
  are shorter where they kept room for it. Settings → Message List and Reading
  lose the palette switches and timeouts. Show Sender's Fonts and Colors moved
  from the palette to the card's menu.

- **Changed: a click on an account's avatar in the icon rail opens its Inbox**
  (#594, suggested by Alp Sahin). A long press or a double click now opens or
  closes its folders. The avatar is lit while a folder of that account is open
  and folded away. With Settings → Sidebar → Fold accounts with one click on, a
  click opens or closes the folders as before.

- **Fixed: a theme picked in Settings could have no effect** (#593, by Alp Sahin).
  A `~/.config/gtk-4.0/gtk.css` that sets GTK's named colors, as theme generators
  do, overrode it. A picked theme now wins. With no theme picked, that file still
  colors the app.

- **Fixed: text on the accent color could be hard to read** (#593, by Alp Sahin).
  New Message, a selected message and a selected contact used white whatever the
  accent, so a pale accent from a desktop's GTK colors left white on pale. They
  now use the accent's foreground color. GNOME's accents still get white. The
  dark palettes of Forest, Tidal and Earth now get their dark foreground on the
  accent, and Rose's its pale pink.

- **Fixed: sending from a Microsoft account could report that a message could
  not be loaded** (#538, by James Reilly). The message had gone out. Microsoft
  keeps a sent message in Drafts until it moves to Sent, and the app could list
  Drafts in that time, then ask for the message by an ID that no longer existed.
  Drafts is now updated from the cache after a send.

- **Fixed: `w` and `b` left a message card under the bar above it** (#587, by
  James Reilly). The card's top border and selection outline were cut off. The
  card now stops 14 px below the bar, as it does when focused for a reply.

- **Added: each folder keeps its own sort** (#574, suggested by Bohne13). The
  order chosen under **Sort by**, or by a column heading, now belongs to the
  folder, unified row, tag or smart folder it was chosen in, and a renamed
  folder keeps it. The order saved by an earlier version stays as the default
  for the folders with none of their own. **Use for All Folders**, under the
  orders, makes the open folder's order the default and drops the others.

- **Added: a double click opens or closes a folder's sub-folders and the
  Folders, Labels and Tags headings** (#583), as it does on a unified row or an
  account's header. A single click on a folder still opens it and leaves its
  sub-folders as they were. A heading now lights up under the pointer as the
  rows around it do.

- **Fixed: row titles broke letter by letter in New Event and New Task** (#564).
  The dialog was too narrow for a title beside a date and a time, in a long
  translation or a large font. It is now wider.

- **Fixed: a column's resize line stood on its heading's first letter** (#579).
  The handle now sits in the gap between two columns, and beside the words of
  Date and Due, which are set to the right of their columns.

- **Fixed: a long conversation could use all the memory** (#581, by Gonzalo
  Vasco López). A folded message card still loaded its message in the
  background, and one conversation of 83 quoted replies took the app past 14 GB.
  A folded card now loads its message when it opens. Find in Message looks
  through the cards that are open.

- **Added: AI agents** (#577, by Isak Samsten). An agent such as Claude
  Code or Codex can work with your mail through the Model Context Protocol while
  the app runs, started as `hylki --mcp`. It is off by default and set up in the
  new **Settings → MCP**. Nothing is shared until you share it: each
  account has its own switch, and its own switches for seeing lists, reading
  text, searching on the mail server, reading attachments (a PDF as its text),
  preparing messages, read state, stars, tags, moving and Trash, or **Full
  access** for all of them, with single folders kept back and Junk and Trash
  kept back until allowed. Contacts have two switches of their own. **Recent Activity** lists
  what agents did, and what they change is in **Undo**. A message an
  agent prepares opens for you to check and send. Three more switches, left
  out of Full access, let an agent see the conversation you have open, and
  read open drafts and suggest changes that you accept or reject. No setting allows sending,
  erasing mail for good, or reading encrypted mail, which stays out of reach
  even after you have opened it. See
  [AI agents](docs/DOCUMENTATION.md#ai-agents).

## 1.48.0-beta.7 — 2026-11-12

- **Added: Resize the list with the window** (#648). **Settings → Message
  List → Resize the list with the window**, off by default, keeps the list's
  share of the window instead of its width as the window resizes. Turned on,
  the list keeps the share it has at that moment; a drag sets a new one.

- **Added: Server saves its own copy of sent mail for each alias** (#647,
  requested by 3v1n0). An alias with its own SMTP server has the switch in
  its settings, off by default. On, mail sent as that alias gets no copy
  from Hylki, whatever the account's switch says. The account's sent copy
  rows stay available while an alias still needs Hylki's copy.

- **Fixed: the message list stayed narrow after the window grew** (#648,
  reported by MisterPerson42). A window too small for the list's width
  narrowed the list, and that narrower width was kept, so the list had to be
  dragged wide again after maximizing. The list now goes back to the width it
  was dragged to, and with the reader below the list, to its height.

- **Fixed: the single-key shortcuts did nothing in Drafts** (#392, reported
  by 3v1n0). Selecting a draft opened it in the reading pane and put the
  keyboard in the editor, so the next key was typed into the draft, and the
  action keys found no message to act on. A draft selected from the list now
  leaves the keyboard on the list, and the keys act on it; o, Enter or a
  click moves into the editor. A draft deleted or moved while its editor is
  open closes the editor without saving it back.

- **Fixed: Gmail's x dropped the conversation picked with the pointer**
  (#392, reported by 3v1n0). With a conversation opened by a click, j to
  another and x, only the second ended up selected. Both are now.

- **Fixed: a search from one account's folder looked in every account**
  (#649, reported by rsx-xp). From an account's folder the scope picker now
  offers **This Account** and **This Account (Except Trash & Junk)**, the
  default, and both look only in that account, on disk and on the server.
  From a unified view the scopes are unchanged, and **Everywhere** covers
  every account.

- **Fixed: Enter and a paste left the new line below the composer's edge**
  (#645). WebKit scrolls to the caret only after its own typing, not after
  the editing commands the composer's Enter and paste handlers run, so the
  caret could end up out of sight. The composer now scrolls to it.

- **Fixed: Shift+click could not extend a selection of a message's text**
  (#643). The click picked a range of cards and cleared the selection
  WebKit had just extended. When the body holds a selection, a Shift+click
  is now left to the text.

- **Fixed: the app could crash as a message opened on Wayland** (#650). The
  sender's initials circle was drawn through the GPU renderer of the first
  window, which can be a hidden one, as after opening the window from the
  tray; a hidden window has no surface to draw to, and the app aborted. The
  circle is now drawn without the GPU.

- **Fixed: the hint shown when no spelling dictionaries are installed was
  missing** (#650). The line in **Settings → Composing** was dropped
  because of the markup in its text.

- **Translations:** German updated (PR #636 by Samuel Edlmeier), with 2488
  of 2498 strings translated.

## 1.48.0-beta.6 — 2026-11-11

- **Added: Ask before switching to plain text can be turned off.**
  **Settings → Composing → Ask before switching to plain text**, on by
  default, is the question asked when a message holding formatting,
  pictures or links is switched from rich text to plain text. Off, the
  message switches at once.

- **Fixed: a message being written in a narrow window ran past the
  reader's edge** (#624). The reply or new message written in the reader's
  place was not counted in 1.48.0-beta.5's narrower minimum width, so its
  header ran past a reader of about 400 pixels. The window now keeps about
  810 pixels with the reader beside the list, and about 520 with it below.

- **Fixed: a message opened while mail was being archived or marked read
  waited for all of it** (#296). Each account's server connection takes one
  request at a time, and a message's text was kept behind every move and
  read or star change queued before it; on a slow server a run of them held
  the reader on its spinner for a minute or more. The text is now fetched
  first, unless one of those changes moves that very message. Each change
  also no longer selects its folder again when it is already open, which
  cost 2 to 3 seconds apiece on a large Gmail inbox. Undoing a delete of
  many messages finds them again 50 at a time instead of one by one, which
  took nine minutes for 425 messages on Gmail. A message moved or deleted
  on another device says so in the reader at once, instead of being asked
  for six times over 20 seconds and ending in an error.

- **Fixed: large Gmail accounts were slow in other ways too** (#296). The
  unread count of a folder is now asked of the server as a number where it
  can give one (ESEARCH), instead of as the list of every unread message:
  for a Gmail All Mail with 234,000 unread messages that list was about
  1.5 MB, fetched again on every change. A page of conversations finds its
  members in other folders with one pass over the cache instead of one per
  conversation, which took a page of 205 conversations from about 9 seconds
  to under a tenth of a second on an 87,000-message cache. A message opened
  while the account is still connecting is fetched first on the new
  connection, rather than after a second connect. How the server's folders
  nest is read once per run instead of at every reconnect, and its
  capabilities once per connection instead of before every move. Read and
  star changes to one message that queue up while the server is busy are
  sent as the last one only.

- **Fixed: a message was marked read before it had loaded** (#638). A
  message opened while its text was still being fetched was marked read at
  once, or two seconds later with **Settings → Reading → Mark as read** set
  to **After two seconds**, whether or not the text had come. It is now marked once
  the text shows, and the two seconds count from then. In a conversation, a
  message still saying Loading… is no longer marked as it scrolls past, and
  the count for each message starts once its text is drawn.

- **Fixed: Open at startup and the window size were forgotten after a
  logout** (#642). The window size was saved only when the window closed,
  so a logout, a restart or an update, or a resize after closing to the
  background, lost it; it is now saved a second after it changes. The view
  set under **Settings → Sidebar → Open at startup** waited five seconds
  from launch for its account, and a slow start (a login, the first start
  after an update) ran that out and opened All Inboxes, which then replaced
  the remembered view. The wait now starts once the account is listed, and a
  stand-in view is never remembered. Settings files are written beside the
  old one and then put in its place, so a write cut short by a logout no
  longer leaves an empty file that resets every remembered setting.

- **Fixed: mail sent as an alias with its own SMTP server was kept
  nowhere** (#640). With **Server saves its own copy of sent mail** on, Hylki
  saved no copy of anything it sent, but the server only sees mail that
  leaves through the account's SMTP. Mail sent as an alias through the
  alias's own server now gets Hylki's copy in Sent, or beside the message it
  answers, as the account's settings say.

- **Fixed: Ctrl+P in an attachment's preview printed the message** (#632).
  With a PDF or a picture open in Hylki's full-window preview, Ctrl+P now
  prints that file, as does a new printer button beside Open and Download. A
  PDF goes to the printer as it is; a picture is centred on one page inside
  15 mm margins, shrunk to fit and never enlarged past its size on screen.
  The same applies in a message's own window.

- **Fixed: cells pasted from a spreadsheet lost their look** (#623). The
  table took the editor's font and line height, since LibreOffice Calc keeps
  part of a table's look in a stylesheet the paste dropped. The font,
  colors, borders and column widths the spreadsheet set are now written onto
  the table, so they go out with the message too. Ctrl+V pastes the cells as
  a table even with **Paste as plain text** on, the default, where it gave
  tab-separated text; a single cell still arrives as its value, and
  Ctrl+Shift+V or **Paste as Plain Text** gives the text. In a dark composer
  the table shows on the white it was made on, a double line is drawn as
  two, and the typing goes on below the table. The faint lines shown while
  the caret is in a table now mark only the cells with no borders of their
  own.

- **Fixed: indented text lost its indent in the composer** (#635). Text
  pasted without formatting, and a plain-text draft opened again, lost the
  spaces at the start of each line and had other runs of spaces cut to one,
  so an indented list was sent flat. Indents, runs of spaces and tabs (as
  spaces to the next stop of eight) now stay as they were, on screen and in
  what is sent. Plain text pasted into rich text no longer becomes a
  paragraph a line, which put an empty line under every line of the text
  part, and of the message when switched to plain text.

- **Fixed: a plain-text draft opened again in rich text** (#634). A message
  written in plain text came back in the composer's default format when its
  draft was opened, when Undo Send was pressed, when it was edited in the
  Outbox, and when it was used as a template or with Edit as New. A message
  with no HTML part now opens in plain text, whatever the default.

- **Fixed: saving a draft could leave a second copy in Drafts** (#634). An
  automatic save that began just before Save, Send or Discard reached the
  server after the composer had closed, with no draft to replace. The copy
  it made stayed beside the saved one, or the clean-up that followed
  removed the saved one instead. A closing composer now saves nothing more
  on its own.

- **Translations:** Portuguese (Portugal) and Portuguese (Brazil) updated
  (PR #633 by Paulo Fino), each with 2488 of 2491 strings translated.

## 1.48.0-beta.5 — 2026-11-10

- **Added: attachments preview in the GNOME file previewer** (#625). Where
  Sushi is installed, Space on a file in the attachment drawer, or Preview
  in the right-click menu of a file in the drawer, the attachment gallery or
  the composer, shows it in Sushi over Hylki's window, as Space does in GNOME
  Files. The arrow keys there step through the drawer's files. Pictures and
  PDFs keep Hylki's own preview, and Enter opens a file as a double click
  does. The Flatpak gains `--talk-name=org.gnome.NautilusPreviewer` for it.

- **Added: Contacts and Attachments in the launcher's menu** (by
  ChrisLauinger77, #626). Right-clicking Hylki's icon in the dock or app grid
  now offers **Contacts** and **Attachments** beside **New Message**, opening
  the window on that view. From a terminal, `hylki --contacts` and
  `hylki --attachments` do the same, and hand over to the window already
  open.

- **Changed: the window goes narrower** (#624). The window's minimum width
  was 904 pixels whatever the layout, which kept it from tiling to half of a
  laptop screen. It now follows what is on show: 480 pixels with the reader
  below the list, about 770 with the reader beside the list, and about 780
  with the reader off and the toolbar in the list's header. The Attachments
  page no longer holds the window wide while the mail is showing.

- **Fixed: a narrow reader was drawn past the window's edge when a message
  had attachments** (#624). The attachment drawer's header needs about 560
  pixels with its thumbnail size slider, and a narrower reader lost its ⋯,
  the window's close button and the right side of the message. The slider
  now folds away while the reader is too narrow for it.

- **Fixed: a name with a part in parentheses got a bracket for an initial**
  (#627). libadwaita takes the first character of the first and last word,
  so "Foo Bar (Baz)" showed "F(" and ".Foo" showed ".". Initials now skip
  anything in parentheses and the punctuation a word starts with, as
  libadwaita merge request 1848 proposes, so those read "FB" and "F". This
  covers the message list, the reader's cards, the account circles, the
  contacts window, the contact picker and the drag card. A name that is
  nothing but a parenthesis keeps its letters.

- **Fixed: cells copied from a spreadsheet pasted as a picture** (#623).
  LibreOffice Calc, like Word and other office programs, puts a picture of
  the selection on the clipboard beside the cells, and the composer always
  took the picture. When the clipboard's HTML holds text, the paste now uses
  it, so the cells arrive as a table, or as tab-separated text when pasting
  as plain text. A copied picture still pastes as a picture.
  While the caret is in a table, faint lines mark its cells, so a table
  with no borders of its own can be filled in. The lines are not part of the
  message and go when the caret leaves the table.

- **Fixed: a message attached to another opened the Send file dialog**
  (#622). An attached message the sender gave no file name was listed as
  `attachment-1`, a blank file, and opening it handed it to the desktop,
  which passed it back to Hylki as a file to attach. Attached messages are
  now listed under their subject with `.eml` and open in a message window of
  their own. A file with no suffix that starts with mail headers, as one
  saved from an older version does, is read as a message too.

- **Fixed: a Microsoft account could still stop checking for mail after a
  suspend** (#618, reported by jorgegarciaavila). 1.48.0-beta.4 kept
  connections open for the next request, and the HTTP library drops the read
  deadline from a kept one, so a connection that died during a suspend could
  still hold the account. Each request now opens its own connection.

- **Translations:** German (PR #628 by Samuel Edlmeier) and Spanish (PR #629
  by Daniel Miguel) updated, each with 2487 of 2488 strings translated.

## 1.48.0-beta.4 — 2026-11-09

- **Added: Insert Template in the composer** (#610, by FLASH911). A button in
  the formatting row puts a saved template's text into the message being
  written, at the cursor, so a reply can use a standard answer and keep its
  recipients, subject and quote. The template's own signature is left out.
  The button shows only when an account has a Templates folder.

- **Added: several names on one send-as address** (#610, by FLASH911). A
  shared mailbox can send as, say, a manager and a director: aliases may now
  repeat an address, or the account's own, under another name. Such an
  address goes through the account's own SMTP server, since an alias's server
  is chosen by address. A draft reopens on the name it was saved with.

- **Added: a signature can name the sender** (#610, by FLASH911). The
  signature editor's **Sender name** replaces the account's name in From
  while that signature is in the message. It applies to the account's own
  address; aliases keep their names.

- **Fixed: mail a filter sends to Trash or Junk still raised a new mail
  notification** (#621, by Fabio Rotondo). A filter that moves a new message
  into Trash or Junk now gives no notification and no sound for it, as the
  tray icon already showed no new mail. Mail filed into any other folder is
  still announced.

- **Fixed: a Microsoft account could stop checking for mail after a
  suspend** (#618, reported by jorgegarciaavila). Requests to Microsoft Graph
  and to Microsoft's sign-in had no read deadline, so a download whose
  connection died while the computer slept waited for it forever, and every
  later check and Refresh queued behind it until the account was switched off
  and on. A request now fails after a minute without an answer (half a minute
  for a sign-in renewal), and the next check connects again.

- **Fixed: choosing a CSV file from the merge field button stopped the window
  responding** (#617, reported by samuel-edlmeier). The field list tried to
  open again by itself once the file was chosen. GNOME refuses a popup that
  no click in the window asked for, and the window was left waiting on a list
  that was never shown, ignoring every click and key until Hylki was
  restarted. The file is now only remembered, and its columns are in the list
  the next time the button is clicked.

- **Fixed: the warning before deleting a conversation was always in
  English** (#620, reported by samuel-edlmeier). Its text was missing from
  `po/hylki.pot`, as were the dialog shown when the desktop portal cannot open
  an attachment and the two Microsoft sign-in errors. All four can now be
  translated. The warning also names Settings rather than Preferences, the
  name the window has.

- **Changed: Save as Template says where the template went.** The composer
  stays open after the save, so nothing showed that it had worked. A
  notification now names the Templates folder and the account once the server
  has the copy.

- **Changed: the status bar is always blue.** It took the desktop accent
  color, so a pink or green accent turned it pink or green. It is now
  `#3383e0` whatever the accent, and still turns amber for an error or while
  offline.

- **Fixed: the high-importance mark in the reader was a fixed red** (#619,
  reported by yioannides). The mark beside a message's date was always
  `#e01b24`, in light and dark alike, while the message list draws it in the
  theme's error color. The reader now uses the same color as the list. The
  sender check, the OpenPGP chip and a returned read receipt in a message's
  header now take the theme's error, warning and success colors too, as they
  do in the toolbar.

- **Fixed: a wide gap between the recipients chip and the date** (#616,
  reported by yioannides). Since 1.47.0 a message's header kept room for a
  star and a paperclip even when it had neither, which left about 56 px of
  blank space before the date. That room is now kept only while another
  message in the conversation is starred or has files, so the marks of its
  cards still line up.

- **Translations:** French updated (PR #615 by frenchy82), with 2419 of 2474
  strings translated.

## 1.48.0-beta.3 — 2026-11-08

- **Added: the mail cache can be encrypted on disk** (by hanthor, #601).
  **Settings → Privacy → Encrypt stored mail**, off by default, makes
  `cache.db`, which holds every message and attachment kept on the computer,
  a SQLCipher database under a random key kept in the keyring. The cache is
  converted at the next start, in a window that shows its progress, and left
  as it was if that fails or is quit. A keyring that is locked, or a key that
  is missing or wrong, never opens the cache unencrypted: Hylki asks to try
  again, quit, or reset the cache, and shows a window while the keyring is
  slow to answer. Versions before this one cannot open an encrypted cache, so
  turning it on asks first and says to turn it off before going back to one.

- **Added: trackers come off links** (#599, by James Reilly). A link opened or
  copied from a message loses its tracking tags (`utm_source` and the like,
  `fbclid`, `gclid`, `mc_eid`), and Google, Facebook and YouTube redirects
  open at the address written inside them, with nothing looked up. Outlook
  Safe Links are left alone. **Settings → Privacy → Remove trackers from
  links** turns it off. The reader and the composer also turn DNS prefetching
  off explicitly.

- **Added: a warning before opening a program or a script** (#598, by James
  Reilly). An attachment such as a `.desktop`, `.sh`, `.AppImage`, `.jar` or
  `.exe` file, or one whose first bytes say it is a program whatever its name,
  asks before it opens.

- **Added: a warning before encrypting to a key you have not trusted** (#595, by
  James Reilly). **Send** names the recipients whose keys nobody has vouched
  for and asks before the message goes. **Send Anyway** sends it and does not
  ask about that key again until the address gets a different one, or **Ask
  Again** takes the answer back under *Settings → OpenPGP*. When an address has
  several keys, the trusted one is used.

- **Added: Esc takes back a message waiting out its Undo Send delay** (#607, by
  Fabio Rotondo). Outside a text field or composer it does the same as Undo, for
  the most recent message when several wait. With none waiting it goes back to
  the list as before. The notice's close button still only hides the notice.

- **Fixed: plain-text mail stopped a third of the way across the reader**
  (#606). Thunderbird, Apple Mail and Evolution send plain text as
  `format=flowed` (RFC 3676): lines broken at about 72 characters, with a
  space before each break so the reader can join them again. Hylki showed the
  breaks as they arrived. The lines of a paragraph are now joined and wrap to
  the pane, quoted paragraphs included; lines the sender ended without the
  space stay as written. Plain-text messages already read are rendered again
  the next time they are opened.

- **Fixed: the remote picture cache could delete other programs' files**
  (#614). Outside Flatpak the cache was kept in `~/.cache/remote` rather than
  `~/.cache/hylki/remote`, and its weekly trim removed every file in that
  folder. It now lives in `~/.cache/hylki/remote`, and a trim touches only the
  files the cache wrote. Hylki's own entries are cleared out of the old
  folder, which goes only if nothing else is left in it.

- **Changed: one message fades into the next in the reading pane.** Since
  #570 the pane cut from one message to the next; the old message now fades
  out over the new one in 80 ms.

- **Fixed: sent and deleted drafts stayed in Drafts with Aster Mail** (#604,
  reported by czinehuba). Aster Bridge refuses to move a draft to Trash once
  its server no longer has the draft. A draft it will not move is now marked
  deleted and erased in place, and a refusal that names a reason other than
  TRYCREATE no longer makes the app create the folder and try again.

- **Fixed: Add to Calendar could close the app** (#611, by FLASH911). An
  invitation is handed to the calendar under a file name made from its title,
  cut to 60 characters. The cut was made in bytes, so a long title in Russian,
  Greek or any other non-Latin script could fall inside a character, and the
  app crashed. It is now cut in characters.

- **Fixed: Cut, Copy, Delete, Select All and Insert Emoji in the composer's
  right-click menu** (#611, by FLASH911) were in the system's language rather
  than the one chosen in Hylki. They now follow Hylki's.

- **Fixed: a forged message could send a one-click unsubscribe** (#596, by
  James Reilly). The request now goes only to an https address, as RFC 8058
  requires, and only when the mail provider's DKIM check covers the
  List-Unsubscribe header or the sender check finds nothing wrong. Otherwise
  the list's page opens in the browser.

- **Fixed: Bcc recipients' OpenPGP keys showed in encrypted mail** (#595, by
  James Reilly). Every copy of an encrypted message named the key of each
  recipient, so the To and Cc could tell whose keys were Bcc'd. A Bcc
  recipient's key is now in the message without its key ID.

- **Fixed: a signature from someone else's key showed green** (#595, by James
  Reilly). A good signature by a trusted key whose addresses do not include the
  message's From address now shows amber, **Signed by another address**, and
  the details name the address the key lacks. An address added to a key after
  it was trusted stays amber, **Signed, key not trusted**, until the key is
  trusted again.

- **Fixed: trusting a key did nothing with an imported key of your own** (#595).
  gpg ignored the signature of a secret key imported from another computer, so
  the key stayed untrusted after **Key trusted.** Your key now gets the trust a
  generated one has when you sign with it.

- **Fixed: the settings export carried OAuth client secrets** (#597, by James
  Reilly). An account's own OAuth client secret is now left out. Importing the
  file on the same computer keeps the secret already there; on another one, an
  account with its own OAuth client needs the secret typed in again.

- **Fixed: exports and local mail files were left readable by other users** (#600,
  by James Reilly). The log exports and the settings export are written owner-only,
  also over an existing file. The remote-content cache and the On This Computer
  folders are owner-only; older files in them are protected by their folder.

- **Fixed: opened attachments were never cleared under Flatpak** (#600, by James
  Reilly). The startup purge cleared `/tmp` while the Flatpak staged them in the
  runtime directory. A second launch no longer clears them while Hylki is running,
  in any package.

- **Changed: a new install starts on the Automatic list layout.** Beside the
  reader that is cards at the list's starting width. Below the list or with the
  reader off, it is single lines. An existing install keeps its layout.

- **Fixed: Cards turned into single lines with the reading pane below the list
  or off** (#475, reported by fhangel). The Layout setting now holds in every
  reading pane position; Automatic stays on single lines there, as the list has
  the window's width.

- **Changed: Focus Mode has its own page in Settings, and its own layout.** While
  it is on, Settings → Focus Mode alone decides the sidebar, the message list's
  layout, avatars, preview lines and subjects, and Reader View, in place of the
  settings on the other pages. Favorites, Filters and Tags sit above the accounts
  and can each be switched off there. The switches moved from Settings →
  Appearance. The list's two preview switches became one Preview lines choice,
  and hovering the rail no longer slides the sidebar out unless switched on there.

- **Changed: the message list can be dragged narrower**, down to 290 pixels from
  348. The selection bar's buttons draw tighter below 344 pixels so they all
  still fit.

- **Fixed: rows with avatars switched off held their text above the middle of
  the highlight.** It is now centered, in and out of Focus Mode.

- **Removed: the actions palettes on message rows and message cards.** The ⋯ on
  a card opens the same menu as a right click, and a row is acted on with its
  right-click menu, swipes and keyboard shortcuts. Rows no longer carry a ⋯, and
  are shorter where they kept room for it. Settings → Message List and Reading
  lose the palette switches and timeouts. Show Sender's Fonts and Colors moved
  from the palette to the card's menu.

- **Changed: a click on an account's avatar in the icon rail opens its Inbox**
  (#594, suggested by Alp Sahin). A long press or a double click now opens or
  closes its folders. The avatar is lit while a folder of that account is open
  and folded away. With Settings → Sidebar → Fold accounts with one click on, a
  click opens or closes the folders as before.

- **Fixed: a theme picked in Settings could have no effect** (#593, by Alp Sahin).
  A `~/.config/gtk-4.0/gtk.css` that sets GTK's named colors, as theme generators
  do, overrode it. A picked theme now wins. With no theme picked, that file still
  colors the app.

- **Fixed: text on the accent color could be hard to read** (#593, by Alp Sahin).
  New Message, a selected message and a selected contact used white whatever the
  accent, so a pale accent from a desktop's GTK colors left white on pale. They
  now use the accent's foreground color. GNOME's accents still get white. The
  dark palettes of Forest, Tidal and Earth now get their dark foreground on the
  accent, and Rose's its pale pink.

- **Translations:** Russian completed (PR #611 by FLASH911), with 2440 of 2450
  strings translated.

## 1.48.0-beta.2 — 2026-11-05

Carries the fix from 1.47.1 (#582), which has its own section below.

- **Added: each folder keeps its own sort** (#574, suggested by Bohne13). The
  order chosen under **Sort by**, or by a column heading, now belongs to the
  folder, unified row, tag or smart folder it was chosen in, and a renamed
  folder keeps it. The order saved by an earlier version stays as the default
  for the folders with none of their own. **Use for All Folders**, under the
  orders, makes the open folder's order the default and drops the others.

- **Added: a double click opens or closes a folder's sub-folders and the
  Folders, Labels and Tags headings** (#583), as it does on a unified row or an
  account's header. A single click on a folder still opens it and leaves its
  sub-folders as they were. A heading now lights up under the pointer as the
  rows around it do.

- **Fixed: sending from a Microsoft account could report that a message could
  not be loaded** (#538, by James Reilly). The message had gone out. Microsoft
  keeps a sent message in Drafts until it moves to Sent, and the app could list
  Drafts in that time, then ask for the message by an ID that no longer existed.
  Drafts is now updated from the cache after a send.

- **Fixed: `w` and `b` left a message card under the bar above it** (#587, by
  James Reilly). The card's top border and selection outline were cut off. The
  card now stops 14 px below the bar, as it does when focused for a reply.

- **Fixed: row titles broke letter by letter in New Event and New Task** (#564).
  The dialog was too narrow for a title beside a date and a time, in a long
  translation or a large font. It is now wider.

- **Fixed: a column's resize line stood on its heading's first letter** (#579).
  The handle now sits in the gap between two columns, and beside the words of
  Date and Due, which are set to the right of their columns.

- **Translations:** German updated (PR #578 by Samuel Edlmeier), with 2375 of
  2458 strings translated.

## 1.47.1 — 2026-11-05

A patch for #582: a PDF with a password no longer freezes the app.

- **Fixed: a PDF with a password froze the app** (#582). Opening one, or any
  other PDF that cannot be read, kept the app busy until it was killed. The
  preview now says **No preview available**, and **Open** hands the file to
  another app.

## 1.48.0-beta.1 — 2026-11-04

- **Fixed: a long conversation could use all the memory** (#581, by Gonzalo
  Vasco López). A folded message card still loaded its message in the
  background, and one conversation of 83 quoted replies took the app past 14 GB.
  A folded card now loads its message when it opens. Find in Message looks
  through the cards that are open.

- **Added: AI agents** (#577, by Isak Samsten). An agent such as Claude
  Code or Codex can work with your mail through the Model Context Protocol while
  the app runs, started as `hylki --mcp`. It is off by default and set up in the
  new **Settings → MCP**. Nothing is shared until you share it: each
  account has its own switch, and its own switches for seeing lists, reading
  text, searching on the mail server, reading attachments (a PDF as its text),
  preparing messages, read state, stars, tags, moving and Trash, or **Full
  access** for all of them, with single folders kept back and Junk and Trash
  kept back until allowed. Contacts have two switches of their own. **Recent Activity** lists
  what agents did, and what they change is in **Undo**. A message an
  agent prepares opens for you to check and send. Three more switches, left
  out of Full access, let an agent see the conversation you have open, and
  read open drafts and suggest changes that you accept or reject. No setting allows sending,
  erasing mail for good, or reading encrypted mail, which stays out of reach
  even after you have opened it. See
  [AI agents](docs/DOCUMENTATION.md#ai-agents).

## 1.47.0 — 2026-11-04

Everything from 1.47.0-beta.1 to 1.47.0-beta.5: folders kept on this computer,
grammar and style checking in the composer, mail merge, events and tasks from
mail, a reading pane below the list or off, a message's importance, contact
photos in the reader, New Folder in a folder's menu, and a reminder for a
forgotten attachment. German is complete.

- **Added: a reminder for a forgotten attachment** (#575, by Fabio
  Rotondo). **Send** now asks first when what you wrote mentions an
  attachment, as in "please find it attached" or "in allegato", and nothing
  is attached: **Send Anyway** sends it, **Cancel** goes back to the
  message. The quoted original of a reply or forward and the signature are
  not looked at, and a cloud link or a picture in the text counts as an
  attachment. The words are set in
  **Settings → Composing → Attachment Reminder**; a word counts when it
  starts with one of them, so "attach" covers "attached" and "attachment".
  The default list covers the languages Hylki is translated into, the
  button beside it puts it back, and an empty list never asks.

- **Added: the list's sort is kept** (#574, suggested by Bohne13). The
  order chosen under **Sort by**, or by a column heading, including a
  heading clicked a second time to reverse it, is now the order the list
  opens with at the next launch, instead of newest first.

- **Fixed: the window could open blank while the keyring was locked**
  (#573, by Fabio Rotondo). An account's password was read before the
  account and its cached folders were shown, so a keyring that did not
  answer, locked and waiting to be unlocked, left the sidebar empty. The
  account and its folders now show first. When the keyring gives an error,
  or has not answered after 10 seconds, a dialog names the accounts it
  concerns. It closes by itself once a waiting keyring answers, and after an
  error **Retry** reads the keyring again. This covers IMAP, POP3 and JMAP
  accounts; an OAuth account, which signs in with a token, no longer reads
  the keyring at start.

- **Added: a mail merge's progress, and a sending rate** (#447, suggested
  by samuel-edlmeier). While a merge sends, its toast counts the messages
  sent so far, "Sent 57 of 200 messages", and **Stop** sends no more of
  them. **Limit sending rate** in the Mail Merge dialog sends at most a set
  number of messages a minute or an hour, for a provider that limits how
  fast mail may go out, and says how long the merge will take. The rate is
  remembered. Quitting during a merge keeps the messages not yet sent in
  the Outbox, each scheduled at the rate, so the next launch carries on.
  The messages now go to the account one at a time, so the account's other
  work is no longer held up behind the whole merge. A message the server
  refuses, for a mistyped address or a sending limit, now waits in the
  Outbox with the reason instead of opening in a composer, which for a large
  merge could mean a window for each; the last toast offers **Show Outbox**
  when some did not go. A refused message in the Outbox no longer stops the
  ones queued after it from being sent.

- **Fixed: an IMAP folder showed an old count at every start** (#571, by
  Valentin Morice). The sidebar starts from the folder counts saved in the
  cache, and since #370 those were only saved by a full folder listing, so a
  launch could show counts from long ago until the first sweep corrected
  them: a Drafts chip of 1 with no draft left, for example. Each count read
  from the server is now saved as it is read.

- **Fixed: opening a message changed the reading pane in steps** (#570, by
  Valentin Morice). The new subject showed over the previous message's body,
  the attachment drawer left and came back, and a page could show at the top
  and then jump to where it opens. The previous message now stays on screen
  until the new one is ready, and the new one shows in one frame. A message
  still downloading after 0.3 s shows its spinner. A conversation whose
  bodies are all cached opens without a 120 ms wait, and a message opened
  behind the spinner is loaded once instead of twice.

- **Fixed: remote pictures in a message could not be saved** (#569,
  reported by samuel-edlmeier). Right-clicking a picture loaded from the web
  now offers **Save Image As…**, **Copy Image** and **Copy Image Address**,
  as a picture carried in the mail does. The picture is taken from the
  remote-content cache, so nothing is fetched again from the sender. Since
  1.46.0-beta.5 such a picture had no entries at all, and before that only
  Copy Image Address.

- **Fixed: a test failing on Sundays from 17:00** (#567, reported by
  clementpoiret), which stopped package builds that run the tests, such as
  the Nix flake. The snooze presets test read the clock and expected three
  presets, where Sunday evening has two; it now checks every hour of a fixed
  week.

- **Fixed: grammar checks with a LanguageTool server failing with error
  500** (#566, reported by warpedwood) when more than one spelling language
  was on and a paragraph was too short to tell its language. The server
  was asked to detect it from a list that held variants such as "en-US",
  which it refuses; the languages and their variants now go separately.

- **Added: showing only contact groups.** **Show only** in the Contacts
  sort and filter menu has **Groups**, which lists every address book's
  groups and nobody else, and a search for "group" or "groups" lists every
  group as well as anyone whose details hold the word. **All Address
  Books** listed no groups before, so they were reached book by book.

- **Fixed: a darker edge at the corners of the menu beside Send** while it
  was open or under the pointer, with libadwaita 1.9.

- **Fixed: a draft could take seconds to open, with nothing on screen to
  say so.** Opening a draft fetched its bytes from the server first, which
  waited behind whatever the account was doing. The drafts and templates of
  a folder are now fetched in the background when it is listed, the newest
  50 first, and open from that copy at once. One not fetched yet shows
  Loading… in the reading pane, and goes ahead of the background fetches.

- **Fixed: a draft stayed highlighted after its editor closed.** A draft
  opened from the Drafts list and then saved, sent or cancelled left its row
  selected over a reading pane that said no draft was selected, and a click
  on the row did not open it again. The row is now let go when the editor
  closes.

- **Added: mail merge** (#447, requested by samuel-edlmeier). **Mail
  Merge…** in the menu beside **Send** sends the message once per row of a
  CSV file, or once per member of a contact group. A field written as
  `{{Field}}` in To, Cc, Bcc, Reply-To, the subject or the text takes the
  row's value, matched to the file's first row by letters and digits in any
  case, so `{{E-mail}}` finds "Email". To left empty
  goes to the column that holds addresses. The dialog lists the fields,
  steps through a preview of each message, and lists each field the file or
  group does not have with where it is written, keeping Send off until it
  is taken out or **Leave these fields empty** is on; rows without a valid
  address are left out and counted. The
  file may be comma, semicolon or tab separated, in UTF-8, UTF-16 or
  Windows-1252. The messages go one after another with no Undo Send; one
  that fails waits in the Outbox. An encrypted message cannot be merged.
  A braces button at the end of the To and Subject rows and in the body's
  toolbar, or Ctrl+Shift+M, lists the fields at the cursor to put in with a
  click, only those holding addresses for To, where a field is a pill marked
  with the braces and no address suggestions open. Drafts and templates
  keep fields in To, Cc and Bcc, under a stand-in address that reaches no
  one, and Send without the merge points to it:
  the last CSV file's columns and a contact group's, with **Choose a CSV
  File…** to pick another, which the dialog then starts from.

- **Added: events and tasks from mail** (#564, requested by
  samuel-edlmeier). **Create Event…** and **Create Task…** in a message's
  right-click menu, in the list and the reader, open a dialog with the
  subject as the title and the sender, date and text as the notes. An event
  has a start and an end, or whole days, and up to two alarms from the
  start to a week before; a task has an optional due date.
  It is written to the calendar or task list picked from Evolution Data
  Server (GNOME Online Accounts, Evolution, GNOME Calendar), read-only
  calendars left out and the last one used chosen first. Without Evolution
  Data Server it is handed to the calendar application as an `.ics` file.

- **Added: contact photos in the reader** (#560, requested by
  samuel-edlmeier). A message's header in the reader shows the sender's
  contact photo where it showed their initials, as the message list does,
  so it is there with the list's avatars turned off. The Gravatar and
  sender-logo switches in **Settings → Privacy** apply to it as they do to
  the list.

- **Added: setting and showing a message's importance** (#563, requested by
  samuel-edlmeier). The menu beside **Send** has **Importance**: **High**,
  **Normal** or **Low**. High and low send `X-Priority` and `Importance`
  headers, and stay with a draft or a message in the Outbox. Mail marked high or low shows
  a red mark or a grey arrow beside the paperclip and the star in the card
  layout of the list, and in its header in the reader; until now only the
  Importance column of a single-line list showed it. The reader's header
  shows the star, paperclip and importance marks on a lone message too when
  **Settings → Reading → Single messages as cards** is off.

- **Added: On This Computer, folders kept on this computer** (#552).
  **Settings → Accounts → On This Computer → Add** adds an account with no
  server, as Evolution has, for an archive of mail moved or copied in from
  any other account with **Move To**, **Copy To** or by dragging it onto one
  of its folders. It starts with a Trash, and its Inbox is shown only while
  it holds mail. Folders are made,
  renamed and deleted as on any account. Nothing is sent from it: a reply to
  mail filed there is sent from the account the mail was addressed to. Every
  message is rendered into the cache in the background, so search covers
  all of it, and it stays out of All Inboxes until switched on. Its Junk and
  Trash can be emptied automatically, counting from when mail was moved in.
  The mail is a Maildir++ tree in `~/.local/share/hylki/local-mail/`, the
  layout Dovecot uses, with tags in `dovecot-keywords`.

- **Added: Copy To** (#552). A message's right-click menu, in the list and
  in the reader, has **Copy To…**, which stores the message again in a folder
  of the same account or of another one and leaves the original.

- **Added: copying an account's mail to On This Computer** (#552).
  **Settings → Accounts → the account → Syncing → Copy mail to On This
  Computer** downloads the account's mail in the background and copies every
  message into a folder named after the account, leaving out Trash, Junk and
  Drafts. Mail deleted or moved on the server stays in the copy, and a
  message is copied once, wherever it moves. While it copies, the refresh
  button turns and the status bar says how many messages are left.

- **Added: importing mail into On This Computer** (#552). **Import** in its
  settings takes a Maildir tree, such as Evolution's own local folders or
  Dovecot's, or mbox files, such as Thunderbird's, with their read, starred
  and replied state. Mail its folder already holds is not imported again.

- **Added: grammar and style checking in the composer** (#452, requested by
  warpedwood). **Settings → Composing → Check grammar and style** checks what
  is written about a second after typing stops, and marks what it finds: a
  mistake with a wavy blue line, a matter of style with a dotted one.
  Right-clicking a mark puts the problem, its suggestions and **Ignore** at
  the top of the menu, and a suggestion goes in as one edit. **Checker** is
  Harper (English, a 14 MB download) or LanguageTool (over 30 languages, a
  305 MB download with its Java runtime), each fetched with one
  **Download** button, checked against a pinned SHA-256 and run on this
  computer, or a LanguageTool server: one of your own, LanguageTool's free
  service or a Premium account. Neither checker ships with the app.
  LanguageTool starts when a composer opens and stops after 15 idle minutes.
  The quote and the signature are not checked. Each paragraph is checked in
  its own language, recognised offline from among the spelling languages,
  and misspelled words are left to the spell checker. Rich text and plain
  text are checked, Markdown and HTML are not. The settings are in
  `grammar.toml`, the Premium key in the keyring.

- **Added: the reading pane can sit below the list, or be switched off**
  (#475, requested by fhangel). **Main menu → Reading Pane** puts the reader
  **Right** of the list, as before, **Below** it or **Off**, as do
  **Ctrl+Alt+1**, **Ctrl+Alt+2** and **Ctrl+Alt+3**. Below or off, the list
  shows single lines, whatever **Settings → Message List → Layout** says, the
  window controls move to the list's header, and a reply, a forward or a new
  message opens in a window of its own, whatever **Settings → Composing** says
  about the reading pane. Below, the toolbar stays at the top of the reader,
  the list's height is remembered apart from its width, and the attachments
  start folded. Off, the list takes the whole window and the toolbar moves to
  its header, between the filter button and the window controls, folding into
  its ⋯ menu as it does in the reader, greyed out until a row is selected and
  making way for the selection bar when several are; Find, which searches the
  reader, is left out, and Print prints the selected message, or its whole
  conversation. A message opens in a window of its own on a double-click,
  **Enter** or Gmail's **o**. Selecting a row does not mark it read: opening
  its window does, as **Settings → Reading → Mark as read** says, and a
  conversation's window marks each message as it is read through. The keys,
  the right-click menu and the selection bar act on the selected rows as
  before.

- **Fixed: a sender could earn the Verified sender badge with a header of
  their own.** The verdict is read from the `Authentication-Results` header
  the provider adds on delivery, but a provider that adds none, or reports one
  method and not another, left a copy the sender wrote as the one read. Only
  headers from the topmost one's site are read now, and the reader believes a
  verdict only from the server that checks at least half of the sites the
  account's mail comes from (RFC 8601 §5); any other verdict reads as
  unverified, as does one in a message opened from a file. Verdicts already
  stored are checked again. Reported privately by
  [Alexander Lubovenko](https://github.com/typedev).

- **Added: New Folder in a folder's right-click menu** (#554, requested by
  scotthews). The folder is made inside the one clicked, and its parent opens
  to show it, instead of being made at the top and dragged into place.

- **Fixed: a new or moved folder could land in the wrong place, or be
  refused** (#554). Folder paths came from a guess at the server's delimiter
  and namespace; they now come from the server: IMAP's NAMESPACE or LIST, and
  the folder trees of JMAP and Microsoft 365. Proton Bridge's Folders
  container is recognised, a mailbox that cannot hold folders takes none, JMAP
  and Microsoft 365 folders move to another parent, and a change the server
  refuses is undone on screen.

- **Fixed: accounts with the same sender name could not be told apart.** The
  status bar's account errors, the Remove Account dialog and the copy and move
  status lines named an account by its sender name, often the same on every
  account; they name its nickname and address now. The list's Account column
  shows the nickname.

- **Fixed: the swipe strip behind a selected row stood taller than its
  pill.** It takes the pill's shape now and opens at its edge.

- **Changed: Keep mail offline is called Keep mail cached** in an account's
  settings.

- **Translations:** German (PRs #550, #559 and #565 by Samuel Edlmeier) is
  complete; French (PRs #556, #558 and #568 by frenchy82), Greek (PR #572 by
  Yiannis Ioannides) and Spanish (PR #561 by Daniel Miguel) are up to date.

## 1.47.0-beta.5 — 2026-11-03

- **Added: a reminder for a forgotten attachment** (#575, by Fabio
  Rotondo). **Send** now asks first when what you wrote mentions an
  attachment, as in "please find it attached" or "in allegato", and nothing
  is attached: **Send Anyway** sends it, **Cancel** goes back to the
  message. The quoted original of a reply or forward and the signature are
  not looked at, and a cloud link or a picture in the text counts as an
  attachment. The words are set in
  **Settings → Composing → Attachment Reminder**; a word counts when it
  starts with one of them, so "attach" covers "attached" and "attachment".
  The default list covers the languages Hylki is translated into, the
  button beside it puts it back, and an empty list never asks.

- **Added: the list's sort is kept** (#574, suggested by Bohne13). The
  order chosen under **Sort by**, or by a column heading, including a
  heading clicked a second time to reverse it, is now the order the list
  opens with at the next launch, instead of newest first.

- **Added: a mail merge's progress, and a sending rate** (#447, suggested
  by samuel-edlmeier). While a merge sends, its toast counts the messages
  sent so far, "Sent 57 of 200 messages", and **Stop** sends no more of
  them. **Limit sending rate** in the Mail Merge dialog sends at most a set
  number of messages a minute or an hour, for a provider that limits how
  fast mail may go out, and says how long the merge will take. The rate is
  remembered. Quitting during a merge keeps the messages not yet sent in
  the Outbox, each scheduled at the rate, so the next launch carries on.
  The messages now go to the account one at a time, so the account's other
  work is no longer held up behind the whole merge. A message the server
  refuses, for a mistyped address or a sending limit, now waits in the
  Outbox with the reason instead of opening in a composer, which for a large
  merge could mean a window for each; the last toast offers **Show Outbox**
  when some did not go. A refused message in the Outbox no longer stops the
  ones queued after it from being sent.

- **Fixed: the window could open blank while the keyring was locked**
  (#573, by Fabio Rotondo). An account's password was read before the
  account and its cached folders were shown, so a keyring that did not
  answer, locked and waiting to be unlocked, left the sidebar empty. The
  account and its folders now show first. When the keyring gives an error,
  or has not answered after 10 seconds, a dialog names the accounts it
  concerns. It closes by itself once a waiting keyring answers, and after an
  error **Retry** reads the keyring again. This covers IMAP, POP3 and JMAP
  accounts; an OAuth account, which signs in with a token, no longer reads
  the keyring at start.

- **Fixed: an IMAP folder showed an old count at every start** (#571, by
  Valentin Morice). The sidebar starts from the folder counts saved in the
  cache, and since #370 those were only saved by a full folder listing, so a
  launch could show counts from long ago until the first sweep corrected
  them: a Drafts chip of 1 with no draft left, for example. Each count read
  from the server is now saved as it is read.

- **Fixed: opening a message changed the reading pane in steps** (#570, by
  Valentin Morice). The new subject showed over the previous message's body,
  the attachment drawer left and came back, and a page could show at the top
  and then jump to where it opens. The previous message now stays on screen
  until the new one is ready, and the new one shows in one frame. A message
  still downloading after 0.3 s shows its spinner. A conversation whose
  bodies are all cached opens without a 120 ms wait, and a message opened
  behind the spinner is loaded once instead of twice.

- **Fixed: remote pictures in a message could not be saved** (#569,
  reported by samuel-edlmeier). Right-clicking a picture loaded from the web
  now offers **Save Image As…**, **Copy Image** and **Copy Image Address**,
  as a picture carried in the mail does. The picture is taken from the
  remote-content cache, so nothing is fetched again from the sender. Since
  1.46.0-beta.5 such a picture had no entries at all, and before that only
  Copy Image Address.

- **Translations:** French (PR #568 by frenchy82) and Greek (PR #572 by
  Yiannis Ioannides) are up to date.

## 1.47.0-beta.4 — 2026-11-01

- **Fixed: a test failing on Sundays from 17:00** (#567, reported by
  clementpoiret), which stopped package builds that run the tests, such as
  the Nix flake. The snooze presets test read the clock and expected three
  presets, where Sunday evening has two; it now checks every hour of a fixed
  week.

- **Fixed: grammar checks with a LanguageTool server failing with error
  500** (#566, reported by warpedwood) when more than one spelling language
  was on and a paragraph was too short to tell its language. The server
  was asked to detect it from a list that held variants such as "en-US",
  which it refuses; the languages and their variants now go separately.

- **Translations:** German (PR #565 by Samuel Edlmeier) is complete.

## 1.47.0-beta.3 — 2026-11-01

- **Added: showing only contact groups.** **Show only** in the Contacts
  sort and filter menu has **Groups**, which lists every address book's
  groups and nobody else, and a search for "group" or "groups" lists every
  group as well as anyone whose details hold the word. **All Address
  Books** listed no groups before, so they were reached book by book.

- **Added: mail merge** (#447, requested by samuel-edlmeier). **Mail
  Merge…** in the menu beside **Send** sends the message once per row of a
  CSV file, or once per member of a contact group. A field written as
  `{{Field}}` in To, Cc, Bcc, Reply-To, the subject or the text takes the
  row's value, matched to the file's first row by letters and digits in any
  case, so `{{E-mail}}` finds "Email". To left empty
  goes to the column that holds addresses. The dialog lists the fields,
  steps through a preview of each message, and lists each field the file or
  group does not have with where it is written, keeping Send off until it
  is taken out or **Leave these fields empty** is on; rows without a valid
  address are left out and counted. The
  file may be comma, semicolon or tab separated, in UTF-8, UTF-16 or
  Windows-1252. The messages go one after another with no Undo Send; one
  that fails waits in the Outbox. An encrypted message cannot be merged.
  A braces button at the end of the To and Subject rows and in the body's
  toolbar, or Ctrl+Shift+M, lists the fields at the cursor to put in with a
  click, only those holding addresses for To, where a field is a pill marked
  with the braces and no address suggestions open. Drafts and templates
  keep fields in To, Cc and Bcc, under a stand-in address that reaches no
  one, and Send without the merge points to it:
  the last CSV file's columns and a contact group's, with **Choose a CSV
  File…** to pick another, which the dialog then starts from.

- **Added: events and tasks from mail** (#564, requested by
  samuel-edlmeier). **Create Event…** and **Create Task…** in a message's
  right-click menu, in the list and the reader, open a dialog with the
  subject as the title and the sender, date and text as the notes. An event
  has a start and an end, or whole days, and up to two alarms from the
  start to a week before; a task has an optional due date.
  It is written to the calendar or task list picked from Evolution Data
  Server (GNOME Online Accounts, Evolution, GNOME Calendar), read-only
  calendars left out and the last one used chosen first. Without Evolution
  Data Server it is handed to the calendar application as an `.ics` file.

- **Added: contact photos in the reader** (#560, requested by
  samuel-edlmeier). A message's header in the reader shows the sender's
  contact photo where it showed their initials, as the message list does,
  so it is there with the list's avatars turned off. The Gravatar and
  sender-logo switches in **Settings → Privacy** apply to it as they do to
  the list.

- **Added: setting and showing a message's importance** (#563, requested by
  samuel-edlmeier). The menu beside **Send** has **Importance**: **High**,
  **Normal** or **Low**. High and low send `X-Priority` and `Importance`
  headers, and stay with a draft or a message in the Outbox. Mail marked high or low shows
  a red mark or a grey arrow beside the paperclip and the star in the card
  layout of the list, and in its header in the reader; until now only the
  Importance column of a single-line list showed it. The reader's header
  shows the star, paperclip and importance marks on a lone message too when
  **Settings → Reading → Single messages as cards** is off.

- **Fixed: a darker edge at the corners of the menu beside Send** while it
  was open or under the pointer, with libadwaita 1.9.

- **Fixed: a draft could take seconds to open, with nothing on screen to
  say so.** Opening a draft fetched its bytes from the server first, which
  waited behind whatever the account was doing. The drafts and templates of
  a folder are now fetched in the background when it is listed, the newest
  50 first, and open from that copy at once. One not fetched yet shows
  Loading… in the reading pane, and goes ahead of the background fetches.

- **Fixed: a draft stayed highlighted after its editor closed.** A draft
  opened from the Drafts list and then saved, sent or cancelled left its row
  selected over a reading pane that said no draft was selected, and a click
  on the row did not open it again. The row is now let go when the editor
  closes.

- **Translations:** German (PR #559 by Samuel Edlmeier), French (PR #558 by
  frenchy82) and Spanish (PR #561 by Daniel Miguel) brought up to date.

## 1.47.0-beta.2 — 2026-10-31

The fixes of 1.46.1: lines typed with Return in plain text show as they are
sent (#557), and "To:", "Cc:" and "Bcc:" are translated (#562).

## 1.46.1 — 2026-10-31

Lines typed in plain text show as they are sent, and "To:", "Cc:" and
"Bcc:" are translated.

- **Fixed: plain text showed an empty line under every line typed with
  Return** (#557, reported by amadeusp). Each line was drawn as a paragraph
  of its own, but went out as one line break, so the sent message looked
  run together. Lines now sit under each other as they are sent; a
  paragraph (Shift+Return, or Return when it is set to start one) keeps its
  empty line.

- **Fixed: "To:", "Cc:" and "Bcc:" were not translated** (#562, reported by
  samuel-edlmeier) in the recipients of a message in the reader, or before
  the names on a Sent folder's rows.

- **Fixed: a web address pasted into the composer could carry an attribute
  into the link made of it**, a `"` inside the address ending the `href`.

## 1.47.0-beta.1 — 2026-10-30

- **Added: On This Computer, folders kept on this computer** (#552).
  **Settings → Accounts → On This Computer → Add** adds an account with no
  server, as Evolution has, for an archive of mail moved or copied in from
  any other account with **Move To**, **Copy To** or by dragging it onto one
  of its folders. It starts with a Trash, and its Inbox is shown only while
  it holds mail. Folders are made,
  renamed and deleted as on any account. Nothing is sent from it: a reply to
  mail filed there is sent from the account the mail was addressed to. Every
  message is rendered into the cache in the background, so search covers
  all of it, and it stays out of All Inboxes until switched on. Its Junk and
  Trash can be emptied automatically, counting from when mail was moved in.
  The mail is a Maildir++ tree in `~/.local/share/hylki/local-mail/`, the
  layout Dovecot uses, with tags in `dovecot-keywords`.

- **Added: Copy To** (#552). A message's right-click menu, in the list and
  in the reader, has **Copy To…**, which stores the message again in a folder
  of the same account or of another one and leaves the original.

- **Added: copying an account's mail to On This Computer** (#552).
  **Settings → Accounts → the account → Syncing → Copy mail to On This
  Computer** downloads the account's mail in the background and copies every
  message into a folder named after the account, leaving out Trash, Junk and
  Drafts. Mail deleted or moved on the server stays in the copy, and a
  message is copied once, wherever it moves. While it copies, the refresh
  button turns and the status bar says how many messages are left.

- **Added: importing mail into On This Computer** (#552). **Import** in its
  settings takes a Maildir tree, such as Evolution's own local folders or
  Dovecot's, or mbox files, such as Thunderbird's, with their read, starred
  and replied state. Mail its folder already holds is not imported again.

- **Added: grammar and style checking in the composer** (#452, requested by
  warpedwood). **Settings → Composing → Check grammar and style** checks what
  is written about a second after typing stops, and marks what it finds: a
  mistake with a wavy blue line, a matter of style with a dotted one.
  Right-clicking a mark puts the problem, its suggestions and **Ignore** at
  the top of the menu, and a suggestion goes in as one edit. **Checker** is
  Harper (English, a 14 MB download) or LanguageTool (over 30 languages, a
  305 MB download with its Java runtime), each fetched with one
  **Download** button, checked against a pinned SHA-256 and run on this
  computer, or a LanguageTool server: one of your own, LanguageTool's free
  service or a Premium account. Neither checker ships with the app.
  LanguageTool starts when a composer opens and stops after 15 idle minutes.
  The quote and the signature are not checked. Each paragraph is checked in
  its own language, recognised offline from among the spelling languages,
  and misspelled words are left to the spell checker. Rich text and plain
  text are checked, Markdown and HTML are not. The settings are in
  `grammar.toml`, the Premium key in the keyring.

- **Added: the reading pane can sit below the list, or be switched off**
  (#475, requested by fhangel). **Main menu → Reading Pane** puts the reader
  **Right** of the list, as before, **Below** it or **Off**, as do
  **Ctrl+Alt+1**, **Ctrl+Alt+2** and **Ctrl+Alt+3**. Below or off, the list
  shows single lines, whatever **Settings → Message List → Layout** says, the
  window controls move to the list's header, and a reply, a forward or a new
  message opens in a window of its own, whatever **Settings → Composing** says
  about the reading pane. Below, the toolbar stays at the top of the reader,
  the list's height is remembered apart from its width, and the attachments
  start folded. Off, the list takes the whole window and the toolbar moves to
  its header, between the filter button and the window controls, folding into
  its ⋯ menu as it does in the reader, greyed out until a row is selected and
  making way for the selection bar when several are; Find, which searches the
  reader, is left out, and Print prints the selected message, or its whole
  conversation. A message opens in a window of its own on a double-click,
  **Enter** or Gmail's **o**. Selecting a row does not mark it read: opening
  its window does, as **Settings → Reading → Mark as read** says, and a
  conversation's window marks each message as it is read through. The keys,
  the right-click menu and the selection bar act on the selected rows as
  before.

- **Fixed: a sender could earn the Verified sender badge with a header of
  their own.** The verdict is read from the `Authentication-Results` header
  the provider adds on delivery, but a provider that adds none, or reports one
  method and not another, left a copy the sender wrote as the one read. Only
  headers from the topmost one's site are read now, and the reader believes a
  verdict only from the server that checks at least half of the sites the
  account's mail comes from (RFC 8601 §5); any other verdict reads as
  unverified, as does one in a message opened from a file. Verdicts already
  stored are checked again. Reported privately by
  [Alexander Lubovenko](https://github.com/typedev).

- **Fixed: a web address pasted into the composer could carry an attribute
  into the link made of it**, a `"` inside the address ending the `href`.

- **Added: New Folder in a folder's right-click menu** (#554, requested by
  scotthews). The folder is made inside the one clicked, and its parent opens
  to show it, instead of being made at the top and dragged into place.

- **Fixed: a new or moved folder could land in the wrong place, or be
  refused** (#554). Folder paths came from a guess at the server's delimiter
  and namespace; they now come from the server: IMAP's NAMESPACE or LIST, and
  the folder trees of JMAP and Microsoft 365. Proton Bridge's Folders
  container is recognised, a mailbox that cannot hold folders takes none, JMAP
  and Microsoft 365 folders move to another parent, and a change the server
  refuses is undone on screen.

- **Fixed: accounts with the same sender name could not be told apart.** The
  status bar's account errors, the Remove Account dialog and the copy and move
  status lines named an account by its sender name, often the same on every
  account; they name its nickname and address now. The list's Account column
  shows the nickname.

- **Fixed: the swipe strip behind a selected row stood taller than its
  pill.** It takes the pill's shape now and opens at its edge.

- **Changed: Keep mail offline is called Keep mail cached** in an account's
  settings.

- **Translations:** German (PR #550 by Samuel Edlmeier) and French (PR #556 by
  frenchy82) brought up to date.

## 1.46.0 — 2026-10-29

Everything from 1.46.0-beta.1 to 1.46.0-beta.5, and what main gained since:
an AppImage, the RPM, Debian package and AppImage for ARM64, Snooze,
fullscreen, read receipts, search through a message's text and on the
server, mail kept offline, cached remote content, a date range in the list,
quotes folded in the composer, folding and marks on a lone message card,
and a search for other people's OpenPGP keys. German is complete.

- **Translations:** German (PRs #523, #539 and #544 by Samuel Edlmeier) is
  complete; French (PRs #519 and #522 by frenchy82) and Portuguese and
  Brazilian Portuguese (PR #526 by somepaulo) are up to date.

- **Added: an AppImage** (#235, requested by kem-a). Every release from
  1.46.0 carries `Hylki-x86_64.AppImage` and `Hylki-aarch64.AppImage`, and
  every beta `Hylki-Beta-<arch>.AppImage`, the beta app with its own launcher.
  hylki.hyprlab.co serves the newest of each, and they update from there
  through Gear Lever, AppImageUpdate or AppImageLauncher. When the system's
  fonts hang the message view (#296), the AppImage falls back to fonts it
  carries, as the Flatpak falls back to its runtime's; an update tries the
  system's fonts again.

- **Added: the quote in a reply or forward opens folded** (#549, requested
  by scotthews). The composer shows the quoted message behind a ••• button,
  as the reader does, since the reading pane beside it shows the message
  already; a click shows it and the button, then above it, folds it again.
  It is sent either way, and a delete that would reach it while folded opens
  it instead. Rich and plain text fold; Markdown and HTML source do not.
  **Settings → Composing → Fold quoted text**, on by default, turns it off.

- **Added: a setting to hide the account in the message header** (#546, by
  Valentin Morice). **Settings → Reading → Show account in message header**
  hides the account chip above the subject, in the main window and in a
  message's own window. The Light / Dark Mode and Reader View switches stay
  at the right end of the line, and with all three hidden the line goes.
  On by default.

- **Added: a lone message card folds and selects** like a conversation's
  cards: a click on its header folds it, a click on it takes the selection
  outline. A folded card keeps its header as it is open, with the preview
  lines under it, and every card header shows the star, a paperclip for
  attachments and, on mail you sent, a Sent chip in place of the folder's
  name.

- **Added: Snoozed in the unified section** (#542, requested by
  UnicornPanel). While any account's Snoozed folder holds mail, a Snoozed row
  lists every account's snoozed mail as one list, each message showing when
  it comes back, with each account's own Snoozed folder beneath; it goes when
  the last message comes back, as Filters and Tags show only with something
  to list. The Snoozed folders are counted on the server each time Hylki
  checks for new mail, so mail snoozed on another computer counts too.
  **Unsnooze** and a new time work there as in an account's folder. **Settings
  → Sidebar → Unified → Snoozed** turns it off, and it has its own unread
  count and icon rail fold-up switches. A unified row whose folder no account
  has yet now shows an empty list rather than loading.

- **Added: names from Contacts on mail** (#541, requested by
  samuel-edlmeier). **Settings → Contacts → Show names from Contacts** shows
  the name saved in the address book for a sender or recipient whose address
  is there, in place of the name the message gives: in the list, its
  Correspondents and Recipients columns and sender order, the reader's cards
  and recipients, and the new-mail notification. Only address books kept by
  hand count, not those that collect addresses from mail, so a message that
  borrows a contact's name from another address still shows the name it
  gave. Off by default.

- **Added: read receipts** (#520, requested by dm1sh). A message that asks
  for a read receipt (RFC 8098) shows a banner with **Send Receipt** and
  **Ignore**; either answer is remembered, and marked `$MDNSent` on IMAP and
  JMAP accounts so other mail apps do not ask again. **Settings → Privacy →
  Send read receipts** asks each time, always sends, or never does; Always
  still asks when the receipt would go somewhere other than where the mail
  came from, or the message was not addressed to you. **Request a read
  receipt** in the menu beside Send asks for one on a message you write, and
  **Settings → Composing → Request read receipts** ticks it for every new
  message. Sent mail that asked shows two grey checkmarks in the list and the
  reader, green once a receipt comes back, with who read it and when on
  hover; the receipt mail is then marked read and moved to Trash, or
  archived or kept, as **Settings → Composing → Returned receipts** says, and
  a desktop notification says who read it (**Settings → General → Read
  receipts**). A receipt that arrives no longer lists its report as an
  attachment.

- **Added: the arrow keys open and fold conversations in the list** (#540,
  requested by amadeusp). With the list focused, Right opens the conversation
  on the selected row out in the list and Left folds it back up, from its row
  or any of its replies, which moves the selection to the conversation's row.
  On a row with nothing to open or fold, the keys do what they did before.
  With **Expandable conversations** off they are unchanged.

- **Added: the scrollbar names the month it is passing.** While the message
  list's scrollbar is dragged in a list sorted by date, a label beside its
  thumb names the month and year of the rows in the middle of the view. Once
  the pointer reaches the bar, the rest of the folder joins the rows on
  screen, so the bar spans all of it rather than the few hundred rows loaded
  so far; the rows past those are described as they come on screen.

- **Added: a date range in the sort and filter popover.** Its new **Dates**
  column holds **From**, **To** and a calendar that sets whichever is chosen,
  and the list shows only the mail that arrived between the two days, both
  included, on this computer's clock. Either end can stay at **Any Date**.
  It narrows a search too; **Clear Dates** removes it, and **Clear Filters**
  removes it with the rest.

- **Added: search finds what a message says** (#509, requested by
  wobblyhen920, with 3v1n0). Each word typed is now found on its own, in any
  order, in the subject, the sender, the recipients (by address or name), the
  preview and the message's text; quoted words are found as written. The text
  of every body on disk is indexed and found as the start of a word while
  typing, and once typing pauses each account's server is asked too (IMAP a
  folder at a time, Gmail through All Mail, JMAP and Microsoft 365 in one
  request), its finds joining the results as they come. `from:`, `to:`,
  `subject:`, `in:`, `has:attachment`, `is:unread`, `is:read` and `is:starred`
  narrow a search.

- **Added: keep mail offline for a chosen period** (#536, requested by
  isorropisths in #474). **Keep mail offline**, in an account's Syncing
  settings, downloads every message of the last week, month or year, or all of
  it, in the background, so it opens with no network; **Include attachments**
  keeps their files too. It works on IMAP, JMAP, Microsoft 365 and POP3
  accounts; on POP3 it also brings in older mail than the newest 200 a sync
  lists. Trash, Junk and Drafts are left out. The download
  starts once the account's index is complete, goes newest first, gives way
  whenever a message is opened, waits on a metered connection when Settings
  asks to save data there, and backs off when the server refuses, as Gmail
  does past its daily limit. **Keep downloaded mail** no longer removes mail
  inside an account's period.

- **Added: remote content is cached, and can be loaded ahead** (#474,
  requested by bstegmaier75). Images, stylesheets and fonts a message loads
  from the web are fetched by the app instead of the reader's web engine, whose
  cache was off since the memory fix for #106, and kept on disk for a week, up
  to 2 GB. A message shown again paints without the network. **Settings →
  Privacy → Pre-load remote content for the next messages**, off by default,
  fetches the remote content of the next three rows in the list, and the one
  before, while a message is read: only where it would load on opening, from
  bodies already downloaded, and not on a metered connection when Settings
  asks to save data there. The fetches send no cookies and no Referer.

- **Added: zoom in the rich text composer** (#535, requested by
  j-canaan). Ctrl+, Ctrl-, Ctrl+0 and Ctrl with the scroll wheel zoom the
  body in rich text, as they already did in the other formats. The message
  sent is unchanged and the font size picker still names the size that is
  sent; a chip at the start of the format bar shows the zoom while it is
  not 100%, and a click on it goes back there. A new message opens at
  **Settings → Composing → Default zoom**, which by default follows the
  reader's default zoom, so text is written at the size it is read at.

- **Added: a countdown line in the Undo Send toast** (#534, by Fabio
  Rotondo). While a message waits out the Undo Send delay, a line along the
  toast's bottom edge fills from left to right until the moment it goes.
  The toast's line is now plain text, so a subject with `&` or `<` in it
  shows as written.

- **Added: Sign and Encrypt show when they are on.** In the composer the
  OpenPGP shield and lock take the accent color while switched on, and
  their tooltips end in On or Off. In the narrow window's ⋯ menu a
  switched-on entry is shaded like a pressed button and keeps its own icon
  instead of a tick.

- **Fixed: a black window on an X server without shared memory** (#547,
  reported by valqk). On a display with no GPU, such as Xvnc, GTK draws with
  Mesa's software driver, which hands each frame to the X server through
  shared memory; when the server could not attach it (an Xvnc started from
  inetd or a systemd socket), older Mesa drew nothing. Hylki now tries the
  same before GTK starts and draws with Cairo when it fails. A renderer
  chosen in Settings → System → Renderer, or a `GSK_RENDERER` in the
  environment, still wins. The Debian package now depends on the SVG image
  loader, which Debian's GTK only recommends, so its icons load on a system
  installed without recommended packages.

- **Fixed: the signature in a slightly different font from the message**
  (#548, reported by scotthews). With a font or size set for new messages
  in Settings → Composing, the composer showed the signature in its own
  font, while the signature editor showed it in the one set for new
  messages. A font picked there that matched it was stored as no font at
  all, so the signature came out in a near miss. The signature now takes
  the font set for new messages in the composer and in the sent message,
  as the signature editor shows it; text given its own font keeps it, and
  the quoted original still keeps the composer's.

- **Fixed: the count in the sidebar's unread chip sat high** (#545, by
  Valentin Morice). At the default text size the number is now centered in
  the chip, which keeps its height.

- **Fixed: Tab stopped going round the composer after the body.** Tab off
  the end of the body gave the keyboard to a hidden part of the editor,
  which then kept every Tab and Shift+Tab. Tab and Shift+Tab now come round
  to the top of the composer again, and an inline reply no longer sends
  them on into the main window.

- **Fixed: a star or read state changed on another device stayed on older
  mail** (#532, reported by amadeusp). A folder's sync re-read the flags of
  its newest 50 messages only, so a star taken off older mail elsewhere
  stayed in the folder, in Smart Folders and in Starred. Each IMAP folder
  sync now checks the whole folder's stars and read state against the
  server, and Refresh with a Smart Folder or Starred open checks every
  folder the view covers, as opening one does.

- **Fixed: right-to-left text in the composer, follow-up** (#524, reported
  by bjesus). A right-to-left line written with Shift+Return in a paragraph
  that runs the other way was sent left to right; it now goes out with its
  own direction. On a line or paragraph running the other way from the one
  above it, the caret was drawn at the wrong edge; it is now drawn after
  the last word, in a draft opened again too. Starting a paragraph after the first line of a message
  makes that line a paragraph too, so it is spaced the way the recipient
  sees it. A message written as HTML now gets its directions the same way,
  in the preview and when sent, where its blocks do not give one
  themselves. In a reply or a forward the quoted message is sent as it
  came: only what was written decides the direction, and the quote is
  given a direction of its own only where the reply's would turn it round.

- **Fixed: a pale account color left the reader's account chip hard to
  read** (#530, reported by samuel-edlmeier). The chip's text keeps the
  account color but is darkened on a light theme, or lightened on a dark
  one, until it reaches a 4.5:1 contrast with the chip.

- **Fixed: a sent reply's card showed its attachments only once the copy
  was back from Sent.** A reply sent from the split pane lists its files on
  its card from the moment it becomes one, and they open from there before
  the copy is read back.

- **Added: the keys beside a message's menu entries.** The reader toolbar's
  ⋯ menu, the right-click menus of a message in the list and in the reader,
  and the menu for several selected messages show the key that does each
  entry: the single key while single-key shortcuts are on, Gmail's with
  Gmail keys, and otherwise Ctrl+R, Ctrl+Shift+R, Ctrl+U, Ctrl+F,
  Ctrl+Shift+P and Delete. With single keys on, every Tags menu shows the
  number key beside each of the first nine tags. Single-key shortcuts are
  on for a new install; an existing one keeps its setting.

- **Fixed: the menu of an address in the reader was always English** (#529,
  reported by samuel-edlmeier). New Message, Copy Address and Add to
  Contacts are in the translations. A right-click on an address while the
  message menu was open showed the message menu again, and a right-click on
  the ground around the cards opened a message menu; the first now opens the
  address menu and the second opens none.

- **Fixed: the line above a quoted reply was always English** (#528,
  reported by samuel-edlmeier). "On …, … wrote:" and the forwarded message
  header (From, Date, Subject) were not in the translations, and are now.
  Both give the full date and time of the original; a reply to mail from
  the same day said only the time. The signature still goes above the quote
  in a Markdown reply or forward whatever the language. Settings →
  Composing → Reply Header sets a line of your own, with `{name}`,
  `{address}`, `{date}` and `{time}` filled in from the original.

- **Fixed: a narrow reader pushed the window buttons off the window.** With
  minimize, maximize and close all shown, the reader's left group of
  buttons, the ⋯ menu and the window buttons were wider than the narrowest
  reader, and the close button went past the edge. The folded right group
  no longer leaves empty space behind, and below the width the row needs,
  measured as it is drawn, the buttons draw closer together. The left group
  always stays on the bar. The right group of the toolbar takes any number
  of buttons, and folds into the ⋯ menu once it would come within one
  button gap of the left group, measured as drawn; it folded with a wide
  space still left before.

- **Changed: the reader toolbar's left group holds seven buttons, and Spam
  is in it.** Spam sits between Archive and Delete by default. A toolbar
  whose left group was never changed gets it there too; one arranged by hand
  keeps Spam where it was. **Settings → Appearance → Always fold the right
  group into ⋯** keeps the right group in the ⋯ menu at every width. It is
  on for a new install and off for an existing one, which keeps the group on
  the bar while it fits.

- **Added: Snooze** (#527, suggested by Bohne13). Snooze, on the reader's
  toolbar, in a message's right-click menu and on z (b with Gmail's keys),
  puts a message away until this evening, tomorrow, the weekend or a date
  and time of your own. It waits in the account's Snoozed
  folder on the server, made the first time, and comes back to the folder it
  came from, unread, at that time, or as soon as a reply arrives. In the
  Snoozed folder each message shows when it comes back, a new time can be
  chosen, and Unsnooze brings it back now. The times are kept in
  `snoozed.toml`, and the mail comes back while Hylki is running or when it
  next starts. A move on JMAP or Microsoft 365 to a folder the account does
  not have yet now makes it, as IMAP did.

- **Added: a search for other people's OpenPGP keys** (#432, suggested by
  3v1n0). A keyring of a hundred keys or more was one long list in
  Settings → OpenPGP. Other people's keys are now sorted by name, and a
  search field above them finds one by name, address, key ID or
  fingerprint, with a menu beside it that shows only the trusted keys, the
  ones not trusted yet, or the expired and revoked ones.

- **Fixed: right-to-left mail arrived left to right** (#524, reported by
  bjesus). The composer lays out each line in the direction of its own
  text, but sent nothing that said so, and most mail clients showed Hebrew,
  Arabic or Persian aligned to the left. A rich text or Markdown message now
  goes out wrapped in `<div dir="rtl">` when it starts right to left, with a
  `dir` on each line that runs the other way, so it reads as it did in the
  composer. Mail with no right-to-left text is sent exactly as before, and a
  `dir` written by hand is kept. The Markdown preview shows the same.

- **Fixed: a picked LDAP directory showed nobody** (#307, reported by
  3v1n0). A person whose address was kept in any other book was dropped
  from the directory's answer. Only the contacts the list shows now hide a
  directory entry, and Add to Contacts is not offered for someone already
  kept.

- **Added: fullscreen** (#511). F11, or Fullscreen in the main menu, puts
  the main window fullscreen and back. Settings → System → Start fullscreen
  opens it that way at every start. Leaving fullscreen keeps the size and
  maximized state the window had before.

- **Added: filters can forward, mark as read and delete** (#521, by Fabio
  Rotondo). The "Then" part of a filter is a list of actions built row by
  row: Forward to, Mark as Read, Move to and Delete. A forward is the
  manual Forward's message, sent once per message, and only for mail of the
  last 30 days that arrived after the Forward was added; older mail is left
  alone by every action of that rule. Nothing else the rule does happens
  until the forward has gone: a refused forward is tried again on the next
  sync, and one waiting in the Outbox holds the original until it is sent.
  Encrypted mail is never forwarded. Delete erases the message from the
  server without going through Trash, and cannot be combined with Move.

- **Added: a message in a conversation can be dragged to a folder.** A drag
  from its header, or from its folded card, carries it to a folder in the
  sidebar as a drag of its row in the list does, with the same card under
  the pointer. With several cards selected, the drag carries all of them.
  The message leaves the conversation, which stays open with the rest.

- **Fixed: Ctrl or Shift and a click on a card selected only that card.**
  Several cards of a conversation are all its one row in the list, which
  counted that row once per card, took the mismatch for a selection of its
  own and handed the reader back a single card. Ctrl or Shift and a click on
  a folded card no longer opens it either.

- **Fixed: deleting several selected cards deleted the whole conversation.**
  Archive, Delete, Delete Permanently, Spam and Move to Inbox went to the
  list, whose one row stands for the whole conversation. They now act on
  the selected messages, which leave the conversation as a single deleted
  card does.

- **Fixed: a click on a message's text did not select its card.** In a
  conversation, only a click on a card's header or its edges selected it.
  The text sits in a frame that runs no scripts, so the page never heard
  the click, and a fallback caught it only when the reader already had the
  keyboard. The reader now catches the click itself and asks the page which
  card's frame it landed on. A click on a link, or one that ends a text
  selection, still leaves the selection alone.

- **Added: the find bar can open under the message** (#392, requested by
  3v1n0). **Settings → Reading → Find bar position** puts it at the top of
  the message, as before, or at the bottom, where opening it leaves the
  message where it is. With the attachment drawer showing, the bar sits
  above the drawer's handle.

- **Fixed: closing the find bar left the keyboard in the message list**
  (#392, reported by 3v1n0). After Esc or a second Ctrl+F, the list had
  the focus without showing it, so the next Ctrl+F searched the list
  instead of the message. Closing the bar now gives the keyboard back to
  where it was when the bar opened.

- **Changed: the source is split into smaller files.** The 102 source
  files, the largest 29,364 lines, are now 608 grouped by area under `src/`,
  none longer than 1,360 lines. Behaviour is unchanged, and 204 new tests pin
  it. The unused `relm4-components` dependency is gone.

## 1.46.0-beta.5 — 2026-10-28

- **Added: Snoozed in the unified section** (#542, requested by
  UnicornPanel). While any account's Snoozed folder holds mail, a Snoozed row
  lists every account's snoozed mail as one list, each message showing when
  it comes back, with each account's own Snoozed folder beneath; it goes when
  the last message comes back, as Filters and Tags show only with something
  to list. The Snoozed folders are counted on the server each time Hylki
  checks for new mail, so mail snoozed on another computer counts too.
  **Unsnooze** and a new time work there as in an account's folder. **Settings
  → Sidebar → Unified → Snoozed** turns it off, and it has its own unread
  count and icon rail fold-up switches. A unified row whose folder no account
  has yet now shows an empty list rather than loading.

- **Added: names from Contacts on mail** (#541, requested by
  samuel-edlmeier). **Settings → Contacts → Show names from Contacts** shows
  the name saved in the address book for a sender or recipient whose address
  is there, in place of the name the message gives: in the list, its
  Correspondents and Recipients columns and sender order, the reader's cards
  and recipients, and the new-mail notification. Only address books kept by
  hand count, not those that collect addresses from mail, so a message that
  borrows a contact's name from another address still shows the name it
  gave. Off by default.

- **Added: read receipts** (#520, requested by dm1sh). A message that asks
  for a read receipt (RFC 8098) shows a banner with **Send Receipt** and
  **Ignore**; either answer is remembered, and marked `$MDNSent` on IMAP and
  JMAP accounts so other mail apps do not ask again. **Settings → Privacy →
  Send read receipts** asks each time, always sends, or never does; Always
  still asks when the receipt would go somewhere other than where the mail
  came from, or the message was not addressed to you. **Request a read
  receipt** in the menu beside Send asks for one on a message you write, and
  **Settings → Composing → Request read receipts** ticks it for every new
  message. Sent mail that asked shows two grey checkmarks in the list and the
  reader, green once a receipt comes back, with who read it and when on
  hover; the receipt mail is then marked read and moved to Trash, or
  archived or kept, as **Settings → Composing → Returned receipts** says, and
  a desktop notification says who read it (**Settings → General → Read
  receipts**). A receipt that arrives no longer lists its report as an
  attachment.

- **Added: the arrow keys open and fold conversations in the list** (#540,
  requested by amadeusp). With the list focused, Right opens the conversation
  on the selected row out in the list and Left folds it back up, from its row
  or any of its replies, which moves the selection to the conversation's row.
  On a row with nothing to open or fold, the keys do what they did before.
  With **Expandable conversations** off they are unchanged.

- **Added: the scrollbar names the month it is passing.** While the message
  list's scrollbar is dragged in a list sorted by date, a label beside its
  thumb names the month and year of the rows in the middle of the view. Once
  the pointer reaches the bar, the rest of the folder joins the rows on
  screen, so the bar spans all of it rather than the few hundred rows loaded
  so far; the rows past those are described as they come on screen.

- **Added: a date range in the sort and filter popover.** Its new **Dates**
  column holds **From**, **To** and a calendar that sets whichever is chosen,
  and the list shows only the mail that arrived between the two days, both
  included, on this computer's clock. Either end can stay at **Any Date**.
  It narrows a search too; **Clear Dates** removes it, and **Clear Filters**
  removes it with the rest.

- **Added: search finds what a message says** (#509, requested by
  wobblyhen920, with 3v1n0). Each word typed is now found on its own, in any
  order, in the subject, the sender, the recipients (by address or name), the
  preview and the message's text; quoted words are found as written. The text
  of every body on disk is indexed and found as the start of a word while
  typing, and once typing pauses each account's server is asked too (IMAP a
  folder at a time, Gmail through All Mail, JMAP and Microsoft 365 in one
  request), its finds joining the results as they come. `from:`, `to:`,
  `subject:`, `in:`, `has:attachment`, `is:unread`, `is:read` and `is:starred`
  narrow a search.

- **Added: keep mail offline for a chosen period** (#536, requested by
  isorropisths in #474). **Keep mail offline**, in an account's Syncing
  settings, downloads every message of the last week, month or year, or all of
  it, in the background, so it opens with no network; **Include attachments**
  keeps their files too. It works on IMAP, JMAP, Microsoft 365 and POP3
  accounts; on POP3 it also brings in older mail than the newest 200 a sync
  lists. Trash, Junk and Drafts are left out. The download
  starts once the account's index is complete, goes newest first, gives way
  whenever a message is opened, waits on a metered connection when Settings
  asks to save data there, and backs off when the server refuses, as Gmail
  does past its daily limit. **Keep downloaded mail** no longer removes mail
  inside an account's period.

- **Added: remote content is cached, and can be loaded ahead** (#474,
  requested by bstegmaier75). Images, stylesheets and fonts a message loads
  from the web are fetched by the app instead of the reader's web engine, whose
  cache was off since the memory fix for #106, and kept on disk for a week, up
  to 2 GB. A message shown again paints without the network. **Settings →
  Privacy → Pre-load remote content for the next messages**, off by default,
  fetches the remote content of the next three rows in the list, and the one
  before, while a message is read: only where it would load on opening, from
  bodies already downloaded, and not on a metered connection when Settings
  asks to save data there. The fetches send no cookies and no Referer.

- **Translations:** German (PR #539 by Samuel Edlmeier) brought up to date.

## 1.46.0-beta.4 — 2026-10-26

- **Added: zoom in the rich text composer** (#535, requested by
  j-canaan). Ctrl+, Ctrl-, Ctrl+0 and Ctrl with the scroll wheel zoom the
  body in rich text, as they already did in the other formats. The message
  sent is unchanged and the font size picker still names the size that is
  sent; a chip at the start of the format bar shows the zoom while it is
  not 100%, and a click on it goes back there. A new message opens at
  **Settings → Composing → Default zoom**, which by default follows the
  reader's default zoom, so text is written at the size it is read at.

- **Added: a countdown line in the Undo Send toast** (#534, by Fabio
  Rotondo). While a message waits out the Undo Send delay, a line along the
  toast's bottom edge fills from left to right until the moment it goes.
  The toast's line is now plain text, so a subject with `&` or `<` in it
  shows as written.

- **Added: Sign and Encrypt show when they are on.** In the composer the
  OpenPGP shield and lock take the accent color while switched on, and
  their tooltips end in On or Off. In the narrow window's ⋯ menu a
  switched-on entry is shaded like a pressed button and keeps its own icon
  instead of a tick.

- **Fixed: Tab stopped going round the composer after the body.** Tab off
  the end of the body gave the keyboard to a hidden part of the editor,
  which then kept every Tab and Shift+Tab. Tab and Shift+Tab now come round
  to the top of the composer again, and an inline reply no longer sends
  them on into the main window.

- **Fixed: a star or read state changed on another device stayed on older
  mail** (#532, reported by amadeusp). A folder's sync re-read the flags of
  its newest 50 messages only, so a star taken off older mail elsewhere
  stayed in the folder, in Smart Folders and in Starred. Each IMAP folder
  sync now checks the whole folder's stars and read state against the
  server, and Refresh with a Smart Folder or Starred open checks every
  folder the view covers, as opening one does.

- **Fixed: right-to-left text in the composer, follow-up** (#524, reported
  by bjesus). A right-to-left line written with Shift+Return in a paragraph
  that runs the other way was sent left to right; it now goes out with its
  own direction. On a line or paragraph running the other way from the one
  above it, the caret was drawn at the wrong edge; it is now drawn after the
  last word, in a draft opened again too. Starting a paragraph after the
  first line of a message makes that line a paragraph too, so it is spaced
  the way the recipient sees it. A message written as HTML now gets its
  directions the same way, in the preview and when sent, where its blocks do
  not give one themselves. In a reply or a forward the quoted message is
  sent as it came: only what was written decides the direction, and the
  quote is given a direction of its own only where the reply's would turn it
  round.

## 1.46.0-beta.3 — 2026-10-25

- **Fixed: a pale account color left the reader's account chip hard to
  read** (#530, reported by samuel-edlmeier). The chip's text keeps the
  account color but is darkened on a light theme, or lightened on a dark
  one, until it reaches a 4.5:1 contrast with the chip.

- **Fixed: a sent reply's card showed its attachments only once the copy
  was back from Sent.** A reply sent from the split pane lists its files on
  its card from the moment it becomes one, and they open from there before
  the copy is read back.

- **Added: the keys beside a message's menu entries.** The reader toolbar's
  ⋯ menu, the right-click menus of a message in the list and in the reader,
  and the menu for several selected messages show the key that does each
  entry: the single key while single-key shortcuts are on, Gmail's with
  Gmail keys, and otherwise Ctrl+R, Ctrl+Shift+R, Ctrl+U, Ctrl+F,
  Ctrl+Shift+P and Delete. With single keys on, every Tags menu shows the
  number key beside each of the first nine tags. Single-key shortcuts are
  on for a new install; an existing one keeps its setting.

- **Fixed: the menu of an address in the reader was always English** (#529,
  reported by samuel-edlmeier). New Message, Copy Address and Add to
  Contacts are in the translations. A right-click on an address while the
  message menu was open showed the message menu again, and a right-click on
  the ground around the cards opened a message menu; the first now opens the
  address menu and the second opens none.

- **Fixed: the line above a quoted reply was always English** (#528,
  reported by samuel-edlmeier). "On …, … wrote:" and the forwarded message
  header (From, Date, Subject) were not in the translations, and are now.
  Both give the full date and time of the original; a reply to mail from
  the same day said only the time. The signature still goes above the quote
  in a Markdown reply or forward whatever the language. Settings →
  Composing → Reply Header sets a line of your own, with `{name}`,
  `{address}`, `{date}` and `{time}` filled in from the original.

- **Fixed: a narrow reader pushed the window buttons off the window.** With
  minimize, maximize and close all shown, the reader's left group of
  buttons, the ⋯ menu and the window buttons were wider than the narrowest
  reader, and the close button went past the edge. The folded right group
  no longer leaves empty space behind, and below the width the row needs,
  measured as it is drawn, the buttons draw closer together. The left group
  always stays on the bar. The right group of the toolbar takes any number
  of buttons, and folds into the ⋯ menu once it would come within one
  button gap of the left group, measured as drawn; it folded with a wide
  space still left before.

- **Changed: the reader toolbar's left group holds seven buttons, and Spam
  is in it.** Spam sits between Archive and Delete by default. A toolbar
  whose left group was never changed gets it there too; one arranged by hand
  keeps Spam where it was. **Settings → Appearance → Always fold the right
  group into ⋯** keeps the right group in the ⋯ menu at every width. It is
  on for a new install and off for an existing one, which keeps the group on
  the bar while it fits.

- **Added: Snooze** (#527, suggested by Bohne13). Snooze, on the reader's
  toolbar, in a message's right-click menu and on z (b with Gmail's keys),
  puts a message away until this evening, tomorrow, the weekend or a date
  and time of your own. It waits in the account's Snoozed
  folder on the server, made the first time, and comes back to the folder it
  came from, unread, at that time, or as soon as a reply arrives. In the
  Snoozed folder each message shows when it comes back, a new time can be
  chosen, and Unsnooze brings it back now. The times are kept in
  `snoozed.toml`, and the mail comes back while Hylki is running or when it
  next starts. A move on JMAP or Microsoft 365 to a folder the account does
  not have yet now makes it, as IMAP did.

- **Added: a search for other people's OpenPGP keys** (#432, suggested by
  3v1n0). A keyring of a hundred keys or more was one long list in
  Settings → OpenPGP. Other people's keys are now sorted by name, and a
  search field above them finds one by name, address, key ID or
  fingerprint, with a menu beside it that shows only the trusted keys, the
  ones not trusted yet, or the expired and revoked ones.

- **Fixed: right-to-left mail arrived left to right** (#524, reported by
  bjesus). The composer lays out each line in the direction of its own
  text, but sent nothing that said so, and most mail clients showed Hebrew,
  Arabic or Persian aligned to the left. A rich text or Markdown message now
  goes out wrapped in `<div dir="rtl">` when it starts right to left, with a
  `dir` on each line that runs the other way, so it reads as it did in the
  composer. Mail with no right-to-left text is sent exactly as before, and
  HTML written by hand is sent as written. The Markdown preview shows the
  same.

- **Translations:** French (PR #522 by frenchy82), German (PR #523 by
  Samuel Edlmeier) and Portuguese and Brazilian Portuguese (PR #526 by Paulo
  Fino) brought up to date.

## 1.45.3 — 2026-10-24

An account's chevron in the sidebar opens and folds the account again.

- **Fixed: an account's chevron in the sidebar did nothing** (#525, reported
  by Samuel Edlmeier). With "Fold accounts with one click" off, only a double
  click on the header opened or folded an account. The chevron's button sits
  inside the header's, and a button takes its click in the capture phase, so
  the header claimed the release before the chevron saw it. The header now
  hands a click on the chevron to the chevron.

## 1.46.0-beta.2 — 2026-10-23

- **Translations:** French (PR #519 by frenchy82) brought up to date.

- **Fixed: a picked LDAP directory showed nobody** (#307, reported by
  3v1n0). A person whose address was kept in any other book was dropped
  from the directory's answer. Only the contacts the list shows now hide a
  directory entry, and Add to Contacts is not offered for someone already
  kept.

- **Added: fullscreen** (#511). F11, or Fullscreen in the main menu, puts
  the main window fullscreen and back. Settings → System → Start fullscreen
  opens it that way at every start. Leaving fullscreen keeps the size and
  maximized state the window had before.

- **Added: filters can forward, mark as read and delete** (#521, by Fabio
  Rotondo). The "Then" part of a filter is a list of actions built row by
  row: Forward to, Mark as Read, Move to and Delete. A forward is the
  manual Forward's message, sent once per message, and only for mail of the
  last 30 days that arrived after the Forward was added; older mail is left
  alone by every action of that rule. Nothing else the rule does happens
  until the forward has gone: a refused forward is tried again on the next
  sync, and one waiting in the Outbox holds the original until it is sent.
  Encrypted mail is never forwarded. Delete erases the message from the
  server without going through Trash, and cannot be combined with Move.

- **Added: a message in a conversation can be dragged to a folder.** A drag
  from its header, or from its folded card, carries it to a folder in the
  sidebar as a drag of its row in the list does, with the same card under
  the pointer. With several cards selected, the drag carries all of them.
  The message leaves the conversation, which stays open with the rest.

- **Fixed: Ctrl or Shift and a click on a card selected only that card.**
  Several cards of a conversation are all its one row in the list, which
  counted that row once per card, took the mismatch for a selection of its
  own and handed the reader back a single card. Ctrl or Shift and a click on
  a folded card no longer opens it either.

- **Fixed: deleting several selected cards deleted the whole conversation.**
  Archive, Delete, Delete Permanently, Spam and Move to Inbox went to the
  list, whose one row stands for the whole conversation. They now act on
  the selected messages, which leave the conversation as a single deleted
  card does.

- **Fixed: a click on a message's text did not select its card.** In a
  conversation, only a click on a card's header or its edges selected it.
  The text sits in a frame that runs no scripts, so the page never heard
  the click, and a fallback caught it only when the reader already had the
  keyboard. The reader now catches the click itself and asks the page which
  card's frame it landed on. A click on a link, or one that ends a text
  selection, still leaves the selection alone.

- **Added: the find bar can open under the message** (#392, requested by
  3v1n0). **Settings → Reading → Find bar position** puts it at the top of
  the message, as before, or at the bottom, where opening it leaves the
  message where it is. With the attachment drawer showing, the bar sits
  above the drawer's handle.

- **Fixed: closing the find bar left the keyboard in the message list**
  (#392, reported by 3v1n0). After Esc or a second Ctrl+F, the list had
  the focus without showing it, so the next Ctrl+F searched the list
  instead of the message. Closing the bar now gives the keyboard back to
  where it was when the bar opened.

- **Fixed: an account's chevron in the sidebar did nothing.** With "Fold
  accounts with one click" off, only a double click on the header opened or
  folded an account. The chevron's button sits inside the header's, and a
  button takes its click in the capture phase, so the header claimed the
  release before the chevron saw it. The header now hands a click on the
  chevron to the chevron.

## 1.46.0-beta.1 — 2026-10-23

- **Changed: the source is split into smaller files.** The 102 source
  files, the largest 29,364 lines, are now 608 grouped by area under `src/`,
  none longer than 1,360 lines. Behaviour is unchanged, and 204 new tests pin
  it. The unused `relm4-components` dependency is gone.

## 1.45.2 — 2026-10-23

A folder the server will not open no longer keeps the CPU busy.

- **Fixed: a folder the server would not open kept the CPU busy** (#512,
  reported by valqk). The background index put the folder back in its queue
  after every failed SELECT and tried again at once, logging in afresh each
  time: hundreds of tries a minute, for good. Dovecot lists a Sieve script's
  symlink as a folder (`dovecot.sieve`) and answers its SELECT with NO
  [SERVERBUG], which is how it showed. A folder the server refuses is now
  left out of the index for the session after one try, and one that fails
  for any other reason after three tries in a row. The first folder left
  out is named in the status bar with the server's reason, once a run; the
  log names every one.

## 1.45.1 — 2026-10-22

A folder with a backslash in its name opens, typing in the search field no
longer holds up the window, Ctrl+, opens Settings and Ctrl+W closes every
Hylki window. German and Catalan are complete.

- **Translations:** German (PR #517 by Samuel Edlmeier) and Catalan (PR
  #516 by jolupa) are complete.

- **Fixed: a folder with a backslash in its name could not be opened**
  (#514, reported by 3v1n0). The server's escaping was kept in the name, so
  a Gmail label called `\All` showed as `\\All` and the server answered that
  no such folder exists.

- **Fixed: typing in the search field held up the window** (#515, reported
  by 3v1n0). Each keystroke searched, sorted and regrouped every message of
  every folder on the main loop, half a second for a large mailbox, and the
  cross-folder pool was copied there twice as a search began. The pool is
  now put together on another thread, a large list is searched on another
  thread against text lowercased once per search, a newer query stops one
  still running, and a search keeps the list's conversations instead of
  working them out again from the matches.

- **Fixed: Ctrl+, did not open Settings** (#513, reported by 3v1n0). The
  command palette listed the keys but nothing was bound to them. They now
  open Settings, and the main menu shows them beside its Settings item.
  Closing the Settings window also ends a search left open in it, so the
  next open shows the categories again. Ctrl+W now closes the Settings
  window, a message window and a composer window, as it closes the main
  one; before, it reached only the main window.

- **Fixed: a composer in a window of its own had no close button.** Its
  header hid the window buttons, as it does inline, where they belong to
  the main window.

## 1.45.0 — 2026-10-22

Everything from 1.45.0-beta.1 to 1.45.0-beta.4: a Debian package with its
own apt repository, CardDAV accounts, contact groups, Contacts as a full
address book in the sidebar, Undo Send, recipient pills that move between
To, Cc and Bcc, Thunderbird's composer keys, subjects hidden in encrypted
mail, and replied and forwarded arrows in the message list. Greek and
Spanish are complete.

- **Translations:** Greek (PR #507 by Yiannis Ioannides) and Spanish (PR
  #508 by Daniel Miguel) are complete; French (PRs #483, #500 by frenchy82),
  German (PRs #480, #485, #501 by Samuel Edlmeier) and Catalan (PR #489 by
  jolupa) are up to date.

- **Added: a Debian package** (#503, requested by valqk; the build is adapted
  from PR #310 by Christian Lauinger). Debian 13 and Ubuntu 25.10 and later
  install Hylki from a signed apt repository on hylki.hyprlab.co, or from the
  `.deb` attached to each release, and it updates with the rest of the
  system. The package adds the repository itself, and the beta suite
  switched off, as the RPM does. It is built in a Debian 13 container by
  `tools/build-packages.sh deb`. See
  [docs/INSTALLING.md](docs/INSTALLING.md#debian-and-ubuntu).

- **Added: a dragged message shows as a card**, as a dragged contact does:
  the row's circle, the subject and the sender, in place of the envelope.
  A selection draws up to five cards stacked behind the grabbed one, with a
  count of the whole selection.

- **Added: Ctrl+C shows beside Copy in the message menu** (#497, requested
  by valqk), so the key reads as available.

- **Fixed: the single-key shortcuts did nothing with Caps Lock on** (#392,
  reported by 3v1n0). A key is now read as Shift alone would make it, so
  Caps Lock no longer turns j into J.

- **Fixed: the filter editor's Save refused an incomplete rule without a
  word.** Save is now dimmed until the rule has text to match and a folder
  or a tag, since a rule left in the Inbox with no tag does nothing.

- **Changed: Contacts is back in the sidebar's footer** by default, above
  Attachments, for new and existing installs; one placed Off stays off.
  **Settings → Sidebar → Sections → Contacts placement** has **In the
  footer** beside Above the accounts, Below the accounts and Off, and
  Settings → Contacts has the same choice. Without
  its books in the sidebar, Contacts has its address book dropdown over the
  list again, and the footer row's right-click menu opens GNOME Contacts.
  **Settings → Contacts → Keep the search field open** keeps the Contacts
  search shown; it no longer follows the message list's setting.

- **Added: recipient pills move between To, Cc and Bcc** (#492, requested by
  warpedwood). Pills are selected as files are, with a click, Ctrl+click and
  Shift+click, across To, Cc and Bcc, or by dragging the pointer over them
  from beside them, as over text. The selection drags to another place
  in its field or into another field, with a line marking where it will go;
  Cc and Bcc show during the drag if they were hidden. The right-click menu
  moves the selection to another field, edits a single pill or removes the
  selection. From the keyboard, **Left** at the start of a field or
  **Ctrl+A** on an empty one selects pills, the arrow keys select the next
  one (**Shift** extends the selection), **Delete** removes the selection,
  **Return** edits a pill, and **Menu** or **Shift+F10** opens the menu.

- **Added: Thunderbird's composer keys** (#490, #491, requested by
  warpedwood). In a composer, **Ctrl+Shift+A** attaches files, and
  **Ctrl+Shift+T**, **Ctrl+Shift+C** and **Ctrl+Shift+B** put the cursor in
  To, Cc and Bcc, showing the row, and a compact reply's folded fields, if
  they are hidden. Elsewhere Ctrl+Shift+A still shows or hides the accounts
  and Ctrl+Shift+C still opens the console.

- **Fixed: the beta used about 300 MB more memory than 1.44.0 at idle**
  (#504). The unified rows built ahead at a start held a second copy of
  every message in them, the Archive's included, and the Contacts list held
  every contact's full-size photo. A unified row of more than 20,000
  messages is no longer read or built ahead: it shows its newest messages at
  once and the rest a moment later, as any large folder does. The Contacts
  list keeps only its small photos and reads a full one when a contact is
  opened. On a mailbox of 92,000 messages and 1,150 contacts the app went
  from 936 MB to 655 MB. The exported log's memory section now counts the
  views kept as built and the Contacts list.
  A visit to such a row also kept its messages for the rest of the session,
  and so did a move into its folders: they are now let go when the row is
  left, and the freed memory is handed back a few seconds later. While it is
  open the row reads the folders where they are rather than from a copy,
  and the other rows kept as built are no longer built again on each visit.
  Four visits to an 81,000-message Archive used to leave the app at about
  1 GB; it now comes back to about 730 MB.

- **Fixed: the first-run wizard said Microsoft accounts need GNOME Online
  Accounts** (#506). They have had their own sign-in since 1.43.2; the
  Online Accounts page now says only Google accounts need GNOME Online
  Accounts.

- **Changed: shorter text in Settings.** Subtitles that repeated their
  title are gone, and the descriptions, setup steps and dialogs left say
  only what the row doesn't. The Blacklist group under Senders is now
  Blocked Senders, and the note shown when no spelling dictionary is found
  can be translated.

- **Added: the search field and the selection bar can open at the bottom of
  the list** (#496, requested by 3v1n0). **Settings → Message List → Search
  field position** and **Selection bar position** put each one at the top of the list, as
  before, or at the bottom, where opening it shortens the list from its foot
  instead of pushing the messages down.

- **Fixed: an encrypted message's subject stayed "..." after decrypting**
  (#493, reported by valqk). Thunderbird and other clients that protect
  headers send the real subject inside the encrypted part and "..." outside.
  The reader, a message window's title and a printout now show the subject
  inside once the message is decrypted, and Reply and Forward start from it.
  The part that repeats it as "Subject: …" for older clients is no longer
  shown in the body or listed as a file. The decrypted subject is kept in
  memory only, like the body, so the message list still shows "...".

- **Changed: encrypted mail hides its subject.** A message sent with Encrypt
  on carries its subject, From, To, Cc and Reply-To inside the encrypted part
  and "..." as its outer subject, the protected headers Thunderbird sends
  (RFC 9788). Bcc stays out of the encrypted part, which every recipient can
  read. **Hide the subject of encrypted mail**, under an account's OpenPGP
  settings, turns it off for that account.

- **Fixed: Reply and New Message froze when the contact service stopped
  answering** (PR #484 by Artur Heinze). The composer opens before loading
  recipient suggestions. Contact lookups run in the background and give up
  after three seconds without an answer, using cached contacts and mail
  history instead. Opening a composer no longer waits on the scan of the
  mail history either, which took about 0.4 s with 15,000 addresses.

- **Changed: one Contacts page in Settings.** Settings → Contacts lists
  every address book Hylki reads, as Mail Accounts lists mail accounts: the
  Hylki book, the books on this computer, each GNOME Online Accounts account
  that keeps contacts, CardDAV accounts and LDAP directories, which had pages
  of their own. Each has a switch that uses it in Hylki or leaves it out of
  Contacts, the suggestions, sender pictures, the filters and syncing,
  without changing it for GNOME or Evolution, and a page with its address
  books, switched one by one, its sign-in or the Hylki book's import and
  export. **Add Address Book…** adds a CardDAV server, iCloud, Nextcloud,
  Fastmail, Yahoo or an LDAP directory, and points Google and Microsoft 365
  to GNOME Online Accounts.

- **Added: CardDAV accounts** (#408, requested by Michael-Zebratrix).
  Settings → Contacts adds the address books on a CardDAV server
  (Nextcloud, iCloud, Fastmail, Radicale and others) from the server's
  address, a user name and a password, without GNOME Online Accounts or
  Evolution. The accounts are Evolution Data Server collection accounts, so
  they show in Evolution and GNOME Contacts too and Evolution's are listed
  here. The password is kept in the keyring where Evolution Data Server looks
  for its own, so it signs in and syncs by itself. While Hylki runs, every
  address book that syncs with a server is held open, which keeps it up to
  date on desktops without GNOME Contacts, and opening Contacts fetches what
  changed. Away from GNOME, `evolution-data-server` has to be installed.

- **Added: contact groups.** A group is a name for several people that the
  composer suggests like a contact; picking it adds a pill for each of them,
  less those the field already has. **New Group**, under the **+** button in
  the Contacts view, makes one in the address book picked in its form;
  people are added from the composer's suggestions (Contacts and the
  addresses of mail sent and received) or by address, and a contact's menu
  has **Add to Group**. A group's card lists its people and has **New
  Message**. **Send as Bcc** puts the people in Bcc whichever field the
  group is picked in. Groups in the Hylki book and on this computer are
  saved as Evolution lists. Evolution's lists in the Evolution Data Server
  books are shown, offered and editable too, their "Hide addresses" option
  being Send as Bcc. In a CardDAV book, iCloud's among them, a group is made
  and changed in Apple's format, which names contacts of the same book; a
  contact of another book added to it is copied to the book first, whole,
  unless the book has them already, and its people with no email address are
  listed too, mail going to the others. New Group asks which book, and
  editing a group can move it to another, its people with it; Google and
  Microsoft 365 books keep no groups and are not offered. vCard 4 groups are
  shown and offered but not edited. A `.vcf` import keeps its lists as
  groups instead of skipping them. The sidebar's Contacts row lists each
  book's groups under it.

- **Changed: the Contacts search works as the message list's.** The search
  button in the list's header, Ctrl+F or / show the search field, and Esc
  hides it and clears it. The sort button became a sort and filter button,
  whose **Show only** column keeps the people with a photo, an email
  address, a phone number, a street address, a birthday or a company, or
  those in no group.

- **Changed: Contacts and Attachments open and close without a fade.**
  The mail, Contacts and the attachments gallery swap at once.

- **Changed: two Settings → Sidebar rows start folded.** Unread counts
  and Fold up expanded items are closed each time Hylki starts, and stay
  as they are left until it quits.

- **Changed: Favorites lists every favorite folder's mail.** A click on
  the Favorites row shows the mail of all of them together, as Filters
  does for its folders; the chevron or a double click opens and closes
  the list, where a click used to.

- **Changed: Filters, Tags, Favorites and Contacts left the unified
  section.** Settings → Sidebar → Sections places each above the accounts,
  below them, or Off, out of the sidebar; wherever they are, they are rows
  like the unified section's, with a chevron on the right, and their items
  sit in from the row as the address books under Contacts do. Section
  style, Tree style, draws all four as a tree instead, the caret in the
  icon's place and the name still opening the combined view. A setting that
  had one in the unified section now has it above the accounts, or Off
  where its switch was off. Their switches among the unified rows, the
  Contacts in the sidebar switch and the Filters unread-count switch are
  gone, and the unified rows' settings lost their descriptions.

- **Changed: an account opens and closes with its chevron.** A click on an
  account's header in the sidebar folded or opened it wherever it landed;
  now its chevron does, or a double click on the header, as with the
  unified rows. **Settings → Sidebar → Fold accounts with one click**
  brings the old way back. The icon rail's avatars still open and close
  with one click.

- **Added: a double click opens or closes a unified row.** Inboxes,
  Starred, Sent, Drafts, Archive, Junk, Trash, Favorites, Filters, Tags and
  Contacts in the sidebar open or close their list on a double click, as with their chevron; the first click still opens the combined
  view.

- **Changed: Contacts is a row of the sidebar.** It opens
  every contact, and its chevron lists every address book, its account under
  its name, an account of several books as one row with its books under it,
  and each book's groups under the book, each folding with a caret as a
  folder does, remembered; picking one lists its groups and then its
  contacts, or a group's people. Contacts dragged onto a book are copied
  there, or moved with Ctrl held after a question, and dragged onto a group
  join it. A book's menu makes a contact or a group in it and renames it, in
  Hylki only, wherever Hylki names it (Settings → Contacts renames books and
  accounts too), and a group's writes to it, edits or deletes it. The
  Contacts row left the sidebar's foot, and this replaces the address book
  menu beside the search and the Contacts | Groups switch.

- **Changed: Contacts manages every contact, not only those with an email
  address.** The contact form edits postal addresses, the birthday and the
  photo, and labels email addresses and phone numbers (Home, Work, Mobile,
  Fax). A card with only a phone number or a company is a contact: it is
  listed, saved and named by what it has, and the list shows its phone
  number or company where others show an address. Every card of every book
  is listed: one with the same address or name as a card in another book
  was left out before. A group in a CardDAV book takes contacts with no
  email address from its form too.

- **Added: several contacts at once.** Ctrl or Shift and a click, or Ctrl+A,
  select several contacts in the Contacts view, and the right-hand pane then
  has **Add to Group**, **Move to…** another address book and **Delete…**
  for them all, as has a right-click on one of them; Delete asks to delete
  them too. A move adds each contact to the new book, photo included, and
  removes it from the old one. One contact moves from its edit form, whose
  address book can be changed, or from **Move to Address Book** in its
  right-click menu; every move asks first, naming the book it leaves and the
  one it goes to.

- **Changed: the composer's contacts button leads to Hylki's Contacts.** The
  button in the header of the composer's contacts window opens the Contacts
  view, bringing the main window forward, instead of GNOME Contacts. The
  Contacts view's own header no longer has a GNOME Contacts button; a
  contact's menu still has **Open in GNOME Contacts**.

- **Fixed: an Evolution contact list offered as a broken recipient.** The
  composer suggested each member of a list under the list's name with the
  member's whole line as the address ("Book Club", `alice able
  <alice@example.org>`), which made an invalid recipient.

- **Fixed: closing a message window just after it opened could crash
  Hylki** (#488, reported and traced by XRayAdams). A message for the
  window's reader that arrived after the window had closed (its page saying
  it was ready, the timer behind it, a change between light and dark) went
  to a part of the app that was gone, which stopped the program. Such
  messages are now dropped, in message windows, composers, the Accounts
  window and the welcome assistant alike.

- **Fixed: a no-break space before an address crashed the Markdown
  composer** (#479, reported and traced by benoitfontaine). Looking for
  the start of an address, the link finder stepped one byte past the
  space before it, which is two bytes when it is a no-break space, as
  French punctuation and Outlook quotes often have. It now steps over the
  whole character.

- **Fixed: a message body stayed blank until the window was resized** (#487,
  reported and fixed by XRayAdams). With remote images allowed, a body was
  shown only once all of them had loaded, so an image server that was slow
  or did not answer left the card empty for up to a minute. A body is now
  shown as soon as its text is in, and the images fill in as they arrive.

- **Fixed: the unified Starred view was empty** (#482, reported by
  repsorp). It listed the Starred folder of each account, which only Gmail
  and Proton Mail Bridge have; an iCloud, Outlook, Fastmail or other IMAP
  account keeps a star as a flag on the message, wherever it is filed, and
  contributed nothing. For an account without a Starred folder, the view now
  lists its starred mail from every folder but Trash and Junk, and the
  account has a row of its own under Starred that lists only its starred
  mail.

- **Fixed: a star or tag key reached only some of the selected messages in
  Filters** (#481, reported by amadeusp). With several messages selected,
  `s` and the tag number keys looked each one up by its UID, which only one
  folder keeps unique. The Filters view lists several folders of an account
  at once, so a message with the same UID in another folder could be found
  instead, and the selected one was left as it was. Each selected message is
  now looked up in its own folder.

- **Fixed: single-key shortcuts did nothing in a message window** (#392,
  reported by 3v1n0). A message opened in a window of its own answered only
  Ctrl+P and Ctrl+F. It now takes the same keys as the main window, Gmail's
  or Hylki's: `n` and `p` step through the conversation, `;` and `:` expand
  and collapse it, and the reply, star, read, tag, move, archive, delete and
  spam keys act on its message, or with Gmail's keys on the whole
  conversation as in the main window. Esc and `u` close the window, as
  archiving it does, and with Gmail's keys marking it unread.

- **Fixed: Delete did nothing in the reader** (#486, requested by
  XRayAdams). The key deleted mail only with the message list focused, so
  after a click in a message, or in a message opened in a window of its
  own, it was ignored. It now deletes the message being read there too, as
  the toolbar's Delete does, with or without single-key shortcuts.

- **Fixed: the unified views were slow to open.** Every visit to Inboxes,
  Starred, Sent, Drafts, Archive, Junk or Trash copied and merged every
  account's folder, grouped all of it into conversations and described each
  one, then made the list's rows again; an Archive of 80,000 messages took
  more than half a second each time. The list now keeps the last three
  views it showed as they were built and shows one again at once when its
  mail has not changed, describes only the rows on screen until it is
  scrolled to the rest, reuses its rows rather than making new ones, and no
  longer reads the disk for sender logos each time a row is filled. A
  folder not yet read this session is read in the background, and a
  refresh that brings nothing new leaves the list as it is. After a start,
  the folders the unified rows list are read in the background and the
  rows built ahead, so the first visit is as quick as the next; a row or
  folder opened before that shows its newest mail at once and the rest
  when it is read.

- **Added: replied and forwarded arrows in the message list** (#454,
  requested by rhuhxx). A message that was replied to shows a reply arrow
  beside the sender, one that was forwarded a forward arrow; a
  conversation's row shows them for its newest message. The arrow appears
  when a reply or forward is sent and goes again if the send is undone or
  fails; the server is told once it has gone, so other clients show it
  too, and arrows set by other clients show here. A new
  single-line column, **Replied**, shown by default. IMAP (`\Answered`,
  `$Forwarded`), JMAP, Microsoft 365 (the last action, as Outlook keeps
  it) and POP3 (kept in Hylki).

- **Added: replies filed beside the message they answer** (#468,
  requested by flortsch). New setting **Mail Accounts → Edit →
  Special Folders → Save a copy of replies in**: with sent mail (the
  default), the folder of the original, or the folder of the original
  but not the Inbox. The folder is the one the original is in when the reply
  is sent; a reply to mail in Sent, Drafts, Templates, Trash or Junk, to
  mail no longer in the account or from another account, or one the folder
  will not take, goes with sent mail. IMAP and JMAP accounts.

- **Undo Send** (#434). A sent message waits five seconds before it goes,
  with Undo in a notice at the foot of the window; Undo brings it back to
  the composer it was written in, a split reply beside its conversation.
  New setting **Settings →
  Composing → Undo Send**: Off, 3, 5, 10, 20 or 30 seconds, 5 by default.
  While it waits and while it is being sent, the message is listed in the
  Outbox, where Edit or Delete take it back and Send sends it at once.
  Quitting during the wait keeps it in the Outbox for the next start.

- **Hylki waits for the network instead of dialing into nothing** (#442).
  It follows the desktop's network status: with no network, the timed mail
  check, push, the folder watchers and Send Later make no connections and
  show no connection errors, and the Refresh button turns orange with a
  tooltip that says why. The status bar, opened, explains it too. Clicking
  Refresh tries anyway, and a server on the computer itself (Proton Mail
  Bridge) is still reached. New setting **Settings → General → Save data on
  metered connections**, on by default: on a metered connection, messages
  and attachments are not downloaded ahead of time, older mail is not
  indexed, only the Inbox is watched and sender logos are not fetched.
- **Fixed: a message sent while the server was out of reach was lost**
  (#442). An IMAP account that could not connect dropped the message
  instead of putting it in the Outbox, and a Send Later message the same
  way. Both now wait in the Outbox. With no network, it is a notice, not
  an error.
- **Fixed: the Outbox of a JMAP, Microsoft 365 or POP3 account was not sent
  when the connection came back** (#442). Only IMAP accounts sent it by
  themselves; the others waited for Retry. All now send it once the network
  is back.
- **Fixed: a sent message did not show its Bcc recipients** (#476,
  reported by benjaminkriss). The reader lists them under To and Cc, and
  a printed message names them too. The copy Hylki files in Sent now keeps
  the Bcc header, which the recipients never see. Mail already in Sent
  shows its Bcc where the copy there names it, once its folder syncs again.
- **Fixed: Bcc recipients of a Microsoft 365 account were not sent the
  message** (#476). Microsoft 365 takes the recipients from the message's
  headers, and the Bcc header was left off. It is now included, and Microsoft
  365 removes it on delivery.

- **Fixed: a conversation opened at its top instead of its new mail**
  (PR #463 by Christian Dandachi). A conversation handed to the reader
  while the loading cover was still up spent its scroll to the first unread
  or newest message on a document never shown, and the one painted once the
  reader was on screen stayed at the top. That one now gets the scroll,
  unless the reader has been scrolled meanwhile.
- **Fixed: a verified sender marked suspicious over its reply address**
  (PR #464 by Christian Dandachi). A message every check confirmed turned
  red when its Reply-To was on another domain, as A1's mail from a1.at
  answered on email.a1.net is. The reply address is still noted; the
  warning is kept for replies that go to a mailbox anyone can open (Gmail,
  Outlook.com, GMX and the like). Messages flagged before are checked again
  when next opened.
- **Fixed: a message from another folder stayed on "Loading…" in a
  conversation** (PR #461 by Christian Dandachi). A conversation shown
  again from memory kept any card whose body had arrived after it was put
  away empty, though the body was on disk. Such cards are now filled in, or
  their bodies asked for again, when the conversation is shown.
- **Shift+Delete deletes permanently** (#471). The selected messages are
  erased from the server instead of going to Trash, from any folder, after
  the same confirmation that deleting in Trash asks for. With single-key
  shortcuts on, Shift+D does the same, and the command palette lists it as
  Delete Permanently. On Gmail, where an erase outside Trash only takes a
  label off, the mail goes to Trash and is erased there.
- **Fixed: a search of all folders missed mail in folders not yet opened**
  (#472). Only the folders opened since Hylki started were searched, so mail
  archived in Gmail, which lives in All Mail alone, was never found. Every
  folder is now searched from Hylki's index of it, and a Gmail message filed
  under several labels shows up once.
- **A search outside the Inbox starts in that folder** (#472). Searching in
  Sent, Trash, Junk or any other folder or view looks there unless the
  scope button says otherwise; a search from an Inbox still looks in all
  folders.
- **The composer zooms in Markdown, HTML and plain text.** Ctrl+ and Ctrl-
  scale the text of the body and its preview, Ctrl+0 puts it back to 100%,
  and the next composer opens at the same size until Hylki is next started.
  The message that is sent is unchanged. Rich text keeps its size, since
  there the size on screen is the size that is sent.
- **Ctrl and the scroll wheel zoom.** Over a message, it steps the reader's
  zoom as Ctrl+ and Ctrl- do; over the composer's body, the composer's.
- **Fixed: a photo in a message body ran off the side of its card.** An
  image the message gives no size to, like a photo sent from a phone, was
  shown at its full pixel width, and the card widened to hold it. It is now
  scaled down to the card's width. A message that sizes its own images
  keeps its layout.
- **Fixed: a zoomed attachment sat inside the lightbox's frame.** A click
  that zooms an image or PDF in the lightbox now hides the title bar, the
  arrows, the bottom bar and the padding around them, so the zoomed
  document fills the window. A second click or Escape brings them back.
- **Fixed: mail zoomed out below 100% drifted right** (#473, reported by
  bstegmaier75). A centred message moved further right at each zoom step
  out, and off the screen at 70%. It now stays where it is at every zoom.

- **Fixed: deleting one message of the open conversation closed it.**
  Deleting, archiving or moving a card other than the one the conversation
  opened on left it on screen; deleting that one closed the whole
  conversation and took its row out of the list. The card now goes, the
  rest of the conversation stays open and its row stays selected.

- **Fixed: a deleted reply filed in another folder stayed counted.** A
  reply in Sent deleted from the conversation left the row's message count
  and newest message as they were.

- **Fixed: Contacts was slow to open, every time** (#477). Each visit read
  the address books again, decoded every photo at full size and built a row
  for every contact, which took seconds with a thousand contacts; each key
  typed in the search built the rows again. The list is now read in the
  background after start and kept between visits, a photo is decoded once,
  at list size and away from the window, and the list makes rows only for
  the contacts on screen. Contacts opens at once, and a visit still reads
  the books again and changes only what changed.

- **Fixed: a keyring that asks first was taken for no keyring** (PR #466 by
  Comodino). Every keyring read gave up after two seconds, so a Secret
  Service provider that waits on the user, like pass-secret-service
  decrypting with a security key that wants a tap, was reported as
  unavailable. Hylki now waits for the answer, and the window does not:
  every keyring call is made on a thread of its own, in order, and a
  password saved just before quitting still reaches the keyring. Building
  from source no longer needs the D-Bus headers.

## 1.45.0-beta.4 — 2026-10-22

The fourth beta previewing 1.45.0.

- **Added: a Debian package** (#503, requested by valqk; the build is adapted
  from PR #310 by Christian Lauinger). Debian 13 and Ubuntu 25.10 and later
  install Hylki from a signed apt repository on hylki.hyprlab.co, or from the
  `.deb` attached to each release, and it updates with the rest of the
  system. The package adds the repository itself, and the beta suite
  switched off, as the RPM does. It is built in a Debian 13 container by
  `tools/build-packages.sh deb`. See
  [docs/INSTALLING.md](docs/INSTALLING.md#debian-and-ubuntu).

- **Added: a dragged message shows as a card**, as a dragged contact does:
  the row's circle, the subject and the sender, in place of the envelope.
  A selection draws up to five cards stacked behind the grabbed one, with a
  count of the whole selection.

- **Added: Ctrl+C shows beside Copy in the message menu** (#497, requested
  by valqk), so the key reads as available.

- **Fixed: the single-key shortcuts did nothing with Caps Lock on** (#392,
  reported by 3v1n0). A key is now read as Shift alone would make it, so
  Caps Lock no longer turns j into J.

- **Fixed: the filter editor's Save refused an incomplete rule without a
  word.** Save is now dimmed until the rule has text to match and a folder
  or a tag, since a rule left in the Inbox with no tag does nothing.

- **Changed: Contacts is back in the sidebar's footer** by default, above
  Attachments, for new and existing installs; one placed Off stays off.
  **Settings → Sidebar → Sections → Contacts placement** has **In the
  footer** beside Above the accounts, Below the accounts and Off, and
  Settings → Contacts has the same choice. Without
  its books in the sidebar, Contacts has its address book dropdown over the
  list again, and the footer row's right-click menu opens GNOME Contacts.
  **Settings → Contacts → Keep the search field open** keeps the Contacts
  search shown; it no longer follows the message list's setting.

- **Added: recipient pills move between To, Cc and Bcc** (#492, requested by
  warpedwood). Pills are selected as files are, with a click, Ctrl+click and
  Shift+click, across To, Cc and Bcc, or by dragging the pointer over them
  from beside them, as over text. The selection drags to another place
  in its field or into another field, with a line marking where it will go;
  Cc and Bcc show during the drag if they were hidden. The right-click menu
  moves the selection to another field, edits a single pill or removes the
  selection. From the keyboard, **Left** at the start of a field or
  **Ctrl+A** on an empty one selects pills, the arrow keys select the next
  one (**Shift** extends the selection), **Delete** removes the selection,
  **Return** edits a pill, and **Menu** or **Shift+F10** opens the menu.

- **Added: Thunderbird's composer keys** (#490, #491, requested by
  warpedwood). In a composer, **Ctrl+Shift+A** attaches files, and
  **Ctrl+Shift+T**, **Ctrl+Shift+C** and **Ctrl+Shift+B** put the cursor in
  To, Cc and Bcc, showing the row, and a compact reply's folded fields, if
  they are hidden. Elsewhere Ctrl+Shift+A still shows or hides the accounts
  and Ctrl+Shift+C still opens the console.

- **Fixed: the beta used about 300 MB more memory than 1.44.0 at idle**
  (#504). The unified rows built ahead at a start held a second copy of
  every message in them, the Archive's included, and the Contacts list held
  every contact's full-size photo. A unified row of more than 20,000
  messages is no longer read or built ahead: it shows its newest messages at
  once and the rest a moment later, as any large folder does. The Contacts
  list keeps only its small photos and reads a full one when a contact is
  opened. On a mailbox of 92,000 messages and 1,150 contacts the app went
  from 936 MB to 655 MB. The exported log's memory section now counts the
  views kept as built and the Contacts list.
  A visit to such a row also kept its messages for the rest of the session,
  and so did a move into its folders: they are now let go when the row is
  left, and the freed memory is handed back a few seconds later. While it is
  open the row reads the folders where they are rather than from a copy,
  and the other rows kept as built are no longer built again on each visit.
  Four visits to an 81,000-message Archive used to leave the app at about
  1 GB; it now comes back to about 730 MB.

- **Fixed: the first-run wizard said Microsoft accounts need GNOME Online
  Accounts** (#506). They have had their own sign-in since 1.43.2; the
  Online Accounts page now says only Google accounts need GNOME Online
  Accounts.

- **Translations:** Greek completed (PR #507 by Yiannis Ioannides), and
  Spanish complete again (PR #508 by Daniel Miguel).

## 1.45.0-beta.3 — 2026-10-21

The third beta previewing 1.45.0.

- **Changed: shorter text in Settings.** Subtitles that repeated their
  title are gone, and the descriptions, setup steps and dialogs left say
  only what the row doesn't. The Blacklist group under Senders is now
  Blocked Senders, and the note shown when no spelling dictionary is found
  can be translated.

- **Added: the search field and the selection bar can open at the bottom of
  the list** (#496, requested by 3v1n0). **Settings → Message List → Search
  field position** and **Selection bar position** put each one at the top of the list, as
  before, or at the bottom, where opening it shortens the list from its foot
  instead of pushing the messages down.

- **Fixed: an encrypted message's subject stayed "..." after decrypting**
  (#493, reported by valqk). Thunderbird and other clients that protect
  headers send the real subject inside the encrypted part and "..." outside.
  The reader, a message window's title and a printout now show the subject
  inside once the message is decrypted, and Reply and Forward start from it.
  The part that repeats it as "Subject: …" for older clients is no longer
  shown in the body or listed as a file. The decrypted subject is kept in
  memory only, like the body, so the message list still shows "...".

- **Changed: encrypted mail hides its subject.** A message sent with Encrypt
  on carries its subject, From, To, Cc and Reply-To inside the encrypted part
  and "..." as its outer subject, the protected headers Thunderbird sends
  (RFC 9788). Bcc stays out of the encrypted part, which every recipient can
  read. **Hide the subject of encrypted mail**, under an account's OpenPGP
  settings, turns it off for that account.

- **Translations:** Spanish (PR #495 by Daniel Miguel), French (PR #500 by
  frenchy82) and German (PR #501 by Samuel Edlmeier) brought up to date.

## 1.45.0-beta.2 — 2026-10-19

The second beta previewing 1.45.0.

- **Fixed: Reply and New Message froze when the contact service stopped
  answering** (PR #484 by Artur Heinze). The composer opens before loading
  recipient suggestions. Contact lookups run in the background and give up
  after three seconds without an answer, using cached contacts and mail
  history instead. Opening a composer no longer waits on the scan of the
  mail history either, which took about 0.4 s with 15,000 addresses.
- **Changed: the Contacts search works as the message list's.** The search
  button in the list's header, Ctrl+F or / show the search field, and Esc
  hides it and clears it. The sort button became a sort and filter button,
  whose **Show only** column keeps the people with a photo, an email
  address, a phone number, a street address, a birthday or a company, or
  those in no group.
- **Changed: Contacts and Attachments open and close without a fade.**
  The mail, Contacts and the attachments gallery swap at once.
- **Changed: two Settings → Sidebar rows start folded.** Unread counts
  and Fold up expanded items are closed each time Hylki starts, and stay
  as they are left until it quits.
- **Changed: Favorites lists every favorite folder's mail.** A click on
  the Favorites row shows the mail of all of them together, as Filters
  does for its folders; the chevron or a double click opens and closes
  the list, where a click used to.
- **Changed: Filters, Tags, Favorites and Contacts left the unified
  section.** Settings → Sidebar → Sections places each above the accounts,
  below them, or Off, out of the sidebar; wherever they are, they are rows
  like the unified section's, with a chevron on the right, and their items
  sit in from the row as the address books under Contacts do. Section
  style, Tree style, draws all four as a tree instead, the caret in the
  icon's place and the name still opening the combined view. A setting that
  had one in the unified section now has it above the accounts, or Off
  where its switch was off. Their switches among the unified rows, the
  Contacts in the sidebar switch and the Filters unread-count switch are
  gone, and the unified rows' settings lost their descriptions.
- **Changed: an account opens and closes with its chevron.** A click on an
  account's header in the sidebar folded or opened it wherever it landed;
  now its chevron does, or a double click on the header, as with the
  unified rows. **Settings → Sidebar → Fold accounts with one click**
  brings the old way back. The icon rail's avatars still open and close
  with one click.
- **Added: a double click opens or closes a unified row.** Inboxes,
  Starred, Sent, Drafts, Archive, Junk, Trash, Favorites, Filters, Tags and
  Contacts in the sidebar open or close their list on a double click, as with their chevron; the first click still opens the combined
  view.
- **Changed: Contacts is a row of the sidebar.** It opens
  every contact, and its chevron lists every address book, its account under
  its name, an account of several books as one row with its books under it,
  and each book's groups under the book, each folding with a caret as a
  folder does, remembered; picking one lists its groups and then its
  contacts, or a group's people. Contacts dragged onto a book are copied
  there, or moved with Ctrl held after a question, and dragged onto a group
  join it. A book's menu makes a contact or a group in it and renames it, in
  Hylki only, wherever Hylki names it (Settings → Contacts renames books and
  accounts too), and a group's writes to it, edits or deletes it. The
  Contacts row left the sidebar's foot, and this replaces the address book
  menu beside the search and the Contacts | Groups switch.
- **Changed: Contacts manages every contact, not only those with an email
  address.** The contact form edits postal addresses, the birthday and the
  photo, and labels email addresses and phone numbers (Home, Work, Mobile,
  Fax). A card with only a phone number or a company is a contact: it is
  listed, saved and named by what it has, and the list shows its phone
  number or company where others show an address. Every card of every book
  is listed: one with the same address or name as a card in another book
  was left out before. A group in a CardDAV book takes contacts with no
  email address from its form too.
- **Added: groups in CardDAV books, iCloud's among them.** A group there is
  made and changed in Apple's format. **New Group** asks which address book
  it goes in, and editing a group can move it to another, its people with
  it. A contact of another book added to a group is copied to the group's
  book first. Google and Microsoft 365 books keep no groups and are not
  offered.
- **Added: several contacts at once.** Ctrl or Shift and a click, or Ctrl+A,
  select several contacts in the Contacts view, and the right-hand pane then
  has **Add to Group**, **Move to…** another address book and **Delete…**
  for them all, as has a right-click on one of them; Delete asks to delete
  them too. A move adds each contact to the new book, photo included, and
  removes it from the old one. One contact moves from its edit form, whose
  address book can be changed, or from **Move to Address Book** in its
  right-click menu; every move asks first, naming the book it leaves and the
  one it goes to.
- **Changed: the composer's contacts button leads to Hylki's Contacts.** The
  button in the header of the composer's contacts window opens the Contacts
  view, bringing the main window forward, instead of GNOME Contacts. The
  Contacts view's own header no longer has a GNOME Contacts button; a
  contact's menu still has **Open in GNOME Contacts**.
- **Fixed: closing a message window just after it opened could crash
  Hylki** (#488, reported and traced by XRayAdams). A message for the
  window's reader that arrived after the window had closed (its page saying
  it was ready, the timer behind it, a change between light and dark) went
  to a part of the app that was gone, which stopped the program. Such
  messages are now dropped, in message windows, composers, the Accounts
  window and the welcome assistant alike.
- **Fixed: a no-break space before an address crashed the Markdown
  composer** (#479, reported and traced by benoitfontaine). Looking for
  the start of an address, the link finder stepped one byte past the
  space before it, which is two bytes when it is a no-break space, as
  French punctuation and Outlook quotes often have. It now steps over the
  whole character.
- **Fixed: a message body stayed blank until the window was resized** (#487,
  reported and fixed by XRayAdams). With remote images allowed, a body was
  shown only once all of them had loaded, so an image server that was slow
  or did not answer left the card empty for up to a minute. A body is now
  shown as soon as its text is in, and the images fill in as they arrive.
- **Fixed: the unified Starred view was empty** (#482, reported by
  repsorp). It listed the Starred folder of each account, which only Gmail
  and Proton Mail Bridge have; an iCloud, Outlook, Fastmail or other IMAP
  account keeps a star as a flag on the message, wherever it is filed, and
  contributed nothing. For an account without a Starred folder, the view now
  lists its starred mail from every folder but Trash and Junk, and the
  account has a row of its own under Starred that lists only its starred
  mail.
- **Fixed: a star or tag key reached only some of the selected messages in
  Filters** (#481, reported by amadeusp). With several messages selected,
  `s` and the tag number keys looked each one up by its UID, which only one
  folder keeps unique. The Filters view lists several folders of an account
  at once, so a message with the same UID in another folder could be found
  instead, and the selected one was left as it was. Each selected message is
  now looked up in its own folder.
- **Fixed: single-key shortcuts did nothing in a message window** (#392,
  reported by 3v1n0). A message opened in a window of its own answered only
  Ctrl+P and Ctrl+F. It now takes the same keys as the main window, Gmail's
  or Hylki's: `n` and `p` step through the conversation, `;` and `:` expand
  and collapse it, and the reply, star, read, tag, move, archive, delete and
  spam keys act on its message, or with Gmail's keys on the whole
  conversation as in the main window. Esc and `u` close the window, as
  archiving it does, and with Gmail's keys marking it unread.
- **Fixed: Delete did nothing in the reader** (#486, requested by
  XRayAdams). The key deleted mail only with the message list focused, so
  after a click in a message, or in a message opened in a window of its
  own, it was ignored. It now deletes the message being read there too, as
  the toolbar's Delete does, with or without single-key shortcuts.
- **Fixed: the unified views were slow to open.** Every visit to Inboxes,
  Starred, Sent, Drafts, Archive, Junk or Trash copied and merged every
  account's folder, grouped all of it into conversations and described each
  one, then made the list's rows again; an Archive of 80,000 messages took
  more than half a second each time. The list now keeps the last three
  views it showed as they were built and shows one again at once when its
  mail has not changed, describes only the rows on screen until it is
  scrolled to the rest, reuses its rows rather than making new ones, and no
  longer reads the disk for sender logos each time a row is filled. A
  folder not yet read this session is read in the background, and a
  refresh that brings nothing new leaves the list as it is. After a start,
  the folders the unified rows list are read in the background and the
  rows built ahead, so the first visit is as quick as the next; a row or
  folder opened before that shows its newest mail at once and the rest
  when it is read.
- **Fixed: Contacts was slow to open, every time** (#477). Each visit read
  the address books again, decoded every photo at full size and built a row
  for every contact, which took seconds with a thousand contacts; each key
  typed in the search built the rows again. The list is now read in the
  background after start and kept between visits, a photo is decoded once,
  at list size and away from the window, and the list makes rows only for
  the contacts on screen. Contacts opens at once, and a visit still reads
  the books again and changes only what changed.
- **Translations:** French (PR #483 by frenchy82), German (PR #485 by
  Samuel Edlmeier) and Catalan (PR #489 by jolupa) brought up to date.

## 1.45.0-beta.1 — 2026-10-18

The first beta previewing 1.45.0.

- **Changed: one Contacts page in Settings.** Settings → Contacts lists
  every address book Hylki reads, as Mail Accounts lists mail accounts: the
  Hylki book, the books on this computer, each GNOME Online Accounts account
  that keeps contacts, CardDAV accounts and LDAP directories, which had pages
  of their own. Each has a switch that uses it in Hylki or leaves it out of
  Contacts, the suggestions, sender pictures, the filters and syncing,
  without changing it for GNOME or Evolution, and a page with its address
  books, switched one by one, its sign-in or the Hylki book's import and
  export. **Add Address Book…** adds a CardDAV server, iCloud, Nextcloud,
  Fastmail, Yahoo or an LDAP directory, and points Google and Microsoft 365
  to GNOME Online Accounts.

- **Added: CardDAV accounts** (#408, requested by Michael-Zebratrix).
  Settings → Contacts adds the address books on a CardDAV server
  (Nextcloud, iCloud, Fastmail, Radicale and others) from the server's
  address, a user name and a password, without GNOME Online Accounts or
  Evolution. The accounts are Evolution Data Server collection accounts, so
  they show in Evolution and GNOME Contacts too and Evolution's are listed
  here. The password is kept in the keyring where Evolution Data Server looks
  for its own, so it signs in and syncs by itself. While Hylki runs, every
  address book that syncs with a server is held open, which keeps it up to
  date on desktops without GNOME Contacts, and opening Contacts fetches what
  changed. Away from GNOME, `evolution-data-server` has to be installed.

- **Added: contact groups.** A group is a name for several people that the
  composer suggests like a contact; picking it adds a pill for each of them,
  less those the field already has. **New Group**, under the **+** button in
  the Contacts view, makes one in the Hylki book; people are added from
  the composer's suggestions (Contacts and the addresses of mail sent and
  received) or by address, and a contact's menu has **Add to Group**. A
  group's card lists its people and has **New Message**. **Send as Bcc**
  puts the people in Bcc whichever field the group is picked in. Groups are
  saved as Evolution lists. Evolution's lists in the Evolution Data Server
  books are shown, offered and editable too, their "Hide addresses" option
  being Send as Bcc; vCard 4 and Apple (iCloud) groups are shown and
  offered but not edited. A `.vcf` import keeps its lists as groups instead
  of skipping them.

- **Fixed: an Evolution contact list offered as a broken recipient.** The
  composer suggested each member of a list under the list's name with the
  member's whole line as the address ("Book Club", `alice able
  <alice@example.org>`), which made an invalid recipient.

- **Added: replied and forwarded arrows in the message list** (#454,
  requested by rhuhxx). A message that was replied to shows a reply arrow
  beside the sender, one that was forwarded a forward arrow; a
  conversation's row shows them for its newest message. The arrow appears
  when a reply or forward is sent and goes again if the send is undone or
  fails; the server is told once it has gone, so other clients show it
  too, and arrows set by other clients show here. A new
  single-line column, **Replied**, shown by default. IMAP (`\Answered`,
  `$Forwarded`), JMAP, Microsoft 365 (the last action, as Outlook keeps
  it) and POP3 (kept in Hylki).

- **Added: replies filed beside the message they answer** (#468,
  requested by flortsch). New setting **Mail Accounts → Edit →
  Special Folders → Save a copy of replies in**: with sent mail (the
  default), the folder of the original, or the folder of the original
  but not the Inbox. The folder is the one the original is in when the reply
  is sent; a reply to mail in Sent, Drafts, Templates, Trash or Junk, to
  mail no longer in the account or from another account, or one the folder
  will not take, goes with sent mail. IMAP and JMAP accounts.

- **Undo Send** (#434). A sent message waits five seconds before it goes,
  with Undo in a notice at the foot of the window; Undo brings it back to
  the composer it was written in, a split reply beside its conversation.
  New setting **Settings →
  Composing → Undo Send**: Off, 3, 5, 10, 20 or 30 seconds, 5 by default.
  While it waits and while it is being sent, the message is listed in the
  Outbox, where Edit or Delete take it back and Send sends it at once.
  Quitting during the wait keeps it in the Outbox for the next start.

- **Hylki waits for the network instead of dialing into nothing** (#442).
  It follows the desktop's network status: with no network, the timed mail
  check, push, the folder watchers and Send Later make no connections and
  show no connection errors, and the Refresh button turns orange with a
  tooltip that says why. The status bar, opened, explains it too. Clicking
  Refresh tries anyway, and a server on the computer itself (Proton Mail
  Bridge) is still reached. New setting **Settings → General → Save data on
  metered connections**, on by default: on a metered connection, messages
  and attachments are not downloaded ahead of time, older mail is not
  indexed, only the Inbox is watched and sender logos are not fetched.
- **Fixed: a message sent while the server was out of reach was lost**
  (#442). An IMAP account that could not connect dropped the message
  instead of putting it in the Outbox, and a Send Later message the same
  way. Both now wait in the Outbox. With no network, it is a notice, not
  an error.
- **Fixed: the Outbox of a JMAP, Microsoft 365 or POP3 account was not sent
  when the connection came back** (#442). Only IMAP accounts sent it by
  themselves; the others waited for Retry. All now send it once the network
  is back.
- **Fixed: a sent message did not show its Bcc recipients** (#476,
  reported by benjaminkriss). The reader lists them under To and Cc, and
  a printed message names them too. The copy Hylki files in Sent now keeps
  the Bcc header, which the recipients never see. Mail already in Sent
  shows its Bcc where the copy there names it, once its folder syncs again.
- **Fixed: Bcc recipients of a Microsoft 365 account were not sent the
  message** (#476). Microsoft 365 takes the recipients from the message's
  headers, and the Bcc header was left off. It is now included, and Microsoft
  365 removes it on delivery.

- **Fixed: a conversation opened at its top instead of its new mail**
  (PR #463 by Christian Dandachi). A conversation handed to the reader
  while the loading cover was still up spent its scroll to the first unread
  or newest message on a document never shown, and the one painted once the
  reader was on screen stayed at the top. That one now gets the scroll,
  unless the reader has been scrolled meanwhile.
- **Fixed: a verified sender marked suspicious over its reply address**
  (PR #464 by Christian Dandachi). A message every check confirmed turned
  red when its Reply-To was on another domain, as A1's mail from a1.at
  answered on email.a1.net is. The reply address is still noted; the
  warning is kept for replies that go to a mailbox anyone can open (Gmail,
  Outlook.com, GMX and the like). Messages flagged before are checked again
  when next opened.
- **Fixed: a message from another folder stayed on "Loading…" in a
  conversation** (PR #461 by Christian Dandachi). A conversation shown
  again from memory kept any card whose body had arrived after it was put
  away empty, though the body was on disk. Such cards are now filled in, or
  their bodies asked for again, when the conversation is shown.
- **Shift+Delete deletes permanently** (#471). The selected messages are
  erased from the server instead of going to Trash, from any folder, after
  the same confirmation that deleting in Trash asks for. With single-key
  shortcuts on, Shift+D does the same, and the command palette lists it as
  Delete Permanently. On Gmail, where an erase outside Trash only takes a
  label off, the mail goes to Trash and is erased there.
- **Fixed: a search of all folders missed mail in folders not yet opened**
  (#472). Only the folders opened since Hylki started were searched, so mail
  archived in Gmail, which lives in All Mail alone, was never found. Every
  folder is now searched from Hylki's index of it, and a Gmail message filed
  under several labels shows up once.
- **A search outside the Inbox starts in that folder** (#472). Searching in
  Sent, Trash, Junk or any other folder or view looks there unless the
  scope button says otherwise; a search from an Inbox still looks in all
  folders.
- **The composer zooms in Markdown, HTML and plain text.** Ctrl+ and Ctrl-
  scale the text of the body and its preview, Ctrl+0 puts it back to 100%,
  and the next composer opens at the same size until Hylki is next started.
  The message that is sent is unchanged. Rich text keeps its size, since
  there the size on screen is the size that is sent.
- **Ctrl and the scroll wheel zoom.** Over a message, it steps the reader's
  zoom as Ctrl+ and Ctrl- do; over the composer's body, the composer's.
- **Fixed: a photo in a message body ran off the side of its card.** An
  image the message gives no size to, like a photo sent from a phone, was
  shown at its full pixel width, and the card widened to hold it. It is now
  scaled down to the card's width. A message that sizes its own images
  keeps its layout.
- **Fixed: a zoomed attachment sat inside the lightbox's frame.** A click
  that zooms an image or PDF in the lightbox now hides the title bar, the
  arrows, the bottom bar and the padding around them, so the zoomed
  document fills the window. A second click or Escape brings them back.
- **Fixed: mail zoomed out below 100% drifted right** (#473, reported by
  bstegmaier75). A centred message moved further right at each zoom step
  out, and off the screen at 70%. It now stays where it is at every zoom.

- **Fixed: deleting one message of the open conversation closed it.**
  Deleting, archiving or moving a card other than the one the conversation
  opened on left it on screen; deleting that one closed the whole
  conversation and took its row out of the list. The card now goes, the
  rest of the conversation stays open and its row stays selected.

- **Fixed: a deleted reply filed in another folder stayed counted.** A
  reply in Sent deleted from the conversation left the row's message count
  and newest message as they were.

- **Fixed: a keyring that asks first was taken for no keyring** (PR #466 by
  Comodino). Every keyring read gave up after two seconds, so a Secret
  Service provider that waits on the user, like pass-secret-service
  decrypting with a security key that wants a tap, was reported as
  unavailable. Hylki now waits for the answer, and the window does not:
  every keyring call is made on a thread of its own, in order, and a
  password saved just before quitting still reaches the keyring. Building
  from source no longer needs the D-Bus headers.

- **Translations:** German (PR #480 by Samuel Edlmeier) brought up to date.

## 1.44.0 — 2026-10-15

Everything from 1.44.0-beta.1 to 1.44.0-beta.9: Gmail keyboard shortcuts, a
command palette, smart folders, several signatures per account, a Hylki
address book, LDAP and Microsoft 365 directories as recipients, Gmail labels
as colored pills, search results that name their folder, one sort and filter
button, a list grouped by date, and more formatting in the composer. Italian
is new; French and Spanish are complete.

- **Translations:** French (PR #465 by frenchy82) and Spanish (PR #467 by
  Daniel Miguel) are complete.
- **Added: search results say which folder they are in** (#374, requested
  by 3v1n0). A search across folders puts a pill with the folder's name on
  each result.
- **Changed: "All folders" leaves Trash and Junk out of a search** (#374).
  **Everywhere** takes them in. The scope is picked from a popover beside
  the search field instead of a drop-down, with an info button by each
  choice that says what it searches. Searching while Trash or Junk is open still finds the mail in
  it.
- **Added: Gmail labels in colors** (#374). Each label wears one of the tag
  colors, picked from its name, in the list and the reader. A tag named
  like the label still sets its color.
- **Added: Settings → Message List → Tags and labels under the text**
  (#374). A card's pills go on a line of their own under the message's
  text, leaving the subject the full width.

- **Changed: a reply sent from the reading pane becomes its card in the
  conversation.** The editor lifts out of the composer and moves to where
  the reply now sits in the conversation, turning into its card on the
  way, instead of the composer sliding away and the reply turning up once
  its copy is read back from Sent. The card stays in the conversation
  until that copy arrives, and goes again if the server refuses the
  message.
- **Changed: animations follow GNOME's own Reduce Animation switch.**
  GNOME Shell turns animations off in every app while a remote desktop
  session is connected; Hylki now keeps them unless the switch itself is
  off. The Flatpak cannot read the switch and goes on as before.

- **Changed: the list is grouped by date by default** (#435), on installs
  that had the switch off too, since it was never asked. **Settings →
  Message List → Group by date** turns it off, and that sticks.

- **Added: several signatures per account** (#445, requested by rhuhxx).
  **Add Signature** in an account's settings starts another; each has a
  name, and **Start messages with this signature** marks the one new
  messages, replies and forwards open with, or none. With more than one,
  the composer's signature button lists them by name, with **No
  Signature**: the one picked replaces the signature in the message.
- **Changed: a signature's HTML is edited in place.** **Edit HTML** at the
  end of the signature editor's toolbar shows the source in the editor,
  and **Preview** turns it back, instead of a separate window. The text
  area keeps its height when the toolbar is expanded.

- **Fixed: empty space above a message written as Markdown or HTML.** The
  formatting tools, hidden while a message is written as source, still
  took their rows of the toolbar, most with the toolbar expanded.

- **Fixed: an LDAP directory that failed went quiet** (#307, reported by
  3v1n0). It said why once, in the status bar, and every search after
  that came back empty with no reason. Contacts now lists the failure under
  **In Directories** at every search, each composer says it once, and the
  log records what each directory answered.
- **Added: LDAP directories in the Contacts address book list** (#307).
  Each directory switched on is listed by name after the address books;
  picking it shows the people the search finds in it.
- **Fixed: an LDAP directory found nobody by surname** (#307, reported by
  3v1n0). Only names and addresses that began with the typed text were
  asked for, so a surname inside "Name Surname" or name.surname@ was missed
  unless the server kept it as a surname of its own. Names and addresses
  now match anywhere, as in Evolution.
- **Fixed: directory suggestions showed the mail history icon** (#307).
  Someone in a directory whom you had mailed before was suggested with the
  clock; a directory's suggestions now carry the address book icon.

- **Fixed: Reply All put your own address back in Cc** (#448, reported by
  3v1n0, fixed by Christian Dandachi). Only the account's main address was
  left out, and only written exactly as it is in the account, so a send-as
  alias, a "Name <address>" form or a +tag address stayed. Every address of
  the account is now left out, and Reply All to a message you sent answers
  its recipients instead of you.

- **Changed: the HTML composing format is called HTML source** (#440,
  reported by erenoglu). It is where a message's HTML is written by hand;
  the WYSIWYG editor is **Rich text**, which is sent as HTML too, and its
  description in the format menu and in **Settings → Composing** now says so.

- **Added: more quick filters** (#441). One sort and filter button above
  the list replaces the sort menu and the unread and starred toggles. Its
  popover has the sort orders in one column and, in the other, **Unread**,
  **Starred**, **Has Attachments**, **Addressed to Me**, **From Contacts**,
  **High Importance**, **Tagged** and **Today**, which combine, with **Clear
  Filters**. The button turns the accent color while a filter is on.

- **Added: the search field can stay open** (#446, reported by
  samuel-edlmeier). With **Settings → Message List → Keep the search field
  open** on, it shows above the list all the time, and **Esc** clears it
  without hiding it.
- **Fixed: rows stayed tinted by account after a search was cleared.**
  Clearing a search with **Esc** left a folder's rows tinted as search
  results are, and clearing it by **Esc** or a folder change kept a copy of
  every folder's messages in memory, until the next search.

- **Added: more of Gmail's keys** (#392, reported by 3v1n0). With Gmail keys
  on, `]` and `}` archive the conversation and open the older one, `[` and
  `{` the newer one; `* r`, `* u`, `* s` and `* t` select the read, unread,
  starred or unstarred conversations; **Shift+R**, **Shift+A**, **Shift+F**
  and **d** reply, reply to all, forward or write in a composer window; and
  **Shift+N** checks for new mail.

- **Added: sensitivity labels by name** (#411, reported by erenoglu). A
  Purview label that a message carries only as an ID showed as **Labeled**.
  With **Show sensitivity label names** on in a Microsoft 365 account's
  settings, Hylki reads the organization's labels through Microsoft Graph
  and shows the label's name, its color on the tag icon and the
  organization's description in the tooltip.
- **Changed: a Microsoft 365 account's Graph switches are together**, in a
  Microsoft 365 group of its settings: the directory search, suggesting only
  from the account, and the sensitivity label names.

- **Fixed: keys pressed while a conversation loaded were lost** (#392,
  reported by 3v1n0). Opening a conversation from the keyboard gave the
  reading pane's web view the keyboard while its page was still being
  replaced, and it dropped what it was given, so `#` did nothing. The
  loading page holds the keyboard until the conversation is shown.
- **Changed: replying and writing show they have started** (#392). The
  pointer turns busy as soon as **r**, **a**, **f** or **c** is pressed or
  the button clicked, before the composer is built, and the editor shows a
  spinner until it is ready. A second press meanwhile is ignored.

- **Fixed: an unread conversation opened with its first message read**
  (#392, reported by 3v1n0). Opening a conversation marked the message its
  row is filed under read at once, so after **Shift+U** or `_` that message
  came back read, and folded. It is now marked as the reader shows it, like
  every other message of the conversation, and a message read while the
  conversation is open no longer folds under you.
- **Fixed: marking several conversations read marked only their first
  messages** (#392). A conversation's row in a selection stands for all of
  it, from the keys, the toolbar, the bar above the list and its menu, and
  archive, delete and spam take the whole conversation too.
- **Changed: Gmail keys close the conversation** (#392). **u** and **Esc**
  close it and leave the cursor on its row, as do **Shift+U** and `_` once
  they have marked it. **n** and **p** start from the first message unread or
  open, not from the conversation's first.
- **Changed: Gmail's x selects without opening** (#392). The reading pane
  counts the selected conversations and the bar above the list acts on them;
  **o**, **Enter** or a click opens a row and ends the selection, in the
  reading pane, and with several selected **o** and **Enter** do nothing. An
  action key pressed with nothing selected says a selection is needed.
  Deleting the selection leaves the cursor on the conversation above it, or
  the one below, without opening it.
- **Changed: Archive on Gmail leaves mail under its label** (#392). From a
  label, Starred, Sent or All Mail, archiving takes the conversation out of
  the Inbox, as Gmail does, instead of moving it to All Mail, which took the
  label off.

- **Added: addresses in To, Cc and Bcc are pills.** A space after a whole
  address, Return or a comma makes one, and the field never ends in a comma.
  Backspace on an empty field turns the last pill back into text to edit; a
  double click edits any pill and its × removes it. An address that cannot
  be sent to shows red.
- **Fixed: Hylki closed at launch when the session's locale was missing
  from the Flatpak runtime** (#437, reported by Bohne13). The app now runs
  in C.UTF-8 in that case, so its reading pane starts.
- **Changed: the Correspondents column names the newest writer first**
  (#443, suggested by erenoglu), the one the conversation is waiting on,
  rather than whoever opened it.
- **Added: the Correspondents and Tags headings sort the list** (#443),
  like every other column heading. Correspondents sorts by the names the
  column shows; Tags by tag name, untagged mail last.
- **Added: a single-line list can scroll sideways** (#443). With
  **Settings → Message List → Columns → Fit columns to the list** switched
  off, the columns keep the widths set for them and a list too narrow for
  them scrolls, the headings with it. On, the default, the name and tag
  columns narrow to fit as before.
- **Added: Customize Columns… on the column headings' right-click menu**
  (#443), which opens Settings at Message List → Columns.
- **Changed: swipe actions are for the card layout** (#443). A single line
  no longer swipes; sideways is how it scrolls.
- **Added: a Microsoft 365 account can suggest only its own people** (#410,
  suggested by erenoglu). With **Suggest only from this account** on, under
  **Search the organization directory** in the account's settings, a message
  written from it is offered the organization's directory and the people in
  its own mail, not GNOME Contacts, LDAP directories or other accounts.
- **Fixed: a personal Microsoft account asked for an organization list on
  every pause in the typing** (#410). Microsoft has no such list for it, and
  its refusal now stops the asking for the session, as a work account's does.
- **Fixed: single-line columns after Tags fell out of line** (#443) on
  rows without tags. Tags is a column of fixed width now, resized from its
  heading like the names.
- **Changed: column resize lines show only under the pointer** (#443).
  At rest they sat across the headings' names.
- **Changed: Settings → Message List → Columns shows every column it
  holds** (#443): the Shown row wraps instead of scrolling, where past six
  columns the rest were out of sight.

- **Fixed: the composer's font menu went on saying Sans Serif** (#358,
  reported by erenoglu). A font applied to selected text, or chosen for the
  next words typed, now shows in the menu at once; the size menu does the
  same for a size.
- **Fixed: a font picked with Other Font… was lost before it was typed**
  (#358). With nothing selected, the font now holds for the next words
  typed, as a size does, however the focus moves. Accepting the font dialog
  with no font selected closed Hylki; it now changes nothing.
- **Added: the last five fonts picked with Other Font…** are listed at the
  foot of the composer's font menu, and the menu shows each font in its own
  face (#358).
- **Fixed: the formatting toolbar's menus did not open near the foot of
  the screen** (#358). A menu taller than the room there now scrolls.
- **Added: a font and size for new messages** (#358, suggested by
  erenoglu). **Settings → Composing → Font** and **Font size** set what
  rich-text messages are written in, and they go out with the message.
  The font list has the composer's fonts, the recent picks and **Other
  Font…**. They apply to what you write, not to the signature or the
  quoted message. Default leaves both to the recipient, as before.
- **Changed: Delete Draft is in the Save Draft button's menu**, under Save
  as Template, rather than a button of its own in the composer's header.
- **Added: group the message list by date** (#435, suggested by rhuhxx).
  **Settings → Message List → Group by date** puts Today, Yesterday, Last 7
  days, Last 14 days and Older headings over a list sorted by date. A
  conversation stays under one heading with its replies.
- **Fixed: Microsoft 365 and JMAP folders showed only their newest 300
  messages** (#429, reported by Dandiccf). The newest 300 still come first;
  the rest of the folder is indexed in the background, as on IMAP, and mail
  deleted elsewhere leaves the list. A refresh no longer drops the older
  mail already listed.
- **Added: replies follow a plain-text original** (#436, suggested by
  3v1n0). With **Settings → Composing → Reply in the original's format**
  on, a reply or forward of mail sent as plain text opens in plain text.
  Mail with an HTML part starts in the format chosen in **Write messages
  in**. Quoting plain-text mail also keeps its indents and line ends.
- **Added: the app icon's unread count can count only new mail** (#431,
  suggested by 3v1n0). **Settings → System → Unread count on the app icon**
  is now Off, All unread inbox mail (the default, as before) or New since
  last in front: the inbox mail that arrived while Hylki was behind other
  windows and is still unread, cleared when Hylki comes to the front.
- **Fixed: LDAP directories set up in Evolution were never searched** (#307,
  reported by 3v1n0). Hylki gave up before Evolution Data Server had signed
  in with the password Evolution stored; it now waits for that sign-in, and
  notices a directory switched on in Evolution without a restart. The
  Contacts search asks the directories too and lists matches under **In
  Directories**, with **Add to Contacts**. A directory that cannot be asked
  says why once in the status bar and in its row in Settings.
- **Fixed: Gmail keys acted on one message of a conversation** (#392,
  reported by 3v1n0).
  **Shift+I**, **Shift+U** and **e** now mark or archive the whole
  conversation that is open, and the toolbar's Archive takes a
  conversation's row as Delete does. `_` marks unread from the message
  being read onward, and `;` and `:` expand and collapse every message.
  **j** and **k** skip the replies of a conversation opened out in the list
  and outline the row they reach; **o** takes the keyboard into the reader,
  where **j** and **k** open the next or previous conversation and **Esc**
  goes back like **u**. The shortcuts window is wider and lists each go-to
  key on its own row, and Settings greys out Gmail keys while single-key
  shortcuts are off.
- **Fixed: switching the composer to plain text kept the formatting on
  screen** (#424, reported by 3v1n0). Plain text now shows the message as
  it is sent, in the desktop's monospace font: bold and the like go, a
  link is followed by its address, a quote becomes `> ` lines, and paste
  brings in text alone. When the body has formatting, pictures or links,
  the composer asks first. A composer that opens in plain text starts
  that way too, and a plain-text signature keeps the space of its `-- `
  line.
- **Added: Ctrl+Shift+K opens the command palette on its actions** (#399,
  suggested by 3v1n0), with `>` already typed.
- **Changed: the status bar sits at the bottom of the window** (#433,
  reported by 3v1n0). At the top, an error coming in pushed the whole window
  down under the pointer; at the foot nothing moves, and its list of
  messages and the console open upward. It moves there for everyone;
  **Settings → System → Status bar** puts it back at the top. Its buttons
  read Export log, the console, then the bar's own toggle.
- **Fixed: a narrow composer was cut off at the right.** The formatting
  tools now wrap onto further rows one by one, the chevron stays beside them
  wherever the row has room for it, and a small composer window stops
  shrinking once its folded header is as narrow as it gets.
- **Fixed: the settings search listed every OpenPGP key** (#432, reported
  by 3v1n0). A keyring with many people's keys buried the settings under
  them; keys are no longer search results.
- **Italian translation** (#430 by Jimmy), complete but for the strings
  added after it was made.
- **Catalan translation** brought up to date (PR #422 by jolupa).
- **Fixed: right-click menus did nothing on X11** (#427, by Fabio Rotondo).
  Releasing the right button took the menu's hold on the pointer away, so
  every entry only closed the menu. On X11 the menu now opens once the button
  is up; Wayland is unchanged.
- **Added: Create Filter from Message…** (#428, by Fabio Rotondo). The
  entry in the message list's and the reader's right-click menus opens the
  filter editor on a new rule with the sender's address and the subject,
  without a leading "Re:" or "Fwd:", already filled in.
- **Changed: Hylki's icons look the same on every desktop.** Every icon is
  drawn from copies built into the app, including those GTK and libadwaita
  draw for their own buttons, arrows and checkmarks; the desktop's icon theme
  no longer replaces any of them. **Settings → Appearance → Use the
  desktop's icons** draws them from the icon theme again, as since #260.
- **Added: a refresh button for GNOME Online Accounts.** In **Settings →
  Accounts**, beside **Add Account…**, it looks for accounts added in GNOME
  Settings since the list was made.
- **Fixed: an account added to GNOME Online Accounts was slow to appear** in
  Hylki's import list. Hylki watched only for accounts removed or changed
  there; it now notices one added as soon as GNOME announces it.
- **Fixed: Hylki crashed at startup on some folder names** (#409, by
  Elliot). A folder whose name has a non-ASCII character in its first six
  bytes, such as `abcd摘要`, crashed the app while it worked out the
  account's folder namespace.
- **Fixed: LDAP directories ignored the encryption chosen for them** (#307,
  reported by 3v1n0). Hylki wrote it under a key Evolution Data Server never
  reads, so EDS connected without encryption: an LDAPS directory failed
  with "Not connected", and a StartTLS one sent its sign-in unencrypted.
  Directories saved before are moved over the first time Hylki lists them.
  A server typed as a URL (`ldaps://host:636/...`) now sets the encryption
  and port, a failed check says why (the password, the server's name, the
  port, TLS), and the new directory is listed as soon as it is saved, not
  after the check, which gives up after 30 seconds.
- **Fixed: tagging with the number keys while arrowing down the list could
  tag the wrong message** (#416, reported by amadeusp). A key pressed just
  after an arrow key could tag the message before, and the next press then
  took that tag off again.
- **Fixed: the search field and about 40 other strings could not be
  translated** (#419, reported by frenchy82), among them the sender check,
  OpenPGP key trust, the attachment gallery's columns and buttons, the
  contact page's headings and the printed message header.
- **Added: smart folders** (#417, requested by amadeusp). A smart folder
  is a saved search over the mail on this computer: starred or not, unread
  or read, has attachments, tagged, and the filter conditions, all of them
  or any one, held to one account and one kind of folder or not. They are
  listed in a Smart Folders row of the unified section with unread counts,
  and made in **Settings → Smart Folders**, from the row's right-click menu
  or with **New Smart Folder…** in the command palette.
- **Added: Gmail labels show as pills** (#374, requested by vieira-temes and
  3v1n0), beside the tags in the message list and the reader. Gmail's own
  labels and the label of the folder being read are left out. A label named
  like a tag counts as the tag in its view, the tag menus and smart
  folders, and tagging on Gmail sets the label as well as the keyword. A
  Gmail account's own folders are headed Labels in the sidebar and wear a
  tag rather than a folder.
- **Added: the Microsoft 365 organization directory** (#410, requested by
  erenoglu). A Microsoft 365 account signed in within Hylki can suggest
  colleagues as a recipient is typed: **Search the organization directory**
  in the account's settings asks Microsoft for access to the directory.
  Accounts from GNOME Online Accounts cannot use it.
- **Added: font sizes, more fonts and any color in the composer** (#358,
  requested by urkos101). The font menu offers the fonts most mail programs
  do and **Other Font…** for any installed one, a size menu sets points from
  8 to 36, and both color menus carry the GNOME palette and **Custom…**.
- **Added: empty Trash or Junk in every account at once** (#413, requested
  by amadeusp), from the right-click menu of the unified Trash or Junk row.
- **Added: `>` in the command palette lists actions only** (#399, suggested
  by 3v1n0), the way an editor's palette tells commands from places.
- **Added: sensitivity labels show in the reader** (#411, requested by
  erenoglu). A message classified with Microsoft Purview, or with Outlook's
  older Sensitivity setting, shows its label as a pill beside the sender's
  name. Hylki shows the label only; it does not apply its rules or set one.
- **Removed: on-premise Exchange servers** (#391), added in
  1.44.0-beta.5. Hylki will not support Exchange Web Services. An account
  added with it now reads as an IMAP account that cannot connect, and can be
  removed in **Settings → Accounts**.
- **Fixed: an open account could fold up in the sidebar by itself**, at the
  next change to the folder list (tagging on Gmail makes one). Opening an
  account to show a folder picked inside it was recorded twice and undone.
- **Fixed: the main menu button could show a gear** instead of three bars,
  where a theme or another program had an icon of the same name. GTK still
  searched the icon folders on disk before Hylki's built-in icons; unless
  **Use the desktop's icons** is on, it now searches only Hylki's own, and
  the app icon is built in too.
- **Catalan translation** (PR #415 by jolupa), complete but for this
  release's three icon strings.
- **Translations:** French (PR #418 by frenchy82) brought up to date.

- **Added: Gmail keys** (#392, requested by 3v1n0). **Settings → System →
  Gmail keys** swaps in Gmail's single-key shortcuts: j/k move a cursor down
  the list without opening, o or Enter opens, e archives, # deletes, Shift+U
  and Shift+I mark unread and read, x selects, z undoes, and g then i, s, t,
  d, a or c goes to Inbox, Starred, Sent, Drafts, Archive or Contacts.
- **Fixed: l, w and b did nothing useful** (#392). l now puts the keyboard in
  the open message, w and b step through the conversation's cards, opening a
  folded one, and the single-key shortcuts keep working after a click in the
  message. x selected no row from the keyboard.
- **Added: a command palette** (#399, requested by 3v1n0). **Ctrl+K** opens a
  search over the actions that apply to the open mail, the views, every
  account's folders and the tags; Enter runs the one picked.
- **Added: Unsubscribe can delete what the list sent** (#407, requested by
  zachrdavis). The unsubscribe dialog offers to move the mail already
  received from the same address to Trash; off unless ticked, and undoable.
- **Added: .eml files open in Hylki** (#398, requested by 3v1n0). A message
  file opened from GNOME Files or the command line, or with **Open Message
  File…** in the command palette, shows in a window of its own instead of
  being attached to a new message. **Save as File…** on a message's
  right-click menu and its card saves it whole as a `.eml`.
- **Added: Outlook .msg files open in Hylki** (#398). They show like a
  `.eml`: the server's headers when Outlook kept them, else the sender,
  recipients, subject and date from the file, with the text, attachments and
  inline pictures. A body kept only as RTF is not read.
- **Added: old list mail can leave the Inbox on its own** (#407). Each IMAP
  or JMAP account's **Move list mail to Trash**, under Syncing, moves Inbox
  mail with an unsubscribe link older than 30, 60, 90 or 180 days to the
  Trash at each sync, starred mail excepted. Off unless chosen.
- **Added: Settings → System → Storage** (#394, requested by somepaulo). It
  shows what downloaded messages and attachments take up, removes them on
  request, and **Keep downloaded mail** removes those older than a year, 90
  days or 30 days. The message list and search are unaffected.
- **Added: Settings → System → Renderer** (#403, requested by narcarsiss).
  Automatic, Vulkan, OpenGL or Software, for older graphics hardware where
  Vulkan is incomplete; applies at the next start.

- **Fixed: new mail landed just above the top of the list** (#400, reported
  by yioannides). A list read from the very top now stays at the top when a
  message arrives; scrolled down, it keeps its place.
- **Fixed: Edit as New added a second signature** (#385, reported by
  urkos101). The copy keeps the signature it already has. **Insert
  Signature**, a button beside Translate at the end of the formatting row,
  puts the account's signature at the cursor; right-click it to put the
  signature before or after the text.
- **Fixed: an opened conversation showed your own replies with "Show your own
  replies in the message list" off** (#388, reported by amadeusp). Mail sent
  from your addresses now nests under a conversation only when the setting is
  on; received mail filed in other folders still does.
- **Fixed: saving a signature emptied the list and the reader** (#382,
  reported by urkos101). Changing an account's signature, color, emoji,
  picture, Gravatar switch, label or place in the unified section no longer
  reconnects every account.
- **Fixed: removing an account showed its mail under the next one.** The
  accounts after a removed one keep their own folders and mail.
- **Changed: the documentation gives the mail cache's real location**,
  `~/.local/share/hylki/cache.db`.

- **Added: the new-mail sound while Hylki is in front** (#337, reported by
  yioannides). Like the notification, the sound came only while the window
  was in the background or closed, as GNOME shows no notification for the
  app in front. **Settings → General → Also play while Hylki is in front**
  plays it then as well, without a notification; off by default.
- **Changed: the exported log records what the new-mail sound did** (#337):
  playing, ready, finished, skipped because the previous one was still
  playing, switched off, or held back by Do Not Disturb. A sound that still
  says it is playing after ten seconds no longer silences the ones after it.
- **Fixed: an empty search closed when its folder scope was clicked**
  (PR #383 by Fabio Rotondo). The search closed as soon as it lost focus
  while empty, so the All folders picker beside it could not be opened. It
  now stays open while focus moves within its own row; Find in Message
  behaves the same.
- **Added: tagged messages can tint their row** (PR #383 by Fabio Rotondo).
  **Settings → Message List → Tint tagged messages** washes the row of a
  tagged message with its first tag's color; on unless switched off.
- **Added: clicking the unread dot marks a message read** (PR #380 by Fabio
  Rotondo), without selecting or opening it.
- **Added: one message can be drawn light or dark** (PR #386 by Fabio
  Rotondo). A switch beside Reader View draws the message on screen
  opposite the theme, for that message alone, until Hylki is closed. It
  starts off for every message, and a message keeps the scheme chosen for
  it when the theme changes. Shown by default, for those who had it hidden
  in a beta too; **Settings → Reading → Light / Dark Mode switch** hides it.
  Its label and Reader View's are icons.
- **Added: a Hylki address book, and importing vCard files** (PR #379 by
  Fabio Rotondo). A book called **Hylki** sits beside the ones Evolution
  Data Server keeps, so the Contacts view works without GNOME or EDS. Its
  contacts are created, edited and deleted like any other, and their
  addresses and photos feed suggestions and avatars. **Import contacts…** in
  the Contacts view reads `.vcf` files (vCard 2.1, 3.0 or 4.0) into it;
  importing a file twice updates its contacts instead of adding them again.
  The book is `local_contacts.db` in Hylki's data folder, apart from the
  mail cache. In the Contacts view, Delete asks to delete the contact shown.
- **Fixed: confirming a contact's deletion could delete another one**, when
  the list was re-read while the dialog was open. The dialog now names the
  contact it deletes rather than its place in the list.
- **Added: filters on whether the sender is in Contacts** (PR #384 by Fabio
  Rotondo). **Sender is in Contacts** and **Sender is not in Contacts** look
  the address up in the Evolution Data Server books and the Hylki book,
  leaving out the books that collect addresses from mail. While a book
  cannot be read, neither matches. An older Hylki reads these conditions as
  an empty From address match instead of losing every rule.
- **Fixed: closing a menu in the message list scrolled it to the top**,
  tagging from the right-click menu included. Focus went back to the list
  as a whole, which moved to its first row; it now goes back to the row it
  came from, and the list stays where it was scrolled.
- **Fixed: tags came and went in the Tags view**, most of all for iCloud.
  The keyword check that runs with a tag view open trusted the server's
  search, which on iCloud lags behind the tags just set, and took them off
  until the folder's next sync put them back. Where the search and the
  index disagree, the message's own flags now decide. A folder list fetched
  just before a tag reached the server no longer takes it off the row.
- **Added: the Hylki address book is easier to find and manage.** A menu
  above the Contacts list shows every address book or one of them, the
  Hylki Address Book included. A new contact's form has an **Address book**
  row that picks where it is saved. **Settings → Contacts** shows how many
  contacts the Hylki book holds, imports and exports vCard files, deletes
  them all, and sets the default book for new contacts.
- **Changed: account circles are ringed in the account's color**, as the
  message list's avatars are in All Inboxes: in the sidebar's account
  headers and the rows under All Inboxes, in Settings → Mail Accounts and
  in the account editor's preview. A picture or Gravatar covered the color
  the circle otherwise shows. The ring stands a pixel off the circle, so
  every account looks the same, picture or not.
- **Fixed: the view on screen stayed empty after saving an account.**
  Saving reconnects every account, which let go of the folder or view
  shown while the sidebar still showed it selected, so it came back only
  after clicking elsewhere and back. The sidebar now picks it again, by the
  account's address, once that account has listed its folders, and falls
  back to the usual first view if it does not within a few seconds.
- **Fixed: switching folders paused the window** (#401, reported by
  rzeigler). With thousands of messages in a folder, opening another one
  held everything, the sidebar's highlight and the refresh spinner included,
  for a third to half a second: the message list threw away its rows and
  built new ones. It now hands the rows it has to the new folder, the
  highlight moves at once, and the list follows a frame later.

## 1.44.0-beta.9 — 2026-10-15

The ninth beta previewing 1.44.0.

- **Added: search results say which folder they are in** (#374, requested
  by 3v1n0). A search across folders puts a pill with the folder's name on
  each result.
- **Changed: "All folders" leaves Trash and Junk out of a search** (#374).
  **Everywhere** takes them in. The scope is picked from a popover beside
  the search field instead of a drop-down, with an info button by each
  choice that says what it searches. Searching while Trash or Junk is
  open still finds the mail in it.
- **Added: Gmail labels in colors** (#374). Each label wears one of the tag
  colors, picked from its name, in the list and the reader. A tag named
  like the label still sets its color.
- **Added: Settings → Message List → Tags and labels under the text**
  (#374). A card's pills go on a line of their own under the message's
  text, leaving the subject the full width.
- **Fixed: an LDAP directory found nobody by surname** (#307, reported by
  3v1n0). Only names and addresses that began with the typed text were
  asked for, so a surname inside "Name Surname" or name.surname@ was missed
  unless the server kept it as a surname of its own. Names and addresses
  now match anywhere, as in Evolution.
- **Fixed: directory suggestions showed the mail history icon** (#307).
  Someone in a directory whom you had mailed before was suggested with the
  clock; a directory's suggestions now carry the address book icon.

## 1.44.0-beta.8 — 2026-10-15

The eighth beta previewing 1.44.0.

- **Changed: a reply sent from the reading pane becomes its card in the
  conversation.** The editor lifts out of the composer and moves to where
  the reply now sits in the conversation, turning into its card on the
  way, instead of the composer sliding away and the reply turning up once
  its copy is read back from Sent. The card stays in the conversation
  until that copy arrives, and goes again if the server refuses the
  message.
- **Changed: animations follow GNOME's own Reduce Animation switch.**
  GNOME Shell turns animations off in every app while a remote desktop
  session is connected; Hylki now keeps them unless the switch itself is
  off. The Flatpak cannot read the switch and goes on as before.
- **Changed: the list is grouped by date by default** (#435), on installs
  that had the switch off too, since it was never asked. **Settings →
  Message List → Group by date** turns it off, and that sticks.
- **Added: several signatures per account** (#445, requested by rhuhxx).
  **Add Signature** in an account's settings starts another; each has a
  name, and **Start messages with this signature** marks the one new
  messages, replies and forwards open with, or none. With more than one,
  the composer's signature button lists them by name, with **No
  Signature**: the one picked replaces the signature in the message.
- **Changed: a signature's HTML is edited in place.** **Edit HTML** at the
  end of the signature editor's toolbar shows the source in the editor,
  and **Preview** turns it back, instead of a separate window. The text
  area keeps its height when the toolbar is expanded.
- **Fixed: empty space above a message written as Markdown or HTML.** The
  formatting tools, hidden while a message is written as source, still
  took their rows of the toolbar, most with the toolbar expanded.
- **Fixed: an LDAP directory that failed went quiet** (#307, reported by
  3v1n0). It said why once, in the status bar, and every search after
  that came back empty with no reason. Contacts now lists the failure under
  **In Directories** at every search, each composer says it once, and the
  log records what each directory answered.
- **Added: LDAP directories in the Contacts address book list** (#307).
  Each directory switched on is listed by name after the address books;
  picking it shows the people the search finds in it.
- **Fixed: Reply All put your own address back in Cc** (#448, reported by
  3v1n0, fixed by Christian Dandachi). Only the account's main address was
  left out, and only written exactly as it is in the account, so a send-as
  alias, a "Name <address>" form or a +tag address stayed. Every address of
  the account is now left out, and Reply All to a message you sent answers
  its recipients instead of you.
- **Changed: the HTML composing format is called HTML source** (#440,
  reported by erenoglu). It is where a message's HTML is written by hand;
  the WYSIWYG editor is **Rich text**, which is sent as HTML too, and its
  description in the format menu and in **Settings → Composing** now says so.
- **Added: more quick filters** (#441). One sort and filter button above
  the list replaces the sort menu and the unread and starred toggles. Its
  popover has the sort orders in one column and, in the other, **Unread**,
  **Starred**, **Has Attachments**, **Addressed to Me**, **From Contacts**,
  **High Importance**, **Tagged** and **Today**, which combine, with **Clear
  Filters**. The button turns the accent color while a filter is on.
- **Added: the search field can stay open** (#446, reported by
  samuel-edlmeier). With **Settings → Message List → Keep the search field
  open** on, it shows above the list all the time, and **Esc** clears it
  without hiding it.
- **Fixed: rows stayed tinted by account after a search was cleared.**
  Clearing a search with **Esc** left a folder's rows tinted as search
  results are, and clearing it by **Esc** or a folder change kept a copy of
  every folder's messages in memory, until the next search.
- **Added: more of Gmail's keys** (#392, reported by 3v1n0). With Gmail keys
  on, `]` and `}` archive the conversation and open the older one, `[` and
  `{` the newer one; `* r`, `* u`, `* s` and `* t` select the read, unread,
  starred or unstarred conversations; **Shift+R**, **Shift+A**, **Shift+F**
  and **d** reply, reply to all, forward or write in a composer window; and
  **Shift+N** checks for new mail.
- **Added: sensitivity labels by name** (#411, reported by erenoglu). A
  Purview label that a message carries only as an ID showed as **Labeled**.
  With **Show sensitivity label names** on in a Microsoft 365 account's
  settings, Hylki reads the organization's labels through Microsoft Graph
  and shows the label's name, its color on the tag icon and the
  organization's description in the tooltip.
- **Changed: a Microsoft 365 account's Graph switches are together**, in a
  Microsoft 365 group of its settings: the directory search, suggesting only
  from the account, and the sensitivity label names.
- **Fixed: keys pressed while a conversation loaded were lost** (#392,
  reported by 3v1n0). Opening a conversation from the keyboard gave the
  reading pane's web view the keyboard while its page was still being
  replaced, and it dropped what it was given, so `#` did nothing. The
  loading page holds the keyboard until the conversation is shown.
- **Changed: replying and writing show they have started** (#392). The
  pointer turns busy as soon as **r**, **a**, **f** or **c** is pressed or
  the button clicked, before the composer is built, and the editor shows a
  spinner until it is ready. A second press meanwhile is ignored.
- **Fixed: an unread conversation opened with its first message read**
  (#392, reported by 3v1n0). Opening a conversation marked the message its
  row is filed under read at once, so after **Shift+U** or `_` that message
  came back read, and folded. It is now marked as the reader shows it, like
  every other message of the conversation, and a message read while the
  conversation is open no longer folds under you.
- **Fixed: marking several conversations read marked only their first
  messages** (#392). A conversation's row in a selection stands for all of
  it, from the keys, the toolbar, the bar above the list and its menu, and
  archive, delete and spam take the whole conversation too.
- **Changed: Gmail keys close the conversation** (#392). **u** and **Esc**
  close it and leave the cursor on its row, as do **Shift+U** and `_` once
  they have marked it. **n** and **p** start from the first message unread or
  open, not from the conversation's first.
- **Changed: Gmail's x selects without opening** (#392). The reading pane
  counts the selected conversations and the bar above the list acts on them;
  **o**, **Enter** or a click opens a row and ends the selection. An action
  key pressed with nothing selected says a selection is needed.
- **Changed: Archive on Gmail leaves mail under its label** (#392). From a
  label, Starred, Sent or All Mail, archiving takes the conversation out of
  the Inbox, as Gmail does, instead of moving it to All Mail, which took the
  label off.
- **Added: addresses in To, Cc and Bcc are pills.** A space after a whole
  address, Return or a comma makes one, and the field never ends in a comma.
  Backspace on an empty field turns the last pill back into text to edit; a
  double click edits any pill and its × removes it. An address that cannot
  be sent to shows red.
- **Added: a Microsoft 365 account can suggest only its own people** (#410,
  suggested by erenoglu). With **Suggest only from this account** on, under
  **Search the organization directory** in the account's settings, a message
  written from it is offered the organization's directory and the people in
  its own mail, not GNOME Contacts, LDAP directories or other accounts.
- **Fixed: a personal Microsoft account asked for an organization list on
  every pause in the typing** (#410). Microsoft has no such list for it, and
  its refusal now stops the asking for the session, as a work account's does.
- **Translations:** Spanish (PR #457 by Daniel Miguel), Greek (PR #451 by
  Yiannis Ioannides), Catalan (PR #450 by jolupa) and French (PR #438 by
  frenchy82) brought up to date.

## 1.44.0-beta.7 — 2026-10-13

The seventh beta previewing 1.44.0.

- **Fixed: Hylki closed at launch when the session's locale was missing
  from the Flatpak runtime** (#437, reported by Bohne13). The app now runs
  in C.UTF-8 in that case, so its reading pane starts.
- **Changed: the Correspondents column names the newest writer first**
  (#443, suggested by erenoglu), the one the conversation is waiting on,
  rather than whoever opened it.
- **Added: the Correspondents and Tags headings sort the list** (#443),
  like every other column heading. Correspondents sorts by the names the
  column shows; Tags by tag name, untagged mail last.
- **Added: a single-line list can scroll sideways** (#443). With
  **Settings → Message List → Columns → Fit columns to the list** switched
  off, the columns keep the widths set for them and a list too narrow for
  them scrolls, the headings with it. On, the default, the name and tag
  columns narrow to fit as before.
- **Added: Customize Columns… on the column headings' right-click menu**
  (#443), which opens Settings at Message List → Columns.
- **Changed: swipe actions are for the card layout** (#443). A single line
  no longer swipes; sideways is how it scrolls.
- **Fixed: single-line columns after Tags fell out of line** (#443) on
  rows without tags. Tags is a column of fixed width now, resized from its
  heading like the names.
- **Changed: column resize lines show only under the pointer** (#443).
  At rest they sat across the headings' names.
- **Changed: Settings → Message List → Columns shows every column it
  holds** (#443): the Shown row wraps instead of scrolling, where past six
  columns the rest were out of sight.
- **Fixed: the composer's font menu went on saying Sans Serif** (#358,
  reported by erenoglu). A font applied to selected text, or chosen for the
  next words typed, now shows in the menu at once; the size menu does the
  same for a size.
- **Fixed: a font picked with Other Font… was lost before it was typed**
  (#358). With nothing selected, the font now holds for the next words
  typed, as a size does, however the focus moves. Accepting the font dialog
  with no font selected closed Hylki; it now changes nothing.
- **Added: the last five fonts picked with Other Font…** are listed at the
  foot of the composer's font menu, and the menu shows each font in its own
  face (#358).
- **Fixed: the formatting toolbar's menus did not open near the foot of
  the screen** (#358). A menu taller than the room there now scrolls.
- **Added: a font and size for new messages** (#358, suggested by
  erenoglu). **Settings → Composing → Font** and **Font size** set what
  rich-text messages are written in, and they go out with the message.
  The font list has the composer's fonts, the recent picks and **Other
  Font…**. They apply to what you write, not to the signature or the
  quoted message. Default leaves both to the recipient, as before.
- **Changed: Delete Draft is in the Save Draft button's menu**, under Save
  as Template, rather than a button of its own in the composer's header.
- **Added: group the message list by date** (#435, suggested by rhuhxx).
  **Settings → Message List → Group by date** puts Today, Yesterday, Last 7
  days, Last 14 days and Older headings over a list sorted by date. A
  conversation stays under one heading with its replies.
- **Fixed: Microsoft 365 and JMAP folders showed only their newest 300
  messages** (#429, reported by Dandiccf). The newest 300 still come first;
  the rest of the folder is indexed in the background, as on IMAP, and mail
  deleted elsewhere leaves the list. A refresh no longer drops the older
  mail already listed.
- **Added: replies follow a plain-text original** (#436, suggested by
  3v1n0). With **Settings → Composing → Reply in the original's format**
  on, a reply or forward of mail sent as plain text opens in plain text.
  Mail with an HTML part starts in the format chosen in **Write messages
  in**. Quoting plain-text mail also keeps its indents and line ends.
- **Added: the app icon's unread count can count only new mail** (#431,
  suggested by 3v1n0). **Settings → System → Unread count on the app icon**
  is now Off, All unread inbox mail (the default, as before) or New since
  last in front: the inbox mail that arrived while Hylki was behind other
  windows and is still unread, cleared when Hylki comes to the front.
- **Fixed: LDAP directories set up in Evolution were never searched** (#307,
  reported by 3v1n0). Hylki gave up before Evolution Data Server had signed
  in with the password Evolution stored; it now waits for that sign-in, and
  notices a directory switched on in Evolution without a restart. The
  Contacts search asks the directories too and lists matches under **In
  Directories**, with **Add to Contacts**. A directory that cannot be asked
  says why once in the status bar and in its row in Settings.
- **Fixed: Gmail keys acted on one message of a conversation** (#392,
  reported by 3v1n0).
  **Shift+I**, **Shift+U** and **e** now mark or archive the whole
  conversation that is open, and the toolbar's Archive takes a
  conversation's row as Delete does. `_` marks unread from the message
  being read onward, and `;` and `:` expand and collapse every message.
  **j** and **k** skip the replies of a conversation opened out in the list
  and outline the row they reach; **o** takes the keyboard into the reader,
  where **j** and **k** open the next or previous conversation and **Esc**
  goes back like **u**. The shortcuts window is wider and lists each go-to
  key on its own row, and Settings greys out Gmail keys while single-key
  shortcuts are off.
- **Fixed: switching the composer to plain text kept the formatting on
  screen** (#424, reported by 3v1n0). Plain text now shows the message as
  it is sent, in the desktop's monospace font: bold and the like go, a
  link is followed by its address, a quote becomes `> ` lines, and paste
  brings in text alone. When the body has formatting, pictures or links,
  the composer asks first. A composer that opens in plain text starts
  that way too, and a plain-text signature keeps the space of its `-- `
  line.
- **Added: Ctrl+Shift+K opens the command palette on its actions** (#399,
  suggested by 3v1n0), with `>` already typed.
- **Changed: the status bar sits at the bottom of the window** (#433,
  reported by 3v1n0). At the top, an error coming in pushed the whole window
  down under the pointer; at the foot nothing moves, and its list of
  messages and the console open upward. It moves there for everyone;
  **Settings → System → Status bar** puts it back at the top. Its buttons
  read Export log, the console, then the bar's own toggle.
- **Fixed: a narrow composer was cut off at the right.** The formatting
  tools now wrap onto further rows one by one, the chevron stays beside them
  wherever the row has room for it, and a small composer window stops
  shrinking once its folded header is as narrow as it gets.
- **Fixed: the settings search listed every OpenPGP key** (#432, reported
  by 3v1n0). A keyring with many people's keys buried the settings under
  them; keys are no longer search results.
- **Italian translation** (#430 by Jimmy), complete but for the strings
  added after it was made.
- **Catalan translation** brought up to date (PR #422 by jolupa).
- **Fixed: right-click menus did nothing on X11** (#427, by Fabio Rotondo).
  Releasing the right button took the menu's hold on the pointer away, so
  every entry only closed the menu. On X11 the menu now opens once the button
  is up; Wayland is unchanged.
- **Added: Create Filter from Message…** (#428, by Fabio Rotondo). The
  entry in the message list's and the reader's right-click menus opens the
  filter editor on a new rule with the sender's address and the subject,
  without a leading "Re:" or "Fwd:", already filled in.

## 1.44.0-beta.6 — 2026-10-12

The sixth beta previewing 1.44.0.

- **Removed: on-premise Exchange servers** (#391), added in
  1.44.0-beta.5. Hylki will not support Exchange Web Services. An account
  added with it now reads as an IMAP account that cannot connect, and can be
  removed in **Settings → Accounts**.

## 1.44.0-beta.5 — 2026-10-11

The fifth beta previewing 1.44.0.

- **Added: smart folders** (#417, requested by amadeusp). A smart folder
  is a saved search over the mail on this computer: starred or not, unread
  or read, has attachments, tagged, and the filter conditions, all of them
  or any one, held to one account and one kind of folder or not. They are
  listed in a Smart Folders row of the unified section with unread counts,
  and made in **Settings → Smart Folders**, from the row's right-click menu
  or with **New Smart Folder…** in the command palette.
- **Added: Gmail labels show as pills** (#374, requested by vieira-temes and
  3v1n0), beside the tags in the message list and the reader. Gmail's own
  labels and the label of the folder being read are left out. A label named
  like a tag counts as the tag in its view, the tag menus and smart
  folders, and tagging on Gmail sets the label as well as the keyword. A
  Gmail account's own folders are headed Labels in the sidebar and wear a
  tag rather than a folder.
- **Added: the Microsoft 365 organization directory** (#410, requested by
  erenoglu). A Microsoft 365 account signed in within Hylki can suggest
  colleagues as a recipient is typed: **Search the organization directory**
  in the account's settings asks Microsoft for access to the directory.
  Accounts from GNOME Online Accounts cannot use it.
- **Added: font sizes, more fonts and any color in the composer** (#358,
  requested by urkos101). The font menu offers the fonts most mail programs
  do and **Other Font…** for any installed one, a size menu sets points from
  8 to 36, and both color menus carry the GNOME palette and **Custom…**.
- **Added: empty Trash or Junk in every account at once** (#413, requested
  by amadeusp), from the right-click menu of the unified Trash or Junk row.
- **Added: `>` in the command palette lists actions only** (#399, suggested
  by 3v1n0), the way an editor's palette tells commands from places.
- **Added: sensitivity labels show in the reader** (#411, requested by
  erenoglu). A message classified with Microsoft Purview, or with Outlook's
  older Sensitivity setting, shows its label as a pill beside the sender's
  name. Hylki shows the label only; it does not apply its rules or set one.
- **Added: on-premise Exchange servers** (#391, requested by
  johanneskoester). **Microsoft Exchange (on-premise)** in the Provider list
  connects over Exchange Web Services, finding the server from the email
  address with Autodiscover, and signs in with NTLM, the TLS channel binding
  included, or Basic over HTTPS. Folders and their management, reading,
  read state, stars, categories, spam reports, moving in either direction,
  deleting, removing attachments, sending, drafts and the automatic
  emptying of Junk and Trash work. New mail arrives by push through a
  streaming subscription, with polling as the fallback.
- **Fixed: an open account could fold up in the sidebar by itself**, at the
  next change to the folder list (tagging on Gmail makes one). Opening an
  account to show a folder picked inside it was recorded twice and undone.
- **Fixed: the main menu button could show a gear** instead of three bars,
  where a theme or another program had an icon of the same name. GTK still
  searched the icon folders on disk before Hylki's built-in icons; unless
  **Use the desktop's icons** is on, it now searches only Hylki's own, and
  the app icon is built in too.

## 1.44.0-beta.4 — 2026-10-11

The fourth beta previewing 1.44.0.

- **Changed: Hylki's icons look the same on every desktop.** Every icon is
  drawn from copies built into the app, including those GTK and libadwaita
  draw for their own buttons, arrows and checkmarks; the desktop's icon theme
  no longer replaces any of them. **Settings → Appearance → Use the
  desktop's icons** draws them from the icon theme again, as since #260.
- **Fixed: Hylki crashed at startup on some folder names** (#409, by
  Elliot). A folder whose name has a non-ASCII character in its first six
  bytes, such as `abcd摘要`, crashed the app while it worked out the
  account's folder namespace.
- **Fixed: LDAP directories ignored the encryption chosen for them** (#307,
  reported by 3v1n0). Hylki wrote it under a key Evolution Data Server never
  reads, so EDS connected without encryption: an LDAPS directory failed
  with "Not connected", and a StartTLS one sent its sign-in unencrypted.
  Directories saved before are moved over the first time Hylki lists them.
  A server typed as a URL (`ldaps://host:636/...`) now sets the encryption
  and port, a failed check says why (the password, the server's name, the
  port, TLS), and the new directory is listed as soon as it is saved, not
  after the check, which gives up after 30 seconds.
- **Fixed: tagging with the number keys while arrowing down the list could
  tag the wrong message** (#416, reported by amadeusp). A key pressed just
  after an arrow key could tag the message before, and the next press then
  took that tag off again.
- **Fixed: the search field and about 40 other strings could not be
  translated** (#419, reported by frenchy82), among them the sender check,
  OpenPGP key trust, the attachment gallery's columns and buttons, the
  contact page's headings and the printed message header.
- **Catalan translation** (PR #415 by jolupa), complete but for the
  strings new in this beta.
- **Translations:** French (PR #418 by frenchy82) brought up to date.

## 1.43.2 — 2026-10-11

Plain-text mail declares UTF-8, signed mail sends over JMAP, and an MP3 new-mail sound no longer crashes Hylki.

- **Fixed: choosing an MP3 as the new-mail sound crashed Hylki** (#397,
  reported by JavierLopezBravo). An MP3 that starts with an ID3v2 tag made
  GStreamer abort the app when the sound was chosen, previewed or played for
  new mail. The tag is taken off when the file is copied in, and off a sound
  chosen with an earlier version before it next plays.
- **Fixed: docks on X11 showed Hylki twice** (#402, reported by narcarsiss).
  The window's class was `hylki` while the launcher names the app ID, so a
  pinned launcher and the open window did not group. Wayland was not affected.
- **Fixed: accents in plain-text mail arrived garbled in some apps** (#412,
  reported by amadeusp). A plain-text message with nothing attached went
  out without `MIME-Version` or `Content-Type: text/plain; charset=utf-8`,
  so FairEmail and other clients that don't guess showed `ö` as `Ã¶`.
- **Fixed: signed mail could not be sent from some JMAP servers** (#414,
  reported by andreamoro). The server refused it: "Message contains bare
  newlines". The OpenPGP signature, encrypted mail and text files with
  Unix line endings now go out with CRLF line endings throughout, and every
  message uploaded over JMAP is checked for lone LFs first.

## 1.44.0-beta.3 — 2026-10-10

The third beta previewing 1.44.0.

- **Added: a refresh button for GNOME Online Accounts.** In **Settings →
  Accounts**, beside **Add Account…**, it looks for accounts added in GNOME
  Settings since the list was made.
- **Fixed: an account added to GNOME Online Accounts was slow to appear** in
  Hylki's import list. Hylki watched only for accounts removed or changed
  there; it now notices one added as soon as GNOME announces it.
- **Added: Gmail keys** (#392, requested by 3v1n0). **Settings → System →
  Gmail keys** swaps in Gmail's single-key shortcuts: j/k move a cursor down
  the list without opening, o or Enter opens, e archives, # deletes, Shift+U
  and Shift+I mark unread and read, x selects, z undoes, and g then i, s, t,
  d, a or c goes to Inbox, Starred, Sent, Drafts, Archive or Contacts.
- **Fixed: l, w and b did nothing useful** (#392). l now puts the keyboard in
  the open message, w and b step through the conversation's cards, opening a
  folded one, and the single-key shortcuts keep working after a click in the
  message. x selected no row from the keyboard.
- **Added: a command palette** (#399, requested by 3v1n0). **Ctrl+K** opens a
  search over the actions that apply to the open mail, the views, every
  account's folders and the tags; Enter runs the one picked.
- **Added: Unsubscribe can delete what the list sent** (#407, requested by
  zachrdavis). The unsubscribe dialog offers to move the mail already
  received from the same address to Trash; off unless ticked, and undoable.
- **Added: .eml files open in Hylki** (#398, requested by 3v1n0). A message
  file opened from GNOME Files or the command line, or with **Open Message
  File…** in the command palette, shows in a window of its own instead of
  being attached to a new message. **Save as File…** on a message's
  right-click menu and its card saves it whole as a `.eml`.
- **Added: Outlook .msg files open in Hylki** (#398). They show like a
  `.eml`: the server's headers when Outlook kept them, else the sender,
  recipients, subject and date from the file, with the text, attachments and
  inline pictures. A body kept only as RTF is not read.
- **Added: old list mail can leave the Inbox on its own** (#407). Each IMAP
  or JMAP account's **Move list mail to Trash**, under Syncing, moves Inbox
  mail with an unsubscribe link older than 30, 60, 90 or 180 days to the
  Trash at each sync, starred mail excepted. Off unless chosen.
- **Added: Settings → System → Storage** (#394, requested by somepaulo). It
  shows what downloaded messages and attachments take up, removes them on
  request, and **Keep downloaded mail** removes those older than a year, 90
  days or 30 days. The message list and search are unaffected.
- **Added: Settings → System → Renderer** (#403, requested by narcarsiss).
  Automatic, Vulkan, OpenGL or Software, for older graphics hardware where
  Vulkan is incomplete; applies at the next start.
- **Fixed: choosing an MP3 as the new-mail sound crashed Hylki** (#397,
  reported by JavierLopezBravo). An MP3 that starts with an ID3v2 tag made
  GStreamer abort the app when the sound was chosen, previewed or played for
  new mail. The tag is taken off when the file is copied in, and off a sound
  chosen with an earlier version before it next plays.
- **Fixed: docs on X11 showed Hylki twice** (#402, reported by narcarsiss).
  The window's class was `hylki` while the launcher names the app ID, so a
  pinned launcher and the open window did not group. Wayland was not affected.
- **Fixed: new mail landed just above the top of the list** (#400, reported
  by yioannides). A list read from the very top now stays at the top when a
  message arrives; scrolled down, it keeps its place.
- **Fixed: Edit as New added a second signature** (#385, reported by
  urkos101). The copy keeps the signature it already has. **Insert
  Signature**, a button beside Translate at the end of the formatting row,
  puts the account's signature at the cursor; right-click it to put the
  signature before or after the text.
- **Fixed: an opened conversation showed your own replies with "Show your own
  replies in the message list" off** (#388, reported by amadeusp). Mail sent
  from your addresses now nests under a conversation only when the setting is
  on; received mail filed in other folders still does.
- **Fixed: saving a signature emptied the list and the reader** (#382,
  reported by urkos101). Changing an account's signature, color, emoji,
  picture, Gravatar switch, label or place in the unified section no longer
  reconnects every account.
- **Fixed: removing an account showed its mail under the next one.** The
  accounts after a removed one keep their own folders and mail.
- **Changed: the documentation gives the mail cache's real location**,
  `~/.local/share/hylki/cache.db`.

## 1.44.0-beta.2 — 2026-10-10

The second beta previewing 1.44.0.

- **Fixed: an empty search closed when its folder scope was clicked**
  (PR #383 by Fabio Rotondo). The search closed as soon as it lost focus
  while empty, so the All folders picker beside it could not be opened. It
  now stays open while focus moves within its own row; Find in Message
  behaves the same.
- **Added: tagged messages can tint their row** (PR #383 by Fabio Rotondo).
  **Settings → Message List → Tint tagged messages** washes the row of a
  tagged message with its first tag's color; on unless switched off.
- **Added: clicking the unread dot marks a message read** (PR #380 by Fabio
  Rotondo), without selecting or opening it.
- **Added: one message can be drawn light or dark** (PR #386 by Fabio
  Rotondo). With **Settings → Reading → Light / Dark Mode switch** on, a
  switch beside Reader View draws the message on screen in the other
  scheme, for that message alone, until Hylki is closed; off by default.
- **Added: a Hylki address book, and importing vCard files** (PR #379 by
  Fabio Rotondo). A book called **Hylki** sits beside the ones Evolution
  Data Server keeps, so the Contacts view works without GNOME or EDS. Its
  contacts are created, edited and deleted like any other, and their
  addresses and photos feed suggestions and avatars. **Import contacts…** in
  the Contacts view reads `.vcf` files (vCard 2.1, 3.0 or 4.0) into it;
  importing a file twice updates its contacts instead of adding them again.
  The book is `local_contacts.db` in Hylki's data folder, apart from the
  mail cache. In the Contacts view, Delete asks to delete the contact shown.
- **Fixed: confirming a contact's deletion could delete another one**, when
  the list was re-read while the dialog was open. The dialog now names the
  contact it deletes rather than its place in the list.
- **Added: filters on whether the sender is in Contacts** (PR #384 by Fabio
  Rotondo). **Sender is in Contacts** and **Sender is not in Contacts** look
  the address up in the Evolution Data Server books and the Hylki book,
  leaving out the books that collect addresses from mail. While a book
  cannot be read, neither matches. An older Hylki reads these conditions as
  an empty From address match instead of losing every rule.
- **Fixed: closing a menu in the message list scrolled it to the top**,
  tagging from the right-click menu included. Focus went back to the list
  as a whole, which moved to its first row; it now goes back to the row it
  came from, and the list stays where it was scrolled.
- **Fixed: tags came and went in the Tags view**, most of all for iCloud.
  The keyword check that runs with a tag view open trusted the server's
  search, which on iCloud lags behind the tags just set, and took them off
  until the folder's next sync put them back. Where the search and the
  index disagree, the message's own flags now decide. A folder list fetched
  just before a tag reached the server no longer takes it off the row.
- **Added: the Hylki address book is easier to find and manage.** A menu
  above the Contacts list shows every address book or one of them, the
  Hylki Address Book included. A new contact's form has an **Address book**
  row that picks where it is saved. **Settings → Contacts** shows how many
  contacts the Hylki book holds, imports and exports vCard files, deletes
  them all, and sets the default book for new contacts.
- **Changed: account circles are ringed in the account's color**, as the
  message list's avatars are in All Inboxes: in the sidebar's account
  headers and the rows under All Inboxes, in Settings → Mail Accounts and
  in the account editor's preview. A picture or Gravatar covered the color
  the circle otherwise shows. The ring stands a pixel off the circle, so
  every account looks the same, picture or not.
- **Fixed: the view on screen stayed empty after saving an account.**
  Saving reconnects every account, which let go of the folder or view
  shown while the sidebar still showed it selected, so it came back only
  after clicking elsewhere and back. The sidebar now picks it again, by the
  account's address, once that account has listed its folders, and falls
  back to the usual first view if it does not within a few seconds.
- **Fixed: switching folders paused the window** (#401, reported by
  rzeigler). With thousands of messages in a folder, opening another one
  held everything, the sidebar's highlight and the refresh spinner included,
  for a third to half a second: the message list threw away its rows and
  built new ones. It now hands the rows it has to the new folder, the
  highlight moves at once, and the list follows a frame later.
- **Translations:** Portuguese for Portugal and Brazil (PR #393 by Paulo
  Fino), Spanish (PR #387 by Daniel Miguel) and French (PR #405 by
  frenchy82) brought up to date.

## 1.44.0-beta.1 — 2026-10-09

The first beta previewing 1.44.0.

- **Added: the new-mail sound while Hylki is in front** (#337, reported by
  yioannides). Like the notification, the sound came only while the window
  was in the background or closed, as GNOME shows no notification for the
  app in front. **Settings → General → Also play while Hylki is in front**
  plays it then as well, without a notification; off by default.

## 1.43.2-beta.1 — 2026-10-09

The first beta previewing 1.43.2.

- **Changed: the exported log records what the new-mail sound did** (#337):
  playing, ready, finished, skipped because the previous one was still
  playing, switched off, or held back by Do Not Disturb. A sound that still
  says it is playing after ten seconds no longer silences the ones after it.

## 1.43.1 — 2026-10-09

The new-mail sound plays whatever alert sound GNOME is set to.

- **Fixed: the new-mail sound did not play** (#337, reported by yioannides)
  when GNOME's own alert sound was set to None in Settings → Sound, although
  the Play button in Hylki's Settings did. The sound now follows Hylki's own
  switch alone; in a native install it still stays silent while Do Not
  Disturb is on. `HYLKI_SHOWCASE_NOTIFY[=<seconds>]` posts the new-mail
  notification on a timer, for trying the sound and the buttons without
  waiting for mail.

## 1.43.1-beta.1 — 2026-10-09

The first beta previewing 1.43.1.

- **Fixed: the new-mail sound did not play** (#337, reported by yioannides)
  when GNOME's own alert sound was set to None in Settings → Sound, although
  the Play button in Hylki's Settings did. The sound now follows Hylki's own
  switch alone; in a native install it still stays silent while Do Not
  Disturb is on. `HYLKI_SHOWCASE_NOTIFY[=<seconds>]` posts the new-mail
  notification on a timer, for trying the sound and the buttons without
  waiting for mail.

## 1.43.0 — 2026-10-08

Everything from 1.43.0-beta.1 to 1.43.0-beta.7: Microsoft accounts without
GNOME Online Accounts, templates, Favorites, a single-line message list,
translating messages, folding messages in a conversation, more formatting
tools, Fastmail and other JMAP servers, printing with page numbers, and
right-to-left layout. The RPM now updates through dnf. Russian is complete.

- **Added: RPM updates through dnf.** The RPM installs
  `/etc/yum.repos.d/hylki.repo`, the signed dnf repository on
  hylki.hyprlab.co, so an RPM installed from a download updates with the rest
  of the system, in GNOME Software or with `dnf upgrade`. The repository can
  also be added on its own; see docs/INSTALLING.md. Betas come as RPMs too,
  from a beta dnf repository that every RPM carries switched off
  (`sudo dnf config-manager setopt hylki-beta.enabled=1` turns it on).
- **Added: Microsoft sign-in on a managed device** (#329, requested by
  erenoglu). Where an organization's Conditional Access lets only a managed
  device sign in, Hylki asks Microsoft's identity broker
  (`microsoft-identity-broker`, or Himmelblau) for a device sign-in cookie,
  as Evolution does, and sends it with the sign-in window and with every
  token refresh. The broker's account is the one with the account's address.
  Without a broker, sign-in is unchanged.
- **Added: spell checking in several languages at once** (#365, requested
  by amadeusp). **Settings → Composing → Languages** has a switch for the
  system language and one for each installed dictionary, in place of the
  single language list, and any number can be on. A word in the subject or
  the body is underlined only when none of the chosen dictionaries knows it.
  The body's right-click menu has a **Spelling Language** submenu with the
  same choices, which changes the setting for every open composer. A
  language without its own dictionary uses another of the same language, or
  is left out; a word added to the spell checker goes into the first
  language's word list.
- **Added: Favorites** (#367, requested by eirinn1975). **Add to
  Favorites** in a folder's right-click menu lists it in a Favorites row at
  the top of the sidebar, under Inboxes, whichever account it belongs to.
  Favorites keep the order they were added in, show unread counts and
  open or close from their row; **Remove from Favorites** takes one out. The
  row shows with a single account too. A folder renamed in Hylki stays a
  favorite; one deleted leaves the list.
- **Added: Junk and Trash in the unified section** (#369, requested by
  amadeusp). **Settings → Sidebar → Unified** has a switch for each, off
  until switched on, along with their unread counts and the icon rail's
  fold-up. In the combined lists **Not Spam** and **Move to Inbox** send
  each message to its own account's Inbox and Delete in Trash deletes for
  good, as in an account's own folders. Each account's row beneath has
  **Empty Junk…** or **Empty Trash…** in its right-click menu.
- **Fixed: accounts failed to sign in until Hylki restarted when the
  keyring did not answer at login** (#375, reported by Michael-Zebratrix).
  A keyring that was locked or still starting when Hylki read an account's
  password left the account signing in with an empty one, which the server
  refused as a wrong password, for the rest of the session. Hylki now reads
  the keyring again at every sign-in until it answers, sends no sign-in
  without the password, and says the keyring could not be read instead of
  reporting a failed login. IMAP, POP3, JMAP and sending are all covered.
- **Fixed: the window stayed left to right in Persian and other
  right-to-left languages** (#366, reported by OmidAmirkhani). GTK takes
  the direction from its own translations, which the Flatpak runtime often
  lacks, and a language chosen in Settings never reached them. The window
  now follows the interface language: Arabic, Persian, Hebrew, Urdu and the
  other right-to-left languages lay it out from the right, sidebar, list,
  reader headers and composer included. Messages take the direction of
  their own text whatever the interface language, unless the sender set
  one; plain text, the Reader View and the composer decide it paragraph by
  paragraph, so Persian and English mixed in one message both read right.
  The interface text stays in English until Hylki is translated into
  Persian.
- **Fixed: a message could be lost to an address that cannot be sent to**
  (#368, reported by martin-ribot). **Send** now checks every address in
  To, Cc, Bcc and Reply-To first, and an address that is not one keeps the
  composer open with its field marked and the address named. Invisible
  characters pasted along with an address (zero-width spaces, direction
  marks, no-break spaces) are taken out of it, and the field shows the
  result. A recipient the server refuses brings the message back in a
  composer to be fixed, where before it went to the Outbox and failed again
  on every retry.
- **Fixed: Exchange accounts from Online Accounts failed with "No address
  associated with hostname"** (#316, reported by wil-m). Hylki can't use
  Exchange (EWS) accounts, which have no IMAP server: the welcome window no
  longer offers them for import, as Settings already didn't, and one
  imported before now says what to do instead.
- **Fixed: Microsoft 365 accounts showed an "Instant new mail (IMAP push)"
  setting** (#329, reported by erenoglu). Microsoft 365 has no push and
  checks at the fetch interval, so the row is gone from those accounts and
  from POP3 ones, and is now called "Instant new mail (push)", since JMAP
  accounts use it too.
- **Fixed: opening a message could wait behind background syncing** (#370,
  by Salem Sayed Abdel Gawad). A body that is not cached yet no longer waits
  for folder syncs, body prefetch, search indexing or unread counts that
  were already running: they stop for it, reconnect and pick up where they
  left off, though never ahead of a move or flag change still queued.
  Connecting and refreshing list folders with their cached counts and
  re-count them afterwards, in place of a STATUS command per folder first.
  Conversation badges are read from the cache on a connection of their own,
  and reading bodies from the mailbox already selected skips a SELECT each.
- **Added: templates** (#360, requested by amadeusp). A Templates folder is
  now a special folder like Drafts and Sent: found by its name, or chosen
  under **Special Folders** in the account's settings, and listed after
  Drafts with its own icon. **Save as Template**, beside **Save Draft** in
  the composer, keeps a copy of the message there as read mail rather than
  a draft, and makes the folder if the account has none. A template in the
  reader has a banner with **Use Template**, which starts a new message from
  a copy of it (as a double-click on it in the list does), and **Edit
  Template**, which opens the template itself to change and save back.
  **New Message from Template…**, in an arrow at the end of **New Message**
  like the one beside **Send**, on its right-click menu, or Ctrl+Shift+N,
  picks one from every account. Templates are left out of
  conversations, filters and the attachment gallery. Microsoft 365 has no
  Templates folder of its own: one is made, and a template saved there is
  moved in from Drafts.
- **Added: page numbers, the date printed and a wider left margin on
  printed mail** (#359, requested by rsx-xp). **Settings → Reading →
  Printing** puts "Page 2 of 5" (on by default) and the date and time of
  printing at the foot of every page, and can widen the left margin to
  25 mm for hole punching. Pages now have a 15 mm margin all round, where
  they had the paper's quarter inch. Hylki makes the PDF itself and adds
  the footer to it, so the preview shows each page exactly as it will
  print, footer and margins included, and Save as PDF saves that file.
- **Added: printing from a message's own window** (#359). The window has
  the printer button for the preview, and the right-click menu in any
  message, in the main window or its own, offers **Print Preview** and
  **Print…**. Ctrl+Shift+P in a message's own window opened no preview;
  it now does.
- **Changed: a message's own window has the reader's toolbar and
  attachment drawer.** The toolbar shows the same buttons in the order
  **Settings → Appearance → Toolbar** gives them, Tags, Read/Unread, Move
  To and Find among them, and folds its right-hand group into a ⋯ menu when
  the window is narrow. Add sender to Contacts and View Source left the
  toolbar for the right-click menu, which already had them, and the subject
  is no longer repeated in the window's header. The attachments button and
  its list are gone: the files are in the drawer under the message, and on
  the cards when those are on, for every message of a conversation, with
  the same full-window preview for images and PDFs. Changes to the toolbar
  and to the attachment settings reach open windows at once.
- **Fixed: Reader View switched on in a message's own window switched it
  on in the main window too.** The window's switch now changes that window
  alone, and the remembered choice is left as it was.
- **Changed: a message card's ⋯ opens the message's menu by default.**
  **Settings → Reading → Message card actions palette as a menu** is on
  for new installs; an existing install keeps its setting.
- **Fixed: a message could print as thousands of blank pages** where the
  desktop sets no font resolution (no settings portal or XSettings).

- **Added: more formatting tools in the composer** (#358, requested by
  urkos101). A chevron at the end of the formatting toolbar shows paragraph
  styles (headings and preformatted text), fonts, text and highlight colors,
  indent and outdent (which nest list items), and buttons for emoji and
  pictures. **Settings → Composing → Formatting toolbar** says whether a new
  message starts with them shown or, the default, hidden; the tools that
  are always there keep to what Markdown can say. Quote has a quote-mark
  icon of its own, and the toolbar wraps onto a second row in a narrow
  composer. An indented paragraph is not mistaken for a quote, in the
  composer, in the reader or in the plain-text part.
- **Changed: the Keyboard Shortcuts list names every shortcut.** It gains
  the emoji chooser (Ctrl+. or Ctrl+;), Shift+Return, bold, italic and
  underline, Ctrl+F, Delete in the list, Ctrl+P, and the attachment drawer's
  and gallery's keys, in new Writing and Attachments sections. Its note on
  single-key shortcuts now points to Settings → System, where the switch is.
- **Added: a JMAP account's server identities are listed in its settings**
  (#346, suggested by pdf). Under Send-as aliases, read-only: they are
  changed where the server keeps them, such as its webmail.
- **Added: Fastmail over JMAP, and any JMAP server** (#356, requested by
  Y4LIT). The Provider list has a Fastmail (JMAP) entry, which fills in
  Fastmail's session URL and signs in with an API token, and a JMAP Server
  entry, marked by a red JMAP tile like the IMAP and OAuth ones, for servers
  other than Fastmail and Stalwart. A JMAP account can sign in with a bearer
  token in place of its username and password, and its server can be given
  as the full URL of its session resource.
- **Fixed: the window stopped responding for about twenty seconds after
  start** (#316, reported by wil-m). A GnuPG keyring lock left behind by a
  gpg or keyboxd that had stopped serving it makes every gpg call wait about
  ten seconds and then fail. The hidden Settings window read the keyring at
  startup, and an account's settings did each time they opened, on the
  thread that draws the window. All of Hylki's own gpg calls now run in the
  background, and the log says when gpg waited on a lock.
- **Fixed: opening a reply showed your own sent original at the top**
  (#351, reported by amadeusp). The reply was shown alone first, and when
  the original joined from Sent the conversation stayed scrolled to the
  top. It now opens on the first unread or newest message, as a
  conversation opened whole does. The row's conversation count is also
  asked for again when it missed a part, after its conversation was
  regrouped or when the reader finds more than the row knew of.
- **Fixed: the dock badge lost the unread count after the screen was
  locked** (#353, PR #354 by Isaac). Ubuntu Dock and Dash to Dock start
  afresh at every unlock and show the notification count until an app sends
  its own again, and Hylki skipped sending a count it had sent before. It
  now sends it again whenever the dock comes back, and on wake, on Refresh
  and when the window is focused.
- **Fixed: All Archive, and other combined views of very large folders,
  froze the window** until the desktop offered to force quit. Every
  account's answer, and every batch a slow one sent, regrouped the whole
  view on the spot, tens of thousands of messages each time, one after
  another. Now:
  - The newest messages go on screen at once.
  - Conversations are worked out on a background thread, and the whole
    list follows.
  - Answers that arrive close together are merged once, and an account still
    catching up can trigger a merge only every few seconds.
  - A long list puts its rows on screen a screenful at a time, adding more
    as it is scrolled toward the end.
- **Added: messages being written are saved to Drafts as you go** (#340,
  reported by 7system7). Every 30 seconds while it changes, a message is
  saved to the Drafts folder in place of its last copy, with the composer
  left open. Discarding a new message removes its copy. A save that fails is
  tried again quietly.
- **Changed: folders inside the Inbox are listed under it** (#345, suggested
  by bstegmaier75). On a server that keeps some folders inside the Inbox
  (`INBOX.Ablage`) and others beside it, the ones inside are now under the
  Inbox row, which folds them away with its arrow, as Roundcube and Apple
  Mail show them. Before, they were mixed in with the other folders. A
  server that keeps every folder inside the Inbox is unchanged.
- **Added: unread counts can mark only new mail** (#343, suggested by pdf).
  With Settings → Sidebar → Highlight only new unread mail on (it is off by
  default), a folder's count is in the accent color only while mail has come
  in since the folder was last looked at, and grey once it has been, as in
  Thunderbird. The account circle, All Inboxes and the unified rows follow
  the folders they count.
- **Added: Microsoft accounts can sign in with another app registration**
  (#329, suggested by erenoglu). An Advanced row on a Microsoft account's
  page takes a client ID, a tenant, scopes and a redirect URI, so an
  organization that has approved another mail app, such as Evolution, can
  sign in with that registration. A redirect that is not a `localhost`
  address signs in in a window of Hylki's, which catches it, rather than in
  the browser.
- **Added: the From address can be typed** (#347, suggested by pdf). A pencil
  on the composer's From row turns it into text, for any name and address on
  one message without making it an alias; the message still goes through the
  account chosen. With one address, the row is under More. A reply to mail
  sent to a `+tag` address of yours starts from that address, and a draft
  saved from a typed address opens with it.
- **Added: a JMAP server's identities are offered as From addresses** (#346,
  suggested by pdf). They are read when the account connects, and a message
  is sent as the identity with its address, or a catch-all identity for its
  domain (`*@example.org`), before the first identity is used. A JMAP alias
  no longer shows SMTP settings, which JMAP does not use.
- **Added: subjects are translated, and the composer can show the original
  again** (#327, suggested by pdf). Translating a message translates its
  subject too, in the heading above it, and Show Original puts
  it back. In the composer, translating everything you wrote takes the
  subject with it, except in a reply or forward. Until the text is changed
  again, the Translate menu offers Show Original and Show Translation, which
  swap the body and subject back and forth.
- **Changed: a folded message in a conversation shows its first lines**
  (#326, suggested by pdf). Under the sender, a folded card now has as many
  lines of preview as the message list shows, set under Settings → Message
  List → Preview lines. The subject is left to the conversation's heading
  above the cards.
- **Fixed: a reopened draft lost its From address, Bcc, files and place in
  the conversation** (#350, reported by pdf). A draft opened in the composer
  was rebuilt from what the reader showed of it: the To, Cc, subject and
  text, and nothing else. It is now opened from the draft itself, so it
  comes back from the address it was written from, with its Bcc recipients,
  its attachments, its pictures in the text, and the headers that keep a
  reply in its conversation. Drafts also keep their Bcc header when saved;
  they used to lose it. Each reopening also added an empty line at the top
  (#349, reported by amadeusp), and an edited Outbox message gained a second
  signature. Neither happens now.
- **Fixed: the emoji chosen with Ctrl+. never reached the message** (#348,
  reported by amadeusp). The chooser that opened belonged to WebKitGTK, which
  drops the emoji picked in it. The composer now opens GTK's emoji chooser
  itself, at the cursor, on Ctrl+. or Ctrl+;, and types the emoji where the
  cursor was.
- **Changed: the emoji chooser opens at the cursor in every text field.** In
  the subject, the search fields and the fields in Settings, GTK pointed it at
  the middle of the field, wherever the cursor was. It now opens under the
  cursor, from Ctrl+., Ctrl+; or Insert Emoji in the field's menu.
- **Translations:** French (PRs #341 and #352 by frenchy82) and Russian (PR
  #338 by Ilya Semenkovich) brought up to date with 1.43.0-beta.2, and
  Portuguese for Portugal and Brazil (PR #357 by Paulo Fino) with
  1.43.0-beta.3 and the JMAP sign-in. Russian again (PR #371 by Ilya
  Semenkovich) with 1.43.0-beta.5, templates included. Greek (PR #377 by
  Yiannis Ioannides) and French (PR #373 by frenchy82) with 1.43.0-beta.7,
  and Russian (PR #378 by Ilya Semenkovich) with 1.43.0, now complete.
- **Fixed: Send with Hylki in GNOME Files went to the stable build when the
  beta was installed beside it.** The extension now opens the files in
  whichever Hylki is the default mail app, and the beta takes every
  selected file in one message, as the stable build does. Reinstall the
  extension from Settings → System → GNOME Files to update it.
- **Changed: the recipients button and the Unsubscribe and Translate
  buttons in a message's header are filled, without an outline** (#342,
  suggested by yioannides), as Adwaita draws buttons. Their shade follows
  the text color, so they suit light and dark themes alike.
- **Fixed: new mail sometimes did not appear until the folder was opened
  again** (#336, reported by yioannides). Mail that arrived while the
  connection was busy, marking a message read or fetching a body, was
  reported only to the command that reopened the folder before the next
  wait, and Hylki ignored it there. That command is now checked for new
  mail. An unread count that arrives while a read mark or a move is still
  on its way is set aside, as before, but the folder is now synced once
  they are stored: the count could be the only sign of new mail.
- **Fixed: Email… in GNOME Files could open no message** (#339, reported by
  frenchy82). When none of the files could be read, Hylki asked where zero
  files should go instead of opening a message; it now opens one, with the
  error beside it. File paths from the desktop's Email portal are read as
  they come, unescaped, so a name with `&` or `%` in it, or a
  `file://localhost/` URI, attaches too. A message started from files
  asks before it is closed unsaved.
- **Fixed: a message could be lost when an attachment had moved** (#340,
  reported by 7system7). Attachments are read when the message is sent, and
  the composer closed on Send. When a file had been moved or deleted, the
  send failed, the Outbox could not hold the message either, and nothing was
  kept. Send now refuses while an attached file is missing, and its chip
  shows Not found. A message that can be neither sent, queued nor saved as
  a draft opens in a composer again instead of being dropped.
- **Fixed: folders named Inbox, Sent or Drafts inside other folders took
  those roles** (#344, reported by bstegmaier75). An archive with an Inbox
  and a Sent folder for every year moved them all up with the real Inbox,
  and one of them could be watched for new mail and counted in All
  Inboxes instead of it. Only the top-level INBOX is the inbox now, and the
  other roles go by name only at the top level or directly under INBOX.
- **Added: choosing the single-line list's columns** (#334, requested by
  erenoglu). Settings → Message List → Columns shows and hides columns and
  orders them by dragging. Besides the star, sender, subject, tags,
  paperclip and date there are now Recipients, Correspondents (everyone who
  wrote in the conversation, filed in other folders included), Importance
  (from the `X-Priority`, `Importance` and `Priority` headers, or from
  Microsoft 365), Account, and Due Date, which a Microsoft 365 follow-up
  flag carries and which takes room only in a list with Microsoft 365 mail.
  The cache gains importance and due-date columns in place; mail already
  cached reads as normal importance until it is fetched again. **Column
  headings** names the columns above the list; clicking one sorts by it,
  and clicking again reverses the order. Dragging the line at a
  heading's edge resizes the name and date columns, and a double click on
  it restores the column's width. The sort menu says "Starred first" where
  it said "Flagged first". On one line the star and paperclip are smaller.
- **Fixed: mail syncing could wait forever on a silent IMAP connection**
  (#324, by Salem Sayed Abdel Gawad). Reads and writes now fail after 60
  seconds without progress, including reads inside a FETCH response, so the
  worker reconnects instead of leaving later refreshes queued behind it.
  Downloads that keep receiving data can take longer, and IMAP IDLE waits
  keep their own deadlines.
- **Fixed: the message list redrew itself on every sync** (#330, reported
  by pdf). Microsoft 365, JMAP and POP3 accounts never stored the
  preview with the rest of a message, so each sync showed the folder from
  the cache with every preview blank and then filled them in again from
  the server. On IMAP, a sync with no new mail still counted as a change
  whenever the server sent a message without a preview, because the cached
  one was kept on disk but not in the list the sync produced. Each of these
  rebuilt the list, and conversation rows forgot their size and newest
  message until they were scrolled away and back. A quiet sync now changes
  nothing, a sync with new mail redraws only the rows that changed, and
  conversation rows keep what they show while it is checked again.
- **Fixed: Microsoft accounts added with Custom OAuth would have to sign
  in again after about 90 days.** Microsoft replaces the refresh token on
  every use, and Hylki kept the first one. It now keeps the new one, and
  reuses each access token until shortly before it expires instead of
  asking for a new one for every connection.
- **Added: Microsoft accounts without GNOME Online Accounts** (#329,
  requested by erenoglu and yolaws). *Microsoft 365 / Outlook*, in the
  first-run wizard and in Settings → Mail Accounts, now signs in with
  Hylki's own Microsoft app in the browser and reads and sends mail
  through Graph. It works for personal and work accounts, including where
  GNOME Online Accounts cannot add them (GNOME 46 with personal accounts)
  or an organization refuses what it asks for. The account's name and
  address come from the sign-in. A work account whose organization has not
  approved Hylki is told where its administrator can.
- **Added: a single-line message list** (#334, requested by erenoglu).
  Settings → Message List → Layout puts each message on one line, in
  columns: the sender, the subject with the start of the text dimmed after
  it, tags, a paperclip, the conversation's size and a short date.
  Automatic does so only while the list pane is dragged wide, and goes
  back to cards when it is narrow. A conversation opened out in the list
  keeps its replies on one line too.
- **Added: translating messages** (#327, requested by pdf). Settings →
  Translation takes a DeepL, Google Cloud Translation, Microsoft Translator
  or LibreTranslate key of your own, and the A文 button in a card's actions,
  or Translate in the message's right-click menu, shows it in your language, with a banner naming the service and
  **Show Original** to switch back. What is sent is the message's text,
  without its styling, images or link addresses, and the translation is
  shown in the message's own design (in 1.43.0-beta.1 it was shown as
  Reader View; reported by pdf). Encrypted messages are never sent. **Offer to
  translate** adds a Translate button to messages in another language,
  recognised on the computer itself, so nothing is sent until it is pressed.
  In the composer, the same button beside the format chooser translates what
  you wrote, or the selection, leaving the quote and signature alone. It
  offers the language of the message you are answering first, and Ctrl+Z
  undoes it.
- **Added: Ctrl+N, Ctrl+R, Ctrl+Shift+R and Ctrl+U** (#328, requested by
  pdf). They start a new message, reply, reply to all and show the
  message's source, the keys other mail apps use for these. They work with
  single-key shortcuts switched off, and are left to the composer while
  you are writing, where Ctrl+U underlines.
- **Added: folding messages in a conversation** (#326, requested by pdf).
  A click on a message's header folds it to one line, as Proton Mail shows
  them: the sender's circle and name, then whether it is starred, sent or
  received and has files, and the day. A click on the line opens it again.
  **Settings → Conversations → Fold earlier messages** opens conversations
  with the read messages, or all of them, folded but the newest, and the
  reading pane's right-click menu has Expand All Messages and Collapse All
  Messages. Printing shows every message in full.
- **Fixed: quoted text that stayed unfolded, or could not be folded again**
  (#326, reported by pdf). The reader now finds the quote inside a message
  wrapped in one outer block, as Outlook and many templates write it, in
  Outlook desktop's header block, under an "Original Message" divider, in
  Yahoo replies, and in plain-text mail, where the trailing `>` lines and
  the "On … wrote:" line above them are folded. Once opened, the ••• button
  sits where the quote begins, so it closes it again, and opening a quote no
  longer scrolls the conversation away from it. A forward with nothing
  written above it is no longer folded down to nothing.
- **Fixed: a reply written in Markdown started on the quote's "wrote:"
  line.** The empty line above the quote was lost when the body became
  Markdown, so whatever was typed first ran into the attribution and was
  sent as one paragraph with it. The reply now opens on its own line, with a
  blank line before the quote.
- **Fixed: a notification could open the window with an empty reading
  pane** (#332, reported by yioannides). A message shown while the window
  was hidden, running in the background, could be loaded without ever
  being painted; it is now loaded again when the window comes back. Mail
  that had only just arrived when its notification was clicked, before its
  folder's list was in, is opened once the list has it, instead of the
  request being dropped.
- **Fixed: a message could stay marked unread after it was read** (#333,
  reported by yioannides). Read and star changes found their message by
  its UID alone, which repeats from folder to folder and, in the unified
  view, from account to account, so another message took the change; and a
  conversation's row counted a message from another folder that happened
  to share a UID. The new-mail notification is now withdrawn when the mail
  is read inside its conversation, read elsewhere, or when its folder has
  nothing unread, and a notification left over from an earlier run is
  withdrawn at startup. Unread counts the server sent while a read was
  being stored are asked for again once it is.
- **Updated: Hungarian,** by Laszlo Lang (#320), now complete.

## 1.43.0-beta.7 — 2026-10-07

The seventh beta previewing 1.43.0.

- **Fixed: accounts failed to sign in until Hylki restarted when the
  keyring did not answer at login** (#375, reported by Michael-Zebratrix).
  A keyring that was locked or still starting when Hylki read an account's
  password left the account signing in with an empty one, which the server
  refused as a wrong password, for the rest of the session. Hylki now reads
  the keyring again at every sign-in until it answers, sends no sign-in
  without the password, and says the keyring could not be read instead of
  reporting a failed login. IMAP, POP3, JMAP and sending are all covered.
- **Translations:** Greek (PR #377 by Yiannis Ioannides) and French (PR
  #373 by frenchy82) brought up to date.

## 1.43.0-beta.6 — 2026-10-07

The sixth beta previewing 1.43.0.

- **Added: Microsoft sign-in on a managed device** (#329, requested by
  erenoglu). Where an organization's Conditional Access lets only a managed
  device sign in, Hylki asks Microsoft's identity broker
  (`microsoft-identity-broker`, or Himmelblau) for a device sign-in cookie,
  as Evolution does, and sends it with the sign-in window and with every
  token refresh. The broker's account is the one with the account's address.
  Without a broker, sign-in is unchanged.
- **Added: spell checking in several languages at once** (#365, requested
  by amadeusp). **Settings → Composing → Languages** has a switch for the
  system language and one for each installed dictionary, in place of the
  single language list, and any number can be on. A word in the subject or
  the body is underlined only when none of the chosen dictionaries knows it.
  The body's right-click menu has a **Spelling Language** submenu with the
  same choices, which changes the setting for every open composer. A
  language without its own dictionary uses another of the same language, or
  is left out; a word added to the spell checker goes into the first
  language's word list.
- **Added: Favorites** (#367, requested by eirinn1975). **Add to
  Favorites** in a folder's right-click menu lists it in a Favorites row at
  the top of the sidebar, under Inboxes, whichever account it belongs to.
  Favorites keep the order they were added in, show unread counts and
  open or close from their row; **Remove from Favorites** takes one out. The
  row shows with a single account too. A folder renamed in Hylki stays a
  favorite; one deleted leaves the list.
- **Added: Junk and Trash in the unified section** (#369, requested by
  amadeusp). **Settings → Sidebar → Unified** has a switch for each, off
  until switched on, along with their unread counts and the icon rail's
  fold-up. In the combined lists **Not Spam** and **Move to Inbox** send
  each message to its own account's Inbox and Delete in Trash deletes for
  good, as in an account's own folders. Each account's row beneath has
  **Empty Junk…** or **Empty Trash…** in its right-click menu.
- **Fixed: the window stayed left to right in Persian and other
  right-to-left languages** (#366, reported by OmidAmirkhani). GTK takes
  the direction from its own translations, which the Flatpak runtime often
  lacks, and a language chosen in Settings never reached them. The window
  now follows the interface language: Arabic, Persian, Hebrew, Urdu and the
  other right-to-left languages lay it out from the right, sidebar, list,
  reader headers and composer included. Messages take the direction of
  their own text whatever the interface language, unless the sender set
  one; plain text, the Reader View and the composer decide it paragraph by
  paragraph, so Persian and English mixed in one message both read right.
  The interface text stays in English until Hylki is translated into
  Persian.
- **Fixed: a message could be lost to an address that cannot be sent to**
  (#368, reported by martin-ribot). **Send** now checks every address in
  To, Cc, Bcc and Reply-To first, and an address that is not one keeps the
  composer open with its field marked and the address named. Invisible
  characters pasted along with an address (zero-width spaces, direction
  marks, no-break spaces) are taken out of it, and the field shows the
  result. A recipient the server refuses brings the message back in a
  composer to be fixed, where before it went to the Outbox and failed again
  on every retry.
- **Fixed: Exchange accounts from Online Accounts failed with "No address
  associated with hostname"** (#316, reported by wil-m). Hylki can't use
  Exchange (EWS) accounts, which have no IMAP server: the welcome window no
  longer offers them for import, as Settings already didn't, and one
  imported before now says what to do instead.
- **Fixed: Microsoft 365 accounts showed an "Instant new mail (IMAP push)"
  setting** (#329, reported by erenoglu). Microsoft 365 has no push and
  checks at the fetch interval, so the row is gone from those accounts and
  from POP3 ones, and is now called "Instant new mail (push)", since JMAP
  accounts use it too.
- **Fixed: opening a message could wait behind background syncing** (#370,
  by Salem Sayed Abdel Gawad). A body that is not cached yet no longer waits
  for folder syncs, body prefetch, search indexing or unread counts that
  were already running: they stop for it, reconnect and pick up where they
  left off, though never ahead of a move or flag change still queued.
  Connecting and refreshing list folders with their cached counts and
  re-count them afterwards, in place of a STATUS command per folder first.
  Conversation badges are read from the cache on a connection of their own,
  and reading bodies from the mailbox already selected skips a SELECT each.
- **Translations:** Russian brought up to date with 1.43.0-beta.5 (PR #371
  by Ilya Semenkovich).

## 1.43.0-beta.5 — 2026-10-06

The fifth beta previewing 1.43.0.

- **Added: templates** (#360, requested by amadeusp). A Templates folder is
  now a special folder like Drafts and Sent: found by its name, or chosen
  under **Special Folders** in the account's settings, and listed after
  Drafts with its own icon. **Save as Template**, beside **Save Draft** in
  the composer, keeps a copy of the message there as read mail rather than
  a draft, and makes the folder if the account has none. A template in the
  reader has a banner with **Use Template**, which starts a new message from
  a copy of it (as a double-click on it in the list does), and **Edit
  Template**, which opens the template itself to change and save back.
  **New Message from Template…**, in an arrow at the end of **New Message**
  like the one beside **Send**, on its right-click menu, or Ctrl+Shift+N,
  picks one from every account. Templates are left out of
  conversations, filters and the attachment gallery. Microsoft 365 has no
  Templates folder of its own: one is made, and a template saved there is
  moved in from Drafts.
- **Added: page numbers, the date printed and a wider left margin on
  printed mail** (#359, requested by rsx-xp). **Settings → Reading →
  Printing** puts "Page 2 of 5" (on by default) and the date and time of
  printing at the foot of every page, and can widen the left margin to
  25 mm for hole punching. Pages now have a 15 mm margin all round, where
  they had the paper's quarter inch. Hylki makes the PDF itself and adds
  the footer to it, so the preview shows each page exactly as it will
  print, footer and margins included, and Save as PDF saves that file.
- **Added: printing from a message's own window** (#359). The window has
  the printer button for the preview, and the right-click menu in any
  message, in the main window or its own, offers **Print Preview** and
  **Print…**. Ctrl+Shift+P in a message's own window opened no preview;
  it now does.
- **Changed: a message's own window has the reader's toolbar and
  attachment drawer.** The toolbar shows the same buttons in the order
  **Settings → Appearance → Toolbar** gives them, Tags, Read/Unread, Move
  To and Find among them, and folds its right-hand group into a ⋯ menu when
  the window is narrow. Add sender to Contacts and View Source left the
  toolbar for the right-click menu, which already had them, and the subject
  is no longer repeated in the window's header. The attachments button and
  its list are gone: the files are in the drawer under the message, and on
  the cards when those are on, for every message of a conversation, with
  the same full-window preview for images and PDFs. Changes to the toolbar
  and to the attachment settings reach open windows at once.
- **Fixed: Reader View switched on in a message's own window switched it
  on in the main window too.** The window's switch now changes that window
  alone, and the remembered choice is left as it was.
- **Changed: a message card's ⋯ opens the message's menu by default.**
  **Settings → Reading → Message card actions palette as a menu** is on
  for new installs; an existing install keeps its setting.
- **Fixed: a message could print as thousands of blank pages** where the
  desktop sets no font resolution (no settings portal or XSettings).

## 1.43.0-beta.4 — 2026-10-05

The fourth beta previewing 1.43.0.

- **Fixed: the window stopped responding for about twenty seconds after
  start** (#316, reported by wil-m). A GnuPG keyring lock left behind by a
  gpg or keyboxd that had stopped serving it makes every gpg call wait about
  ten seconds and then fail. The hidden Settings window read the keyring at
  startup, and an account's settings did each time they opened, on the
  thread that draws the window. All of Hylki's own gpg calls now run in the
  background, and the log says when gpg waited on a lock.
- **Fixed: opening a reply showed your own sent original at the top**
  (#351, reported by amadeusp). The reply was shown alone first, and when
  the original joined from Sent the conversation stayed scrolled to the
  top. It now opens on the first unread or newest message, as a
  conversation opened whole does. The row's conversation count is also
  asked for again when it missed a part, after its conversation was
  regrouped or when the reader finds more than the row knew of.
- **Added: Fastmail over JMAP, and any JMAP server** (#356, requested by
  Y4LIT). The Provider list has a Fastmail (JMAP) entry, which fills in
  Fastmail's session URL and signs in with an API token, and a JMAP Server
  entry, marked by a red JMAP tile like the IMAP and OAuth ones, for servers
  other than Fastmail and Stalwart. A JMAP account can sign in with a bearer
  token in place of its username and password, and its server can be given
  as the full URL of its session resource.
- **Added: a JMAP account's server identities are listed in its settings**
  (#346, suggested by pdf). Under Send-as aliases, read-only: they are
  changed where the server keeps them, such as its webmail.
- **Added: more formatting tools in the composer** (#358, requested by
  urkos101). A chevron at the end of the formatting toolbar shows paragraph
  styles (headings and preformatted text), fonts, text and highlight colors,
  indent and outdent (which nest list items), and buttons for emoji and
  pictures. **Settings → Composing → Formatting toolbar** says whether a new
  message starts with them shown or, the default, hidden; the tools that
  are always there keep to what Markdown can say. Quote has a quote-mark
  icon of its own, and the toolbar wraps onto a second row in a narrow
  composer. An indented paragraph is not mistaken for a quote, in the
  composer, in the reader or in the plain-text part.
- **Changed: the Keyboard Shortcuts list names every shortcut.** It gains
  the emoji chooser (Ctrl+. or Ctrl+;), Shift+Return, bold, italic and
  underline, Ctrl+F, Delete in the list, Ctrl+P, and the attachment drawer's
  and gallery's keys, in new Writing and Attachments sections. Its note on
  single-key shortcuts now points to Settings → System, where the switch is.
- **Translations:** Portuguese for Portugal and Brazil (PR #357 by Paulo
  Fino) brought up to date.

## 1.43.0-beta.3 — 2026-10-05

The third beta previewing 1.43.0.

- **Fixed: the dock badge lost the unread count after the screen was
  locked** (#353, PR #354 by Isaac). Ubuntu Dock and Dash to Dock start
  afresh at every unlock and show the notification count until an app sends
  its own again, and Hylki skipped sending a count it had sent before. It
  now sends it again whenever the dock comes back, and on wake, on Refresh
  and when the window is focused.
- **Fixed: All Archive, and other combined views of very large folders,
  froze the window** until the desktop offered to force quit. Every
  account's answer, and every batch a slow one sent, regrouped the whole
  view on the spot, tens of thousands of messages each time, one after
  another. Now:
  - The newest messages go on screen at once.
  - Conversations are worked out on a background thread, and the whole
    list follows.
  - Answers that arrive close together are merged once, and an account still
    catching up can trigger a merge only every few seconds.
  - A long list puts its rows on screen a screenful at a time, adding more
    as it is scrolled toward the end.
- **Added: messages being written are saved to Drafts as you go** (#340,
  reported by 7system7). Every 30 seconds while it changes, a message is
  saved to the Drafts folder in place of its last copy, with the composer
  left open. Discarding a new message removes its copy. A save that fails is
  tried again quietly.
- **Changed: folders inside the Inbox are listed under it** (#345, suggested
  by bstegmaier75). On a server that keeps some folders inside the Inbox
  (`INBOX.Ablage`) and others beside it, the ones inside are now under the
  Inbox row, which folds them away with its arrow, as Roundcube and Apple
  Mail show them. Before, they were mixed in with the other folders. A
  server that keeps every folder inside the Inbox is unchanged.
- **Added: unread counts can mark only new mail** (#343, suggested by pdf).
  With Settings → Sidebar → Highlight only new unread mail on (it is off by
  default), a folder's count is in the accent color only while mail has come
  in since the folder was last looked at, and grey once it has been, as in
  Thunderbird. The account circle, All Inboxes and the unified rows follow
  the folders they count.
- **Added: Microsoft accounts can sign in with another app registration**
  (#329, suggested by erenoglu). An Advanced row on a Microsoft account's
  page takes a client ID, a tenant, scopes and a redirect URI, so an
  organization that has approved another mail app, such as Evolution, can
  sign in with that registration. A redirect that is not a `localhost`
  address signs in in a window of Hylki's, which catches it, rather than in
  the browser.
- **Added: the From address can be typed** (#347, suggested by pdf). A pencil
  on the composer's From row turns it into text, for any name and address on
  one message without making it an alias; the message still goes through the
  account chosen. With one address, the row is under More. A reply to mail
  sent to a `+tag` address of yours starts from that address, and a draft
  saved from a typed address opens with it.
- **Added: a JMAP server's identities are offered as From addresses** (#346,
  suggested by pdf). They are read when the account connects, and a message
  is sent as the identity with its address, or a catch-all identity for its
  domain (`*@example.org`), before the first identity is used. A JMAP alias
  no longer shows SMTP settings, which JMAP does not use.
- **Added: subjects are translated, and the composer can show the original
  again** (#327, suggested by pdf). Translating a message translates its
  subject too, in the heading above it, and Show Original puts
  it back. In the composer, translating everything you wrote takes the
  subject with it, except in a reply or forward. Until the text is changed
  again, the Translate menu offers Show Original and Show Translation, which
  swap the body and subject back and forth.
- **Changed: a folded message in a conversation shows its first lines**
  (#326, suggested by pdf). Under the sender, a folded card now has as many
  lines of preview as the message list shows, set under Settings → Message
  List → Preview lines. The subject is left to the conversation's heading
  above the cards.
- **Fixed: a reopened draft lost its From address, Bcc, files and place in
  the conversation** (#350, reported by pdf). A draft opened in the composer
  was rebuilt from what the reader showed of it: the To, Cc, subject and
  text, and nothing else. It is now opened from the draft itself, so it
  comes back from the address it was written from, with its Bcc recipients,
  its attachments, its pictures in the text, and the headers that keep a
  reply in its conversation. Drafts also keep their Bcc header when saved;
  they used to lose it. Each reopening also added an empty line at the top
  (#349, reported by amadeusp), and an edited Outbox message gained a second
  signature. Neither happens now.
- **Fixed: the emoji chosen with Ctrl+. never reached the message** (#348,
  reported by amadeusp). The chooser that opened belonged to WebKitGTK, which
  drops the emoji picked in it. The composer now opens GTK's emoji chooser
  itself, at the cursor, on Ctrl+. or Ctrl+;, and types the emoji where the
  cursor was.
- **Changed: the emoji chooser opens at the cursor in every text field.** In
  the subject, the search fields and the fields in Settings, GTK pointed it at
  the middle of the field, wherever the cursor was. It now opens under the
  cursor, from Ctrl+., Ctrl+; or Insert Emoji in the field's menu.
- **Translations:** French brought up to date (PR #352 by frenchy82).

## 1.43.0-beta.2 — 2026-10-03

The second beta previewing 1.43.0.

- **Added: choosing the single-line list's columns** (#334, requested by
  erenoglu). Settings → Message List → Columns shows and hides columns and
  orders them by dragging. Besides the star, sender, subject, tags,
  paperclip and date there are now Recipients, Correspondents (everyone who
  wrote in the conversation, filed in other folders included), Importance
  (from the `X-Priority`, `Importance` and `Priority` headers, or from
  Microsoft 365), Account, and Due Date, which a Microsoft 365 follow-up
  flag carries and which takes room only in a list with Microsoft 365 mail.
  The cache gains importance and due-date columns in place; mail already
  cached reads as normal importance until it is fetched again. **Column
  headings** names the columns above the list; clicking one sorts by it,
  and clicking again reverses the order. Dragging the line at a
  heading's edge resizes the name and date columns, and a double click on
  it restores the column's width. The sort menu says "Starred first" where
  it said "Flagged first". On one line the star and paperclip are smaller.
- **Fixed: a message could be lost when an attachment had moved** (#340,
  reported by 7system7). Attachments are read when the message is sent, and
  the composer closed on Send. When a file had been moved or deleted, the
  send failed, the Outbox could not hold the message either, and nothing was
  kept. Send now refuses while an attached file is missing, and its chip
  shows Not found. A message that can be neither sent, queued nor saved as
  a draft opens in a composer again instead of being dropped.
- **Fixed: new mail sometimes did not appear until the folder was opened
  again** (#336, reported by yioannides). Mail that arrived while the
  connection was busy, marking a message read or fetching a body, was
  reported only to the command that reopened the folder before the next
  wait, and Hylki ignored it there. That command is now checked for new
  mail. An unread count that arrives while a read mark or a move is still
  on its way is set aside, as before, but the folder is now synced once
  they are stored: the count could be the only sign of new mail.
- **Fixed: folders named Inbox, Sent or Drafts inside other folders took
  those roles** (#344, reported by bstegmaier75). An archive with an Inbox
  and a Sent folder for every year moved them all up with the real Inbox,
  and one of them could be watched for new mail and counted in All
  Inboxes instead of it. Only the top-level INBOX is the inbox now, and the
  other roles go by name only at the top level or directly under INBOX.
- **Fixed: Email… in GNOME Files could open no message** (#339, reported by
  frenchy82). When none of the files could be read, Hylki asked where zero
  files should go instead of opening a message; it now opens one, with the
  error beside it. File paths from the desktop's Email portal are read as
  they come, unescaped, so a name with `&` or `%` in it, or a
  `file://localhost/` URI, attaches too. A message started from files
  asks before it is closed unsaved.
- **Fixed: a translated message lost its design** (#327, reported by pdf).
  Translation sent the message as Reader View shows it and showed the
  result that way, so styled mail came back plain. The text is now sent a
  paragraph or a cell at a time, with its bold, italics and links but
  without the sender's styling, images or link addresses, and the
  translation is put back where the text was. A plain-text message is still
  shown as Reader View shows it.
- **Fixed: Send with Hylki in GNOME Files went to the stable build when the
  beta was installed beside it.** The extension now opens the files in
  whichever Hylki is the default mail app, and the beta takes every
  selected file in one message, as the stable build does. Reinstall the
  extension from Settings → System → GNOME Files to update it.
- **Changed: the recipients button and the Unsubscribe and Translate
  buttons in a message's header are filled, without an outline** (#342,
  suggested by yioannides), as Adwaita draws buttons. Their shade follows
  the text color, so they suit light and dark themes alike.
- **Translations:** French (PR #341 by frenchy82) and Russian (PR #338 by
  Ilya Semenkovich) brought up to date with 1.43.0-beta.1.

## 1.43.0-beta.1 — 2026-10-02

The first beta previewing 1.43.0, with what main has gained since 1.42.0.

- **Fixed: mail syncing could wait forever on a silent IMAP connection**
  (#324, by Salem Sayed Abdel Gawad). Reads and writes now fail after 60
  seconds without progress, including reads inside a FETCH response, so the
  worker reconnects instead of leaving later refreshes queued behind it.
  Downloads that keep receiving data can take longer, and IMAP IDLE waits
  keep their own deadlines.
- **Fixed: the message list redrew itself on every sync** (#330, reported
  by pdf). Microsoft 365, JMAP and POP3 accounts never stored the
  preview with the rest of a message, so each sync showed the folder from
  the cache with every preview blank and then filled them in again from
  the server. On IMAP, a sync with no new mail still counted as a change
  whenever the server sent a message without a preview, because the cached
  one was kept on disk but not in the list the sync produced. Each of these
  rebuilt the list, and conversation rows forgot their size and newest
  message until they were scrolled away and back. A quiet sync now changes
  nothing, a sync with new mail redraws only the rows that changed, and
  conversation rows keep what they show while it is checked again.
- **Fixed: Microsoft accounts added with Custom OAuth would have to sign
  in again after about 90 days.** Microsoft replaces the refresh token on
  every use, and Hylki kept the first one. It now keeps the new one, and
  reuses each access token until shortly before it expires instead of
  asking for a new one for every connection.
- **Added: Microsoft accounts without GNOME Online Accounts** (#329,
  requested by erenoglu and yolaws). *Microsoft 365 / Outlook*, in the
  first-run wizard and in Settings → Mail Accounts, now signs in with
  Hylki's own Microsoft app in the browser and reads and sends mail
  through Graph. It works for personal and work accounts, including where
  GNOME Online Accounts cannot add them (GNOME 46 with personal accounts)
  or an organization refuses what it asks for. The account's name and
  address come from the sign-in. A work account whose organization has not
  approved Hylki is told where its administrator can.
- **Added: a single-line message list** (#334, requested by erenoglu).
  Settings → Message List → Layout puts each message on one line, in
  columns: the sender, the subject with the start of the text dimmed after
  it, tags, a paperclip, the conversation's size and a short date.
  Automatic does so only while the list pane is dragged wide, and goes
  back to cards when it is narrow. A conversation opened out in the list
  keeps its replies on one line too.
- **Added: translating messages** (#327, requested by pdf). Settings →
  Translation takes a DeepL, Google Cloud Translation, Microsoft Translator
  or LibreTranslate key of your own, and the A文 button in a card's actions,
  or Translate in the message's right-click menu, shows it in your language, with a banner naming the service and
  **Show Original** to switch back. What is sent is the message as Reader
  View shows it, and encrypted messages are never sent. **Offer to
  translate** adds a Translate button to messages in another language,
  recognised on the computer itself, so nothing is sent until it is pressed.
  In the composer, the same button beside the format chooser translates what
  you wrote, or the selection, leaving the quote and signature alone. It
  offers the language of the message you are answering first, and Ctrl+Z
  undoes it.
- **Added: Ctrl+N, Ctrl+R, Ctrl+Shift+R and Ctrl+U** (#328, requested by
  pdf). They start a new message, reply, reply to all and show the
  message's source, the keys other mail apps use for these. They work with
  single-key shortcuts switched off, and are left to the composer while
  you are writing, where Ctrl+U underlines.
- **Added: folding messages in a conversation** (#326, requested by pdf).
  A click on a message's header folds it to one line, as Proton Mail shows
  them: the sender's circle and name, then whether it is starred, sent or
  received and has files, and the day. A click on the line opens it again.
  **Settings → Conversations → Fold earlier messages** opens conversations
  with the read messages, or all of them, folded but the newest, and the
  reading pane's right-click menu has Expand All Messages and Collapse All
  Messages. Printing shows every message in full.
- **Fixed: quoted text that stayed unfolded, or could not be folded again**
  (#326, reported by pdf). The reader now finds the quote inside a message
  wrapped in one outer block, as Outlook and many templates write it, in
  Outlook desktop's header block, under an "Original Message" divider, in
  Yahoo replies, and in plain-text mail, where the trailing `>` lines and
  the "On … wrote:" line above them are folded. Once opened, the ••• button
  sits where the quote begins, so it closes it again, and opening a quote no
  longer scrolls the conversation away from it. A forward with nothing
  written above it is no longer folded down to nothing.
- **Fixed: a reply written in Markdown started on the quote's "wrote:"
  line.** The empty line above the quote was lost when the body became
  Markdown, so whatever was typed first ran into the attribution and was
  sent as one paragraph with it. The reply now opens on its own line, with a
  blank line before the quote.
- **Fixed: a notification could open the window with an empty reading
  pane** (#332, reported by yioannides). A message shown while the window
  was hidden, running in the background, could be loaded without ever
  being painted; it is now loaded again when the window comes back. Mail
  that had only just arrived when its notification was clicked, before its
  folder's list was in, is opened once the list has it, instead of the
  request being dropped.
- **Fixed: a message could stay marked unread after it was read** (#333,
  reported by yioannides). Read and star changes found their message by
  its UID alone, which repeats from folder to folder and, in the unified
  view, from account to account, so another message took the change; and a
  conversation's row counted a message from another folder that happened
  to share a UID. The new-mail notification is now withdrawn when the mail
  is read inside its conversation, read elsewhere, or when its folder has
  nothing unread, and a notification left over from an earlier run is
  withdrawn at startup. Unread counts the server sent while a read was
  being stored are asked for again once it is.
- **Updated: Hungarian,** by Laszlo Lang (#320), now complete.

## 1.42.0 — 2026-10-01

Everything from 1.42.0-beta.1 to 1.42.0-beta.7: recipients from LDAP
directories, replies that quote the message as it looks, files dragged onto
the window, a sound for new mail, a faster message list for large folders,
prompt reconnection after the computer wakes, and fixes for messages stuck
on "Loading…". Polish is a new translation.

- **Added: recipients from LDAP directories** (#307, requested by Isak
  Samsten, whose branch the composer's lookup is based on). Settings → LDAP
  Directories adds a company directory: server, encryption, search base and,
  when the directory needs one, who to sign in as and a password. Typing
  three characters of a name or address in To, Cc or Bcc asks every
  directory that is switched on, and the people it finds join the
  suggestions. Directories are Evolution Data Server address books, the
  same kind Evolution makes, so Hylki carries no LDAP client of its own and
  a directory set up in Evolution is listed and searched too. Saving checks
  the connection and reports a refused password or an unreachable server.
- **Fixed: some senders' names showed with backslashes and quotes** (#312,
  reported by mfschumann), as `\"Sender Name\"` in the message list and the
  reader. Some IMAP servers pass the quotes around a name in the From header
  on to the app, escaped with backslashes, and the backslashes were kept.
  Names and subjects are now read without them, and names already stored
  are cleaned when the new version first opens the mail cache.
- **Fixed: shortcuts acted on one message of a selection** (#313, reported
  by Amadeus Paulussen). With several messages selected, the star, archive,
  spam, read and tag keys changed only one of them. They now act on every
  selected message, as Delete already did, and so do the matching buttons
  on the reader's toolbar. Star, read and a tag are set on the whole
  selection, or cleared from it when every message already has them, and
  one Ctrl+Z undoes the lot. The star in the bar over a selection in the
  list, and in its right-click menu, could only add stars; it now takes them
  off when every selected message has one, and shows which it will do. Its
  Mark as Read and Mark as Unread buttons are one button that works the same
  way: it marks the selection read when any of it is unread, and unread
  otherwise. A Tags button there, and a Tags submenu in the selection's
  right-click menu, put a tag on every selected message, or take it off
  them all when each already has it.
- **Fixed: a conversation found by searching all folders showed mail from
  other conversations** (#317, reported by Nonchalantcz). The search
  grouped its results into conversations by message number, and a number
  is only unique within one folder, so a message in another folder with the
  same number as one in the conversation was shown in it as well. Results
  are now grouped by folder and number. A conversation opened earlier is
  also remembered by its folder, so returning to one no longer shows
  another folder's conversation with the same number.
- **Fixed: clicking through messages was slow** (#323, reported by yiannis
  ioannides). Two things ran on every click. The list grouped the whole
  folder into conversations again to find the one clicked, which on a
  folder of 57,000 messages took a fifth of a second in a debug build. And
  the reader loaded its colors into a stylesheet for the whole window,
  which made GTK restyle every row of the list, another sixth of a second
  with 500 rows. The grouping is now kept until the folder changes, and the
  colors are loaded once and picked by class. The sidebar, the list and the
  tag colors had the same reload on every sidebar rebuild, and now reload
  only when a color changes. With thousands of messages loaded by scrolling,
  the app could stop responding altogether: the list built every row again
  whenever anything about it changed, and the next page, the conversation
  sizes that follow each page and new mail each set it off. It now keeps
  the rows that still show the same message and builds only what changed.
- **Changed: the message list holds the whole folder** (#323). It used to
  build 500 rows and another 500 each time it was scrolled to the bottom,
  and every row it held made each click slower: GTK restyles every row
  whenever keyboard focus moves from one to the next, about a quarter of a
  second per click with 3,000 rows. The list is now a `GtkListView`, which
  builds only the rows on screen and reuses them while scrolling, so a
  click costs the same in a folder of 300 messages or 57,000. There are no
  pages any more: the count in the header is the whole folder, a
  conversation is grouped across all of it, and Select All selects every
  message in the folder. A conversation's size is asked of the cache when
  its row first comes on screen, and the answer updates that row alone.
- **Fixed: new mail took minutes to arrive after the computer woke** (#322,
  reported by yiannis ioannides). Connections left open across a suspend
  are dead, and the app reconnected only when logind announced the wake,
  which it can't hear from inside the Flatpak. There the dead connection
  sat until the next automatic fetch, up to five minutes later. The app now
  also notices a wake from the clock, within ten seconds, and when the
  network is still coming back at that moment it reconnects as soon as the
  network is up, rather than failing once and waiting for the next fetch.
- **Fixed: saving a contact failed in the Flatpak** (#314, by Felix
  Günther), with "Evolution Data Server is not available". Hylki looked for
  Evolution Data Server's service files, which the Flatpak runtime does not
  have. It now asks the session bus for the service instead. The LDAP
  directories added in #307 were affected the same way and work in the
  Flatpak too.
- **Fixed: Add to Contacts offered books it could not write to** (#315, by
  Felix Günther). An account with several address books, such as Nextcloud
  with Contacts, Recently contacted and System address book, listed each
  under the account's name alone, and picking a read-only one failed with
  "Permission denied". Each book is now named after its account and itself,
  and read-only books are left out, both there and when a new contact is
  created. The books are looked up without holding up the window.
- **Changed: "Flag" is called "Star" everywhere.** The reader's toolbar and
  its overflow menu, the message window, the selection bar and Settings →
  Appearance → Toolbar said Flag for the same star the list, the sidebar's
  Starred folders and the `s` key call a star. The reader's and the message
  window's star button now also say whether a click adds or removes it.
  Marking a selection read or unread, or starring it, from that bar no
  longer clears the selection and closes the bar, so another action can
  follow. Its buttons no longer take the keyboard focus from the list either,
  which turned the selection grey and stopped the single-key shortcuts.
- **Fixed: a message sometimes opened showing another message's text.** The
  bodies kept in memory were filed by message number, and the number is only
  unique within a folder, so a message in Sent could replace the text of the
  Inbox message with the same number. The Inbox message then opened with the
  Sent message's text, often just a signature, under its own header. Bodies
  are now kept per folder.
- **Fixed: paperclips, attachments and sender checks on the wrong message.**
  The same mix-up affected what arrives with a message's text: whether it has
  attachments, the files themselves, and the sender check with its OpenPGP
  result and Unsubscribe and invitation banners. A message in one folder could
  gain or lose a paperclip, or show a verdict, that belonged to the message
  with the same number in another folder. Each now reaches only its own
  message.
- **Added: how much storage a mail account uses** (#298, requested by
  rsx-xp). An account's page in Settings → Mail Accounts shows the space in
  use, the limit and what is free, with a bar that turns amber past 90% and
  red when the mailbox is full. The figures come from the server: IMAP
  servers that offer the QUOTA extension and JMAP servers that report quotas
  (Stalwart, Fastmail). Microsoft 365 and POP3 give no figure, so the row is
  not shown for them.
- **Added: the OpenPGP chip can say what it found in words** (#300,
  requested by rsx-xp). With **Settings → Reading → Name the OpenPGP result**
  switched on, the small colored shield beside the sender's name becomes a
  label on a wash of the same color: Signed, Encrypted, Encrypted and signed,
  or what is wrong, such as Bad signature, Signed, unknown key or Signed, key
  not trusted. Clicking it still opens the details. The setting is off by
  default, which keeps the icons alone.
- **Changed: attachment chips in the composer show more** (#299, requested
  by rsx-xp). Each attached file shows its size under its name, and pictures
  and PDFs show a thumbnail in place of the paper clip; other files show
  their type's icon. The chips are all one width, up to three to a row. A
  name too long for its chip fades out at the edge, and pointing at the chip
  slides the rest of the name into view. Hovering also shows a larger
  picture, the file's type and its size. A double click opens the file, and
  a right-click offers Open and Remove.
- **Fixed: turning off Expandable conversations left the carets on the
  count chips** until the next sync rebuilt the list. The rows are now
  built again at once, and switching the message list's action palette on
  or off applies at once too.
- **Fixed: right-clicking a message sometimes opened no menu.** A
  right-click between two messages of a conversation or at the reader's
  edge found no message and did nothing, and in a message opened in its own
  window a right-click on the text never opened a menu at all. Over a link
  or a picture it opened a short menu of the link's or picture's own
  instead of the message's. The reader now opens the message's menu wherever
  it is clicked (the nearest message's, between two), in the main window and
  in a message's own window. A link adds Open Link and Copy Link Address
  (Copy Email Address for a mail link) at the top, a picture adds Save
  Image As… and Copy Image, and selected text adds Copy. Escape now closes
  the small menu an address opens.
- **Fixed: a right-click menu that fits neither below nor above the pointer
  is shown.** Such a menu was not shown at all, which is why the message
  menu, taller than half a window, opened near the top and bottom of a
  message but not halfway down, depending on where the window sat on the
  screen. A menu now moves up as far as it needs to fit in the window, and
  one taller than the window scrolls.
- **Fixed: a blank conversation count on a grey selected row.** When the
  message list does not have the keyboard focus, the selected row turns grey,
  and its conversation chip showed a white pill with no number in it. The
  chip now keeps its grey pill and count there, and a tag on that row keeps
  its own text color.
- **Changed: conversations open out across folders** (#309, reported by
  Amadeus Paulussen). An expanded conversation in a folder or in Inboxes now
  lists its messages from other folders too, such as your replies in Sent
  and the parts in Archive or All Mail, in time order. A conversation with
  one message in the folder and the rest elsewhere used to show a count but
  could not be expanded, which in an inbox was most of them. The row itself
  is still the folder's own message, so archiving, moving or deleting it acts
  on that folder's mail only; drafts, Trash and Junk are not listed.
- **Fixed: plain-text messages arrived empty** (#297, reported by
  Amadeus Paulussen). With **Write messages in** set to Plain text, the message was
  sent, and saved to Sent, without its body; a plain-text draft lost its
  body the same way. Rich-text mail was sent with an empty plain-text part,
  which mail clients that show plain text displayed as a blank message.
- **Fixed: Reload in the print preview** (#301, reported by rsx-xp).
  Right-clicking the preview offered Reload, which replaced the preview with
  "Could not connect to hylki.localhost". The message view, the print
  preview and the composer no longer offer Back, Forward, Stop or Reload.
- **Fixed: exported settings were named `vireo-settings.toml`** (#304,
  reported by Amadeus Paulussen). The file is now `hylki-settings.toml`.
- **Fixed: empty message previews.** A message whose HTML has a `<header>`
  element showed an empty or cut-short preview in the message list,
  because everything after that element was dropped. Previews also no
  longer run the lines of a signature together, and show characters
  written as entities (`&bull;`, `&zwnj;`) as the characters themselves.
- **Changed: attachment sizes use decimal units**, as Files does (2.0 kB
  rather than 2.0 KB), in your language.
- **Fixed: a recipient whose name has a comma in it** ("Martin, Jason").
  The name was split at the comma, so the send was refused as having an
  invalid address, and with encryption on Hylki asked for a key for
  "Martin". A contact chosen from the suggestions or the contacts list is now
  inserted with its name in quotes, and a name typed or pasted without them
  is read whole.
- **Fixed: unsubscribing by email from a plus-addressed handle.** A list
  whose unsubscribe address has a `+` in it (`list+token@example.com`) was
  sent the request at an address with a space in place of the `+`.
- **Fixed: the type of an attached Word or Excel file.** A `.docx` or
  `.xlsx` was sent labelled as the old `.doc` or `.xls` format. Attachments
  are now typed from the same table the desktop opens files by.
- **Fixed: birthdays in Contacts are written in your language and date
  format**, as mail dates are, rather than always in English as "April 12,
  1985".
- **Changed: no `-- ` line above the signature.** New messages, replies and
  forwards put the signature after a blank line only. **Settings → Composing
  → Separator line above the signature** brings the line back for anyone who
  writes to mailing lists or to people on Thunderbird, Evolution or Mutt,
  which use it to dim the signature and leave it out of their quotes. A draft
  keeps the form it was saved in, and changing the From account replaces
  either form. See
  [Where the signature goes](docs/DOCUMENTATION.md#where-the-signature-goes).
- **Fixed: messages stuck on "Loading…" and a composer that takes no
  typing on some systems** (#296, reported by Christian Lauinger). On some
  hosts the fonts the Flatpak lends WebKit send its web process into a loop
  in the first font lookup, so no message ever displays and the composer
  body never takes a key, while mail syncs normally. When a message has not
  displayed after 8 seconds, Hylki now loads a small test page in a
  separate web process. If that hangs as well, it tries again with only the
  runtime's own fonts, and once that loads, it restarts the stuck views on
  them. The choice is kept until the Flatpak runtime is updated, when the
  host's fonts are tried again. Only message bodies and the composer lose
  the host's fonts; the rest of the window keeps them.
- **Changed: a reply or a forward quotes the message as it looks** (#295,
  reported by urkos101). The quote keeps the original's colors,
  backgrounds, fonts and spacing, including those set in a `<style>` block,
  which are written onto the elements they apply to, and the pictures the
  message carries inside itself. Before, every style was dropped, so a
  designed message (an order confirmation, a newsletter) lost its layout,
  and its embedded pictures showed as empty boxes. Pictures on the sender's
  server now load in the composer only when the reader loads them for that
  message; before, the composer loaded them whatever the remote content
  setting said. Nothing in a quote can fetch a resource through CSS or
  cover the composer. In dark mode a quote that sets its own colors sits on
  a light ground. See [Replies and forwards](docs/DOCUMENTATION.md#replies-and-forwards).
- **New: replies and forwards can open in a window** (#295). **Settings →
  Composing → Reply and forward in the main window**, switched off, opens
  Reply, Reply All and Forward in a window of their own. It is on by
  default, which keeps them in the reading pane as before.
- **New: a choice of what Return does in the composer.** In rich text,
  Return starts a new line in the same paragraph and Shift+Return starts a
  new paragraph, sent as a `<p>` with space before the next one. **Settings
  → Composing → Return starts a new paragraph** swaps them. Before, Return
  made a new block that looked like a line in the message but became a
  paragraph in its plain-text copy, and Shift+Return made a line. Lists and
  the two-Return exit from a quote are unchanged. See
  [Return and Shift+Return](docs/DOCUMENTATION.md#return-and-shiftreturn).
- **New: a sound for new mail** (#292, suggested by yioannides).
  **Settings → General → Sound for new mail** switches it on, and **Sound**
  picks one of GNOME's four alert sounds (Click, Hum, String, Swing), which
  Hylki now carries, or a file of your own (WAV, MP3, OGG, FLAC or anything
  else GStreamer plays), of which Hylki keeps a copy. Picking a sound plays
  it. It is off by default, and plays once for a burst of mail from several
  accounts. It stays quiet when GNOME's event sounds are off, and during Do
  Not Disturb in a native install; the Flatpak cannot read Do Not Disturb.
  The Flatpak gains `--socket=pulseaudio` to play it. See
  [Notifications](docs/DOCUMENTATION.md#notifications).
- **New: files dragged onto the window go into a message** (#293). Dragged
  over a composer, the files bring up a card for each place they can go:
  **Attach**, **Insert in Text** (when a picture is among them and the
  message is rich text; other files are attached) and **Upload to Cloud**
  (when a cloud storage account is set up, opening the upload dialog). The
  card under the pointer fills with the accent color. Dragged over the main
  window with no composer open, they bring up the same cards side by side,
  each starting a new message: **Attach to New Message** (with the same
  large-file question as *Send with Hylki*), **Insert in New Message** and
  **Share Link in New Message**. With a composer open, files dropped
  elsewhere in the window go into it. Before, only the text area of the
  composer took files. See
  [Dragging files into a message](docs/DOCUMENTATION.md#dragging-files-into-a-message).
- **New: Delete from Server… removes one attachment from a message** (#289,
  suggested by yioannides). It is in the right-click menu of a file in the
  attachment drawer and in the attachment gallery, and asks first. The file
  shows pale red with "Deleting…" until the server answers, then fades out,
  in the grid and list views of both. On IMAP
  and JMAP the message is stored again without the file, keeping its folder,
  flags, keywords and date, and the original is deleted; the file's place
  holds a note in Thunderbird's `text/x-moz-deleted` format, which Hylki does
  not list as an attachment. Microsoft 365 deletes the attachment in place.
  Refused on Gmail (All Mail would keep the original), POP3, signed or
  encrypted messages, and a message that is only the file. See
  [Deleting an attachment from the server](docs/DOCUMENTATION.md#deleting-an-attachment-from-the-server).
- **New: folders can be put in your own order in the sidebar** by dragging
  them. While a folder is dragged, a line in the accent color shows the gap
  between folders where it will land, indented to the level it lands at.
  Dropped in a gap at its own level, the folder only changes places. In a
  gap at another level, it is moved there on the server first, as dropping
  it on a folder does, and then takes that place. Over the middle third of
  a folder, the folder is outlined and the dragged one moves inside it.
  Inbox, Sent, Drafts and the other main folders reorder among themselves.
  A folder never dragged, such as one created later, goes just after the
  sibling before it by name. The order is kept on this computer only.
  **Reset Folder Order**, in the right-click menu of the account's header
  or its Folders heading, forgets it. See
  [Folder order](docs/DOCUMENTATION.md#folder-order).
- **New: a choice of folder order.** **Settings → Sidebar → Folder order**
  sorts every account's custom folders by Custom Order (the default: by
  name, with dragged folders where they were put), Name (A to Z), Name (Z
  to A) or Full Path (the whole path on the server, as Gmail on the web
  lists labels). An account can choose its own under **Folder Order** in
  its settings, or from the right-click menu of its Folders heading in the
  sidebar. Dragging a custom folder puts its account in Custom Order.
- **Changed: only the chevrons open and close sidebar items.** Clicking a
  folder that has sub-folders opens the folder and leaves its sub-folders
  as they were; the arrow beside it shows or hides them. The Folders,
  Filters and Tags headings open and close from their chevron alone, not
  their name. Double-clicking or long-pressing Inboxes, Starred, Sent,
  Drafts, Archive, Filters or Tags no longer opens or closes the list under
  it; its chevron does. In the icon rail, which has no chevrons, a click on
  a heading's icon and a long press on a unified row still do.
- **Changed: custom folders sort by the name shown in the sidebar**, not
  by their path on the server, as Thunderbird sorts them. Gmail's
  `[Gmail]/Important` and `[Gmail]/Test` sorted by the bracket, ahead of
  every folder named with a letter, and now sort as "Important" and
  "Test". Full Path keeps the old order.
- **Fixed: a folder another client added, renamed or moved stayed as it
  was until Hylki was restarted.** Refresh, and each automatic check for
  mail, now reads the folder list again as well as the unread counts.
- **Fixed: moving a folder left its sub-folders unsubscribed on some
  servers.** The server moves the sub-folders with it, but Dovecot keeps
  their subscriptions at the old names, so a client showing subscribed
  folders only (Thunderbird's default) lost sight of them. Hylki now moves
  each sub-folder's subscription too.
- **Fixed: the menu offered to reveal a status bar already showing** (#294,
  reported by frenchy82). The menu item reads *Hide Status Bar* while the
  bar is down, an error message passing through it included, and hides it.
  Before, choosing it with only a passing message showing held the bar open.
- **Fixed: Escape discarded a message being written without asking** (#290,
  reported by EmmanuelP). Escape, Cancel and the composer window's close
  button now ask whether to save the message to Drafts, discard it or keep
  editing, once anything has been written or attached. An untouched reply
  still closes at once. Escape in the question answers Keep Editing.
- **Fixed: Unsubscribe said "Unsubscribed" when the list had done nothing**
  (#284, reported by Nonchalantcz). A one-click request the list answered
  with a redirect was followed as a GET, whose landing page answered 200.
  Only a direct 2xx answer to the POST now counts; anything else falls back
  to the mail route or, failing that, opens the list's page in the browser.
  Mail from a list dated more than two days after you unsubscribed now says
  the list is still sending, instead of labelling it as from a list you left.
- **Fixed: a notification button left the busy pointer up for 15 seconds**
  on GNOME Wayland. GNOME Shell runs a button as a launch of the app and
  shows the busy pointer until a window of the app appears. Mark as Read,
  Archive, Delete and Spam show none, and GTK has no way to end a launch on
  Wayland without one, so the pointer stayed until the shell gave up. Hylki
  now tells the shell the launch is over as the button is handled.
- **Fixed: the reading pane flashed black between messages** on graphics
  hardware (not in a virtual machine). When opening a message changed the
  pane's size, as the attachment drawer came or went, WebKit's GPU renderer
  showed an empty frame before the new message was drawn. The message now
  loads once the pane has been redrawn at its new size.
- **Changed: messages and the attachment drawer crossfade.** Opening a
  message dissolves the one before into it over 80 ms instead of cutting,
  and the attachment drawer fades in, fades out, or dissolves from one
  message's files to the next's on the same beat.
- **Polish translation** (PR #306 by Tomasz Bojanowski), complete.
- **Translations:** French (PRs #281 and #303 by frenchy82), German (PR #302
  by Christian Lauinger), Spanish (PR #287 by Daniel Miguel), Portuguese and
  Brazilian Portuguese (PR #280 by Paulo Fino) and Greek (PR #291 by Yiannis
  Ioannides) brought up to date.
- **Changed: JMAP is set up through the Stalwart (JMAP) provider only.**
  The Incoming Protocol row of an IMAP/POP3 account offers IMAP and POP3,
  and is hidden for Stalwart, whose protocol is always JMAP. Accounts
  already on JMAP open under Stalwart as before. Custom (OAuth) moves up
  the Provider list to sit under IMAP/POP3 Account.
- **Changed: the welcome wizard imports from GNOME Online Accounts on a page
  of its own.** The first account page lists the mail accounts in GNOME
  Settings → Online Accounts, Google and Microsoft included, and can be
  skipped. The next page adds an account by hand: its Provider list leaves
  out Google and Microsoft, and Custom (OAuth) takes the client and
  endpoint fields the account editor has, signs in through the browser and
  adds the account; its title reads "Add another email account" after an
  import. Either page's button reads Skip until something is added or, on
  the second, typed. The last page's button reads Finish.
- **Changed: Mail Accounts marks an account with no provider logo by how it
  connects** (#277): a blue IMAP, red POP3 or yellow OAuth tile in place
  of the blue and yellow envelopes, in the account list, the Provider
  picker and over the account editor.
- **Changed: the app icon gallery offers five icons** (#277, suggested by
  yioannides): the default, the blue, navy and yellow squares, and the
  classic icon. The squircles, the envelopes and the birds are gone. A
  squircle that was chosen becomes the square of the same color, and any
  other retired choice becomes the default.
- **Changed: GitHub release pages show each paragraph as one line** (#277).
  The notes are wrapped in the repository, and GitHub kept every one of
  those line breaks. An @ on a release page now links only people whose work
  is in the release; anyone else the notes mention is named without one.
- **New: Settings > Privacy > Warn when the addressing doesn't match.**
  Turned off, a message marked "Check this sender" (its replies go to
  another domain, or its sender's name claims a domain the address is not
  on) no longer gets the red banner across the top. The badge beside the
  sender still shows the verdict, and a possible forgery keeps the banner
  whatever the switch says. On by default; stored as `show_spoof_banner`
  in `privacy.toml`. The banner's sentence for an addressing mismatch was
  also never sent for translation, and now is.
- **Fixed: the tray icon was published three times at every startup**
  (#275, reported by mfreeman72). Settings is built hidden a moment after
  startup so that it opens at once, and setting its rows to the saved
  values fired the same signals a change by hand does: the tray icon choice
  was reported twice, the first time wrong, and the tray item was taken
  down and published again for each, with the settings file written each
  time. Cinnamon's status applet crashed on the churn. A row now reports
  only a change made after the window is built.
- **Fixed: some icons showed as a broken image on KDE and other desktops**
  (#278). Since 1.41.0 the icon theme draws Hylki's icons, and inside the
  Flatpak a theme can list a file the sandbox cannot open, typically a
  symlink into the host's `/usr/share/icons`. GTK drew its placeholder for
  those and never fell back to the bundled copy. Hylki now looks up each
  icon it carries in the theme once the window is up, and again when the
  theme changes, and swaps in its own copy for every file that cannot be
  read, leaving the rest of the theme in place.

## 1.42.0-beta.7 — 2026-10-01

The seventh beta previewing 1.42.0, with what main has gained since
1.42.0-beta.6.

- **Fixed: new mail took minutes to arrive after the computer woke** (#322,
  reported by yiannis ioannides). Connections left open across a suspend
  are dead, and the app reconnected only when logind announced the wake,
  which it can't hear from inside the Flatpak. There the dead connection
  sat until the next automatic fetch, up to five minutes later. The app now
  also notices a wake from the clock, within ten seconds, and when the
  network is still coming back at that moment it reconnects as soon as the
  network is up, rather than failing once and waiting for the next fetch.

## 1.42.0-beta.6 — 2026-10-01

The sixth beta previewing 1.42.0, with what main has gained since
1.42.0-beta.5.

- **Fixed: clicking through messages was slow** (#323, reported by yiannis
  ioannides). Two things ran on every click. The list grouped the whole
  folder into conversations again to find the one clicked, which on a
  folder of 57,000 messages took a fifth of a second in a debug build. And
  the reader loaded its colors into a stylesheet for the whole window,
  which made GTK restyle every row of the list, another sixth of a second
  with 500 rows. The grouping is now kept until the folder changes, and the
  colors are loaded once and picked by class. The sidebar, the list and the
  tag colors had the same reload on every sidebar rebuild, and now reload
  only when a color changes. With thousands of messages loaded by scrolling,
  the app could stop responding altogether: the list built every row again
  whenever anything about it changed, and the next page, the conversation
  sizes that follow each page and new mail each set it off. It now keeps
  the rows that still show the same message and builds only what changed.
- **Changed: the message list holds the whole folder** (#323). It used to
  build 500 rows and another 500 each time it was scrolled to the bottom,
  and every row it held made each click slower: GTK restyles every row
  whenever keyboard focus moves from one to the next, about a quarter of a
  second per click with 3,000 rows. The list is now a `GtkListView`, which
  builds only the rows on screen and reuses them while scrolling, so a
  click costs the same in a folder of 300 messages or 57,000. There are no
  pages any more: the count in the header is the whole folder, a
  conversation is grouped across all of it, and Select All selects every
  message in the folder. A conversation's size is asked of the cache when
  its row first comes on screen, and the answer updates that row alone.
- **Translations:** Spanish (PR #318 by Daniel Miguel) and French (PR #319
  by frenchy82) are complete again, with the two strings renamed from Flag
  to Star.

## 1.42.0-beta.5 — 2026-09-30

The fifth beta previewing 1.42.0, with what main has gained since
1.42.0-beta.4.

- **Fixed: shortcuts acted on one message of a selection** (#313, reported
  by Amadeus Paulussen). With several messages selected, the star, archive,
  spam, read and tag keys changed only one of them. They now act on every
  selected message, as Delete already did, and so do the matching buttons
  on the reader's toolbar. Star, read and a tag are set on the whole
  selection, or cleared from it when every message already has them, and
  one Ctrl+Z undoes the lot. The star in the bar over a selection in the
  list, and in its right-click menu, could only add stars; it now takes them
  off when every selected message has one, and shows which it will do. Its
  Mark as Read and Mark as Unread buttons are one button that works the same
  way: it marks the selection read when any of it is unread, and unread
  otherwise. A Tags button there, and a Tags submenu in the selection's
  right-click menu, put a tag on every selected message, or take it off
  them all when each already has it.
- **Fixed: a conversation found by searching all folders showed mail from
  other conversations** (#317, reported by Nonchalantcz). The search
  grouped its results into conversations by message number, and a number
  is only unique within one folder, so a message in another folder with the
  same number as one in the conversation was shown in it as well. Results
  are now grouped by folder and number. A conversation opened earlier is
  also remembered by its folder, so returning to one no longer shows
  another folder's conversation with the same number.
- **Fixed: saving a contact failed in the Flatpak** (#314, by Felix
  Günther), with "Evolution Data Server is not available". Hylki looked for
  Evolution Data Server's service files, which the Flatpak runtime does not
  have. It now asks the session bus for the service instead. The LDAP
  directories added in #307 were affected the same way and work in the
  Flatpak too.
- **Fixed: Add to Contacts offered books it could not write to** (#315, by
  Felix Günther). An account with several address books, such as Nextcloud
  with Contacts, Recently contacted and System address book, listed each
  under the account's name alone, and picking a read-only one failed with
  "Permission denied". Each book is now named after its account and itself,
  and read-only books are left out, both there and when a new contact is
  created. The books are looked up without holding up the window.
- **Changed: "Flag" is called "Star" everywhere.** The reader's toolbar and
  its overflow menu, the message window, the selection bar and Settings →
  Appearance → Toolbar said Flag for the same star the list, the sidebar's
  Starred folders and the `s` key call a star. The reader's and the message
  window's star button now also say whether a click adds or removes it.
  Marking a selection read or unread, or starring it, from that bar no
  longer clears the selection and closes the bar, so another action can
  follow. Its buttons no longer take the keyboard focus from the list either,
  which turned the selection grey and stopped the single-key shortcuts.
- **Translations:** Spanish (PR #287 by Daniel Miguel), German (PR #302 by
  Christian Lauinger) and French (PR #281 by frenchy82) are complete but for
  the two strings renamed from Flag to Star this week, and Greek (PR #291 by
  Yiannis Ioannides) is updated.

## 1.42.0-beta.4 — 2026-09-28

The fourth beta previewing 1.42.0, with what main has gained since
1.42.0-beta.3.

- **Added: recipients from LDAP directories** (#307, requested by Isak
  Samsten, whose branch the composer's lookup is based on). Settings → LDAP
  Directories adds a company directory: server, encryption, search base and,
  when the directory needs one, who to sign in as and a password. Typing
  three characters of a name or address in To, Cc or Bcc asks every
  directory that is switched on, and the people it finds join the
  suggestions. Directories are Evolution Data Server address books, the
  same kind Evolution makes, so Hylki carries no LDAP client of its own and
  a directory set up in Evolution is listed and searched too. Saving checks
  the connection and reports a refused password or an unreachable server.
- **Fixed: some senders' names showed with backslashes and quotes** (#312,
  reported by mfschumann), as `\"Sender Name\"` in the message list and the
  reader. Some IMAP servers pass the quotes around a name in the From header
  on to the app, escaped with backslashes, and the backslashes were kept.
  Names and subjects are now read without them, and names already stored
  are cleaned when the new version first opens the mail cache.
- **Fixed: a message sometimes opened showing another message's text.** The
  bodies kept in memory were filed by message number, and the number is only
  unique within a folder, so a message in Sent could replace the text of the
  Inbox message with the same number. The Inbox message then opened with the
  Sent message's text, often just a signature, under its own header. Bodies
  are now kept per folder.
- **Fixed: paperclips, attachments and sender checks on the wrong message.**
  The same mix-up affected what arrives with a message's text: whether it has
  attachments, the files themselves, and the sender check with its OpenPGP
  result and Unsubscribe and invitation banners. A message in one folder could
  gain or lose a paperclip, or show a verdict, that belonged to the message
  with the same number in another folder. Each now reaches only its own
  message.
- **Added: how much storage a mail account uses** (#298, requested by
  rsx-xp). An account's page in Settings → Mail Accounts shows the space in
  use, the limit and what is free, with a bar that turns amber past 90% and
  red when the mailbox is full. The figures come from the server: IMAP
  servers that offer the QUOTA extension and JMAP servers that report quotas
  (Stalwart, Fastmail). Microsoft 365 and POP3 give no figure, so the row is
  not shown for them.
- **Added: the OpenPGP chip can say what it found in words** (#300,
  requested by rsx-xp). With **Settings → Reading → Name the OpenPGP result**
  switched on, the small colored shield beside the sender's name becomes a
  label on a wash of the same color: Signed, Encrypted, Encrypted and signed,
  or what is wrong, such as Bad signature, Signed, unknown key or Signed, key
  not trusted. Clicking it still opens the details. The setting is off by
  default, which keeps the icons alone.
- **Changed: attachment chips in the composer show more** (#299, requested
  by rsx-xp). Each attached file shows its size under its name, and pictures
  and PDFs show a thumbnail in place of the paper clip; other files show
  their type's icon. The chips are all one width, up to three to a row. A
  name too long for its chip fades out at the edge, and pointing at the chip
  slides the rest of the name into view. Hovering also shows a larger
  picture, the file's type and its size. A double click opens the file, and
  a right-click offers Open and Remove.
- **Fixed: turning off Expandable conversations left the carets on the
  count chips** until the next sync rebuilt the list. The rows are now
  built again at once, and switching the message list's action palette on
  or off applies at once too.
- **Fixed: right-clicking a message sometimes opened no menu.** A
  right-click between two messages of a conversation or at the reader's
  edge found no message and did nothing, and in a message opened in its own
  window a right-click on the text never opened a menu at all. Over a link
  or a picture it opened a short menu of the link's or picture's own
  instead of the message's. The reader now opens the message's menu wherever
  it is clicked (the nearest message's, between two), in the main window and
  in a message's own window. A link adds Open Link and Copy Link Address
  (Copy Email Address for a mail link) at the top, a picture adds Save
  Image As… and Copy Image, and selected text adds Copy. Escape now closes
  the small menu an address opens.
- **Fixed: a right-click menu that fits neither below nor above the pointer
  is shown.** Such a menu was not shown at all, which is why the message
  menu, taller than half a window, opened near the top and bottom of a
  message but not halfway down, depending on where the window sat on the
  screen. A menu now moves up as far as it needs to fit in the window, and
  one taller than the window scrolls.
- **Fixed: a blank conversation count on a grey selected row.** When the
  message list does not have the keyboard focus, the selected row turns grey,
  and its conversation chip showed a white pill with no number in it. The
  chip now keeps its grey pill and count there, and a tag on that row keeps
  its own text color.
- **Changed: conversations open out across folders** (#309, reported by
  Amadeus Paulussen). An expanded conversation in a folder or in Inboxes now
  lists its messages from other folders too, such as your replies in Sent
  and the parts in Archive or All Mail, in time order. A conversation with
  one message in the folder and the rest elsewhere used to show a count but
  could not be expanded, which in an inbox was most of them. The row itself
  is still the folder's own message, so archiving, moving or deleting it acts
  on that folder's mail only; drafts, Trash and Junk are not listed.
- **Fixed: plain-text messages arrived empty** (#297, reported by
  Amadeus Paulussen). With **Write messages in** set to Plain text, the message was
  sent, and saved to Sent, without its body; a plain-text draft lost its
  body the same way. Rich-text mail was sent with an empty plain-text part,
  which mail clients that show plain text displayed as a blank message.
- **Fixed: Reload in the print preview** (#301, reported by rsx-xp).
  Right-clicking the preview offered Reload, which replaced the preview with
  "Could not connect to hylki.localhost". The message view, the print
  preview and the composer no longer offer Back, Forward, Stop or Reload.
- **Fixed: exported settings were named `vireo-settings.toml`** (#304,
  reported by Amadeus Paulussen). The file is now `hylki-settings.toml`.
- **Fixed: empty message previews.** A message whose HTML has a `<header>`
  element showed an empty or cut-short preview in the message list,
  because everything after that element was dropped. Previews also no
  longer run the lines of a signature together, and show characters
  written as entities (`&bull;`, `&zwnj;`) as the characters themselves.
- **Changed: attachment sizes use decimal units**, as Files does (2.0 kB
  rather than 2.0 KB), in your language.
- **Fixed: a recipient whose name has a comma in it** ("Martin, Jason").
  The name was split at the comma, so the send was refused as having an
  invalid address, and with encryption on Hylki asked for a key for
  "Martin". A contact chosen from the suggestions or the contacts list is now
  inserted with its name in quotes, and a name typed or pasted without them
  is read whole.
- **Fixed: unsubscribing by email from a plus-addressed handle.** A list
  whose unsubscribe address has a `+` in it (`list+token@example.com`) was
  sent the request at an address with a space in place of the `+`.
- **Fixed: the type of an attached Word or Excel file.** A `.docx` or
  `.xlsx` was sent labelled as the old `.doc` or `.xls` format. Attachments
  are now typed from the same table the desktop opens files by.
- **Fixed: birthdays in Contacts are written in your language and date
  format**, as mail dates are, rather than always in English as "April 12,
  1985".
- **Changed: no `-- ` line above the signature.** New messages, replies and
  forwards put the signature after a blank line only. **Settings → Composing
  → Separator line above the signature** brings the line back for anyone who
  writes to mailing lists or to people on Thunderbird, Evolution or Mutt,
  which use it to dim the signature and leave it out of their quotes. A draft
  keeps the form it was saved in, and changing the From account replaces
  either form. See
  [Where the signature goes](docs/DOCUMENTATION.md#where-the-signature-goes).
- **Polish translation** (PR #306 by Tomasz Bojanowski), complete.
- **Translations:** French (PRs #281 and #303 by frenchy82), German (PR #302
  by Christian Lauinger), Spanish (PR #287 by Daniel Miguel), Portuguese and
  Brazilian Portuguese (PR #280 by Paulo Fino) and Greek (PR #291 by Yiannis
  Ioannides) brought up to date.

## 1.42.0-beta.3 — 2026-09-26

The third beta previewing 1.42.0, with what main has gained since
1.42.0-beta.2.

- **Fixed: messages stuck on "Loading…" and a composer that takes no
  typing on some systems** (#296, reported by Christian Lauinger). On some
  hosts the fonts the Flatpak lends WebKit send its web process into a loop
  in the first font lookup, so no message ever displays and the composer
  body never takes a key, while mail syncs normally. When a message has not
  displayed after 8 seconds, Hylki now loads a small test page in a
  separate web process. If that hangs as well, it tries again with only the
  runtime's own fonts, and once that loads, it restarts the stuck views on
  them. The choice is kept until the Flatpak runtime is updated, when the
  host's fonts are tried again. Only message bodies and the composer lose
  the host's fonts; the rest of the window keeps them.
- **Changed: a reply or a forward quotes the message as it looks** (#295,
  reported by urkos101). The quote keeps the original's colors,
  backgrounds, fonts and spacing, including those set in a `<style>` block,
  which are written onto the elements they apply to, and the pictures the
  message carries inside itself. Before, every style was dropped, so a
  designed message (an order confirmation, a newsletter) lost its layout,
  and its embedded pictures showed as empty boxes. Pictures on the sender's
  server now load in the composer only when the reader loads them for that
  message; before, the composer loaded them whatever the remote content
  setting said. Nothing in a quote can fetch a resource through CSS or
  cover the composer. In dark mode a quote that sets its own colors sits on
  a light ground. See [Replies and forwards](docs/DOCUMENTATION.md#replies-and-forwards).
- **New: replies and forwards can open in a window** (#295). **Settings →
  Composing → Reply and forward in the main window**, switched off, opens
  Reply, Reply All and Forward in a window of their own. It is on by
  default, which keeps them in the reading pane as before.
- **New: folders can be put in your own order in the sidebar** by dragging
  them. While a folder is dragged, a line in the accent color shows the gap
  between folders where it will land, indented to the level it lands at.
  Dropped in a gap at its own level, the folder only changes places. In a
  gap at another level, it is moved there on the server first, as dropping
  it on a folder does, and then takes that place. Over the middle third of
  a folder, the folder is outlined and the dragged one moves inside it.
  Inbox, Sent, Drafts and the other main folders reorder among themselves.
  A folder never dragged, such as one created later, goes just after the
  sibling before it by name. The order is kept on this computer only.
  **Reset Folder Order**, in the right-click menu of the account's header
  or its Folders heading, forgets it. See
  [Folder order](docs/DOCUMENTATION.md#folder-order).
- **New: a choice of folder order.** **Settings → Sidebar → Folder order**
  sorts every account's custom folders by Custom Order (the default: by
  name, with dragged folders where they were put), Name (A to Z), Name (Z
  to A) or Full Path (the whole path on the server, as Gmail on the web
  lists labels). An account can choose its own under **Folder Order** in
  its settings, or from the right-click menu of its Folders heading in the
  sidebar. Dragging a custom folder puts its account in Custom Order.
- **Changed: only the chevrons open and close sidebar items.** Clicking a
  folder that has sub-folders opens the folder and leaves its sub-folders
  as they were; the arrow beside it shows or hides them. The Folders,
  Filters and Tags headings open and close from their chevron alone, not
  their name. Double-clicking or long-pressing Inboxes, Starred, Sent,
  Drafts, Archive, Filters or Tags no longer opens or closes the list under
  it; its chevron does. In the icon rail, which has no chevrons, a click on
  a heading's icon and a long press on a unified row still do.
- **Changed: custom folders sort by the name shown in the sidebar**, not
  by their path on the server, as Thunderbird sorts them. Gmail's
  `[Gmail]/Important` and `[Gmail]/Test` sorted by the bracket, ahead of
  every folder named with a letter, and now sort as "Important" and
  "Test". Full Path keeps the old order.
- **Fixed: a folder another client added, renamed or moved stayed as it
  was until Hylki was restarted.** Refresh, and each automatic check for
  mail, now reads the folder list again as well as the unread counts.
- **Fixed: moving a folder left its sub-folders unsubscribed on some
  servers.** The server moves the sub-folders with it, but Dovecot keeps
  their subscriptions at the old names, so a client showing subscribed
  folders only (Thunderbird's default) lost sight of them. Hylki now moves
  each sub-folder's subscription too.
- **Fixed: a notification button left the busy pointer up for 15 seconds**
  on GNOME Wayland. GNOME Shell runs a button as a launch of the app and
  shows the busy pointer until a window of the app appears. Mark as Read,
  Archive, Delete and Spam show none, and GTK has no way to end a launch on
  Wayland without one, so the pointer stayed until the shell gave up. Hylki
  now tells the shell the launch is over as the button is handled.
- **Fixed: the reading pane flashed black between messages** on graphics
  hardware (not in a virtual machine). When opening a message changed the
  pane's size, as the attachment drawer came or went, WebKit's GPU renderer
  showed an empty frame before the new message was drawn. The message now
  loads once the pane has been redrawn at its new size.
- **Changed: messages and the attachment drawer crossfade.** Opening a
  message dissolves the one before into it over 80 ms instead of cutting,
  and the attachment drawer fades in, fades out, or dissolves from one
  message's files to the next's on the same beat.
- **Changed: JMAP is set up through the Stalwart (JMAP) provider only.**
  The Incoming Protocol row of an IMAP/POP3 account offers IMAP and POP3,
  and is hidden for Stalwart, whose protocol is always JMAP. Accounts
  already on JMAP open under Stalwart as before. Custom (OAuth) moves up
  the Provider list to sit under IMAP/POP3 Account.

## 1.42.0-beta.2 — 2026-09-25

The second beta previewing 1.42.0, with what main has gained since
1.42.0-beta.1.

- **New: a choice of what Return does in the composer.** In rich text,
  Return starts a new line in the same paragraph and Shift+Return starts a
  new paragraph, sent as a `<p>` with space before the next one. **Settings
  → Composing → Return starts a new paragraph** swaps them. Before, Return
  made a new block that looked like a line in the message but became a
  paragraph in its plain-text copy, and Shift+Return made a line. Lists and
  the two-Return exit from a quote are unchanged. See
  [Return and Shift+Return](docs/DOCUMENTATION.md#return-and-shiftreturn).
- **New: a sound for new mail** (#292, suggested by yioannides).
  **Settings → General → Sound for new mail** switches it on, and **Sound**
  picks one of GNOME's four alert sounds (Click, Hum, String, Swing), which
  Hylki now carries, or a file of your own (WAV, MP3, OGG, FLAC or anything
  else GStreamer plays), of which Hylki keeps a copy. Picking a sound plays
  it. It is off by default, and plays once for a burst of mail from several
  accounts. It stays quiet when GNOME's event sounds are off, and during Do
  Not Disturb in a native install; the Flatpak cannot read Do Not Disturb.
  The Flatpak gains `--socket=pulseaudio` to play it. See
  [Notifications](docs/DOCUMENTATION.md#notifications).
- **New: files dragged onto the window go into a message** (#293). Dragged
  over a composer, the files bring up a card for each place they can go:
  **Attach**, **Insert in Text** (when a picture is among them and the
  message is rich text; other files are attached) and **Upload to Cloud**
  (when a cloud storage account is set up, opening the upload dialog). The
  card under the pointer fills with the accent color. Dragged over the main
  window with no composer open, they bring up the same cards side by side,
  each starting a new message: **Attach to New Message** (with the same
  large-file question as *Send with Hylki*), **Insert in New Message** and
  **Share Link in New Message**. With a composer open, files dropped
  elsewhere in the window go into it. Before, only the text area of the
  composer took files. See
  [Dragging files into a message](docs/DOCUMENTATION.md#dragging-files-into-a-message).
- **New: Delete from Server… removes one attachment from a message** (#289,
  suggested by yioannides). It is in the right-click menu of a file in the
  attachment drawer and in the attachment gallery, and asks first. The file
  shows pale red with "Deleting…" until the server answers, then fades out,
  in the grid and list views of both. On IMAP
  and JMAP the message is stored again without the file, keeping its folder,
  flags, keywords and date, and the original is deleted; the file's place
  holds a note in Thunderbird's `text/x-moz-deleted` format, which Hylki does
  not list as an attachment. Microsoft 365 deletes the attachment in place.
  Refused on Gmail (All Mail would keep the original), POP3, signed or
  encrypted messages, and a message that is only the file. See
  [Deleting an attachment from the server](docs/DOCUMENTATION.md#deleting-an-attachment-from-the-server).
- **Fixed: the menu offered to reveal a status bar already showing** (#294,
  reported by frenchy82). The menu item reads *Hide Status Bar* while the
  bar is down, an error message passing through it included, and hides it.
  Before, choosing it with only a passing message showing held the bar open.
- **Fixed: Escape discarded a message being written without asking** (#290,
  reported by EmmanuelP). Escape, Cancel and the composer window's close
  button now ask whether to save the message to Drafts, discard it or keep
  editing, once anything has been written or attached. An untouched reply
  still closes at once. Escape in the question answers Keep Editing.
- **Fixed: Unsubscribe said "Unsubscribed" when the list had done nothing**
  (#284, reported by Nonchalantcz). A one-click request the list answered
  with a redirect was followed as a GET, whose landing page answered 200.
  Only a direct 2xx answer to the POST now counts; anything else falls back
  to the mail route or, failing that, opens the list's page in the browser.
  Mail from a list dated more than two days after you unsubscribed now says
  the list is still sending, instead of labelling it as from a list you left.
- **Translations:** French (PR #281 by frenchy82), Spanish (PR #287 by
  Daniel Miguel), Portuguese and Brazilian Portuguese (PR #280 by Paulo
  Fino) and Greek (PR #291 by Yiannis Ioannides) brought up to date.
- **Changed: the welcome wizard imports from GNOME Online Accounts on a page
  of its own.** The first account page lists the mail accounts in GNOME
  Settings → Online Accounts, Google and Microsoft included, and can be
  skipped. The next page adds an account by hand: its Provider list leaves
  out Google and Microsoft, and Custom (OAuth) takes the client and
  endpoint fields the account editor has, signs in through the browser and
  adds the account; its title reads "Add another email account" after an
  import. Either page's button reads Skip until something is added or, on
  the second, typed. The last page's button reads Finish.
- **Fixed: some icons showed as a broken image on KDE and other desktops**
  (#278). Since 1.41.0 the icon theme draws Hylki's icons, and inside the
  Flatpak a theme can list a file the sandbox cannot open, typically a
  symlink into the host's `/usr/share/icons`. GTK drew its placeholder for
  those and never fell back to the bundled copy. Hylki now looks up each
  icon it carries in the theme once the window is up, and again when the
  theme changes, and swaps in its own copy for every file that cannot be
  read, leaving the rest of the theme in place.

## 1.42.0-beta.1 — 2026-09-24

The first beta on the new schedule (#277): betas carry what is on main,
and a stable 1.x.0 follows about once a week. This one previews 1.42.0.

- **Changed: JMAP is set up through the Stalwart (JMAP) provider only.**
  The Incoming Protocol row of an IMAP/POP3 account offers IMAP and POP3,
  and is hidden for Stalwart, whose protocol is always JMAP. Accounts
  already on JMAP open under Stalwart as before. Custom (OAuth) moves up
  the Provider list to sit under IMAP/POP3 Account, and the welcome
  wizard lists it too: choosing it there opens Settings on a new OAuth
  account when the wizard finishes, since its sign-in details are only
  in the account editor.
- **Changed: Mail Accounts marks an account with no provider logo by how it
  connects** (#277): a blue IMAP, red POP3 or yellow OAuth tile in place
  of the blue and yellow envelopes, in the account list, the Provider
  picker and over the account editor.
- **Changed: the app icon gallery offers five icons** (#277, suggested by
  yioannides): the default, the blue, navy and yellow squares, and the
  classic icon. The squircles, the envelopes and the birds are gone. A
  squircle that was chosen becomes the square of the same color, and any
  other retired choice becomes the default.
- **Changed: GitHub release pages show each paragraph as one line** (#277).
  The notes are wrapped in the repository, and GitHub kept every one of
  those line breaks. An @ on a release page now links only people whose work
  is in the release; anyone else the notes mention is named without one.
- **New: Settings > Privacy > Warn when the addressing doesn't match.**
  Turned off, a message marked "Check this sender" (its replies go to
  another domain, or its sender's name claims a domain the address is not
  on) no longer gets the red banner across the top. The badge beside the
  sender still shows the verdict, and a possible forgery keeps the banner
  whatever the switch says. On by default; stored as `show_spoof_banner`
  in `privacy.toml`. The banner's sentence for an addressing mismatch was
  also never sent for translation, and now is.
- **Fixed: the tray icon was published three times at every startup**
  (#275, reported by mfreeman72). Settings is built hidden a moment after
  startup so that it opens at once, and setting its rows to the saved
  values fired the same signals a change by hand does: the tray icon choice
  was reported twice, the first time wrong, and the tray item was taken
  down and published again for each, with the settings file written each
  time. Cinnamon's status applet crashed on the churn. A row now reports
  only a change made after the window is built.

## 1.41.2-beta.1 — 2026-09-23

Catch-up release: the beta channel is brought level with stable 1.41.1. No
changes of its own: see the 1.41.1 section below for what is in it.

## 1.41.1 — 2026-09-23

A text size setting, an account can stay out of All Inboxes or sign its
mail by default, and the dock shows the unread count. The message list
keeps the keyboard, and an idle window no longer keeps the CPU busy.

- **New: Settings > Appearance > Text size** (#267, asked by rsx-xp).
  Hylki's text at 90% to 150% of the desktop's size, messages included;
  icons keep their size. Default follows the desktop.
- **New: an account can be kept out of All Inboxes** (#267, suggested by
  rsx-xp). Settings > Accounts > the account > "Show in All Inboxes", on
  by default. Switched off, the account's mail is left out of the unified
  Inboxes, Starred, Sent, Drafts and Archive rows, the unified Filters and
  Tags, and their unread counts; its own section stays. The tray count and
  new-mail notifications still include it, and a search still covers it.
  With fewer than two accounts left in the unified section it is not shown,
  as with one account.
- **New: an account can sign its mail by default** (#267, suggested by
  rsx-xp). Settings > Accounts > the account > OpenPGP > "Sign messages by
  default". New messages, replies and forwards from the account open with
  Sign on. Changing From moves Sign to the new account's setting until
  Sign is pressed by hand.
- **New: the unread count on the app icon** (#271). The dock or task
  manager shows the number of unread inbox messages on Hylki's icon, the
  same count as the tray icon's dot, where it draws badges: KDE Plasma, and
  GNOME with Dash to Dock or Dash to Panel. Settings > System has a switch
  to turn it off.
- **Changed: the selected message turns grey when the list does not have
  the keyboard** (#274), as a sidebar's selection does: while the composer,
  a search entry or the reader has it. The accent comes back with focus. A
  window in the background keeps the accent.
- **Changed: the account editor's Signature follows Send-as aliases**,
  after the identities it signs for, instead of sitting below OpenPGP.
- **Fixed: the message list lost the keyboard** (#274, reported by
  EmmanuelP). Rebuilding the list destroyed the focused row, and only a
  rebuild after a sync put focus back; a contact photo or Gravatar
  arriving, the date turning over or a change of view left focus nowhere,
  where Delete and Enter did nothing and Tab or an arrow key could carry
  it into the reader. Every rebuild now returns focus to the selected row.
  Ctrl+C in the list, copying text selected in a message, no longer moves
  the keyboard into the reader either.
- **Fixed: CPU use with the window open** (#275, reported by mfreeman72).
  The "Loading more…" spinner under the list kept spinning while it was
  scrolled out of sight, and it shows until a folder's whole index is in,
  which for a large Gmail folder can take hours: the window was redrawn
  about thirty times a second while nothing changed. It now spins only
  while it is on screen. On the demo mailbox idle CPU fell from 4% to
  under 1%.
- **Fixed: an empty tray icon on Cinnamon** (#275, reported by
  mfreeman72). The Symbolic tray icon was handed to the panel as a file,
  which only GNOME's AppIndicator extension draws in the panel's color;
  Cinnamon's applet drew nothing, and other panels would draw it black.
  Outside GNOME the Symbolic choice is now the grey envelope drawn by
  Hylki, with the red dot, which reads on light and dark panels.
- **Docs: installing with Bazaar** (#276, reported by giaaaacomo). Bazaar
  reads only the app ID from a `.flatpakref` and cannot find Hylki in a
  repository it does not know yet; docs/INSTALLING.md and the site's
  install window give the command that adds the repository first.

## 1.41.1-beta.1 — 2026-09-23

Catch-up release: the beta channel is brought level with stable 1.41.0. No
changes of its own: see the 1.41.0 section below for what is in it.

## 1.41.0 — 2026-09-23

Mail moves between accounts, Settings can be searched, and deleting mail
quickly no longer brings it back. Hylki speaks German.

- **New: mail moves to another account** (#265, suggested by EmmanuelP).
  Move To lists the folders of every other account that can take mail,
  each under its account's name, and a drag onto another account's folder
  moves the mail there. Each message is copied into the other account with
  its read and starred state, and only once the copy is stored is the
  original moved to its own account's Trash (erased where there is no
  Trash); a failed copy leaves the message in place and says why. Undo
  takes the originals back out of Trash and puts the copies in the other
  account's Trash, and Redo moves them again. IMAP and JMAP accounts can
  receive mail this way; Microsoft and POP3 accounts can only send it.
- **New: search in Settings** (#260, suggested by yioannides). A search
  button in the sidebar's header, or Ctrl+F, lists the rows and groups
  whose title, description, page or group match every word typed; picking
  one opens its page, scrolls to it and marks it. Escape closes the search
  from anywhere in the window.
- **New: Settings > Sidebar > "Open at startup"** (#256, suggested by
  somePaulo): All Inboxes (the default), the last account's inbox, or the
  last folder. The view open last is kept in `state.toml` by account
  address and folder path.
- **New: the tray icon can be symbolic** (#258, suggested by yioannides).
  The choices are App icon and Symbolic, the default for new installs; the
  panel draws the symbolic icon in its own color, and the unread dot stays
  red. A saved white or black envelope reads as Symbolic. The App icon
  choice draws the icon the dock shows.
- **New: New Message in the launcher's menu** (#269, by Christian
  Lauinger). Right-clicking Hylki in the dock opens a blank message,
  whether Hylki is running or not.
- **New: German,** by Christian Lauinger (#272). **Updated: French,** by
  frenchy82 (#273). Settings choices that were inserted in English are
  translated, and long translated labels fit (#262, by Daniel Miguel).
- **New: app icons.** Blue, navy and yellow squares and squircles join the
  gallery, the default envelope's letter is drawn bigger and bolder (#263,
  by Yiannis Ioannides), and the About window and the wizard carry a
  redrawn wordmark.
- **Fixed: deleted mail came back** (#255, reported by somePaulo). A folder
  list fetched before a queued delete had run put the mail back on screen,
  and every delete started another sync of the folder. Mail taken out of a
  folder now stays off its lists until the server has the move, and the
  folder's counts wait for it. A message opened while mail was being
  deleted no longer turned unread again, and Delete keeps working after a
  sync rebuilds the list.
- **Fixed: a reply to a deleted conversation showed it again as empty
  messages** (#257, reported by somePaulo). Gmail takes every label off
  mail moved to Trash, so the copies Hylki had cached under All Mail
  outlived it. Members the server no longer has are dropped from the
  conversation and the cache, and a move to Trash or Spam on Gmail drops
  the label copies with it.
- **Fixed: opening mail was slow on large accounts** (#259, reported by
  yioannides). The conversation counts on the message list were worked
  out with a lookup that took seconds on a big mailbox, on the thread that
  also hands out cached messages. It now takes about a tenth of a second,
  and a message's body is asked for before its conversation.
- **Fixed: the default sender choice cut addresses off** (#261, reported
  by EmmanuelP). The list shows each address whole, in the sidebar's
  account order, and with no default chosen a new message in All Inboxes
  starts from the first account in that order.
- **Changed: a new message starts in the To field** (#266, suggested by
  EmmanuelP), or in Subject when it arrives addressed; a reply puts the
  cursor in its body.
- **Changed: icons follow the icon theme** (#260). Icons are named as GNOME
  names them, so an icon theme restyles the ones it has; Hylki's bundled
  copies fill in its own icons and any a theme lacks.
- **Changed: "color" throughout the app** (#264, reported by yioannides).
- **Fixed:** undoing a move on a JMAP, Microsoft or POP3 account left the
  refresh indicator spinning; the reader's date and the attachment count
  were English in every language.

## 1.40.2-beta.1 — 2026-09-22

Catch-up release: the beta channel is brought level with stable 1.40.1. No
changes of its own: see the 1.40.1 section below for what is in it.

## 1.40.1 — 2026-09-22

GNOME Online Accounts IMAP accounts connect, custom launcher icons stay,
and Hylki speaks Spanish.

- **Fixed: IMAP and SMTP accounts from GNOME Online Accounts did not
  connect** (#254). They were listed and imported, but Hylki chose the TLS
  mode from the port number and verified every certificate, so a server on
  a port of its own, or a home server whose self-signed certificate was
  accepted in GNOME Settings, was refused. The TLS mode of each server, the
  certificate choice and whether SMTP signs in now come from GOA and are
  stored on the account (`[accounts.security]`). The password is read from
  GOA at every connect, and server changes made in GNOME Settings reach the
  account at startup and while Hylki runs, which also brings accounts
  imported earlier up to date. The wizard's hint names IMAP and SMTP
  accounts, and a GOA account's editor no longer claims its password is in
  Hylki's keyring.
- **Fixed: a launcher icon set outside Hylki was replaced at every start**
  (#252). An icon set with a menu editor, by hand or from an icon pack now
  stays until an icon is picked in Settings or the first-run wizard.
  Settings says when the launcher shows such an icon, and the wizard only
  applies an icon that was actually picked. A launcher copy the user made
  is edited in its `Icon` line alone under the Flatpak too.
- **New: Spanish,** by Daniel Miguel (#251). "Today, {time}", the
  "{shown} of {total}" counters, the lightbox caption and the attachment
  count can now be translated, the count with a proper plural. In a
  language other than English, a special folder the server calls by the
  usual English name ("Sent Items", "Junk Mail") shows the translated name;
  English and folders named otherwise are unchanged.
- **Updated: French,** by frenchy82 (#250).
- **Changed: the first-run wizard is on the brand blue,** with the
  Cantarell wordmark and amber buttons, and holds the light scheme while it
  is open. The About window's wordmark is set in Cantarell, 180px wide.

## 1.40.1-beta.1 — 2026-09-22

Catch-up release: the beta channel is brought level with stable 1.40.0. No
changes of its own: see the 1.40.0 section below for what is in it.

## 1.40.0 — 2026-09-22

A new app icon, drawn by Yiannis Ioannides (#249).

- **New: the app icon is an opened envelope** (#249, closes #229). The
  icon Yiannis Ioannides drew for Hylki is an airmail envelope with a
  letter showing, on the GNOME icon grid, with a hazard-striped twin for
  the beta. Every install shows it once on the first start of 1.40, as
  the 1.23 and 1.35 icons did; a choice made afterwards in Settings →
  Appearance → App icon stands. The two-tone envelope that was the default
  since 1.35 stays in the gallery as "Wave", and its full-size drawing is
  labelled "Wave, full size".
- **New: a symbolic app icon.** The same drawing as a 16px symbolic icon,
  installed by the Flatpak, the RPM and install.sh under
  `co.hyprlab.Hylki-symbolic`. The tray icon's white and black options
  now draw it instead of the reader's unread-mail glyph; the three tray
  choices are unchanged.
- **Changed: the About window shows the new wordmark,** the script
  lettering with the icon beside it, in black or white to match the
  theme.
- The README, the repository credits and the website name Yiannis
  Ioannides for the icon and the wordmark.

## 1.39.3 — 2026-09-22

A conversation's row can say when the last word in it was yours (#236).

- **New: "Show your own replies in the message list"** (#236, Settings →
  Conversations, off by default). A row in the Inbox describes the last
  message that arrived, because that is all the folder holds: the reply you
  sent is filed in Sent, so a conversation you had answered minutes ago
  still showed the other side's words, their name and their time, and only
  opening it said otherwise. With the setting on, the row speaks for the
  conversation's newest message wherever it is filed: sender, preview and
  time. The lookup that counts a conversation across folders (#222) now
  returns that message in the same scan, so a page of rows asks the cache
  no more often than before. Drafts are counted but never shown that way,
  since a reply still being written is not one the other side has heard,
  and Trash and Junk stay out as they do for the reader. Off, which is how
  Hylki has always behaved, remains the default: the folder has the last
  word. Suggested by [@aia832003](https://github.com/aia832003).

## 1.39.2 — 2026-09-22

A reply quotes the message it answers as it was written (#248).

- **Fixed: a reply flattened the message it answered** (#248). The original
  was turned into plain text before being quoted, so every level of quoting
  in it collapsed into a single bar: an answer to an answer lost the shape
  of the conversation, and the block tags dropped on the way left a blank
  line behind. A forward has kept the original's formatting since #52, and
  a reply now takes the same path: the body goes through the same
  sanitizer, which strips scripts, event handlers, styles and dangerous
  URLs and keeps the structure. Reported by
  [@EmmanuelP](https://github.com/EmmanuelP).
- **Fixed: quoted plain-text mail arrived as one paragraph.** The line
  breaks of a plain-text message live in its styling (`white-space:
  pre-wrap`), which the sanitizer removes along with everything else it
  does not keep. They are now written into the markup before it runs,
  whether the whole message is plain text or only some of its parts are.
  This was true of a forward and of Edit as New Message before this
  release, and is fixed for them too.
- **Fixed: a quote opened on a blank line.** Every message written in the
  composer starts on one, and quoting such a message carried it in as the
  first line of the quote. Empty blocks at the start and the end of a
  quoted body are now dropped.

## 1.39.1 — 2026-09-21

A window opened from the tray icon comes to the front (#247).

- **Fixed: the window opened behind the other apps** (#247). Asked for from
  the tray icon, the window was drawn but left under whatever was in front of
  it. An X11 window manager drops an activation request whose timestamp is
  older than the last thing the user did, which is how an app that takes its
  time starting is kept from stealing the focus; GTK takes that timestamp
  from the last input event the app itself saw, and a tray click belongs to
  the panel, so the request always lost. Hylki now sends the activation by
  hand with the timestamp that means "now", which muffin, mutter, xfwm4 and
  their kin answer by raising the window. X11 and Xwayland only: Wayland has
  no such message, and there the window already comes forward. Every raise
  that answers a click from outside the app goes the same way: the tray item
  and its menu, a notification, a second launch. Reported by
  [@mfreeman72](https://github.com/mfreeman72).

## 1.39.0 — 2026-09-21

JMAP accounts with Stalwart in the provider list (#245), a message zoom for
the reading pane, a certificate-name waiver for shared hosting (#246), the
Mailfence log read and answered (#226), notification buttons chosen in
Settings (#244), the mailto: registration surviving an app icon (#242), the
software-centre listing rewritten, and the French translation brought up to
date.

- **JMAP** (#245). A fourth protocol beside IMAP, POP3 and Graph, for
  Stalwart, Fastmail and any other JMAP server (RFC 8620 and 8621): one
  server address, no SMTP settings. The worker's JMAP path is a child module
  of `worker.rs` (`src/worker/jmap.rs`) so it shares the parsing pipeline:
  a message's raw bytes come from the blob download and go through
  `render_raw` and `extract_attachments` like an IMAP fetch. Mailboxes
  arrive with their roles, read state, stars and tags are the server's own
  keywords, a message keeps its id across a move, and threading uses the
  Message-ID, In-Reply-To and References the listing carries. Sending goes
  through `EmailSubmission` after an import into the Sent folder, so the
  copy is cached before the send is reported done (#199); a refused
  submission takes the import back out. Marking spam or not spam sets
  `$junk` and `$notjunk`, which Stalwart's filter learns from. New mail
  arrives over the server's EventSource channel when push is on for the
  account, with the poll as the fallback. The session resource is read at
  `/.well-known/jmap`, following the redirect by hand because ureq drops
  the Authorization header when it follows one; a server names itself in
  that session with the host it was set up with, so an address typed as a
  URL with its scheme stands in for that origin (a server on a private
  network or behind a tunnel), while a URL on another host (Fastmail's
  blob host) is left as advertised. Locate looks in the cache first, since
  Stalwart's full-text index does not answer a header filter on
  Message-ID. Settings gets JMAP in the Incoming Protocol row, which hides
  the SMTP rows, and a Stalwart (JMAP) provider entry with its mark; the
  wizard follows; Test Connection checks the session only. Proven against
  a Stalwart v0.16 container, folder management included; an ignored live
  test (`JMAP_LIVE=url,user,pw`) runs the wire path against any server.
  Requested by [@vieira-temes](https://github.com/vieira-temes).
- **Message zoom.** Ctrl++ and Ctrl+- step the reading pane's message
  through 50% to 250% (the = key and the keypad count too), Ctrl+0 goes
  back to the default. CSS `zoom` on the root of each sandboxed frame, so
  px-sized text in a sender's HTML grows with the rest while the card
  headers, the subject and the toolbar keep their size; a running reader
  applies it in place through the wrapper script and re-fits the frames, a
  fresh render carries it in the frame's injected sheet. The keys last the
  session and carry into pop-out windows; **Settings → Reading → Default
  zoom** is where every launch starts, stored as `reader_zoom` in
  `privacy.toml`, and applies at once when changed. A chip beside the
  Reader View switch shows the percentage while it is away from the
  default, answers the pointer like a button, and a click on it returns to
  the default. Reader View keeps its 44em measure.
- **Accept a certificate for another name** (#246). Shared hosting serves
  mail for many domains under one certificate in the host's own name, so
  the address a person is given fails the name check while the certificate
  itself is sound. The account editor's new switch waives that one check
  for the account's IMAP, POP3 and SMTP connections (an alias with its own
  SMTP included); the chain is verified as before. Stored as
  `tls_accept_hostname_mismatch` in `accounts.toml`; hidden for JMAP,
  which runs over rustls. The connection test names the switch when the
  failure is the name check. The test's result and the notification cards
  can be selected and copied, which until now took a screenshot. Requested
  by [@SoloRobo](https://github.com/SoloRobo).
- **Mailfence, from the log** (#226). The 1.35.3 ladder was right: the
  summary fetch is unreadable with the preview items along, in both the
  ENVELOPE and the raw-header form, and loads the moment they are left
  out. Two things follow. The mode a stepped-to fetch actually loads a
  folder with is now remembered per account in the state file
  (`fetch_modes`), so a launch starts there instead of spending two failed
  fetches and two reconnects first; only a mode that has loaded something
  is remembered. And the bodies: the log had the person's clicks answered
  with a FETCH carrying no message, which `load_body` took for an empty
  message, showed as one, and cached. A message is now asked for three
  ways before the fetch gives up (`BODY.PEEK[]`, `RFC822`, then the header
  and text as two items joined back into one), each empty reply logged
  with its shape; if none works the open fails with an error naming the
  message rather than showing a blank, nothing is cached, and a blank an
  earlier build cached reads as a miss. The summary FETCH itself now goes
  through the conversation log, and a parser error's byte-array dump is
  cut to its length there.
- **Notification buttons** (#244). A new-mail notification about one
  message carried Mark as Read and Archive; Delete, Reply, Forward and Mark
  as Spam join them, and Settings → General → Notification Buttons picks
  which appear: three at most, which is what the desktop shows anyway, so
  once three are on the other switches grey out until one is turned off.
  Delete goes to Trash by the same path as the Delete key, with the usual
  undo; Reply and Forward open the message and then the composer. Stored
  as `notification_buttons` in `privacy.toml`.
- **Fixed: choosing an app icon lost the mailto: registration** (#242).
  The icon chooser writes a copy of the launcher into the user's
  applications directory, and from then on GIO consults only that
  directory's `mimeinfo.cache` for the app id, which masked the Flatpak
  export's entry; the sandbox cannot run the host's
  `update-desktop-database`. The app now rebuilds that cache itself, in
  the tool's own format, whenever its launcher copy is written, found
  unchanged at startup, or removed; an install that already has the copy
  is repaired on its next start. Reported by
  [@Adidiii](https://github.com/Adidiii).
- **The software-centre listing** (`metainfo.xml`) says what the app is
  today: the summary reads as the README's subheading, the description
  names the protocols and groups the features the way `docs/FEATURES.md`
  does. The desktop file's comment matches.
- **AppImage build, not shipped** (#235). `tools/build-appimage.sh` and a
  `workflow_dispatch`-only workflow produce one; the Flatpak and the RPM
  remain the two packages that ship.
- **French translation** brought up to date for the 1.38 strings
  ([@frenchy82](https://github.com/frenchy82), PR #243).

## 1.38.0 — 2026-09-21

Four requests from one Exchange user (#237, #238, #239, #240), the cause of
the unified-inbox conversations that showed one message (#236), a list
preview that showed a zip file's bytes (#241), the French translation
brought up to date, and accounts named by their nickname.

- **Ctrl+Enter sends** (#238). Caught in the composer's capture-phase key
  handler, so it works with focus in the body's web view as well as in the
  address and subject rows, and ahead of the recipient list's own Enter so
  one press never both accepts a suggestion and sends. It goes through the
  same Send input as the button: an unaddressed message is refused, a
  scheduled one is queued. Listed in the shortcuts window. Requested by
  [@rferrali](https://github.com/rferrali).
- **The signature sits above the quoted message** in a reply or forward
  (#237), as Apple Mail and Thunderbird place it; **Settings → Composing →
  Signature in replies** puts it below again, which is what Hylki did before.
  Stored as `signature_position` in `privacy.toml`. The composer assembles
  its opening content in that order for every format; a signature added on
  a From switch, where the previous account had none, is inserted above the
  quote too, in rich text by the DOM and in the Markdown and HTML sources by
  finding the quote in the text (the quote's tags in HTML; the first `> `
  line and the attribution above it in Markdown). Drafts keep their
  signature where it was saved. Requested by [@rferrali](https://github.com/rferrali).
- **Forwarding carries the attachments** (#240). Every forward goes through
  one path, built like Edit as New: the body and the attachments may still
  be on the server, so each is fetched at most once with the message held
  in `pending_forward`, and the reply re-enters. The files are staged to a
  private temp directory and handed to the composer as paths, where they
  appear as attachment chips. A reply deliberately does not do this: the
  sender already has what they sent. Requested by [@rferrali](https://github.com/rferrali).
- **Hidden folders** (#239). Any plain folder can be hidden from its
  context menu in the sidebar. The paths are kept on the account
  (`hidden_folders` in `accounts.toml`) and the worker leaves them out of
  every listing, so the sweep, the watchers, the counts and the index all
  stop at once; a running worker is told through `SetHiddenFolders` and
  lists again. A sub-folder follows its parent; role folders cannot be
  hidden, since mail is filed into them. The account editor lists the
  hidden folders under Special Folders, each with a Show button. An
  Exchange server lists its calendar, contacts, tasks, notes and journal
  folders over IMAP as if they held mail, with Outbox, Sync Issues,
  Conversation History, Scheduled and Snoozed: these are hidden once, the
  first time such an account is listed, and only when the listing looks
  like Exchange (at least two of Calendar, Contacts, Tasks and Journal at
  the top level), so a lone Notes folder elsewhere is left alone. The look
  is noted on the account as done, so a folder brought back stays back.
  Requested by [@rferrali](https://github.com/rferrali).
- **Fixed: a conversation opened from Inboxes showed only its newest
  message** (#236). The list groups its rows over the rendered window, so
  a collapsed row carries the oldest member within that window, but the
  click handling decided head-ness over everything the list holds. When a
  conversation's start lay past the window, the row was taken for a reply
  picked out of an opened-up thread and shown alone, with no look in the
  cache for the rest. Five inboxes merged newest first push a
  conversation's start past the window within days, which is why the
  unified view hit this and a single folder rarely did. Head-ness is now
  judged over the grouping the rows were built from, the window is 500
  rows rather than 200, and every account's Sent folder is indexed at
  startup rather than on its first visit, so replies sent from another
  client join a conversation without the folder being opened by hand.
  Reported by [@aia832003](https://github.com/aia832003).
- **Fixed: a message whose whole body is a file showed the file's bytes as
  its preview** (#241). The summary fetch already left the preview blank
  for a non-text first part, but the deeper `BODY[TEXT]` re-read had no
  such check and decoded the base64 body. That read now applies the same
  rule, taking a preview from a file-first message only when its body is a
  multipart with a text part inside, and a decoded preview that reads as
  binary is dropped on every path. Rows already cached with the garbage
  carry replacement characters, so the garbled-row re-read clears them.
  Reported by [@7system7](https://github.com/7system7).
- **Fixed: conversation members are marked read as they scroll into view
  again.** The rename changed the reader script's dataset reads from
  `vireo*` to `hylki*` while the body attributes stayed `data-vireo-*`, so
  the viewport observer behind "When displayed" and "After two seconds"
  was never installed, and the open-scroll anchor, the newest-message
  landing, the card palette's delay and the "Copied" label were silenced
  with it.
- **Accounts are named by their nickname** in the Mail Accounts list, as
  the sidebar names them, with the address beneath; the editor's field is
  called Nickname, says where the name shows up, and comes first.
- **French** ([#234](https://github.com/hyprlab/hylki/pull/234),
  [@frenchy82](https://github.com/frenchy82)): the 1.35 to 1.37 strings,
  115 in all; 1345 of 1356, with the strings this release adds left.

## 1.37.0 — 2026-09-20

Two things asked for in #232 — the browser a link opens in, and editing a
message as a new one — four more parts for Focus Mode, two fixes it exposed,
and the repository itself rebuilt around #230.

- **The browser links open in** (#232). **Settings → System → Links** names
  it: the desktop's own default, "Ask each time" (the desktop's app chooser,
  which can be told to remember), or any browser registered for `https`,
  launched by its desktop entry. A chosen browser that is no longer installed
  falls back to the default road out rather than swallowing the click, and a
  `mailto:` link still goes to whatever opens mail. Inside the Flatpak sandbox
  the host's applications cannot be seen, let alone launched, so the list is
  empty there and the group says so: the choice is between the default and the
  chooser, which is what the portal offers. Stored as `link_browser` in
  `privacy.toml`. The combo's handler is connected after its list is filled —
  giving a `ComboRow` a model moves the selection to the first row, and read as
  a choice that wiped a stored browser the moment the pre-warmed Settings
  window was built.
- **Edit as New Message** (#232), in a message row's context menu and a reader
  card's. A copy of the message opens in the composer — the same recipients,
  subject, body and attachments, none of the threading headers and no tie to
  what it was copied from — so sending it sends a new message and the original
  stays where it is. The body is the message's own HTML, sanitized the way a
  forward's is, not a quote of it. Body and attachments are fetched first when
  they are not cached, and attachments are staged to a private temp directory
  the way a queued message's are (that staging is now shared).
- **Focus Mode: four more switches**, in Settings → Appearance with the rest of
  the mode's parts. **Hide the preview text** (on by default) makes
  `list_preview_lines()` return 0 while it holds — only the drawing changes, so
  the workers keep fetching preview text and it is back the instant the mode
  ends, unlike switching previews off in Settings. **Hide the subject** (off
  unless asked for) leaves rows as the sender, the date and their own marks;
  the tag chips share the subject's line and go with it. **Fold the sidebar to
  the icon rail** (on by default) shows unread dots in place of counts whatever
  the Sidebar preference says: the rail is now wanted by three things — a
  narrow window, this part, or the user's own collapse (`rail_wanted()` /
  `sync_rail()`) — and only the last is ever saved, with the sidebar's layout
  borrowed while the part holds (`sidebar_layout_borrowed()`) so the mode hands
  back exactly the sidebar it took over. **Start in Focus Mode** (off) decides
  what `enabled` starts each launch as, written back at once so the file, the
  menu's check item and the window agree from the first frame. A new part is
  ticked by default in `Default` *and* in serde, so an existing `focus.toml`
  picks it up on upgrade; "Hide the subject" is the deliberate exception.
- **Fixed: the reading pane's right-hand actions fold into the ⋯ menu again.**
  The threshold is measured once at startup — the headerbar's natural width,
  less the window controls, less the buttons — but Focus Mode wraps every
  action button in a revealer, and an unrevealed revealer measures 0. The
  header's width no longer counted the buttons while their widths were still
  subtracted, so the base came out at -268px, the breakpoint at 222px, and the
  pane's own 400px floor kept it out of reach for good. What is taken off the
  row is now what the row counted for it at that moment — the revealer — and
  the base is floored at 0. Watch the `reader toolbar: … → collapse below Tpx`
  line at startup: base ≈ 142px, threshold ≈ 630px.
- **Fixed: the hovering sidebar dims the window behind it.** With a theme on,
  sliding the sidebar out over a narrow window covered everything behind it in
  a flat sheet of colour: libadwaita paints the scrim as
  `overlay-split-view > dimming { background: var(--shade-color) }`, and the
  themes were handing `shade_color` the palette's opaque `border` role. It
  keeps libadwaita's own translucent black now (7% light, 25% dark).
- **The repository, rebuilt** (#230, reported by @yioannides). The README is
  the front door again at 152 lines instead of 667, and what it carried is in
  `docs/`: FEATURES, DOCUMENTATION (accounts, OAuth, cloud attachments,
  Markdown and HTML, OpenPGP, the Files entry, privacy, and what is kept on
  disk), KEYBOARD_SHORTCUTS, INSTALLING, BUILDING, MANIFESTO, CONTRIBUTING,
  CREDITS, LICENSE and RELEASING, with `docs/README.md` as the index. The
  README's artwork moved to `data/repo/` (the metainfo screenshot URL and
  `tools/gen-app-icons.py` follow it).
- **Contributors are data, not source.** `data/CONTRIBUTORS` and
  `data/TRANSLATORS` hold the names, one per line as `Display Name <handle>`
  with a translator's languages after a dash; `src/app.rs` reads them with
  `include_str!`, so crediting somebody is a line in a file. **About gains a
  "Translated by" list** from the second file. What each person did stays in
  `docs/CREDITS.md`. EmmanuelP joins the names shown in About, having been
  credited in the README's prose for several releases.
- **Release pages carry three parts now**: the highlights, the pull requests
  GitHub generates for the tag (or the release's own commits where the work
  landed without one), and the compare link. `tools/release-notes.sh`
  assembles all three; the format is `docs/RELEASING.md`.
- **`tools/check-docs.py`** keeps the above from drifting back: it fails on a
  broken relative link or anchor anywhere in the repository, a README over its
  180-line budget, a `docs/*.md` missing from the index or linked from nowhere,
  artwork under `docs/`, unexpected top-level Markdown, a "Vireo" outside the
  changelog, and a CONTRIBUTORS or TRANSLATORS line About would silently drop.
  Where each kind of writing goes is a placement table in
  `docs/CONTRIBUTING.md`, and the check is a step before a tag.
- `HYLKI_SHOWCASE_SCROLL` now scrolls the About window too, and
  `HYLKI_SHOWCASE_PEEK` takes a list of seconds (`=7,10`), working the sidebar
  toggle at each — how the borrowed-layout paths were checked without input
  injection.

## 1.36.0 — 2026-09-19

Three features: meeting invitations are read and answered from the reader, a
mailing list can be left with one button, and Focus Mode strips the window
down to what is being read.

- **Meeting invitations** (#223). A message carrying a `text/calendar` part
  now shows the meeting at the top of its card rather than only the prose
  the sender's calendar wrote for clients that cannot read the part: the
  event's name, when it runs (in the reader's own clock and zone, with
  "Repeats weekly" for a series), where it is, who organised it and how
  many are invited — with **Accept**, **Maybe**, **Decline** and **Add to
  Calendar** beneath. An answer is the reply RFC 5546 asks for: the same
  event sent back with `METHOD:REPLY` and one attendee, the reader, with
  their `PARTSTAT` — mailed to the organiser as the `text/calendar` half of
  a two-part message, from the address that was invited (the alias, when it
  was one). `SEQUENCE` and `RECURRENCE-ID` ride along, so an answer to a
  moved meeting or to one occurrence of a series lands on the right thing.
  No copy is filed in Sent; a send that fails queues in the Outbox like any
  other. Answers are remembered in `invites.toml`, so the meeting opened
  again says "You accepted this invitation on <date>" and marks the button;
  a meeting answered elsewhere reads its standing off the invitation's own
  attendee line. A cancellation says so and offers nothing to answer; a
  reply from somebody else says who answered and how. "Add to Calendar"
  hands the part, as it arrived, to whatever application opens calendar
  files, through the attachment launcher chain.
- **The calendar reader** (`src/invite.rs`) is the app's own: unfolding,
  quoted parameters, text escapes, a `VALARM`'s fields kept out of the
  event, times as UTC, as a wall time in a named zone, as a bare all-day
  date or floating, and `DURATION` where there is no `DTEND`. A `TZID`
  GLib knows goes through the zone database; one it does not — Exchange
  writes Windows names like "W. Europe Standard Time" — falls back to the
  `VTIMEZONE` in the same document, whose `STANDARD`/`DAYLIGHT` offsets and
  yearly rules are evaluated for the event's own date. It runs with the
  sender check, off the raw message at the fetch, so IMAP, Graph and POP3
  all get it, and rides with it into the cache.
- **A calendar part counts as an attachment** now, on both paths that
  decide that (BODYSTRUCTURE and the parsed message), and an unnamed one is
  named `.ics` for its type — so a meeting request shows a paperclip and
  its file can be saved or opened like any other.
  SCHEMA/RENDER_VERSION go to 19: checks stored by earlier builds know
  nothing of invitations, and the attachment lists and "already scanned"
  marks were made under the old rule.
- **One-click Unsubscribe.** A message whose headers offer a way off its
  list (RFC 2369 `List-Unsubscribe`, RFC 8058 `List-Unsubscribe-Post`)
  carries a banner between its card header and body with an Unsubscribe
  button. After a confirmation the app leaves the list itself, with no
  browser wherever the list allows it: the RFC 8058 one-click POST first;
  failing that, or for a `mailto:` handle, a short request mailed from the
  account the message arrived in, as the alias it was addressed to, with no
  Sent copy; only a list that offers nothing but a web page opens the
  browser, and the button says so. Lists left are remembered in
  `unsubscribed.toml` by `List-Id` (or the From address), so a later
  message from the same list says when it was left and still offers the
  button.
- **The unsubscribe scan reads the body too**, for the great deal of bulk
  mail that carries no header at all: an anchor whose text, URL or
  surrounding sentence says unsubscribe (in any of eleven languages), an
  image link with alt text, a `mailto:` link, and in plain text a URL on
  the line of the word, "send an email to X" and "reply with UNSUBSCRIBE" —
  the last two needing no browser either. A handle written without its
  angle brackets, without a scheme, or with the header on a MIME part is
  read as well. Proven over a corpus of 275 real messages (45 by header, 96
  by body alone).
- **Focus Mode** (Ctrl+Shift+F, the main menu, Settings → Appearance). The
  reading pane's toolbar folds into its ⋯ menu, the message list's search,
  filters, count and sort fold into a ⋯ of their own, the sidebar's
  accounts go and its unified rows fold up, the list's avatars go and
  previews drop to one line, and every message opens in Reader View. Each
  part is a switch of its own; the set is saved in `focus.toml` and applied
  over the ordinary settings, which it never changes. Everything slides and
  fades over 320ms and comes back the same way.
- **A change to how list rows look now reaches the rows already drawn.**
  Avatars, logos, Gravatar, preview lines, the date style, the recipient
  column and colouring were all kept by the page-growing shortcut in the
  list's rebuild whenever the messages themselves had not changed; a
  `rows_stale` flag now forces those rebuilds.

## 1.35.4 — 2026-09-19

A Reader View shows any message as its content alone, and the web processes
behind closed composers, pop-outs and prints now end with them instead of
living on for the rest of the session.

- **Reader View.** A labelled switch on the account chip's line of the
  reader header rebuilds every message of the open conversation from its
  content alone: headings, paragraphs, lists, quotes, links, real pictures
  and data tables, set in one uniform sheet that follows the app's theme
  and accent. The sender's stylesheets, layout tables, colours, fonts,
  hidden preview text, tracking pixels and nested links are gone.
  `src/reader.rs` parses the body with html5ever into a DOM and emits a
  fresh minimal tree (layout tables become blocks, data tables are kept,
  MJML's zero font sizes are not treated as hiding). The quote fold works
  in the reader document as it does in the ordinary view. The choice
  follows into popped-out windows and prints what it shows.
- **Settings → Reading → Reader View** offers a switch to show or hide the
  header's switch and a choice for what happens when a message is opened:
  keep the switch where it was last set (the default), or start every
  message in Reader View or as sent. Stored as `reader_switch` and
  `reader_default` in privacy.toml.
- **Web processes end with what used them** (#221). A session monitor
  showed six WebKitWebProcess instances under Hylki after a few hours, 170
  to 450 MB each, while the exported log's process tree said 481 MB: inside
  the Flatpak sandbox WebKit starts its web processes through flatpak-spawn,
  outside the sandbox's `/proc`, so the report only ever saw a 6 MB proxy
  for each. Two things kept them alive. The composer's root held itself
  through its key controller, and the editor's controllers, message
  handlers and toolbar buttons held the view strongly, so a closed
  composer's whole widget tree stayed for the session. And letting go of
  every handle is not enough anyway: WebKitGTK keeps references of its own
  to an unparented view, so it is never finalized and its process never
  exits. The cycles are broken with weak references, and every owner that
  is done with a view now ends its web process explicitly: the last editor
  handle a beat after the composer's slide-out, the Settings signature
  editor when its page is left or the window hides, pop-out windows, and
  both print paths once the job is over. The Memory section of the exported
  log lists the WebKit views alive by role and says that their processes
  are outside its totals.
- **Greek translation** updated (PR #231 by @yioannides): the three strings
  1.35.3 added. After this release's template refresh (1247 strings, the
  Reader View settings) Greek stands at 1237.

## 1.35.3 — 2026-09-19

A Mailfence account shows its mail, replies through Proton Bridge join
their conversation, and the theme chooser shows each theme as a window.

- **Mailfence accounts no longer show an empty list** (#226). The server's
  reply to the message-list fetch could not be read by the IMAP parser on
  either of the two ways the app asks, ENVELOPE or raw headers, because
  both carried the list-preview items (`BODY.PEEK[1]<0.N>` and
  `BODY.PEEK[1.MIME]`) Mailfence is known to answer badly. The retry after
  an unreadable reply now walks a ladder instead of flipping one switch:
  ENVELOPE with previews, headers with previews, ENVELOPE without
  previews, headers without previews. Once the preview items are found to
  be the trouble, every preview read for the account is skipped for the
  session, since a rejected reply leaves the connection unusable. Only
  parse errors step the ladder; a dropped connection is retried once as it
  was. The backfill steps the same ladder.
- **A readable error instead of a wall of numbers.** The status bar showed
  the parser's error as it came, the whole reply as byte values. It now
  says the reply could not be read and quotes its first line; the exported
  log keeps the full text.
- **Replies through Proton Bridge join their conversation.** Message-IDs
  are stored lowercased so threads match however a client spelt an id, and
  a reply carried those lowercased ids in In-Reply-To and References.
  Bridge looks the parent up by its exact id, found nothing, and filed the
  sent copy with no threading headers. Every exact spelling seen while
  parsing is now kept (`msgid_case`) and a message being sent, queued or
  saved as a draft gets its ids spelt back the way they arrived.
- **The Contacts page says "No Contacts"** when there is no address book,
  instead of "Loading Contacts…" forever. Both strings are translatable.
- **Settings → Mail Accounts draws the Gravatar** in the account circles,
  as the sidebar and the editor preview already did.
- **The theme gallery draws each theme as a small window**, in the style
  of the GNOME Settings appearance chooser: header bar, sidebar with its
  selected row, content pane with a card and an accent button, light on
  the left and dark on the right. The System card reads the desktop's
  accent colour and follows it when it changes.
- **New icon and wordmark art.** The default icon, its development twin
  and the full-size gallery entry come from fresh sources, and the wizard
  and About window draw the wordmark from a PNG master, since neither
  librsvg nor gdk-pixbuf renders the mark's soft shadow.
- **Themed dividers read as shadows.** The sidebar and rail divider uses
  libadwaita's own border shade, and the list/reader divider is painted a
  fifth darker, so neither reads as a bright stripe on a themed window.
- **Greek translation** (PR #227 by @yioannides, with the bulk of the
  strings generated by @somepaulo): 1234 of 1238 strings.

## 1.35.2 — 2026-09-18

A conversation's message count now counts the whole conversation, not just
the part filed in the folder you are looking at.

- **The number on a conversation counts every message in it** (#222). The
  chip on a thread row only ever counted the messages in the folder being
  shown, so any conversation you had answered was short by exactly the
  replies you sent. The count is now taken across the account's folders, so
  it matches what the reader shows when the row is opened: replies from
  Sent included, Trash and Junk left out, and a message filed under several
  Gmail labels counted once rather than once per label. A conversation
  whose other messages all live elsewhere now shows a count where it showed
  none before; that chip has no caret, because there is nothing in this
  folder to expand. The lookup runs on the account's own worker and never
  touches the network, so the counts settle a moment after the list paints.
  Reported by @p-mitana.

## 1.35.1 — 2026-09-18

The brand assets in their final form, and a welcome wizard that follows
the theme.

- **The welcome wizard is on the theme's own ground.** The brand yellow
  is gone: the window, cards, hints and the icon gallery take the light or
  dark colours of the theme, and the wordmark switches to its light-lettered
  version on a dark ground. The About window and the carry-over notice
  follow the same rule; the About wordmark is wider, and the carry-over
  notice carries the wordmark above its title.
- **The final icon set.** Every app icon comes from the latest export, and
  two entries join the end of the gallery: the default drawn at full size
  rather than to the GNOME icon grid, and the classic yellow icon. The two
  bird envelopes now come after the plain ones.
- **About shows this release's notes only,** with a button to the full
  history on GitHub; the Changelog page is gone, and the contact row is
  just the address.
- `HYLKI_SHOWCASE_CARRY_OVER=1` opens the carry-over notice on demand, for
  checking it by hand.
- README: current screenshots in light and dark.
- Portuguese (pt_PT, pt_BR) translations brought up to date (#224, [@somepaulo](https://github.com/somepaulo)).

## 1.35.0 — 2026-09-18

The first release under the Hylki name.

- **Vireo is now Hylki.** Same app, new name and icon: app ID
  `co.hyprlab.Hylki`, binary `hylki`, site hylki.hyprlab.co, repository
  hyprlab/hylki. The first start carries a Vireo (or Veem) install's
  accounts, settings and cached mail across — renamed in place beside a
  native install or a rebased Flatpak, copied out of the old app's sandbox
  otherwise — and copies keyring entries as each is first needed. Nothing
  of the old app's is changed or removed; a notice says what came over and
  how to remove it. The GNOME Files extension is replaced by the Hylki one,
  start-at-login is asked for again under the new ID, and an old
  per-user launcher copy is cleared once its app is gone.
- **New app icon and gallery.** The Hylki envelope is the default (every
  install gets it once, whatever it had chosen) and the gallery is eight
  envelope variants; the birds, colours, patterns and classic icon are
  gone. The beta wears the envelope's hazard-striped twin.
- The welcome wizard and About window carry the Hylki wordmark.
- **Freed memory goes back to the system.** A log from 1.33.4 showed the
  process at 2.17 GB with 270 MB in use: the rest had been freed but the
  allocator held on to it. The allocator is now tuned before the first
  allocation, an idle timer returns held memory every 30 seconds when there
  is enough of it, the gallery's thumbnail and PDF caches are bounded, and a
  preview retry remembers its answer instead of re-fetching the same rows on
  every sync (#221).
- The Message-IDs of sent mail, exported log file names and temporary
  directories use the new name.

## 1.33.4 — 2026-09-18

A background loop that could hold a mailbox at several gigabytes, the
conversation row staying selected for your own replies, and more air under
the split reply.

- **Attachment prefetch no longer re-fetches a message it cannot finish.**
  A message the background attachment prefetch popped but could not finish
  (OpenPGP mail, which is left for an explicit open, or a read that would
  not parse) was never marked checked in the cache, and the resync the
  prefetch triggers queued it again at once: a full download of the same
  message several times a second, each followed by a folder listing and a
  rebuild of the message list, for as long as it stayed among the newest
  rows. PGP/MIME mail always carries the attachment flag, so any PGP user
  with a recent encrypted message sat in that loop; one user's log showed
  1,796 cycles in eight and a half minutes and the process at 2.6 GB. The
  prefetch now remembers every message it has tried this session
  (`ATTACHMENT_PREFETCH_TRIED`, checked by `queue_attachment_prefetch`) and
  never queues one again; a body prefetch whose read fails is likewise given
  up for the session; and a preview the BODY[TEXT] retry also finds empty is
  not asked about again on every sync (`PREVIEW_GIVEN_UP`). Regression test
  `attachment_prefetch_never_requeues_a_message_it_already_tried`.
- **Conversation row stays selected for your own replies** (#220, reported
  by [@p-mitana](https://github.com/p-mitana)). The #211 fix let a card
  with no row of its own keep the row of the conversation it was read in
  with, but judged "part of the conversation" by what the list had handed
  the reader. Your own replies are not in that set: the app pulls them in
  from Sent afterwards, under ids of its own that the list never listed, so
  clicking one of their cards still deselected the thread. The reader's
  selection now travels with the conversation as the app has it, Sent
  members included, and the list widens what it emitted by that before
  looking the row up.
- **Reader header under the split reply.** The header's 4px top padding
  lines the account chip up with the list's first row; with the split reply
  open above the reader there is no row to line up with and the subject
  block started right under the composer's grab strip. An under-split class
  gives it 18px there; a bar (warning, blocked content, find) keeps its
  20px.

## 1.33.3 — 2026-09-18

The exported log now says where the memory goes, and the tag icon is an
outline.

- **Memory section in the exported log.** Export log (Settings → System and
  the notification centre) opens with a `== Memory ==` section, written for
  the "Vireo is using N GB" report where the first question is always
  whether it is the mail index, a session cache, WebKit or the graphics
  driver. It lists the process tree as the kernel sees it (the app,
  WebKit's web and network processes and the helpers, each with resident
  size, proportional set size, heap and thread count, plus an honest total
  that counts shared pages once); what the C allocator holds live versus
  freed-but-held (`mallinfo2`); how much of that is Rust code (a counting
  `#[global_allocator]` in `memory_report.rs`), how much is SQLite, and how
  much is left to GTK, WebKit and the other libraries; the GTK renderer and
  the graphics driver libraries loaded, flagged when a software Vulkan or GL
  path is compiling shaders through LLVM inside the process; the mail index
  by folder, unified slice, tag view and the list's own copies, as message
  counts and bytes; and every session cache with its budget where it has
  one and an "unbounded" marker where it does not (bodies, attachments,
  conversations, undo, carried replies, sender checks, gallery thumbnails
  and PDF pages, sender logos, contact photos, gravatars, account pictures,
  rendered circles, console). Each cache module exposes a `cache_stats()`
  for it; `RamCache` gained `len`/`bytes`/`budget`. Nothing in the section
  is translated: it goes into the log file, which is English like every
  other line in it. Measured on a VM with no GPU acceleration, this showed
  the main process at 422 MB of live heap with 20 messages indexed, of
  which Rust code held 2.8 MB and SQLite 3 MB: the rest was the software
  rendering path, not mail.
- **`VIREO_SHOWCASE_MEMORY=/path.txt`** writes that export there without the
  file chooser, after `VIREO_SHOWCASE_MEMORY_AT` seconds (default 20) and
  again every `VIREO_SHOWCASE_MEMORY_EVERY` seconds when set, on a real
  mailbox as much as the demo, for watching a session grow.
- **Tag icon: outline style.** The tag glyph in the reader toolbar, the Tags
  submenus, the list rows, the sidebar and Settings is now the outline
  `tag-outline-symbolic`; the filled icon is gone from the icon set and the
  gresource.

## 1.33.2 — 2026-09-17

All Inboxes could sit on "Loading more…" forever when one account could
not answer.

- **All Inboxes no longer loads forever when one account cannot answer**
  (#218, reported by [@7system7](https://github.com/7system7)). The message
  list's tail spinner is driven by one flag, `index_complete`, and in a
  unified view that flag is all-or-nothing: it is true only once *every*
  account's inbox has reported a `BackfillDone`. Several paths never sent
  one, so a single account that could not answer pinned the spinner over
  every account's mail, and because `is_empty_state` also waits on the
  flag, an empty list showed the spinner instead of "No Messages". Three
  fixes. A folder load that ends in failure now closes that folder's
  index, in all four backends: the IMAP request path when no session can
  be established and when the load itself errors, the Graph path when GOA
  will not hand over a token and when the fetch errors, and the POP3 error
  branch — "we tried and could not reach the server" has to end the
  spinner the same way success does, with the connectivity banner
  reporting the failure. A successful IMAP load that came back with less
  than a full first page *is* the whole folder (an uncached folder asks
  for the newest `FIRST_PAGE` of however many the server holds, and a
  cached one is reconciled against the server's complete UID set), so it
  closes its own index instead of waiting for the background backfill's
  turn — that job sits behind every other folder in the mailbox and behind
  the body prefetch, unread sweep and attachment prefetch in the idle
  ladder, so a small inbox could wait a very long time for a spinner that
  had nothing left to load. And `SetFolders` now re-pushes the flag,
  because the set it is measured over is one folder per account and an
  account's folders can arrive well after the unified view opened, most
  visibly with several GNOME Online Accounts each paying a D-Bus token
  round trip before it can list anything. Folders holding a full page or
  more are unaffected: the list stops showing the spinner once it holds
  one. Measured on this desktop: with every account failing to connect the
  flag never became true at all before the fix and now settles once each
  connection attempt has definitively failed; a healthy four-account start
  reached a complete index in 7.8s against 10.4s before.
- **French updated** (PR #217 by
  [@frenchy82](https://github.com/frenchy82)). The thirteen strings 1.33.0
  added: the attachment drawer's show and hide labels, "Show in Message",
  "Save…", and the Settings → Conversations reply-editor rows. French is
  complete again at 1233 of 1233.

## 1.33.1 — 2026-09-17

A MIME part header carrying a non-ASCII character in the wrong place
could kill an account's mail thread, after which that account never
synced again.

- **A non-ASCII part header no longer takes an account down** (#215,
  reported and fixed by
  [@typedev](https://github.com/typedev), PR #216). `mime_header` found
  its header by slicing the line at the name's byte length and comparing
  that slice as a `str`. Header blocks reach it through
  `String::from_utf8_lossy`, so a line such as
  `Content-Description: abcóde` can carry a multibyte character straddling
  byte 25, the length of `content-transfer-encoding`, and the slice
  panicked instead of not matching. The panic landed on `vireo-mail-N`,
  the thread that owns all of that account's IMAP work, so the account's
  wheel turned for good while the others carried on, and because the
  garbled- and missing-preview passes offer the same rows on every sync,
  it never recovered. The prefix is now compared as bytes; a byte-wise
  match against an ASCII name proves the offset is a character boundary,
  so the slices that follow are safe. Two regression tests reproduce the
  reported panic with the fix reverted. Every release since 1.27.0 was
  affected; 1.32.0 widened it by reading the transfer encoding from the
  part's own header block.

## 1.33.0 — 2026-09-17

Replies address a conversation's newest message, a conversation's row
stays selected while its messages are read, the reply editor can open
beneath the reader, and each message in a conversation lists its own
attachments. Conversations have a Settings page of their own, and the
attachment drawer's count is a button.

- **A reply answers the newest message** (#210, reported by
  [@p-mitana](https://github.com/p-mitana), with
  [@yioannides](https://github.com/yioannides)). An untargeted reply
  (toolbar, Ctrl+R, a row's hover palette or context menu) addressed the
  message the reading pane showed at the top, so with "Newest message
  first" off it answered the message that started the conversation. Every
  untargeted reply now goes through one step that picks the conversation's
  newest message from someone else, whatever the display order; send-as
  aliases count as your own addresses. The row palette and menu paths did
  not know about the conversation at all: the list now sends it with the
  action when the row stands for a collapsed thread. And the check for
  "the selected row is the conversation" compared against the first entry
  on screen, which after Sent members are merged in and re-sorted can be
  your own earlier reply; it now compares against the message the reader
  was opened on. Reply decisions log under `vireo::reply` at debug level.
- **The conversation's row stays selected** (#211, reported by
  [@p-mitana](https://github.com/p-mitana)). With expandable conversations
  off, clicking a reply's card asked the list to select a row that does not
  exist, so the list selected nothing and the conversation appeared to
  deselect itself. A reader key with no row of its own now falls back to
  the row of the conversation it belongs to, including messages pulled in
  from Sent, which belong to no row in the folder on screen at all.
- **The reply editor can open beneath the reader** (#212, reported by
  [@p-mitana](https://github.com/p-mitana)). Settings → Conversations gains
  **Reply editor**: above the messages (the default, and the placement so
  far), below them, or following the reading order (above with "Newest
  message first", below otherwise). The bottom slot is the end child of a
  second Paned nested under the reader, so the reader is never reparented
  and each slot has a divider of its own; beneath the reader the composer's
  header carries no window controls and the grab pill sits on the panel's
  top edge. The dragged height is remembered as the panel's own height
  whichever side it is on. Placing the editor between two cards is not
  possible: the cards are one HTML document in one web view.
- **Each message lists its own attachments** (#213, reported by
  [@p-mitana](https://github.com/p-mitana), with
  [@yioannides](https://github.com/yioannides)). The drawer beneath the
  reader gathers every file in a conversation, which left no way to tell
  which message a file came with. Each card now lists its attachments
  beneath its body: type icon, name, size and a save button; a click opens
  the file, images and PDFs in the lightbox. The rows carry names and sizes
  only and are patched into the live document when the files arrive, so
  the conversation is not re-rendered for them. A lone message keeps the
  drawer alone unless the drawer is turned off. The drawer's right-click
  menu gains **Show in Message**, which scrolls to the card the file
  belongs to and flashes its row. Settings → Conversations has switches
  for both, **Attachments on each message** and **Attachment drawer**,
  both on by default. The offline demo answers a message flagged as having
  attachments with two small files.
- **Conversations has its own Settings page.** The Conversations group
  had grown to eight settings at the top of Reading; it is now a page
  between Message List and Reading with a chat-bubbles icon, and the
  Settings window is 38px taller so the sidebar lists every page without
  scrolling.
- **The attachment count toggles the drawer.** The drawer opened and
  closed from its seam alone, which is invisible until hovered. The
  header's "N attachments" is now a flat button that expands or collapses
  the drawer, with a chevron pointing the way the next click goes; it
  stays in the header when collapsed, so the same target reopens it. It
  takes the same padding as the Save All… button beside it, and the two
  stand the same distance from the edge each faces; the header sits 2px
  closer to the drawer's top edge. `VIREO_SHOWCASE_DRAWER=N` presses the
  button N times for checking the path without injected input.
- **French updated** (PR #214 by
  [@frenchy82](https://github.com/frenchy82)). The two About strings from
  1.32.2 and the four undo strings from 1.32.1 are translated, so French
  covers everything up to 1.32.3. The template gained 13 strings for this
  release, which are untranslated in every language.

## 1.32.3 — 2026-09-16

The two strings the About page gained in 1.32.2 are translated in
Portuguese.

- **Portuguese updated** (PR #207 by [@somepaulo](https://github.com/somepaulo)).
  1.32.2 reworded the one-line description under the version chip and made
  the issue tracker's row translatable. Both are covered in `po/pt_PT.po`
  and `po/pt_BR.po`, so each is complete again at 1220 of 1220 with no
  fuzzy entries.

## 1.32.2 — 2026-09-16

Russian's fuzzy entries are resolved and Portuguese is complete in both
variants. The About page's links are tidied.

- **Russian updated** (PR #205 by [@iliasen](https://github.com/iliasen)).
  Every fuzzy entry in `po/ru.po` is resolved. A fuzzy entry carries a
  translation but `msgfmt` skips it, so roughly sixty-six strings were
  rendering in English despite having been translated; they now show in
  Russian. The 1.32.0 strings are translated too. Russian is 1201 of 1220.
  `"Indexing {n} messages…"` arrived as a three-form plural entry, which
  `msgfmt` rejects because the template declares it singular; the plural
  wording was kept as the single form.
- **Portuguese updated** (PR #206 by [@somepaulo](https://github.com/somepaulo)).
  `po/pt_PT.po` and `po/pt_BR.po` both cover the composing formats, the
  sent-copy rows, undo and redo, the sidebar folder verbs and the Apply Now
  strings, with fifty-nine corrections in each. Both were complete against
  the template as submitted.
- **About page links.** The description is shorter, the issue tracker's row
  says what it is for rather than naming GitHub, Discord is listed by name
  above the contact address, and the issue row is translatable — it was the
  one link label that had never been wrapped.
- Translation template refreshed: 1220 strings.

## 1.32.1 — 2026-09-16

Undo and redo reach the composer: Ctrl+Z now takes back what you were just
writing, a step at a time, along with the attachments beside it. The inline
reply no longer aborts the app as it slides in, and the French translation
is complete.

- **Undo and redo in the composer** (extends #200). Ctrl+Z did nothing while
  a message was being written. WebKitGTK never turns the key into an editing
  command: its key binding translator forwards the keystroke to a hidden
  GtkTextView and watches that widget's signals, and undo is a GtkTextView
  action rather than a signal, so nothing came back; its own table of
  bindings has no undo entry either, and `execCommand('undo')` is refused
  from script. The page's history is reachable only through the widget API,
  so the editor drives it itself. The composer keeps one history over both
  the things that change a message — the body's typing, formatting, pastes
  and dropped pictures, and its attachments — with Ctrl+Z, Ctrl+Shift+Z and
  Ctrl+Y caught above the editor so the order holds. The address and subject
  rows keep their own entry undo, which is the right one for a single line.
  Works inline and in a compose window, and in all four composing formats;
  the body's right-click menu leads with Undo and Redo.
- **A run of typing is cut into steps worth undoing.** WebKit folds a whole
  run of typing into one undo step, and folds the deletes that follow into
  that same step, so Backspace was nothing Ctrl+Z could take back on its own
  and a paragraph written over several minutes came back all at once. Its
  history can be stepped but not shaped from outside, and the one thing that
  closes an open typing command is the selection changing — so the document
  re-sets the selection to exactly where it already is, which moves no caret
  and touches no content. The run is closed when the kind of edit changes,
  typing to deleting or back, and after five seconds without one. An IME
  composition is left alone, since its own events flip between inserting and
  deleting while a character is being built.
- **The main menu's Undo and Redo follow the composer.** They name what they
  would take back, so a reply being written reads "Undo Typing" rather than
  "Undo Archive". They are not decided by keyboard focus: opening a menu is
  itself a focus change, and where focus lands on the way is GTK's business.
  An open inline composer with anything in its history owns them, since what
  it can take back is being written now; while it has nothing they go back
  to the mail history. The keys still follow focus, because Ctrl+Z in the
  body has to undo the body.
- **The inline reply no longer aborts the app as it opens.** Both places that
  settled a running slide held a `RefCell` borrow across the skip that ends
  it — `if let` keeps the temporary guard alive for its whole body, and
  skipping an animation emits `done` there and then, whose handler reaches
  for the same cell. It was a panic in a callback that cannot unwind, so the
  process aborted rather than recovered.
- **French translation complete** (PR #204 by
  [@frenchy82](https://github.com/frenchy82)): the composing formats, the
  sidebar folder verbs, undo and redo, per-message remote content, the sent
  copy rows and the portal link errors. Two newline escapes that had been
  doubled on the way through the editor are repaired, one of them live in
  1.32.0.

## 1.32.0 — 2026-09-16

Messages can be written in Markdown or HTML as well as rich or plain text,
undo and redo now cover most of what the list can do, copies of sent mail
can be filed in any folder, and a reply you send joins its conversation at
once. Links open again inside the Flatpak, and filter rules on recipients
match the way they read.

- **Composing formats.** A message can be written as rich text, Markdown,
  HTML source or plain text. The composer's plain-text button (#180) is now
  a format button at the right-hand end of the formatting row, showing the
  current format with the other three behind it; a narrow pane keeps the
  same chooser in the overflow menu. The two source formats get a preview
  button. Settings → Composing → **Write messages in** picks the default.
  Nothing is sent as source: Markdown is rendered on the way out and the
  source travels as the plain-text alternative, and hand-written HTML has
  a text part derived from it the same way. Both are sanitized before
  sending (scripts, event handlers and style sheets go; tables, inline
  styles and images stay), and styling rides on the tags because webmail
  strips `<style>` blocks. Source mode is a text area inside the same
  editor, so the signature swap, dirty flag, paste path and drop target
  keep working; the preview is a second page built the first time it is
  asked for. The README lists exactly which Markdown is understood. A
  draft reopens in the default format rather than the one it was written
  in.
- **Undo and redo** (#200, requested by
  [@EmmanuelP](https://github.com/EmmanuelP)). Ctrl+Z only ever knew about
  moves, and there was no redo. The history is now a stack of steps, so
  Ctrl+Z and Ctrl+Shift+Z cover moves (archive, delete, drag, Move To,
  whole conversations, Spam and Not Spam), read and unread, starring, tags
  including the 0 key that clears them, and making, renaming or dragging a
  folder. Automatic read marks are left out on purpose. Both keys are
  shown beside Undo and Redo in the main menu. Within ten seconds of a
  move the rows come back on the spot and the server catches up behind;
  after that the careful server-side path takes over. The status bar no
  longer narrates any of it, the reader does not blink over an undo, and a
  restored message stays selected once the server renumbers it.
- **Save a copy of sent mail in any folder** (#199, requested by
  [@EmmanuelP](https://github.com/EmmanuelP)). The account editor's Special
  Folders group gained **Save a copy of sent mail in**, listing every folder
  of the account, the Inbox included. It is a destination only: the folder
  keeps whatever role it had. Left at Disabled, the copy goes to the Sent
  folder as before. A switch beside it says the server keeps its own copy
  (Gmail does), in which case Vireo appends none, so nothing lands twice.
  A message waiting in the Outbox or scheduled with Send Later uses the
  setting current when it goes out, not when it was written. Filter rules
  leave your own mail alone in a folder that receives copies, so a rule on
  a subject or recipient does not file your reply away from the thread it
  answers.
- **A sent reply joins its conversation at once** (#199). Conversations are
  assembled from the cache across folders, and the copy of a message just
  sent was only indexed the next time the Sent folder was listed, so the
  reply stayed out of the thread until you visited Sent and came back. The
  copy's folder is now listed and cached right after the send, and the
  conversation on screen asks for the rest of the thread again, so the
  reply is drawn in on the spot. Both the direct send and the Outbox flush
  do this; Microsoft 365 accounts list Sent Items after a send.
- **Links open again inside the Flatpak** (#202, reported by
  [@7system7](https://github.com/7system7)). A link was handed to GIO's
  launcher, which inside the sandbox fires a request at the desktop portal
  and returns without waiting for the answer; on a host whose portal cannot
  launch the default handler directly (Fedora 44, xdg-desktop-portal 1.22)
  every click looked dead, with nothing logged. Links now go through a
  launcher of their own: outside Flatpak GIO leads and the portal is the
  fallback; inside, the portal request is made directly with its response
  watched, a failed quiet launch is retried with the portal's app chooser,
  and a failure on that too gets a dialog saying what happened. Every
  attempt is logged by scheme and host, never path or query. Fixed on the
  way: the attachment opener waited for the portal's answer under a
  translated signal name, so in French, Russian, Hungarian or Portuguese
  its chooser retry never fired.
- **Recipient filter rules match each recipient** (#201, reported by
  [@yioannides](https://github.com/yioannides)). A rule on To/Cc was held
  against both lists joined into one string, so "is x@y" never matched
  and "ends with @y" only saw the last recipient. Every matcher but
  "contains" now looks at each address, and each display name, on its own.
  An Apply Now run also counted only what it did, so mail already tagged
  on an earlier sync came back as "none of them matched". The run now
  counts matches as well, the dialog shows them as they come in, the
  report says when the matches were already tagged or filed, and the log
  names how many messages each rule matched in each folder.
- **Remote content per message.** A card's actions palette gained a button
  for it, and the card menu an entry, both going both ways and both
  appearing only on a message that has remote content. The choice is
  remembered per message for the session, ahead of the standing policy,
  and the banner's own Load now sticks across a repaint too. The reader
  header keeps its full spacing under a warning or find bar, and the
  reading pane now starts on the same line as the message list.
- **List previews.** A quoted-printable preview no longer reads as base64:
  the part's declared transfer encoding is read and believed, and an `=`
  anywhere but the end rules base64 out. A preview whose first kilobytes
  are preheader padding is read deeper to find what the message says, and
  a half escape cut off by the preview's byte limit is dropped rather than
  shown.
- **French translation** (PR #203 by
  [@frenchy82](https://github.com/frenchy82)): the filter-run strings and
  thirteen corrections.

## 1.31.1 — 2026-09-15

Filter rules can be given a name, and the rules can be run over mail that
is already in a folder instead of only meeting mail as it arrives.

- **A filter rule can carry a name** (#197, requested by
  [@yioannides](https://github.com/yioannides)). The filters list spelled
  every rule out by its conditions, which since #192 can run to several
  clauses on one line. The rule editor's first row is now **Name
  (optional)**, and a named rule is listed by that name with its
  conditions moved into the subtitle above the account and destination;
  an unnamed rule reads exactly as it did. The name is written to
  `filters.toml` only when it is set, so a version that predates it reads
  the file back unchanged, and it is what the log calls the rule when one
  tags or files a message.
- **Filters can be run over mail that is already there** (#198, reported
  by [@yioannides](https://github.com/yioannides)). Rules only ever met
  mail as it landed in the Inbox, so a rule written today never touched
  anything already sitting in a folder, and nothing said what a rule had
  done, which left a rule that matched nothing indistinguishable from one
  that never ran. Settings → Filters gained **Apply Now** beside Add
  Filter, which runs every rule over the mail already in each account's
  Inbox; a folder's right-click menu in the sidebar gained **Apply
  Filters** for the same over that one folder, which is the only way
  rules reach mail outside the Inbox. It is left off Drafts, Junk, Trash
  and Starred, where filing mail back out is not what a rule about
  arriving mail meant, and off accounts with no rules at all. The report
  always names how many messages the rules were held up against:
  "Filters tagged 9 of 23 messages", or that none of them matched.
- **A run can be watched, or sent to the background.** Apply Now spins
  with an "Applying…" label for as long as the run lasts, and the run
  puts up a dialog with a spinner and a live count: messages looked at,
  tagged and filed, and which folder of how many it is on. Its one button
  is **Run in Background** while the work is going and **Close** once it
  holds the report. Waiting on the dialog puts the report there and
  nowhere else; sending the run to the background puts it in the status
  bar when it finishes, as does a dialog that goes down with the Settings
  window.
- A folder counts as done in such a run once its load has been to the
  server and back, not when the cache answers — which it does instantly
  and synchronously, so the run would otherwise have ended before the
  dialog could draw, and mail never synced into the cache would have been
  missed. The worker emits a new `FolderSynced` event at the end of every
  folder load, after success and after an error alike. Both answers
  describe the same mail, so a folder's tally takes the larger "looked
  at" of the two rather than adding them, while tags and moves add up:
  neither happens twice for one message, since the second pass sees the
  tag, or the move already requested.
- **French is complete again** (PR #195 by
  [@frenchy82](https://github.com/frenchy82)): 1171 of 1171 strings, with
  the 1.31.0 themes, the multi-condition filter editor, the Mail Accounts
  columns and the GNOME Files rows all translated and 25 fuzzy entries
  resolved. **Russian** has every 1.31.0 string (PR #196 by
  [@iliasen](https://github.com/iliasen)), along with a batch of wrong
  fuzzy matches corrected; three Send Later labels that had lost their
  `{time}` placeholder to a fixed clock time were restored.

## 1.31.0 — 2026-09-15

Appearance themes, a Drafts count fix for manually assigned folders, a
pass over the Settings wording, and updated Portuguese translations.

- **Appearance themes.** Settings → Appearance gained a **Theme**
  gallery: **System** (the stock GNOME look, still the default) plus
  **Midnight**, **Tidal**, **Rose**, **Earth** and **Forest**. Each
  theme carries a light and a dark palette, so the Style setting
  (follow system, light, dark) keeps doing what it did and picks which
  of the two is on screen; a card shows both halves with a ring round
  the one currently showing. The palette is applied through
  libadwaita's named colours (`@define-color` in an app CSS provider
  loaded above the static stylesheet), so it reaches past the chrome:
  the reader and the composer ground their documents from the live
  theme and are told about a theme change the way they are told about
  a light/dark flip. The divider between the message list and the
  reading pane is painted from the palette too (it is a `GtkPaned`
  separator, which answers to no named colour). The choice is saved as
  `theme` in `privacy.toml`; an id that no longer resolves falls back
  to the stock look. The palettes are the theme library of
  [T3 Code](https://github.com/pingdotgg/t3code) (MIT), converted from
  OKLCH by `tools/gen-themes.py` into `src/theme_palettes.rs`, with the
  dark accents taken down from upstream's very light values and their
  foregrounds checked for contrast, and each dark sidebar divider on
  its palette's own hairline rather than upstream's brighter grey.
- **A Drafts folder assigned under Special Folders now shows its
  count.** The assignment was applied only in the app, after the
  worker had classified and counted the folder list, so the worker
  kept its detected kind for the folder (Custom, when the server
  neither flags nor names it as Drafts) and every count it produced
  for it was the unseen count: the listing's STATUS, the periodic
  sweep and the on-open search all asked for UNSEEN instead of ALL.
  Drafts are never unseen, so the chip always read zero and never
  showed, while a detected Drafts folder on another account counted
  its drafts. Seen on laposte.net, which has no IDLE either, so nothing
  ever corrected it. The assignment now lives in one helper the worker
  applies to every listing, IMAP and Microsoft Graph, before anything
  is counted and before the list is cached, so later re-counts see it
  too; folder ids and order are untouched.
- **Settings wording and layout.** Rows reworded panel by panel:
  General's "Show sender and subject" loses its subheading; Sidebar's
  Filters and Tags placement both read "Choose between appearing in a
  unified section, or a list above or below the accounts", and the icon
  rail's Inboxes row matches the Starred and Sent rows under it;
  Message List's "Sent mail uses your account circle" replaces "Your
  own mail shows your account circle", Swipe actions names the default
  sides, and Reverse swipe directions says only what reversing does;
  Date and Time offers to override the system format; System's Files
  group is "GNOME Files Integration" with "Default Send with Vireo
  behavior" and "Default large attachments behavior". "Actions Palette"
  is lower case unless it opens a sentence. The subheadings under Theme
  and App icon are gone (the pictures say what the setting does).
- **The ⋯-as-a-menu switch moved to Reading.** It sat under Message
  List, acting on the list rows, but was meant for the message cards:
  it is now "Message card actions palette as a menu" under "Message
  card actions palette", greyed out unless the palette is in its
  hidden-behind-a-toggle mode (the only one with a ⋯ to press). The
  card's script hands the click back to the app, which opens the same
  menu a right-click on the card shows. The cards keep their own
  "Message card actions palette timeout" instead of sharing the list's.
- **Mail Accounts list columns.** The provider mark and the source
  badge (GOA / Vireo) each keep one width down the list, with the
  widget centred in its slot, so the marks no longer start at a
  different x on every row. The account editor's accent row says what
  the colour fills. OpenPGP's Import, Generate and Fetch by address
  buttons are a stacked column at the end of their group's header, in
  the shape the Tags and Filters panels use.
- **Portuguese translations updated** (pt_PT and pt_BR, PR #194 by
  [@somepaulo](https://github.com/somepaulo)): complete again against
  the 1.30.1 template.
- The reader toolbar placement test predated the six-button cap per
  side from 1.28.1 and has failed since; it now expects the cap.

## 1.30.1 — 2026-09-14

Swipe actions can be tuned to the trackpad they are used on, and a
committed swipe now leaves the list instead of blinking out of it.

- **Trackpad swipe sensitivity** (Settings → Message List). libadwaita
  scales a touchpad's two-finger scroll against a fixed 400px of its own
  and never asks the widget how far a full swipe should be, so a message
  row had to be scrolled 240px sideways before the action armed — further
  than most trackpads travel in one go, and on some laptops it could not
  be reached at all. The new setting runs from 1 to 10 in half steps and
  defaults to 3.5, roughly "the row moves with your fingers". It is stored
  as `swipe_sensitivity` in `privacy.toml`, greys out when swipe actions
  are off, and applies to open message lists at once. The factor is
  multiplied into the row's `AdwSwipeable::distance` and divided back out
  of the tracker's progress, so a mouse or touchscreen drag still moves
  the row exactly as far as the pointer went whatever the setting says;
  only the trackpad path, which ignores `distance`, feels it.
- **A committed swipe flies out and the list closes over it.** The row
  carries on off the side it was dragged to over 200ms with the action
  strip filling behind it, while its Revealer closes the row's height over
  the same span, so the rows below slide up into the gap instead of
  jumping once it is gone. The action fires as the exit lands, hung off
  the animation rather than a timer, so a row removed mid-flight takes its
  pending action with it; a row that survives its action (no Archive
  folder configured, say) slides back in rather than sitting there
  collapsed and off-screen.
- Sends from glib timers and animation callbacks now go through the
  fallible input sender. relm4's `input` aborts the process when the
  component's runtime is gone — a committed swipe hits that every time,
  since the row is removed just as the exit lands, and the Actions
  Palette's auto-collapse timer could already hit it on any list rebuild
  while a palette was open.

## 1.30.0 — 2026-09-14

Filters can look at the message body and the Reply-To address, hold
several conditions, and take several alternatives per condition.

- **Filters can match the message body** (#191, requested by
  [@yioannides](https://github.com/yioannides)). *Where* gained
  **Message body**: a rule that files anything with "unsubscribe" in it
  into Newsletters is now one condition. The text is searched on the
  server as the Inbox syncs (IMAP `SEARCH BODY`, Microsoft Graph
  `$search`), one search per alternative over the mail just listed, so
  nothing is downloaded for it; the list preview counts too, which is
  all a POP3 account or a server that refuses the search has to go on.
  Body conditions always mean "contains", the only search a server
  offers, and the editor pins the matcher and says so.
- **Filters can match the Reply-To address** (#191). *Where* also gained
  **Reply-To address**: the Reply-To header, or the From address when
  the sender set none, so a rule on where replies go works for mail
  from a person and mail from a system alike.
- **A filter can hold several conditions** (#192, requested by
  [@yioannides](https://github.com/yioannides)). The filter editor is
  now a page of groups: the account; one titled group per condition
  (*Condition 1*, *Condition 2*…), each its own Where/Match/Text set
  with a remove button in its header; an **Add Condition** row; and
  *Then*, what a match does (Move to, Tag with, Count unread mail). A
  **Condition matching** group below Add Condition, shown once there are two,
  says whether all must match (the default) or any one may; the
  later conditions' Where rows read *And where* / *Or where* to match.
  The Filters list prints every condition of a rule.
- **A condition can name several alternatives** (#192). Commas separate
  them in the text to match: `invoice, receipt` matches either, with
  the whole matcher applied to each (`@a.org, @b.org` with *ends with*
  is two endings). A value with no comma is one alternative as before;
  a value that held a comma on purpose now reads as two.
- The filters file keeps the first condition where earlier versions
  read it, and only writes the new keys when a rule needs them, so a
  rule with one condition still loads in those versions unchanged.
- **The filter editor's "Move to" list is no longer empty after Settings
  reopens.** Since 1.27.0, reopening Settings after an account, filter,
  tag or sender changed built a fresh Accounts panel that was never told
  the accounts' folders, so "Move to" offered only *Leave in Inbox* and
  an existing rule's folder showed as that. The panel now gets the
  folders as the first one does.

## 1.29.3 — 2026-09-14

Files sent from GNOME Files ask where they should go, and big ones offer
to go to cloud storage instead.

- **Files from GNOME Files go where you say** (#188 follow-up). *Send
  with Vireo*, *Open With Vireo* and Files' own *Email…* entry used to
  open a new message with the files attached and nothing else on offer.
  Now a dialog asks what the files are for: a **new message**, a
  **draft** picked from a list of every account's drafts, or a **reply**
  to a message picked from a list (the one on screen first, then every
  Inbox and the other folders listed this run, with a search box that
  narrows by sender, subject or account). A draft or reply picked from
  the list has its body fetched first when the cache lacks it; a reply
  to the message being read splits the reading pane the way Reply does,
  any other opens in a window. Drafts folders never listed this run are
  synced before the draft list shows, so it does not miss a draft the
  cache has not seen. A `mailto:` that carries `attach=` (Files'
  *Email…*) gets the same dialog and keeps its recipient and subject
  for the new-message case.
- **Big files can go to cloud storage instead.** When the files together
  exceed the size limit (20 MB by default) and a cloud storage account
  is set up, a second dialog offers to attach them anyway or upload them
  and put download links in the message (the composer's upload dialog
  opens on them, terms and all). Without a cloud account they are
  attached as before.
- **Settings → System → GNOME Files** gained the defaults: what the
  files go into (ask, a new message, a draft, a reply), what happens
  over the limit (ask, attach, upload) and the limit in MB. Both dialogs
  carry an *Always do this* box that writes the same preference.
- Under the hood: the hand-off's "did the window come to the front"
  check now counts any Vireo window, so the dialog asking about the
  files does not trigger the "message ready" desktop alert.
- **Cloud storage behind Cloudflare.** A self-hosted Nextcloud, ownCloud,
  OpenCloud or Seafile reached through a Cloudflare domain or tunnel
  rejected any upload over 100 MB (the proxy's request limit). The
  account editor has a "Server is behind Cloudflare" switch: with it on,
  files over 90 MB go up in 90 MB pieces the server puts back together
  (the WebDAV `uploads` chunking endpoint with a final MOVE; Seafile's
  resumable upload with Content-Range on the same upload link). Smaller
  files and the other services are unchanged. Not tried against a live
  server behind Cloudflare. With the switch off, an upload over 90 MB
  that Cloudflare's proxy refuses (its own 413 page, or a 5xx carrying
  its headers) or that is cut off mid-way no longer reads as a bare
  "HTTP 502": the message says the file's size, that Cloudflare's 100 MB
  limit is the likely cause, and names the switch to turn on.
- **French** (PR #193 by [@frenchy82](https://github.com/frenchy82)): the
  1.29.2 strings (mailbox face, Gravatar, settings wording) translated;
  1128 of 1163 strings, the 35 left being this release's own (the Files
  hand-off dialogs, the GNOME Files settings rows, the Cloudflare switch).

## 1.29.2 — 2026-09-14

A mailbox's own face reaches the mail it sent, with a Settings switch to
have it the old way and a per-account Gravatar option, and the settings
window leaves an open account editor properly.

- **Your own messages wear your mailbox's face** (#189, reported by
  [@yioannides](https://github.com/yioannides)). Choosing a picture for
  a mailbox in Accounts changed the sidebar circle and nothing else:
  the conversation cards you wrote yourself, and your own rows in the
  message list, still carried the plain initials circle every other
  sender gets. Every address a user sends from — each account's own and
  its send-as aliases (#34) — now carries the picture or emoji its
  account was given (`avatar::OwnFace`, refreshed with the sidebar),
  and both views draw it. The reader embeds the picture in the card as
  a PNG scaled to twice its 26px circle (the stored copy is 256px
  square and a conversation would otherwise carry one full-size copy
  per card of yours); the list hands its avatar the texture the sidebar
  already holds. An account showing its initials is left out of the
  map, so nobody else's circle changes.
- **"Your own mail shows your account circle"** (Settings → Message
  List, on by default) chooses between that and the old way: off,
  a message you sent gets whatever circle anyone else's mail would —
  their contact photo, their Gravatar when that is on, else initials.
  The switch is about messages only; the sidebar circle and the
  account editor's preview always show the account's face.
- **"Use my Gravatar"** in the account editor's Appearance group (off
  by default). On, the address is looked up at gravatar.com and that
  picture leads everywhere the account's face is drawn — the sidebar,
  the list, the cards, the editor's own preview; an address with no
  Gravatar falls through to the picture, emoji or initials below it.
  One request per address per session, off the main thread, made when
  the accounts are read and again when an account is saved, the switch
  moves or the machine wakes; a lookup that failed is forgotten rather
  than cached, so it is retried rather than repeated. The lookup sends
  gravatar.com a hash of the address, which is why it is the account
  owner's choice; the Privacy switch still governs other people's mail.
  The editor looks the address up the moment the switch is flipped, so
  its preview answers before the account is saved.
- **Leaving a settings editor goes where you asked.** With an account
  editor open, choosing another category asked about saving, but Save
  and Discard then put the sidebar selection back on the row that was
  clicked — which the click had already selected, so the list emitted
  nothing and the window stayed in Mail Accounts with another category
  highlighted. Both answers now show the page outright.
- **An untouched editor no longer asks.** The account editor records
  what it opened with and compares before answering: an unchanged form
  closes itself and the window moves on. The keyring's passwords arrive
  after the editor opens, so the record is re-taken when they land on a
  form nobody has touched; the signature's own dirty flag is consulted
  before the verdict. Filter and tag editors keep no such record and
  still ask.
- The reader's document builder no longer asks GTK for its toplevels
  before GTK is initialised (it panicked rather than answered), so its
  fifteen conversation tests run without a display.
- Showcase hooks for captures: `VIREO_SHOWCASE_ACCOUNT=N` opens an
  account's editor, `VIREO_SHOWCASE_EDITOR_DIRTY=1` types into its
  Label field, `VIREO_SHOWCASE_SETTINGS_GO=<category>` picks a sidebar
  category the way a click does, `VIREO_SHOWCASE_DIALOG=save|discard|cancel`
  answers the prompt on screen.

## 1.29.1 — 2026-09-14

"Send with Vireo" from GNOME Files now attaches every selected file to
one message.

- **Multiple files from Files land in one message.** The desktop
  entry's `Exec` line used `%u`, the single-URL placeholder, so a
  launch with several files (the Files extension, "Open With Vireo"
  on a multiple selection) started one Vireo process per file. Each
  handed its file to the running instance on its own and the composer
  only ever saw one at a time. The entry now uses `%U`, so GIO passes
  the whole selection to one launch and they all land in the same
  message. Flatpak rewrites it the same way (`@@u %U @@`), and the
  launcher copy the app icon chooser writes mirrors that line; an
  existing copy is rewritten at the next start.

## 1.29.0 — 2026-09-14

The attachments gallery now reaches the whole archive and can be scoped
to accounts and folders, "Send with Vireo" from the GNOME Files
right-click menu, "Send by email" from a file manager works inside the
Flatpak, opening the app while it runs in the background no longer
leaves the pointer busy, and people on Gmail and other mailbox hosts no
longer wear their provider's logo.

- **Attachments gallery reaches the whole archive.** The gallery could
  only show attachments whose bytes had already been downloaded (the
  newest 25 attachment-carrying messages per folder sync plus whatever
  had been opened by hand): on a real mailbox, 45 files out of 17,028
  messages known to carry one. A new tier sits between the index and
  the bytes: a scan works back through each folder's undescribed
  attachment-carrying messages with IMAP `BODYSTRUCTURE`, 200 per
  FETCH, and records filename, type, size and section per part in
  `attachment_meta` (a few hundred bytes per message; two decades of
  archive cost single-digit megabytes). Bytes are still downloaded only
  when a file is opened, and opening one the gallery knows of but has
  never held fetches it and fills the thumbnail in place.
  `BODYSTRUCTURE` is asked for alone rather than beside `ENVELOPE`, so
  iCloud, whose non-compliance is in the envelope half, parses it. A
  batch that fails to parse is halved and retried down to the one
  message responsible, bounded by a per-request budget, and a dropped
  connection leaves the messages unscanned rather than recorded as
  empty (cache schema v15 re-queues messages written off that way
  before). Base64 sizes are decoded back so files do not read a third
  larger than they are. Scope, search, type filter and sort are now one
  SQL query against the cache (`cache::GalleryQuery`), served from the
  app's own cache handle rather than through the account workers; the
  UI shows 120 rows and loads the next page when the scroll comes
  within two rows of the end, with a spinner in the footer for that
  and for the scan. Every `ORDER BY` carries the same tie-break so a
  row cannot drift between pages; search words are LIKE-escaped.
  Schema v14 is additive, so `RENDER_VERSION` now gates the drop of
  `bodies`/`sender_checks` rather than `SCHEMA_VERSION`. Existing
  downloaded attachments are seeded into `attachment_meta` on upgrade.
  Microsoft 365 accounts (Graph) still show only what has been
  downloaded, since their attachments come out of the raw MIME. Demo
  mode opens an in-memory cache seeded with sample mail;
  `VIREO_DEMO_ATTACHMENTS=N` pads it, `VIREO_SHOWCASE_GALLERY_MORE=N`
  pages down. Nine unit tests cover `structure_attachments`.
- **Gallery search keeps the focus.** Typing in the gallery's search
  box lost the focus after the first letter: the toolbar was shown only
  while the loaded list was non-empty, each keystroke cleared the list
  to ask for a fresh page, and GTK moved the focus out of the widget
  that was disappearing. A reload now keeps what is on screen until the
  replacement page arrives, the toolbar and footer stay up whenever the
  view has been narrowed, and typing is debounced by 250ms.
  `VIREO_SHOWCASE_GALLERY_SEARCH=<text>` types into the box and reports
  whether the focus stayed.
- **Gallery scope: accounts and folders.** The footer carries an
  account dropdown ("All accounts", then one row per account; transient,
  hidden with a single account) and a folders button with two master
  switches, "Include Archive" and "Include other folders", above a
  per-account checklist of every folder the gallery can draw on.
  Inboxes answer to neither switch. Sent is listed and starts unticked;
  Drafts, Junk and Trash are not offered. A switch that is off outranks
  a tick without clearing it (the rows go insensitive), so turning it
  back on restores each folder to what was chosen. Only ticks that
  differ from their kind's default are written to `state.toml`. The
  scope is a view filter over the cache, not a change to what the
  background prefetch downloads. Also fixed on the way: `load_state()`
  fell back to `StateFile::default()` with no state file, handing every
  field its type's zero instead of its serde default (pane widths and
  the thumbnail size were landing on 0 and being clamped); it now
  deserializes an empty document. The demo backend returns sample
  gallery attachments; `VIREO_SHOWCASE_GALLERY` (+`_FOLDERS`,
  `_ACCOUNT`) captures it.
- **Send with Vireo from GNOME Files** (#188, requested by
  [@7system7](https://github.com/7system7)). A Nautilus extension,
  `data/nautilus/vireo-nautilus.py`, adds "Send with Vireo" to the
  right-click menu on selected files: they open in a new message,
  attached. Folders are skipped; files on a mounted share go by their
  mount path. It launches Vireo by desktop id (stable, then beta) with
  Files' own launch context so the window can come to the front, and
  falls back to the `vireo` command or `flatpak run`; its label and tip
  carry their own fr/hu/pt/ru strings. Files loads extensions on the
  host, so the copy bundled in the binary is installed from Settings →
  System → GNOME Files into `~/.local/share/nautilus-python/extensions/`
  (`src/nautilus_ext.rs`), with Install, Update and Remove, and a
  Restart button that asks Files to quit over D-Bus. The extension
  leaves a marker (the SHA-256 of the file Files loaded) next to itself
  when loaded, so the row reads "Installed and loaded by Files" once
  that marker carries this build's hash; until then it says so and
  names the `nautilus-python` package, a native install also checks for
  the loader's library, and a read-only field shows the install command
  for the host's distribution (from os-release through `/run/host`:
  dnf, apt, pacman, zypper, emerge, apk, xbps) with a copy button. The
  Fedora RPM recommends `nautilus-python`. The README has a guide,
  including a curl one-liner. New sandbox permissions:
  `--filesystem=xdg-data/nautilus-python/extensions:create` and
  `--talk-name=org.gnome.Nautilus`.
- **Send by email from a file manager attaches the files and brings the
  window up.** Nautilus's "Send by email" hands the chosen files over as
  `attach=` paths inside a `mailto:` URI. Inside the Flatpak the paths
  were not readable (file forwarding only exports arguments that are
  themselves files, and the sandbox could not see the home directory),
  so the composer opened empty. The manifest now grants read-only
  access to the home directory and removable drives
  (`--filesystem=home:ro`, `/run/media:ro`, `/media:ro`; the narrower
  read-write entries still win), and a file that still cannot be read
  is reported in the app's notification bar instead of disappearing.
  When the window does not get the focus after a hand-off (a stale or
  missing token), a desktop notification says the message is ready;
  clicking it raises the main window and the newest composer. The
  alert withdraws itself once any window of ours is active. The
  `mailto:` and file hand-offs log what they received and what they
  could read.
- **Opening the app while it runs in the background no longer leaves the
  pointer busy for 15 s** (#187, reported by
  [@yioannides](https://github.com/yioannides)). With "Run in
  Background" on, Vireo is already running when its icon is clicked,
  and the launch is handed to that instance over D-Bus. GNOME had given
  the new process an activation token for the window that would
  appear, but the hand-off never carried it: GTK 4 removes the token
  from the environment in a library constructor, before `main` runs,
  and keeps it for GApplication's own use. Without the token on the
  window, mutter's startup sequence ran to its 15 s timeout, the busy
  pointer stayed, and GNOME Shell, holding the app in its "starting"
  state, ignored every further click on the icon until then. The
  hand-off now goes through a throwaway `GtkApplication` registered as
  a remote instance, whose `Activate`/`Open` calls carry the stashed
  token. The `open` handler emits `activate` directly instead of
  calling `app.activate()`, which GApplication brackets with a
  `before_emit` carrying no token that wiped the one just installed.
  The window that comes up now completes the launch and can take the
  focus from whoever launched it.
- **Sender logos are for brands, not for people on Gmail.** An address
  at a mailbox host names a person, so mail from a friend on Gmail was
  wearing the Gmail mark (from the bundled map) and anyone at
  hotmail.com got the site's favicon. `logo.rs` keeps a `MAILBOX_HOSTS`
  list (the freemail and privacy providers, national portals and ISP
  domains) and refuses an address at one of them in every entry point,
  so the row keeps its coloured initials and no lookup is scheduled.
  The provider marks identifying an account in Settings are untouched.

## 1.28.2 — 2026-09-13

Sender logos from BIMI and a bundled set, wide mail that scrolls again
in a narrow pane, drafts that are neither read nor unread, an evenly
spaced Special Folders description, more room above the first account in
the sidebar, and French.

- **Sender logos, before the site's favicon.** Two sources now come
  ahead of the 32px favicon a page declares (`src/logo.rs`). BIMI: the
  SVG a sender publishes for mail clients, named by the DNS TXT record
  at `default._bimi.<domain>` (the sending host first, then the
  registrable domain), resolved through GLib and fetched from the
  sender's own site (https only, 64KB at most, SVG only); a confirmed
  no-record is remembered for a week, a resolver or network failure is
  not. A bundled set: `data/logos/`, about 220 sender domains mapped to
  marks from gilbarbara/logos, Simple Icons and the app's own service
  marks, built by `tools/fetch-logos.py` into an embedded `logos.toml`
  and a compiled `logos.gresource` (~316KB), shown with no request at
  all. Every SVG is re-framed to a 160px square (`square_svg`) and
  rasterised with `GdkTexture`, which also lets site discovery take the
  SVG icons a page or manifest declares. Precedence: a stored BIMI logo,
  a fresh BIMI lookup, a bundled mark, the stored or fetched favicon.
  Still behind Privacy → "Show sender logos", whose text now says what
  is and isn't fetched. `VIREO_LOGO_PROBE=<address>` logs which source
  answers for a sender.
- **Wide mail scrolls again in a narrow pane.** A message whose layout
  grows with the frame width (640px tables inside 100% cells) was
  widened once and then measured wider still, so the frame's own
  document stayed horizontally scrollable and WebKit latched the wheel
  to it — vertical scrolling stopped whenever the pane was narrower than
  the mail. The sizing script now widens repeatedly until the content
  stops growing (up to eight passes) and every frame document's root is
  `overflow:hidden`, so whatever is left over is clipped rather than
  scrollable and a frame can never capture the wheel. Printing keeps
  overflow visible.
- **Drafts are neither read nor unread.** A draft is a message being
  written, so the read/unread toggle is withheld wherever it appeared on
  a draft — the row's right-click menu and its "Mark All" form, the
  action palette, the multi-select menu and the bulk bar — when the list
  shows Drafts, and `set_read` refuses a read change on a draft so
  nothing reaches the server and the chip is never adjusted. The empty
  reading pane in Drafts now reads "No draft selected. Choose a draft
  from the list to edit it here." under a pencil.
- **Special Folders description.** Its subheading no longer renders with
  stretched word spacing. libadwaita 1.9 paints a preferences-group
  description fill-justified when the text is shorter than the label,
  though `GtkLabel::justify()` reports left; the account editor now
  left-justifies its wrapping labels. The wording reads "Automatically
  follows…".
- **More room in the sidebar.** The first account's header sits 10px
  below whatever ends the unified block above it (a unified row, Filters
  or Tags), so the two read as separate groups. Nothing changes when no
  unified block is shown.
- **French** is complete again for the 1.28.1 strings by
  [@frenchy82](https://github.com/frenchy82) (#186): 1096 of 1096,
  nothing fuzzy.

## 1.28.1 — 2026-09-13

A white flash between messages fixed, account circles and provider marks
in the accounts list, a wider toolbar editor with six buttons a side, a
tray count that names what it counts, the chosen language reaching the
Flatpak and the RPM, and Brazilian Portuguese.

- **No white strip between messages.** Switching messages in dark mode
  showed a white bar with rounded corners under the card header for a
  frame or two. Each body is a sandboxed `srcdoc` iframe; before its
  document arrives the frame holds the initial `about:blank` page, whose
  colour scheme is light inside a dark frame element, and WebKit paints
  a scheme-mismatched frame's canvas opaque white. The wrapper's ready
  loop took that blank page for a complete document, sized the frame to
  it (8px, the empty body's margins) and counted it toward `ready`. The
  sizing script and the ready loop now skip a frame whose document is
  `about:blank` (the real one is `about:srcdoc`), frames are
  `visibility:hidden` until sized (`.vireo-live`), and an unmeasured
  frame opens at `height:0px` rather than the browser's 150px default.
  Present since the card layout; not a 1.28.0 regression.
- **Accounts list rows** (Settings → Mail Accounts). The account's
  30px circle, as the sidebar draws it (picture, emoji or initials on
  its colour or the palette accent it would get; `worker::accent_for`
  is now crate-visible), sits left of the name; the provider mark moves
  to the right at 24px with a tooltip naming the provider
  (`accounts::provider_name`; a plain account names its server). The
  source badge reads "GOA" with the tooltip "Imported GNOME Online
  Account". Colours come from a per-list `CssProvider`
  (`.acct-list-color-N`).
- **Toolbar editor.** The Appearance page's content column is 640px
  (`preferences::widen_page` finds the page's `AdwClamp`), so a row of
  six chips fits. Each side holds at most six buttons
  (`config::TOOLBAR_SIDE_MAX`): `ReaderToolbar::place` refuses a
  seventh, the drop zones open no gap and take no drop when full
  (`zone_has_room`), a saved layout is trimmed on load, and the zone
  headings say "up to 6".
- **Tray count is the inboxes'.** The tray icon's dot, tooltip and menu
  counted and listed every counted folder (inbox plus counting filter
  destinations); they now use `inboxes_unread` and the inboxes' unread
  mail only, and the menu says so: a disabled heading "N unread in
  Inboxes" (or "No unread mail in Inboxes"), "View all N unread in
  Inboxes…". The sidebar badges and the Background Apps status keep the
  counted total.
- **Chosen language reaches the Flatpak** (#183). flatpak-builder moved
  `/app/share/locale` into a `.Locale` extension with `locale-subset`,
  of which Flatpak installs only the system's languages, so a language
  picked in Settings had no catalogue unless it was also the system's
  and fell back to English. `separate-locales: false` keeps the
  catalogues in the app. Reported by Paulo Fino.
- **RPM ships the translations.** The package script already compiled
  every catalogue into the payload; the spec now installs them under
  `/usr/share/locale` and lists them with `%find_lang`.
- **Translations.** Russian updated to 1.28.0 (PR #185, Ilya
  Semenkovich), with "About {app}" made translatable: it was a bare
  literal in the help menu, the About window's title and its main page.
  French complete against 1.28.0 (PR #184, frenchy82). Portuguese
  (Portugal) updated, and Brazilian Portuguese added and listed in
  `po/LINGUAS` (PR #182, Paulo Fino). The template was refreshed
  (1097 strings); this release's new strings (the GOA badge and provider
  tooltips, the "up to 6" hints, the tray headings, "About") are
  untranslated everywhere.
- **Harness.** `VIREO_SHOWCASE_SCROLL_WIDTH` overrides the settings
  capture's 720px width.

## 1.28.0 — 2026-09-12

An arrangeable reader toolbar, a slide-over sidebar that stays open,
notification clicks that land in Inboxes and open at once,
conversations that move as one and take in new replies while open, a
right-click menu on reader cards, plain-text composing and monospace
reading, the clock following the desktop, a language chooser, and
Hungarian, Russian and Portuguese.

- **Reader toolbar layout** (Settings → Appearance → Toolbar). The
  reading pane's header buttons are arrangeable in two groups, plus a
  "Not shown" zone. Default: left = Reply, Reply All, Forward, Star,
  Archive, Delete; right = Tags, Read/Unread, Spam, Move To, Find in
  Message, Print. Only the right group folds into the ⋯ overflow menu on
  a narrow pane (in its own order); the left group stays at every width,
  and the fold threshold is recomputed from the button count. Stored in
  `~/.config/vireo/toolbar.toml` (`left` / `right` key lists;
  `config::ReaderToolbar`, `App::relayout_reader_toolbar`). The editor
  (`ToolbarEditor` in preferences.rs, three `ChipFlow` drop zones: a
  widget that lays chips out wrapping and eases each to its slot) opens
  a gap the size of the dragged chip under the pointer and slides the
  others aside; every drop autosaves. Right-clicking the header's empty
  space offers "Customize Toolbar…", which opens that page. The section
  is a raised card on the Appearance page.
- **Sidebar peek stays open.** The narrow-window slide-over panel folded
  back one second after the pointer left the rail or the panel, and the
  panel's menu popover is its own surface, so opening it counted as
  leaving: the panel slid away under the menu. The leave timer is gone;
  a click outside the panel (the scrim), a swipe or a navigation closes
  it. The hover-expand preference's text says so.
- **Three more languages.** Hungarian (PR #169, Laszlo Lang, 953
  strings), Russian (PR #176, Ilya Semenkovich, 1040 strings — with the
  reader card header's "Double-click to open in a new window" and the ⋯
  toggle's "Actions" made translatable, which they were not) and
  Portuguese (Portugal) (PR #178, Paulo Fino, 1048 strings), each merged
  against the current template and listed in `po/LINGUAS`. French is
  complete again (PRs #172 and #175, frenchy82). The strings added late
  in this cycle (Send Later's clock labels, the Language row, the
  wizard's caption, the plain-text settings) are untranslated
  everywhere.
- **Language chooser** (#179). Settings → System has a Language row:
  System (the desktop's language, English where no translation exists),
  English, and every catalogue in `po/LINGUAS` by its own name
  (`preferences::language_choices`, `native_language_name`). The choice
  is kept in `~/.config/vireo/language` — its own small file, read
  before any TOML — and applied at startup through LANGUAGE, which
  gettext consults on every lookup ahead of the locale; under a bare C
  locale, where gettext ignores LANGUAGE, messages are set to C.UTF-8
  (`i18n::apply_language`). What LANGUAGE was before the app touched it
  is kept in `VIREO_LANGUAGE_ORIG` and restored first, so a restarted
  instance does not inherit a choice since undone. The welcome wizard's
  first page has the same drop-down under the tagline, with a caption
  saying a pick restarts Vireo: the choice is saved, the instance exits
  in place once the restart helper is up, and a one-shot
  `VIREO_WIZARD_AGAIN` flag has the returning instance open the wizard
  again whatever mode it runs in (init clears it). The wizard in dark
  mode: text on the yellow is always dark, and its cards and the
  drop-down are the theme's opaque popover surface rather than the
  translucent card colour that only tinted the yellow; the hero wordmark
  is 240px wide with 64px to the language row.
- **Clock follows the desktop** (#173). "Follow system" probed what the
  locale writes for one in the afternoon, so GNOME's own Time Format,
  which the locale knows nothing about, was ignored. The desktop's
  `org.gnome.desktop.interface clock-format` is asked first — through
  the settings portal, which works in the Flatpak sandbox and on the
  host (`desktop::setting`), or GSettings outside the sandbox — with the
  locale probe as the fallback, re-read every 30 s. Send Later's presets
  name their hour on the clock in use (`datefmt::clock_label`).
- **Plain-text messages in monospace** (#181). Settings → Reading:
  "Plain-text messages in monospace" and a font row, the desktop's
  monospace font (`monospace-font-name`, same portal) unless another is
  chosen. `ReaderStyle.plain_font` lands on the `.vireo-plain` wrapper
  every plain-text part is rendered in — and on a body that arrives with
  no markup at all — after the message font and one class more
  specific. Formatted messages are untouched.
- **Plain-text composing** (#180). The composer's header has a Plain
  text toggle (between Attach files and the OpenPGP buttons; in the ⋯
  menu when folded), and Settings → Composing a "Compose in plain text"
  switch that starts every message that way. Plain text hides the
  formatting toolbar (`RichEditor::set_formatting_visible`) and sends
  the message as text/plain only (the HTML part is dropped at send and
  at draft save). The text/plain alternative of every message is now a
  real rendering of the body (`window.__vireoBodyText`) rather than
  innerText: quoted blocks carry "> " on each line, nested quotes stack
  them, list items their dashes, links their address, preformatted text
  its spacing, block boundaries become line breaks.
- **Compose toolbar.** The fold threshold was the header bar's own
  natural width, which doubles the wider side to keep the (empty) title
  centred, so every button on the end row counted twice and the toolbar
  folded far too soon (880px asked for a row needing 641); it is now the
  sum of the bar's rows (`header_rows_width`). Folded, Save Draft stays,
  label and all, beside Cancel.
- **Notification clicks** (#170). A click on a new-mail notification
  opened the message's folder and, when that account's section was
  folded in the sidebar, highlighted nothing. Now: mail that landed in
  an inbox opens in the unified Inboxes whenever the sidebar has that
  row (`App::open_unified`, the old `UnifiedSelected` body); otherwise,
  or for mail a filter filed elsewhere, its folder opens and the sidebar
  unfolds the account (`Sidebar::reveal_account`, on every programmatic
  folder highlight, so "Go to Message" from the gallery gets it too).
  Underneath, four things were fixed:
  - The list builds its rows on an idle since the coalesced-rebuild
    speed-up, so a `SelectAndLoad` queued in the same pass as the
    folder's list found no rows and the notified message was never
    selected. It now waits for the queued rebuild (`pending_select`); a
    reply inside a conversation, which has no row of its own, selects
    its thread head (`thread_head_for`).
  - An inbox open in the unified view was skipped when its unread count
    moved, on the assumption that the worker's IDLE would deliver the
    new list; only push accounts IDLE, so a polled account's Inboxes
    slice waited a poll interval for mail its chip already counted
    (`sync_background_folder` no longer skips open folders).
  - The message took seconds to show: the account's worker serves one
    request at a time, and the body request sat behind the inbox list
    fetch opening Inboxes asked for, and behind the unread sweep that
    IDLE waking ran inline (an EXAMINE and a SEARCH per folder, 13
    folders at 165 ms a round trip). The notification handler asks for
    the body first; the IMAP worker moves reader loads (body, bodies,
    source, attachment downloads) ahead of queued list fetches
    (`reorder_reader_loads`, never past a move, a flag change or a
    reconnect); and the sweep keeps its place in `sweep_pending`, stops
    before the next folder whenever a request is waiting, and runs from
    the idle chain after the new mail's body prefetch (`sweep_due`)
    rather than inline.
  - After the message was read, the Inboxes chip came back for a
    moment: lists and counts the worker had fetched ahead of the queued
    STORE still reported it unread. A read/unread change now stays in
    `pending_seen` until the worker reports it stored (new
    `WorkerEvent::SeenSettled` from the IMAP, Graph and POP3 workers;
    entries expire after 20 s); meanwhile that folder's server-reported
    counts are ignored and a fetched list has the pending state overlaid.
- **Conversations move as one** (#171). With a conversation open in the
  reading pane, the Move To… picker starts with a "Whole conversation"
  switch showing the member count, on by default; picking a folder then
  moves every member the way a dragged multi-selection does
  (`drop_move`: grouped by source folder, undoable, members from
  another account reported). Move To… is also in the message list's
  right-click menu (row and multi-selection, between Mark as Spam and
  Archive; the list hands the click's point over in window coordinates
  and the app anchors the picker on the window), on the row's action
  palette, and on the reader card's action row (the page reports the
  button's place in CSS pixels with its width, so a zoomed page still
  lands it). A drag that starts on a conversation row carries every
  member, as its Delete does (`ThreadDragKeys`, published with the row
  keys; a multi-selection of several conversations expands each). The
  picker has 10px above its contents.
- **Reader cards.** A right-click anywhere on a card — its header, or its
  body frame, which never reports events to the page — opens that
  message's full menu, the list row's: reply, star, read, tags, spam,
  Move To…, archive, delete, contacts, source. WebKit's context-menu
  signal says what was hit but not where, so a capture-phase gesture on
  the webview records the pointer and the page is asked which card holds
  it (`elementFromPoint`, in CSS pixels); links, selected text, images
  and editable fields keep WebKit's own menus. Reply, Reply All and
  Forward from that menu open the pane's inline composer, like the
  card's own buttons. The card's action buttons are centred flex boxes:
  the read toggle's nested spans rode the button's text line and sat
  high.
- **A reply arriving for the open conversation** used to mark its row
  and nothing else. After each rebuild the list compares the selected
  head's conversation with the one it last handed the app
  (`emitted_thread`) and reports growth (`MessageListOutput::ThreadGrew`);
  the app merges the new members into the painted conversation,
  chronologically, with bodies from the cache and the rest requested
  (the Body handler repaints as they land). Nothing on screen moves: the
  render keeps the reader's recorded place, and when none is recorded
  yet the card at the top of the pane is pinned there
  (`MessageViewInput::HoldPlace`), so with newest first the new card
  slots in above it out of view and is marked read once scrolled up to,
  by the same visibility rule as any unread card. A card brought into
  view — the unread mark on open, the newest message — lands below the
  page's top gutter rather than flush at the viewport edge; a place the
  user scrolled to is still restored exactly. `VIREO_DEMO_ARRIVAL=<secs>`
  has the demo's mock worker deliver such a reply.

## 1.27.3 — 2026-09-11

The narrow-window sidebar peek is its own panel over an untouched rail.

- **Peek panel as a second sidebar.** The peek used to be the one sidebar
  widget flipped into the account split view's overlay mode: opening it
  collapsed the split, stood a snapshot in for the docked rail and rebuilt
  the rows expanded, so the rail's column was covered and redrawn by the
  panel's content as it slid over, and its menu and refresh appeared to
  jump. The rail is now never touched. A permanently collapsed
  `adw::OverlaySplitView` wraps the account split view; showing its sidebar
  slides a second `Sidebar` instance, in its own `ToolbarView` with the
  expanded layout's header (Refresh top-left, title, menu top-right), in
  from the window's left edge over the rail and the panes with libadwaita's
  scrim, shadow and swipe-to-close (edge-swipe-to-open is off so it cannot
  fight the message list's swipe actions). The rail keeps its rows, header
  and width throughout. The snapshot, ghost, restore-timer and rail-repaint
  machinery is gone, and with it the race that could dock the rail while
  the split view's spring was still settling and leave no sidebar and a
  dead toggle until the next press (seen on 1.17.1).
- **Two instances, one state.** Both sidebars receive the same contents,
  unread counts, busy state and folder rows (`sidebars_emit`); every
  navigation is pushed to both as a silent highlight change
  (`SidebarInput::MirrorSelection`), so the row picked in one is
  highlighted in the other. The second instance is a `mirror` and never
  picks an opening view on its own. List-box selection signals are muted
  while rows are selected programmatically: an input they queue is judged
  later against a selection that may have moved on, which made two
  instances oscillate through the app.
- **Hover peek across both panes.** With hover-expand on, the peek opens
  on the first pointer movement over the rail (not on entering it — GTK
  synthesises an enter when the rail reappears under a resting pointer as
  the panel slides away); leaving either the rail or the panel arms the
  one-second fold-back and entering either cancels it.

## 1.27.2 — 2026-09-11

Inbox and Archive use GNOME's own icons.

- **Inbox and Archive icons** are now GNOME Icon Library's
  `inbox-symbolic` and `shoe-box-symbolic` (icon-development-kit, CC0),
  copied verbatim into `data/icons/hicolor/scalable/actions/` as
  `mail-inbox-symbolic` and `mail-archive-symbolic` and re-bundled with
  `tools/gen-icon-gresource.sh`. They replace the hand-drawn tray and box
  everywhere those names are used: the sidebar, the list toolbar and bulk
  bar, the row action palette, the context menus and the reader's Archive
  button.
- **README screenshot** refreshed to show the new icons.

## 1.27.1 — 2026-09-11

French translation catch-up for the 1.26.0 strings.

- **French translation updated** (PR #160 by @frenchy82). `po/fr.po` now
  has 971 of 1054 strings translated (was 957, with 42 fuzzy and 55
  untranslated). The 14 strings 1.26.0 added are in: the tag number
  keys and "Your tags", the Tags page and Cloud Storage descriptions,
  "Nickname (optional)", "Send new messages from" and its note, the
  Backup page text and "Account of the current folder". Four existing
  strings are reworded ("Generate…" gets its ellipsis, "No keys from
  other people yet."). The 83 strings still in English are the ones
  1.27.0 added.

## 1.27.0 — 2026-09-11

The unified section grows into its own thing and the sidebar remembers
itself; the message list and the Settings window open in tens of
milliseconds; a Move To… button, "Not Spam", a tag finder, a picture as
the account avatar, list previews in the charset they were sent in, and
the Actions Palette as a menu. Everything from the 1.27.0 betas is in.

- **Move To… button** (#164, @peterweissdk). The reader toolbar has a
  folder button between Spam and Find: `ui::folder_picker` is a popover
  listing the account's folders in the sidebar's order and indentation
  (`sidebar::folder_depth`), with a search entry that filters them and
  files into the first match on Enter. It acts on the reader's target
  (`move_to_path`) or, with several rows selected, on the whole
  selection through `drop_move` (grouped by source folder, undoable,
  foreign accounts reported), listing the first selected message's
  account (`AppMsg::MoveToMenu` / `MoveSelectionTo`). The folded ⋯ menu
  has the same entry; `VIREO_SHOWCASE_MOVE=1` opens the picker in the
  demo.
- **Reply addresses the latest message** (#165, @yioannides). With only
  the list row selected over a conversation, the reply target is the
  thread's head (its oldest message). Reply, Reply All and Forward now go
  through `compose_target`: with "Newest first" on, the newest message
  from someone else (never the user's own reply; the newest of all when
  every message is theirs), and the head otherwise, matching what the
  pane shows at the top. A highlighted card is still addressed as
  itself; Archive, star, read and delete keep their thread-head rules.
- **Tag views re-read the server** (#166, @7system7). A tag view lists
  what the on-disk index holds, and the index only learned a folder's
  flags when that folder synced, so a tag set on another device stayed
  out of the view until its folder was opened here. Opening a tag view,
  and Refresh while one is open, send each account in scope
  `MailRequest::RefreshKeywords { keywords }` (`App::sync_tag_keywords`,
  an account scanned in the last 15 s is skipped): IMAP examines every
  folder and sets a `UID SEARCH KEYWORD` per configured tag against
  `Cache::uids_with_keyword` (`refresh_keywords`; `Cache::set_keyword`
  reports whether a row changed); Microsoft 365 re-lists every folder,
  whose listings carry the categories. `WorkerEvent::KeywordsSynced
  { paths }` re-reads the open tag view and re-syncs the open folder if
  it is among them. POP3 and the demo answer with nothing.
- **Send Later rows at regular weight** (#167, @yioannides). The rows
  under the Send button's caret were plain flat buttons, which GTK sets
  in bold; they carry the context-menu classes.
- **Actions Palette as a menu.** Settings → Reading → "Actions Palette as
  a menu" (`list_palette_menu`, off): a row's ⋯ opens the same menu a
  right-click shows, hung under the button
  (`MessageRowInput::ChevronClicked` → `MessageRowOutput::ActionsMenu
  { index, x, y }` in the list's coordinates, since a factory output
  cannot carry a widget → `show_context_menu`), instead of sliding the
  palette out; hover-to-open stands down while it is on.
- **A picture as the account avatar** (#162, @yioannides).
  `AccountConfig.avatar` holds the file name of a scaled copy under the
  data directory's `avatars/` (`config::avatars_dir`, `avatar_path`).
  The account editor imports a chosen image (`import_avatar_file`:
  EXIF orientation, the shorter side scaled to 256px, centre-cropped,
  saved as PNG); `config::save` prunes pictures no account refers to,
  leaving files under ten minutes old for an editor still open. The
  sidebar draws it in both disc sizes through
  `ui::initials::avatar_picture` — a `gtk::Image` at the disc's pixel
  size, since a `gtk::Picture`'s natural size is the texture's and the
  disc box would grow to it — clipped by the disc's rounded corners
  (`set_overflow(Hidden)`); textures are cached by path and modification
  time. Precedence: picture, emoji, initials. GOA reconciliation leaves
  it alone, like the colour and emoji.
- **Account editor: Appearance.** The group opens with a row holding the
  circle as the sidebar will draw it (`preview_disc`, 72px, its colour a
  stylesheet the editor rewrites through `preview_css`), redrawn as the
  colour button, name, label and email change (`refresh_preview`,
  initials from the label, else the name, else the email, as the sidebar
  derives them). "Account accent color" stands on its own; "Circle shows"
  is a linked toggle pair, initials or emoji against a picture
  (`picture_mode`), and only that side's row is shown (Emoji: Choose…
  and Use initials; Picture: Choose… and Remove) and saved
  (`saved_emoji` / `saved_avatar`); the other side's choice stays in the
  editor. Add Alias… is a regular 130px button at its group's end like
  the other panels' add buttons.
- **Reader toolbar.** Find in message moves to the right, left of Print,
  and greys out with no message open rather than hiding, so the toolbar
  never shifts.
- **Tag finder** (Settings → Tags → "Find Tags…"). Every account is
  asked for the keywords in use across all its folders
  (`MailRequest::FindKeywords` → `WorkerEvent::KeywordsFound`, fanned
  out and counted in `App::tag_scan`, with a two-minute safety net for
  an account that never answers). IMAP: EXAMINE per folder reads the
  mailbox's FLAGS line and a `UID SEARCH KEYWORD` per candidate gives
  the count (an unused keyword is dropped; `worker::is_system_keyword`
  leaves out `$Junk`, `$Forwarded`, `$MailFlagBit…` and the like).
  Microsoft 365: the mailbox's master categories with their names and
  preset colours (`graph_preset_color`), counts from the cache
  (`Cache::count_with_keyword`). POP3 has nothing to find; the demo
  answers with a fixed set. Findings merge by keyword across accounts,
  known tags are dropped, and each keyword gets a proposed name and
  colour (`Tag::name_for_keyword` / `color_for_keyword`: Thunderbird's
  `$label1`–`$label5` become Important, Work, Personal, To Do and Later
  in Thunderbird's colours; anything else reads as words and takes the
  next free palette colour). The report (`AccountsInput::TagFindings`,
  an `adw::MessageDialog` checklist) offers Import All or Import
  Selected; the button shows a spinner and "Searching…" meanwhile.
- **Not Spam** (#168). In Junk, the row menu, bulk menu and bar, the row
  palette, the reader's toolbar button, its folded ⋯ menu and the spam
  shortcut read "Not Spam": `MailRequest::MarkHam` / `MarkHamMany` set
  `$NotJunk`, clear `$Junk` (best-effort, as marking spam is) and move
  the messages back to the Inbox in one round (`mark_ham`); Microsoft
  365 moves them. `MessageListInput::SetInJunk` beside `SetRestorable`,
  `RowAction::NotSpam` / `BulkAction::NotSpam`, `RowInit.in_junk` for
  the palette; the unified views clear the state too. Icon
  `mail-mark-notjunk-symbolic` joins the bundled set; the demo's Junk
  folder holds two messages.
- **Sender logos at the size the site publishes** (`logo::discover`).
  Only the two root paths were tried, so most senders got the 16–48px
  favicon.ico. The domain's home page (first 512KB, browser-ish
  User-Agent) and its web manifest are read for `<link rel="icon">`,
  `apple-touch-icon` and manifest icons, ranked by claimed size with the
  root `apple-touch-icon.png` (180) and `favicon.ico` (32); SVG and mask
  icons are skipped. Decoding still downsizes to 160px for the cache.
- **Initials centred by their ink** (`ui::initials::InitialsPaintable`).
  The message list's avatars, the sidebar's account circles and the
  reader cards' circles are drawn from the ink extents of the laid-out
  text rather than a label's logical box: a lone letter and a pair both
  sit exactly in the middle. The list keeps libadwaita's fourteen avatar
  gradients and its name hash, so every sender keeps their colour; the
  sidebar's `glyph_picture` (sized to the circle, expanding nothing)
  replaces the label and its optical-nudge CSS; the reader embeds each
  circle as a PNG rendered at the screen's scale (`png_data_uri`, cached
  per initial and tint) with the per-address hue as before.
- **Compose folds in a narrow pane.** An inline composer (new message,
  reply, forward) in a narrow reader pushed the window's close button
  off the canvas. The composer's root is an `adw::BreakpointBin` (360px
  floor); the full header is measured on first map, and below that
  width everything but Cancel, Send and the fields chevron folds into a
  ⋯ menu (`ComposeInput::SetNarrow` / `OverflowMenu`, the OpenPGP
  toggles ticked when on). The compose header shares the reader
  toolbar's tighter spacing; the compose window opens 720px wide. Fixed
  alongside: `Compose::update_with_view` never called `update_view`, so
  every `#[watch]` in the composer (the Send/Schedule label, Delete
  Draft, the cloud button) held its init value.
- **Tags in a submenu.** The row context menu and the reader's folded
  ⋯ menu put the tag toggles behind a "Tags ›" row
  (`context_menu::MenuEntry::submenu`: the popover is a `gtk::Stack` of
  pages with a back row; a page taller than 420px scrolls). The
  palette's and the reader toolbar's tag menus stay flat.
- **Sidebar rail toggle without the smear.** The freeze-frame snapshot
  over a rebuild was a `ContentFit::Fill` picture, stretched by the
  200ms width animation of a rail toggle. It now keeps the width it was
  taken at (halign Start, clipped by the overlay) and fades out over the
  same 200ms during a toggle (`built_collapsed` tells a toggle from an
  in-place refresh); other rebuilds keep the 80ms lift.
- **Row context menu in the capture phase.** The list's secondary-button
  gesture runs in the capture phase and claims the sequence, so no
  widget inside a row can take the press first; a miss on the row band
  falls back to picking the row under the pointer.
- **Inboxes chip.** The unified Inboxes chip counts the inboxes alone
  (`App::inboxes_unread`); a filter destination has its own row and chip
  under Filters. The rule's "Count unread mail" switch keeps feeding the
  tray icon and the Background Apps status, and says so.
- **Settings.** Add Account… (no longer a pill at the foot of the list),
  Add Filter…, Add Tag… and Find Tags… are regular 130px buttons at
  their group's end, stacked where a group has two. The Tags description
  breaks before "Drag a tag to reorder".
- Showcase hooks: `VIREO_SHOWCASE_FIND_TAGS`, `VIREO_SHOWCASE_ROW_MENU` +
  `VIREO_SHOWCASE_MENU=main|<submenu>`.
- **Filters in the sidebar.** The unified "Filtered Folders" row is
  "Filters" (`row_title`, the heading-style section, and the Settings →
  Sidebar rows that name it). The per-rule "Show under All Inboxes"
  switch is gone: `FilterRule.show_in_unified` is removed (older
  `filters.toml` files still load; the key is ignored) and the unified
  Filters section lists every rule's destination
  (`unified_folder_refs`), switched on or off as a whole. Each account's
  own Filtered Folders section is gone too; instead a destination folder
  is marked in place in the account's hierarchy (`filter_icon` →
  `FolderGlyph`): a custom folder wears the filter-folder glyph in the
  account's colour (`filtered_folder_icon`, `acct-tint-{id}`), a main
  folder (Archive, Junk…) keeps its grey glyph with a 9px
  `filter-symbolic` mark on the icon's corner in the account's colour
  (`FolderGlyph::Marked`, `.filter-mark`; bottom-right in the rail, where
  the unread badge has the top). The unified Filters rows show the
  kind's glyph tinted. `co.hyprlab.Vireo-filter-symbolic` (GNOME's
  three-bar filter) joins the bundled icon set.
- **Tags under each account** sit between the essential folders and the
  "Folders (N)" list.
- **One folder context menu** (`folder_menu_items(id, &Folder,
  filtered)`) wherever a folder is listed — under its account, as a
  unified Filters row, or in a heading-style filtered section: Mark as
  Read, Refresh, "Edit Filter…" for a filter destination
  (`CtxAction::EditFilter { account_id, path }` opens Settings on the
  Filters page with that rule's editor), Rename/Delete for custom
  folders, Empty for Trash and Junk. The unified rows drop their extra
  "Account Settings…" item. Every tag row (unified, heading-style,
  per-account) takes a right-click: "Edit Tag…"
  (`attach_tag_context_menu`, `CtxAction::EditTag(keyword)`).
- **Filter and tag editors are pages.** `open_filter_page` /
  `open_tag_page` push an `adw::NavigationPage` (tags `filter` / `tag`)
  on the accounts panel's navigation view, like the account and cloud
  editors: a header with Save and the window's close button, Enter in a
  field saves (`push_form_page`, `form_save`). `AccountsOutput::EditorOpen`
  carries the settings page that owns the open editor
  (`Option<&'static str>`), so the leave-editor prompt says filter or
  tag and saves through the open page (`AccountsInput::SaveOpenPage`);
  `CloseEditor` pops any of the three. The colour chooser parents to the
  active window. The Filters and Tags list cards lose their pencil (and
  the filter cards their "Count unread" switch, which lives in the
  editor) for a chevron, like the account and cloud cards.
- **Unread chips per unified row** (Settings → Sidebar → Unified →
  "Unread counts", an expander with a switch each for Inboxes, Starred,
  Drafts, Archive and Filters): `UnifiedChips` in `privacy.toml`
  (`[unified_chips]`, all on; the old `unified_chip` still counts for the
  Inboxes row through `load_unified_chips`), read by the sidebar's
  `chip_shown(row)` at every chip site, rail dots included.
- **Chips never overflow.** `style_badge(label, max_chars)` is the one
  way to make an unread chip: ellipsized past five digits (four in the
  rail's corner badges), and the unified header titles ellipsize, so a
  wide chip shortens the title rather than pushing the chevron out.
- **Unified glyphs aligned.** Rows under Filters and Tags no longer take
  the `.unified-subrow` 2px pull-in that centres the 21px account pills
  (`build_unified_sub_row(..., pill)`), so their 16px icons and discs sit
  on the header's icon column; their label gives up the same 2px.
- **Renamed folder follows the selection.** `apply_folder_rename` left
  `selected` on the old path, so every auto-fetch asked the server for a
  mailbox that no longer existed ("Could not load Vreo" every minute
  after Vreo → Vireo). The selection (and any child path) moves with the
  rename, the sidebar row is reselected, and a `LoadMessages` is queued
  behind the `RenameFolder` on the worker so the cleared view refills.
- **"All Inboxes" is "Inboxes"**, in the sidebar, Settings, README and
  the metainfo feature list.
- **Archive row** in the unified section (`UnifiedKinds.archive`,
  `archive_expanded`, rail fold-up and unread-chip switches).
- **Tag views cached.** Opening a tag shows the cached list at once
  (`tag_view_cache`) and reads the index off the main thread
  (`AppMsg::TagViewLoaded`).
- **List previews in the right charset** (#159, @7system7). The preview
  line under a subject read the first part's bytes as UTF-8, so an
  `iso-8859-2` body showed a replacement character per accented letter
  while the reader was fine. The summary fetch now asks for
  `BODY.PEEK[1.MIME]` alongside the slice; `preview_from_part` works on
  bytes, transfer-decodes first and reads the text in the declared
  charset through mail-parser's table (`decode_text`), UTF-8 and ASCII
  directly. Parts inside a nested multipart use their own Content-Type
  (folded headers unfolded, `mime_header`). A slice cut mid-character
  drops the fragment; undeclared 8-bit text falls back to Windows-1252.
  A first part that is a file (photo mail) yields an empty preview and
  hands off to the `BODY[TEXT]` retry (`retry_missing_previews`, now
  shared), which tolerates a MIME preamble; cached rows still holding
  replacement characters are re-read up to 12 per folder load
  (`redecode_garbled_previews`).
- **Unified section.** Starred, Sent and Drafts rows join All Inboxes,
  each built by one builder (`UnifiedRow`, `build_unified_row`): the
  header opens the merged view, the caret (or a long-press) opens the
  accounts' own folders of that kind. The unified view merges a set of
  (account, folder) slices (`UnifiedView::{Kind, Filtered}`,
  `unified_slices`) rather than one folder per account, carried through
  load, refresh, mark-read, index and background-sync paths. Filtered
  Folders and Tags placed "In the unified section" are unified rows too;
  their headers open every rule's folder merged and every tagged message
  (`tag_view` keyword `None`). "Above" and "Below the accounts" keep the
  heading style. Sent wears no unread chip anywhere. The section heads
  the scrolling sidebar rather than the pinned area (it can stand taller
  than a short window), and its rows stack with no gap (`.unified-item`).
- **Per-account Filtered Folders and Tags** under each account's Folders
  heading, whatever the unified section shows: every rule's destination
  (`account_filtered_folders`) and every tag scoped to that account
  (`TagSelected { account }`; the cache's keyword query was already
  per-account). Section widgets are keyed by `Slot::{Unified,
  Account(id)}`.
- **Settings → Sidebar** is three groups. "Sidebar": "Accounts in the
  sidebar" (`show_accounts`, also the main menu's "Show Accounts" check
  item, a stateful `app.show-accounts` action, and Ctrl+Shift+A), chevron
  placement, Attachments/Contacts rows, hover-expand, "Remember the
  sidebar layout" (`remember_sidebar`; off starts every launch with every
  account and section folded, accounts folded as they arrive in
  `SetAccount`) and "Remember icon rail state" (`remember_rail`).
  "Unified": a switch per row (`unified_kinds`, `unified_tags`) plus the
  unread-count switch and the two placement combos. "Icon rail": unread
  dots (`rail_dots`, a `.rail-dots` style on the rail's containers) and
  "Fold up expanded items" (`RailFold { enabled, accounts, all_inboxes,
  starred, sent, drafts, filtered, tags }`), an expander row whose enable
  switch is the master. Everything defaults to on.
- **Sidebar layout persisted.** `sidebar.toml` gains `unified_expanded`,
  `filtered_expanded`, `tags_expanded`, `starred_expanded`,
  `sent_expanded`, `drafts_expanded`, `filtered_expanded_accounts` and
  `tags_expanded_accounts`, reported by `SidebarOutput::SectionsOpen` and
  the per-account toggles.
- **Icon rail.** The Filtered Folders and Tags headings sat 2px left of
  every other rail item (a padding rule meant for the full sidebar);
  fixed with a rail-scoped rule. "Fold up expanded items" is a view of
  the rail, not a change to what is saved: while collapsed, ticked items
  start folded; anything opened or folded in the rail — a long-press on a
  unified row, a click on an account avatar — lands in the rail's own
  `rail_open`/`rail_open_accounts` states, cleared whenever the sidebar
  changes width, so the full sidebar comes back exactly as it was left.
  The rail carries no chevron buttons any more; the tooltip says
  "Long-press to expand or collapse", and the long-press works in the
  full sidebar too, alongside the chevrons.
- **Tag rows** indent like the Filtered Folders rows (the same leaf
  expander slot) and use regular weight.
- **Message list speed.** Measured with a 15,000-message demo mailbox
  (`VIREO_DEMO_BULK`), a switch into a unified view took 300–600ms: 200
  row widgets built at 1.5ms each, the previous 200 destroyed first, two
  or three times per switch. Now: rebuild requests coalesce
  (`queue_rebuild`, one rebuild per main-loop pass ahead of GTK's
  layout); the first 20 rows build synchronously and the rest in idle
  chunks (`fill_rows`, `row_send` guards indices, `flush_rows` before
  structural edits); a page switch hands the pane a fresh list box and
  retires the old rows at idle (`discard_rows`, `wire_list`); the row's
  eleven action-palette buttons build on first open (`build_palette`,
  0.9ms per row from 1.5); "load more" appends when the existing rows are
  unchanged (`row_sigs`). An arriving folder list identical to the held
  one no longer re-threads or re-emits; a unified view seeds missing
  slices from the on-disk index when it opens. Warm switch ≈55ms, cold
  ≈40ms. `VIREO_SHOWCASE_UNIFIED=sent|starred|drafts|filtered|tags`
  drives the rows in the showcase; timings log at debug level.
- **Settings window speed.** Opening took about a second (reportedly
  several with eight or more accounts): every account's passwords were
  read from the keyring first, the icon gallery decoded the catalogue,
  the dictionary list read directories, the OpenPGP page ran gpg, the
  signature editor's WebKit view was created, and the stack measured
  every page. Passwords load when an account's editor opens, off the
  main thread (`AccountSecrets`, with a sync fallback at Save); the
  gallery (`app_icon::texture` now cached), dictionaries and gpg probe
  run after the first paint at low priority; the signature editor and
  the editor page mount on first use; the stacks are non-homogeneous and
  unshown pages join after the first paint; the window is built hidden
  1.5 s after startup and kept (`set_hide_on_close`), the accounts panel
  rebuilt on reopen only when its inputs changed (`accounts_seed`). First
  open ≈170ms, reopen ≈70ms. The settings and account section stacks
  switch without a crossfade.
- **Showcase hooks**: `VIREO_SHOWCASE_SETTINGS_REOPEN`, `VIREO_SHOWCASE_RAIL`,
  `VIREO_SHOWCASE_TOGGLE`; `FolderKind` derives `Hash`, `Message`
  derives `PartialEq`.

## 1.26.0 — 2026-09-10

A default sender for new messages and number keys for tags (#157), the
services' own marks throughout Settings, a Cloud Storage panel that works
like Mail Accounts, and a fuller settings backup.

- **Default sender for new messages** (#157, @7system7). Settings → Composing
  → "Send new messages from": the account of the current folder (as before)
  or any enabled account or alias (`config::compose_default_from`, an
  address). New Message, Compose-to from a contact, `mailto:` links and file
  hand-offs all open from it (`App::new_message_from`,
  `ComposePrefill::from_address`; `build_compose_init` prefers the reply
  address, then this, then the account's own). Replies are untouched. The
  row hides with a single identity; a default whose account is disabled
  falls back silently. The combo's value label gets 50px beyond
  libadwaita's ellipsized width (`widen_combo_value`).
- **Tags by number** (#157 follow-up). With single-key shortcuts on, `1`–`9`
  add or remove the first nine tags in Settings order and `0` takes every
  configured tag off the message (keypad digits too; `Shortcut::Tag`,
  `Shortcut::ClearTags`, which re-reads the message between removals).
  The tag list in Settings drags to reorder (`AccountsInput::MoveTag`), the
  first nine rows show their key, and the Ctrl+? reference adds a
  "Your tags" section.
- **Service marks.** `data/brands/` carries the official marks of the six
  cloud services and eleven mail providers (sources and a trademark notice
  in its README; the project README says they are not under the AGPL, per
  AGPLv3 §7(e)); `src/brand.rs` embeds 128px PNGs rendered from them and
  decodes at the size shown, cached. Vireo's own blue envelope stands for
  IMAP/POP3 and unknown servers, the yellow one for custom OAuth. Shown in
  the cloud Service picker, the Cloud Storage panel (a strip across from the
  heading, and each row), the cloud editor (a header mark following the
  picker), the mail Provider picker in Settings and the welcome wizard,
  the Mail Accounts list, the account editor header, and both GNOME Online
  Accounts import lists (`Provider.brand`, `brand_for_account`,
  `brand_for_goa`, `provider_factory`). The picker factories bind by name,
  since a combo row's selected-value slot has no list position.
- **Cloud Storage panel.** The Service picker lists Nextcloud, ownCloud and
  OpenCloud separately (`CloudAccount::product`; accounts from before ask
  their server's `status.php` once, `cloud::detect_product`). Rows are the
  Mail Accounts card: mark, name over details, an on/off switch
  (`CloudAccount::enabled`; off keeps the account but the composer no longer
  offers it, `cloud::load_enabled_accounts`) and a chevron; the row opens
  the editor. Remove moves into the editor header left of Save, shown only
  for an existing account, and asks first. The name row is "Nickname
  (optional)"; the description is reworded with the providers on their own
  paragraph; Link defaults sit further below Check Connection.
- **Account editor.** Remove moves into the header left of Save (it still
  asks first); the Remove group at the bottom of the form is gone. The
  Provider picker's manual entry is renamed "IMAP/POP3 Account" and sits
  first, in Settings and the wizard, and stays the default.
- **Settings window remembers its category** for the session
  (`App::last_settings_page`, `PrefOutput::PageShown`); the "opens to
  Accounts" preference decides only the first open, an explicit Accounts
  request still goes there, and bringing an open window forward no longer
  switches it to General.
- **Settings backup** carries the cloud storage accounts (sign-ins stay in
  the keyring) and every language's spell-checker word list, both optional
  sections so an older bundle imports without wiping them; words are merged
  on import, never removed. The Backup page and the import dialog say what
  a backup holds. The optional hand-written `oauth.toml` stays out (it
  holds a client secret).
- **Reader.** Find-in-message uses `loupe-with-arrow-symbolic` (from the
  GNOME icon development kit, kept under `data/icons`).
- **French** (PR #158, @frenchy82): the 1.25.2 cloud strings and fourteen
  corrections, merged against the refreshed template; the strings added in
  this release await translation.
- **Credits.** Yiannis Ioannides (@yioannides, PR #75) joins the About
  window's Thanks list, the README and the website; @p-mitana joins the
  About window.
- README: tagline without "clean".

## 1.25.2 — 2026-09-09

Cloud attachments grow to OneDrive, Dropbox and Seafile, with link terms
chosen per upload; recipient suggestions remember everyone you write to.

- **OneDrive, Dropbox and Seafile as cloud storage** (#144 follow-up).
  Settings → Cloud Storage starts with a Service choice: Nextcloud,
  ownCloud or OpenCloud as before, OneDrive, Dropbox, or Seafile.
  - *OneDrive* goes through GNOME Online Accounts: the editor lists the
    Microsoft 365 accounts GOA has (`goa::list_files_accounts`, the Files
    switch shown when off) and the account keeps only the GOA id
    (`goa_id`; no keyring entry, `CloudAccount::has_secret`). Tokens come
    from GOA's `GetAccessToken` at each use. Simple upload to 60 MB, then
    an upload session in 10 MiB chunks, rename on a taken name,
    `createLink` (anonymous view) with the expiry and password. What the
    plan allows on a link is probed at Check Connection or Save
    (`cloud::probe_link_terms`: a personal drive with a free-tier quota
    takes neither expiry nor password, a Microsoft 365 personal one both,
    a business drive an expiry but no password), kept on the account
    (`link_expiry`, `link_password`, `link_note` in `cloud.toml`), and the
    rows it rules out are greyed out with the reason in the editor and
    the upload dialog; the check result says what still works. A new
    OneDrive account starts with both off. Google Drive was built the same
    way and dropped: Fedora builds GOA without Google's Files feature, so
    its token carries no Drive scope.
  - *Dropbox* signs in through the browser (OAuth with PKCE against the
    app key typed in, or one the build carries via `oauth.toml`
    `[dropbox]` / `VIREO_DROPBOX_CLIENT_ID`; the listener sits on the
    fixed port 41597 because Dropbox matches redirect URIs exactly, and a
    new sign-in takes the port over from a stale one), keeps the refresh
    token in the keyring under `cloud:dropbox|<e-mail>`, uploads through
    `files/upload` or an upload session over 150 MB (autorename on a
    taken name, folders made on the way), and shares with
    `create_shared_link_with_settings`; a link password or expiry on a
    Basic plan is reported as such. The editor carries step-by-step app
    setup instructions.
  - *Seafile* signs in with the account password (turned into an API
    token by `api2/auth-token/`); an account with two-step verification
    enters the current code too, and the token the server returns is what
    the keyring keeps (`seafile_login_with_code`, `X-SEAFILE-OTP`).
    Uploads go into a library (found by name, made when missing) and a
    folder inside it through the upload-link endpoint as a streamed
    multipart body; `api/v2.1/share-links/` makes the link with the
    password and `expire_days`.
  - Old `cloud.toml` entries read as Nextcloud. **None of the three was
    tried against a live account.**
- **Per-upload link terms.** The composer's cloud upload dialog (shown
  for every upload now, the account row only with more than one account)
  carries the expiry in days, the password switch and a password field,
  seeded from the chosen account's settings and reset when the account
  changes; what is set applies to that upload alone. A typed password is
  used for every file of the upload, an empty field gets one generated
  per file. `ComposeInput::CloudUpload` carries the adjusted account copy
  and `link_password`; `cloud::upload_and_share` takes the fixed
  password.
- **Cloud account editor as a page.** Adding or editing a cloud account
  slides an editor page in over the Cloud Storage list, the way the mail
  Accounts editor does (an `AdwNavigationView` in `CloudAccounts`, a
  header with Save, the shared settings header hidden meanwhile and the
  leave-editor prompt covering it; `CloudAccountsOutput::EditorOpen`,
  `PrefInput::CloudEditorOpen`). The expiry and password rows form a
  "Link defaults" group that says the upload dialog starts from them and
  can change them per upload; "0 keeps the link indefinitely". The name
  row is titled "Account name, such as … (optional)" per service.
- **Recipient suggestions remember everyone you write to.** The worker
  recorded a sent message's recipients only when SMTP or Graph succeeded
  on the first try; a send through the Outbox, a scheduled one or a
  flush never recorded them. The app now records them at the moment Send
  is pressed, whatever route follows, hands them to every composer
  already open (`ComposeInput::AddSuggestions`), and logs a failed
  write. Your own account addresses are in the list too, flagged and
  sorted after everyone else (`Suggestion::own`), where before they were
  left out altogether.
- **Settings window** opens 32 px taller (772), so its sidebar needs no
  scrollbar.
- **App icon gallery** gains "Vireo envelope, blue subtle": the bird
  envelope with the bird in a darker blue, after the yellow one.
- **Sign-in success page** shows the bare app icon, without the rounded
  tile behind it.

## 1.25.1 — 2026-09-09

French translation catch-up and a message-list drawing fix.

- **French translation updated** (PR #156 by @frenchy82). `po/fr.po` now
  has all 949 strings translated (was 889, with 25 fuzzy and 35
  untranslated), covering Send Later, cloud attachments, Empty Trash and
  Empty Junk, drafts and the reply panel fields. The fuzzy matches left by
  the 1.25.0 template merge are resolved, and a few existing strings lost a
  stray trailing period or gained sentence case to match the source.
- **Thread node dots and the last reply's rail stub are whole again.** The
  swipe surface added in 1.23.0 clips the row to its own box, but a thread
  member's node dot and the last reply's rail stub reach a few pixels left
  of it to sit on the group's rail, so both came out cut in half. The clip
  now starts that reach further left.
- **Demo content.** The demo (`VIREO_DEMO`) ships three tags and one
  filter rule per account, filing into Newsletters, Invoices and Orders
  folders with their own sample mail, and the Q3 roadmap thread runs five
  messages deep, so screenshots show the Tags and Filtered Folders sections
  and an expanded thread without staging. The README screenshot is
  refreshed.

## 1.25.0 — 2026-09-09

Send Later, cloud attachments, and a round of composer and drafts work.

- **Send Later** (#145, requested by @7system7). A dropdown beside Send
  offers Send now, tomorrow morning (8:00), tomorrow afternoon (13:00),
  Monday morning (8:00), or a date and time from a calendar and hour/minute
  picker. A scheduled message is built at once (attachments included) and
  parked in the Outbox with its time, where it reads "Scheduled for …" and
  can be edited (the editor shows the time, with "Send now instead"), sent
  now, or deleted. The app checks every half minute and flushes what is due
  by id, so the ordinary Outbox flush leaves scheduled mail alone; a message
  whose time passed while Vireo was closed goes at the next launch. IMAP and
  Graph accounts alike. `OutgoingMessage.send_at`; the `outbox` table gains
  `send_at` (added in place on existing databases). The Send button and the
  dropdown join as one accent control with an inset divider.
- **Cloud attachments** (#144, requested by @7system7). Settings → Cloud
  Storage holds Nextcloud, ownCloud and OpenCloud accounts (URL, user, app
  password in the keyring, upload folder, link expiry in days, optional
  download password) with a connection check. With an account set up, the
  composer's header has an upload button beside Attach: files go up over
  WebDAV into the account's folder (a taken name gets the time appended),
  each is shared by public link through the OCS files-sharing API with the
  account's expiry and password, and a line with the link, the size and
  those terms lands in the body above the signature and any quoted
  original. Links show as "(link)" chips beside the attachments; removing
  one removes the line. Download passwords stay out of the message and
  show in a bar with Copy. `src/cloud.rs`, `src/ui/cloud_accounts.rs`,
  `cloud.toml`.
- **Empty Trash and Empty Junk** (#152, requested by @yioannides) in the
  sidebar's folder menu, after a confirmation: IMAP searches the folder and
  expunges every uid, Graph lists it and deletes each message; the list and
  chip clear at once. `MailRequest::EmptyFolder`.
- **Reply panel fields** (#154, requested by @yioannides). The inline
  reply's header has a chevron that unfolds its From, To and Subject rows in
  place; the Composing preference "Show From, To and Subject in the reply
  panel" opens every reply with them showing.
- **Lone messages as inset cards** (#153, @yioannides). The card view has
  been the default since 1.18.x, but only for new installs: every settings
  save writes every key, so older installs stayed full-bleed without
  choosing it. The default is applied once (`single_card_default_applied`
  in privacy.toml); the Reading preference still turns it off.
- **Quote folding keeps interleaved replies** (#150, reported by
  @EmmanuelP). The ••• fold hid everything from the first quote to the end
  of the body, which took a reply written below a quote with it. A quote is
  now folded only when what follows the quote run is nothing, a signature
  (`--`/`__` delimiter line or a signature-class element) or a
  mailing-list footer; anything else means an interleaved reply and the
  message shows in full. Outlook's reply header and Vireo's own attribution
  line still fold everything after them. `tools/test-quote-fold.py` runs
  the reader script in a real WebKitGTK view over a dozen body shapes.
- **Quote, bulleted and numbered list buttons are toggles** (#137
  follow-up, @EmmanuelP). Clicking Quote inside a quote steps the paragraph
  out one level, the same move as Enter twice; the three buttons show the
  pressed look while the caret sits in their block, from a `vireoFormat`
  script message on every selection change.
- **Drafts.** A draft with no recipient yet can be saved (it failed with
  lettre's "missing destination address": drafts now build through
  `build_draft`, which gives a recipient-less message an explicit envelope
  that never reaches the bytes). Selecting a draft opens it in the reading
  pane's composer (double-click or Enter still open a window). The composer
  has a Delete Draft button while editing a draft, which moves it to Trash
  with undo. The Drafts chip counts every draft (IMAP `STATUS (UNSEEN
  MESSAGES)`, `SEARCH ALL` on recount, Graph `totalItemCount`).
- **French translation** (#151, @frenchy82): the last strings from 1.24,
  plus accent and wording fixes. New strings from this release are open.
- Showcase hooks: `VIREO_SHOWCASE_FOLDER=drafts|sent|archive|junk|trash`
  switches the demo to that folder; `VIREO_SHOWCASE_SETTINGS=<page id>`
  opens any Settings category.

## 1.24.3 — 2026-09-08

French translation catch-up.

- **French translation updated** (PR #149 by @frenchy82). `po/fr.po` now
  has 884 of 889 strings translated (was 708, with 50 fuzzy and 131
  untranslated), covering the OpenPGP pages and banners, tags, automatic
  Junk/Trash emptying, the reader font and colour overrides, swipe actions
  and the two-pane settings window. Landed with mechanical fixes: 51
  translations had a stray leading space, the `{signer}` placeholder was
  missing from the encrypted-and-signed banner, two wrong fuzzy matches
  (`Senders`, `{n} more address`) were cleared, and two typos corrected.
  Still untranslated: `Senders`, `{n} more address`, `Custom colour…`,
  `Tag Colour` and the export-log description.

## 1.24.2 — 2026-09-08

Any colour for a tag, and a composer that follows the theme.

- **Custom tag colours** (#147, requested by @yioannides). The tag dialog
  has a ninth disc after the eight palette colours: a hue wheel until a
  colour is picked, then that colour. Pressing it opens the GTK colour
  chooser (no alpha); the pick is stored as `#rrggbb` in `tags.toml` like
  a palette colour, so chips, sidebar dots and tints need nothing new. A
  tag whose colour is not in the palette opens on that disc. The discs lay
  out as two rows of five and four.
- **The composer takes its grounds from the theme** (#148, reported by
  @yioannides). The composer pane's background was the stock GNOME page
  shade (`#141414`/`#f1f1f1`) and the editor painted WebKit's `Canvas`,
  whatever the theme said, so under a custom GTK theme the composer stood
  out from the reader. The reader's theme-ground resolution (issue #62) is
  now a shared `theme_grounds_for()`; the scheme CSS takes the page ground
  from it and the editor document the view ground. A live light/dark flip
  re-resolves both: the CSS lookup runs on the next main-loop pass (named
  colours are re-resolved after the dark-notify signal, not before it, so
  an immediate lookup answered for the scheme just left), and the open
  editor document is re-grounded through a style-manager handler the
  editor disconnects when it goes.
- Showcase hooks for captures: `VIREO_SHOWCASE_REPLY` opens the inline
  reply composer, `VIREO_SHOWCASE_FLIP=dark|light` flips the app theme at
  6 s, `VIREO_SHOWCASE_EDIT_TAG=<index>` opens a tag's editor (past the
  end: Add Tag).

## 1.24.1 — 2026-09-08

Three preview lines are three lines again, and a swipe slides flush.

- **Multi-line previews clipped since 1.23.0.** The swipe surface wrapped
  around every row (#135) never declared a size-request mode, so GTK took
  it for constant-size and measured the row's height without a width; the
  wrapping preview label answered for the wrong width, and "3 lines"
  rendered as one full line and a clipped second. The surface now forwards
  its content's height-for-width mode.
- **Swipe to archive or delete slides the bare content over a full-width
  strip.** While a row is being swiped its hover and selection pill is
  suspended (the tint fades out, the rounding drops) so the content meets
  the coloured strip flush, and the strip runs the list edge to edge: the
  6px side inset moved from the list row onto the pill, so nothing in the
  geometry changes and the list never shifts as a drag starts or settles.
  A `swiping` row class is held from the first drag until the snap-back
  animation lands.

## 1.24.0 — 2026-09-08

The reader's own fonts and colours over the senders'.

- **Use my own font, Use my own colours** (#56, requested by @yioannides).
  Two switches in Settings → Preferences → Reading. The first sets every
  message in one font and size, whatever the sender chose: the interface
  font, or any picked with the font button under the switch. Headings keep
  their relative size and `pre`/`code` stay monospaced. The second ignores
  the sender's text and background colours, so each message reads as plain
  text on the reader's own ground, links in the accent colour; pictures
  are kept. Both reach the printed page too. Every message card gains a
  toggle on its action line that shows that one message as its sender
  formatted it, and back, for the session. The reader's stylesheet is laid
  over the message last and at id weight, so it outranks a sender's
  `!important` rules short of inline ones; the message itself is
  untouched, so View source, replies and forwards carry the original.
  Stored in `privacy.toml` as `override_fonts`, `reader_font` (a Pango
  description) and `override_colors`.
- **Empty Junk and Trash automatically** (#140, requested by @typedev).
  Two per-account choices in the account editor's Syncing group: never,
  or after 7, 14 or 30 days. At each sync (a few times a day at most) the
  worker deletes for good whatever in that folder is older than the age,
  counted from the day the message reached the server, the way Thunderbird
  and Apple Mail count. IMAP asks the server with `SEARCH BEFORE` and
  expunges; Microsoft 365 filters the well-known folder on
  `receivedDateTime` and deletes each message. A manual Special Folders
  assignment names the folder to sweep. POP3 accounts have no server
  folders, so the choice does nothing there. Failures are logged and
  retried at the next sync. Stored per account as `empty_junk_days` and
  `empty_trash_days`.
- **Settings in two panes** (#141, requested by @typedev). The settings
  window is a sidebar of categories beside the chosen category's groups,
  in place of the two long scrolling tabs. Under Accounts: Mail Accounts,
  Tags, Filters, Senders (the allowed and blocked lists); under Settings:
  General (with notifications), Appearance, Sidebar, Message List, Reading
  (with conversations), Composing (with spelling), Privacy, Date and Time,
  System, Backup. The Filters and Senders pages carry a search box that
  narrows their lists as you type, so a long allow list or rule set is no
  longer a scroll. The window opens wider to make room; under 640sp the
  panes collapse to one, the sidebar first. The account editor still opens
  over the content pane with its own back and Save header.
- **OpenPGP, first slice: reading** (#133, requested by @greedykangaroo01).
  Vireo now decrypts and verifies incoming OpenPGP mail through the user's
  own GnuPG: `gpg` on the path, the keyring in `~/.gnupg`, the agent and its
  pinentry for passphrases. PGP/MIME (`multipart/encrypted`,
  `multipart/signed`) and the inline forms (an armoured block or a
  clear-signed block in the text) are recognised. A message card shows a
  lock (encrypted) and/or a shield (signed) beside the sender, green when
  the signature checks out against a key the keyring trusts, amber for a
  doubt (unknown or untrusted key, expired), red for a failure (bad
  signature, revoked key, undecryptable); clicking it opens the verdict
  with the details, above the sender check. Nothing decrypted is written
  to disk: an encrypted message is decrypted for the reader at each open
  (the agent remembers the passphrase), its body and attachments are never
  cached, and the background prefetch leaves encrypted mail alone so no
  passphrase prompt appears on its own. Signature verdicts are cached with
  the sender check. The Flatpak gains access to `~/.gnupg` and the agent
  socket.
- **OpenPGP, second slice: keys and sending, without a terminal** (#133).
  An OpenPGP page in the settings sidebar lists your own keys and other
  people's: generate a key for one of your addresses (a signing key with
  an encryption subkey; the passphrase goes to gpg down a pipe and is not
  kept), import a key file, export a public key, fetch a key by address
  (WKD, then the keyservers), trust a key (a local signature with your own,
  the fingerprint shown to check first) and remove one. In the reader, the
  verdict popover offers "Fetch the sender's key" when the signing key is
  missing (the message's own Autocrypt key first) and "Trust this key…"
  when it is unvouched; either re-fetches the message so the chip follows
  the keyring. An attached public key gets an "Import OpenPGP key" action in
  the attachment drawer. Each account can name the key it signs with
  (Automatic picks by address). The composer gains Sign and Encrypt
  toggles: Sign sends PGP/MIME `multipart/signed` (the signed bytes are the
  entity lettre puts on the wire; `micalg` from gpg's own digest), Encrypt
  sends `multipart/encrypted` to every recipient's key and your own, signed
  inside; a missing key of yours or theirs is named before anything leaves.
  Drafts are kept as written; signing and encrypting happen at send. A reply
  to an encrypted message starts with Encrypt on. The README carries a
  setup guide.
- **Settings window details.** The window opens at a fixed 740px and no
  longer remembers a resize; the app menu entry reads "Settings"; the
  account editor keeps the window's close button in its own header, and
  choosing another category while an editor is open asks to save, discard
  or stay. The General category wears the puzzle-piece icon.

## 1.23.1 — 2026-09-07

Every move and delete on iCloud failed since 1.22.0; the fix, and the
server conversation in the log so the next such report explains itself.

- **iCloud: "Could not move … Parse Error" on every delete, archive or
  move** (reported by Jason on his own account). iCloud's capability list
  has no MOVE, so since 1.22.0 the no-MOVE fallback (#128) ran there, and
  the IMAP crate sends `UID COPY`'s mailbox name as given, unlike `UID
  MOVE`'s: iCloud's "Deleted Messages", with its space, went out bare and
  the server rejected the command. The name is now quoted (RFC 3501 quoted
  string), with a test. Every UID set the worker sends is also
  normalised: sorted, deduplicated and collapsed into ranges.
- **The server conversation is in the log.** The console records each
  IMAP command Vireo sends (`> UID COPY 150100:150103 "Deleted
  Messages"`) and the server's verdict (`< OK` or `< BAD Parse Error`),
  plus the sign-in mechanism and IDLE starts, without message bodies or
  secrets; the Microsoft Graph requests and their status; the POP3
  commands (PASS redacted); and each SMTP send. All of it under the
  `vireo::imap`, `vireo::graph`, `vireo::pop3` and `vireo::smtp` targets,
  so "Export log" carries it after the fact; stderr sees the failures
  only. On failure the bulk-move path also names the folders and the set.
- **`uninstall.sh`** (PR #142 by @thecalamityjoe87): undoes what
  `install.sh` placed in the prefix — binary, icons, launcher,
  translations — and the icon override the app writes for a chosen app
  icon; `--purge` also removes the settings, cache and data directories
  (keyring passwords stay). Same `PREFIX` convention as the installer.

## 1.23.0 — 2026-09-07

Tags, swipe actions on message rows, a redrawn icon set with a new
default, a log export for bug reports, four fixes, and the French
translation completed.

- **Tags** (#71, requested by @yioannides, with the folders-versus-tags
  discussion from @p-mitana and @deusnovus). Coloured labels a message can
  carry several of, defined in Settings → Accounts → Tags (name, colour,
  keyword). A tag is stored on the server as an IMAP keyword, the
  standard's own per-message user flag beside `\Seen` and `\Flagged`, so
  the same tag shows in Thunderbird, Apple Mail or a webmail, and theirs
  show in Vireo once a tag names their keyword (Thunderbird's built-in
  five are `$label1` to `$label5`; the tag dialog explains). Microsoft 365
  accounts store them as categories. POP3 accounts, and IMAP servers whose
  PERMANENTFLAGS refuse custom keywords, keep the tag in Vireo's own index
  against the Message-ID instead, with a one-time notice.
- **Where tags show.** A pill at the end of the subject on every list row;
  chips beside the sender on conversation cards and under the subject of a
  full-bleed message; a collapsible Tags section in the sidebar, above the
  accounts, that lists every tag and opens a cross-account view of the
  mail carrying it (Trash and Junk excluded, Gmail's per-label copies
  collapsed to one row).
- **Where tags are set.** The message's right-click menu, the Actions
  Palette's new tag button, the reader toolbar's tag button and the
  reader's overflow menu: one entry per tag, its swatch filled where the
  message already carries it. Untagging a message inside its own tag view
  drops the row.
- **Rules can tag.** The filter dialog gains "Tag with" beside "Move to",
  and "Move to" gains "Leave in Inbox", so a rule can tag, file, or both
  (the tag goes on before the move and travels with it). Tag-only rules
  hide the two folder switches on their row.
- **Swipe actions** (PR #135 by @thecalamityjoe87, for #92 by
  @taprobane99): drag a message row sideways with the mouse or a
  two-finger trackpad swipe. Left deletes, right archives; the row slides
  off a coloured strip naming the action, dimmed until the drag passes the
  commit distance. Settings → Message List gains "Swipe actions" (on by
  default) and "Reverse swipe directions". Built on `AdwSwipeTracker` over
  a small `AdwSwipeable` container (`SwipeSurface`) that keeps the row's
  content on top of a fixed action strip.
- **Dragging a message to a folder** now carries a cursor-sized white
  envelope (the icon gallery's) instead of the raw payload text, and the
  row fades to half strength until it lands (#92 aside). The
  per-account rows under All Inboxes and the Filtered Folders rows take
  drops too: a message dropped on one moves to that folder, provided it
  belongs to the same account.
- **A redrawn icon set, and a new default.** The app's icon is now a
  blue envelope with the bird on it; the 1.21 squircle-with-a-V becomes
  the "Logotype" gallery entry. The gallery is redrawn to GNOME's icon
  guidelines: four more Vireo envelopes (yellow, white, beige, faded
  blue), six plain envelopes (blue, yellow, white, beige, starfield,
  faded blue) and the two birds, ahead of the colours. The
  beta build ships the default's `.Devel` twin with GNOME's hazard stripe
  (the old ribboned beta icon is gone). The new default is asserted once:
  the first start on this release resets the stored choice to it on every
  install (`app_icon::ICON_GENERATION`, recorded in `state.toml` so a
  choice made afterwards stands). Ids from the 1.22 gallery still resolve
  for imported settings: envelope → yellow envelope, cream → beige, the
  blue birds → the new birds. `tools/gen-app-icons.py` renders `<id>.Devel.svg`
  sources to `alt/<id>.Devel.png` and takes the bird envelope, plain and
  `.Devel`, as the hicolor icons of the two builds (the beta now has a
  scalable SVG too).
- **An account whose Sent folder was set to the Inbox vanished from All
  Inboxes** (#136, @EmmanuelP): the role took the Inbox's kind with it, so
  the account had no inbox to list, notify for or filter. A role never
  takes the Inbox now (the assignment is ignored), and the account
  editor's Special Folders combos no longer offer it.
- **Forward in the main window had no To field** (#139, @7system7): the
  inline reply pane hides its address rows to stay compact, and a forward
  got the same treatment although it arrives unaddressed. A pane whose To
  is empty keeps its rows.
- **Leaving a quote in the editor** (#137, @EmmanuelP): Enter twice inside
  a quoted block now steps out below it, the way a list ends, so a reply
  can be written under an excerpt.
- **Getting a deleted message back** (#138, @thecalamityjoe87): Trash and
  Junk rows offer "Move to Inbox" in their right-click menu, the
  multi-selection menu and the reader's overflow menu, alongside the
  existing Undo toast and dragging the row onto a folder.
- **Export log** (for #132 and any report that needs one): Settings →
  System has "Export log", and the status bar's console carries an export
  button while it is open. The file starts with the build, the desktop,
  GTK and libadwaita versions, then everything the console recorded since
  the app started (the console's buffer grows from 2,000 to 20,000 lines
  so a session fits), with email addresses shortened to their domain.
- **French** (PR #134, @frenchy82): the composer's picture-resizing menu
  and the last loose strings; 713 of 717 messages translated.
- Under the hood: a `keywords` column on the message index (added in
  place; rows fill in as folders re-sync), a `local_tags` table for the
  Vireo-only tags, `tags.toml` beside `filters.toml` (both in the settings
  bundle), a `.tag-<keyword>` colour stylesheet the chips and sidebar
  share, and a `tag-symbolic` icon.

## 1.22.0 — 2026-09-06

A translatable interface with a French translation, pictures from the
file manager and picture resizing in the composer, HTML signatures,
`mid:` links, deleting on servers without MOVE, a redrawn icon set, and
Ctrl+C in the reader. Everything previewed in the 1.22.0 betas.

- **Translations through gettext.** Every user-facing string goes
  through the helpers in `src/i18n.rs` (`i18n()`, `ni18n()` for plurals,
  `i18n_f()`/`ni18n_f()` with named `{placeholders}`, `i18n_noop()` for
  tables translated where shown); the text domain is bound at startup to
  the first directory holding a catalogue (`VIREO_LOCALEDIR`, the source
  tree's `po/.build`, the install prefix, the system prefixes). The app
  follows the desktop's language. `po/vireo.pot` is regenerated by
  `tools/update-pot.sh` (`xtr` plus `xgettext` for the launcher and
  metainfo); the Flatpak, the RPM and `install.sh` compile `po/*.po` and
  merge the translated launcher and metainfo fields (`po/LINGUAS`).
- **French translation** (`po/fr.po`, contributed by @frenchy82, #122 and
  PR #131): the interface, the launcher entry and the app description,
  with a second round of corrections landed from PR #131. 705 of 716
  strings; the eleven left are the composer's new picture-resizing menu.
- **Labels that stayed English** (#122, @frenchy82): tables marked with
  `i18n_noop` must be translated where shown, and several consumers passed
  them straight through: the sidebar's folder context menus, the editor
  toolbar's tooltips, the shortcuts help and the provider hint. Also
  translated now: the message list's conversation entries, the
  preview-lines dropdown, the tray's Open Vireo, the filter dialog's
  title, and every dialog button that was a bare literal.
- **Files from a file manager reach the message** (#126, PR #127 by
  @typedev). WebKitGTK hands the editor document a `text/uri-list` it
  then refuses to serve, so a dropped or pasted file arrived as a link or
  a bare path. The widget takes such files itself: a `GtkDropTarget`
  declaring only `GdkFileList`, and a synchronous clipboard-formats check
  before a paste is handed over. Images go inline through the document's
  downscale-and-insert; anything else, a picture over 32 MB, or a type
  outside a fixed list the engine decodes becomes an attachment. A
  picture keeps its filename on the `<img>` as `alt`, which names the
  `cid:` part at send (reduced to a bare filename first, since `alt` is
  reachable through a quoted reply and lands in a header).
- **Pictures can be resized** (PR #127): corner handles on click; Small,
  Medium, Large and Original Size in the context menu as fractions of the
  writing width; the width goes to the inline style and the `width`
  attribute. **Recompress to This Size on Send** arms a picture (red
  frame and dashed outline) to be recut once, as the message is sent;
  drafts never touch the pixels and keep the arming. The frame and
  handles carry `data-vireo-ui` and the body is read through
  `__vireoBodyHtml()`, which drops them.
- **Signatures from an HTML file, or edited as HTML** (#120, requested
  by @7system7). The account editor's Signature group gains "Import
  File…" and "Edit HTML…". Both go through
  `rich_editor::signature_from_source`: plain text is escaped like a
  typed signature; HTML is sanitized with ammonia keeping tables, inline
  `style` and images and dropping scripts, style sheets and handlers; an
  image referenced by a local path is embedded as a `data:` URI (up to
  8 MB) so the send path lifts it into a `cid:` part.
- **Moves work on a server without the MOVE extension** (#128, reported
  by @EmmanuelP on a Zimbra account). Every move, deleting included, went
  through `UID MOVE`; without MOVE the server answers "command not
  permitted with UID". `worker::uid_move` asks `CAPABILITY` and, without
  MOVE, does `UID COPY`, flags the originals `\Deleted` and expunges
  (`UID EXPUNGE` with UIDPLUS, plain `EXPUNGE` otherwise).
- **No stray frame under an empty sender list** (#129, @EmmanuelP): the
  allowed-senders and blacklist lists are hidden until they have a row.
- **`mid:` links open the message with that Message-ID** (#130,
  requested by @7system7 for the Vicinae extension). Vireo registers for
  the `mid` URI scheme (RFC 2392). The id is normalized as the cache
  stores it (percent-decoded, brackets optional, lowercase, an optional
  `/content-id` after the domain dropped, slashes inside the id kept,
  GLib's `mid:///` form accepted). The local index is asked first through
  a new index on `message_id`; on a miss every IMAP account runs `UID
  SEARCH HEADER Message-ID` folder by folder (POP3 and Graph answer from
  the index only), and a miss is reported once in the notification bar.
  A running instance takes the link over D-Bus.
- **Ctrl+C in the reader.** The message list takes GTK focus back after a
  click over a message body, so Ctrl+C landed on the window and copied
  nothing (the context menu's Copy worked). The window hands Ctrl+C to
  the reader whenever the keyboard is not in a text field, the composer
  or the reader's own view; the page copies from whichever document holds
  the selection, hands the text to the host if the engine refuses, and
  shows a "Copied" pill.
- **Conversations** may pull in up to 100 messages from other folders
  (was 50); what is in the open folder was never capped.
- **Icons.** Sources live in `data/icons/src` (SVG, or a 1024² PNG master
  where librsvg cannot render the artwork) with `tools/gen-app-icons.py`
  regenerating every gallery PNG, the hicolor icons and `docs/logo.png`.
  The default icon is also installed as a scalable SVG (install.sh,
  Flatpak, RPM). The envelope is redrawn as "Envelope, yellow" with
  cream, blue and white variants; the gallery runs Default, the four
  envelopes, the birds, the colours, the patterns, Classic.
- **Tests.** The tray's tests build again (#124, reported with a PR by
  @typedev, #125); tests for the filename path, the hostile-`alt`
  rejection, the signature sanitizer and the `mid:` parser.

## 1.21.1 — 2026-09-05

Refreshed icon artwork.

- **Icons.** Every app icon regenerated from the new files: the shipped
  default, the beta channel's ribboned icon, and the sixteen gallery
  alternatives. A second bird variant carrying an @ joins the gallery as
  "Bird, @" (`data/icons/alt/bird-blue-at-symbol.png`).

## 1.21.0 — 2026-09-05

Choose the app icon, a new default icon, and the redrawn wordmark.

- **App icon gallery.** Settings → System & Appearance gains an "App
  icon" row: a sideways-scrolling strip of eighteen icons — the yellow
  default, fifteen colour and pattern variants, the bird, and the
  classic envelope — with the current choice ringed and the edges fading
  where more lie beyond. The welcome wizard's "Make it yours" page
  carries the same strip. The set is embedded in the binary
  (`data/icons/alt`, 512px). A choice is applied by writing the art
  under its own name (`<app id>-<choice>`) into
  `~/.local/share/icons/hicolor` at 512 and 256, and pointing a per-user
  copy of the launcher in `~/.local/share/applications` at that file by
  absolute path — the mechanism menu editors use, and the only one GNOME
  Shell honours at once: it caches app icons by name for the session and
  only re-scans icon directories on its own schedule. The copy carries
  `TryExec` so it hides itself once the app is uninstalled; Default
  removes it. A launcher the user's own install owns (install.sh, a
  source tree) has its `Icon=` line edited in place. The Flatpak
  manifests add `--filesystem=xdg-data/icons/hicolor:create` and
  `--filesystem=xdg-data/applications:create`.
- **New default icon.** The shipped icon is the yellow squircle; the
  round envelope stays available as "Classic". Existing installs keep
  the envelope: the first start that finds no choice records "legacy"
  when settings already exist on disk, and only a fresh install gets the
  new default (the wizard lets it pick). The beta channel ships the
  ribboned yellow icon as its own Default and never offers it as a
  colour; "Classic" is hidden there, since it would hide the ribbon.
- **Tray.** The tray's "Vireo icon" option draws the chosen app icon.
- **Restart offer.** Changing the icon shows a heads-up with Later and
  Restart Now. The app grid follows at once; GNOME Shell keeps a running
  app's windows bound to the app object it created for the old launcher,
  so the dock's running entry and Vireo's own windows switch on restart.
  Restart Now keeps the window up, under a modal with a spinner, until
  nine seconds have passed since the launcher was written — the shell
  rate-limits its watch on the launcher directory and reloads five
  seconds later, and a relaunch inside that window binds to the old
  object — then hands off. Outside Flatpak the app spawns itself as a
  helper (`--restart-helper`) that waits for the D-Bus name to free and
  execs a fresh instance. Inside Flatpak a spawned child dies with the
  sandbox, so the helper is the exported D-Bus service
  `co.hyprlab.Vireo.Restart` (`data/*.Restart.service`), activated by
  the bus as a new sandbox instance; the app quits only once the bus
  confirms the helper owns its name, else a toast says to reopen by hand.
- **Wizard.** Finishing the wizard is recorded in `state.toml`, so an
  install still without an account is not greeted again on the next
  start (a restart right after the wizard looped back into it). The
  restart helper drops the `VIREO_WELCOME` and `VIREO_SHOWCASE*` review
  switches. The window's yellow is now #fec200.
- **Wordmark and artwork.** The redrawn wordmark (viewBox 1329×483) in
  the wizard and About window; the README logo and every icon refreshed
  from the new files.

## 1.20.2 — 2026-09-04

Filter rules can be edited, and their rows get more room.

- **Edit Filter.** Each rule row in Settings → Accounts → Filters is now
  activatable, marked with a pencil beside its trash button as the alias
  rows are. Activating it opens the filter dialog as "Edit Filter" with
  every field prefilled — account, where, match, text, destination
  folder, and the two switches — and Save replaces the rule in place,
  keeping its position. Adding is unchanged.
- **Roomier rule rows.** The rows gain padding around their two-line
  title and the stacked switches, which sat against the row edges; the
  pencil and the switch labels take the full foreground colour, like
  the trash button and the title beside them.
- **Demo.** The demo's Accounts panel now gets folder choices for its
  stand-in accounts, so its filter dialog has destinations. Dev:
  `VIREO_SHOWCASE_EDIT_FILTER=<index>` opens that rule's editor for a
  capture, and Settings captures target the newest window so a dialog
  over Settings is what gets shot.

## 1.20.1 — 2026-09-04

Filter-rule folders reachable from All Inboxes, per rule.

- **Filtered Folders under All Inboxes.** Each filter rule gains a "Show
  under All Inboxes" switch, off by default, beside "Count unread mail"
  in Settings → Accounts → Filters and in the Add Filter dialog; the two
  switches stack in a two-column grid so rule titles keep their width.
  Folders of rules that opt in are listed in a collapsible "Filtered
  Folders" section inside All Inboxes, under the per-account inbox rows.
  The heading leads with its caret like the accounts' "Folders" heading
  and, folded up, wears the section's unread total as a chip that hides
  while the section is open, as the All Inboxes chip does. Rows come from
  the same builder as the folders under an account's "Folders" heading
  (leaf expander indent included), with a new filter-folder glyph tinted
  in the account's colour in place of the folder icon. Selecting a row
  opens the folder, right-click offers Mark as Read and Refresh, and
  unread chips update in place. The section folds with All Inboxes; in
  the icon-only rail it is a glyph toggle over tinted glyphs. A selected
  filtered folder that leaves the section (its rule opted out, or the
  section switched off) keeps its highlight on the account section's own
  row. The rule flag is `show_in_unified` in filters.toml, defaulting to
  off so existing rule files load unchanged.
- **Settings → Sidebar: "Filtered folders under All Inboxes".** A global
  switch, on by default, that hides the section whatever the rules say;
  greyed out while All Inboxes itself is off. Stored as
  `unified_filtered` in privacy.toml.
- **Dev: showcase hooks.** `VIREO_SHOWCASE_SETTINGS=accounts|prefs`
  captures the Settings window instead of the main one,
  `VIREO_SHOWCASE_SCROLL=<0..1>` makes it tall and scrolls its panels that
  far down first, and `VIREO_SHOWCASE_FOLD_FILTERED` folds the Filtered
  Folders section, for checking those states in stills.

## 1.20.0 — 2026-09-04

The 1.20 feature release, previewed through nine betas (1.20.0-beta.1
to beta.9). Spell checking and inline images were proposed in
discussions #114 and #113 (@typedev); the attachment fixes are
@typedev's PRs #110, #112 and #118 for #109, #111 and #117 (#109
confirmed by @mfreeman72); the tray icon and the unread-count work
answer #116 (@mfreeman72, with @p-mitana's off-by-default advice and
@yioannides' icon offer), refined through @mfreeman72's beta testing on
Linux Mint.

- **Spell checking in the composer (#114).** WebKit's checker runs in
  the message body; the subject line asks the same enchant engine
  directly, since GTK entries have none of their own. Both check the
  word being typed: the subject on every keystroke (exempting the word
  under the cursor until a 400ms pause), the body's caret word via a
  600ms round trip drawn with the CSS Custom Highlight API. Settings
  gains a Spelling group: an on-by-default switch, a language dropdown
  offering exactly the installed dictionaries (named in their own
  language), and an "Added words" list managing the personal dictionary
  that Learn Spelling feeds. The Flatpak bundles eleven languages beyond
  English; English variants are trimmed to the five anyone looks for.
- **Inline images in the composer (#113).** Pasting or dropping a
  picture puts it in the text at the caret, downscaled to 1600px and
  obeying the composer's writing width; sending lifts each into an
  inline cid: part inside multipart/related, out of the recipient's
  attachment list. A click selects an image whole (delete/cut/copy work
  on it); right-click offers "Send as Attachment Instead". WebKit's
  native image paste arrives as a blob: URL, invisible to clipboardData
  and dead on the wire, so every blob: image is adopted into a scaled
  data: URI the moment it appears.
- **A tray icon for the desktops that have a tray (#116).** Vireo can
  publish a StatusNotifierItem, which is what AppIndicator means today:
  Cinnamon, KDE, MATE, XFCE, and GNOME with the AppIndicator extension
  draw it. The item is the Vireo icon, or the reader's unread envelope
  in white or black for panels that don't recolour symbolic icons, with
  a red dot on its top-right corner while there is unread mail, a
  tooltip with the count, and a menu: the newest five unread messages
  as card rows (the sender's picture or initials; sender, account when
  there are several, and date; subject; preview line), each opening in
  the reader, then "View all N unread…" (All Inboxes, or the first
  counted folder with unread mail), Open Vireo, Accounts, Settings,
  Quit. A click on the icon brings the window back. Off by default: a
  switch, an icon choice and a mail-list switch under Keep running in
  the background. On a desktop with no tray nothing is drawn and
  Background Apps is untouched; the item keeps waiting, so enabling a
  tray extension later picks it up without a restart. On Cinnamon the
  icon is drawn at five-eighths of the pixmap, since its applet draws
  the pixmap at the colour icon size beside 16px symbolics. Actions on
  a message stay in the reader: a DBusMenu is a vertical list of
  icon-and-text rows and cannot carry buttons. New dependency: `ksni`.
  The Flatpak manifest gains `--talk-name=org.kde.StatusNotifierWatcher`.
- **Filtered folders count toward unread, per rule (#116).** Each
  filter rule carries a "Count unread mail" switch (`count_unread`, on
  by default, in the rule's row and the Add Filter dialog; existing
  rules load with it on). The unread total behind the All Inboxes chip,
  the tray icon's dot and menu, and the Background Apps status is the
  inbox plus the folders of counting rules; Trash and Junk destinations
  never count. The tray menu lists unread mail from those folders too;
  their lists are primed from the disk cache at startup and fetched
  quietly when a rule starts counting a folder. Server-side sorting
  Vireo does not know about is not counted.
- **A folder's list follows its unread count in the background
  (#116).** The worker's IDLE sits on the folder last opened, so with
  another folder in view the inbox only ever got count updates from its
  watcher and the sweep; its message list refreshed when the inbox was
  next opened. The tray menu's cards and the new-mail notification both
  read that list, so the menu said "No unread mail" under a live count
  and mail arriving while a filtered folder was open raised no
  notification. A changed count on a counted folder now asks the
  worker for a quiet resync (`MailRequest::SyncFolder`): the same fetch
  as opening the folder, without the status text and without adopting
  the folder for IDLE or the watch list.
- **Cached mail opens at once, whatever the worker is syncing.** Each
  account's worker takes requests strictly in order, so a click on a
  message whose body was cached long ago sat behind a folder sync, a
  backfill chunk or an attachment prefetch: at startup the reader
  showed its spinner over mail already on disk. A cache lane now sits
  in front of each worker: a thread of its own that answers what the
  disk cache can (a body, a batch of bodies, an attachment list, a
  conversation lookup) and passes only network work on, in order.
- **Reply follows Reply-To.** Summaries carry the Reply-To list from
  every ingestion path (ENVELOPE, iCloud raw-header fallback, POP3,
  Graph); Reply and Reply All answer it instead of From, and Reply All
  keeps the To address out of Cc. Cached mail heals as folders re-sync.
- **Wide mail scrolls.** A message wider than the pane made its
  sandboxed frame horizontally scrollable, and WebKit's wheel-latching
  swallowed vertical scrolling over it. Frames now widen to their
  content inside a panning wrapper, so the wheel always reaches the
  page and wide mail pans sideways in place.
- **Split reply reworked.** The panel holds the height it is given (a
  big paste can no longer push it down), dragged by an iOS-style grab
  pill floating at its bottom edge, and slides in and out on one
  animated divider (the revealer's own transition never ran: it starts
  unmapped, and adw skips animations on unmapped widgets). While a
  reply is open the reader's header bar slides out, since it showed a
  second set of window decorations mid-window; on close it slides back
  in step with the panel, its icons fading in, and the teardown no
  longer re-clamps the divider for a frame. The editor fades in when
  its document has loaded; New Message defers its reveal one frame so
  its slide plays, and closing it slides up before removal. The
  dragged height is remembered.
- **Attachment drawer reworked.** The same grab pill replaces the
  chevron: click toggles collapsed/expanded (animated, both ways), drag
  resizes live, from collapsed too. GtkPaned's own capture-phase drag
  and pan gestures, which hit-tested an enlarged handle area and left
  dead click zones near the seam, are removed; the seam is one
  continuous handle (grab zone, hairline, edge strip) that lights on
  hover, with a cursor matching how it works. Collapsing no longer
  flashes, and a resized drawer reopens at its dragged height.
- **Paste is plain text by default.** Ctrl+V strips formatting; the
  editor's context menu always offers "Paste with Formatting" and
  "Paste as Plain Text"; a Settings switch ("Paste as plain text", on
  by default) flips the default.
- **Attachment fixes (#109, #111, #117; PRs #110, #112, #118).** Small
  attachments sent from web Gmail are no longer dropped by the
  inline-image heuristic; a labelled Gmail message's attachments are
  fetched once, not once per label; filenames split across two RFC
  2047 encoded-words are rejoined, keeping their extension. The
  attachment cache is rebuilt once on upgrade (schema v13) so mail
  already synced by affected builds heals too.
- **Account Settings… from the sidebar opens that account's editor.**
  Right-clicking an account header or one of its folders and choosing
  Account Settings… opened Settings on the Accounts list; it now opens
  the editor for that account, stepping back from another account's
  editor first if one is up.
- **The attachments gallery's table keeps its columns.** The Size
  header's label had hexpand set, which propagates to its button, so
  the header row split spare width between Name and Size while the
  rows gave it all to Name; every header between them sat left of its
  column. A dotless filename (a generated attachment-1) had the whole
  name for an extension, widening its Type cell and sliding that row's
  Sender left. Only the Name header expands, every fixed-width cell is
  clipped to its column, and an extension has to look like one (short,
  alphanumeric, after a dot) or the cell says File.
- **Add Sender to Contacts** joins the message list's right-click menu.
- **Discord** joins the About window's project links, and the README
  gains the Vireo Manifesto.

## 1.19.2 — 2026-09-02

- **Emails with their own dark mode render on the right ground.** A
  message that ships `@media (prefers-color-scheme: dark)` rules (a
  Google Calendar invite, say) had those rules evaluated by WebKit
  against the desktop's light/dark preference, which the `color-scheme`
  the reader injects into each sandboxed message frame does not change.
  So with the desktop in dark mode but a message shown light — a light
  message theme, or the app's and desktop's schemes disagreeing — the
  email painted its light-grey dark-mode text onto the reader's white
  card, rendering as near-invisible grey on white; the mirror case put
  an email's light rules on the reader's dark card. Each
  `prefers-color-scheme` media query is now pinned to the ground the
  reader actually chose, so an email's own light and dark rules follow
  the card, not the desktop.

## 1.19.1 — 2026-09-01

Memory-use fixes for long-running sessions (#106, reported by
@mfreeman72): the process tree could grow past 2 GB over a day of use
and never shrink.

- **WebKit on a document-viewer diet.** Every WebView (reader, pop-out
  windows, print preview, compose editors) now shares one web context
  configured with the DocumentViewer cache model and a 512 MB
  memory-pressure limit. The default browser cache model kept an
  in-memory resource cache and back/forward page cache that only ever
  hoarded dead documents — each render loads a fresh unique URI, so
  nothing cached was ever revisited — and the web process grew by
  hundreds of MB per reading session. It now trims itself back under
  pressure instead of waiting for system-wide memory pressure.
- **Byte-bounded in-RAM caches.** The rendered-body cache (fed 50
  bodies per folder per sync by the background prefetch) and the
  opened-attachment cache were unbounded HashMaps; they are now
  oldest-first evicting caches capped at 64 MiB and 128 MiB
  (`src/ram_cache.rs`). Everything evicted re-reads from the SQLite
  cache in a blink.
- **Sender logos downscaled at decode.** Domain icons (up to 1024²
  apple-touch-icons, a few MB of decoded pixels each) are now
  downscaled to the same 160 px edge avatars already use, with the
  same decompression-bomb guard.
- **Attachments gallery releases its data.** Leaving the gallery now
  drops the eagerly loaded item bytes (up to 300 × 6 MiB per account,
  previously held in two copies until quit); it reloads from the cache
  on the next visit exactly as it already did.

## 1.19.0 — 2026-09-01

The 1.19 feature release, previewed through three betas (1.19.0-beta.1
to beta.3). Features requested in #38 (@isorropisths), #47 and its beta
feedback (@mfreeman72), #50 (@doodoobug-dot), #86 (@yioannides), #97
(@Toxblh), #100–#103 (@p-mitana); fixes for #99 and #105 (@frenchy82).

- **First-run welcome wizard.** A brand-new install is greeted by a
  five-step guided setup — account (one-click GNOME Online Accounts
  imports plus a manual IMAP form with provider presets and a live
  connection test), privacy choices, and popular defaults — with the
  wordmark riding the carousel's spring from hero to header. The main
  window appears when the wizard finishes or is dismissed. Beta builds
  carry a Welcome Wizard burger-menu entry for reviewing it safely;
  stable builds do not.
- **Console mode.** Settings → System & Appearance gains a status-bar
  console: a live verbose log (dedicated vireo=debug tracing layer)
  in a dracula-styled, CRT-grained, selectable view — via a status-bar
  button, the burger menu, or Ctrl+Shift+C; resizable with a 160px
  floor. WebKit's JS console pipes into the same log.
- **Mail filters (#47).** Accounts tab → Filters: file inbox arrivals
  into folders by From address/name, Subject, or To/Cc (contains / is
  exactly / starts with / ends with), per account, first match wins,
  applied on sight so mail that arrived while Vireo was closed is
  filed on the next sync. Filed mail still raises the new-mail
  notification: when the newest arrival was filed, the notification
  opens the destination folder, with Mark as Read/Archive omitted;
  filter moves are remembered per sync so a sync racing the
  server-side move can't re-request it.
- **Settings backup (#50).** Export every configuration file as one
  TOML bundle (passwords stay in the keyring, never exported); import
  replaces the config in place and offers a self-restart.
- **Notification actions (#38).** Single-message new-mail
  notifications carry Mark as Read and Archive buttons that act
  without raising the window.
- **Split replies (#86).** Reply/Reply All/Forward slide a compact
  composer (editor only; pop out for the full fields) down from the
  reader's top, with the conversation visible and interactive below,
  scrolled to the card being answered with the selection outline.
  Cancelling a split reply clears the reply-target outline, and the
  compose body editor wears the fields' card shadow everywhere.
- **Search reworked (#102, #103).** The list's search bar hides
  behind a header button (or Ctrl+F, or /); the reader gains
  find-in-message with rounded pill highlights (current match solid,
  the rest translucent), a live "N of M" counter and arrows, hidden
  text excluded and matches walked in visual order.
- **Quick filters (#97).** Unread-only and starred-only toggles beside
  the sort menu, composable, session-scoped.
- **Read marking rebuilt (#100, #101).** Conversation members mark
  read as they come into view (the old scrolled-through path never
  fired), with a Settings → Reading policy: when displayed, after two
  seconds, or manually. Threads open on the first unread, falling
  back to the newest message.
- **Conversation starring.** A thread row's star (palette, context
  menu, or reader toolbar) stars or unstars the whole conversation —
  any member starred reads as a starred thread — while individual
  messages keep their own stars; the reader no longer collapses to a
  single message when starring an open conversation.
- **Threads surface their newest message** in the list (sender,
  avatar, preview), and a conversation row's context menu can mark
  the whole thread read or unread.
- **Reorganized Settings.** Filters, Allowed Senders and the
  Blacklist live on the Accounts tab; the composer always shows its
  Subject; the About window is rebuilt around the wordmark with
  flowing Release Notes/Changelog text.
- **Single messages render as cards by default on new installs.**
  Existing installs keep their saved choice.
- **Fixes**: cold-start composers from Nautilus's "Send by email"
  keep their From field (#105); avatarless rows align top-left with
  equal padding (#99); emoji avatars centre with their own optical
  parameters; the sidebar's Accounts panel shows the demo accounts in
  demo mode.

## 1.18.4 — 2026-08-30

Composer attachment fixes with Isaac (@thecalamityjoe87, PR #96).

- **Attachment pills hug their content.** The composer's attachment
  chips sat in FlowBox cells that stretch by default, so a pill's
  background ran the full cell width past its remove button and the
  empty remainder highlighted on hover. Chip and cell now shrink to
  the content, and only the remove button takes focus.
- **Files handed to the app open a composer.** A file manager's
  "Open With Vireo" (or `vireo <file>` on the command line) opens a
  fresh composer with the files attached, relayed to the running
  instance over D-Bus like mailto; arguments that name no real file
  are ignored.

## 1.18.3 — 2026-08-30

Fix release for #90 and #91 (both reported by @frenchy82) plus two
sender-seal corrections under GNOME text scaling.

- **A folder click can no longer be swallowed by IDLE (#91).** Ending
  an IMAP IDLE awaited the DONE handshake with no bound, so a server
  that never answers (or a connection a middlebox silently killed)
  wedged the worker with the interrupting request already dequeued:
  clicking a folder did nothing until a restart. DONE now gets 5
  seconds, SELECT/EXAMINE and IDLE-init 10, in the main loop and both
  watcher kinds; a timeout drops the dead connection and the pending
  request reconnects and completes.
- **Push is a per-account choice (#91).** Each account's editor gains
  Syncing → "Instant new mail (IMAP push)": Follow Settings, On, or
  Off. Off also suppresses that account's inbox and per-folder
  watchers, so one server that mishandles IDLE no longer costs the
  others their instant delivery. Existing configs are untouched
  (absent key = follow the global switch).
- **Nautilus attachments (#90).** "Send by email" in GNOME Files
  passes files as attach= parameters on a mailto: URI; the composer
  now attaches them (absolute paths or file:// URIs, several allowed,
  only existing regular files) as normal removable chips. The
  mailto:/// form no longer leaves "///" in To:.
- **The sender seal under text scaling.** The verdict popover is
  anchored by the measured widget/page ratio, so it centres on the
  seal at any GNOME text scaling factor; the seal itself is now
  em-sized and baseline-anchored, so it sits level with the sender's
  name instead of sinking when the type shrinks.

## 1.18.2 — 2026-08-30

Sender authentication in the message header, a chevron-placement
preference, and thread rows that surface the newest message. Sidebar
work with Isaac (@thecalamityjoe87, PRs #89 and #95); the header seal
was requested by @taprobane99 (#88).

- **Sender seal in the header (#88).** The DKIM/SPF/DMARC verdict
  renders as GNOME's verified-checkmark seal beside the sender's
  name: blue for authenticated, amber for suspicious, red for
  failing. Clicking it opens a popover, anchored on the seal, listing
  each check's result. The icon is the icon-development-kit seal as
  bundled by Bazaar.
- **Chevron placement preference.** Settings → Chevron placement
  offers Left or Right (the previous layout; default for new
  installs). The Left layout comes from Isaac's PRs #89 and #95:
  disclosure chevrons are overlaid on the row's left edge and reserve
  no layout space, so icons, labels and unread chips share one column
  down the sidebar. Double-clicking All Inboxes toggles its
  per-account list.
- **Sidebar fixes (PR #95).** Sidebar symbolic icons are pinned to
  exact 16px boxes, removing a subpixel drift against the avatar
  column. Account avatars are now 30px (sub-list pills 21px) to make
  room for the leading chevron. Expanded rows get a small left inset.
- **Thread rows show the newest message.** A collapsed thread row now
  displays the newest member's sender, avatar and preview alongside
  the newest-member date it already used. Row identity (selection,
  reply, expansion) still belongs to the thread head.
- **Thread-wide read toggle.** A conversation row's context menu
  offers Mark All as Read / as Unread for every member, via the bulk
  pipeline, replacing the singular toggle on that row. Expanded
  replies keep their per-message toggle.
- **"Sender circles" renamed to "Sender avatars"** everywhere. With
  avatars off, the unread dot aligns with the sender name and the
  Actions Palette shifts left to match.
- Beta versions use semver prereleases (X.Y.Z-beta.N) natively in
  Cargo.toml; VERSION is the crate version verbatim on both channels.

## 1.18.1 — 2026-08-30

Fast-follow polish release: everything the 1.18.0 feedback surfaced,
plus two long-requested integrations (thanks @thecalamityjoe87,
@yioannides, @frenchy82, @p-mitana, @taprobane99, @tbaumann).

- **Vireo registers as an email client (#87).** The desktop entry
  declares `x-scheme-handler/mailto`, so GNOME's Default Applications
  lists Vireo and mailto: links open a prefilled composer
  (to/cc/bcc/subject/body, RFC 6068 decoding — plus-addressing safe).
  Second launches now hand off over D-Bus and exit instantly (relm4's
  run loop never exits for a remote instance; registration also can't
  happen early, since relm4 builds the UI in its own startup handler).
- **Manual special-folder mapping (#82).** Each account's editor gains
  a Special Folders section: Sent, Drafts, Trash, Junk and Archive,
  each Automatic or pinned to a real folder. Overrides demote the
  auto-detected holder, ride every role-routed action, persist in
  accounts.toml, and fall back to detection if the folder disappears.
- **The list stays put (#84, from Isaac's PR #85).** Deleting a
  message or closing a compose while scrolled elsewhere no longer
  snaps the list back to the selection: `preserving_scroll` pins the
  adjustment through row removals and the focus-restore, and a removed
  focused row hands focus to its neighbour without scrolling.
- **Deletion follows your direction of travel.** Moving down the list,
  delete selects the message below; after moving up, the one above
  (Apple Mail's behaviour). The bulk path no longer clears the
  selection before removal, so the reader advances properly; rows drop
  GTK's focus ring (the selection pill is the indicator).
- **Undo, made trustworthy.** Ctrl+Z selects and reveals the restored
  message, spins the refresh indicator while the server works, and
  survives iCloud: a HEADER search that misses falls back to scanning
  the newest UIDs' Message-ID headers, and summaries lost to iCloud's
  BODY[1]-after-append quirk repair themselves via a deep BODY[TEXT]
  retry (which also heals long-blank previews).
- **Address menus behave.** The reader's address right-click menu
  dismisses on any click (a scrim under the menu — the sandboxed body
  frames can't dispatch events), gains Add to Contacts, and matches
  the app's context-menu styling. The toolbar's Add-sender button
  retires in its favour.
- **The message list, re-balanced (yioannides' #81 pass).** The
  Actions Palette floats over the pill instead of reserving a phantom
  line, so text centres and rows tighten; it slides out of the ⋯ onto
  one shared card (one open at a time), the ⋯ centres under the
  sender circle, thread member cards share the top-level geometry,
  and the thread rail ends at the last member's node dot. Palettes
  and cards mirror the reader toolbar's order, Add to Contacts and
  View Source joining before the close. Read/unread icons show the
  action again, everywhere.
- **Reader toolbar folds when measured, not assumed.** The overflow
  threshold is measured from the real headerbar (and re-derived when
  gtk-decoration-layout changes), so three-button window layouts no
  longer push the close button off the pane.
- **All Inboxes, quieter.** The total-unread chip hides while the
  per-account list is expanded and sits beside the label when folded;
  two new switches control All Inboxes and its chip. Sender logos
  persist on disk with a weekly staleness check. Settings dropdowns
  never truncate (custom non-ellipsizing combo factories). Composer
  recipient rows grow to 42px. Toggling preview lines back on
  refreshes immediately.
- **Peek sidebar, steadied.** The narrow-window overlay no longer
  shifts the panes beneath it (the ghost strip rejects snapshots of
  the expanded panel), and its header matches the expanded sidebar's.
- New installs default to collapsed in-list conversations and
  toggle-gated card actions (existing settings untouched); the README
  points Nix users at @tbaumann's community-maintained flake.

## 1.18.0 — 2026-08-29

The beta-tested 1.18 feature release (previewed as 1.18.0b, hardened by
the community's feedback in discussion #81 — thanks @p-mitana,
@thecalamityjoe87, @frenchy82, @yioannides).

- **Contacts move into the app.** The sidebar's Contacts row opens a
  full view in the content area: a searchable, sortable list
  (first/last name or email, live count, resizable pane, accent
  selection) beside a full contact card — photo (expandable to the
  lightbox; iCloud photos render now), labelled emails (compose or
  copy), phones, postal addresses, websites, birthday, notes, and which
  address book the entry lives in. Contacts can be edited, created and
  deleted right here — writes go through EDS D-Bus so GNOME Contacts
  and CardDAV stay in sync, and edits patch the stored vCard so
  unedited properties survive. Composing from a contact slides the
  composer down over the card; GNOME Contacts stays one click (or
  right-click) away. Address books removed or contacts-disabled in GOA
  disappear (liveness comes from the EDS source registry).
- **One Settings window.** Accounts and Settings share a window behind
  an AdwViewSwitcher; a preference picks the opening view; every option
  regrouped into focused sections; a GOA account's editor hides the
  GNOME-owned connection fields entirely.
- **Bulk actions stop blocking.** Rows leave the list instantly, server
  work runs invisibly in the workers, and nothing waits. The refresh
  button spins while background work runs; the status bar narrates it
  and gains two new routes in (long-press Refresh, Ctrl+Shift+S). Bulk
  removals backfill the rendered window; deletes keep the header count
  honest.
- **All Inboxes is instant at launch** — folders, unread counts and
  inbox slices paint straight from the disk cache before any worker
  starts; each account's catch-up sync lands behind. Empty folders show
  a proper "No Messages" page, and Graph/POP3 folders finally report
  their index complete (no more stuck "Loading more…").
- **Threads slide open and shut** in the message list — per-row
  revealers with surgical row insert/remove and a rotating caret
  (thanks @thecalamityjoe87, PR #79). Conversations land on their first
  unread, support thread-wide delete (optional confirmation), Ctrl+A,
  threaded popouts, and an optional newest-message-first reading order
  (#70). "Single messages as cards" (#57) optionally renders a lone
  message exactly like a one-message conversation.
- **Composer**: a Reply-To field behind the To row's "More" (#58),
  written as a proper wire header for SMTP and Graph alike; forwards
  keep their formatting — bodies pass through an HTML sanitizer
  (ammonia) that strips scripts, handlers, styles and dangerous URLs
  while tables, links, headings and images survive (#52); the editor no
  longer flashes dark on open.
- **Reader**: an "Always show recipients" preference keeps the To/Cc
  line open under each sender (single-recipient chip dropped as
  redundant) (#40); header polish (pinned palette corner, address
  links, honest previews, full-strength icons); Space previews the
  highlighted attachment (#37).
- **Sidebar**: Contacts and Attachments pin to the bottom edge in one
  gapless footer section (from @thecalamityjoe87's PR #80, issue #78);
  the All Inboxes chevron aligns with the account chevrons and gets a
  32px hit target; account headers honour the configured label; the
  menu gains section breaks; the gallery header gets the sidebar
  toggle.
- **Fixes from beta feedback**: encoded-word sender names with illegal
  interior spaces decode ("…DPD ?="); the message count updates on
  delete; GNOME notifications clear when mail is read in the app (#41);
  bold pane titles; the contact editor's title sits between Cancel and
  Save; matching AdwStatusPage placeholders; the conversation count
  chip hides its caret when expansion is off and centres its number.
- **Beta infrastructure** (#83): the beta's shared-data grant now
  creates the stable directory on the host (`:create`), so a beta-first
  install establishes the persistent home a later stable install picks
  up — in either order — with a mounted-check fallback so accounts can
  never land on the sandbox tmpfs again.
- **Under the hood**: per-folder IMAP IDLE watchers keep subfolder
  unread chips near-instant on a one-hour activity lease; the sidebar
  peek self-heals; demo mode gains a sample address book; the README
  documents @bennypowers' community Gentoo overlay (#53) and the
  --user flatpak install flag (thanks @yioannides, PR #75).

## 1.17.1 — 2026-08-28

- **Microsoft 365 via GNOME Online Accounts works (issue #36).** GOA's
  `ms_graph` provider serves no IMAP (its token is Graph-scoped), so the
  old import produced an empty-host account that died on connect. A new
  `graph` protocol speaks Microsoft Graph end to end with the GOA token:
  folders (well-known roles mapped), summaries, raw-MIME bodies through
  the same parsing pipeline as IMAP, flags, moves, undo, folder
  management, drafts, and sendMail (which files the Sent copy itself).
  Threading rides a synthetic conversation token stripped before any
  wire header; broken pre-#36 imports heal to Graph at config load; the
  inbox polls on the auto-fetch cadence (default 2 min) since Graph has
  no push channel.
- **The embedded Microsoft OAuth client is removed.** Google and
  Microsoft sign-in both route through GNOME Online Accounts (the
  provider entries guide there); user-supplied clients via env or
  oauth.toml remain the only native escape hatch.
- **GOA accounts, first-class in the Accounts window.** Toggling one off
  un-imports it back to the GNOME Online Accounts list (GNOME keeps the
  account); the editor gains the standard Remove button (Vireo-only
  removal); the greyed-out server section is gone from GOA editors; and
  saving no longer validates GNOME-owned connection fields — which had
  blocked every label/signature edit on Graph and Gmail accounts.
- **Sidebar rework.** Contacts moves from the reader toolbar to a
  sidebar row below Attachments (with a Preferences toggle); Refresh
  moves beside a new "+ New Message" pill aligned to the row highlights;
  the status-bar button is retired in favour of error auto-reveal plus a
  "Reveal Status Bar" menu entry.
- **The message list header slims down.** The folder-title row is gone;
  the visible count and the sort menu live in the pane's header bar,
  across from the sidebar toggle.
- The demo inbox (VIREO_DEMO) opens on a six-message conversation for
  screenshots.

## 1.17.0 — 2026-08-28

- **Inline compose.** The reader pane is wrapped in an overlay at init; New
  message slides a full-height composer down over it (300ms SlideDown),
  covering the toolbar — the compose header takes over the window
  decorations while inline. A pop-out button moves the draft to the old
  separate window; "Compose in a window" preference restores the previous
  behaviour outright. The compose body loses its frame, takes the
  conversation cards' page ground, and gets a 20px interior document inset.
  The sidebar footer's collapse button is gone; compose is an accent
  "New message" row in the sidebar and the sidebar toggle sits leftmost in
  the message pane header.
- **Unlimited undo (Ctrl+Z).** Every destructive move records an
  `UndoEntry` (account, destination, origin folder, Message-IDs): delete,
  spam, bulk move, and drag-and-drop. Undo re-finds the messages by
  `HEADER Message-ID` search — UIDs change on IMAP MOVE — moves them back,
  drops stale cache rows, and reloads the restored folder with a toast.
  Ctrl+Z is guarded so it never fires while typing in an entry or the
  composer. **Ctrl+W** maps to `window.close` (background sync continues,
  matching the existing close-to-background behaviour); both are listed in
  the shortcuts window. (Issue #64.)
- **Per-alias SMTP (issue #34).** `AliasConfig` grows optional SMTP
  host/port/username with the password under a dedicated keyring key; the
  alias editor gets the fields plus a Test button, and the transport layer
  picks the alias's server by envelope sender — including Outbox retries.
- **Conversation layout for everything.** Single messages render through
  the conversation document as one full-bleed surface: no card padding,
  radius, or borders, header on the same ground as the subject, and a
  painted-background heuristic so plain-text/unstyled mail shows one
  continuous chrome-coloured pane. Threads keep inset cards; expanded
  thread rows share the list's right edge and widen the pane floor.
- **Scroll-to-unread that lands.** Opening a thread with unread mail
  scrolls to the *last* unread card using real rendered frame heights, a
  follow mode that chases the target through image/quote settling until
  user input, and a synchronous position report before card interactions
  so click re-renders restore to the right anchor. Read-marking is
  click-driven (scrolling past no longer marks read); dot updates patch
  the DOM via JS instead of re-rendering, killing the height blip.
- **Card action palettes.** Ten actions per card (reply/reply-all/forward,
  move, spam, delete, flag, read/unread, print, view source) behind a ⋯
  toggle with three modes — always shown, hover-to-reveal (space reserved,
  300ms fade), or click-to-expand — set in Preferences and sharing the
  palette auto-collapse timeout; the message list palette can also open on
  hover. Mark as Read/Unread added to the reader toolbar and card headers.
- **Message list restyle.** Selection is a full-accent pill with white
  text in both schemes (no focus dimming); unread accent pills are gone —
  the 10px dot alone marks unread, in white on selected rows; thread count
  + caret merge into a grey chip that inverts to white-on-accent when
  selected; thread heads date by their newest member; separators removed;
  minimum list width down to 348px.
- **Attachment drawer.** Divider invisible (drawer tint, no
  border/shadow), resizing locked until the drawer is expanded, height
  persisted (debounced) across messages and restarts, 6px bottom padding,
  and Save All… is a standing button at the header's right edge.
- **Remote-content banner** follows the theme (shield #ffca28 dark /
  #ff7800 light), 48px tall with standard grey pill buttons, single-line
  text while there's room, reworded to "Remote content (images, trackers)
  is blocked to protect your privacy."
- **Stability & chrome.** Concurrent poppler PDF thumbnail renders crashed
  (lcms2 heap corruption) — rendering is serialised behind a process-wide
  mutex. Startup highlights All Inboxes; Preferences/Accounts/About open
  100px shorter and remember their heights; message inset normalised to
  20px (cache schema bumped to re-render); View Source left the toolbar
  for the context menu and card palette.

## 1.16.2 — 2026-08-27

- **A cancelled attachment chooser stays cancelled (issue #65).** With no
  default handler registered, the OpenURI backend shows its app chooser even
  on the quiet (ask=false) attempt; cancelling answered response 1, which
  the quiet-attempt arm treated as "failed, retry with the chooser" — the
  dialog popped straight back up. Response 1 is now honoured on either
  attempt; the genuine-failure retry (response 2, the Fedora 44
  broken-direct-launch case) is untouched. Verified via a signed local
  test bundle.
- **Message list highlights are inset pills.** Hover, unread, thread-unread,
  and selection (bright and focus-dimmed) all paint on the inner
  .message-row with the thread cards' rounded inset treatment; padding was
  trimmed by exactly the new margins so content geometry is unchanged.
- **Separators float too**: the row hairlines take the same 6px side inset
  as the pills instead of running wall to wall.

## 1.16.1 — 2026-08-27

- **Rename folders.** "Rename Folder…" in a custom folder's context menu:
  a dialog pre-filled with the current name renames the leaf in place via
  the same optimistic machinery as drag-and-drop moves (shared
  `apply_folder_rename`; display name recomputed from the new leaf,
  sub-folders ride the server RENAME, collisions refused).
- **Single-clicking a parent folder toggles its sub-tree** — wired through
  `row-activated`, which fires on every click including the already-selected
  row; the caret still works and consumes its own clicks. Leaves select as
  before.
- **Unread chips survive folder operations.** A refresh's per-folder STATUS
  can fail silently (Gmail answers zeros right after a RENAME) and
  SetFolders adopted them wholesale, wiping every chip. Counts now merge by
  path and a zero never overwrites a known count; genuine zeros re-assert
  through per-folder sync events. (The intended 1.16.0-era fix had silently
  failed to apply — its patch anchor missed; now verified in place.)
- **New folders appear instantly.** Creation pushes the folder into the
  local list and runs the shared `normalize_folders` step (worker sort,
  index ids, unread/selection re-key) instead of waiting out the server
  round-trip and re-list.

## 1.16.0 — 2026-08-27

### Folder tree (issue #51)

- **Custom folders render as a collapsible hierarchy.** Parents get a caret
  that spins open/closed (CSS `-gtk-icon-transform` transition); descendants
  hide by row visibility, so selection indices, context menus, and drop
  targets never shift. Collapsed nodes persist per account+path in
  `sidebar.toml`. Nested rows carry a full-path tooltip ("Work › 2025 ›
  Archive"). Expanding/collapsing slides rows via per-row revealers.
- **Folders move by drag-and-drop.** One IMAP RENAME moves the subtree
  (RFC 3501 §6.3.5); drop on a folder to nest, on the "Folders" header for
  top level. Guarded: same account only, never into own subtree, never under
  special folders, name collisions refused with a notification. The move is
  **optimistic** — the local list is reshaped exactly as the worker will
  report it (same sort, same index-assigned ids; unread map, selection, and
  collapsed nodes re-keyed) so the sidebar updates instantly and the
  confirming refresh is a recognised no-op.
- **The sidebar can no longer jump or flash on rebuilds.** Four mechanisms,
  each real: scroll offset pinned during the layout pass; a freeze-frame
  snapshot shown over the widget swap; rebuild-created revealers start at
  duration 0 so content reaches full height in one pass; and the viewport's
  scroll-to-focus is off (a destroyed focused row made GTK yank the view).

### Server robustness

- **An empty LIST is never trusted** (INBOX always exists): a wedged iCloud
  session's empty response used to wipe an account's folder list — cached,
  so it survived restarts. Both list paths and the app now keep what they
  have.
- **Interior NUL bytes are scrubbed from message text** at every ingestion
  point (envelope builders, preview extractor, cache loaders, body
  delivery). One wild message with a 0x00 aborted glib mid-`set_label`,
  killing the message list and then the app.
- **`folder_namespace` means INBOX-rooted only**: it previously took the
  first nested folder's parent as "the namespace", sending new folders and
  top-level moves under a random folder on servers like iCloud. Delimiter
  inference likewise stopped trusting the first dot it saw.

### Dark mode (issues #35, #62)

- **Automatic contrast for mail.** Message documents pass through a colour
  adaptation engine at render time (never the disk cache): every declared
  colour — hex/rgb()/named, inline styles, `<style>` blocks with `@media`,
  legacy `font`/`bgcolor`/`text` attributes — is flipped in HSL when its
  lightness is wrong for a dark ground. Dark text lightens, light
  backgrounds become surfaces, dark-designed mail passes untouched,
  url()/data: payloads are never touched, and CSS comments with semicolons
  can't split declarations (the Buy Me a Coffee trap).
- **Reader grounds follow the live theme** (`view_bg_color`, page shaded a
  step deeper) instead of hard-coded pairs; grounds join the render
  fingerprint. Trust-badge colours use libadwaita's
  success/warning/error named colours.
- **App theme preference**: Follow system / Light / Dark for the chrome
  itself (AdwStyleManager), separate from the message-content theme.

### Sidebar

- **Hover-expand peek** (preference): hovering the icon rail floats the full
  sidebar over the panes; it folds 1s after the pointer leaves. Click-open
  uses the same overlay. Fixed the scrim-dismiss watcher killing every peek
  mid-open; open/close animate with a deferred show and staged restore; a
  ghost rail snapshot (cached on pointer-enter) keeps the panes still and
  the strip painted; at wide widths the arrow pins the sidebar open
  (persisted). The hamburger and the footer toggle hold their rail
  positions while floating.
- The expand/collapse toggle is a standard-size icon button
  (sidebar-show-symbolic): right-aligned expanded, centred on the rail.

### Message list & reader

- **Thread members are inset pill cards** on a dotted rail with node dots
  (ringed to mask the rail). Selection dims via `:focus-within` instead of
  vanishing when the reader takes focus; clicking the reader's empty space
  no longer unselects the list (falls back to the viewed message).
- **Context menus share one GNOME-styled builder** (PR #63 by Isaac) with
  per-entry icons matching the toolbar, a restored "N selected" caption,
  and the same treatment in the drawer, gallery, and sidebar.
- **The reader header collapses into an overflow menu** below 560px
  (AdwBreakpointBin) so the close button can't be pushed off; reader floor
  drops 480→400px. List floor is a constant 374px (a member card's palette).
- **The attachments drawer replaces the toolbar attachments menu**, with
  Save All in its header; the quiet blocked-content banner is the only
  style — compact, with small pill buttons — and its brightness preference
  is gone.

## 1.15.7 — 2026-08-26

- **Panning a zoomed lightbox document is smooth.** The drag gesture lived on
  the picture, whose coordinate space moves with every pan — each scroll
  displaced its own measurement and the view jittered. It now lives on the
  scroller, whose space stays put.
- **The toolbar attachment menu's Open works.** It still ran a fossilised
  third copy of the open logic — private-/tmp staging plus a bare AppInfo
  launch, exactly what the sandbox work fixed elsewhere. Both its paths now
  delegate to `open_bytes`, and the fossil is deleted so a third copy can't
  drift again.

## 1.15.6 — 2026-08-26

### The Flatpak really opens attachments now

Three sandboxed-open fixes, found by testing against a real installed
Flatpak (`flatpak-builder --run` turned out to have no session bus at
all — nothing portal-shaped can be tested there):

- **Staging moved to `$XDG_RUNTIME_DIR/app/$FLATPAK_ID`.** The document
  portal validates an exported fd by re-opening its path in the HOST
  namespace; a file in the sandbox's private /tmp fails that silently,
  killing every OpenFile before any UI.
- **The portal protocol is spoken directly** (GIO D-Bus): GTK's
  FileLauncher mis-finishes its own async task in this runtime — its
  callback never fires, so successes and failures alike vanished. We now
  subscribe to the request's Response first (own handle_token, no race),
  pass the fd, and read the verdict: quiet attempt, then one `ask: true`
  chooser retry (cancel respected), dialog only on real failure.
- **Options marshal as `a{sv}`** via `Variant::tuple_from_iter` — a Rust
  tuple's ToVariant boxed the dict as "(shv)" and the portal rejected
  every call.

Verified live: chooser → Papers on a machine whose direct portal
launches are broken.

### The lightbox

- **Fills the Vireo window** instead of opening a second window with its
  own titlebar — same overlay look as the gallery's, driven by the app
  (`DrawerOutput::ShowLightbox`), with Escape/arrow keys handled at the
  window level (capture phase, gated on the lightbox being open).
- **Click to zoom 3x, anchored at the click** — the clicked content
  centres in the viewport (a tick callback waits for the resize to lay
  out before positioning). Click or Escape returns to fitted; Escape
  from fitted closes; **dragging pans** the zoomed document (a shared
  movement threshold keeps a pan from also zooming).

## 1.15.5 — 2026-08-26

### Opening attachments: a chooser fallback, and the truth on failure

- **When the portal's direct launch fails, Vireo retries with the app
  chooser** (`OpenFile` with `ask: true`, one blocking zbus call from a worker
  thread). The chooser is the portal backend's own dialog and launches the
  picked app through different machinery than the failing default-handler
  path — verified working on a machine whose direct launches all fail —
  and "always open with" persists in the permission store, so it's one
  confirmation ever, not one per open.
- **The failure dialog earns its keep**: it shows the portal's own error text
  (reportable verbatim) and the two steps that actually help — Download →
  open from Files, and updating `xdg-desktop-portal` + re-login. No Flatseal
  advice: portal access is not a permission, so no toggle exists for this.
  Also fixed: a codegen step had baked a run of 14 literal spaces into the
  dialog copy, which rendered as a janky gap.
- **Double-clicking a lightbox preview opens the document externally** — in
  the gallery's lightbox and the drawer's alike.

## 1.15.4 — 2026-08-26

### The Flatpak opens attachments again

- **Root cause:** the sandboxed build stages an opened attachment into the
  app's *private* `/tmp`, and then handed the desktop portal a `file://` URI
  *string* — a path that, host-side, does not exist. The launched viewer
  pointed at nothing, on every machine; the click read as dead. (The fix took
  a detour: one test machine's portal is also broken for host callers, which
  masked the real mechanism until a second machine reproduced it.)
- **Fix:** the sandboxed branch now launches through `gtk::FileLauncher`,
  which passes the staged file as a **file descriptor** via the document
  portal — the portal exports it at a host-readable path and hands that to
  the handler. Native builds keep GIO-first launching.
- When a portal genuinely cannot launch anything, both chains now end in a
  dialog saying so — and that Download still works — instead of silence.

## 1.15.3 — 2026-08-26

### Send-as aliases (#34)

- An account can declare extra From identities — a "Send-as aliases" field in
  the account editor (`Ann <ann@work.org>, ann@shop.org`). The composer's
  From menu offers every identity; an alias changes only the From header on
  the wire (and the Message-ID's domain, so replies thread back) — SMTP
  server, credentials and the Sent copy stay the account's. Replying to mail
  addressed to an alias answers from that alias automatically. Aliases
  persist in accounts.toml; two new tests pin the wire format.

### Attachments

- **The drawer activates on double-click only.** Its single-click lightbox
  stole the first click of every double-click (the modal opened, the second
  click landed in it), which made "open externally" unreachable and read as
  the Open path being broken. Single clicks now do nothing; double-click
  previews images/PDFs in the lightbox (whose Open button launches the
  default app) and opens other types externally at once. The toolbar
  attachment menu matches: double-click a row to open, and its Preview
  button drives the lightbox directly — which also fixes a latent index
  mismatch when the drawer's list view was sorted.

### Fit and finish

- The conversation chevron pill's border-radius drops from 9999px to a
  concrete 10px: GTK paints an oversized radius on a 1px-bordered pill with
  a faint dot at the centre of each rounded end.

## 1.15.2 — 2026-08-26

A community-feedback release: most of this answers p-mitana's issue
series (#22, #25, #27, #28 — #23 was already fixed in 1.13.4) and the
inline-forward half of #52.

### The reader (#22)

- **Conversation cards lead with an initials avatar**, tinted per sender
  address (pure escaped markup — no image bytes cross into the sandboxed
  document), so who wrote each card and which are your own Sent replies reads
  at a glance.
- **Card headers stick** to the top while their message scrolls, over an
  opaque ground; hovering anywhere on a card tints its header.
- **Reading width caps at 1000px**, centred, for cards and single messages.
- **View Source** shows angle brackets (new `code-symbolic`) instead of the
  ghost; the **sender-authentication badge** is a checkmark seal (new
  `verified-checkmark-symbolic`) instead of the lightbulb.

### The composer (#25, #52)

- **The inline reply/forward pane shows its address fields.** From (with more
  than one account) and To in every host — an inline forward was literally
  unaddressable before. Subject shows for new messages and drafts, and waits
  behind the To row's "More" button for replies/forwards, with Cc and Bcc
  (Cc surfaces on its own when a reply-all carries it). Focus lands in To
  when it's empty.

### The message list (#27, #28)

- **Sent-folder rows name their recipients** — "To: <names>", with the circle
  showing (and face-looking-up) the first recipient instead of the sender.
- **The pane width survives a restart**: divider drags persist (debounced,
  one write per drag; clamped 350–4000px) and the window opens with it. The
  fixed opening width is gone; `state.toml` gains `list_pane_width`.

### Attachments and chrome

- **The drawer previews in-app**: single click shows images *and PDFs* in its
  lightbox (PDF first pages render on workers into the shared full-size
  cache); other types ignore single clicks, and double click opens anything
  externally — grid cells and list rows alike.
- **Opening externally works outside Flatpak** even where the XDG portal
  accepts an OpenURI and silently launches nothing: native builds lead with
  GIO and fall back to the portal; the Flatpak keeps portal-first.
- **"Go to Message" moves the sidebar highlight** to the message's folder
  (same for notification opens), so Attachments can be clicked to return.
- The status bar leads with the bell (matching its toolbar button), the
  thread chevron is an accent-outlined pill sized to its count chip, and an
  expanded conversation widens the list floor by the indent so child rows
  never clip.

## 1.15.1 — 2026-08-26

### Attachments

- **Attachments download the moment a message or conversation opens** — disk
  cache first, then the server. The reader's "load attachments" button (a
  download icon that turned into the paperclip) is gone: the toolbar shows a
  spinner while fetching and the paperclip when they land. Applies to single
  messages, whole threads, popped-out windows and attachments discovered late
  in a body (inline PDFs, #9); `AttachmentsPending` remains handled as a
  safety net that fetches instead of asking.
- **The gallery lightbox renders PDFs in-app**: a full-size first-page render
  (1600px, off the main thread behind a spinner page, cached per content
  hash — failures too, so a broken PDF isn't re-rendered on every arrow
  press). Stepping through mixed images and PDFs stays in the lightbox.
- **Table view: headers line up with their columns** — the header buttons'
  own padding was offsetting every label — and rows gain the grid's quick
  actions as a trailing column (Download, Open, Go to Message), with a
  matching header spacer.

## 1.15.0 — 2026-08-26

### Attachments

- **Opening an attachment works again** (adapted from PR #44 by Isaac,
  @thecalamityjoe87). The staging code passed `0o200000` as O_NOFOLLOW, but on
  Linux that value is O_DIRECTORY — creating a regular file with it fails, so
  no attachment could be staged, and the symlink refusal the flag was meant to
  provide was silently absent. The constant is now the real O_NOFOLLOW
  (`0o400000`), with a comment naming the old bug. Opening also goes through
  the XDG portal (`gtk::UriLauncher`, properly parented) instead of
  `AppInfo::launch_default_for_uri`, which under Flatpak — or for a type with
  no registered default app — silently does nothing; the portal shows GNOME's
  app chooser instead, and the old call remains as a fallback when the portal
  itself is unreachable.
- **PDF attachments show their first page as the thumbnail** in the gallery
  and the in-message drawer (adapted from PR #49 / issue #48, also Isaac):
  rendered via poppler-glib at 360px on a white ground, falling back to the
  type icon when a PDF won't parse. The Flatpak manifest gains a poppler
  module (config after Evince's, JPEG2000 off); native builds need
  poppler-glib-devel / libpoppler-glib-dev.
- **All thumbnails decode off the GTK thread, behind per-cell spinners.**
  Rendering PDF pages (and decoding images) while cells were being built froze
  the window — long enough for GNOME's Force Quit dialog on a real mailbox.
  Cells now show a spinner immediately, workers produce the texture, and
  finished renders are cached by content hash so rebuilds, searches and
  revisits this session never decode the same attachment twice. The gallery's
  "Loading attachments…" page also actually shows now (its flag was being
  reset by the clear that followed it).
- **The attachment drawer covers whole conversations.** Opening a thread never
  loaded attachments at all — the request lived only in the single-message
  path, so the drawer stayed empty until a member was clicked and re-clicked.
  A conversation now asks the disk cache for every member's attachments as it
  opens and shows the deduplicated union, re-merging as members' attachments
  or late-arriving related messages land. Selecting one message out of the
  thread still shows just that message's attachments.

### The attachments gallery

- **A control footer**: grid ↔ table view toggle, a type filter (images,
  PDFs, documents, archives, audio & video, other), the sort dropdown (moved
  down from the toolbar, which keeps just the search), a thumbnail-size
  slider (140–380px, one debounced rebuild per drag), and a shown-of-total
  count. View choice, thumbnail size and sort order persist across sessions.
- **A table view**: name, sender, type, date and size under clickable column
  headers — click to sort, click again to flip, with the dropdown following.
  Rows keep the grid's behaviours (click to preview, double-click to open,
  right-click for the menu) and reuse already-rendered mini thumbnails
  without ever spawning renders of their own.

### The reader

- **A "To:" line above the Cc line** for single messages (adapted from PR #43,
  Isaac) — at a glance, who a Sent/replied message went to, or which of
  several addresses an auto-forward landed on. Conversation cards already
  carry this in their recipients chip (1.14.2), so nothing changes there.

### Project

- **GitHub release pages carry only their own release's notes** (issue #46,
  suggested by @yioannides). `tools/release-notes.sh` extracts one version's
  section (RELEASE_NOTES.md, falling back to CHANGELOG.md) with a footer
  linking the full history; all 72 existing releases were rewritten through
  it.

## 1.14.4 — 2026-08-26

### Sender avatars

Adapted from PR #8 by Anton Palgunov (@Toxblh), unified with the sender-logo
pipeline that had grown on main in the meantime.

- **GNOME Contacts photos as avatars.** A background thread indexes photo
  locations (not bytes) from Evolution Data Server's local and CardDAV
  address-book caches, with a stat-fingerprint stability check against
  half-written SQLite files. Sender circles resolve personal-first: contact
  photo → Gravatar → domain icon → coloured initials, each tier consulted
  only while its switch is on — so switching a tier off hides its cached
  images immediately (this also fixed cached sender logos surviving the
  "Show sender logos" switch being turned off).
- **vCard PHOTO parsing** handles Nextcloud `data:` URIs, standard folded
  `ENCODING=b`, grouped (`item1.PHOTO`) properties, and EDS-materialized
  `file://` photos. Remote PHOTO URLs are never fetched.
- **Confinement and decode hardening.** `file://` photos are canonicalized
  and confined to EDS's own data/cache directories (`confine_to_roots`, with
  tests for `..` traversal, symlink escape, lookalike sibling directories,
  unresolvable roots and host-bearing URIs). Only known raster formats reach
  the decoder — never SVG — and images are size-capped, pixel-capped and
  downscaled to 160px during decode, off the GTK thread.
- **Gravatar improvements.** Requests are coalesced per sender with a
  concurrency cap, timeouts and a 30-second retry backoff; only a definitive
  404 is cached as a miss. No hash leaves the machine before the local
  contact index has had a chance to answer, and the hash sent is now SHA-256
  rather than dictionary-reversible MD5 (the `md5` dependency is gone).
- **Fresh without flicker.** An EDS/CardDAV sync bumps the index generation
  and refreshes visible circles without moving the list's scroll position;
  generation-stamped caching discards stale results rather than masking a
  newly synchronized photo. The reader correlates avatar results by sender
  address instead of mailbox-scoped IMAP uid.

## 1.14.3 — 2026-08-26

### GNOME Online Accounts

Adapted from PR #7 by Anton Palgunov (@Toxblh).

- **Custom server ports are honored.** GOA stores a non-standard port inside
  the host string itself (`mail.example.com:1143`, `[2001:db8::1]:1993`);
  discovery now splits host and port apart — IPv6 brackets included — instead
  of discarding the port and assuming 993/143 and 465/587.
- **Pausing instead of losing.** Switching an account's Mail service off in
  GNOME Settings pauses the account in Vireo: workers stop, it leaves the
  sidebar, and every local setting (label, colour, emoji, signature, sidebar
  state) survives. Switching Mail back on restores it, including whether it
  was enabled in Vireo before the pause. New `AccountConfig` fields
  `goa_mail_disabled` and `goa_enabled_before_mail_disabled`; the accounts
  window locks the enable toggle and says why while GNOME Settings owns it.
- **GOA changes are handled off the main thread, debounced.** One Settings
  edit emits a burst of D-Bus signals; the watcher now coalesces them for
  300 ms and takes a single `GetManagedObjects` snapshot on its own thread,
  delivered inside the `GoaChanged` message — the GTK main thread no longer
  performs blocking D-Bus I/O. The watcher also subscribes to
  `PropertiesChanged` on account objects, so property edits (the Mail toggle
  among them) are seen at all, not just removals.

### Connections

- **The connection test authenticates SMTP the way sending does.** OAuth
  accounts (Gmail, Microsoft) are tested with XOAUTH2 and a fresh token
  instead of PLAIN/LOGIN with a password they don't have — so their test no
  longer reports a false failure. The server address is passed as a
  `(host, port)` pair, so a bare IPv6 SMTP host no longer mis-parses.
- **IMAP connection attempts time out after 30 seconds.** TCP connect, the
  TLS handshake and authentication together now run under one deadline, so a
  server that accepts the socket and stalls surfaces an error naming the host
  instead of hanging the worker forever.

## 1.14.2 — 2026-08-26

### The window

- **Tiles to half a screen.** With a populated mailbox the window's minimum
  width was 1070px — wider than half of a 1920px display — so GNOME refused
  Super+←/→ and edge-drag tiling and offered only the top-edge maximize. The
  message list and sidebar scrollers no longer impose their content's width on
  the window's minimum: names ellipsize and rows clip gracefully instead of
  vetoing the tile.
- **The sidebar gives way when the window narrows.** Below 1120px — a
  half-screen tile on a 1920px display — the sidebar drops to its icon rail
  automatically, which is what leaves the message list its full Actions Palette
  width in the tile. The user's own collapse preference is restored the moment
  there is room again, and the automatic switch never overwrites it.
- **Expanding while narrow floats.** From the rail in a tiled window, the
  sidebar's expand button opens it as an overlay above the panes rather than
  pushing them aside. Picking a folder closes it, as does clicking the dimmed
  content or pressing Escape.

### The sidebar

- **Every folder shows its unread count**, not only the Inbox. The counts were
  already fetched per folder (IMAP `STATUS (UNSEEN)`); now each folder row
  carries the badge, updating in place — in the icon rail it rides the icon's
  corner.
- **Sub-folders in the server's structure.** Custom folders sort by their full
  hierarchical path, case-insensitively, and nested folders are indented under
  their parents — rather than appearing in whatever order the server's LIST
  returned them. Depth follows listed ancestors, so a Dovecot-style `INBOX.`
  namespace prefix doesn't produce a phantom level.

### The message list

- **The toolbar's Delete deletes the whole selection.** With several messages
  selected, the trash button (and the `d` shortcut) removes them all through
  the same path as the selection bar — including the "delete permanently"
  confirmation when the selection is already in Trash. Its tooltip says how
  many it is about to take.

### Conversations

- **Each card names everyone the message went to.** An "N recipients" chip in
  the card's header expands into the full To/Cc list — selectable for copying —
  and collapses again so headers stay one line tall. Recipient headers are
  attacker-controlled text and land escaped in the trusted wrapper document,
  under regression tests.

### Attachments

- **The drawer grew a list view.** A header toggle switches the thumbnail grid
  to an alphabetical list — type icon, filename, size, Download/Open — with an
  A→Z / Z→A switch beside it. Both choices persist. Hovering anywhere on a
  thumbnail now shows the full filename.

### Status bar

- **The notification dropdown is now called the status bar** — in its tooltip
  and its panel — which is what it is.

## 1.14.1 — 2026-08-25

### Conversations

- **Mail that was already in the mailbox threads.** 1.14.0 stamped a
  `threading_since` instant the first time it ran and grouped only messages at
  or after it. An account added after that — or the same account re-added on
  another machine — therefore had an inbox where nothing threaded at all, however
  complete its `References` headers were, because `compute_thread_keys` filtered
  on the timestamp *before* the union-find ran and those messages never reached
  it. The stamp, the `thread_old_mail` preference that gated it, and the
  `ts >= ?` predicate in `messages_by_thread_ids` are gone: a message threads
  because its headers say what it answers, whenever it was sent. Covered by a
  test built from the headers iCloud actually delivers.
- **The References repair runs for every folder**, rather than only when the
  retired setting was switched on. A message indexed by an older build carries
  only its In-Reply-To, and threading reads References — so this is what makes
  old mail threadable in the first place. Unchanged otherwise: replies only,
  chunked at 500, resumable by watermark, once per folder.
- **Conversations join across folders further back.** The reply-header pool grew
  from 4,000 messages to 20,000. It bounds memory and rebuild cost, never
  correctness — a conversation whose members are all on screen never consults it
  — and what one conversation costs to *open* is still capped at 50 members, the
  bound the date was only ever a proxy for.

## 1.14.0 — 2026-08-25

### Conversations

- **Threading is back, and no longer exhausts memory.** 1.13.3 could consume
  every byte on the machine when a message was opened. The cause was one wrong
  index: `messages_by_thread_ids` binds ids, then padded ids, then the account,
  but read the `References` comparisons from slot `n+2` instead of `n+1`, so
  every one shifted and the last ran against the *account id* — which SQLite
  coerced to text, matching every message whose References merely contained that
  digit. On a real cache one click returned 6,278 "related" messages instead of
  1, each a body to fetch and a re-render of a document holding all the others.
  Two tests cover the query; the first fails on the old indices.
- **A conversation reads oldest first**, with the message that started it as the
  row on screen and its replies descending beneath. Opening the head shows the
  whole thread in that order; opening a reply shows that message alone.
- **Each message is a card**, with its own Reply, Reply all and Forward — the
  toolbar's are disabled while a conversation is shown, because they could not
  say which message they meant. Clicking a card selects that message, Ctrl and
  Shift extend the selection as they do in the list, and the two stay in step in
  both directions. A quoted reply chain is folded behind a ••• that expands and
  collapses, the card growing and shrinking with it.
- **Unread messages are marked** and clear as they are scrolled through, rather
  than the whole thread being marked read on opening it.
- **Threading applies from this release forward by default**, with "Thread older
  messages too" for the whole mailbox. An archive's conversations run years and
  hundreds of messages deep; the two things the date bound was quietly holding
  down — the cross-folder links and the size of one conversation — are bounded
  by count instead, so either setting is safe.
- **A conversation is joined through the folders it spans.** Every reply in an
  Inbox answers something in Sent, so where both sides of an exchange arrived in
  one mailbox it grouped and where they did not it fell into pieces. Reply
  headers from an account's other folders now join what is shown without
  appearing themselves.
- **Replies carry `In-Reply-To` and `References`, and our own mail carries a
  `Message-ID`.** Vireo threaded incoming mail by headers it never wrote: a
  reply began a new conversation for everyone who received it, and with no id of
  our own the SMTP server assigned one on the way out, leaving the copy filed in
  Sent with no identity at all.
- **Gmail's labels no longer show a message three times** ([#45](https://github.com/hyprlab/vireo/pull/45)).
  One message lives in INBOX, All Mail and Important at once; the reader keyed
  on folder and UID, so a six-message thread rendered as eighteen. Bodies,
  sender checks and attachments were keyed the same way, so data cached under
  one label was invisible to the others. Both now match on Message-ID, with
  sender and timestamp required to agree.
- **A conversation's bodies are fetched in one request** rather than one apiece,
  in batches of ten ([#45](https://github.com/hyprlab/vireo/pull/45)).

### The reader

- **Opening a conversation paints once.** It re-rendered per body that arrived,
  and each render is a full page load — so the reader flashed its way through
  loading. It now holds the spinner until the conversation has settled, bounded
  so an unanswered lookup cannot strand it, and returning to a thread already
  assembled paints from it with no spinner at all.
- **A message frame opens at the height it had last time**, so a reopened
  conversation lays out on its first frame instead of every card jumping once
  measured. Frames are sized to their content rather than only ever grown, so a
  short message no longer sits in a tall card.
- **The spinner and the cover behind it follow the message theme**, not the
  app's: a light message in a dark app used to hand a dark spinner to a white
  page.
- **A body can no longer be applied to the wrong message.** A UID is unique only
  within its folder, and the background prefetch pushes bodies from every folder
  it syncs.

### Elsewhere

- **Dragging several messages moves all of them** ([#23](https://github.com/hyprlab/vireo/issues/23)).
  The payload was built from the dragged row alone, and the drop was discarded
  when that row's account differed from the target folder's — which is why
  dragging from the unified inbox often did nothing at all.
- **"All Inboxes" no longer omits an account** that was still syncing, offline,
  or busy backfilling. It cleared every account's slice on entry and rebuilt
  from whatever came back; it now keeps each account's last known inbox and
  tops it up from the caches.
- **Preferences: the sender fields sit with their lists.** "Always allow sender"
  is the first row of Allowed Senders, and it and the Blacklist row add with a
  + button.
- **The blocked-remote-content banner can be quieter, or silent.** A grey style
  with outlined buttons, and a switch to hide it — which gates the notice only;
  remote content is blocked exactly as before.

## 1.13.5 — 2026-08-24

- **Fixed: replies sent from Vireo were not part of any conversation.** Vireo
  threaded incoming mail by its reply headers but never wrote them on the mail
  it sent: `build_email` set From, To, Cc, Bcc and Subject and nothing else. A
  reply composed in Vireo therefore began a new conversation for every client
  that received it — Vireo included — so replying back and forth between two
  accounts produced a pile of unrelated messages. The composer now carries the
  parent's Message-ID and the thread's id chain from the reply prefill through
  to the outgoing message, and `build_email` writes `In-Reply-To` and
  `References`, re-wrapped in the angle brackets the wire format wants (they are
  stored bare). References carries the whole chain rather than just the parent,
  so a client can place the reply even if it never saw the immediate parent.
  Tests cover both directions: a reply carries both headers, and a message that
  starts a conversation carries neither. Mail already sent without them cannot
  be repaired — there is nothing on the wire to reconstruct from. Forwards
  deliberately stay out of the parent's thread.

## 1.13.4 — 2026-08-24

- **Conversation threading is back, and no longer exhausts memory.** 1.13.3
  grouped messages into conversations and pulled in the rest of a thread from
  other folders. Opening one message could then consume every byte of memory on
  the machine. The cause was a single wrong index: `messages_by_thread_ids`
  binds its parameters ids-then-padded-then-account, but read the `References`
  comparisons from slot `n+2` instead of `n+1`. Every comparison shifted by one,
  and the last ran against the *account id* — which SQLite coerced to text, so
  `instr` matched every message whose References merely contained that digit. On
  a real cache one click returned 6,278 "related" messages instead of 1, each
  becoming a body to fetch and a re-render of a document holding all the others.
  Two tests cover the query now; the first fails on the old index.
- **Threading applies to mail from this release forward.** The cutoff is stamped
  once into `state.toml` on first run. Older mail never groups and is never
  pulled into a conversation: an archive's conversations run years and hundreds
  of messages deep, and every member is a body the reader loads and renders.
  Recent mail threads normally — in a real mailbox the largest conversation in
  90 days is five messages. This also retires 1.13.3's References repair pass
  entirely, along with its watermark table: old mail never threads, so it never
  needs its headers backfilled. A conversation is additionally capped at 50
  members.
- **Conversation re-renders are coalesced.** A conversation renders as one
  document holding every member's body, and each arriving body triggered one.
  Bodies arrive in bursts — the background prefetch alone pushes fifty per
  folder synced — so an N-message conversation meant N loads of an N-body
  document, faster than WebKit could retire them. Arrivals now mark the reader
  dirty and one render runs on a short timer.
- **A body can no longer be applied to the wrong message.** `WorkerEvent::Body`
  now carries the folder it was read from. A UID is unique only within its
  folder, so matching on the number alone let a prefetched body from one folder
  overwrite a different message that happened to share it.
- **Fixed: dragging several messages moved only one** ([#23](https://github.com/hyprlab/vireo/issues/23)).
  The drag payload was built from the dragged row alone, and the drop was
  discarded outright when that row's account differed from the target folder's —
  which is why dragging from the unified inbox often did nothing at all. The
  list now publishes its rows' (account, folder, uid, id) keys, a drag maps the
  selected indices through them and carries every selected message, and the app
  groups them by source folder into one server-side `MoveMessages` per group.
  Messages from another account stay put and say so.
- **Fixed: "All Inboxes" could omit an account entirely.** It cleared every
  account's slice on entry and rebuilt purely from what each worker sent back,
  so an account busy backfilling, reconnecting, or offline was simply missing —
  while its own Inbox, seeded from cache, still listed its mail. It now keeps
  each account's last known inbox, tops it up from the folder caches the way
  opening a single folder does, and replaces a slice only when that account's
  load lands.
- **Preferences: the sender fields sit with their lists.** "Always allow sender"
  was in the Privacy group, nowhere near the list it fed; it is now the first
  row of Allowed Senders. It and the Blacklist row both add with a + button
  rather than a checkmark, so the two lists read and behave alike.
- **A quieter blocked-content banner, and a switch to silence it.** The warning
  can now be drawn in grey with outlined amber buttons instead of a full amber
  bar, and can be hidden altogether. Hiding it gates the notice only — remote
  content is still blocked exactly as before.

## 1.13.2 — 2026-08-23

- **Fixed: messages could not be deleted from Trash.** Every delete route ended
  at `move_to(m, FolderKind::Trash)`, and the move is a no-op when the source
  and the destination are the same folder — so in Trash the request was dropped
  before it reached the worker and nothing happened at all, on IMAP and Gmail
  alike ([#20](https://github.com/hyprlab/vireo/issues/20)). Deleting something
  already in Trash now erases it: `UID STORE +FLAGS (\Deleted)` followed by
  `UID EXPUNGE` (RFC 4315), so only the messages you picked go and anything
  another client flagged in the meantime is left alone; servers without UIDPLUS
  answer `BAD` while the response stream is drained, which is caught and
  retried as a plain `EXPUNGE`. Because there is no undo it always asks first.
  A mixed selection splits — whatever is still outside Trash moves there as
  before, and only the messages already in Trash prompt. The purge is grouped
  by folder into one request each, drops the messages from the local cache so
  they don't reappear on the next load, and reuses the bulk spinner for large
  selections. All three entry points go through it: the reader and popped-out
  windows, the row palette, and multi-select.

## 1.13.1 — 2026-08-23

- **New: an option to always load remote content.** Preferences → Privacy →
  *Always load remote content*, off unless you turn it on. Blocking by default
  stays, as do the two existing ways out — load once, or trust this sender —
  but people who would rather not be asked no longer have to be. It hooks
  `remote_allowed`, the single point every render path already funnels through,
  so the reader, conversations, popped-out windows and printing all follow the
  setting without a second gate to keep in sync; since 1.13.0 that same flag
  decides what is stripped and what the content policy permits, so turning it on
  relaxes both together. Toggling it re-renders whatever is open — a
  conversation as a conversation, not collapsed to its first message.
  Contributed by [Isaac](https://github.com/thecalamityjoe87) in
  [#31](https://github.com/hyprlab/vireo/pull/31).

## 1.13.0 — 2026-08-23 — security

Reported privately by [Alexander Lubovenko](https://github.com/typedev), who
reviewed the whole tree and wrote it up properly. Thank you.

- **Fixed: a sender could run JavaScript in the reader.** The `From:` display
  name was escaped for an *attribute* value — `&` and `"` — but it is rendered
  as element text, where `<` and `>` are structural. The message bodies sit in
  sandboxed frames that cannot run scripts, but the headers are drawn in the
  wrapper document around them, which does run one script of its own and can
  read every frame in the thread. So a display name of `<script>…</script>`,
  delivered as an RFC 2047 encoded-word, executed as soon as a conversation was
  opened: no click, nothing visible, and from there every message in that thread
  could be read and sent anywhere. Header text is now escaped as text.
- **The wrapper document also has a Content-Security-Policy now**, so the script
  that sizes the message frames is the only script that can run in it — it
  carries a per-render nonce, and nothing else in that document does. Escaping is
  the fix; this is what stands behind it if the escaping is ever wrong again.
  Confirmed against the engine rather than assumed: with the escaping bug put
  back deliberately, the injected `<script>` is parsed into the page and WebKit
  still refuses to run it.
- **Fixed: remote content could load while the UI said nothing was blocked.**
  Whether a message referenced remote resources was decided by searching for
  fixed strings like `src="http`, so `src="//host/p.gif"` (a protocol-relative
  URL, which resolves perfectly well), `src = "http://…"` with spaces around the
  `=`, `<video poster>`, SVG `<image href>` and `@import "//…"` all went unseen.
  Worse, that same guess also chose the content policy — so a miss switched off
  the stripping, relaxed the policy *and* hid the banner, all at once, and a
  tracking pixel loaded silently.
- **Blocking now follows your setting, not that guess.** The detector decides
  only whether the "Remote content was blocked" banner appears; what is stripped
  and what the policy permits come from your own choice. A detector miss now
  costs a banner rather than the blocking. The detector itself was rewritten to
  walk the markup rather than search it, so the cases above are caught — and so
  detection and stripping can no longer disagree, which they previously did.
- **Links only open if they are `http`, `https` or `mailto`.** An HTML message
  keeps its own `href` values, so it could name `file://`, `smb://`, or any
  scheme some installed application had registered, and one click handed it over.
- **Dropped `--talk-name=org.freedesktop.Flatpak` from the Flatpak manifest.** It
  permits `flatpak-spawn --host` — arbitrary commands outside the sandbox — which
  made the rest of the sandboxing advisory. It was only a fallback for the "Open
  GNOME Contacts" button, which reaches the host app by D-Bus activation anyway.
- **The mail cache is no longer world-readable.** `cache.db` holds message
  bodies, attachment bytes and the harvested address book, and it was `0644`
  inside a `0755` directory while `accounts.toml` — which by design holds no
  passwords at all — was correctly `0600`. The directory is now `0700` and the
  database and its sidecars `0600`, existing caches included. The fallback that
  put the cache in a shared temp directory when there was no data directory is
  gone; there is no acceptable location in that case.
- **Attachments you open are cleaned up, and are no longer readable by other
  users.** They were written `0644` into a predictable `/tmp/vireo-attachments`
  and left there indefinitely. The directory is now created `0700` and checked to
  be ours, each file is created fresh with `O_EXCL`/`O_NOFOLLOW` at `0600` rather
  than written through whatever sits at a guessable name, and the whole directory
  is cleared at startup. Under Flatpak `/tmp` is per-app, so only the
  accumulation applied there; the RPM and Arch packages had all of it.
- **OAuth now uses PKCE `S256` instead of `plain`.** With `plain` the challenge
  *is* the verifier, so anyone able to read the authorization URL — browser
  history, an extension, another local process — could redeem a stolen code,
  which is the one thing PKCE exists to prevent.
- **A failure to read randomness is now an error instead of a silent constant.**
  If `/dev/urandom` could not be read the buffer stayed all zeroes and the
  function returned the same string every time — as both the anti-CSRF `state`
  and the PKCE verifier, with nothing logged. Sign-in now fails and says so.
- **`accounts.toml`, `privacy.toml` and `sidebar.toml` are created `0600`**
  rather than written with the umask's permissions and tightened a moment later.
- **New: notifications can leave out the sender and subject.** GNOME draws
  notifications on the lock screen, and the only control was on/off.
  **Preferences → Mail → Show sender and subject.** On by default.
- Added a `SECURITY.md` with a documented private reporting channel.

## 1.12.7 — 2026-08-23
- **New: sender logos** (#30, asked for by [@doodoobug-dot](https://github.com/doodoobug-dot)). The sender circle can carry the brand's own icon instead of coloured initials, so mail from Capital One, US Bank, GitHub or Amazon is recognisable at a glance. **Preferences → Privacy → Show sender logos.**
- No third-party service and no bundled logo database: the icon comes from the sender's own domain, best first — `apple-touch-icon.png` (180px, what a site publishes when it cares how it looks as an icon), then `favicon.ico`, each tried bare and at `www.`. The domain is the registrable one, so `usbank@notifications.usbank.com` asks `usbank.com`, with three labels kept for country-code pairs like `bbc.co.uk`.
- **Off by default**, because the request tells that domain your IP address — which is what blocking remote content otherwise avoids. The switch says so rather than burying it.
- A Gravatar still wins where one exists: it belongs to the person, not their employer. Each domain is asked at most once per session and misses are remembered, so a sender with no icon costs one request rather than one per row. `.ico` files decode through GdkPixbuf, since `GdkTexture` reads only PNG and JPEG.
- Responses are checked by content type before being read: some sites answer *every* icon path with their home page under a 200 — `pm.me` sends 347KB of HTML for `/favicon.ico` — and downloading that to discover it isn't an icon is a third of a megabyte wasted per attempt. Senders with no icon anywhere keep their initials.

## 1.12.6 — 2026-08-23
- **Fixed: dates and times ignored the system format** (#32, reported by [@edisso999](https://github.com/edisso999)). Every date went through chrono with a hard-coded pattern, and chrono has no notion of a locale, so a machine set to German still showed `Aug 23, 2026 at 5:40 AM`. Formatting now goes through GLib, which reads `LC_TIME`, and learns three things from the locale itself: its **field order** (by asking it to write 25 December 2026 and seeing which number comes first — day-first, month-first, or year-first as Japanese and Swedish are), its **clock** (by asking it to write one in the afternoon: a result containing "13" means 24-hour), and the **separator** a day-first locale uses, since German writes "23. Aug" where British and French write "23 Aug". German now reads `23. Aug 2026 at 05:40`; American English is unchanged.
- Vireo keeps its own arrangement rather than adopting the locale's written date (`%x`, which is all digits): the complaint was that the order and the clock were American, not that the month should stop being spelled, and a spelled month is quicker to place when scanning a list.
- **New: the format can be set independently of the system**, in **Preferences → Date and Time**. *Date format* offers Follow system, `Aug 23, 2026`, `23 Aug 2026` and `2026 Aug 23`; *Clock* offers Follow system, 12-hour and 24-hour. Both follow the system by default. Changing either rebuilds the list and re-renders the open message, so it takes effect at once — and it reaches everywhere a date appears, including the printed page.

## 1.12.5 — 2026-08-23
- **Fixed: some message previews showed MIME machinery instead of the message.** Previews fetch `BODY.PEEK[1]` — MIME section 1 — on the assumption that it holds the text. When the first part is itself a multipart, as in the `mixed(alternative(text, html), attachment)` layout ProtonMail sends, section 1 *is* the nested container, and the preview read `--b2=_cipkIEq1…`: its boundary. The preview builder now descends into a multipart, prefers `text/plain` over `text/html` as the reader does, and decodes each part by the `Content-Transfer-Encoding` it declares rather than guessing base64 from the bytes. A message that merely opens with `--`, as a signature does, is still read as text.
- **Fixed: previews of marketing mail showed a tracking URL instead of the greeting.** A plain-text alternative generated from HTML renders links as `text ( url )`, so a message whose first element is a linked logo begins with a bare URL — which was the whole preview. Rendered links are now dropped, keeping the words around them, along with any URL-only lines left at the top. Brackets that are not links are untouched, and a message that is only a link still shows it rather than nothing.
- **Fixed: the background backfill erased previews.** It re-fetches summaries without asking for a body slice, and the cache wrote rows with `INSERT OR REPLACE`, so every message a backfill pass touched lost its preview. Writes are now an upsert that will not let an empty preview overwrite a stored one.
- Previews already cached from the two bugs above are cleared when the cache opens; those rows show nothing until their folder syncs again, which beats showing a boundary or a tracking link.

## 1.12.4 — 2026-08-23
- **The message list can be dragged much narrower.** With the sender circles off (1.12.3) the list still refused to go below 340px, and the messages were never the reason. Three things above them were holding the pane open: the bulk-action bar, whose `SlideDown` revealer reserves its child's full **width** even while collapsed, so seven buttons set the pane's minimum whether or not anything was selected; the search scope drop-down, sized to its widest entry ("All folders"); and the folder title and "N selected" label, neither of which could ellipsize. The bar now sits in a scroller with no minimum of its own, the drop-down's button label ellipsizes (the list still spells both choices out), and both labels give way. The pane's floor drops from **340px to 171px**.
- With the circles off the rows themselves now reach **90px**: the Actions Palette line stops reserving its 260px — turning the circles off is a request for a narrow list, and that reservation was the only thing in the way — and the date, the one item on the sender line with no give, ellipsizes as well. Below the palette's own width it is clipped by the row rather than pushing the pane wider, and the row's content is clipped so nothing paints across the divider into the reader. Circles on is unchanged: floor still 350px, palette space still reserved.
- The list still **opens** at 350px rather than at its minimum, which is a fine width to be able to drag down to and a poor one to be handed on startup.
- **Fixed: squeezing the window pushed the reader's toolbar icons off the right-hand edge.** The pane was allowed to be allocated below its own minimum, so its header kept being given less room than its buttons needed. The reader now has a floor of 535px. The window's own minimum becomes 848px as a result — still half of a 1920px display, but wider than before.

## 1.12.3 — 2026-08-22
- **New: Sender circles can be turned off** (#29, reported by [@taprobane99](https://github.com/taprobane99)). The coloured circle of initials beside every message costs horizontal room that a small screen would rather give to the sender and subject. **Preferences → Message List → Sender circles** hides it in the message list, above the open message, and in popped-out message windows — the reader too, since a setting that applied to one and not the other would just look like a bug. On by default; the rows are rebuilt as the switch moves, so it takes effect at once without losing your place in the list.
- The circle is hidden rather than faded, so the row gives up its slot and the width is actually reclaimed. With the circle gone the unread dot leads the row, so it gets an equal gap on each side instead of keeping the wider inset that had been holding the circle clear of the list's edge.
- **Gravatar fetching stops while the circles are hidden.** It is wasted work, and it would send a hash of each sender's address to a third party to fill in a circle that is never drawn.

## 1.12.2 — 2026-08-22
- **Fixed: deleting a message could throw the selection to the top of the folder** (#19). Two things decide what is selected after a delete: the list picks the row that slides into the deleted one's place, and then the folder sync that follows checks whether the reader's message is still there. That second check advanced to whatever now occupies the message's old slot, found by looking it up in the cached copy of the folder — but deleting prunes the cache first, so the lookup failed on exactly that path, and the fallback was `messages.first()`: the top of the folder. The selection went there and the list scrolled with it. There is no sensible message to advance to when the old slot is unknown, so the reader now clears instead.
- **Focus follows the row the list advances to.** Removing the focused row left GTK to choose its own replacement, and moving focus drags the viewport with it. Taking focus deliberately also means the single-key shortcuts carry on from the row that is now selected rather than from wherever focus landed.
- The message selected after a delete is still the one **below** — the direction Thunderbird and Apple Mail take, so deleting a run of mail keeps moving one way.

## 1.12.1 — 2026-08-22
- **Fixed: printed pages and saved PDFs carried scrollbars, and long messages were cut off** (#16). The reader wraps each message in a sandboxed iframe — right on screen, since an email's CSS cannot escape it — but a print engine does not paginate what is inside a frame: it draws the frame as a box at its on-screen size, scrollbars and all, and clips the rest. So a message came out with a grey bar down the right edge, another under the text, and everything past the first screenful missing.
- **Printing now builds a document of its own, with no frames**: the header, then every message inlined into the page, so it flows across as many pages as it needs. Long URLs wrap instead of running off the sheet, and wide content — images, tables, `pre` blocks — is scaled to the page rather than clipped. **Ctrl+P** renders that same document offscreen and prints it, so the print dialog and the preview can no longer disagree.
- A printed **conversation** now names each message: inlining removed the per-message frame headers, so every message in a thread prints its sender and date above it.
- Inlining also gives up the iframe's CSS isolation, so each message's own `html`/`body` rules are redirected to the block that message prints in — otherwise one sender's `body{font-family:monospace}` would restyle the header and the rest of the thread. Bare type selectors (`p`, `a`) can still reach across, which is the remaining price of printing a thread as one page.

## 1.12.0 — 2026-08-22
- **New: printing** (#16). There was no way to print a message at all. The reader is a WebKit view, so it prints what it is already showing — the message as rendered, quoting, inline images and current theme — through the system print dialog, which inside Flatpak is the portal's, so printers configured for the desktop work with no extra permissions. **Ctrl+P**, **Main Menu → Print Message…**, or the printer button in the reader toolbar; **Ctrl+P** also works in a popped-out message window.
- **The printed page carries the message's identity, not just its body.** WebKit prints the document it is showing, and everything naming the mail — sender, recipients, date — lives in the GTK pane above it, which cannot be printed. Those facts now go into the document and are hidden with `@media`, so the screen is unchanged and paper gains a header: subject, From, To, Cc and the full date. Empty fields are omitted, and the subject is escaped — it is text, not markup. Printing is forced light in the wrapper and inside each message frame; reading in dark mode would otherwise put white text on a black page.
- **New: a print preview inside Vireo** — the toolbar's printer button, **Ctrl+Shift+P**, or **Main Menu → Print Preview…**. It shows the message with its print styling on a page-shaped sheet, with **Print…** and **Save as PDF…** in its header bar. The preview renders the same `document_html` the reader builds and prints the very view on screen, so it cannot drift from what comes out.
- The preview is Vireo's own window rather than an exported PDF opened elsewhere. That route — a temporary file, a URI, the document portal, and whatever the desktop registers for `application/pdf` — has four links that can each fail without saying anything, and two of them duly did: the file printer's name is translated (so asking for "Print to File" fails), and a URI built with `format!` breaks on the spaces and brackets that mail subjects put in filenames. **Save as PDF…** keeps the two lessons: ask GTK for a virtual printer that accepts PDF, and take the URI from GIO.
- Printing uses **GtkPrintDialog**, not WebKit's `run_dialog`. The latter spins a nested main loop, and polling a glib future inside one aborts the process outright — which it did, the first time this shipped as a test build. This raises the gtk4 requirement to **4.14** for building from source; the GNOME 50 runtime the Flatpak builds against has 4.20.
- The ARM64 build was again compiled with `rust-nightly`: Flathub is still serving a 404 for an object of `org.freedesktop.Sdk.Extension.rust-stable/aarch64/25.08`.

## 1.11.0 — 2026-08-22
- **New: Vireo can keep running when its window is closed** (#3). The request was for a system tray; GNOME has no tray, and its equivalent is the **Background Apps** section of Quick Settings, which xdg-desktop-portal populates from sandboxed apps running without a window. Staying alive after the last window closes is therefore all it takes to appear there — no icon to draw, no shell extension. **Off by default**, since closing a window is expected to quit: turn on *Keep running in the background* in Preferences → Mail, after which closing hides the window and mail keeps arriving and notifying.
- The portal permission is requested at the moment the switch is moved, so GNOME's "Allow Vireo to run in the background?" dialog appears while the user is looking at the setting rather than at some later unexplained point. `SetStatus` puts the unread count beside the entry ("3 unread messages", or "Checking for new mail"), so a process with no window says what it is there for.
- **New: Start at login**, a second switch enabled only when background running is. The portal's autostart entry runs `vireo --hidden`, a new flag that starts the app without presenting its window — it builds as usual, syncs, notifies, and waits in the system menu. The flag is stripped before the arguments reach GTK, which would otherwise reject it as unknown, and the activation handler that re-presents a hidden window skips exactly one activation on such a run: that first activation *is* the launch, and presenting there would undo the point of it.
- **New: a `quit` action on the application** (main menu, and Ctrl+Q). GNOME's Background Apps menu quits an app by activating this over D-Bus and only resorts to `flatpak kill` if nothing answers within five seconds, so without it the ✕ there would be a hard kill. Activating Vireo — its icon, a notification, the autostart entry — brings a hidden window back rather than doing nothing.
- Hiding rather than closing also sidesteps the reason that handler exits outright: nothing is torn down, so there is nothing to abort in GTK, WebKit or the per-account worker threads.
- The ARM64 build was again compiled with `rust-nightly`; Flathub is still 404ing an object of `org.freedesktop.Sdk.Extension.rust-stable/aarch64/25.08`.

## 1.10.3 — 2026-08-22
- **Fixed: an IMAP/SMTP account imported from GNOME Online Accounts could fail to authenticate** (#17), while a Gmail one — which uses a token rather than a password — was fine. The password was read exactly once, during import, and never again, so an import that came back empty left an account permanently unable to log in. Vireo also never asked GOA to `EnsureCredentials` first, which is how GOA is told to unlock the keyring or refresh a credential before handing it over; Geary does, which fits the report that Geary worked on the same account.
- `EnsureCredentials` now runs before the read, and a GOA account with no stored password asks GOA again when its worker connects, storing what comes back so a later run works even if GOA is slow to start. That repairs accounts already imported in the broken state — which matters more since 1.10.2, where the password field is greyed out for GOA accounts and typing it in by hand is no longer possible.
- The credential id is no longer assumed. GOA's mail provider files these under `imap-password` and `smtp-password`, other providers use a plain `password`, and some builds return the account's secret whatever id they are given; all three are tried, and a separate SMTP password falls back to the incoming one rather than sending none. If GOA still has nothing, the error says so and points at Settings → Online Accounts instead of surfacing a bare authentication failure.
- The ARM64 build was again compiled with `rust-nightly` — Flathub is still serving a 404 for an object of `org.freedesktop.Sdk.Extension.rust-stable/aarch64/25.08`.

## 1.10.2 — 2026-08-22
- **Accounts imported from GNOME Online Accounts can no longer be edited in Vireo.** Their address, servers, protocol and credentials come from the system, but the editor let them be typed over — and anything changed that way was either overwritten the next time GOA was read or left quietly disagreeing with what the rest of the desktop uses. Those fields are now insensitive, with an explanation at the top of the editor and a button that opens Settings → Online Accounts, which is where they are actually changed. What Vireo owns stays editable: the sender's display name, signature, colour, emoji and label.
- Saving such an account now restores its connection settings from the stored account rather than reading them back out of the form, so a greyed-out field can't be written back through some other route (an insensitive widget still holds and returns its value). **Test Connection stays available** — it is read-only, and confirming that the imported settings really connect is exactly what someone would want to do on that screen.
- The GOA explanation used to be split in two, with a near-identical paragraph and a second "Open Online Accounts" button in a group at the bottom of the editor. It is said once now, at the top, with the **Enabled in Vireo** switch — which hides an account locally without touching the system account — as the first thing on the page.
- The ARM64 build of this release was again compiled with `rust-nightly`: Flathub is still serving a 404 for an object of `org.freedesktop.Sdk.Extension.rust-stable/aarch64/25.08`. CI picks stable as soon as Flathub can serve it.

## 1.10.1 — 2026-08-22
- **Fixed: a message with an inline attachment showed no paperclip and no attachment** (#9). An Apple Mail PDF marked `Content-Disposition: inline` with a filename and no Content-ID was extracted correctly — that part has worked since 1.7.2 — but nothing ever asked. The paperclip is guessed before any body is fetched, from BODYSTRUCTURE or (on servers whose structure Vireo's IMAP parser rejects, notably iCloud) from the top-level `Content-Type`, and attachments are only downloaded for messages the guess flagged. A message the guess missed could never correct itself: no flag, no fetch, no attachments, indefinitely.
- `load_body` already holds the whole message for the body and the sender check, so it now also reports whether attachments are genuinely present, and the worker emits `HasAttachments` — the mirror of the existing `NoAttachments`, which has been clearing *false* paperclips from the same evidence all along. Nothing extra is fetched. The corrected flag is written to the cache so it survives a restart instead of being re-guessed, and if the message is the one on screen its files are fetched too, since the reader only requests attachments when the flag was already set. Background body prefetch runs the same check, so for recent mail the paperclip is right before the message is ever opened.
- The guess itself is deliberately unchanged. Treating a top-level `multipart/alternative` as attachment-bearing would have caught the nested Apple Mail shape at the cost of a false paperclip on nearly every HTML newsletter — the noise removed in 1.4.1. Evidence from the body is the honest answer, and small inline `cid:` decoration still earns no paperclip.
- The ARM64 build of this release was compiled with `rust-nightly`, for the reason given under 1.10.0: Flathub is still serving a 404 for an object of `org.freedesktop.Sdk.Extension.rust-stable/aarch64/25.08`. The CI job picks stable whenever Flathub can serve it.

## 1.10.0 — 2026-08-21

- **New: an Outbox** (#15). A send that fails no longer disappears. The composer has already closed by the time SMTP reports a failure, so anything not kept at that moment was lost; failures are now stored in the cache as the built MIME plus the SMTP envelope, and retried automatically as soon as a connection is back — plus by hand, per message or all at once. A queued message can be opened, edited and sent again; the edited version replaces the queued original rather than joining it. The Outbox appears as an ordinary folder, using the same message list and reader as any other, with a sidebar row that exists only while something is waiting. The envelope is stored separately and verbatim because `Bcc` exists nowhere else — lettre strips it from the bytes that go on the wire, so rebuilding recipients from the headers would silently drop those people. A message sent by a background retry now posts a notification: the last thing the user was told is that it had *failed*, and it going out in silence is not an improvement.
- The **"Send failed: Invalid input"** in that report was the address-parsing bug already fixed in 1.9.0. Sending with attachments now has regression tests (including a filename with a comma and a display name needing quotes), and a failed attachment read names the file — "No such file or directory" alone doesn't say which one, which matters under Flatpak where the portal's paths expire.
- **New: message previews** (#6). `Message.preview` was set to the empty string in every code path that built a summary — the preview line had never existed. The sync fetch now asks for `BODY.PEEK[1]<0.2048>` alongside the summary: section 1 is the first body part of a multipart message (text/plain in the usual layouts) and the whole body of a single-part one, so a single query covers both with no extra round trip per message. Preferences → Message List chooses **Off, 1, 2 or 3 lines**; Off also stops the fetch, since not downloading a slice of every message is half the point of turning it off.
- Those bytes arrive still transfer-encoded, and the header that declares the encoding isn't part of the response, so it is inferred from the bytes: base64 (which would otherwise show as gibberish), quoted-printable, or plain. A 2KB fetch almost never lands on a base64 group boundary, so the incomplete tail is dropped rather than decoded into noise, and a `=` escape cut in half stays literal. HTML parts become text through the same path replies already use, and `>` quoted lines are skipped so the snippet describes *this* message.
- **New: single-key shortcuts** (#5), Gmail-compatible where Gmail and the request agree, **off by default** as they are in Gmail and Geary — a stray keystroke shouldn't archive mail for someone who never asked for it. Enable them in Preferences → Message List; press **Ctrl+?** (or F1, or Main Menu → Keyboard Shortcuts) for the list, which closes on the same key or Escape.

  | Move | | Act on a message | | Everything else | |
  | --- | --- | --- | --- | --- | --- |
  | `j` `↓` | Next message | `r` | Reply | `c` | Compose |
  | `k` `↑` | Previous message | `R` | Reply to all | `Esc` | Back out of a reply |
  | `l` `→` | Open the selected message | `f` | Forward | `?` | Shortcut reference |
  | `h` `←` `u` | Back to the message list | `a` | Archive | | |
  | `w` | Next message in the conversation | `d` | Delete | | |
  | `b` | Previous message in the conversation | `!` | Mark as spam | | |
  | `/` | Search | `s` | Star or unstar | | |
  | | | `m` | Mark read or unread | | |
  | | | `x` | Select this row | | |

- The shortcut handler sits on the window in the *bubble* phase, so whatever has focus always gets first refusal — typing "archive" into the search field types it, and the composer keeps every letter. A guard covers widgets that handle keys without consuming them, chiefly the reader's web view. **Escape** backs out of a reply, forward or compose and returns to the list whether or not single-key shortcuts are enabled; in a search field it still belongs to the field.
- **Fixed: Gmail's non-ASCII folders showed as `&XfJSoGYfaAc-`** (#1). IMAP names mailboxes in modified UTF-7 (RFC 3501 §5.1.3) and nothing decoded them. New `src/mutf7.rs` implements the codec with no new dependency — a modified BASE64 of UTF-16BE where `,` replaces `/` so the hierarchy delimiter stays usable. Only display is decoded: the encoded string is the mailbox's real name, the one SELECT and APPEND must be given, so paths are still stored and sent exactly as the server states them. Encoding was missing too, so creating a folder named 测试 sent raw UTF-8; that now works, surrogate pairs included. Anything that isn't valid modified UTF-7 — a server ignoring the rule, or one speaking `UTF8=ACCEPT` — passes through untouched.
- The message row was rebuilt around the preview. The Actions Palette moved to a line of its own below the text, with the ⋯ button on the left, so nothing overlaps or reflows; rows size to their content rather than a fixed height; and the list reserves the palette's width up front, so opening it for the first time no longer shoves the whole pane wider under the pointer.
- Cached folder names from before this release correct themselves on the next folder list, a second after connecting. No cache re-sync: the Outbox arrives as a new table, and the preview column is added in place.
- **The ARM64 build of this release was compiled with `rust-nightly` rather than `rust-stable`.** Flathub's copy of `org.freedesktop.Sdk.Extension.rust-stable/aarch64/25.08` was serving 404s for one of its objects for hours — the ref was listed but not downloadable, from CI and from a workstation alike — while the nightly extension was intact. Rather than hold the ARM release behind someone else's outage, the build fell back to nightly; the x86_64 build is stable-compiled as always. The CI job now picks stable when it can and nightly only when it must, so this reverts by itself.

## 1.9.2 — 2026-08-19
- **ARM64 builds.** The Flatpak repo now carries `aarch64` alongside `x86_64`, so Raspberry Pi 4/5, Snapdragon X Elite laptops and ARM virtual machines install the same way everyone else does — `flatpak install --from …co.hyprlab.Vireo.flatpakref` resolves the architecture itself. Until now an ARM machine got the x86_64 build and failed at startup with `bwrap: execvp ldconfig: Exec format error` (#4). Both architectures are signed with the same key, so `flatpak update` verifies identically on either.
- Releases carry a standalone bundle per architecture: `Vireo-x86_64.flatpak` and `Vireo-aarch64.flatpak`. A bundle holds one architecture by design; the repo holds both, which is why the install command is the recommended route. The Fedora RPM stays x86_64-only.
- Vireo is developed and released from an x86_64 machine, so the ARM64 build is made natively on GitHub's `ubuntu-24.04-arm` runners (`.github/workflows/build-arm64.yml`) — emulating it locally through qemu-user takes hours per release rather than minutes. CI signs nothing: it uploads a plain OSTree repo, which `tools/import-arm64.sh` re-commits into the signed distribution repo under the project's key. The signing key never leaves the maintainer's machine.
- New `tools/local-manifest.sh`, which rewrites the Flatpak manifest's pinned GitHub source to build the working tree instead. The ARM job needs it because the manifest's pin necessarily lands in a commit *after* the release tag, so building the manifest as it exists at the tag would ship the previous version. Local test builds use it too.
- The About window's **Changelog** and **Release Notes** pages render their Markdown properly. Both were fed through a converter that knew only `#`, `##` and `- `, so every `**bold**`, backtick and `[link](url)` was displayed verbatim, and a long entry wrapped back underneath its own bullet because the whole document was a single label. Each block is now its own widget — bullets keep the marker in a separate column so wrapped lines align with the text, headings carry their own spacing, and inline emphasis, code spans and links become Pango markup, with links opening through the app's URI handler so they work inside the sandbox.

## 1.9.1 — 2026-08-19
- Records **[Chris Pouliot](https://github.com/chrispouliot)**'s authorship of the Proton Bridge work in a form GitHub can resolve. 1.9.0 credited him with a `Co-Authored-By:` trailer carrying the address from his own commit on #13, `chrispouliot@icloud.com` — which isn't verified on any GitHub account, so neither his commit nor the trailer could be matched to his profile and he never appeared as a contributor. This release's commit repeats that co-authorship using his `users.noreply.github.com` address, which always resolves. The 1.9.0 commit itself is left alone: `v1.9.0` is tagged, built and published, and rewriting it to fix a display detail would invalidate a shipped release.
- The About window's "Thanks" rows now show each contributor's GitHub handle alongside what they contributed, rather than hiding it in the row's link.

## 1.9.0 — 2026-08-19

First release with code from outside Hyprlab. Thanks to **[Alfonso Lizárraga](https://github.com/alfonsolzrg)** (#14) and **[Chris Pouliot](https://github.com/chrispouliot)** (#13), whose pull requests are the basis of most of what follows.

- **Fixed sending to a named recipient** (from #14). Every mailbox is now built from its parts instead of formatting `Name <addr>` and parsing that string back. An RFC 5322 display name only survives that round trip when it is a bare atom, so a name carrying an accent, a comma or a full stop — or one that is simply the address again, which is what an import with no separate display name produces — failed to parse and the send was rejected with "Invalid param". The pull request fixed `From:`; `To:`, `Cc:` and `Bcc:` went through the identical path and are now built the same way, through the existing `parse_recipients`.
- **Proton Bridge and other local mail bridges now connect** (from #13). Bridge broke two assumptions at once: it speaks STARTTLS rather than TLS from the first byte (`wrong version number`), and it presents a certificate generated on the machine at install time, signed by no CA and issued for an address rather than a name (`self-signed certificate`). IMAP now opens in plaintext and upgrades with STARTTLS when the port is 143 or when the host is this machine on any port but 993, so a bridge moved off its default port still works. Certificate and hostname verification is relaxed for loopback addresses only — where anyone able to intercept the connection is already running code as the user — covering `localhost`, `::1` and all of 127/8, and applied to SMTP and POP3 as well so a bridge is configured the same way throughout. TLS is still required; only the checks against a CA are dropped. The submitted patch keyed on literal `127.0.0.1` with Bridge's two default ports and routed *every* non-993 port through STARTTLS, which would have broken implicit TLS on custom remote ports.
- **A synced account no longer opens to an empty message list** (from #14). The worker awaited the background backfill's IMAP handshake before it would look at its request queue, but the first thing the UI asks for at startup is the visible folder — which the cache answers with no network at all. An incoming request now preempts that connect, and if the connection comes back offline the worker waits for a request instead of spinning on reconnects.
- **The message list rebuilds without cloning the folder** (from #14). Filtering and sorting now work on references and only the page actually rendered is cloned. Every rebuild — each keystroke in search, the cache-backed load at startup — previously copied the entire folder index to then discard all but `render_limit` of it.
- **The unread dot keeps its place.** Hiding it surrendered its slot in the row, so a read message's sender and preview shifted 18px left and the column jittered as mail was read. The dot is now always allocated and only its ink fades. Row spacing was rebalanced with it: 16px from the list's edge to the avatar, 8px between the avatar, the dot and the text.
- **Compose moved to the message-list header**, immediately left of the notification bell, so it sits above the list it adds to rather than above the folder tree. With the sidebar collapsed to its icon rail, the main-menu button is centred and back at full size — it was shrunk to 20px only so it could share that header with Compose.
- **New Preferences switch for the sidebar's Attachments row** (from #14), on by default.
- The sender-authentication lightbulb, the About window's new "Thanks" list, and `accounts.toml.example`'s Proton Bridge stanza round out the release. GOA's `GetAccessToken` failures are now logged with their D-Bus reason instead of being discarded (from #14).
- No cache bump: nothing about body rendering or the stored verdicts changed.

## 1.8.1 — 2026-08-13
- The sender-authentication lightbulb no longer appears and disappears with the verdict. It is always in the reader toolbar and, until a verdict for the open message has arrived, sits insensitive and greyed out like Reply, Archive and the rest — so the icon row never shifts position under the pointer. `set_visible` became `set_sensitive` on the badge's `MenuButton` (`src/app.rs`), which also means the details popover can't be opened while there's nothing to show.
- The verdict tint (`trust-pass`/`trust-suspicious`/`trust-fail`/`trust-unverified`) is now applied only once a verdict exists, via a new `App::sender_badge_classes`. `trust-unverified` carries `opacity: 0.55`, which would otherwise have stacked on top of GTK's insensitive dimming and left the lightbulb visibly fainter than its neighbours. With no verdict the tooltip reads "Sender authentication".
- No cache bump: nothing about body rendering or the stored verdicts changed.

## 1.8.0 — 2026-08-12
- **New: sender authentication.** A lightbulb badge in the reader toolbar (right of View Source) reports whether a message's `From:` address was actually forged, in four states — verified, not verified, check this sender, possible forgery. Colour carries the verdict, the tooltip names it, and clicking opens the evidence: DMARC/DKIM/SPF results, the signing domain, which authority reported each verdict, and any reply-to, bounce or display-name domain that doesn't match. A suspicious or failed verdict also raises a banner across the top of the message.
- The check (`src/verify.rs`) reads back the SPF/DKIM/DMARC results the receiving provider recorded in `Authentication-Results`. It costs no extra network traffic: `load_body` already fetches the whole message, so the verdict is computed from bytes we had.
- Providers lay those headers out differently, and getting this wrong made the feature useless before it was right. Gmail packs every method into one header; **iCloud emits one header per method** (`dmarc.icloud.com`, `dkim-verifier.icloud.com`, `spf.icloud.com`) and leads with BIMI, which carries a `header.d` but no authentication result. Reading only the topmost header — the obvious reading of "trace headers are prepended, so the first is ours" — reported every iCloud message as unverified and credited BIMI's domain as the DKIM signer. All `Authentication-Results` headers are now scanned in order, keeping the first verdict per method (so the provider's still beats anything a sender ships further down), and `header.d` counts only from a header that reported DKIM.
- Only a **DMARC** failure claims forgery. DMARC is the one check that verifies alignment with the `From:` domain; DKIM breaking while SPF passes is routine for mail relayed through bulk senders, and an earlier rule that failed on it flagged legitimate billing mail from Toyota and T-Mobile as forgeries. Crying wolf teaches users to ignore the badge, so that shape now reads "not verified" with the failure visible in the details. Both real-world cases are regression tests.
- A verdict is delivered on **every** path that delivers a body — cache hit, network fetch, body prefetch and attachment prefetch — and held in an app-side `sender_cache`. Opening a message usually renders from the in-memory body cache without asking the worker for anything, so a verdict computed minutes earlier had to be remembered or the badge stayed blank. `Show` clears the outgoing message's verdict, so the stored one is re-asserted after it, not before.
- **New: link destinations.** Hovering a link in a message shows its full target on a plaque in the bottom-left of the body, browser-style. The reader has carried a GTK tooltip for this since 1.0.0, but WebKit handles motion events itself, so GTK's hover timer often never starts and the tooltip never appeared. Since WebKit also reports the link's visible text, text claiming a different site than it points at is called out inline: `https://evil.example/login ⚠ looks like "paypal.com" but goes to evil.example`. Subdomains count as the same site, `mailto:` is ignored, and `https://paypal.com@evil.example/` resolves to `evil.example` — the userinfo trick doesn't fool it.
- Cache `SCHEMA_VERSION` → 11, adding a `sender_checks` table. Dropping `bodies` alongside it means every cached message gains a verdict on next open; the message index is kept, so no re-sync.
- New embedded icon `co.hyprlab.Vireo-lightbulb-symbolic` (Adwaita has none), drawn for this and bundled via `tools/gen-icon-gresource.sh`.

## 1.7.2 — 2026-08-10
- Right-clicking an image in a message and choosing **Save Image As…** now opens a save dialog. WebKit's stock item routes the image through a `WebKitDownload`, which needs a network-session `decide-destination` handler to choose a file — there wasn't one, so the item silently did nothing. Every image the reader draws inline is a `data:` URI whose bytes are already in the document, so `MessageView` now replaces that item (`connect_context_menu`) with one that decodes the URI in-process and opens a `gtk::FileDialog`, reusing the attachment drawer's save path. The item keeps its position in the menu. Remote (http) images still get WebKit's original item, which remains a no-op — resolving that needs the download handler.
- The save dialog pre-fills `image.<ext>` derived from the MIME type: a `data:` URI carries no filename. The correctly named copy is in the attachment list (below).
- Inline `cid:` images of **64 KiB or more now count as attachments** — they show the paperclip, appear in the attachment drawer under their real filename, and feed the gallery. `extract_attachments` and `structure_has_attachment` previously skipped every part carrying a Content-ID, which is what keeps newsletters from showing a paperclip for their logo, spacers and social icons (the false-attachment noise fixed in 1.4.1) — but a photo someone emails you arrives in exactly the same `multipart/related` shape, so that rule threw out real content with the decoration. Size is the only honest discriminator; 64 KiB sits well above logos and icons and well below any photo worth keeping. Both paths share the threshold so the paperclip and the drawer agree, and the BODYSTRUCTURE path scales it by 4/3 since IMAP reports the base64-encoded size.
- No cache bump: body HTML is unaffected. The `has_attachment` flag on already-synced messages corrects itself on the next folder sync, since freshly fetched summaries overwrite cached ones in `merge_index`.

## 1.7.1 — 2026-08-10
- Fixed inline images referenced by `cid:` not rendering — Gmail's `multipart/related` photo mail showed the image's filename (its `alt` text) where the picture should be. `extract_body` passed such HTML through untouched and nothing resolved the URL: `cid:` names another MIME part of the same message (RFC 2392) and WebKit has no handler for the scheme, so the `<img>` simply failed to load. Because `extract_attachments` deliberately skips parts carrying a Content-ID (they're meant to be rendered in place), the picture wasn't reachable from the attachment list either.
- `inline_cid_images` (worker.rs) now rewrites each `cid:` reference to a `data:` URI built from the part it names, in both the lone-HTML-part fast path and the composed multi-part path. The bytes arrived with the message, so there's no network fetch and no CSP change — `data:` was already permitted while remote content is blocked. Matching is case-insensitive, tolerates angle brackets, and percent-decodes the reference (Gmail Content-IDs often contain an `@`, sometimes written `%40`).
- Only image parts are resolved (reusing `image_mime`'s subtype validation so nothing can break out of the `data:` URI), each is charged once against the existing 16 MB inline-image budget however many times it's referenced, and unresolvable references are left verbatim rather than guessed at. Rewrites happen only in resource position (`src=`, `url(`) — never in prose, and never in an `href`, where a click hands the URL to the external browser. Parts rendered in place are no longer also appended as standalone images by the multi-body path.
- Cache `SCHEMA_VERSION` → 10: bodies are cached as rendered HTML and served without re-fetching, so already-broken copies are dropped and re-rendered on first open. Only the `bodies` table is dropped; the message index survives, so no re-sync.
- **Discontinued the Arch, Debian/Ubuntu and Snap packages** (added in 1.5.1 and 1.7.0). Releases now carry the Flatpak — repo, plus a standalone `.flatpak` bundle — and the Fedora RPM only. Each dropped package needed its own container image and a full from-source compile per release for a distribution the Flatpak already covers; `packaging/{arch,debian,snap}/` are removed and `tools/build-packages.sh` builds just the RPM. Existing installs keep working but won't see new versions — switch to the Flatpak (`flatpak install --from https://vireo.hyprlab.co/flatpak/co.hyprlab.Vireo.flatpakref`).

## 1.7.0 — 2026-08-05
- New **Debian/Ubuntu package** (`vireo_<ver>-1_amd64.deb`), published on each GitHub release. Built from source with `dpkg-buildpackage` in an Ubuntu 24.04 container (`packaging/debian/`), so `Depends:` are computed from the real linked libraries (dpkg-shlibdeps); targets Ubuntu 24.04+/Debian 13+. Uses a rustup toolchain because noble's rustc is older than the GTK4 crate stack's MSRV.
- New **Snap package** (`vireo_<ver>_amd64.snap`), also on each release. Strict confinement, `base: core24`, GNOME extension, with `network` and `password-manager-service` plugs; built by snapcraft in destructive mode inside the `ghcr.io/canonical/snapcraft:8_core24` container (`packaging/snap/`, SDK snaps unpacked by `prepare-sdk.sh` since the container has no snapd). Install with `snap install --dangerous ./vireo_<ver>_amd64.snap`.
- `tools/build-packages.sh` grew `deb` and `snap` subcommands (`all` now builds rpm + arch + deb + snap).

## 1.6.1 — 2026-08-03
- Flatpak reinstalls now migrate the old Veem app's data automatically. The manifest grants read-only access to the old sandbox (`--filesystem=~/.var/app/com.getveem.Veem:ro`), and on first run `migrate_flatpak_data()` (main.rs) copies `config/veem` and `cache/veem` from it into Vireo's own sandbox dirs — accounts, settings and cached mail all carry over. Copy, not rename: the legacy mount is read-only, and the old install stays untouched. Runs only under Flatpak (`/.flatpak-info` present) and only when Vireo's dirs don't exist yet; combined with the keyring fallback from 1.6.0, a Flatpak user's first launch of Vireo restores everything without re-adding accounts.

## 1.6.0 — 2026-08-03
- **Veem is now Vireo.** The app has been renamed to avoid confusion with similarly named products (Veeam Software, Veem payments). Same app, same code, new name and a new icon.
- App ID renamed `com.getveem.Veem` → `co.hyprlab.Vireo`; the binary is now `vireo`, and the GitHub repository moved to `hyprlab/vireo` (old URLs redirect). Distribution moved from getveem.com to https://vireo.hyprlab.co.
- Existing data migrates automatically on native installs: `~/.config/veem` and `~/.cache/veem` are moved to their `vireo` counterparts on first launch, and keyring entries stored under the old service name are read via a fallback and moved to the new service on first use — accounts stay signed in.
- **Flatpak installs do not carry over** (a Flatpak app's identity is its app ID): install Vireo fresh from https://vireo.hyprlab.co and remove the old Veem app. Accounts need to be re-added there (sandboxed data can't cross app IDs).
- The `VEEM_GOOGLE_CLIENT_ID`/`VEEM_GOOGLE_CLIENT_SECRET`/`VEEM_MICROSOFT_CLIENT_ID`/`VEEM_MICROSOFT_CLIENT_SECRET` build/env overrides are now `VIREO_*`.
- Embedded symbolic icons re-prefixed `co.hyprlab.Vireo-*` (gresource path `/co/hyprlab/Vireo`); `resources/veem.gresource.xml` → `resources/vireo.gresource.xml`.
- Fedora RPM and Arch package (added after 1.5.1) are named `vireo` and published on the GitHub release alongside the Flatpak.

## 1.5.1 — 2026-07-28
- A collapsed conversation now stays marked unread until every message in it is read. The thread head row carries a new aggregate `thread_unread` flag (any member unread), which keeps the unread dot and bold sender/subject visible and adds a heavier `thread-unread` accent highlight (28% vs the normal 12% for a single unread message) so unread replies hidden under a collapsed head can't be missed. Previously the head reflected only its own read state, so once the newest message was read the thread looked fully read while unread replies sat hidden beneath it.
- The flag updates in place: the message list now records rendered thread membership (message → conversation key → members) during each rebuild, and any read-state change (`MarkRead`/`SetRead`) recomputes the conversation's aggregate unread state and pushes it to the head row — so the heavy highlight clears the moment the last unread reply is read, with no list rebuild. Opening a thread still marks only the message you opened as read; hidden replies keep their unread state until individually read (expand + select, palette, context menu, or bulk actions).
- New setting: Settings → Message List → "Expand conversations by default". Off (default) keeps the existing behavior — threads start collapsed to their newest message; on renders every conversation expanded. Persisted as `threads_expanded` in `privacy.toml`, applied live. The per-thread chevron still toggles individual conversations away from whichever default is chosen (`expanded_threads` now stores exceptions to the default rather than "expanded" keys), and flipping the setting resets those per-thread toggles.

## 1.5.0 — 2026-07-19
- Reply, Reply All and Forward from the reader toolbar now open an inline compose panel that drops down over the message body (a SlideDown `gtk::Revealer` prepended into the reader pane's content box) instead of spawning a separate window. The inline panel shows only the reply body (quoted message + signature); From/To/Cc/Bcc/Subject stay hidden until the panel is expanded.
- Added an expand/collapse toggle (`view-fullscreen` / `view-restore`) to the compose header bar: inline → promote to the full compose window, windowed → collapse back into the reader. The **same** live component (and its WebKit editor) is reparented between the reader's revealer and an app-owned `adw::Window`, so the draft body, caret, selection and undo history survive the move with no reload — a `WebKitWebView` keeps its web process across a cross-toplevel reparent (verified with a spike before building). "New message", compose-to and edit-draft still open standalone windows.
- Navigating to another message while an inline reply has unsent edits auto-saves it to Drafts and closes the panel; a pristine, quote-only reply is discarded without creating a Drafts entry. Dirtiness is tracked from recipient/subject edits and an editor `input` flag (`RichEditor::is_dirty`, read via JS which also works while the pane is unrealized).
- Refactored `Compose` to be host-agnostic: its root is now an `adw::ToolbarView` (was `adw::Window`); window-coupled calls (`root.close()`, file/contacts dialog parents) resolve the live toplevel dynamically; and the app tracks composers by id (`ComposeHost` / `ReaderCompose`, `ComposeOutput::{ToggleWindow,Close}`) to host, reparent and tear them down. The inline pane uses a fixed editor height (300px, scrolls internally) with `vexpand` disabled so the panel height is deterministic regardless of reply length.

## 1.4.6 — 2026-07-19
- Changed the message-list Actions Palette toggle from a chevron to a horizontal ellipsis (⋯), the more conventional "more actions" affordance. Because the ellipsis reads the same open or closed, the icon is now static — the palette sliding open (the revealer) is the state cue — replacing the previous open/closed chevron-direction switch (`pan-start`/`pan-end`) in `src/ui/message_list.rs`. Added the `view-more-horizontal-symbolic` icon to the embedded, app-ID-prefixed icon set (sourced from Adwaita; regenerated via `tools/gen-icon-gresource.sh`).

## 1.4.5 — 2026-07-19
- Fixed sidebar unread chips not updating in real time while viewing a single account. IMAP IDLE watches one folder per account (each account idles on its own inbox after the default "All Inboxes" load), and on new mail it re-synced the message list but never re-emitted the unread *count* — so a background inbox's chip stayed stale until an explicit reload (e.g. clicking "All Inboxes"). The IDLE `NewData` handler in `worker.rs` now also runs `selected_unseen` and emits `WorkerEvent::FolderUnread`, which flows through `AppMsg::FolderUnread` → `push_unread_counts` → in-place chip update (including the "All Inboxes" total), so chips tick up on their own without a manual refresh.
- Collapsing an account's section now shows its inbox unread count on the account's avatar circle instead of hiding it. Previously the Inbox row's chip slid into the (hidden) folder-list revealer on collapse, so the count disappeared until the account was expanded again. The avatar is now wrapped in the same mini unread-badge overlay used by the collapsed "All Inboxes" rail (new `account_circle_badges` map in `sidebar.rs`), visible only while the section is collapsed and kept in sync on build, on live count updates (`SetUnread`), and on live collapse/expand toggles (`ToggleCollapseLocal`).

## 1.4.4 — 2026-07-16
- Fixed messages showing a blank date in the message list and the reader header when the sender omits (or sends an unparseable) `Date:` header. Some bulk mailers — e.g. the "Trusted Servants Pro" notifications delivered to `public@dccma.com` — emit no `Date:` line at all, so Veem derived an empty label and a `0` sort timestamp, leaving those rows dateless and sinking them to the bottom of the list.
- Veem now falls back to the IMAP `INTERNALDATE` (the server's delivery date — i.e. the date of receipt) whenever the `Date:` header is missing or fails to parse. `INTERNALDATE` was added to the four summary FETCH item lists (the structured-`ENVELOPE` and raw-header paths in both `fetch_window` and `fetch_summaries_by_uid`), and a new `internal_date_summary()` helper feeds the fallback in `build_summary` and `summary_from_headers`. Both the list row and the opened-message header key off the same `timestamp`, so populating it fixes both places and restores correct sort order. Existing cached rows self-correct on the next folder sync (summaries are written with `INSERT OR REPLACE`).

## 1.4.3 — 2026-07-15
- Fixed contact names in the contacts browser displaying in all lowercase. EDS stores each book's `full_name` column case-folded for search (e.g. `aaron arnwine`); the properly-cased name lives only in the vCard's `FN` property. The reader now selects the vCard column (`ECacheOBJ` for CardDAV caches, `vcard` for the local book) and parses `FN` — preserving the original capitalisation — via a new `vcard_display_name()` that handles line folding, property parameters, and text escapes, falling back to the email when `FN` is empty. Covered by unit tests.

## 1.4.2 — 2026-07-15
- Fixed GNOME Contacts integration under Flatpak: the contacts browser showed an empty list and the "Open GNOME Contacts" button did nothing. Both were sandbox-only (native builds were unaffected).
- Empty list: inside the sandbox `dirs::{data,cache,config}_dir()` are redirected into `~/.var/app/com.getveem.Veem/`, so the Evolution Data Server SQLite books were never found. Under Flatpak the reader now resolves the EDS address-book dirs from the real home (`~/.local/share`, `~/.cache`, `~/.config`) and opens the books with `immutable=1` (a read-only host mount can't service a WAL database otherwise). Added `--filesystem=xdg-{data,cache,config}/evolution:ro` so the caches are visible, and `read_book_db` now logs failures instead of silently returning empty. This also fixes book enumeration for "Add to Contacts".
- "Open GNOME Contacts" did nothing because it exec'd `gnome-contacts` inside the sandbox, where it doesn't exist. Under Flatpak it now D-Bus-activates the host app (`org.gnome.Contacts` → `org.freedesktop.Application.Activate`), with a `flatpak-spawn --host` fallback. Added `--talk-name=org.gnome.Contacts` and `--talk-name=org.freedesktop.Flatpak`.
- Verified in the actual sandbox: 191 contacts read (matching native), and GNOME Contacts launches on the host.

## 1.4.1 — 2026-07-14
- Fixed false attachment indicators (the paperclip) on iCloud messages that have no real attachments — typically marketing/HTML mail (e.g. TheraPlatform, Atlas Arts). iCloud sends non-compliant BODYSTRUCTURE, so Veem falls back to a header-only path that guessed "has attachment" from a top-level `Content-Type: multipart/mixed` — which is also how newsletters wrap their HTML plus inline `cid:` images, so they were wrongly flagged even though `extract_attachments` (which the drawer uses) correctly skips inline parts.
- Added `Cache::attachmentless_uids` (messages in `attachments_checked` with zero stored attachments) and reconcile the `has_attachment` flag against it in `cache::load_messages` and after a fresh server fetch (`worker::reconcile_attachment_flags`). This is robust against re-sync re-deriving the flag and can never hide a real attachment (a message is only reconciled once its full body has been extracted).
- Added a live correction: background prefetch now emits `WorkerEvent::NoAttachments` when a flagged message turns out to hold no real attachments, and the message row drops its paperclip immediately (the indicator is now `#[watch]`ed) — no refresh needed.

## 1.4.0 — 2026-07-14
- Added an in-message attachment drawer: a resizable footer beneath the reader body that shows every attachment on the open message as a wrapping grid of square (1:1) thumbnails — images as cover-cropped previews, everything else as colour-coded type icons — each with its filename beneath it. New module `src/ui/attachment_drawer.rs`.
- The drawer owns a vertical `GtkPaned` whose top pane is the reader body and bottom pane is the drawer, so the divider is a smooth native resize grip and the reader shrinks rather than the window growing. A collapse/expand chevron in the drawer header hides the grid to just the header; a size slider scales the thumbnails (thumbnail size and height do not affect each other). Only the collapsed/expanded state is remembered across launches (via `state.toml`); height defaults to 160px and thumbnails to the slider minimum each session.
- Thumbnails use a fixed-size `SquareBox` widget so images can't blow the cell out to their native pixel width; the grid flows left-to-right and wraps. Hovering a cell reveals Download/Open quick actions (matching the gallery, ~25% smaller); right-click gives an Open/Download menu; single-clicking an image opens a modal lightbox (prev/next, ←/→, Esc), and clicking a non-image opens it in its default app.
- The reader header's attachments dropdown now shows an image thumbnail (or type icon) per row and Preview / Open / Download actions. Preview reuses the drawer's lightbox and Download reuses its file chooser.
- Reused the attachments gallery's thumbnail/icon/open helpers (`texture_from`, `icon_for`, `icon_color_class`, `open_bytes`) — now `pub(crate)` — across the drawer and popover.

## 1.3.9 — 2026-07-13
- Fixed the app not pulling new mail after the system resumes from sleep. IMAP worker sessions are long-lived (one persistent connection per account, plus a parked ~29-minute IMAP IDLE when push is enabled); suspending the machine silently kills those sockets, and previously nothing detected the resume — so no new mail arrived, and even the Refresh button couldn't help because a `LoadMessages` request could sit behind a worker parked in an IDLE wait, until the app was restarted.
- Added a systemd-logind watcher (`src/power.rs`, new `power` module) that subscribes to `PrepareForSleep` on the **system** D-Bus (Flatpak-safe) and fires `AppMsg::SystemResumed` on the resume edge (`start == false`), modeled on `goa::watch_removals`. It no-ops silently if logind/the system bus is unavailable.
- On resume, Veem sends `MailRequest::Reconnect` to every worker — this drops the stale session, logs in fresh and re-arms IMAP IDLE, and also unsticks any worker parked in an IDLE wait (the request breaks its `select!` loop) — then triggers a `Refresh` to reload the visible folder and re-arms the auto-fetch timer whose monotonic countdown was frozen during sleep.

## 1.3.8 — 2026-07-12
- Added a "Keyring Setup Help" row to the About window for Linux Mint / Cinnamon users. It reopens the one-time keyring setup tip (added in 1.3.7), so anyone who dismissed it can bring it back. The row only appears on Mint/Cinnamon (gated on the same `platform::is_mint_cinnamon()` check as the tip), and activating it emits `AppMsg::ShowKeyringHelp { problem: false }`.

## 1.3.7 — 2026-07-12
- Passwords that fail to save to the system keyring no longer fail silently. Veem stores account passwords in the Secret Service (never on disk); if the keyring doesn't actually persist the password (e.g. no keyring is set up, or it's locked), the account would previously look saved but couldn't sign in after a restart. Veem now verifies the password round-trips after saving and, if not, shows a dialog explaining how to set up the keyring.
- Added Linux Mint / Cinnamon detection (`src/platform.rs`, Flatpak-aware via `/run/host/os-release`) and a one-time, dismissible setup tip shown there. It covers installing gnome-keyring + seahorse, creating a default "Login" keyring, and — crucially — how to stop the keyring prompting for an unlock password at every login (match the Login-keyring password to your user login password and avoid automatic login, or blank the keyring password to remove the prompt entirely, at the cost of at-rest encryption). The "don't show again" choice is saved in `~/.config/veem/state.toml`.

## 1.3.6 — 2026-07-12
- The symbolic icons used throughout the UI are now embedded in the binary instead of pulled from the host icon theme, so they look identical on every distribution. On some systems (e.g. Zorin) icons previously rendered differently or went missing because the local icon theme drew them its own way or lacked them entirely.
- Every icon Veem draws (59 of them) is bundled as a GResource compiled into the binary by `build.rs` and registered at startup, each renamed with a `com.getveem.Veem-` prefix so no host theme can override it. Sources: `resources/icons/` + `resources/veem.gresource.xml`; regenerate with `tools/gen-icon-gresource.sh`. GTK's own window chrome (close button, back arrows) still follows the host theme.
- No filesystem icon install is needed anymore (works the same under Flatpak); the dev-only theme search path is retained just for the app icon when running uninstalled.

## 1.3.5 — 2026-07-12
- Sidebar folders are now split per account: the essential folders (Inbox, Sent, Drafts, Archive, Junk, Trash, Starred) stay visible, while user-created folders are tucked under a collapsible "Folders (N)" section that's hidden by default. Its expanded/collapsed state is saved per account and persists between restarts. Drag-and-drop, right-click actions, and selection all work through the collapsed section.
- Also in the attachments gallery: the thumbnail hover actions now include Download and Go to Message alongside Open (Go to Message shows even for attachments that aren't cached yet).

## 1.3.4 — 2026-07-12
- The attachments gallery gained a search bar: filter by sender, subject, filename, folder, or file-type keywords (e.g. "pdf", "image", "spreadsheet"). Multiple words are matched together, and a "No matching attachments" page shows when a search comes up empty.
- Added a sort control with Newest/Oldest, Name (A–Z / Z–A), Sender (A–Z / Z–A), Largest/Smallest first, and Type (A–Z / Z–A).
- Each attachment now shows the source message's date in its meta line (and in the lightbox caption), alongside the folder and size.

## 1.3.3 — 2026-07-12
- Attachment type icons in the gallery are now colour-coded by file kind: PDFs red, Word/documents blue, spreadsheets green, presentations orange, archives amber, audio purple, video pink, calendars teal, images cyan, and everything else grey. Applied to both the grid cells and the lightbox preview icon; colours read on light and dark themes.

## 1.3.2 — 2026-07-12
- Fixed subjects that arrived as raw `=?utf-8?Q?…?=` code. Some senders (notably Mailchimp newsletters like The Marginalian) pack the whole subject into one RFC 2047 encoded-word far longer than the 75-character limit; the decoder aborted on those and left the raw text. It now decodes them, as Apple Mail and Thunderbird do. Subjects already cached this way are re-decoded in place on upgrade — no re-sync needed.
- An extreme subject can no longer push the toolbar and window controls off-screen: the reader subject now breaks mid-word for unbreakable tokens, so its minimum width stays small regardless of content.

## 1.3.1 — 2026-07-12
- The Attachments gallery now spans every folder — archived mail and mail filed in folders, not just inboxes — excluding only Trash, Spam and Drafts. Attachments in those folders are prefetched in the background so they appear without opening each message.
- Right-click an attachment for Download…, Open, and Go to Message; the menu now opens at the pointer instead of below the thumbnail. Double-click a thumbnail to open the file in its default app.
- Each thumbnail has a hover "Open" button in its bottom-right corner (for files already cached).
- The grid is now responsive: a minimum of 3 thumbnails per row that adds columns as the window widens, with each thumbnail locked to a 4:3 ratio that fills its cell (implemented via a custom height-for-width `RatioBox` widget).
- Fixed the window controls (close/minimize) disappearing while the gallery was open — the gallery page now carries its own header bar.

## 1.3.0 — 2026-07-11
- New Attachments gallery: a sidebar entry (under All Inboxes, above the accounts) that shows every attachment across your connected inboxes in a grid — image thumbnails and type icons for other files, with the sender and size.
- Clicking an attachment opens a large lightbox preview with previous/next navigation (arrow keys and Escape too), an "Open" button (opens the file in its default app), and "Go to Message" to jump to the source email.
- The gallery is built entirely from the local attachment cache, so it's instant and works offline. Files under 6 MB are preview-ready immediately; larger files are opened on demand. Capped at 300 items per inbox, newest first.

## 1.2.3 — 2026-07-11
- Add Account now starts with a single Provider dropdown that sets everything up for you. Pick your provider and the sign-in method and IMAP/SMTP servers + ports are chosen automatically.
- Password providers with auto-filled servers: iCloud, Yahoo, Proton Mail (Bridge), Fastmail, AOL, Zoho, GMX, Yandex, and Mail.com — each with a hint (e.g. app-specific password, or Proton Bridge).
- OAuth providers (Google, Microsoft/Outlook, and Custom OAuth) are in the same dropdown; selecting one shows the browser sign-in and hides the manual server fields. "Other (IMAP/POP3)…" remains for manual setup.
- Removed the separate Authentication dropdown (its options moved into the Provider list) and the non-working password-based Gmail and Outlook/Hotmail entries (those providers require OAuth now).
- Editing an account auto-selects its matching provider in the dropdown.

## 1.2.2 — 2026-07-11
- Desktop (system) notifications: Veem now posts a notification for new inbox mail and for genuine error alerts (send/auth failures) via GNotification. Notifications appear only when Veem isn't the focused window; transient connection blips that auto-recover are excluded.
- Clicking a new-mail notification raises Veem, navigates to the message's folder, and opens it (the summary notification opens the newest of a batch). Error notifications raise the window.
- A new-mail notification is withdrawn once its mail is read — by clicking the notification or opening any unread message from that account.
- Added a "Desktop notifications" toggle in Preferences → Mail (on by default), persisted to privacy.toml.

## 1.2.1 — 2026-07-11
- Bare URLs (http/https and `www.`) in plain-text message bodies are now clickable links that open in the browser. Links are only ever http(s) — a bare `www.` host is forced to `https://` — so no `javascript:`-style link can be forged; trailing sentence punctuation is trimmed while balanced parentheses in a URL are kept. Cached bodies are re-rendered on upgrade (cache `user_version` 7 → 8) so previously-read mail picks up the links.
- In the message list, Delete or Backspace now deletes the selected message(s), moving them to Trash and advancing the reader. It's scoped to the list, so Backspace still edits text in the search box.
- Right-clicking an account under "All Inboxes" now offers "Account Settings…" in its context menu.

## 1.2.0 — 2026-07-11
- Search now spans every folder of every account, not just the folder you're viewing. A scope selector beside the search box switches between "All folders" (the default) and "This folder".
- Cross-folder search runs entirely over the locally indexed messages (subject, sender, preview), so it's instant and works offline. The whole mailbox is covered once background indexing finishes; the pool is snapshotted when a search begins.
- Multi-account search results are tinted by account (as in the unified inbox) so each hit's origin is legible, and opening a result works from whichever folder it lives in.
- A search now survives a background re-sync of the folder you're viewing instead of being cleared; switching folders still clears it.

## 1.1.5 — 2026-07-11
- Reordered the reader header's message-action buttons to Archive, Delete, Spam, View Source (left to right).
- The message list now launches at its minimum width — just wide enough for a row's Actions Palette to fit — instead of a slightly-too-wide fixed value. The divider position isn't hardcoded: `shrink_start_child` is false, so GtkPaned clamps the launch position up to the pane's natural minimum, which self-adjusts to font/theme changes.

## 1.1.4 — 2026-07-10
- Fixed 1.1.3's message-body fix not applying to mail that had already been read. Bodies are cached as rendered HTML and `LoadBody` serves that cache without ever re-fetching, so any message opened under an earlier build kept its old (blank) rendering forever — including the iPhone photo mail 1.1.3 was meant to fix. The cache is now invalidated on upgrade (`user_version` 6 → 7).
- Cache upgrades that only change how bodies are rendered now drop just the derived `bodies` table instead of the whole cache, so the message index survives and no whole-mailbox re-sync is triggered.

## 1.1.3 — 2026-07-10
- Fixed photo mail from iPhones (Apple Mail) arriving as a blank message with no attachment. Apple sends photos as `Content-Disposition: inline` parts of a `multipart/mixed`, which broke two things: the reader rendered only the *first* body part — an empty text part — so the message looked blank, and attachment detection required a disposition of `attachment`, so no paperclip appeared and the image was never downloaded.
- Message bodies are now composed from every display part in order rather than just the first, and inline images are embedded as `data:` URIs, so photos render in place. Nothing is fetched from the network: the bytes arrive with the message, and remote content stays blocked as before. Embedding is capped at 16 MiB per message; larger images remain available as attachments.
- Attachment detection now counts any non-text part, except one carrying a `Content-ID` — that marks a `cid:` resource referenced from the HTML body (e.g. a newsletter logo), which is rendered in place rather than listed. The attachment list follows the same rule, so it can no longer contradict the paperclip.
- Plain-text messages now follow the app's light/dark theme instead of always rendering on white.

## 1.1.2 — 2026-07-08
- Mass delete/archive of large selections is now fast and reliable: the whole selection is moved in a single server-side operation per folder (previously one slow request per message, which could freeze the UI and silently drop moves on big mailboxes such as Gmail's All Mail), with a spinner shown over the list until it completes.
- Fixed deletes/archives being routed to the wrong folder on Gmail: destinations now prefer the real RFC 6154 SPECIAL-USE folder (e.g. `[Gmail]/Trash`) over a same-named stray label, so mail actually leaves All Mail instead of just gaining a label.
- GNOME Online Accounts are kept in sync: an account removed in GNOME Settings is now dropped from Veem automatically — both on startup and live via a D-Bus watcher — instead of lingering. Reconciliation is skipped when GOA is unreachable, so a momentary outage never wipes accounts.

## 1.1.1 — 2026-07-07
- Fixed the sidebar's unread count chips: they no longer revert to a stale number when the sidebar is collapsed/expanded (in-place unread updates are now persisted, not just applied to the visible label), and empty inboxes report the correct count as soon as an account connects — the inbox count now comes from an accurate SEARCH UNSEEN instead of the STATUS count some servers (e.g. iCloud) report unreliably.

## 1.1.0 — 2026-07-06
- Compact (icon-only) sidebar improvements: inboxes now show unread count chips on their icons, the per-account inboxes under "All Inboxes" stay visible (with a button to expand/collapse them), and the collapsed rail is narrower.

## 1.0.9 — 2026-07-05
- Added a Changelog section to the About window, backed by this file so the version history stays in sync everywhere.

## 1.0.8 — 2026-07-05
- Quit cleanly on window close: save window state, then exit the process directly instead of running the full GTK/WebKit/worker teardown, which could abort with SIGABRT (surfaced as a crash notification under Flatpak).

## 1.0.7 — 2026-07-05
- Removed all user-facing Flathub references (About link, demo email, README/manifest/comment wording); Veem is distributed from its own signed repo, not Flathub.

## 1.0.6 — 2026-07-05
- Use "Jason M." rather than a full name in the bundled demo/sample content.

## 1.0.5 — 2026-07-05
- Renamed the application ID to `com.getveem.Veem` across the desktop file, metainfo, icons, GTK/D-Bus app ID, keyring service, and Flatpak manifest (Flathub requires an ID matching a controlled domain).

## 1.0.4 — 2026-07-05
- Manage GNOME Online Accounts from the account editor: an enable/disable toggle plus an "Open Online Accounts" button instead of Remove.
- Badge each account in the list as an "Online Account" (GOA) or "Veem" account.
- Dropped the "experimental" label from Google OAuth, which now routes through GNOME Online Accounts.

## 1.0.3 — 2026-07-05
- Guide Google sign-in to GNOME Online Accounts from the account editor when no OAuth client is configured.

## 1.0.2 — 2026-07-05
- Open sign-in and About-window links through the XDG OpenURI portal so OAuth works inside the Flatpak sandbox.
- Initial Flatpak packaging.

## 1.0.1 — 2026-07-04
- Built-in Microsoft OAuth client; Google client injected at build time (later replaced by GNOME Online Accounts).

## 1.0.0 — 2026-07-04
- First release: multi-account IMAP/POP with OAuth, a unified inbox, whole-mailbox sync and search, conversation threading, compose/reply/forward, and privacy-first reading (remote content blocked by default).
