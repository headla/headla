#!/usr/bin/env python3
"""Two numbers of the unchanged gate that a step which only moves code must not change.

  gate.py measure OUT.json          write the checksum of every migration and the size of the admin WASM
  gate.py compare MAIN.json BRANCH.json [--max-wasm-growth PERCENT]

`measure` reads `migrations/*.sql` and the release build of the admin
(`<target dir>/admin-wasm/wasm32-unknown-unknown/admin-wasm/headla_admin.wasm`, made by
`cargo build -p headla`; the target dir is CARGO_TARGET_DIR, else `target`). The size is the gzip
size at level 9, so it does not depend on how the file was written.

`compare` fails (exit 1) when a migration file was added, removed or changed, or when the compressed
WASM grew by more than PERCENT (default 2) against main. A shrink always passes. Exit 2: a file
cannot be read. Run `measure` on main and on the branch, then `compare`.
"""
import gzip
import hashlib
import json
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WASM = "admin-wasm/wasm32-unknown-unknown/admin-wasm/headla_admin.wasm"


def measure(out):
    migrations = {
        f.name: hashlib.sha256(f.read_bytes()).hexdigest()
        for f in sorted((ROOT / "migrations").glob("*.sql"))
    }
    wasm = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / WASM
    if not wasm.is_file():
        print(f"{wasm} is missing: build the admin first with `cargo build -p headla`", file=sys.stderr)
        return 2
    raw = wasm.read_bytes()
    result = {
        "migrations": migrations,
        "wasm_bytes": len(raw),
        "wasm_gzip_bytes": len(gzip.compress(raw, 9, mtime=0)),
    }
    Path(out).write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    print(f"{len(migrations)} migration(s), admin WASM {result['wasm_gzip_bytes']} bytes compressed")
    return 0


def problems(main, branch, max_growth):
    found = []
    for name in sorted(set(main["migrations"]) | set(branch["migrations"])):
        before, after = main["migrations"].get(name), branch["migrations"].get(name)
        if before != after:
            what = "was added" if before is None else "was removed" if after is None else "changed"
            found.append(f"migrations/{name} {what}")
    before, after = main["wasm_gzip_bytes"], branch["wasm_gzip_bytes"]
    growth = (after - before) * 100.0 / before if before else 0.0
    if growth > max_growth:
        found.append(f"admin WASM grew {growth:.2f} % ({before} to {after} bytes compressed), limit {max_growth} %")
    return found


def compare(main_file, branch_file, max_growth):
    try:
        main, branch = (json.loads(Path(f).read_text()) for f in (main_file, branch_file))
        found = problems(main, branch, max_growth)
    except (OSError, ValueError, KeyError) as e:
        print(f"cannot read the measurements: {e}", file=sys.stderr)
        return 2
    for line in found:
        print(line, file=sys.stderr)
    if not found:
        print(f"migrations unchanged; admin WASM {main['wasm_gzip_bytes']} to {branch['wasm_gzip_bytes']} bytes compressed (limit +{max_growth} %)")
    return 1 if found else 0


def main(argv):
    if len(argv) == 3 and argv[1] == "measure":
        return measure(argv[2])
    if len(argv) >= 4 and argv[1] == "compare":
        limit = 2.0
        if len(argv) == 6 and argv[4] == "--max-wasm-growth":
            limit = float(argv[5])
        elif len(argv) != 4:
            print(__doc__, file=sys.stderr)
            return 2
        return compare(argv[2], argv[3], limit)
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
