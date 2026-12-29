# MegaMail

MegaMail is a Linux-first native email client: a history-preserving
[Hylki](https://github.com/hyprlab/hylki) fork using
[GPUI Kit](https://github.com/longbridge/gpui-kit) and the visual language of
[Zeron](https://github.com/zeronsh/zeron).

The original Hylki GTK application and full Git history remain at the
repository root. The native client lives in `apps/megamail`; its `megamail-core`
library exposes shared Hylki Rust modules while keeping MegaMail account,
cache, and keyring paths separate. MegaMail does not automatically read or
import an existing Hylki profile.

The client connects Gmail with an app password and other IMAP mailboxes through
provider discovery or manually entered IMAP and SMTP settings. The mailbox can
open in a Unified Inbox that combines bounded Inbox pages from configured
accounts, or browse one account and folder at a time. Each account is paged and
reported independently; a partial failure leaves successful account results
visible with a warning. Message identity stays scoped to its account and
folder so identical IMAP UIDs cannot collide.

Conversation grouping follows message reference headers across folders and
includes Sent copies. It does not guess from matching subjects. Reply rows can
be expanded in the list, and the conversation reader orders messages
chronologically. Related-message lookup is bounded to 128 candidate headers
across at most 8 folders, with an ancestor walk capped at 24 references and
partial warnings; a conversation is not guaranteed to include every older or
newer reply. Settings control conversation grouping, Regular or Compact
density, whether Unified Inbox opens by default, quote hiding, and reduced
motion.

Search and the All, Unread, Starred, and Attachments filters operate on headers
already loaded in the active account/folder or Unified Inbox view; they do not
search the full server history or message bodies. Read/unread, star, and trash
actions target an individual account-scoped message through its real mail
worker. Direct-account SMTP can use password authentication, a separate SMTP
username and password, or no SMTP login. Failed or offline direct-account
sends can be retained in the durable Outbox for retry or discard. Imported
Thunderbird accounts keep queued messages under Thunderbird's management;
MegaMail has no native retry/discard controls for that path.
The conversation reader preserves native semantic formatting from sanitized
HTML: headings, emphasis, lists, quoted replies, code, and data tables.
Paragraphs follow their writing direction, long content wraps within the pane,
and each formatted message has a plain-text view. Sender CSS and remote
resources are removed. When quote hiding is enabled, it collapses only a trailing quoted
block and keeps that text available to restore. Reply and Reply All use the
active account and remove the user's own addresses and aliases from recipients.
Extracted validated HTTP(S) links and attachments stay in separate panels and
require explicit open, download, or save actions. Remote content is not loaded
automatically. Rich HTML composition, inline reply, all-folder/body search,
and bulk triage are not ported.

The native **Settings** view also manages saved accounts and mail display
preferences. The legacy [Hylki shortcut reference](docs/KEYBOARD_SHORTCUTS.md)
applies to the GTK app.

### Reading

HTML mail opens in its **Original** layout inside the reader: the sender's
HTML and CSS are laid out by [Blitz](https://github.com/DioxusLabs/blitz)
(Firefox's Stylo CSS engine, Taffy layout, Parley text) and painted on the
CPU off the UI thread. There is no script engine in this path, inline `cid:`
images are shown, and remote images stay blocked until **Load images** is
chosen for that message. In a dark theme, mail without its own dark styles is
recoloured in CIELAB (light backgrounds darkened, low-contrast text
lightened); **Sender's colors** shows it untouched. Designs wider than the
pane shrink to fit. **Clean** (structure only, in your theme) and **Text**
(html2text) are one key away: V cycles the three. The arrow button still
opens the separate browser-engine window.

Quoted history is folded in every mode using client markers (Gmail, Apple
Mail, Outlook web and desktop, Thunderbird, Yahoo, Proton, Zoho) and
localized "wrote:" lines; forwards stay visible.

Search matches senders, subjects and the visible text of downloaded mail
through an SQLite FTS5 index (word prefixes, case- and accent-insensitive;
signed or encrypted bodies are never indexed). `body:` keeps exact matching.

PDF attachments preview their first page inline (hayro, pure Rust).

### Keyboard-first

MegaMail is driven Superhuman-style from the message list. **Ctrl+K** opens a
command palette listing every command with its key.

| Key | Action | Key | Action |
|---|---|---|---|
| J / K | Next / previous | E | Done (archive) and move on |
| R | Reply | # or Delete | Trash and move on |
| A | Reply all | S | Star / unstar |
| F | Forward | U | Read / unread |
| V | Original / Clean / Text | ? | All commands |
| C | Compose | / | Search |
| G I / G S / G T / G D / G E | Inbox / Starred / Sent / Drafts / Archive | Esc | Back to the list |
| Ctrl+B | Folders sidebar | Ctrl+, | Settings |

Ctrl+N, Ctrl+R, Ctrl+Shift+R, Ctrl+F, Ctrl+Shift+L and F5 keep working.

### Grouping, replies and Catch-up

Choose **Group** and **Latest** to order senders or email types by their latest
matching conversation. Click a group to read its newest member. Use the
chevron to expand the list or the arrows in the reader to browse the group.
**Focus** hides the list.

Reply follows the expanded message and its Reply-To header. Verify unexpected
addresses before sending. **Original included** controls the quoted message.
Use Ctrl+B, Ctrl+I and Ctrl+U in the editor, **Recipient view** to inspect the
rendered message, and **Pop out** for a resizable window. In Recipient view,
select a unique phrase from your reply and type or format to continue in the
editor. For repeated text, raw HTML and campaign previews, use **Edit**.
Closing an edited
draft parks it in **Review Queue**. Undo during the countdown restores it.
The queue is local and holds up to 50 drafts or 2 MiB in total.

**Catch-up** organizes actions, deadlines, waiting and finance from loaded mail.
Check amounts against source documents before relying on the totals. Reviewed
and Paid are independent. Subscription requests and moving existing mail
are separate actions. A queued request still awaits delivery.

### Agents (MCP)

`megamail mcp` runs a [Model Context Protocol](https://modelcontextprotocol.io)
server on stdio using the desktop accounts and cache. Use `--read-only` to
disable mail changes. Restart the MCP process after upgrading the binary.

- Use `peek_message` to inspect without marking read. Search with
  `search_messages`, specifying `folder`, `all_folders` or `local_cache` as
  the scope. Check coverage and follow the returned cursor. Missing cached
  bodies or inaccessible folders can leave gaps. Enable `allow_typos` for
  ordinary words. Addresses, IDs and quoted phrases stay exact.
- Use `prepare_reply` to open a quoted reply in the local review queue.
  **Behavior change** — `reply` now saves to Drafts by default. Set
  `draft=false` only for an authorized send. A redirected or unverified
  recipient requires `confirm_to`. Reply All with copies requires `confirm_cc`.
- Use `save_template`, `render_template` and `stage_template_draft` for
  reusable messages. `replay_draft_automation` previews matches by default.
  Setting `apply=true` creates review drafts and sends nothing.
- Interrupted campaigns reopen paused. Reconcile unconfirmed deliveries
  against Sent and the outbox before contacting those recipients again.

```sh
claude mcp add megamail -s user -- megamail mcp
```

For Claude Desktop, add to `claude_desktop_config.json`:

```json
{ "mcpServers": { "megamail": { "command": "megamail", "args": ["mcp"] } } }
```

For existing Thunderbird setups, **Find mail accounts** discovers real IMAP
mailboxes in standard Linux Thunderbird profiles. The import picker groups
them by profile, preselects valid email accounts, and offers **Import all
selected**; connection results are reported per mailbox. The implementation
starts an installed Thunderbird 153+ binary in a private
headless profile and uses a bundled MailExtension over a local Unix socket.
The source profile is not modified. MegaMail copies allowlisted preferences
and Thunderbird authentication-store files to a private profile; Thunderbird
handles those files, including any encrypted login data. MegaMail does not
decrypt, display, or log credentials. The original mail store, Local Folders,
and queued source Outbox items are not copied or automatically sent. A
primary-password prompt is not available in the headless runtime, so accounts
that need that unlock cannot be imported yet.

Imported account references survive rebuilds and restarts. The mailbox opens
while saved accounts reconnect; a failed connection offers **Reconnect saved
accounts** without importing again. Cached header pages load before network
refresh. Inbox refresh runs in the background every minute, and the refresh
button requests it immediately. Body and conversation requests run independently;
recently opened bodies use a bounded memory cache. A failed or timed-out body
request releases its loading state and offers retry.

A private, authorized probe using six existing Thunderbird IMAP accounts
authenticated all six, discovered their folders, and returned each account's
initial Inbox page (up to 100 messages) with parsed headers, bodies, and unread
metadata.
Source preference and credential-store stamps stayed unchanged; the probe sent
no provider-bound messages and requested no message-flag changes. This is evidence for
those account configurations, not a provider-wide compatibility guarantee.
A separate Thunderbird 157 headless loopback test exercised production
new-message and reply send branches, capturing the plain-text body, Reply-To,
Bcc only in the SMTP envelope, and exact binary attachment bytes. Draft save
created a draft in the isolated runtime's Local Folders without triggering
SMTP; this does not establish remote Drafts synchronization. No real-provider
send or delivery test was run.
Standalone Gmail setup remains available with an app password; no GNOME
Online Accounts or MegaMail-owned Google OAuth flow is provided.

Appearance follows Zeron's theme model: the standalone MIT theme crate is
copied from commit `0c4835d2b73aa632b7b4d626ee0826a25ec1c9b9` and supplies 19
built-in families with 30 variants. System mode follows the desktop appearance;
Light and Dark variants are selected independently. Accent and surface
overrides, imported-theme removal, and preference reset are available. Theme
imports accept VS Code JSON/JSONC theme files or extension `package.json`
files; they are normalized into MegaMail's model, not loaded as native Zeron
theme JSON.

The Appearance view also offers Aurora, Midnight, and Paper backgrounds plus
private custom wallpaper. Original, Dither, ASCII, Halftone, and Scanlines
work with built-in and custom backgrounds. Effect strength, wallpaper opacity,
and bottom fade range from 0–100%; blur is 0/10/16. Images are processed into
a static cache and crossfade over 240 ms. The window does not use Zeron's
renderer-specific backdrop blur or per-primitive edge fades.

```sh
cargo run --manifest-path apps/megamail/Cargo.toml --locked
```

See [Linux installation](docs/MEGAMAIL_INSTALL.md) and
[development setup](docs/MEGAMAIL_DEVELOPMENT.md). Running `cargo run` without
the manifest path still builds the original Hylki GTK application.

To inspect the desktop shell without configuring an account, run
`cargo run --manifest-path apps/megamail/Cargo.toml --locked -- --demo`.
Demo messages are fictional and demo mode disables sending, drafts, archive,
restore, and Outbox operations.

The captures in `docs/preview/` use fictional demo mail, contain no personal
mailbox data, and show the current release rather than a live provider session:
[dark](docs/preview/dark.png), [light](docs/preview/light.png),
[search](docs/preview/search.png), [conversation](docs/preview/conversation.png),
[compact](docs/preview/compact.png), [reader at a smaller size](docs/preview/reader-small.png),
and [appearance](docs/preview/appearance.png). Current implementation and
design decisions are documented in the [visual contract](DESIGN.md). See
the [validation report](docs/MEGAMAIL_VALIDATION.md) for the tested scope and
limits; it does not establish provider-wide compatibility.

## Research and direction

[The research index](docs/research/README.md) brings together seven
source-linked reports and a portable visual atlas. The Zeron work covers its
surface, type, spacing, state, hierarchy, materials, platform behavior, and
rendering techniques—not only its palette.

- [Zeron design system](docs/research/zeron.md), [hierarchy](docs/research/zeron-hierarchy.md),
  [materials/rendering](docs/research/zeron-materials.md), and [visual atlas](docs/research/design-atlas.html).
- [Hylki extraction seams](docs/research/hylki.md), [GPUI Kit APIs](docs/research/gpui-kit.md),
  [performance/privacy audit](docs/research/performance-security.md), and
  [account onboarding](docs/research/account-onboarding.md).
- [Implementation architecture](docs/MEGAMAIL_ARCHITECTURE.md), [visual contract](DESIGN.md),
  and [product scope](PRODUCT.md).

MegaMail translates Zeron's compact hierarchy, text roles, interaction washes,
and layered materials into the official GPUI Kit 0.7.1 shell. Its standalone
theme model is preserved from the pinned Zeron source, while wallpaper is
processed into a cached still image beneath theme-contrast-bounded pane tints.
MegaMail is a native desktop app; this repository makes no web or mobile
breakpoint promises.

Current work is focused on broadening provider coverage and verifying
failure recovery against real providers. Performance figures in the research
remain proposed targets until measured against realistic mailboxes.

## Upstream and license

Forked from Hylki commit `43f2d4665f01a1f0ef4474d719179b8e5b61471c`.
The preserved [upstream README](docs/HYLKI_UPSTREAM_README.md) and Hylki docs
explain the original application; its packaging and workflows still refer to
Hylki.

MegaMail retains Hylki's **AGPL-3.0-or-later** license. See [LICENSE](LICENSE),
[upstream asset licenses](docs/LICENSE.md), and [third-party notices](THIRD_PARTY_NOTICES.md)
for Zeron MIT and Geist SIL OFL attribution. GPUI Kit and its bundled assets
retain their respective licenses.
