#!/usr/bin/env python3
"""Pack the Lucide icon set of one release into `admin/assets/lucide/icons.json`.

usage: lucide-pack.py LUCIDE_SOURCE_DIR OUT.json

LUCIDE_SOURCE_DIR is the unpacked source archive of the release named in
`admin/assets/lucide/VERSION` (https://github.com/lucide-icons/lucide/archive/refs/tags/<version>.tar.gz,
which unpacks to a folder `lucide-<version>`). The file is the one the admin loads:

    {"icons": {"<name>": ["<svg shapes>", "<keywords>", "<categories>"], ...}}

* the shapes are what sits inside the `<svg>` element of `icons/<name>.svg`, one element after the
  other, without white space between them;
* the keywords are the icon's `tags` (its `$group:` and `$extends:` markers expanded the way Lucide's
  own build does, first occurrence wins), the first eight of them, split into words, each word once;
* the categories are the icon's `categories`, separated by a space.

The output has no white space and sorted names, so the same release always gives the same bytes. See
`admin/assets/lucide/README.md` for how to update the set and which checks to run.
"""
import json
import re
import sys
from pathlib import Path

TAGS_KEPT = 8


def resolve(name, meta, groups, field, seen=()):
    """The values of `field` of an icon with the `$group:` and `$extends:` markers expanded."""
    if name in seen:
        raise ValueError(f"{name} extends itself")
    out = []
    for entry in meta[name].get(field, []):
        if entry.startswith("$extends:"):
            out += resolve(entry[len("$extends:"):], meta, groups, field, seen + (name,))
        elif entry.startswith("$group:"):
            out += groups[entry[len("$group:"):]]
        else:
            out.append(entry)
    return list(dict.fromkeys(out))


def shapes(svg):
    """The elements inside the `<svg>` element, written without white space between them."""
    inner = svg[svg.index(">") + 1 : svg.rindex("</svg>")]
    return "".join(re.sub(r"\s+/>", "/>", line.strip()) for line in inner.splitlines())


def keywords(tags):
    words = [w for tag in tags[:TAGS_KEPT] for w in tag.split()]
    return " ".join(dict.fromkeys(words))


def pack(source):
    icons = Path(source) / "icons"
    groups = {
        f.stem: json.loads(f.read_text())["tags"]
        for f in (Path(source) / "groups").glob("*.json")
    }
    meta = {f.stem: json.loads(f.read_text()) for f in icons.glob("*.json")}
    packed = {}
    for name in sorted(meta):
        tags = resolve(name, meta, groups, "tags")
        categories = resolve(name, meta, groups, "categories")
        svg = (icons / f"{name}.svg").read_text()
        packed[name] = [shapes(svg), keywords(tags), " ".join(categories)]
    return {"icons": packed}


def main(argv):
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    result = pack(argv[1])
    Path(argv[2]).write_text(json.dumps(result, separators=(",", ":"), ensure_ascii=False))
    print(f"{len(result['icons'])} icons written to {argv[2]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
