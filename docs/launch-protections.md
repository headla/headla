# Repository protections

What protects the repository: the settings of the repository and the organisation, and the files of this repository. This page is for
maintainers.

## Settings without a file

- Only merge commits are allowed; squash and rebase merges are off. Head branches are deleted after a merge.
- Dependabot alerts and Dependabot security updates are on.
- The organisation requires two-factor sign-in with secure methods; members cannot delete repositories or change their visibility.

## In this repository

| File | What it does |
|---|---|
| `.github/CODEOWNERS` | The maintainer owns every path, so every pull request asks for a review. |
| `.github/dependabot.yml` | Weekly version updates of `cargo` (the root and `admin/`) and `github-actions`, one grouped pull request for each ecosystem. `versioning-strategy: increase` keeps every requirement exact (`=x.y.z`), the actions keep their commit hash, and `check-pins.sh` stays green. The DCO check leaves Dependabot's commits to the maintainer who merges them. |
| `SECURITY.md` | Reports go to `security@headla.com` (or "Report a vulnerability"); an answer within 3 working days; the times for the repair of a library with a known fault. |
| `.github/workflows/advisories.yml` | Every day: known faults in the libraries of `main` and the last release, one issue for each. |
| issue and pull request templates | Ask for the DCO sign-off (`git commit -s`) and the AI disclosure line. |
| `.github/rulesets/main.json`, `.github/rulesets/tags.json` | The rulesets below. `.github/scripts/apply_rulesets.py` puts them on the live repository. |

`crates/arch/tests/repository.rs` checks these files.

## Settings of the public repository

A maintainer sets these, in this order, and looks at them again when the repository moves. The two ruleset files import under *Settings, Rules, Rulesets,
New ruleset, Import a ruleset*, or with `python3 .github/scripts/apply_rulesets.py` (it updates the live ruleset of the same
name, or creates it). Their required checks are the names of the jobs of `.github/workflows/ci.yml`, and a test holds the two
lists together. Once the rulesets are live, the step that merges a change to `.github/rulesets/` (for example a renamed job)
runs `apply_rulesets.py` right after the merge; otherwise every pull request waits for a check that never reports. Until
then a renamed job keeps its old name as a required check, reported by a small job that passes only when the renamed job
passed: "Merge gate (mutation testing)" follows "Merge gate (mutation testing and baselines)" this way. Remove that job and
its line in `main.json` once the live ruleset asks for the new name.

1. **A ruleset on `main`** (`.github/rulesets/main.json`):
   - changes only through pull requests. While the project has one maintainer, no approval is required: GitHub does not count
     an approval of one's own change. Only maintainers can merge. With a second maintainer, ask for one approval and a
     code-owner review (`CODEOWNERS`) again;
   - the required checks must pass: Format, Clippy, Build, the architecture rules and OpenAPI golden file (which also holds the
     migration gate), Tests, the Self-test, `cargo deny` (which runs `check-pins.sh`), Coverage, the merge gate
     (mutation testing of the changed code, CONTRIBUTING.md "The merge gate") and the DCO sign-off;
   - linear history is off, because merge commits are kept;
   - no force pushes and no deletion;
   - conversations resolved before merging.
2. **A tag ruleset for `v*`** (`.github/rulesets/tags.json`): only maintainers (repository admins) can create tags, and tags
   cannot be updated or deleted.
3. **Secret scanning and push protection** on (free for public repositories): *Settings, Advanced Security*.
4. **Private vulnerability reporting** on: *Settings, Advanced Security*; it is the "Report a vulnerability" button that
   `SECURITY.md` names.
5. **CodeQL default setup** for the Rust and JavaScript code: *Settings, Advanced Security, Code scanning, Set up, Default*.
6. **GitHub Actions**: least-privilege `permissions:` in every workflow (the files have `contents: read` at the top, and a test
   holds it), actions pinned to commit hashes (`check-pins.sh`), and *Settings, Actions, General, Fork pull request workflows*:
   require approval from maintainers for first-time contributors (the strictest choice: for all outside collaborators).
7. **A runner with 12 cores for the weekly self-test in shards** (`.github/workflows/shards.yml`): make a larger runner (or
   register one of our own) and set its label as the variable `SHARDS_RUNNER` under *Settings, Secrets and variables, Actions,
   Variables*. Until then the weekly job fails on a standard runner and says that it is too small; it is not a required check.

8. **The daily check for known faults** (`.github/workflows/advisories.yml`): it runs on `main` by its schedule. After the first
   release, start it once by hand (*Actions, Known faults in libraries, Run workflow*) and see it pass for `main` and for the
   release; it needs the label `security` for the issues it opens. GitHub switches a schedule off
   after 60 days without a change in a public repository, and sends an email about it.

Check afterwards: open a pull request from a fork; only a maintainer can merge it, a failing check
blocks it, and a force push to `main` and a deleted `v0.1.0` tag are both refused.
