# Change log entries

One file for each change, so two branches never edit the same lines of `CHANGELOG.md` (issue #295).

A file is named `<issue>-<slug>.<section>.md`, where the section is `added`, `changed`, `deprecated`, `fixed`, `security`, `accessibility` or
`breaking`, and holds the entry as one list item: `- ` and then the text, which may go on over several lines indented by two spaces.

```
changelog.d/295-steps-register-themselves.changed.md
- **Self-test steps register themselves** (#295). ...
```

At a release `python3 .github/scripts/changelog.py release` writes the entries into `CHANGELOG.md`, under `## Unreleased` in the
section of each file, and takes the files away. `python3 .github/scripts/changelog.py check` tells what is wrong with a file; the
architecture tests run it. Do not edit the `## Unreleased` part of `CHANGELOG.md` by hand for a new change.
