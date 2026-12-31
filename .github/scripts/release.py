#!/usr/bin/env python3
"""The steps of a release that are more than one command (issue #7); `.github/workflows/release.yml` runs them, and
`crates/arch/tests/release_script.rs` runs them on planted trees. Only the standard library, so it runs on every runner.

    python3 .github/scripts/release.py check-tag v1.2.3                  # exit 1 unless the tag is v + the workspace version
    python3 .github/scripts/release.py notes 1.2.3                       # the section of 1.2.3 in CHANGELOG.md (nothing when none)
    python3 .github/scripts/release.py package BIN TARGET VERSION DIR    # pack BIN with the licence files; prints the archive
    python3 .github/scripts/release.py checksums DIR                     # write DIR/SHA256SUMS for every file in DIR
    python3 .github/scripts/release.py channel 1.2.3 TAGS                # latest, older or prerelease (TAGS: one tag a line)
"""
import gzip
import hashlib
import io
import os
import re
import sys
import tarfile
import time
import zipfile

VERSION = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$")
TARGET = re.compile(r"^[a-z0-9_]+(?:-[a-z0-9_]+){2,3}$")
EXTRAS = ["LICENSE.md", "NOTICE", "README.md"]
SUMS = "SHA256SUMS"


def fail(message):
    print(message, file=sys.stderr)
    sys.exit(1)


def workspace_version():
    """The `version` of `[workspace.package]` in ./Cargo.toml (Python 3.10 on Ubuntu 22.04 has no tomllib)."""
    with open("Cargo.toml", encoding="utf-8") as f:
        text = f.read()
    section = text.split("[workspace.package]", 1)[1].split("\n[", 1)[0] if "[workspace.package]" in text else ""
    match = re.search(r'^version\s*=\s*"([^"]+)"', section, re.M)
    if not match:
        fail("Cargo.toml has no version in [workspace.package]")
    return match.group(1)


def check_tag(tag):
    version = workspace_version()
    if tag != "v" + version:
        fail("the tag %s does not name the workspace version %s: tag v%s, or change the version first" % (tag, version, version))


def notes(version):
    """The lines under `## [version]` (or `## version`) of CHANGELOG.md, up to the next `## ` heading."""
    with open("CHANGELOG.md", encoding="utf-8") as f:
        lines = f.read().split("\n")
    heading = re.compile(r"^## \[?%s\]?(?:\s|$)" % re.escape(version))
    start = next((i for i, line in enumerate(lines) if heading.match(line)), None)
    if start is None:
        return ""
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("## ")), len(lines))
    body = "\n".join(lines[start + 1:end]).strip("\n")
    return body + "\n" if body else ""


def add_tar(archive, path, name, mode, mtime):
    with open(path, "rb") as f:
        data = f.read()
    info = tarfile.TarInfo(name)
    info.size, info.mode, info.mtime = len(data), mode, mtime
    archive.addfile(info, io.BytesIO(data))


def add_zip(archive, path, name, mode, mtime):
    info = zipfile.ZipInfo(name, date_time=max((1980, 1, 1, 0, 0, 0), tuple(time.gmtime(mtime))[:6]))
    info.external_attr = (0o100000 | mode) << 16
    info.compress_type = zipfile.ZIP_DEFLATED
    with open(path, "rb") as f:
        archive.writestr(info, f.read())


def write_tar_gz(path, files, folder, mtime):
    """The tar is made first and compressed on its own, because `tarfile`'s `w:gz` writes the current time into the gzip header."""
    tar = io.BytesIO()
    with tarfile.open(fileobj=tar, mode="w", format=tarfile.PAX_FORMAT) as archive:
        for src, name, mode in files:
            add_tar(archive, src, folder + "/" + name, mode, mtime)
    with open(path, "wb") as out, gzip.GzipFile(filename="", fileobj=out, mode="wb", mtime=mtime) as packed:
        packed.write(tar.getbuffer())


def package(binary, target, version, out):
    """`headla-<version>-<target>.tar.gz` (`.zip` for Windows) in `out`: a folder of that name with the binary and the licence files."""
    if not TARGET.match(target):
        fail("%s is not a target triple" % target)
    if not VERSION.match(version):
        fail("%s is not a version" % version)
    if not os.path.isfile(binary):
        fail("%s: no such binary (was it built?)" % binary)
    folder = "headla-%s-%s" % (version, target)
    zipped = "windows" in target
    path = os.path.join(out, folder + (".zip" if zipped else ".tar.gz"))
    os.makedirs(out, exist_ok=True)
    # The same input gives the same archive: the time of the release commit when the workflow gives it.
    mtime = int(os.environ.get("SOURCE_DATE_EPOCH", "315532800"))
    files = [(binary, os.path.basename(binary), 0o755)] + [(e, e, 0o644) for e in EXTRAS]
    if zipped:
        with zipfile.ZipFile(path, "w") as archive:
            for src, name, mode in files:
                add_zip(archive, src, folder + "/" + name, mode, mtime)
    else:
        write_tar_gz(path, files, folder, mtime)
    print(path.replace(os.sep, "/"))


def checksums(folder):
    """`SHA256SUMS` in `folder`: `<hex>  <name>` for every other file, by name, as `sha256sum -c` reads it."""
    lines = []
    for name in sorted(os.listdir(folder)):
        path = os.path.join(folder, name)
        if name == SUMS or not os.path.isfile(path):
            continue
        digest = hashlib.sha256()
        with open(path, "rb") as f:
            for block in iter(lambda: f.read(1 << 20), b""):
                digest.update(block)
        lines.append("%s  %s\n" % (digest.hexdigest(), name))
    with open(os.path.join(folder, SUMS), "w", encoding="utf-8", newline="\n") as f:
        f.writelines(lines)


def release_key(version):
    """The numbers of a released version (`1.10.0` -> (1, 10, 0)); None for a pre-release or anything else."""
    if not VERSION.match(version) or "-" in version:
        return None
    return tuple(int(n) for n in version.split("."))


def channel(version, tags_file):
    """`prerelease` for a pre-release; `latest` when no released tag is higher; `older` for a patch on an older line."""
    if not VERSION.match(version):
        fail("%s is not a version" % version)
    if "-" in version:
        print("prerelease")
        return
    with open(tags_file, encoding="utf-8") as f:
        released = [release_key(t.strip()[1:]) for t in f if t.strip().startswith("v")]
    highest = max([k for k in released if k is not None], default=None)
    print("latest" if highest is None or release_key(version) >= highest else "older")


def main(args):
    commands = {"check-tag": (check_tag, 1), "notes": (lambda v: sys.stdout.write(notes(v)), 1), "package": (package, 4), "checksums": (checksums, 1),
                "channel": (channel, 2)}
    if not args or args[0] not in commands or len(args) != commands[args[0]][1] + 1:
        fail(__doc__)
    commands[args[0]][0](*args[1:])


if __name__ == "__main__":
    main(sys.argv[1:])
