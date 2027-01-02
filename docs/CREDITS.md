# Credits

Hylki is maintained by [Hyprlab](https://github.com/hyprlab). This page says
what each contributor's work was; the names alone live in
[`data/CONTRIBUTORS`](../data/CONTRIBUTORS) and
[`data/TRANSLATORS`](../data/TRANSLATORS), which is what the app's About window
shows. Want to join them? See [CONTRIBUTING.md](CONTRIBUTING.md).

## Code

- [**Alfonso Lizárraga**](https://github.com/alfonsolzrg) ([#14](https://github.com/hyprlab/hylki/pull/14)): sending
  to recipients with punctuated or accented names, the startup message list,
  message-list rebuild performance, the unread dot, and the Attachments-row
  setting.
- [**Chris Pouliot**](https://github.com/chrispouliot) ([#13](https://github.com/hyprlab/hylki/pull/13)): Proton
  Bridge connections, with IMAP STARTTLS and locally signed certificates.
- [**Isaac**](https://github.com/thecalamityjoe87) ([#31](https://github.com/hyprlab/hylki/pull/31),
  [#43](https://github.com/hyprlab/hylki/pull/43), [#44](https://github.com/hyprlab/hylki/pull/44),
  [#49](https://github.com/hyprlab/hylki/pull/49), [#63](https://github.com/hyprlab/hylki/pull/63),
  [#135](https://github.com/hyprlab/hylki/pull/135), [#142](https://github.com/hyprlab/hylki/pull/142),
  [#354](https://github.com/hyprlab/hylki/pull/354)): PDF first-page thumbnails
  in the attachment gallery and drawer, the fix for attachments not opening
  (wrong O_NOFOLLOW constant + portal-based launching), the reader header's
  "To:" line, the preference to always load remote content, the shared
  GNOME-styled right-click context menus, swipe-to-archive/delete on
  message rows, the uninstall script, and the dock badge coming back after
  the screen is unlocked.
- [**Alexander Lubovenko**](https://github.com/typedev) ([#45](https://github.com/hyprlab/hylki/pull/45),
  [#110](https://github.com/hyprlab/hylki/pull/110), [#112](https://github.com/hyprlab/hylki/pull/112),
  [#118](https://github.com/hyprlab/hylki/pull/118),
  [#127](https://github.com/hyprlab/hylki/pull/127),
  [#216](https://github.com/hyprlab/hylki/pull/216)): Gmail
  conversations: showing a message once rather than once per label, answering it
  from whichever label already holds its body or attachments, and fetching a
  conversation's bodies in one request instead of one apiece; listing small
  attachments sent from web Gmail that the inline-image heuristic hid;
  fetching a labelled message's attachments once instead of once per label;
  rejoining filenames split across RFC 2047 encoded-words; and pictures
  dropped or pasted from a file manager landing in the message, keeping their
  filename, with resizing by handle or menu and an optional recompress on send;
  and the non-ASCII part header that took an account's mail thread down.
- [**frenchy82**](https://github.com/frenchy82) ([#122](https://github.com/hyprlab/hylki/issues/122),
  [#131](https://github.com/hyprlab/hylki/pull/131),
  [#134](https://github.com/hyprlab/hylki/pull/134)): the French translation,
  Hylki's first, and the report that found the labels the app was showing in
  English despite having the translation.
- [**Laszlo Lang**](https://github.com/7system7) ([#169](https://github.com/hyprlab/hylki/pull/169)): the
  Hungarian translation.
- [**Ilya Semenkovich**](https://github.com/iliasen) ([#176](https://github.com/hyprlab/hylki/pull/176),
  [#185](https://github.com/hyprlab/hylki/pull/185)): the Russian translation, two
  reader tooltips that could not be translated, and the About menu entry that
  could not be either.
- [**Paulo Fino**](https://github.com/somepaulo) ([#178](https://github.com/hyprlab/hylki/pull/178),
  [#179](https://github.com/hyprlab/hylki/issues/179),
  [#182](https://github.com/hyprlab/hylki/pull/182),
  [#183](https://github.com/hyprlab/hylki/issues/183),
  [#194](https://github.com/hyprlab/hylki/pull/194)): the Portuguese (Portugal)
  and Brazilian Portuguese translations, the request for a language chooser, and
  the report that the chosen language never reached the Flatpak.
- [**Daniel Miguel**](https://github.com/danielmigueltejedor) ([#251](https://github.com/hyprlab/hylki/pull/251),
  [#262](https://github.com/hyprlab/hylki/pull/262)): the Spanish
  translation; the counters, today's date, special folder names and settings
  choices that could not be translated; and layouts that make room for
  longer translated labels.
- [**Christian Lauinger**](https://github.com/ChrisLauinger77) ([#254](https://github.com/hyprlab/hylki/issues/254),
  [#272](https://github.com/hyprlab/hylki/pull/272), [#310](https://github.com/hyprlab/hylki/pull/310), [#626](https://github.com/hyprlab/hylki/pull/626)): the German translation;
  the report that GNOME Online Accounts mail accounts ignored the server's
  security settings; the Debian package build the official package grew
  from; and the launcher's Contacts and Attachments actions.
- [**Tomasz Bojanowski**](https://github.com/TomaszBojanowski) ([#306](https://github.com/hyprlab/hylki/pull/306)): the
  Polish translation.
- [**Anton Palgunov**](https://github.com/Toxblh) ([#7](https://github.com/hyprlab/hylki/pull/7),
  [#8](https://github.com/hyprlab/hylki/pull/8)): sender avatars from GNOME
  Contacts photos, and GNOME Online Accounts refinements: custom server ports
  (IPv6 included), pausing an account while its Mail service is off in GNOME
  Settings, OAuth-aware connection tests, and a timeout on stalled IMAP
  connections.
- [**Yiannis Ioannides**](https://github.com/yioannides) ([#75](https://github.com/hyprlab/hylki/pull/75),
  [#227](https://github.com/hyprlab/hylki/pull/227),
  [#249](https://github.com/hyprlab/hylki/pull/249),
  [#263](https://github.com/hyprlab/hylki/pull/263)): the app icon, its
  symbolic twin and the wordmark that the About window and the website
  carry since 1.40, and the icon's later refresh with a clearer letter; the Greek translation; the
  `--user` flag in the Flatpak install instructions, so a local install no
  longer asks for root; and a long run of requests and design feedback that
  shaped tags, split replies, the reader's own font and colours, Empty Trash
  and the reply panel's fields.
- [**Gonzalo Vasco López**](https://github.com/gonzisdev) ([#581](https://github.com/hyprlab/hylki/pull/581)):
  folded message cards that load their message only when they open, which
  keeps a long conversation from using all the memory.
- [**Isak Samsten**](https://github.com/isaksamsten) ([#307](https://github.com/hyprlab/hylki/issues/307),
  [#577](https://github.com/hyprlab/hylki/pull/577)):
  recipient lookups in LDAP directories. The composer asks the directories
  as an address is typed, once the typing pauses, and drops an answer that
  arrives for text since changed, as the #307 branch did. Also the connection
  for AI agents: the server inside the app, the relay an agent's client
  starts, and drafts that open in the composer for the user to check.
- [**Felix Günther**](https://github.com/fegue) ([#314](https://github.com/hyprlab/hylki/pull/314),
  [#315](https://github.com/hyprlab/hylki/pull/315)): saving contacts and
  reading LDAP directories in the Flatpak, which finds Evolution Data Server
  by asking the session bus, and an address book picker that names each book
  and leaves out the read-only ones.
- [**Salem Sayed Abdel Gawad**](https://github.com/salemsayed) ([#324](https://github.com/hyprlab/hylki/pull/324),
  [#370](https://github.com/hyprlab/hylki/pull/370)): a deadline on every
  IMAP read and write, so a connection that stops answering in the middle of
  a command is dropped and reconnected instead of holding up the account's
  syncing; and background syncing that steps aside for a message being
  opened, with a probe that measures how long its body takes to arrive.
- [**Yo'av Moshe**](https://github.com/bjesus) ([#389](https://github.com/hyprlab/hylki/pull/389),
  [#751](https://github.com/hyprlab/hylki/pull/751), [#883](https://github.com/hyprlab/hylki/pull/883),
  [#889](https://github.com/hyprlab/hylki/pull/889)):
  a test suite that no longer depends on the list-preview setting of the
  person running it, calendar subscriptions behind a password, the plain
  reason for an S/MIME message whose key is missing on Arch Linux, and the
  builds for Arch packagers.
- [**Fabio Rotondo**](https://github.com/fsoft72) ([#379](https://github.com/hyprlab/hylki/pull/379),
  [#380](https://github.com/hyprlab/hylki/pull/380), [#383](https://github.com/hyprlab/hylki/pull/383),
  [#384](https://github.com/hyprlab/hylki/pull/384), [#386](https://github.com/hyprlab/hylki/pull/386),
  [#573](https://github.com/hyprlab/hylki/pull/573), [#575](https://github.com/hyprlab/hylki/pull/575),
  [#607](https://github.com/hyprlab/hylki/pull/607)):
  the Hylki address book with vCard import, filters on whether the sender is
  in Contacts, the per-message Light / Dark Mode switch, tag-colored rows,
  marking a message read from its unread dot, a search that stays open
  while its folder scope is picked, a window that no longer opens blank
  while the keyring is locked, the reminder for a forgotten attachment, and
  Esc taking back a message in Undo Send.
- [**Elliot**](https://github.com/Elliot-32) ([#409](https://github.com/hyprlab/hylki/pull/409)):
  a startup crash when a folder's name has a non-ASCII character near its
  start.
- [**jolupa**](https://github.com/jolupa) ([#415](https://github.com/hyprlab/hylki/pull/415)): the
  Catalan translation.
- [**Jimmy**](https://github.com/amivaleo) ([#430](https://github.com/hyprlab/hylki/issues/430)): the
  Italian translation.
- [**Christian Dandachi**](https://github.com/Dandiccf) ([#458](https://github.com/hyprlab/hylki/pull/458), [#461](https://github.com/hyprlab/hylki/pull/461), [#464](https://github.com/hyprlab/hylki/pull/464), [#463](https://github.com/hyprlab/hylki/pull/463)):
  Reply All leaving out every address of the account, the bodies a
  remembered conversation lacked, a verified sender marked suspicious
  over its reply address, and a conversation that opened at its top
  instead of its new mail.
- [**Comodino**](https://github.com/llComodino) ([#466](https://github.com/hyprlab/hylki/pull/466)):
  waiting for a keyring that asks the user first, such as a security key
  that wants a tap.
- [**Samuel Edlmeier**](https://github.com/samuel-edlmeier) ([#480](https://github.com/hyprlab/hylki/pull/480)):
  the German translation brought up to date, in the impersonal style GNOME
  uses.
- [**Konstantin Adamov**](https://github.com/XRayAdams) ([#487](https://github.com/hyprlab/hylki/issues/487)):
  a message body shown before its remote images have loaded, instead of
  staying blank until the window was resized.
- [**Artur Heinze**](https://github.com/aheinze) ([#484](https://github.com/hyprlab/hylki/pull/484)):
  Reply and New Message opening while the contact service hangs, with
  recipient suggestions loaded in the background.
- [**Valentin Morice**](https://github.com/valentin-morice) ([#545](https://github.com/hyprlab/hylki/pull/545),
  [#546](https://github.com/hyprlab/hylki/pull/546),
  [#570](https://github.com/hyprlab/hylki/pull/570),
  [#571](https://github.com/hyprlab/hylki/pull/571),
  [#608](https://github.com/hyprlab/hylki/pull/608)): the count centered in
  the sidebar's unread chip, a setting to hide the account chip in the
  message header, a message opening as one change on screen, sooner, folder
  counts that start from the last ones the server gave, and messages with
  large attachments or pictures opening faster.
- [**James Reilly**](https://github.com/hanthor) ([#588](https://github.com/hyprlab/hylki/pull/588),
  [#591](https://github.com/hyprlab/hylki/pull/591),
  [#595](https://github.com/hyprlab/hylki/pull/595),
  [#597](https://github.com/hyprlab/hylki/pull/597),
  [#598](https://github.com/hyprlab/hylki/pull/598),
  [#599](https://github.com/hyprlab/hylki/pull/599),
  [#600](https://github.com/hyprlab/hylki/pull/600),
  [#601](https://github.com/hyprlab/hylki/pull/601),
  [#602](https://github.com/hyprlab/hylki/pull/602),
  [#603](https://github.com/hyprlab/hylki/pull/603),
  [#793](https://github.com/hyprlab/hylki/pull/793), and a private report):
  the gap above a message
  card reached with `w` or `b`, Drafts shown from the cache after a send from a
  Microsoft account, OpenPGP checks of the Bcc keys, the signer and unchecked
  keys, a warning before opening a program or a script, trackers taken off
  links, owner-only exports and local mail files with the Flatpak attachment
  purge, a settings export without OAuth client secrets, the encrypted
  mail cache, Autocrypt with recipient key lookups, encrypted drafts, a
  test suite that passes inside the GNOME SDK, and a verification code
  search that a long one-line message can no longer stall.
- [**Alp Sahin**](https://github.com/AlpSha) ([#593](https://github.com/hyprlab/hylki/issues/593)):
  text in the accent's foreground color on the accent, and a theme picked in
  Settings shown over the colors of a user's `gtk.css`.
- [**FLASH911**](https://github.com/FLASH911) ([#610](https://github.com/hyprlab/hylki/pull/610), [#611](https://github.com/hyprlab/hylki/pull/611)):
  the crash in Add to Calendar on a long non-Latin invitation title, the
  composer menu entries left in the system's language, the Russian
  translation completed, Insert Template in the composer, several names on
  one send-as address, and a sender name for each signature.
- [**reqhald**](https://github.com/reqhald) ([#665](https://github.com/hyprlab/hylki/pull/665)):
  the composer drawn without flicker or garbled text on the NVIDIA driver.
- [**Peter Hagen**](https://github.com/PeterHagen) ([#664](https://github.com/hyprlab/hylki/pull/664),
  [#663](https://github.com/hyprlab/hylki/pull/663), [#797](https://github.com/hyprlab/hylki/pull/797)):
  shared mailboxes nested under their Shared and user rows in the Folders
  tree, address book names shown whole in their dropdowns, the keyboard
  handed back to the message list after a sidebar pick, and a click below
  the messages that clears the selection.
- [**José Miguel Sarasola**](https://github.com/alosarjos) ([#694](https://github.com/hyprlab/hylki/issues/694),
  [#695](https://github.com/hyprlab/hylki/pull/695), [#696](https://github.com/hyprlab/hylki/issues/696),
  [#697](https://github.com/hyprlab/hylki/pull/697), [#698](https://github.com/hyprlab/hylki/pull/698)):
  Start at login and the Background Apps status, after the portal calls behind
  them went out with the wrong argument types, and the calendars of the date
  filter and the Snooze and Send Later picker drawn like the rest of their
  popover or dialog.
- [**BastianC**](https://github.com/bastiancolpaert) ([#702](https://github.com/hyprlab/hylki/pull/702),
  [#704](https://github.com/hyprlab/hylki/pull/704)): the buttons a message
  row shows on hover, and the Dutch translation.
- [**Adrià**](https://github.com/adriadam10) ([#705](https://github.com/hyprlab/hylki/pull/705),
  [#711](https://github.com/hyprlab/hylki/pull/711),
  [#712](https://github.com/hyprlab/hylki/pull/712),
  [#713](https://github.com/hyprlab/hylki/pull/713)): signing outgoing mail
  with S/MIME through gpgsm, keeping a folded composer inside a narrow
  reader, fitting wide mail to the reader, and showing a picture in a
  message in the preview on a click.
- [**Slomo**](https://github.com/Slomo17) ([#723](https://github.com/hyprlab/hylki/issues/723),
  [#733](https://github.com/hyprlab/hylki/pull/733)): verification codes in
  new mail, offered for copying from the notification and above the message.
- [**Jeremy Langer**](https://github.com/jeremylanger) ([#737](https://github.com/hyprlab/hylki/pull/737)):
  an idle cache that no longer writes to disk, after finding where the writes
  went.
- [**lancelee25**](https://github.com/lancelee25) ([#735](https://github.com/hyprlab/hylki/pull/735), [#736](https://github.com/hyprlab/hylki/pull/736), [#764](https://github.com/hyprlab/hylki/pull/764)):
  NetEase accounts that open their folders, Trash, Archive, Junk and folders
  of your own on a POP3 account, and the Simplified Chinese translation.
- [**inryoku**](https://github.com/yukionr) ([#799](https://github.com/hyprlab/hylki/pull/799),
  [#796](https://github.com/hyprlab/hylki/pull/796), [#795](https://github.com/hyprlab/hylki/pull/795),
  [#833](https://github.com/hyprlab/hylki/pull/833), [#854](https://github.com/hyprlab/hylki/pull/854),
  [#855](https://github.com/hyprlab/hylki/pull/855), [#856](https://github.com/hyprlab/hylki/pull/856),
  [#867](https://github.com/hyprlab/hylki/pull/867), [#868](https://github.com/hyprlab/hylki/pull/868),
  [#869](https://github.com/hyprlab/hylki/pull/869), [#866](https://github.com/hyprlab/hylki/pull/866),
  [#881](https://github.com/hyprlab/hylki/pull/881), [#891](https://github.com/hyprlab/hylki/pull/891)):
  previews that open with dashes kept at startup, task dates kept on the
  day picked in the panel's time zone, month view clicks kept to the date
  and the count, every cached inbox shown at once at launch, old downloads
  removed when a limit is set, big folders synced much faster, senders
  verified when a mailing service signed too, no forgery warning for a broken
  DMARC record, unrelated senders under one suffix told apart, the
  guide to the sender badge, the "or" between shortcuts in every language, a
  sidebar whose text no longer flashes when an account reconnects, and the
  Japanese translation.
- [**Gabriele Monaco**](https://github.com/glemco) ([#834](https://github.com/hyprlab/hylki/pull/834), [#837](https://github.com/hyprlab/hylki/pull/837),
  [#850](https://github.com/hyprlab/hylki/pull/850), [#857](https://github.com/hyprlab/hylki/pull/857),
  [#864](https://github.com/hyprlab/hylki/pull/864)):
  Ctrl+T for conversation grouping, with the open message kept in view, mail
  marked read as it goes to Trash, people's names kept in replies and in the
  reader, the next messages kept in sight when moving through the list by
  keyboard, and a review of the Italian translation.
- [**Guillaume Fourrier**](https://github.com/EkilDeew) ([#839](https://github.com/hyprlab/hylki/pull/839)):
  a keychain of Hylki's own for its passwords and sign-in tokens.
- [**Edwin Krisnha**](https://github.com/edwinkrisnha) ([#872](https://github.com/hyprlab/hylki/pull/872)):
  a crash found and stopped when every display goes away on Wayland.
- [**Mohammad Madine**](https://github.com/madmoh) ([#903](https://github.com/hyprlab/hylki/pull/903),
  [#904](https://github.com/hyprlab/hylki/pull/904),
  [#905](https://github.com/hyprlab/hylki/pull/905),
  [#906](https://github.com/hyprlab/hylki/pull/906),
  [#908](https://github.com/hyprlab/hylki/pull/908)):
  a search that no longer finds a message by the words of a deleted one, the
  true size of downloaded mail, with its space freed when it is removed, old
  mail that is no longer downloaded again after that, one download for a
  message and its attachments, and a search that finds words in languages
  written without spaces.
- [**Pascal Garber**](https://github.com/JumpLink) ([#924](https://github.com/hyprlab/hylki/pull/924),
  [#925](https://github.com/hyprlab/hylki/pull/925),
  [#926](https://github.com/hyprlab/hylki/pull/926),
  [#927](https://github.com/hyprlab/hylki/pull/927),
  [#928](https://github.com/hyprlab/hylki/pull/928),
  [#929](https://github.com/hyprlab/hylki/pull/929),
  [#934](https://github.com/hyprlab/hylki/pull/934)):
  a new message that shows on a phone and keeps what is typed in it, messages
  that fit its width, Send kept on screen in a narrow composer, a welcome wizard
  for a narrow screen, and a window and a reader that fit a phone at large text.

## Reports, design and ideas

Not every contribution is code.

Thanks to
[**p-mitana**](https://github.com/p-mitana) for a thorough round of design
feedback (reader, composer and GNOME-HIG suggestions, and a string of sharp
bug reports) that shaped the 1.15 releases; to
[**7system7**](https://github.com/7system7) for the HTML-signature and `mid:`
link requests and [**EmmanuelP**](https://github.com/EmmanuelP) for tracking
down the deletes that failed on Zimbra, both in 1.22; to
[**7system7**](https://github.com/7system7) again for Send Later and cloud
attachments, [**yioannides**](https://github.com/yioannides) for Empty Trash,
the reply-panel fields and the single-message card, and
[**EmmanuelP**](https://github.com/EmmanuelP) for the quote-folding and
Quote-button reports, all in 1.25; to
[**yioannides**](https://github.com/yioannides) for the sidebar
consolidation proposal, picture avatars and the reply-target and menu
reports, [**7system7**](https://github.com/7system7) for the preview
charset and tag-refresh reports, [**Peter Weiss**](https://github.com/peterweissdk)
for the Move To button and [**frenchy82**](https://github.com/frenchy82) for
Not Spam, all in 1.27; to [**yioannides**](https://github.com/yioannides)
for the Inboxes and notification report, [**Peter Weiss**](https://github.com/peterweissdk)
for conversation moves, [**taprobane99**](https://github.com/taprobane99)
for the clock-format report and [**somePaulo**](https://github.com/somepaulo)
for the language chooser, plain-text composing and monospace requests,
all in 1.28; to [**EmmanuelP**](https://github.com/EmmanuelP) for the
undo and sent-copy requests, [**yioannides**](https://github.com/yioannides)
for the recipient-rule report, [**7system7**](https://github.com/7system7)
for the links report and [**frenchy82**](https://github.com/frenchy82) for the
French update, all in 1.32; to [**p-mitana**](https://github.com/p-mitana)
for the reply-target, thread-selection, reply-placement and per-message
attachment reports, with [**yioannides**](https://github.com/yioannides)
weighing in, all in 1.33; and to [**EmmanuelP**](https://github.com/EmmanuelP)
for the meeting-invitations request and
[**yioannides**](https://github.com/yioannides) for the repository cleanup
([#230](https://github.com/hyprlab/hylki/issues/230)) this documentation
follows, both in 1.36; to [**Romain Ferrali**](https://github.com/rferrali)
for the Ctrl+Enter, signature placement, hidden folders and forwarded
attachments requests, [**aia832003**](https://github.com/aia832003) for the
unified-inbox conversation report and
[**7system7**](https://github.com/7system7) for the file-only preview
report, all in 1.38; and to everyone who files issues and ideas.

## Translations

Every language Hylki speaks was given to it by somebody:

- **Catalan:** [jolupa](https://github.com/jolupa)
- **Czech:** [Radomil Martinec](https://github.com/radomilcz)
- **Danish:** [Anders](https://github.com/aoedk)
- **Dutch:** [BastianC](https://github.com/bastiancolpaert)
- **French:** [frenchy82](https://github.com/frenchy82)
- **German:** [Christian Lauinger](https://github.com/ChrisLauinger77) and
  [Samuel Edlmeier](https://github.com/samuel-edlmeier)
- **Greek:** [Yiannis Ioannides](https://github.com/yioannides), with the bulk
  of one round's strings generated by [somePaulo](https://github.com/somepaulo)
- **Hungarian:** [Laszlo Lang](https://github.com/7system7)
- **Italian:** [Jimmy](https://github.com/amivaleo) and
  [Gabriele Monaco](https://github.com/glemco)
- **Japanese:** [inryoku](https://github.com/yukionr)
- **Polish:** [Tomasz Bojanowski](https://github.com/TomaszBojanowski)
- **Portuguese (Portugal and Brazil):** [Paulo Fino](https://github.com/somepaulo),
  with Brazilian Portuguese strings from [Jeferson Araujo](https://github.com/jepharaujo)
  and [Sobeitnow](https://github.com/sobeitnow0)
- **Russian:** [Ilya Semenkovich](https://github.com/iliasen) and
  [FLASH911](https://github.com/FLASH911)
- **Simplified Chinese:** [lancelee25](https://github.com/lancelee25) and
  [Leo Huo](https://github.com/lanbinleo)
- **Spanish:** [Daniel Miguel](https://github.com/danielmigueltejedor) and
  [Miguel Angel Nieto](https://github.com/miguelangelnieto)
- **Turkish:** [f4646](https://github.com/f4646)

Adding or updating one is the easiest way in: see [po/README.md](../po/README.md).

## Packaging

- [**bennypowers**](https://github.com/bennypowers): the Gentoo ebuild, in
  [his overlay](https://github.com/bennypowers/gentoo-overlay).
- [**clementpoiret**](https://github.com/clementpoiret): the NixOS flake, in
  [hylki-flake](https://github.com/clementpoiret/hylki-flake).

## Third-party work

The brand marks, sender logos, new-mail sounds and appearance themes Hylki
bundles, and the verification code detection adapted from shiquda's
[Vericode](https://github.com/shiquda/thunderbird-vericode), are listed with
their sources and licences in [LICENSE.md](LICENSE.md).
