#!/bin/sh
# The bundled-file part of THIRD-PARTY-LICENSES.html (issue #9): copies the crate list that cargo-about wrote (from
# .github/licences/about.hbs) to the output and puts, where it holds the line `<!-- bundled-files -->`, every licence file NOTICE
# names for the files Headla bundles (fonts, icons, the self-test's vendored script, the password lists), escaped
# for HTML. It fails, and writes nothing, when NOTICE names a licence file that is missing, when it names none, or
# when the crate list holds the marker line not exactly once. third-party-licenses.sh runs it;
# crates/arch/tests/third_party.rs runs it on a planted repository.
#
#   sh .github/scripts/bundled-licences.sh <crate list> <output file>
set -eu
cd "$(dirname "$0")/../.."
crates=$1
out=$2
marker="<!-- bundled-files -->"

count=$(grep -cxF "$marker" "$crates" || true)
[ "$count" -eq 1 ] || { echo "about.hbs must hold the line $marker once; $crates holds it $count times" >&2; exit 1; }

bundled="$out.bundled"
trap 'rm -f "$bundled"' EXIT
: > "$bundled"
# A word that starts with `/` is an address the server answers on (/admin/lucide/LICENSE.txt), not a path.
for path in $(grep -oE '(^|[[:space:](])(admin|crates)/[A-Za-z0-9_./-]+' NOTICE | sed 's/^[[:space:](]//; s/[.:,;]*$//' | sort -u); do
  case "$(basename "$path" | tr '[:lower:]' '[:upper:]')" in
    LICENSE* | LICENCE* | COPYING* | OFL*) ;;
    *) continue ;;
  esac
  [ -f "$path" ] || { echo "NOTICE names $path, which is missing" >&2; exit 1; }
  {
    printf '<h3>%s</h3>\n<pre>' "$path"
    sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g' "$path"
    printf '</pre>\n'
  } >> "$bundled"
done
[ -s "$bundled" ] || { echo "NOTICE names no licence file" >&2; exit 1; }

awk -v list="$bundled" -v marker="$marker" '
  $0 == marker { while ((getline line < list) > 0) print line; next }
  { print }
' "$crates" > "$out"
