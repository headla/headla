#!/usr/bin/env python3
"""The attack scan of a running server (issue #501); `.github/scripts/attack-scan.sh` runs it.

  attack_scan.py run ZAP_FOLDER SERVER_BINARY REPORT_FOLDER     both scans as both persons, then the verdict
  attack_scan.py verdict RULES_FILE REPORT...                   the verdict on ZAP reports already written

Exit 1: a finding of Medium or High risk that the rules file does not list, an answer with status 500, or a scan that did not run to its
end.
"""
import json
import shutil
import signal
import sys
from pathlib import Path

sys.dont_write_bytecode = True  # no __pycache__ next to the scripts
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import attack_scan_plan as plans  # noqa: E402
import attack_scan_rules as rules  # noqa: E402
import attack_scan_server as servers  # noqa: E402
import attack_scan_spec as spec  # noqa: E402
from attack_scan_things import Things  # noqa: E402

ROOT = HERE.parents[1]
RULES = ROOT / ".github/attack-scan-rules.txt"
# The persons a scan is signed in as, each with the least share of the GET routes that has to answer them with 200. On the demo project the
# administrator reaches 51 of 53 (the others are a sign-in of another site and a job, which the scan cannot make), the author 32.
PERSONS = {"admin": 0.9, "author": 0.5}


def examples():
    """The example requests of the API reference, of every area."""
    found = {}
    for path in sorted((ROOT / "crates/arch/api-examples").glob("*.json")):
        found.update(json.loads(path.read_text()))
    return found


def reached(role, person, document, folder):
    """Ask every GET address of the prepared document once and write what each answered: what the scan can see at all. A person who does
    not reach their share of the routes ends the scan, because it would test refusals only."""
    answers = [(address, person.ask("GET", address)[0]) for method, address in spec.addresses(document) if method == "GET"]
    (folder / "reached.txt").write_text("".join(f"{status} {address}\n" for address, status in answers))
    seen, routes = sum(status == 200 for _, status in answers), len(answers)
    if seen < PERSONS[role] * routes:
        raise rules.ScanError(f"the {role} reaches only {seen} of {routes} GET routes; see {folder / 'reached.txt'}")
    print(f"attack scan: the {role} reaches {seen} of {routes} GET routes", flush=True)


def scan(zap, binary, role, folder):
    """Both scans as the demo person `role`, on a server of their own: {name of the scan: its report}, and the errors of the server."""
    folder.mkdir(parents=True)
    token = folder / "token"
    with servers.server(binary, folder) as (base, password), \
            servers.Person(base, "admin", password) as admin, \
            servers.Person(base, role, password, token) as person:
        documents = spec.documents(person.ask("GET", "/server/openapi")[1], base, examples(), Things(admin, person))
        files = []
        for number, document in enumerate(documents, 1):
            files.append((folder / f"openapi-{number}.json", len(spec.addresses(document))))
            files[-1][0].write_text(json.dumps(document))
        reached(role, person, documents[0], folder)
        reports = {}
        jobs = {"baseline": plans.baseline(base, person.login), "api": plans.api(files)}
        for name, steps in jobs.items():
            print(f"attack scan: {name} as {role}", flush=True)
            place = folder / name
            place.mkdir()
            reports[f"{name} as {role}"] = plans.run(zap, place, plans.plan(base, place, token, steps))
            person.check()
    return reports, servers.own_errors(folder)


def run(zap, binary, folder):
    folder = Path(folder).resolve()
    # Only what an earlier scan wrote: the folder is the caller's.
    for role in PERSONS:
        shutil.rmtree(folder / role, ignore_errors=True)
    (folder / "summary.md").unlink(missing_ok=True)
    listed = rules.read_rules(RULES.read_text())
    reports, errors = {}, []
    for role in PERSONS:
        found, own = scan(zap, str(Path(binary).resolve()), role, folder / role)
        reports.update(found)
        errors += [f"The server answered the {role} with an error of its own, {error}\n" for error in own]
    return conclude(reports, listed, errors, folder / "summary.md")


def conclude(reports, listed, errors=(), file=None):
    passed, text = rules.verdict(reports, listed)
    passed, text = passed and not errors, text + "".join(errors)
    if file:
        file.write_text(text)
    print(text + ("ATTACK_SCAN_OK" if passed else "ATTACK_SCAN_FAILED"))
    return 0 if passed else 1


def main(args):
    if len(args) == 4 and args[0] == "run":
        return run(*args[1:])
    if len(args) > 2 and args[0] == "verdict":
        listed = rules.read_rules(Path(args[1]).read_text())
        return conclude({path: Path(path).read_text() for path in args[2:]}, listed)
    print(__doc__, file=sys.stderr)
    return 2


def ended(number, _):
    """A stopped scan leaves through the same clean-up as a failed one."""
    raise SystemExit(128 + number)


if __name__ == "__main__":
    for name in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(name, ended)
    try:
        sys.exit(main(sys.argv[1:]))
    except rules.ScanError as fault:
        print(f"attack scan: {fault}\nATTACK_SCAN_FAILED", file=sys.stderr)
        sys.exit(1)
