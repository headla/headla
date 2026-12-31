# Rules for new work (the builder prompt)

The structure rules of [ARCHITECTURE.md](../ARCHITECTURE.md) ("Where code goes") in the short form that is
pasted into the prompt of whoever writes new code, a person or a program. ARCHITECTURE.md is the
authority and `crates/arch` enforces the rules; `crates/arch/tests/docs_agree.rs` checks that the domain
list here is the one in ARCHITECTURE.md.

```
Structure rules (ARCHITECTURE.md is the authority; crates/arch tests enforce them):
- Server code goes in the domain folder of its layer: core/src/<domain>, db/src/repositories/<domain>,
  services/src/<domain>, api/src/<domain>. Domains: auth, users, access, model, presentation, items,
  search, files, i18n, views, mail, jobs, automations, settings, activity, transfer, system.
  Do not add a top-level module or a new domain without an issue that says so.
- Controller -> Service -> Repository. No SQL outside db, no HTTP types outside api, no env::var
  outside server/src/config (build scripts, tests, testkit and check/src/env.rs excepted).
- Anything that comes in kinds (control, format, layout, filter operator, expression function, relation
  kind, auth provider, mail template, storage driver, export format, search class, settings section,
  log sink, automation trigger or step) is a registry entry: create its module (and admin folder) with
  its docs heading, its gallery entry and its test. Do not edit a list, enum, match, route or docs page
  to add one. Never add an enum variant that other files must match, and never match on an id string
  outside the registry. If adding a variant seems to need an edit to existing code, stop: the trait is
  missing something, and that is its own issue.
- Admin: platform <- theme, i18n <- components/<group> <- presentation <- features/<domain> <- app.
  web_sys only in platform. Nothing directly under components/. Components take props and emit events. A page, its API calls and its state
  live in features/<domain>. Icons are Lucide. Colours are tokens. Visible text goes through t!.
- Files at most 300 lines including tests, functions at most 50, every module starts with //!, no
  unwrap, expect or panic outside tests, no new dependency unless the issue names it (pin it exactly).
- A refactoring step changes no behaviour and passes the unchanged gate (tests with no fewer than before,
  self-test, screenshot comparison, OpenAPI golden file, migration checksum, WASM size). Never add a
  line to a baseline to make a test pass; fix the code.
- Before writing, say which domain and which registry the change belongs to. If none fits, stop and ask.
  ARCHITECTURE.md has a "How to add a ..." recipe for each registry.
```
