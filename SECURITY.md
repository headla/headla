# Security policy

Please report security problems privately to **security@headla.com**, or use
GitHub's "Report a vulnerability" button on this repository. Do not open a
public issue for a vulnerability.

We aim to acknowledge reports within 3 working days and to publish a fix or
mitigation as quickly as the severity requires. Reporters are credited in the
release notes unless they ask not to be.

## Faults in the libraries Headla uses

Every change is checked for libraries with a known fault, and once a day `main` and the last release are checked again. When a
fault becomes known, we aim to repair it (an update, a replacement or a workaround) in this time, counted from the day the
check finds it:

| Severity | Repaired |
|---|---|
| Critical | within 7 days |
| High | within 14 days |
| Medium | within 30 days |
| Low | with the next release |

The severity is the one the advisory gives; when it gives none, we set it. These times are aims, not a promise. Everything else is
kept up to date with weekly updates.

## Supported versions

Supported versions: the latest release only, until 1.0.
