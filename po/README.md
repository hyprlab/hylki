# Translating Hylki

Hylki's interface text is translated with gettext. Everything a translator
needs is in this directory, on the `main` branch; no Rust knowledge is
required, and no source file has to be touched. Questions go in
[#155](https://github.com/hyprlab/hylki/issues/155).

## Updating a language

There is no need to work through the whole `<lang>.po`. The strings a language
still needs are in [`todo/`](todo), in files of at most 100: `todo/el-1.po`,
`todo/el-2.po` and so on. A language with no file there is complete.

1. Download any of your language's files from
   [`todo/`](https://github.com/hyprlab/hylki/tree/main/po/todo). One is
   enough: they don't depend on each other.
2. Fill in the empty `msgstr` lines, in Poedit, Gtranslator or a text editor.
   Leave the `msgid` lines as they are, since that is how a translation finds
   its string. See [What to keep](#what-to-keep).
3. Send back only that file, under the same name, as a pull request to `main`.
   No Git is needed: open the file on GitHub, choose the pencil, replace the
   text with yours and propose the change. It is merged into `<lang>.po` for
   you. Strings left empty are asked for again.

To correct a translation that is already there, edit `<lang>.po` itself.

## Adding a language

1. Create `<lang>.po` from the template, `hylki.pot`, where `<lang>` is the
   language code (`fr` for French, `pt_BR` for Brazilian Portuguese):

       msginit --locale=fr --input=hylki.pot --output=fr.po

   or open the template in Poedit or Gtranslator and save it as `fr.po`.
2. Translate as much as you like. An empty string shows in English, and the
   rest is split into files in `todo/` once the language is in.
3. Check it compiles: `msgfmt --check fr.po -o /dev/null`, or Validate in
   Poedit.
4. Send `fr.po` as a pull request to `main`, with the language code added to
   `LINGUAS` (one per line). You can also attach it to
   [#155](https://github.com/hyprlab/hylki/issues/155), renamed to
   `fr.po.txt` since GitHub accepts no `.po`.

## What to keep

- Keep the `{placeholders}` exactly as they are (they are filled in at
  runtime), but move them around freely to suit the language.
- Strings with two forms are plurals: give every form your language uses. That
  is one for some languages, and three or more for others.
- A string marked "fuzzy" or "needs work" is not used, and is asked for again.

## Trying a translation in the app

From a source checkout, with gettext installed:

    tools/po-todo.sh merge fr-1.po     # a file from todo/, into fr.po
    tools/build-locale.sh              # compiles po/*.po for a source-tree run
    LANG=fr_FR.UTF-8 ./target/debug/hylki

The app follows the desktop's language. Installs pick up translations
through their normal build: the Flatpak, the RPM, the Debian package and
`install.sh` all compile `po/*.po` into their `share/locale` and merge the
translated launcher and metainfo fields.

## For maintainers

`tools/update-pot.sh` regenerates `hylki.pot` from the source (through
`xtr`, the Rust-aware xgettext: `cargo install xtr`), then refreshes every
`.po` and the files in `todo/` against it. Run it whenever strings change and
before a release, so translators see the current set. A string whose English
changed is asked for again with an empty slot, and one the app no longer uses
is removed: the Git history has the old translation.

`tools/po-todo.sh merge el-1.po el-2.po` puts files a translator sent back into
`el.po` and takes those strings out of `todo/`. It accepts a whole `el.po` as
well, never replaces a translation with an empty one, and lists any string
that matches nothing in the app.

In the code, user-facing strings go through the helpers in `src/i18n.rs`:
`i18n("...")`, `ni18n` for plurals, `i18n_f` / `ni18n_f` for named
placeholders, and `i18n_noop` for tables of literals translated where they are
shown.
