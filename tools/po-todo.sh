#!/usr/bin/env bash
# Small files for translators: only the strings a language still needs, in
# batches, so nobody has to work through a whole po/<lang>.po for a few of them.
#
#   tools/po-todo.sh                      # rewrite po/todo/<lang>-<n>.po
#   tools/po-todo.sh merge el-1.po ...    # put filled-in files into po/<lang>.po
#
# tools/update-pot.sh runs the first form, so the batches follow the source.
# Merging takes a whole <lang>.po too. The language comes from the file name,
# which may end in .po.txt: GitHub attaches nothing that ends in .po.
set -euo pipefail

BATCH=100
invoked_from=$PWD
usage="usage: tools/po-todo.sh [merge <file>...]"
cd "$(dirname "$0")/.."
pot=$(ls po/*.pot 2>/dev/null || true)
[ -f "$pot" ] || { echo "po/ needs exactly one template (.pot)" >&2; exit 1; }
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT

# gettext separates entries with a blank line, and the header is the first one.
header() { awk 'BEGIN { RS = "" } NR == 1' "$1"; }
entries() { awk 'BEGIN { RS = ""; ORS = "\n\n" } NR > 1' "$1"; }
count() { awk 'BEGIN { RS = "" } NR > 1 { n++ } END { print n + 0 }' "$1"; }

write_todo() { # lang
  local lang=$1
  rm -f "po/todo/$lang"-[0-9]*.po
  # Through the template, so a string marked fuzzy is asked for again, blank.
  # --force-po: a language with nothing done yet still gets its (empty) file.
  msgattrib --force-po --translated --no-fuzzy --no-obsolete "po/$lang.po" -o "$tmp/done.po"
  msgmerge --quiet --no-fuzzy-matching "$tmp/done.po" "$pot" -o "$tmp/all.po"
  rm -f "$tmp/todo.po"
  msgattrib --untranslated --no-obsolete --no-wrap "$tmp/all.po" -o "$tmp/todo.po"
  [ -s "$tmp/todo.po" ] || return 0
  mkdir -p po/todo
  awk -v size="$BATCH" -v base="po/todo/$lang-" '
    BEGIN { RS = "" }
    NR == 1 { header = $0; next }
    (NR - 2) % size == 0 {
      if (out) close(out)
      out = base (++n) ".po"
      print header > out
    }
    { print "\n" $0 > out }' "$tmp/todo.po"
}

merge() { # file
  local file=$1 name lang main
  name=$(basename "$file")
  [ -f "$file" ] || { echo "$name: no such file" >&2; return 1; }
  lang=$(sed -nE 's/^([a-z]{2,3}(_[A-Z]{2})?)([^A-Za-z_].*)?\.po(\.txt)?$/\1/p' <<<"$name")
  main="po/$lang.po"
  if [ -z "$lang" ] || [ ! -e "$main" ]; then
    echo "$name: no such language in po/; name it <lang>.po or <lang>-<n>.po" >&2
    return 1
  fi

  # A header is easily lost on the way through another tool.
  if grep -q '^"Content-Type:' "$file"; then
    cat "$file" > "$tmp/in.po"
  else
    { header "$main"; echo; cat "$file"; } > "$tmp/in.po"
  fi
  rm -f "$tmp/filled.po"
  msgconv --to-code=UTF-8 "$tmp/in.po" \
    | msgattrib --translated --no-fuzzy --no-obsolete -o "$tmp/filled.po"
  if [ ! -s "$tmp/filled.po" ] || [ "$(count "$tmp/filled.po")" = 0 ]; then
    echo "$name: nothing is translated in it" >&2
    return 1
  fi

  # Theirs first: a blank never replaces a translation, a correction does.
  { header "$main"; echo; entries "$tmp/filled.po"; } > "$tmp/theirs.po"
  msgcat --use-first "$tmp/theirs.po" "$main" -o "$tmp/both.po"
  msgmerge --quiet --no-fuzzy-matching "$tmp/both.po" "$pot" -o "$tmp/merged.po"
  msgattrib --no-fuzzy --no-obsolete "$tmp/merged.po" -o "$tmp/new.po"
  # Again, so that a guess dropped above is an empty slot and not a gap.
  msgmerge --quiet --no-fuzzy-matching "$tmp/new.po" "$pot" -o "$tmp/merged.po"
  msgfmt --check -o /dev/null "$tmp/merged.po"

  # A string whose English was altered on the way matches nothing.
  msgmerge --quiet --no-fuzzy-matching "$tmp/theirs.po" "$pot" -o "$tmp/theirs-now.po"
  rm -f "$tmp/unknown.po"
  msgattrib --only-obsolete --no-wrap "$tmp/theirs-now.po" -o "$tmp/unknown.po"
  local unknown=0
  if [ -s "$tmp/unknown.po" ]; then
    unknown=$(grep -c '^#~ msgid ' "$tmp/unknown.po" || true)
  fi

  cat "$tmp/merged.po" > "$main"
  write_todo "$lang"
  echo "==> $name: $(($(count "$tmp/filled.po") - unknown)) translated, now in $main"
  if [ "$unknown" != 0 ]; then
    echo "    $unknown not in the app, left out (removed since, or the English was changed):"
    grep '^#~ msgid ' "$tmp/unknown.po" | sed 's/^#~ msgid /      /'
  fi
  echo "    $(msgfmt --statistics -o /dev/null "$main" 2>&1)"
}

case "${1:-}" in
  "")
    for po in po/*.po; do
      [ -e "$po" ] || continue
      write_todo "$(basename "$po" .po)"
    done
    ;;
  merge)
    shift
    [ $# -gt 0 ] || { echo "$usage" >&2; exit 2; }
    for file in "$@"; do
      case "$file" in /*) ;; *) file="$invoked_from/$file" ;; esac
      merge "$file"
    done
    ;;
  *)
    echo "$usage" >&2
    exit 2
    ;;
esac
