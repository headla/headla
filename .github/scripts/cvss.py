"""The severity of a CVSS vector in the words of SECURITY.md (issue #1586). Used by `advisories.py`; only the standard library."""
import re

# The weights and the formula of the base score: CVSS v3.1 specification, sections 7.1 and 7.4. Version 3.0 has the same ones.
WEIGHTS = {
    "AV": {"N": 0.85, "A": 0.62, "L": 0.55, "P": 0.2},
    "AC": {"L": 0.77, "H": 0.44},
    "UI": {"N": 0.85, "R": 0.62},
    "C": {"H": 0.56, "L": 0.22, "N": 0.0},
    "I": {"H": 0.56, "L": 0.22, "N": 0.0},
    "A": {"H": 0.56, "L": 0.22, "N": 0.0},
}
RIGHTS = {"U": {"N": 0.85, "L": 0.62, "H": 0.27}, "C": {"N": 0.85, "L": 0.68, "H": 0.5}}  # PR, by the scope
WORDS = ((9.0, "critical"), (7.0, "high"), (4.0, "medium"), (0.1, "low"))  # section 5: the lowest score of each word


def severity(vector):
    """What an issue says of the severity: the word and the vector. A vector of version 4 has no formula (its scores are a table), so the
    maintainer rates it, as when the advisory gives none. A text that is no vector is left out: it could name somebody."""
    if not re.fullmatch(r"CVSS:\d\.\d(/[A-Z]{1,3}:[A-Za-z]+)+", vector or ""):
        return "the maintainer sets it (critical, high, medium or low)"
    score = base_score(vector)
    word = next((word for lowest, word in WORDS if score is not None and score >= lowest), None)
    return "%s (%s)" % (word, vector) if word else "the maintainer sets it (critical, high, medium or low) from %s" % vector


def base_score(vector):
    """The base score of a vector of version 3; None for another version and for a vector without all eight base metrics."""
    version, *metrics = vector.split("/")
    given = dict(metric.split(":") for metric in metrics)
    if version not in ("CVSS:3.0", "CVSS:3.1"):
        return None
    try:
        weight = {name: values[given[name]] for name, values in WEIGHTS.items()}
        rights = RIGHTS[given["S"]][given["PR"]]
    except KeyError:
        return None
    lost = 1 - (1 - weight["C"]) * (1 - weight["I"]) * (1 - weight["A"])
    changed = given["S"] == "C"
    impact = 7.52 * (lost - 0.029) - 3.25 * (lost - 0.02) ** 15 if changed else 6.42 * lost
    if impact <= 0:
        return 0.0
    exploitability = 8.22 * weight["AV"] * weight["AC"] * rights * weight["UI"]
    return round_up(min((1.08 if changed else 1.0) * (impact + exploitability), 10))


def round_up(score):
    """Up to one decimal, on whole numbers, so 4.000000001 stays 4.0: CVSS v3.1 specification, appendix A."""
    whole = round(score * 100000)
    return whole / 100000 if whole % 10000 == 0 else (whole // 10000 + 1) / 10
