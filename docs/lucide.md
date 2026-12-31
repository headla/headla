# The Lucide icon set

The admin ships the [Lucide](https://lucide.dev) icons (ISC licence; some derive from Feather, MIT; both
licences are in `admin/assets/lucide/LICENSE.txt`) as one file, `admin/assets/lucide/icons.json`. Like every
other dependency it is pinned exactly, and the pin is checked.

## What is pinned

| | |
|---|---|
| Release | Lucide 1.80.0 |
| Source | https://github.com/lucide-icons/lucide/archive/refs/tags/1.80.0.tar.gz |
| Commit | 164efbaf879fb29f55d88047efd49fc7725f53ab |
| Icons | 2119 |
| SHA-256 of `icons.json` | 2db2736b7ce0de204382857ecefed89ee6d82c05175e078acc9b470e856586b6 |

The same facts are in `admin/assets/lucide/VERSION` (the record the test reads) and in `NOTICE`. The
release was found by comparing the file with the published `lucide-static` packages: version 1.80.0 has
exactly the same 2119 icons with exactly the same shapes (1.79.0 lacks 15 of them and 1.81.0 has 5 more
and one fewer), and packing the 1.80.0 sources with the script below gives the file byte for byte.

## The check

`crates/server/tests/lucide_pin.rs` (`the_lucide_icon_set_is_the_recorded_release`) computes the SHA-256 of
`icons.json` and compares it with `VERSION`, counts the icons, and checks that `NOTICE` and this page name
the same version and checksum. A change to the file without a change to the record fails; a record that
disagrees with `NOTICE` or this page fails. The axe-core used by the self-test is pinned the same way
(`crates/check/src/axe.rs`).

## How the file is made

`.github/scripts/lucide-pack.py` packs the sources of a release:

    {"icons": {"<name>": ["<svg shapes>", "<keywords>", "<categories>"], ...}}

The shapes are the elements inside each icon's `<svg>`; the keywords are the first eight tags of the icon
(its `$group:` and `$extends:` markers expanded as Lucide's own build does), split into words, each word
once; the categories are the icon's categories. Names are sorted and the file has no white space, so the
same release always gives the same bytes.

## How to update

1. Pick the release (a version of `lucide-static` on npm is the same release number).
2. Download its source archive and unpack it. The folder is `lucide-<version>`:

       curl -L -o lucide.tar.gz https://github.com/lucide-icons/lucide/archive/refs/tags/<version>.tar.gz
       mkdir lucide-src && tar -xzf lucide.tar.gz -C lucide-src

3. Pack it over the file, and copy the licence if it changed:

       python3 .github/scripts/lucide-pack.py lucide-src/lucide-<version> admin/assets/lucide/icons.json
       diff lucide-src/lucide-<version>/LICENSE admin/assets/lucide/LICENSE.txt

4. Write the new record: the version, source address, commit (`git ls-remote https://github.com/lucide-icons/lucide
   refs/tags/<version>`), icon count and `shasum -a 256 admin/assets/lucide/icons.json` in
   `admin/assets/lucide/VERSION`, in `NOTICE` and in the table above.
5. Run `cargo test -p headla --test lucide_pin`, the admin tests (`cargo test -p headla-admin`), the whole
   gate of CONTRIBUTING and the self-test. A release can rename or remove an icon: search the admin for the
   icon names it uses, and compare the screenshots (`headla-check --compare`).
6. Update one thing per pull request, with a CHANGELOG note, as for any dependency.

## How the admin uses the icons

The admin has one icon system. Collections, status badges and the pickers draw an icon by name from the loaded
set (`Lucide`). The buttons, menus and the sidebar draw theirs at once with `icons::icon(name, size)`, from
the shapes of the icons they use, copied into `admin/src/components/icons/lucide/chrome.rs`; a test holds each
copy to `icons.json`. Nothing is drawn by hand except the logo, whose files are in
`admin/assets/brand/`. `crates/arch/tests/icons.rs` fails when an `icons.rs` or an `svg` element appears outside the icon
components, and when an icon name used in the admin or the demo content is not in the pinned set. A release that
renames or removes an icon shows up there.
