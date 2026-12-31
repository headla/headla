"""What the findings of an attack scan mean (issue #501): the reviewed rules file and the verdict on ZAP's reports.

A line of `.github/attack-scan-rules.txt` accepts one finding: `<alert> <risk> <method> <path> # <reason>`. The alert is ZAP's
reference (`10049-1`), the risk the one ZAP gives it (the same alert at a higher risk is a new finding), the method an HTTP method or
`*`, and the path a pattern in which `*` stands for any text. `/files/*?limit` accepts the finding in the parameter `limit` only; without a
parameter the line stands for all of them. A line without a reason, or one that cannot be read, fails the scan.
"""
import json
import re
from fnmatch import fnmatchcase
from urllib.parse import urlsplit

RISKS = ["Informational", "Low", "Medium", "High"]
# From this risk on, a finding that no rule lists fails the scan.
FAILS = RISKS.index("Medium")
LINE = re.compile(r"(\d+(?:-\d+)?) (Low|Medium|High) (\*|[A-Z]+) (/\S*|\*) # (\S.*)")


class ScanError(Exception):
    """A scan that proves nothing: it did not run to its end, or its input cannot be read."""


def read_rules(text):
    """The rules of the file `text`: (alert, risk, method, path, reason) each."""
    rules = []
    for number, line in enumerate(text.splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        found = LINE.fullmatch(line.strip())
        if not found:
            raise ScanError(f"line {number} of the rules file is not `<alert> <risk> <method> <path> # <reason>`: {line}")
        rules.append(found.groups())
    return rules


def findings(report):
    """Every finding of a ZAP report (template traditional-json): (alert, risk, name, method, path, parameter) for each place."""
    try:
        sites = json.loads(report)["site"]
        found = [(alert["alertRef"], RISKS[int(alert["riskcode"])], alert["name"], place["method"],
                  urlsplit(place["uri"]).path or "/", place.get("param", ""))
                 for site in sites for alert in site["alerts"] for place in alert["instances"]]
    except (ValueError, KeyError, TypeError, IndexError) as fault:
        raise ScanError(f"the report cannot be read: {fault!r}") from fault
    if not found:
        raise ScanError("the report names no page at all, so the scan did not reach the server")
    return found


def rule_for(finding, rules):
    """The first rule that lists `finding`, or None."""
    alert, risk, _, method, path, parameter = finding
    for rule in rules:
        pattern, _, named = rule[3].partition("?")
        if rule[:2] == (alert, risk) and rule[2] in ("*", method) and fnmatchcase(path, pattern) and named in ("", parameter):
            return rule
    return None


def verdict(reports, rules):
    """(passed, the text of the report) for `reports`, a dict from the name of a scan to the text of its ZAP report."""
    rows, fails, used = {}, 0, set()
    for scan, text in reports.items():
        for finding in findings(text):
            alert, risk, name, method, path, parameter = finding
            rule = rule_for(finding, rules)
            used.add(rule)
            handled = "for information" if risk == RISKS[0] else rule[4] if rule else "NOT LISTED"
            fails += handled == "NOT LISTED" and RISKS.index(risk) >= FAILS
            row = rows.setdefault((-RISKS.index(risk), alert, name, handled), {"scans": set(), "places": set()})
            row["scans"].add(scan)
            row["places"].add(f"{method} {path}" + (f"?{parameter}" if parameter else ""))
    lines = ["| Risk | Alert | Finding | Scans | Places | How it is handled |", "|---|---|---|---|---|---|"]
    for (risk, alert, name, handled), row in sorted(rows.items(), key=lambda item: item[0]):
        places = sorted(row["places"])
        # Each place without a rule needs a decision, so all of them are named.
        most = len(places) if handled == "NOT LISTED" else 3
        shown = ", ".join(f"`{p}`" for p in places[:most]) + (f" and {len(places) - most} more" if len(places) > most else "")
        lines.append(f"| {RISKS[-risk]} | {alert} | {name} | {', '.join(sorted(row['scans']))} | {shown} | {handled} |")
    unused = [rule for rule in rules if rule not in used]
    lines += [""] + [f"Not seen in this run (remove the line when the fault is gone): {' '.join(r[:4])}" for r in unused]
    lines.append(f"Findings of Medium or High risk that no rule lists: {fails} places")
    return fails == 0, "\n".join(lines) + "\n"
