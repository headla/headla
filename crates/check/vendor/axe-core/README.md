# axe-core, vendored

`axe.min.js` is axe-core **4.14.1**, taken unmodified from
<https://cdn.jsdelivr.net/npm/axe-core@4.14.1/axe.min.js> (the npm package `axe-core`).
Source and history: <https://github.com/dequelabs/axe-core>. Licence: Mozilla Public License 2.0
(`LICENSE` here; the file's own header says so too). Copyright (c) 2015 - 2026 Deque Systems, Inc.
The code of other projects it includes is under the MIT and ISC licences; their notices are in
`LICENSE-3RD-PARTY.txt`, taken unmodified from the same package
(<https://cdn.jsdelivr.net/npm/axe-core@4.14.1/LICENSE-3RD-PARTY.txt>).

SHA-256 of `axe.min.js`: `29348999450cdf2849a8e70b7912fc2da85a849da39c0d0d5394f51d4a9ed95c`.
A test of `headla-check` compares the file with this hash, so the version is pinned exactly.

It is used only by the self-test (`headla-check`), which injects it into pages in a headless
browser and runs the WCAG 2.2 A and AA rules. It is never part of the server or the admin.

To update it: download the new version, replace the file, update the version and the hash here and
in `src/axe.rs`, update the `NOTICE` file, and fix what the new rules find.
