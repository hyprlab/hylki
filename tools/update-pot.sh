#!/usr/bin/env bash
# Regenerate the translation template (po/hylki.pot) from the source, and
# refresh every po/<lang>.po and the batches in po/todo against it.
#
# Strings reach the template through the helpers in src/i18n.rs — i18n(),
# i18n_c(), ni18n(), i18n_f(), ni18n_f() and i18n_noop() — extracted by xtr (the
# Rust-aware xgettext: `cargo install xtr`), plus the launcher and metainfo
# entries via xgettext. Translators never touch the source: they fill in
# po/todo/<lang>-<n>.po (Poedit, Gtranslator, or any editor) and send that back.
#
#   tools/update-pot.sh            # run after strings change, before a release
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT

cat > "$tmp/header.pot" <<'HDR'
# Translation template for Hylki.
# This file is distributed under the same license as the Hylki package.
#
msgid ""
msgstr ""
"Project-Id-Version: hylki\n"
"Report-Msgid-Bugs-To: https://github.com/hyprlab/hylki/issues\n"
"MIME-Version: 1.0\n"
"Content-Type: text/plain; charset=UTF-8\n"
"Content-Transfer-Encoding: 8bit\n"
"Plural-Forms: nplurals=2; plural=(n != 1);\n"
HDR
# Every source file, not only src/main.rs: xtr looks for a child module beside
# its parent file before looking in the parent's folder, so a child named like
# one of its parent's siblings (app/contacts.rs beside src/contacts.rs) would be
# read from the wrong file and its strings lost. main.rs first keeps the order.
xtr -k i18n -k i18n_c:1c,2 -k ni18n:1,2 -k i18n_f -k ni18n_f:1,2 -k i18n_noop \
    -o "$tmp/src.pot" src/main.rs $(find src -name '*.rs' | sort)
xgettext --from-code=UTF-8 --language=Desktop \
    -k --keyword=Name --keyword=GenericName --keyword=Comment --keyword=Keywords \
    -o "$tmp/desktop.pot" data/co.hyprlab.Hylki.desktop
# The metainfo's name, summary and description — not the release history,
# which nobody should have to translate.
sed '/<releases>/,/<\/releases>/d' data/co.hyprlab.Hylki.metainfo.xml > "$tmp/metainfo.xml.in"
xgettext --from-code=UTF-8 --its=/usr/share/gettext/its/metainfo.its \
    -o "$tmp/metainfo.pot" "$tmp/metainfo.xml.in"
msgcat --use-first --no-location "$tmp/header.pot" "$tmp/src.pot" "$tmp/desktop.pot" "$tmp/metainfo.pot" \
  | sed '/^"POT-Creation-Date/d' > po/hylki.pot

# No guesses from similar strings, and nothing kept once the app has dropped it:
# the app shows neither, and both make the files longer for translators. The
# history has a string that comes back.
for po in po/*.po; do
  [ -e "$po" ] || continue
  msgattrib --no-fuzzy --no-obsolete "$po" -o "$tmp/kept.po"
  msgmerge --quiet --no-fuzzy-matching "$tmp/kept.po" po/hylki.pot -o "$tmp/merged.po"
  msgattrib --no-obsolete "$tmp/merged.po" -o "$tmp/new.po"
  cat "$tmp/new.po" > "$po"
done
tools/po-todo.sh
echo "==> $(grep -c '^msgid ' po/hylki.pot) strings in po/hylki.pot"
