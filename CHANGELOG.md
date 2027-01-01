# Changelog

All notable changes to Headla are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Numbers up to about 2100 (`#1490`) belong to the tracker used before the first release, which is not public.

## Unreleased

## [0.1.1] - 2027-01-01

### Fixed
- **A late timer no longer fills the disk** (#85). When a scheduled job's time had already passed before Headla looked at it, for example
  because the computer slept, Headla repeated the same warning without an end and did not run that schedule again until a restart. It
  now reports the missed time once and goes on.
- **Background jobs go on after a short database outage** (#86). When PostgreSQL could not be reached for some seconds, the job worker ended
  and no mail, webhook or scheduled job ran until Headla was started again. The worker now starts again by itself as soon as the database
  answers.

## [0.1.0] - 2026-12-31

The first public release of Headla, a headless CMS written in Rust. It is an early alpha: expect breaking changes before version 1.0.

### What is in it
- **Your content in your own PostgreSQL.** Each collection is a real table, with fields, relations, drafts, versions, scheduled changes, calculated fields and full-text search.
- **A REST API** with filters, sorting, paging, related items, totals and CSV export. Every route is in the OpenAPI document and in the [API reference](https://github.com/headla/headla/blob/v0.1.0/docs/reference/api.md).
- **A web admin** inside the same program, at `/admin`: content, files, people, permissions and settings, with light and dark themes. It speaks English and Arabic; your content can be in any language.
- **Permissions that PostgreSQL enforces**: roles, access policies, fields and rules for rows.
- **Sign-in** with a password, two-factor codes, Google, Microsoft, GitHub or another OpenID provider, and API tokens for apps.
- **Files** in a folder or an S3-compatible bucket, webhooks, email and background jobs.

### Install it
Follow the [installation page](https://github.com/headla/headla/blob/v0.1.0/docs/install.md): one binary for Linux, macOS or Windows, or the container image `headla/headla:0.1.0` from Docker Hub. You need PostgreSQL; Redis is optional.

### Know before you use it
- Set `HEADLA_SECRET`, and do the first set-up right after the first start: until then, whoever reaches the server can become its administrator.
- Uploaded files are not scanned for malware, and nobody has a quota for the number of files.
- The number of connections has a limit for the whole server, none for each address. On systems other than Linux only 128 connections are open at once, so put a reverse proxy in front of a public server.
- When an S3 store does not answer, the start can take up to a minute longer.
- Nobody outside the project has checked its security yet. The [security pages](https://github.com/headla/headla/blob/v0.1.0/docs/security/README.md) say what is done and what is not.

Headla is source-available under the Functional Source License (FSL-1.1-ALv2): free to use, change and host yourself, but not to offer as a competing product or service. Each release comes under the Apache License 2.0 two years after it was published.

## Before the first release

How the code came to be, change by change. An entry says what was true on its day; the pages in `docs/` say what is true now.

### Changed
- **Security emails say when in the reader's time zone** (#1001). The five emails that name a moment (new sign-in, password changed,
  email change notice, email changed, sign-in method changed) write it in the zone the person chose in their profile, else in the
  project's default zone, else in UTC, with the offset of that moment and the name of the zone.
- **Roles and Settings follow the fourth review of the redesign** (#106). The roles list (`/admin/roles`) and a role (`/admin/roles/{role}`) are two pages: the list has a search box, "+ New role" written on the button, "Automatic" for the roles that are given by themselves, "Visitors who are not signed in" for Anonymous and one style of mark ("Full access", "Built in", "Custom");
  a role has its name, the way back and Rename and Delete role in its header, then the tabs. The Access table has a heading for the collections ("Content") and one for the system areas, its rows are called what the navigation calls them (Roles & permissions, Activity, Jobs, Project settings), "No" is quiet, a limited cell names its limit ("own items", "by rule", "chosen fields"),
  and the four action columns are one width. Sentences about a role start with who they are about ("Editors can edit articles where status is “draft”"), the panel's title follows the choice, each of its questions has a line of help, the rule is built under "All conditions must match." with one remove button for a whole condition, Done waits (grey) while a rule has no value, and Remove access is the shared danger button.
  The Settings hub's headings close and open like the sidebar's, the page title is "Project settings" (the sidebar's "Settings" opens the hub), the note about the REST API is gone from the list (the examples of the API are behind "Use the API" on the API tokens page, wrapped and with a Copy button), and on a phone the list is one row that scrolls with its end fading out.
  The Settings page has one row of sections (Project, Security, Email, Sign-in, Your account) with the current one marked, a line that says what "Public" means, "Minimum password length" and the session limits as short boxes with their unit beside them, one plain sentence of help for each, and the server status ("Database", "Cache", Jobs) as a card of its own under Project.
  After a design review: the four buttons of a row of the Access table are one width (on a desktop and in a card on a phone), a single item (Site settings) has no Add and Delete cells, the tabs of a role are four equal ones from edge to edge on a phone,
  buttons and boxes draw their text as the page does (the browser's own text rendering gave them uneven letter spacing), the hint "Pick a status to finish this rule." stands beside the rule and not in "In plain words", the page that is open is in view in the row of the hub on a phone,
  the title of the roles list has its own row with the buttons under it, "Built-in" has its hyphen, and Settings has a System section with the one status card, "Server status", and the examples of the API (a title, a Copy button and a wrapped command each, with a placeholder instead of this machine's own address).
- **The browser self-test runs its steps in parallel shards** (#1062). With enough cores, up to four processes run the steps side by
  side, each with its own server, browsers and databases, and write one report; a full run takes about 7 minutes instead of about 22.
  `headla-check --shards N` sets the number, and `--only table,user` runs the named steps alone.
- **The merge gate tests several mutants at the same time** (#1063). Mutation testing of a change with 20 or more mutants
  runs in up to four copies of the tree, each with its own target folder and its own database, so a change with 233
  mutants took 35 minutes instead of 112, with the same verdicts. The number of copies follows the cores and the free disk; when there is no room the gate runs one
  job and says so. A run that met a full disk now fails instead of counting the builds it could not write as unviable.
- **Help text under the box, one rule** (#1324). The rules that placed a help text above the box or reordered it in the item form are removed, because the markup puts it under the box on every form page; the sign-in link "Use a recovery code" keeps its own margin in one place. On a form page the fields side by side share the lines of their labels and boxes, so a label that wraps (a long translation) does not push its box below the one beside it. A calculated field says "Read-only: worked out from a formula", and a field a rule locks for now says "Locked right now" while a field the project made read-only keeps its own reason. The box of tags is as high as a text box on a phone. The form-rows self-test step now requires help texts in the new token dialog, measures a wrapped label, and clears its window size on every exit.
- **The self-test refuses what it would have left out silently** (#1104). `headla-check --shards` takes 1 to 4, `--shards` and `--only`
  are refused for every mode but the full self-test, and so is `--only` with a step that cannot run against `--url`. The report says
  how a shard ended that was killed, crashed or left no report. A weekly job runs the self-test in four shards and in one.
- **The admin offers only the roles a person may give** (#1107). On the new-person form and the Roles tab of a person, a role the signed-in person may not give or take away is disabled, with the reason under the boxes: the Administrator role for anyone but an administrator, and any role they do not hold unless they may change roles.
- **The page of an administrator hides what a user manager may not change** (#1113). On the page of a person who holds an administrator role, a person who is not an administrator finds the email address, password and status fields disabled with a short note, and no Delete, Send invite again, Unlock, Reset two-factor sign-in or Sign out devices; the names stay editable. The administrators' rows of the user list have no selection box for such a person.
- **The page of a person shows what a user manager may not change there** (#1193). When the signed-in person has no right to one of the
  person's roles, the email address, the new password, "Reset two-factor sign-in" and "Send the invite again" are disabled, each with a reason
  beside it that names the role; before, only the `403` after the change said so. The refusals of the server, and the reason under the role boxes,
  now name both ways to that right: holding the role, or the right to change roles.
- **A table of the admin is one grid** (#1212). The widths of the columns are written once, on the table, and the header and every row take them from there, so a row cannot differ from its header and a width change touches one element instead of every row. Nothing looks different.
- **A table that scrolls sideways shows it** (#1220). The pinned preview button draws a line and a soft shadow at its start edge while more columns lie under it, and the last pinned column does the same at its end edge once the list is scrolled. A table that fits shows neither.
- **Phone cards: the preview button takes room from the first line only** (#1221). The select box and the preview button stand on the card's first line, level with each other and the first value; every later line runs to the card's edge, so a moment or an email fits on one line.
- **On a phone, a message no longer covers the page** (#1257). It lies over the bar at the top. The button that shows a password, and the
  one that opens a calendar or a clock, is drawn inside its box. In the header of a person and of a role, Cancel, Save and the details
  button share one row, so the address or the description has the whole width beside the icon.
- **The rule builder offers "the signed-in person" only on fields that can hold a person** (#1343). The value box offers it on text, UUID and links to items with UUID or text keys, and not on numbers, dates, yes/no fields or links to items with number keys. A saved rule that does not fit keeps its row and says beside it that the field cannot hold a person; for a link to number keys it names the field behind the link ("Author's User"). Done is not sent while such a row stands, so nobody reads a message about a function they never typed.
- **The access panel says a rule as its rows do** (#1350): "Status is “Draft”", by the labels of the field and its value. A role whose name
  ends in a number is no longer made plural ("Reviewer 106s"), and the choices of a question stand evenly.
- **The address of the server opens the admin** (#1374). A browser at `/` is sent to `/admin/`, also before the setup. A program gets
  `name`, `project` and `links` with the addresses of `/server/info` and of the OpenAPI document, which is now served at
  `GET /server/openapi`. The list `endpoints`, written by hand and out of date, is gone.
- **API tokens end at an exact moment** (#1384). `expires` of `POST /tokens` is an RFC 3339 time with seconds and an offset
  (`2027-12-31T23:59:59+06:30`), kept to the microsecond and answered in UTC; a plain day is refused with the right form in the message.
  The form still takes a day, now with presets of 1, 7, 30 and 90 days, and sends the end of that day in the time zone of the person;
  the list shows the day, and its tooltip the exact moment.
- **Clearer words and buttons in the admin** (#1522). Remove beside a chosen picture looks like the button next to it, a file that is no longer
  there says what to do next, the upload box keeps its words on one line on a phone, a running import no longer says that there is nothing to
  add, and the settings of a text field say what their empty boxes mean.
- **Every operation of the OpenAPI document has an ID of its own** (#1531). `operationId` was the name of the handler, so `list`, `read` and `create`
  stood in the document many times; it is now made of the path and the action, such as `roles_list`, `roles_create` and `roles_by_id_update`, so
  client generators make distinct method names and tools that check the document accept it.
- **The API compatibility gate compares the `operationId` of each operation** (#1560). Generated clients name their methods after it, so an
  operation that was in the last release keeps its ID, unless a major version lists the change in `release/breaking.txt`. The check starts with
  the first release whose document gives every operation an ID of its own.
- **The `operationId` of a `GET` says what it answers** (#1564): one that answers a list ends in `_list`, any other in `_read`. So `activity_read` is
  now `activity_list`, `search_read` is `search_list`, `auth_identities_list` is `auth_identities_read` and `server_security_events_list` is
  `server_security_events_read`. The OpenAPI document also says that the versions of an item or a file and the changes set for it are lists, and
  that a list of items is a list, or one item for a collection that holds one.
- **A request body that is too large has one answer, `413 BODY_TOO_LARGE`** (#1647). A JSON body over 10 MB got `400 INVALID_BODY` on
  every route, except for a write to `/items/...` while an old name of a collection or field still worked. Such a write is also counted
  for the rate limit before its body is read now, so a caller over the limit gets the `429` at once, as on every other route.
- **The server binary is a quarter smaller** (#1773): 38 MB instead of 52. The release build is linked as one program, so code that nobody calls
  is left out; building it from the source takes about 3 minutes longer.
- **The check of the cryptography page misses less** (#1780). Every library that Headla uses directly now stands in
  [docs/security/cryptography.md](docs/security/cryptography.md), with its algorithms or among those without any, so a new one is always looked at. The
  build also fails when a key is derived with HKDF outside the one function for it. It also finds MD5 in SQL when its name
  stands in double quotes or is given as a text to `digest`, `hmac` or `gen_salt`.
- **Every dialog and side sheet title is now semibold** (#1786): the title of a side sheet, such as "Create API token", was regular weight while a confirm dialog such as "Sign out everywhere?" was semibold. One weight now serves all of them, and the self-test step `overlay-look` asserts it.
- **The admin's status labels belong to their features, and no component reads the app state any more** (#182). The badge keeps only its look and a registry; the activity actions, the states of content, people, tokens, jobs and the server page are tables in `features/<domain>/labels.rs` that each feature registers at start. The ten components that read the app state (toasts, the route, the icon set, the right panel, the saved layout of a list) now ask for a small context of their own group (`Shell`, `Announcer`, `LoadedIcons`, `TableHost`) or take props, and `layer_components_up.txt` is gone. Nothing changes on screen.
- **Files has its own section in the sidebar** (#1847). Content lists only the collections of the project. Files stands in a section of its own between Content and Manage, with its icon, count and address, for the people who may read files. A group or a place given to `files` no longer moves it into a folder of Content, and the start page is never the media library while the person may open a collection of the project.
- **`headla secret rotate` says when only the version of the sealed format changed** (#1920). Run with the same secret after an update, it no longer reads as if
  nothing had been done, and the `secret_rotated` entry in the activity list names the version that seals now (`sealed_version`). The build
  also fails when a new version makes a key for a purpose that `docs/security/cryptography.md` does not list.
- **The attack scan lists the CSV export of files as checked** (#1970). The scanner stores a script as the title of a file and sees it again in the
  export, which is a file to download and never a page.
- **The pair index of a link table has no Delete button** (#1980). The Indexes card now says in one line why it stays: it holds the order of
  the links, and the server refuses to drop it while the link order exists. The card also names the fields of an index by their labels.
- **The proxy examples compress the admin** (#2025). Headla sends the files of the admin as they are, and the examples for Caddy and nginx
  did not compress them either, so a first visit loaded the whole WebAssembly file. Both examples now compress JavaScript, CSS, SVG and
  WebAssembly under `/admin/`, and nothing else: a compressed answer of the API could give away a secret by its size.
  **Upgrade note:** add the new lines to the settings of your own proxy ([Compression](docs/connections.md#compression)).
- **The common passwords are two plain lists** (#2045). No password that was refused before is accepted. A long common password with digits or symbols
  added at its end is refused now too.
- **The known limits say that the session goes on when a replaced refresh token is used again** (#2048). The token itself is refused as before.
- **The README fits on one page** (#2059). The sections it had moved to [the guide](docs/guide.md).
- **A new language of the admin needs two files and no code** (#2060). A language is one file for the admin and one for the server (`admin/locales/`, `crates/core/locales/`).
  A saved language that is not there reads as English.
- **A rename is logged as a rename** (#225). The activity list shows the rename of a collection or a field as "Renamed", with the old and the new key, instead of a plain update.
- **The admin and the server read problems and bodies as typed shapes** (#233). An error answer is a `Problem` shape of `headla-wire`
  that the server builds and the admin reads; the admin reads no JSON value by a key in brackets, with `.get("…")` or with a helper (the answer of a saved change is the `SavedAnswer` shape; each control and format reads its options as a struct of its own with `json_read!`; the only files that still read a member by name are listed with a reason, and an architecture rule checks it); `POST /collections`, `POST /fields/{collection}`, `PATCH /collections/{collection}`
  and `PATCH /fields/{collection}/{field}` read their bodies as the shapes of `headla-wire`, and a member of the wrong type is now a 400
  instead of being dropped. The older forms (members at the top of a change, `unique`/`index`, choices as one text) still work. The
  `schema` of a field change is now its own shape (`FieldSchemaChange`): a change sets only the members it names.
  `PATCH /settings`, `POST /users` and `PATCH /users/{id}` read the shapes `SettingsChange`, `NewUser` and `UserChange`. The compressed admin
  WASM (gzip -9 of `headla_admin.wasm`) is 1,819,620 bytes against 1,815,214 before: +0.24 %, inside the 2 % of the issue.
- **Data model: pick what a field is first, honest previews, a label field that stays put** (#259). Adding a field opens a side sheet that asks "What is it?" first: the kinds
  are the controls of the registry (Text, Long text, Toggle, Slider, Colour, Date, Tags, ...), so a new control is a new kind with no edit here, and picking one sets the
  data type it is stored as, the control and, for a date or a time, the format. The label comes next and the key is made from it until the key is edited; "Stored as" still
  lets a person choose the data type. The list of fields says the kind (Tags, not JSON). The preview uses a value inside the range of the field (a slider from 0 to 10 shows 5)
  and the columns of the list fit the card at 1440 px. What names the items of a collection is explicit: the first short text added to a collection without one becomes its
  label field, a later field never takes it over, putting the fields in another order does not change it, and the collection settings show the same field as the panel.
- **Optional radio choices can be cleared** (#261). A "Clear the choice" button sits at the end of the choices of an optional radio field
  once one is chosen. Choices flow in columns while they fit (the Layout option defaults to horizontal; "vertical" stacks them),
  for radio buttons and checkboxes.
- **Rich text editor: links without a browser dialog** (#261). A link is added, changed and removed in a small form that opens
  under the Link button (address, words with the hint "Text to show", "Open in new tab", Insert or Update link, Remove, Cancel;
  Escape closes it). The Link button is pressed while the form is open. The toolbar is one row of equal buttons, each with a
  name shown as its tooltip; on a phone it wraps onto rows of whole groups, with a gap between the groups and no scrolling. Headings
  show H2, H3 and H4. Bold is still the letter B until the icon set has a bold icon (issue draft in shots/). Redo is dimmed until
  something is undone. It has undo and redo, and headings 2 to 4 (was one heading level).
- **Decimal columns of older projects are exact** (#266). A decimal field made before decimals were exact kept a `double precision` column, which
  rounds a value of more than about 15 digits. The next start makes every such column `numeric`, with its row policies, indexes and unique rule
  kept and an activity entry for each field. See [docs/data-model.md](docs/data-model.md#decimals).
- **Markdown fields show the text or its preview, not both** (#267). Write and Preview tabs above the field show one at a time: an empty field opens on Write, a field
  with text on Preview. Ctrl+Alt+P (⌘⌥P on a Mac) switches from anywhere in the field, says which tab is shown and moves the focus to it. On a wide window a small
  menu at the end of the tabs has a Side by side switch (On or Off, off by default) that puts the two side by side. An empty preview says "Nothing to preview yet."
- **The admin uses the person's system font** (#268): San Francisco, Segoe UI or Roboto, then the bundled Inter; body text is 15 px; tables and times have tabular figures; Arabic has a bundled Noto fallback that loads only for its letters.
- **Data model sheets: simpler collection creation, real checks, a sensible index form** (#281). A new collection opens a side sheet with the Label first; the key is
  made from the label (and editable), the description comes next, then the icon and the colour, each a component of its own (`IconPicker` with a short list of
  suggestions first and a search, `ColorPicker` with a small palette and a typed colour; `LookPicker` puts them together). What is wrong with the key (empty,
  not lowercase letters, digits and underscores starting with a letter, too long, already used or kept for the system) is said at the field as it is typed, and
  Create stays disabled until nothing is wrong, so the server's "Something went wrong" is no longer the first answer. The SQL that makes the collection is behind an
  "Advanced" disclosure (`Disclosure`, a button with `aria-expanded`). A new index starts with one field and an "Add field" button (up to eight), a field can be
  chosen in one box only, the order is explained in one line, and Create waits for two fields. The side sheet is a new variant of the dialog (`Modal` with `side`).
- **Roles are identified by a UUID** (#282). A role's id is a UUID version 7 that never changes, and its word is now its optional, unique, renamable **key** (`PATCH /roles/{id}` with `key`; an empty key removes it). Grants, row policies, memberships, tokens, the sign-up role and the model export (`roles`, `grants`) hold the id, and every API input accepts the id or the key. The built-in roles have fixed ids (see `docs/api-names.md`). Existing projects move in migration `0014`, in the same transaction: the words of the roles become their keys, and API clients that stored a role word must read the id from the answer; the word still works as the key.
- **Self-test steps and change log entries register themselves** (#295). A self-test step is a file in `crates/check/src/steps/<domain>/` that says `pub const AUTO` (a step
  that carries its own `run`, called by the registry in the order of its `at`) or `pub const STEPS` (a step that `plan.rs` or `runner.rs` calls): the
  build (`headla-registry-build`) writes the module lists and the list of steps from the files, so a new step edits no `mod.rs`, no
  `plan.rs`, no `runner.rs` and no test, and two branches that each add a step merge without conflict. The tests that checked the list of steps now ask
  that the steps there were are still there, once each, in their order, and no longer list the ones that come after. Every change to the change log is a
  file in `changelog.d/` (see its README); `python3 .github/scripts/changelog.py release` writes them into `CHANGELOG.md` at a release. The count of
  tables in the migration test follows the migrations, and the test of the OpenAPI document no longer counts its paths (the recorded document does).
  `item-header` and `item-versions` are the first two steps that register themselves.
- **New parts no longer edit shared wiring lists** (#297). A new stylesheet in `admin/styles/components/` or `features/`
  joins at a folder line of `order.txt`; a new service implements `Wired` and is reached with `services.get::<T>()`
  instead of a field of `Services`; a new environment variable is a function in its domain file of
  `crates/server/src/config/vars/`, named by the build. After the first release a new migration is named by the time it was
  made (`20261205173000_name.sql`). Two branches that each add these now merge without a conflict.
- **Settings hub: the sidebar holds the content, the management pages are in one place** (#313). The sidebar has Content (the collections, with the folders of a
  project) and, for people who may use any management page, one entry, Settings; it no longer lists the Data model, Users, Roles, API tokens, Webhooks, Jobs and
  Activity, and the "REST API at /items" line is gone from it. The Settings hub has a list of the pages at its side, in groups (Project, People, Data, Developer,
  System), shows each page only to a role that may use it, and has the API address under Developer. A role with nothing there has no Settings entry. The pages
  keep their addresses, so old links and bookmarks work. Where the window is narrower than 1366 px, and on a phone, the list is a row above the page. The
  settings of the project need the right to manage settings (`can_manage.settings`) to be listed. The self-test step `settings-hub` checks an author's sidebar,
  the groups, the addresses of every management page, the keyboard and the phone.
- **Keyboard: the focus goes to the right place after every page change and save** (#315). After a page change inside the admin, after signing in and after a save that returns to the list, the focus is on the
  heading of the page (`tabindex="-1"` on the title and on the heading of the right panel), so a keyboard or screen reader user starts reading there instead of at the top of the page. The sign-in
  page starts in the email box, a new item starts in its first text field, and so does the blank form after "Save and add another"; a save that stays puts the focus back on the page when it was lost
  (a field that had it keeps it). A page that is loaded afresh keeps the browser's own start, the skip link, except a form that starts in a field. A row of a list is named by its title for a screen reader, Enter
  opens it, and Space (or the preview button) opens its quick look with the focus inside it; Escape closes the quick look and returns the focus to the rows. The `keyboard-focus` self-test step does a
  whole job with the keyboard (sign-in, list, Enter on a row, edit, Ctrl+S, Save, Save and add another, the quick look, sign-out) and checks the focus after each step.
- **Words: the admin uses the content's own names** (#316). A collection can say what one item and several are called (`singular` and `plural` in its `meta`, set under Collection settings; new
  columns `singular_name` and `plural_name`, at most 40 characters each). The admin then writes "New article", "Article created", "Article saved", "Article deleted", "Delete 3 articles?",
  "Search articles" and "No articles yet" for the list, the new page, the item page, the messages and the title of the tab, in all four admin languages; a collection that does not say keeps
  the word "item". The demo collections name their items. A slug says what it is for ("The end of the page address, made from the title."), Markdown says what it does with a link to a short guide,
  the time zone is written in words ("Times are in …"), a switch says a state ("Featured", "Not featured") instead of "Featured: No", a name in a relation list has no "(#1)" after it unless another item
  has the same name, and the two icon buttons are called "Hide menu" / "Show menu" and "Hide details" / "Show details" by what they do now. A control of the registry can give such plain help with the new `ControlView::help`.
- **Article form: publish date set on publish, read-only counters, default author, a saved state and a clearer save menu** (#317). A date and time field has two new options, "Fill in with the time when the field … becomes …"
  (`set_when_field` and `set_when_value` in its control options): when an item is saved with that field at that value and it was not before, the date is filled in with the time, once, in the same write
  (an update uses the values the row has, so it is exact under two writers); a date that is given is kept. The demo's Published On uses it. A relation picker has the option "Start with the signed-in person's own
  item" (`default_to_me`): a new item starts with the item whose `user_id` is theirs, and the list offers it first; the demo's Author uses it. A counter is read-only in the form (the demo's Views; the field editor says "Read-only in
  the form"). A write that a row policy refuses, with the field the policy looks at left empty (an author with no author), now says at that field that it is needed, instead of one line about row policies. The title of an item says
  "Saved" or "Not saved yet" (the action bar keeps "Unsaved changes (n)"), and after a save the heading shows the title that was just saved. The save menu says in a second line what each action does, and "Save as draft" is now
  "Save without publishing", so it no longer reads against a status that says Published. `ColumnValue` has a new variant, `NowWhenFirst`.
- **The sign-in panel is checked for placeholder marks** (#32). The faint "H" tile and the three short lines of the first
  sign-in artwork (#18) went with that artwork when the new brand replaced it with the navy space panel (#209). The login
  self-test step now reads the panel in the light and the dark theme and fails unless it draws exactly its 10 stars, its
  2 navy layers and the one logo: a line, a tile, a picture, text, a pseudo-element, a shadow or a border fails it.
- **Filter bar: one height, Columns in its row, one chip for alternatives, a clearer panel** (#339, after the review of #40). The search box, the Filter button (now with the funnel icon, the count "Filter · 3" and an open state),
  the Columns button and the chips are one height (36 px, 44 px on a phone); the chips are a row of their own under them, so Columns stays beside Filter (an icon on a phone, where the chips are one row that scrolls). The alternatives
  of one field are one chip ("Status is Draft or Archived"), the chips have "and" between them, a cross that is a target of its own, and **Clear all** is a button with an icon. Words typed are in quotes (`Title contains "zzzz"`),
  and a date reads "Published in the last 30 days". The panel says Field, Condition and Value; "is between" has "From" and "To" with "and" between; "Combine with the filter before: And | Or" is always there (it waits while there
  is nothing to join); Add is the one main action (readable while it waits) and the other button is Cancel, or Close once filters are on; the panel has equal padding, and on a phone it is as wide as the card with the page dimmed.
  The empty state keeps a gap before its button. In every table: "ID" (and "User ID"), the footer says "1–6 of 6 articles", a numeric column's header ends where its numbers end, the last column has no divider after it, and the
  columns stand where they stood when the list has no rows; on a phone the footer is the count, then the page size and the pages in one row.
  After the next review: the count on Filter is the number of chips; a number or a day reads short ("Views under 50", "Published before 2026-11-01", "Views from 1 to 9"), words typed are in curly quotes; the "and" wraps with the chip it leads to and the chips wrap on a phone;
  the search box says "Search" (its name says the rest); the panel's And | Or has a label and shows once there is a filter to join, fills its track, and the page is dimmed behind the panel at every width; the main button of the panel and
  of the empty state is the blue one; the select-all checkbox starts where the search box does; a header of numbers keeps its gap before the divider; and on a phone the cells of a row follow the columns (the title no longer shows the id),
  while a tablet keeps two more narrow columns.
  After the second round: the panel opens below the chips (so the filters it combines with stay in view) and lines up with their left edge; And | Or is an outlined control on the edges of the boxes above it, labelled "Combine with the previous filter";
  the other button always says Cancel; Add is solid blue and a flat grey while it waits; "is between" has "from" and "to" in its boxes; a chip is followed by its "and", so every line of chips starts with a chip; and the Filter button keeps its word on a phone ("Filter · 3").
- **Faults of the screenshot review on the lists and pages** (#341). Lists: the users, API tokens, jobs and data model lists have a
  search box with its icon; the main action is written ("+ New user", "+ New token", "+ New collection", "+ New article"); the panel
  button is as high as that button and on its line; a list card ends after its rows; an empty list shows only its message (and, for API
  tokens, a "New token" button); the page-size choice shows only when the rows need more than the smallest page, and a list of one page
  says its count once ("6 items"); the first column starts where the search box starts; every short text column shares the free room,
  and numbers and IDs line up on the right; the quick look of a row has the eye icon and the Columns button the sliders icon; chips are
  written in sentence case. Activity: a time reads "Dec 2, 2026 at 16:35"; the date range says "From Start date to End date"; the
  Columns button keeps the first row; a person is named by name, long ids are shortened, and on a phone the filters fold behind one
  Filter button and each row says who changed what. Jobs: the tabs are words, the column is called Status.
  Pages: every page header has its icon tile and one layout on a phone; the "…" menu is an outlined button; the rows of tabs share one
  look and sit above the card they switch, and the row of sections of Settings reads as jump links; the user and collection pages keep only
  their breadcrumb; the data model lists name fields and collections in words (the key is in the quick look), with plain kinds ("Formatted
  text", "Page address", "Link to Authors"), one chip style and the choices in words; a new user has the header of a form, placeholders and
  the roles hint in the Roles group; the item form has "at" between day and time with the zone in words above the boxes, "Yes" or "No" on
  a switch, "No author" for an empty link, a reason on a field that cannot be typed in, a Preview that waits for text and room, one state
  for both halves of Save, and no Back button beside the breadcrumb (Cancel only once something changed); a placeholder for the title of a new
  article; one size for the help texts of the account page; the account cards follow the page description with the two-factor state
  beside its heading; the setup checklist marks a rule with a tick or a cross, and the logo starts where the heading starts.
  Navigation and Settings: **Server status** is a page of its own in the System group of the Settings hub (`/admin/server`), with the time
  of its check and a Check again button; the key icon of API tokens is the round one and the hub list starts level with the sidebar.
  The tabs of a role, of Users and of Jobs and the row of sections of Settings are one shared row of tabs, underlined. The page of a role
  and Settings have the panel button: the panel shows the facts of the role, or the saved settings at a glance. On a phone the title of a
  row and the second line of an Activity entry show whole, and the search box keeps its whole placeholder.
  The row of hub pages on a phone has the same look; the edges of a row of tabs fade only while more of it lies past them.
- **The last faults of the screenshot reviews outside Roles and Settings** (#342). The header marks the account link while the account
  page is open, and its sidebar button, language and theme menus and Sign out are outlined buttons of one height; on a phone the language
  button stays and the demo chip goes. The sign-in, setup and recovery pages draw the logo once, and the password rules of the
  setup page are plain bullets until a password is typed. Activity has a "When" label on its days, the button that opens an entry
  on every row, and on a phone says "Users: Admin User" and "by Admin User" on lines of their own. A new user's form
  explains its red star, shows "Not saved yet" as a chip beside the title and warns when no role is chosen. The account page puts the new
  address and the password side by side. The Columns button shows that its menu is open, a pinned column's pin is filled, the page is
  dimmed only behind the phone's sheet, which sits flush on the bottom edge. The data model shows the choices of a field as one chip
  ("3 choices"), puts Add field at the right, draws the moves as outlined buttons and Delete as a quiet one, and on a phone keeps the
  moves and Delete in a "…" menu of each row. On a phone the Settings pages are one select beside the heading, and the four tabs of a role
  fit the row. On the page of a role, Files is listed under Content as in the sidebar, the cells a single item has no button for say "Does
  not apply", and the header row of the table is drawn apart from its group headings.
- **Server status in the Settings list** (#342). The Settings list shows the setup pages under Settings and Background jobs
  and Server status under their own heading, System; Project settings no longer links to Server status. In the Access table of
  a role, Files is listed first under System instead of under Content. On a phone the avatar in the header is filled while your
  account page is open.
- **Users and Activity in the sidebar, Settings only for setting up the project** (#343). The sidebar has Content, Users and Activity, and Settings
  at the bottom; the Settings hub lists only the six pages that set the project up, in the order Data model, Roles & permissions, API tokens,
  Webhooks, Background jobs, Project settings (Server status is not a setup page: Project settings has a button that opens it, and
  stays marked in the list while it is open), and the role matrix lists its system rows in the same order, after Users and Activity. Each entry still shows
  only to people who may use it, so a role that may manage users and nothing in Settings sees Users and no Settings entry. Users and Activity keep
  their addresses and open without the hub around them. On a phone the chip of the page that is open is always in view. The self-test step
  `settings-hub` checks the sidebar of an administrator and of a manager of users.
- **Right panel of a role and of Project settings** (#351). A role's panel shows its member count, whether it is built in, whether two-factor sign-in is required, and when the role was created and last changed. Project settings shows when the settings last changed, by whom, and the server version. The panel is titled "Summary", and a value the log does not hold reads "Unknown" or "Never". The panel views are a registry (`admin/src/app/shell/aside/panels`): a page names its view by id, and a new panel is a new module.
- **The sidebar, Settings hub and privileges table share one group table** (#360). Every group of the Settings hub has a heading that says
  what it holds (Data and access, Developers, Project, System); Users and Activity sit under Manage in the sidebar; each area of the
  privileges table names its group, so its rows sit under the same heading and in the same order as in the navigation. The privileges
  table's first column is called Area. Project settings has an icon of its own (sliders) in the hub and on its page, and the Site settings
  collection a globe. The line before Manage sits above its heading, and the hub's own heading Settings is set as a name, not as a group.
- **The admin has two languages: English and Arabic** (#376). A saved language of `es`, and a browser that asks for `es`,
  both get the English admin, as any language the admin does not have. The `es` message file, its entry in the language menu and its
  words in the self-test are removed.
- **Filter builder with chips and AND/OR groups** (#40). The three dropdowns of the list are gone. A **Filter** button opens a panel: pick a field, then a condition that fits the kind of the field, then a value in the
  input of the field. The conditions come from the filter class of the field's type (`TypeSpec::filter_class`, new, so a new type says its own): words (contains, is, starts with, is empty), numbers (equals, does not equal, less,
  more, between), days (before, after, between, in the last N days), choices (is, is not, is any of), yes or no and links (is, is any of, is empty). The value is a date picker, a list (several at once for "is any of"), or a box;
  **Add** stays off until the value is right for the field, and Enter in a value box adds. A new filter starts on the first field that is not the key and not hidden. Each filter is a chip that reads in words ("Status is Draft",
  "Views is between 1 and 9", "Published On is in the last 7 days"); a click on a chip changes it, its cross removes it, **Clear all** removes every filter, and a list with no match offers "Clear the search and filters".
  The filters are anded; "Or the one before it" makes an alternative, and alternatives are one group with "or" between the chips (`{"_and": [{…}, {"_or": [{…}, {…}]}]}`). The filter JSON the API gets is unchanged; the address
  carries the filters as before, with `N.` before the field for the group (`filter=1.status~_eq~draft`). A row's chips wrap, so many filters make the bar taller instead of cutting them off.
- The text controls look like the reference controls of the same kind. The number box has its steppers in one narrow column behind a line at its right edge, the increase above the decrease; on a phone each stepper is a 44 by 44 px target and the box grows to hold both. The one-time code boxes are as high as a text box (36 px, 44 px on a phone), 10 px apart (8 px on a phone), with a small drawn ring in each empty box. The password hint stands between the label and the box, and the message under a wrong field is small text 4 px under it. A wrong box keeps its red border under the mouse, and a read-only box its pale border. The file field is a box with the chosen file names in it. The sign-in code boxes still fill the form's width. The components gallery shows each text control in a labelled field in its states, with the typed text boxes (email, web address, phone and search).
- **Dialogs, sheets, menus, popovers, tooltips, tabs, breadcrumbs and the shell take the common look of these components** (#406):
  a dialog sits 5 % of the window from the top with a deeper shadow, a semibold title, 14 px text and its buttons 16 px under the
  text; a dialog without fields focuses its close button, a 28 px square with a visible focus ring; on a phone a short dialog is a card
  over the dimmed page and a sheet's buttons no longer sit at the bottom of the window. A menu has 4 px around its items, semibold
  dimmed headings, faded disabled items that the arrow keys pass over and a soft shadow, as popovers do; a tooltip is dark grey with
  8 px corners. Tabs have the same room on both sides of each word, keep the chosen word in the text colour and draw disabled tabs in a
  readable grey; a long breadcrumb link is cut with an ellipsis instead of widening the page (its own title wraps whole on a phone, #762). On a phone the header shows the product name
  and an outlined avatar. The components gallery shows each of them, and the self-test step `overlay-look` measures them, hover states
  included.
- **Buttons, icon buttons, badges, the data table, the copy button, keys, alerts and messages take the common component look**
  (#407). Buttons have filled, light, outline, subtle (blue words) and default (a light grey frame) variants with 8 px corners,
  16 px between the buttons of a row, a 12 px start before a leading icon, a loading state with a turning ring and one grey
  disabled look in every variant; icon buttons are 28 px squares (22 px small, 34 px large). On a phone a small button, a small
  icon button and an icon-only copy button keep their drawn size and reach 44 px with clear room around them. Badges are 20 px
  (18 px small, 26 px large) with filled, light, outline (in the primary colour), dot and grey default variants. In the data table
  column headings are bold, sortable headings always show their arrows, the column dividers show only with the pointer on the
  header row, a chosen row takes the light primary ground, the bulk bar reads as one set (the count in plain words, Archive,
  Export and Clear selection side by side), the page size says "10 per page", and pages are 32 px squares 8 px apart with named
  arrows and the current page marked. The copy button says "Copied" in green; keys are smaller than the words around them, with
  a 3 px lower edge; alerts are tinted, have an icon, a bold title in their colour, 16 px of room and an optional close button;
  a message has a 6 px bar, an optional title and a close button that the keyboard reaches. Buttons, page buttons and close
  buttons show a 2 px focus ring. A search in a paged list goes back to the first page. On a phone a ticked table checkbox fills
  only its box, the small buttons of a table's toolbar are as high as the search box beside them, and the account square in the
  header has the frame and corners of the buttons beside it. The table's export button says "Export" in every language, the column
  divider stands on the cell's edge, and a disabled button inside a joined group of the Columns menu keeps the group's frame. The components gallery names its cards in words and shows them all in their states, and the self-test step
  `action-look` measures them at 1440 and 390 px.
- **Markdown field review fixes** (#437). The tab shortcut is now Ctrl+Alt+P (⌘⌥P on a Mac), because Firefox keeps Ctrl+Shift+P for a private window; it reads the physical P key, so it also works on an Arabic layout. The preview stays in the page while the Write tab shows, so the tab points at a real element. The Side by side menu and the tabs follow the window when it is resized or a phone is turned. A disabled Save is a paler blue instead of looking like an enabled one.
A Markdown field the person may only read shows its text drawn, the Write/Preview tab bar has one line under the tabs and the menu button, an idle Save and its arrow are a paler blue instead of grey, a mid-size window shows Discard in a short form with the state chip under the title, and the time zone note and the Body hint read as full sentences.
- **New roles get a random UUID (version 4)** (#450), like content items and users, from the one key generator; the id no longer
  shows when the role was made. Roles made before keep their version 7 ids, and the built-in roles keep their fixed ids.
- **Form pages have a readable width and the item page a details rail** (#495). A page is a list page (full width) or a form page (a readable column of
  880 px); each route says which (`Screen::kind`) and the page frame writes it, so no page sets a width. The item page puts the fields that hold
  what is written in the main column and the rest (status, author, dates, toggles, tags, read-only values) in a rail on the right from 1200 px
  (under the column below it). A field's place is part of its definition (`meta.place`: `main` or `details`; the control gives the default), with a
  choice in the field editor. Read-only values are shown as text, the demo articles put Title first and Slug after it, and a date with its buttons
  is laid out in rows in the item form. A new self-test step, `form-pages`, measures every form page at 2560, 1440, 1024 and 390 px, and an
  architecture test refuses a width set by a page of a feature.
- **The roles list sorts by kind, and the settings lists read the same on a phone** (#546). The roles list starts with the built-in
  roles, then the others, each by name (also `GET /roles` with no sort), and its Kind column sorts; its Kind chips are filled, as on
  the data model page. On a phone each role, collection, person and API token is a card that names every column, its lines closer
  together, each label at the top of its value and every value inside the card's padding; a person's name stays on one line. The
  API tokens table fits its card (its dates show the day; the tooltip and the panel have the whole moment), and a number column's
  title ends where its numbers end. Every tab of a role has the same gap under the tabs, and "Does not apply" in the Access table
  stands on the line of the chips at their size. The search box and the Columns button of a list have one frame, one corner and one height,
  and every header has its sort arrow after its words. A role's Details tab is a framed card with evenly spaced parts, its
  Superuser help says in plain words what a superuser may do, and a person who may delete roles but not change them can still
  press Delete role. A permission a person may only read is a status chip, not a button. The details panel of a phone has a grip,
  the dimmed page beside the open menu is as dark in the dark theme as in the light one, and a select box's value is as large as a
  text box's.
- **The item form and the content list follow the field rights** (#586). A field the person may not change is disabled on a saved item, one the person may not create is disabled on a new item, and a field the person may not read is no column of the list.
- **`GET /roles` with no `sort` keeps the stored order again** (#736). Since #546 the list came back ordered by kind, then name, for
  every client. With no `sort` it is again the stored order: the administrators first, then the other roles by name. `sort=kind`
  (built-in roles first) stays available; the admin's role list asks for `sort=kind,name` itself.
- **Duplication baseline merges both sides** (#825). `crates/arch/baselines/duplication.txt` merges with `merge=union`, so
  two branches that each add a line to it no longer stop on a conflict. The duplication test names every stale line on its
  own (`stale baseline entry: <line>; remove it`) and refuses a baseline that holds two `total:` lines, naming the one to
  keep, so a line or total that a merge brings back cannot pass.
- **Only new recovery codes offer `end_other_sessions`** (#889). Ending one or every session (one's own or a person's) and an
  administrator's two-factor reset end what they end in any case, so the API document now names their body `Proof` (the
  password and the code); a client that still sends the field is not refused, and the field changes nothing.
- **Turning two-factor sign-in on takes only the code** (#894). `POST /auth/2fa/enable` signs the person's other sessions out
  in any case (#781), so its body no longer lists `end_other_sessions`; a client that still sends the field, to turning it on
  or off, is not refused, and the field changes nothing.
- **The item page head reads the same on a new item and a saved one** (#979). The row of buttons starts at the left edge of the head on both at every width (at 1440 px both rows end at the panel button), the state chip stands beside a title of one line and under a longer one, and a saved item with nothing to save shows "Nothing to save" as the tooltip of its Save button.
- **The OpenAPI document describes the model changes as the server reads them** (#820). `PATCH /fields/{collection}/{field}`
  takes `FieldChange` (no `field`, `type` or `meta.kind`; `schema` may be `null`, as on a new field), and `POST /fields/{collection}`
  always names its `field`. `PATCH /collections/{collection}` lists `meta.is_single`, and every member of it may be left out. The
  `type` of a new field and the `id_type` of a collection list the words the server takes, read from its registries. The API does
  not change.
- **The OpenAPI document names the answer of every system route** (#718). The routes of users, roles, tokens, webhooks, jobs,
  sessions, settings and the model describe their success answer as `{"data": <shape>}` with the shape's fields (`Data_Role`,
  `List_Session`, `Listed_Job`, ...), so a client generator gets typed answers. The item and file routes keep the untyped envelope,
  since their fields are the project's own. Only descriptions were added; no answer changed.
- **"Sign out everywhere" says why and how many** (#514). The dialog explains why the password is asked and how many sessions end
  (plural forms per language), the button names the action, a wrong password turns the field red, and the sign-in page tells how many
  sessions the server ended. `DELETE /auth/sessions` and `DELETE /users/{id}/sessions` answer `200` with `{"data": {"ended": n}}` when
  asked with `?return=count`; without it they stay `204`.
- **Roles & permissions and Settings are redesigned** (#106). A role page has the tabs Members, Permissions, Two-factor and Details.
  Permissions shows an "In plain words" box ("can do everything with articles", or the actions in one sentence) and one Access table
  with five columns, Collection, See, Add, Edit and Delete, each cell No, All, Some (its own colour, and a note such as "their own",
  "2 fields" or "when status is not “published”") or Blocked; below 760 px each collection is a card with the four actions in a 2x2
  grid. Some opens a side panel, "Editor can edit some articles": which items (all, their own, or those that match a rule built from
  rows of field, condition and value, where "the signed-in person" is a value), which fields, what may be saved (for Add and Edit), a
  one-sentence summary, and Remove access, Cancel and Done; it becomes the grant, its columns and a row policy. The Preset column and
  its quick-set menu are gone. Settings has a list of sections (the system status and the Content API examples are the last one,
  System), a line of help for each setting, a Public badge on the settings anyone may read, the default language as a dropdown of the
  admin's languages, and one save bar that appears only while something is changed. The API does not change. After a design review: every cell of the
  Access table is one line, 44 px high, with a long note cut by an ellipsis (the whole text is its name and tooltip); in the rule builder the
  three controls are as high as each other and line up with the words of the radio buttons above, a field with fixed choices (status)
  gives a dropdown of them, and the sentence says "Pick a status to finish this rule." (the field's label) until one is chosen; the four action
  columns of the Access table have one fixed width, the rule builder names its fields by their labels, and the page's line of help is in plain words.
  After the third review: a Some cell says a few words that always fit ("Some · own items", "Some · by rule", "Some · 2 fields") and keeps the whole note in its tooltip, so no cell is cut
  off at 1440, 768 and 390 px; the system areas stand under a heading instead of a badge, so every name is one line; and a role page shows its description under the name, not its key.

### Added
- **Search that is type-aware, multi-word, indexed and permission-safe** (#105). The search box of a list cuts its input into terms (a quoted phrase stays
  whole) and every term has to match some searchable field, so "headless content" finds a title that has both words apart. A term is also read for what
  it could be: a UUID is found in a UUID column by equality, a number in a number column by equality (and as text anywhere), a day (`2026-11-29`,
  `2026/11/29`, `29.11.2026`) in a date-and-time column for the whole day, `yes` or `no` in a boolean column, and a related item by its title. Text is
  matched with `ILIKE` and answered by a `pg_trgm` GIN index (made for every text field; where the extension cannot be made the search still works, with a
  scan). Each field has a **searchable** switch in the data model (`meta.searchable`, off by default for a hidden field and for JSON). The search runs
  inside the caller's grants and row policies and never matches through a column or a related title the caller cannot read. The rows of a list mark what
  matched. See [docs/search.md](docs/search.md). The test of the SQL of a search and the two tests that listed every index of a table (the trigram
  indexes are not a person's) changed with it. The search box has a clear button, the matched words a visible yellow highlight, and the data model's switch is now *Include in search*, with a hint under it, on a row of its own below the two-column switches (#105).
- **A time zone in each profile and a default in the project settings** (#109). Times in the lists, their tooltips and the right
  panel are shown in the zone the person chose on the account page, else the project's default (Settings, Project), else the
  browser's. Each time is written with the offset of its own instant, so a zone with summer time is right all year. Old zone names
  of the tz database's `backward` file (`Asia/Rangoon`, which Chromium reports) are shown and stored as the zone they link to
  (`Asia/Yangon`). `PATCH /users/me/preferences` takes `time_zone`, and `/settings` has the public `default_time_zone`.
  Each zone is offered by its city and offset ("Yangon (UTC+06:30)"), never by its id, and only offered zones are
  saved. A person's profile shows their zone (`time_zone` on `/users`). Every moment in a list, the panel and a read-only field ends
  with its zone ("Dec 20, 2026 at 10:40 UTC"), and a date and time field of the item form says on one line the moment in words and
  the zone it is typed in, with a link to change the person's zone. Today, Now and the quick ranges of a filter count from today in
  that zone, and `GET /activity` takes `zone`, the IANA name of the zone its `from` and `to` days belong to. The security emails
  write their moment in the project's default zone, with the offset of that moment.
- **A role can be stored with a base** (#1096). The table of roles has a column for the one role a role is based on, and the server has one
  function that reads the whole chain of bases and ends at a loop. No request can set it yet, and the API and the admin do not
  show it.
- **Access policies** (#1118). A named, reusable set of permissions can be made, listed, changed and removed at `/access-policies`,
  with the privileges on `headla:roles`. A policy has no members and is never an administrator; on its own it gives nobody anything.
  Reading, changing or deleting a role that does not exist now answers `404 RESOURCE_NOT_FOUND` instead of `403`.
- **A switch per role for the admin** (#1119). Each role has `admin_access` ("May use the admin"), on for every existing and every new
  role. A person whose own roles all have it off is refused (`403`) when they sign in to the admin by any method, and an open browser
  session ends at its next renewal. They still sign in to the API with the tokens in the answer, and their grants are unchanged: the
  switch does not limit the API. `POST /roles` and `PATCH /roles/{id}` take the field, `GET /users/me` shows it, and it cannot be turned
  off for the Administrator role.
- **Rules and filters can say "seven days ago"** (#1136). `{"_fn": "now", "offset": "-7d"}` is the moment seven days before the request; the
  offset is a sign, 1 to 5 digits and `m` (minutes), `h` (hours) or `d` (days). So an author can change an article only in the first
  seven days after it was made. The database works it out for every statement, and any other offset is refused when the rule or filter
  is saved or sent.
- **Rules and filters can say "today"** (#1137). `{"_fn": "today"}` is the first moment of today in the project's default time zone (UTC when
  the project has none), and `{"_fn": "today", "offset": "-1d"}` the start of yesterday: the offset is a number of whole days. So the public
  can read only the events that start today or later. The database works it out for every request, for visitors, people and API tokens
  alike, and a change of the project's time zone counts from the next request.
- **A rule can compare with a field of the signed-in person** (#1138). `{"_fn": "auth.person", "field": "email"}` stands for the email of
  the person who asks; `first_name` and `last_name` work too, and any other field is refused. The value is read from the account with
  every request. A visitor, an API token and an empty field have no value, and then the comparison is false.
- **A grant to read people can be limited to some fields** (#1142). In the Access table of a role, "Some" in the See column of Users picks
  the fields: email, first name, last name, roles, status, last sign-in, time zone, locked until. A person who holds such a grant gets only
  those fields and the id from `GET /users`, `GET /users/{id}` and the answer of a change; sorting or filtering by another field is refused
  with `403`. The admin leaves out the columns and boxes of the hidden fields and never saves them. `GET /users/me/abilities` lists the
  fields in `read_fields`. Your own record stays complete.
- **Presets of a grant** (#1172). An allow grant for create or update can hold a value for a field: a fixed one, the signed-in person or
  the time of the write. The server fills the field in when the request leaves it out, also when the role may not write that field, and
  the row still has to pass the row policies. Existing grants have none.
- **Access policies hold permissions** (#1182). `POST /permissions` and the row policy routes accept the id of an access policy where
  they take a role, and `GET /permissions` and `GET /policies` take `?role=` to list what one role or access policy holds. A policy may
  hold allows, denies, column lists and row policies; until it is attached to a role it changes nobody's access.
- **A role can be based on another role** (#1198). `POST /roles` and `PATCH /roles/{id}` take `based_on`, the id or key of one other role,
  and `null` clears it; the answers show the id of the base. The members then also have the permissions of that role, from the next
  request on. It needs `update` on `headla:roles`. The role itself, a loop, and the public role, the signed-in role and the Administrator
  role on either side are refused. So is a base that requires two-factor sign-in on a role of your own before you have set it up. A role
  that others are based on cannot be deleted (`409` with their names).
- **The admin switch on the role page and the sign-in message** (#1252). The Details tab of a role has the switch "May use the admin"
  (not shown for the Administrator role), saved with the role. A person who may not use the admin sees "This account may not use the
  admin." on the sign-in page, in the language of the admin: after a password sign-in, after a provider's sign-in
  (`sign_in_error=no_admin`) and after a session was refused at its renewal.
- **Set the address list of a role** (#1272). `POST /roles` and `PATCH /roles/{id}` take `ip_allow`, a list of at most 100 networks or single
  addresses, and every role in an answer shows it. An empty list clears it. A list on the public role or the signed-in role is refused, and
  so is a list that would lock out the person who saves it. The activity log keeps the list before and after.
- **A policy for the name and the logo** (#128). `TRADEMARKS.md` says in plain English what is free (using the code under its
  licence, saying "built with Headla", writing and teaching about it), what needs written permission (the name or the logo in the
  name of a product, a hosted service, a company or a domain), that a changed version offered to others needs a different name,
  and how to ask. The README and CONTRIBUTING link to it. The licence and the features do not change.
- **The model export names the access policies** (#1301). `GET /model/export` has a new key, `access_policies`, beside `roles` and `grants`,
  so the `role` of every grant is in one of the two lists. It is empty for someone who may not read the roles.
- **Presets can be set through the API** (#1310). `POST /permissions` takes `presets`, an object of fields and values, for a grant that
  allows adding or changing items, and `GET /permissions` shows them. A preset that would make writes fail or store a wrong value is
  refused when it is saved. Leaving `presets` out keeps those the grant has; `null` or `{}` takes them away. The activity log shows
  administrators the presets before and after each change.
- **A Policies page in the admin** (#1328). Settings has a new page, Policies, for a person who may manage roles. It lists the access policies
  (name, description and how many roles use each), makes, renames and deletes them, and opens one on a page with the Access table of a role
  (a policy has no Members and no Two-factor tab). A policy a role still uses can't be deleted: the page shows the server's reason.
- **An access policy is attached to a role and detached from it** (#1368). `PUT /roles/{id}/access-policies/{policy}` attaches it and
  `DELETE` on the same path detaches it, with `update` on `headla:roles`; both may be repeated. A role shows the ids of its policies
  (`access_policies`) and a policy the ids of its roles (`roles`). The public role, the signed-in role and the Administrator role take no
  policy (`422`). A policy that is attached to a role cannot be deleted: the `409` names the roles.
- **`/collections` says which collections belong to Headla** (#1378): `system` is `true` for a system collection such as `files`. In the
  admin a file has an address of its own (`/admin/files/{id}`), which a link to a file, a search hit and the activity log open.
- **Image and File are kinds of field** (#1379). The list "What is it?" of a new field has Image and File: one step makes the field and its
  link to Files. The file chooser with no file says that there are no files yet and where to upload one; a search with no match still says so.
  The demo articles have a cover picture made for Headla.
- **How to install Headla** (#1380). [docs/install.md](docs/install.md) takes a server with nothing on it to a running Headla behind HTTPS: the
  binary, the container image or a build from source, the versions of PostgreSQL and Redis, the first administrator, a proxy with TLS, a
  check that it runs, and every environment variable. A test holds the table of variables to the ones the configuration reads.
- **How to back up and restore** (#1381). [docs/backups.md](docs/backups.md) says what has to be saved (the database, the files, the server
  secret) and in which order, what is lost without the secret, how to restore on a new server or in containers, how to go back on the same server, how to test a restore, and when to back up before an upgrade.
- **A guide to permissions** (#1382): [docs/permissions.md](docs/permissions.md) explains roles, grants, what wins, field lists, rules for
  rows, values filled in, access policies, base roles, allowed addresses, the admin switch and API tokens, and has four recipes with the
  steps in the admin and the requests of the API. Tests send every request of the page to a server.
- **A reference of the API** (#1383). `docs/reference/api.md` lists every route, with a page for each part of the API: parameters, answers, errors
  and an example request for each route, made from the OpenAPI document. `docs/queries.md` explains filters, sorting, fields, aggregates
  and paging.
- **The versions of a file can be read and put back** (#1436): `GET /files/{id}/revisions`, `GET /files/{id}/revisions/{version}` and
  `POST /files/{id}/revisions/{version}/restore`, for who may change the file. A restore writes the title, the filename, the description and
  the fields the project added; what is known from the bytes stays as it is.
- **The draft and the scheduled changes of a file are back** (#1470), below its address: `/files/{id}/draft`, `/publish` and `/schedules`,
  with the rules of an item. The facts Headla keeps about a file cannot be changed through them.
- **Every secret can come from a file** (#1502). Each variable that holds a secret has a second form, `<NAME>_FILE`, the path of a file with
  the value: the addresses of PostgreSQL and Redis, the server secret, the keys of the file store, the webhook of the log export and the
  demo password. Both forms at once, or a file that cannot be read, stop every command with the name of the variable and never the value,
  and a file that every account of the machine may read is named in a warning. A secret that is set but is not text now stops the start
  too, instead of counting as not set. See [connections.md](docs/connections.md#secrets-from-files).
- **Every key and every algorithm on one page** (#1507; OWASP ASVS 5.0.0 V11.1.1, V11.1.2). [docs/security/cryptography.md](docs/security/cryptography.md)
  says what each key protects, how it is made, where it is kept, who has it, and how it is replaced and destroyed; where each algorithm is used and why
  it is allowed there, SHA-1 and MD5 included; and how Headla moves to new algorithms, post-quantum ones among them. A test compares the page with the code.
- **Every connection of the server on one page** (#1508). `docs/connections.md` has one table of all that Headla connects to and of the one
  port that it opens: what each is for, who chooses the address, the protocol and port, the time limit, the number of connections and
  what happens when the other side does not answer. A test fails when the code opens a connection that no row names.
- **The limits on one page** (#1509; OWASP ASVS 5.0.0 V2.1.2, V2.1.3, V2.3.2 and V15.1.3). [docs/limits.md](docs/limits.md) lists the limits for a
  caller, a request, the whole server and a value, with the setting and the answer a caller gets, then the functions that cost most and the
  checks that look at several values together. A test compares every number of the page with the constant in the code.
- **What the operator does for a safe server** (#1511). [docs/security/operating.md](docs/security/operating.md) is one list of ten points that Headla
  cannot take care of itself: the certificate, the clock, the accounts of the database and of Redis, the server secret, the folder of the files, the
  log and its export, outgoing calls, the backups and the check for leaked passwords. Each says what Headla already refuses, what it cannot see, and has a command that checks it.
- **The first-run setup asks whether leaked passwords are refused** (#1512, #1715). The setup page has a switch, off, "Refuse passwords that
  appeared in a data breach", with the words of the setting in Settings, Security. When it is on, the password of the first
  administrator is checked too. `POST /setup` takes the answer in the optional field `check_breached_passwords`; without it the check
  stays off and no request leaves the server.
- **The setup offers to require two-factor sign-in for administrators** (#1513). The first administrator sees one notice on their start page
  with "Require it" (their own two-factor setup first, then the requirement on the Administrator role) and "Not now". The answer is kept in
  the new private setting `two_factor_offer_closed`, so the notice comes once. A person who may not change roles and settings never sees it.
- **The known limits are on one page** (#1748). `docs/security/README.md` names what to know before you put Headla to use, and the README says
  that AI tools help to review the changes too.
- **The emails show the Headla mark** (#212). Every built-in HTML message starts with the mark, a small PNG sent inside the
  message and shown by `cid:`, so nothing is fetched from the server when a message is opened and the project needs no public
  address for it. With images blocked, the word "Headla" beside the mark still shows. The plain-text versions are unchanged. See
  [docs/email.md](docs/email.md).
- **The server's own words follow the admin's language** (#239). The admin sends its language as `Accept-Language`, and the server
  writes the `title` and fixed message of a problem, the names and descriptions of the built-in roles, the help of the fields Headla makes (`id`, the
  link order and the fields of `files`) and the names of the filter operators in it (English and Arabic; English when a language is not known). Messages built from names
  and anything a person renamed stay as they are. A test fails when a language of the admin lacks a message for a problem code or a
  fixed problem message.
  Translated built-in words that come back unchanged on a save are stored in English, so they keep following each reader's language.
- **A full colour picker in the Colour control** (#246). Any colour can be picked: an area for saturation and brightness and a hue
  strip, dragged with a mouse or a finger or moved with the arrow keys. The picker opens in a popover from the colour square in the
  hex box, which looks like a button with a chevron (a click, or Enter), so the field stays one row high until it is asked for;
  Done closes it. On a phone it opens as a sheet along the bottom over a dimmed page, with a 44 px hue thumb. The presets of the field stay as a row of
  quick choices, with the colours the person used last under them. The preset dots now have a ring that shows in the dark theme.
- **More ways to show a value in a table** (#249). A colour field shows a swatch of its colour (the code in the tooltip and for a
  screen reader) instead of its code, whatever its format; the new `color-swatch` format can write the code beside it. The new
  `currency` format writes an amount with its currency in the reader's language. `plain` can cut a long text, `yes-no` can show a
  tick or a cross or a switch, and `relative-date` can write the date itself when it is further away than a number of days. The
  field editor shows every option with the live preview, and a new many-to-one previews its sample item by its title, not `#1`.
- **Now, Today and Clear beside the date controls, and a time picker** (#250). A date and time field and a time field have a **Now** button,
  a date field a **Today** button, and each has **Clear**. Now in a date and time puts the day and the time now in the zone the field is
  read in (the note under the boxes names it: "Time zone: UTC"), and in a time the browser's clock time, moved to the nearest step
  and inside the limits when the field sets them, so Now can always be pressed. The time box has a clock button that opens a small
  picker: the hours and the minutes side by side, under the headings Hour and Minute, chosen with the pointer or the keyboard (arrow keys, Home, End,
  Enter); it offers only the hours the field allows, and a time with limits or a step says them under its box and
  in the picker ("Between 08:00 and 18:00, in 15-minute steps"). The lists show five rows with the chosen hour and minute on one row, level with the colon, and a half row past the edge and a scroll bar when they hold more; on a phone the picker sits under its box, and the Starts row of a date and time lines up with the rows above. The time and date and time controls have a new option `step`, the minutes between the times the picker
  offers (a number that divides an hour, 5 when empty); a time can still be typed to the minute.
- **Text size and a readable font for each person** (#269). On the account page you choose the text size (Small, Default, Large, Larger) and the font (Default, or the high-legibility Atkinson Hyperlegible, bundled with the admin). Both are saved with your account like the theme, apply before the first paint, and grow the whole admin: every length of the style sheet is now relative to the root size. `PATCH /users/me/preferences` takes `text_size` and `font`.
- **Deprecated routes send the `Deprecation` and `Sunset` headers** (#272). A route is deprecated by one row in a table next to
  the OpenAPI annotations. Every answer of that route, a success, an error or a `HEAD`, then carries `Deprecation` (RFC 9745) and
  `Sunset` (RFC 8594), and the OpenAPI document marks the route `deprecated` and describes both headers. A test fails when the
  table and the document disagree. No route is deprecated yet. See [docs/upgrades.md](docs/upgrades.md).
- **An account locks after failed sign-ins** (#283). Wrong passwords and wrong two-factor codes are counted on the account, from any address. At 10 failures (a setting, from 3 to 100) the account is locked for 15 minutes (a setting, from 1 to 1440 minutes). A locked account answers a right password like a wrong one. The owner gets a reset link that also lifts the lock; an administrator lifts it on the Users page (`POST /users/{id}/unlock`). Every lock and unlock is in the activity list.
- **The item form follows a layout you set in the data model** (#284). Each field has a width (full row or half a row, so two fields stand side by side), and a field may start a section with a heading that a person can fold. The form stacks to one column on a phone, and a folded section opens by itself when one of its fields has an error. Set them in the field editor, or with `width`, `section` and `collapsible` in the field's `meta`.
- **An ID type for each collection** (#286). A new collection gets a random UUID key (version 4) by default; the New collection form also
  offers keys ordered by time (UUID version 7) and numbers, each with one short line of help, and a hint that only the two code types can
  be swapped later. `POST /collections` takes `meta.id_type` (`uuid4`, `uuid7` or `number`; left out: `uuid4`), and
  `PATCH /collections/:c` switches a UUID collection between `uuid4` and `uuid7` for new items, also from the collection's settings in the
  admin (a switch between numbers and UUIDs is refused). `GET /collections` and `/model/export` show it, and the collection's right panel
  and the chips of its ID field name it; a model import that reads an export back is #459. Keys stay a JSON string for a UUID and a JSON
  number for a number. A link to a UUID collection is a UUID column, and filters on it take the related item's key. A many-to-many
  junction gets the default random key like any collection, a hidden `link_order` field that keeps its targets in the order they were
  linked, and a unique index on its two links (`"unique": true` in `indexes`). Headla makes every UUID with one key generator
  (PostgreSQL 16 and 17 have no `uuidv7()`); sessions, the outbox, API tokens, webhook deliveries, jobs and activity entries (a new
  `key` column) get time-ordered UUIDs, while secrets stay full-entropy random values. The activity log and the security events keep their
  `bigserial` id by decision (#449): it is the order of each log and the offset its export resumes from, so it is not a public key and a
  time-ordered UUID could not keep the order of the rows of one transaction (see `docs/data-model.md`, "Tables that keep a counter"). Existing collections and keys are unchanged. The
  benchmark suite records insert time and primary key index size for 100,000 rows with random and with time-ordered keys (see
  [docs/performance.md](docs/performance.md#id-types)). A radio option of the admin can carry a line of help under its label.
- **JPEG and WebP transforms** (#287). `GET /assets/{id}` now resizes and crops JPEG and WebP pictures as well as PNG, and writes the answer in the
  format asked for: `format=png|jpeg|webp|auto` (default: the picture's own format) and `quality` (1 to 100, for JPEG). `auto` answers WebP for
  a PNG to a browser whose `Accept` header names it (a JPEG stays a JPEG, because WebP is written without loss, and so does a PNG too wide or too high for a WebP), a format alone changes the format at
  the picture's own size, and each format has its own kept copy, under a key that ends with the format. The codecs come from the
  `image` crate (0.25.10, only its JPEG and WebP codecs); a picture over 16 million pixels is refused from its header before it is read, a WebP whose frame has another size than the file says is refused too, and a
  damaged one answers `415`. The library's thumbnails of JPEG and WebP pictures are now resized copies too. A photo stored sideways
  is turned upright, a copy keeps the colour profile of its original, an animated WebP or PNG is sent as it is, and the admin shows the original of a
  picture too large to be resized. A format alone that the picture has already sends the original bytes and keeps no copy.
- Full-text search (issue #29): a long text is also found by its words through a `tsvector` with a GIN index (made with the field; a project of an older
  release gets the index of each long text field at its first start); a list searched without a sort shows the best matches first (a word of a title weighs more than one of a long text);
  `GET /search?search=…&limit=…` searches every collection the caller may read at once, with the grants, column grants and row policies of
  each list, and answers the hits of each collection with a line of the text where another field matched; the admin opens a global search with
  Ctrl+K (⌘K on a Mac) or the search button of the header.
- A search language for each collection (issue #293): the collection settings choose the PostgreSQL text search configuration its long texts are
  searched in (`meta.search_language`, default `simple`); in English a word is also found by its stem ("running" finds "run"). A long text is found by
  its words only when its "Search by words" switch is on (`meta.full_text`, off for a new field; the long texts of an existing project keep it on).
  Its full-text index is made in the collection's language, made again when the language changes and dropped when the switch is off; a language the
  database does not have is refused. A term is read with `websearch_to_tsquery`.
- **The self-test finds layout faults** (#309). A new step, `layout-faults`, opens every screen the pictures are taken of (and the right panel and
  the model page) at 1440 px and 390 px and measures them: the controls of one row are as high as each other and centred, columns marked
  `data-col-kind` have one width, a block marked `data-align-with` starts where its labels start, no text is cut off or wrapped in a button or a
  cell, and no text shows a raw key, "…" after a space or an unset value. Each fault names the screen, the element and the numbers; a rule is turned
  off for something that is meant with `data-layout-ok="<rule>: <reason>"`. A test page with a fault of each rule has to fail the check. What it found
  is fixed: the details-panel button of an item page is as high as Cancel, Delete and Save, and Edit and Delete of a field are as high as its move buttons.
- **The self-test signs in with WebKit too** (#390). The new step `webkit-session` signs in to the web admin at a plain
  `http://127.0.0.1` address with WebKitGTK, checks the refresh cookie, reloads the page and stays signed in, and signs out. The full
  self-test now needs the packages `webkit2gtk-driver` and `xvfb` on Linux and fails without them; `HEADLA_WEBKIT_DRIVER` and
  `HEADLA_WEBKIT` name another driver and browser.
- **A user picker for fields that hold a person** (#393). A UUID field can use the new **User** control: the item form offers the people of the project in
  a select with a search box that finds a person by name or email, each choice shows the name with the email under it, and the field stores the id. The
  form never shows the id: a person the caller may not list is named "Someone you cannot see", and a caller without the grant on users is offered only
  themself. A UUID field made with `"schema": {"foreign_key_table": "users"}` points at the users: it gets the User control and the
  `user-name` format unless it chooses others, the server refuses an id that is no person, and deleting a person empties the fields that held
  them. The demo's Authors point their **User** field at the users. A picker whose list of people could not be loaded says why and offers
  **Try again**, and the people are read again after a person is added, changed or removed. The options of every select can now carry a second line that a search also finds, and on a
  phone every option of a list is a 44 px target.
- **Model import** (#459). `POST /model/import` reads the body of `GET /model/export` back into a project: the collections, fields,
  indexes and relations it does not have yet are made in one transaction, so an import that fails half way changes nothing. Each
  collection keeps its ID type (a collection of an older export with none is a number collection); one that exists with another ID type
  is reported in `kept` and left as it is, and so is an index that is unique in the export and plain in the project (or the other way
  round). A collection whose place in the list is taken goes after the others. `?preview=true` shows the SQL. It needs `headla:schema`
  insert. The head of the data model page has **Export** and **Import** buttons beside **New collection**.
- **`PUT /collections` puts the collections in order** (#490). The body names every collection once, first to last, and may give the
  folder each one is in; the order and the folders are stored in one request, so a drag in the data model is one save.
- **Duplication check** (#503). An architecture test finds every block of at least 50 tokens over at least 6 lines that appears
  more than once in the Rust crates, the admin, its styles or its scripts. Today's copies are the baseline
  `crates/arch/baselines/duplication.txt`, one line per file that holds a copied block (4909 duplicated lines when the
  rule began, 4358 now); a new, grown or swapped copy fails, the
  total must match the lines found so it can only go down, and test fixtures are left out only through the reviewed list
  `crates/arch/duplication-excluded.txt`.
- **Text keys** (#509). A collection can now have keys that people type, such as a slug (`about-us`) or a code (`SKU-001`): the New
  collection form offers "Text you type" ("Number (1, 2, 3)" is now "Generated number"), and `POST /collections` takes `meta.id_type: "text"`. Each new item needs its key (400 without
  one): 1 to 64 letters, digits, `-` or `_`, starting with a letter, never a UUID and never `new`. The key is unique, is the item's
  address (`/items/codes/SKU-001`) and never changes: an update ignores `id`. The form of a new item asks for it first as "ID" on a row of
  its own and says what is wrong in plain words; a saved item shows its ID, read only. A junction collection can't have text keys. A link to a text collection is a text column, filters on it take the key, and the model export and
  import keep the type. A text collection can't switch to another ID type. "Ordered by time" is now
  "Time-ordered code". A link to a collection whose ID type is not known keeps every key it holds, and the admin's link filter takes only
  keys of the linked collection's kind. Off switches are drawn in a darker grey (3:1 contrast).
- **The merge gate mutates the changed code** (#521). `.github/scripts/merge-gate.sh` runs the pinned `cargo-mutants` on
  the functions a change touched, as the last step of the local pre-merge check and in a CI job. A mutant that no test catches,
  or whose tests time out, fails the merge with its file, line and change, unless `.github/mutants-equivalent.txt` lists it
  with a reason. The figures go to `shots/merge-gate/report.md` for the pull request text.
- **Large tables stay fast** (#525). A list pages by cursor: `after=start`, then the `next` of each answer, as fast deep in a
  table of two million rows as on its first page (4.1 ms against 8.8 s by page number, at the 95th percentile). `count=estimate` says about how many items
  the filter finds from the database's statistics in a few milliseconds. `GET /export/{collection}?format=csv` exports what the
  filter finds a thousand rows at a time, so its memory stays flat (100,000 rows in 1.9 s at the slowest, with 8.9 MB more memory). A sort by the key now uses
  its index, and the admin's content list asks for one count when nothing is searched or filtered. `bench/run-large.sh` measures all of
  it on two million rows, the admin's content list in a browser too (310 ms until its rows are painted), against `bench/large-budgets.json`, and the release script runs it.
- **Change log entries can be "Deprecated"** (#632). A file `changelog.d/<issue>-<slug>.deprecated.md` is accepted by
  `.github/scripts/changelog.py` and a release writes it under "### Deprecated", so a deprecation can be announced the way
  `docs/upgrades.md` asks.
- **Release builds** (#7). Pushing a version tag builds the single `headla` binary, with the web admin embedded, for Linux (x86_64, aarch64), macOS (aarch64, x86_64) and Windows (x86_64); publishes a small container image for linux/amd64 and linux/arm64 to GHCR, with its SBOM and provenance; and makes a GitHub release whose notes list the merged pull requests, with `SHA256SUMS` and CycloneDX SBOMs attached. `docs/releases.md` says how to cut a release and run the image.
- **Duplication baseline repair command** (#842). After a merge of main, `cargo run -p headla-arch --bin
  fix-duplication-baseline` sets right what the union merge of `crates/arch/baselines/duplication.txt` left: it keeps one
  `total:` line, deletes the lines no copy matches any more, lowers a `, <n> times` count that went down and sorts the
  list. It never adds a line and never writes a total above the lowest one listed, so a real new or grown copy still fails.
- **Third-party licence list in every release** (#9). Each release comes with `THIRD-PARTY-LICENSES.html`, attached to the GitHub release of its tag, the full licence
  of every Rust crate Headla is built with and of every bundled file (fonts, icons, the self-test's axe-core, the password
  lists). The licence notices of the code axe-core includes and the SecLists and Open Government Licence texts of the
  password lists are now in the repository beside those files. See `docs/licences.md`.
- **Commit messages are checked** (#92). CI refuses a pull request with a commit whose subject does not follow
  Conventional Commits 1.0.0 and names the commit; `.github/scripts/check-commits.sh` runs the same check locally.
- **Calculated fields and form rules** (#95). A field can have a formula (CEL, the Common Expression Language) that the server works out on every
  create and update, whatever the client sends for it, and rules (`show`, `required`, `readonly`, `set`, `valid`) that depend on other fields' values; the server
  enforces the ones that refuse a write, with an RFC 9457 problem on the field. The admin previews both with the same evaluator while you type, and the
  data model editor has a Formula option and a Rules tab. Functions and rule actions are registries. See [docs/formulas-and-rules.md](docs/formulas-and-rules.md). In the item form a help text now stands under its box.
- **Files can be kept in an S3-compatible store** (#290). `HEADLA_FILES_DRIVER=s3` with `HEADLA_FILES_S3_ENDPOINT`, `_BUCKET`,
  `_REGION`, `_ACCESS_KEY` and `_SECRET_KEY` keeps the bytes in a bucket of S3, MinIO or R2 (by host for S3, by path for the others),
  each request signed with AWS Signature Version 4, so several servers share the files. A plain `http://` store on another machine
  is refused unless `HEADLA_ALLOW_PLAINTEXT` names `files`; a store that refuses a request makes it a plain 500. The local disk stays
  the default. The storage drivers are a registry (`crates/services/src/files/drivers`).
- **Parts of a file, and large files sent a chunk at a time** (#289). `/assets/{id}` answers `Range: bytes=…` with `206` and
  `Content-Range`, honours `If-Range`, and reads the bytes from the store 256 KiB at a time, so a video plays and seeks without
  the server holding the file. A range outside the file, or more than one range, gets `416` with the new problem
  `UNSERVABLE_RANGE`.
- **The OpenAPI document describes the input and the answers of every route** (#562). Each operation names its request body
  (with its schema), the items query parameters (`fields`, `filter`, `search`, `sort`, `limit`, `offset`, `page`, `count`,
  `aggregate`), `?preview`, the bearer token (`bearer` security scheme), a schema for each success answer, and its error
  answers as problem details (`application/problem+json`), with a `default` problem answer for any other status. Request
  bodies are described as not required, because release 0.1.0 described none. `PUT /fields/{collection}`, `POST /relations`
  and `POST /relations/convert` are in the document now. The document says pages count from 1;
  `page=0` is still read as page 1. `GET /roles` lists only `sort`; `GET /jobs`, `GET /activity` and the versions of an item list
  only `limit`, `offset` and `page` (and `sort` for the activity), and the versions of an item now page with `page` too.
- **The collection table keeps your place** (#257). Page, page size, search, sort and filters are in the address (the same history entry), so Back from
  an item and a reload land on the list as you left it. A relation column sorts by the name of the related item (the API takes `sort=author.name`);
  the search box asks the list once after a pause of 250 ms, not for every key; `/` focuses the search box; nothing in the list moves when the panel
  opens or rows are selected (the bar above the rows keeps its height); a Shift-click selects a range; after a page is selected "Select all N"
  selects every match and the delete question says how many items it is; the details panel shows each value in the format of its field (a badge, a
  date as the table writes it, Markdown written out); the buttons of the Columns menu say which column and which way, and the list of columns
  shows when it scrolls. Security: a filter through a relation (`filter[author][email]`) now needs the column of the related item, as a sort does.
- **Validation errors at the field** (#256). The API names the field and a reason code for each problem (`REQUIRED`, `DUPLICATE_VALUE`, `INVALID_VALUE`) in
  the `errors` list of the problem answer, with no text from the database. The item form says each message under its field by the field's label ("Title is
  required", "This slug is already used"), sets `aria-invalid` and `aria-describedby` on the box, and moves the focus to the first wrong field. Required
  fields are checked before anything is sent; typing in a field takes its message away; the banner stays for failures that belong to no field
  ([docs/problems.md](docs/problems.md)). The self-test step `field-errors` saves an empty required value and a duplicate unique value.
- **Tables: clicking a row opens the item straight away** (#252). In the content tables, the Users list, Roles & permissions and the data model, a click on a row (or Enter on
  a focused row) opens its page and closes the right panel; the row is a real link, so Ctrl/Cmd-click and a middle click open a new tab. The quick look stays: the
  preview button at the end of the row, or Space on a focused row, opens the side panel. Selecting rows stays on the checkbox (Space no longer selects). In relation pickers a click still
  picks the item, and lists whose rows have no page of their own (the activity list, the jobs list) keep the click for the panel. The self-test steps that opened
  the panel by a click on a row now press the preview button, and the pages that showed the panel after opening a record open it with the button of the page.
- **A clear structure for the sidebar** (#280). The sidebar is in groups with a heading each: Content (the collections), Data model, People
  (Users, Roles & permissions), Developer (API tokens, Webhooks and the note that the REST API is at `/items`) and System (Jobs, Activity,
  Settings). A heading is a button that closes and opens its group with Enter or Space; what is closed is remembered per user, and the
  group of the page that is open opens when you go there. A collection has a folder (`group`) and a place (`sort`) on its model page and in
  `PATCH /collections/{collection}`: collections with the same folder name are shown together in Content, and a lower place comes first.
  A new migration (`0010_collection_groups.sql`) adds the `group_name` column. The test that lists what the browser may store now
  expects the closed groups as a third thing.
- **Form inputs that take the right values** (#278). A new control, `slug`, keeps what is typed or pasted a slug (lower case, accents written without
  them, every run of spaces and symbols one hyphen, none at the ends: "Hello World! Ünïcode" is `hello-world-unicode`) and can follow another field (`follows`)
  until it is edited by hand; the server refuses a value that is not a slug (`400` at the field), and the demo's article slug uses it, following the
  title. A date box takes only digits and its separators and a time box only digits, `:`, `.`, a space and am or pm while typing (paste is
  cleaned); impossible values still get their message. A number box is as wide as its range asks (ten characters without one), so the value sits
  beside the steppers. The tests that list every control now list the slug too.
- **Simple webhooks** (#242). A webhook has a name, an address (`https://`; plain `http://` only for this machine), the collections and
  events (created, updated, deleted) it listens to and an on/off switch. When an item changes, Headla sends a `POST` with a small JSON body
  (event, collection, item key, time) through the background jobs, with retries and a back-off (six runs in all), and signs the body with an
  HMAC-SHA256 key in the `X-Headla-Signature` header. The key is shown once and sealed in storage (`headla secret rotate` seals it again).
  The Webhooks page under Manage lists them, makes one, changes one, sends a test and shows the latest deliveries with their status; only
  administrators manage webhooks (`/webhooks`, [docs/webhooks.md](docs/webhooks.md)). It is the first entry of the automations domain: an
  action is a file in `crates/services/src/automations/actions/`. Two tables are added (`headla_webhooks`, `headla_webhook_deliveries`).
  The privileges page lists a new resource, `headla:webhooks`, and `can_manage` of `/users/me` has a new field, `webhooks`.
- **Files and the media library** (#3). A file is an item of the collection `files`, so grants and row policies apply to it like to any collection.
  `POST /files` takes a `multipart/form-data` upload (the type is read from the bytes, the size is checked as they come in, and
  `HEADLA_FILES_MAX_BYTES` and `HEADLA_FILES_TYPES` set the limits), `GET /files`, `PATCH /files/{id}` and `DELETE /files/{id}` list, change and
  remove, and `GET /assets/{id}` sends the bytes with headers that keep a browser from running them. A PNG can be resized, cropped and fitted on request
  (`width`, `height`, `fit`, `crop`); the copy is kept, so the second request is a read. The bytes are kept by a storage trait with a local-disk driver
  (`HEADLA_FILES_DIR`). The admin has a media library (grid and list, search, drag-and-drop upload, details with download and delete), the controls
  `image` and `file` and the format `thumbnail` for a field that points to `files`. See [docs/files.md](docs/files.md). The tests that list every
  control and format now list these three too.
- **The admin on a phone** (#258). Below 500 px every field has text of 16 px, so iOS Safari does not zoom the page when a field gets the focus. The
  bar above a collection table is a search and one Filter button (the field, operator and value of a new filter open under it), and the first
  columns on a phone are the title of the item and its status (the other columns are in the Columns menu). Calendar days, the calendar arrows, slider
  thumbs and sort buttons are targets of 44 px, and a dialog fills the window with its buttons in a footer that stays in view. The phone check of the
  self-test now measures the text of every field, the slider thumbs, the calendar of the date field, the filter fields and the fit of each dialog.
- **A compact item header** (#276). The item page has one header: the breadcrumb (which already links back, so the separate "Back to" link is
  gone) above one row with the title and, on its right, Cancel, Delete, Save and the button of the details panel. The header is 93 px high on
  a desktop (it was about 170), the description of the collection is the tooltip of the title, and on scrolling the row stays at the top as one
  bar with the title and the buttons. On a phone the title takes the first line and the buttons the next, each at least 44 px high. The same
  header on every item page, new items and single-item collections too. `PageHead` has two new options, `bar` and `hint`.
- **Revisions, drafts and scheduled publishing** (#26). Every change to an item saves a version (the whole row, who, when, what changed); the right panel
  of the item page lists them, opens one side by side with the item now, and puts it back with *Restore this version* (itself a new version).
  *Save as draft* keeps changes apart while the API serves the item as it is, and *Publish* makes them live. A change can be set for a time (publish the
  draft, or set the status to unpublish) and runs from a job every minute, as the person who set it, with their grants checked again. History, drafts and
  schedules need the right to read and to change the item, and show only the columns the person may read. `HEADLA_REVISIONS_KEEP` (default 50, `0` for all)
  limits the versions kept of each item. See [docs/revisions.md](docs/revisions.md). The count of paths in the OpenAPI document went from 71 to 78.
- **The item form keeps your work** (#255). Leaving the form with changes (a sidebar link, Cancel, a breadcrumb, back, or closing the tab) asks
  "Discard your changes?", and Cancel keeps the edit; a form with nothing changed leaves at once. The Cancel, Delete and Save buttons sit in a bar that
  stays at the top while the form scrolls. Ctrl+S (⌘S on a Mac) saves and stays on the form, and Save has a menu: Save and stay (a new item then opens as
  an item), and Save and add another (a blank form). Save itself still goes back to the list.
  The self-test browser answers every JavaScript dialog itself (alert, confirm, prompt and the leave-site question), so none is ever drawn on a screen.
- **Upgrade safety** (#241). After a release a change only adds, and the build checks it ([docs/upgrades.md](docs/upgrades.md)). An
  API compatibility gate compares the OpenAPI document of the branch with the one of the last release (`release/openapi.json`): added
  routes, optional parameters and fields pass; a removed or renamed route, parameter or field, a narrowed type or a new required input
  fails, unless the change is a major version, listed in `release/breaking.txt` and announced a release before (`deprecated` with the
  `Deprecation` and `Sunset` headers). A test fails for a migration that drops or renames a table or a column, or changes the type of a
  column, unless the old name keeps working in the same migration. An upgrade test loads the project of the last release
  (`release/fixture.sql`: the demo and a collection for every field type and kind of relation), runs this build's migrations on it, fails
  for anything lost or any field gone from the answers of the API (`release/answers.json`), and the full self-test runs on that project
  (`sh .github/scripts/upgrade-test.sh`, `HEADLA_CHECK_RESTORE`). `sh .github/scripts/release-baseline.sh` makes the files of `release/`
  when a release is cut. The policy (semantic versioning, breaking changes only in a major version) is in CONTRIBUTING.md.
- **Decimals are exact** (#253). A decimal field (type `float`, also written `decimal`) is a PostgreSQL `numeric`; a value is written as a number
  or as text and answered as text (`"19.99"`, `"1234.50"`), so typing 19.99 no longer shows 19.98999999999999843681 and 1234.50 stays 1234.50.
  Filters, sorting, search and sums use the exact values, and a value that is not a plain decimal (an exponent, grouping marks, more than 30
  digits) is refused. In the admin the number is kept as text, the stepper adds its step exactly (19.99, 20.99, 19.99, with the places kept; the
  step is 1 unless the field sets one), numbers are shown as typed with the digits grouped for the reader's language (whole numbers too) and
  right-aligned in tables. Breaking: a decimal is answered as a JSON string. Columns made before this change stay `double precision` and
  keep working. See [docs/data-model.md](docs/data-model.md#decimals).
- **Faster dev builds, smaller build directory** (#240). The dev and test profiles write only the line tables of debug info and none for
  dependencies, and keep it unpacked next to the object files; the release profile is unchanged. On the same machine a cold
  `cargo build --workspace` writes 4.66 GB instead of 7.88 GB, the target directory after `cargo test --workspace --no-run` is 14.1 GB
  instead of 23.55 GB, and rebuilding after a change in `admin/` takes 34 s instead of 42 s (numbers in `docs/performance.md`).
  A panic in a test still names its file and line, and a test of `crates/arch` checks it.
- **Sign in with Google, Microsoft, GitHub and any OpenID provider** (#127). An administrator turns each provider on in
  **Settings, Sign-in providers** (client id, client secret sealed with the keyring, who may sign up, with which role and from which
  email domains). The sign-in page then shows "Continue with ..." for the providers that are on. One person has one account with a
  password, any number of linked providers and two-factor sign-in: a provider is linked by a verified email address only when the
  existing account's address is verified too, otherwise only by the signed-in person; linking, unlinking and adding a password to an
  account a provider made need proof of who the person is again; an account never loses its last way to sign in; every link and unlink
  is a security event and an email. The flow is the authorization code flow with PKCE `S256`, `state` and `nonce` (RFC 9700), and
  `docs/asvs.md` has the V10 chapter. New routes: `POST /auth/{provider}/start`, `GET /auth/{provider}/callback`,
  `GET /auth/identities`, `POST /auth/identities/link`, `/auth/identities/fresh` and `/auth/identities/{id}/unlink`,
  `POST /auth/password/add`, `POST /auth/pending`, `GET /auth/providers` and `PUT /auth/providers/{id}`. A provider is one module in
  `services/src/auth/methods/` and one folder in `admin/src/features/auth/methods/`. `headla secret rotate` seals the client secrets
  again. Setup of each provider is in [docs/sign-in-providers.md](docs/sign-in-providers.md).
- **The admin in several languages** (#21). Every visible string of the admin is a message of `admin/locales/en.ftl` (Fluent), and
  Arabic has every message. Each person picks the language in the header or on the account page; it is saved with the account
  (`preferences.language` of `GET`/`PATCH /users/me/preferences`, a language tag; an empty choice follows the browser), and the screen
  changes at once. Arabic turns the layout from right to left; dates and numbers follow the language. A language is one file in
  `admin/locales/`. The build fails for a text written in a component and for a language that lacks a message of English. The text of
  problems the server returns is still English.

### Fixed
- **Only a field that is searched can be searched by its words** (#1008). `full_text: true` is refused (400) on a field whose search is off or
  that is hidden, switching the search of a field off (or hiding it) also takes its "Search by words" switch and its full-text index away, and
  the field editor shows the switch disabled with the reason. A start takes the switch and its index away from each such field of an older
  project: a long text that is not searched, and a hidden one whose search is on, which is found by its letters only from then on. A model
  import reads the switch of such a field in an older export as off.
- **Lists sorted by long text page to their end** (#1010). The `next` of a list sorted by a text of about 2,000 bytes or more was
  refused as `after`, and an export sorted that way stopped after its first thousand rows with a 200. The server now reads every
  cursor it writes, and such an export holds every row, also when items are deleted while it runs.
- **A mistyped `--fixture-only` no longer overwrites the API reference of the last release** (#1014). `release-baseline.sh` refuses any
  argument it does not know before it runs anything, and a fixture-only run no longer reads the answers it does not write.
- **A collection with a single item can't use the ID type "Text you type"** (#1015). Its only item could never be saved, because nobody is
  asked for an ID when a single item is saved for the first time. The API refuses the two together with a 400 that names `is_single`, when
  a collection is made, changed or imported, and the New collection form turns one off while the other is chosen and says why. A
  collection that already has both keeps them; turn `is_single` off with `PATCH /collections/:c` to use it.
- **The item page keeps its room on a tablet, beside the details panel and in every language** (#1023). The buttons of the head stand in a row
  under the title where there is no room beside it, as wide as their words, and never reach past the page. The state chip is as wide as its
  text in English and Arabic, and nothing in the head moves at the first change. In a narrow head the chip says one
  short word, so it still stands beside a title of one line, and a field reached with the keyboard is never hidden under the head. The fields of the form stand one under the other
  when the form is too narrow for two columns, and the bar at the top no longer runs past a window between 601 and 960 px.
- **The drag handle tooltip shows how to move a row** (#1026). The tooltip of an icon button shows its description as a second line under its name, so the handle of a sortable list tells mouse and keyboard users to drag, or to use Space and the arrow keys.
- **Links check keys of the kind the server knows** (#1028). `GET /fields` names the kind of key each link holds as
  `schema.related_key` (`number`, `uuid` or `text`), also when the caller cannot read the collection it points at. The admin's form,
  filter and default of a link read that kind instead of working it out from the collections it has loaded, so a key of the wrong
  kind is caught at the field; an address that filters by such a key shows the server's refusal in plain words.
- **Release archives are byte-identical for the same input** (#1029). The `.tar.gz` archives held the time they were packed in their gzip
  header, and the SBOMs the time of the run and a random serial number, so `SHA256SUMS` changed with every rebuild. All of them now
  carry the time of the release commit.
- **A preference change writes and logs only what the request sends** (#1031). `PATCH /users/me/preferences` without `theme` or
  `custom_theme` (a language or a time zone, for example) no longer writes the stored theme back and no longer adds a theme entry to
  the activity list. Sent beside a theme change, such a request could bring the old theme back.
- **Column widths come from the real text** (#1033). The columns of badges, dates and headings are as wide as the browser draws their words in
  the font of the page, no longer an estimate by the number of letters, and they are measured again when a font arrives. The API tokens table fits
  its card at 1440 px in English and Arabic with every heading, date and role whole, the digits of its dates line up, and the name of a token is never cut: a long one goes on
  on the next line. On a phone the labels of a list's cards take only the room of their words, so a date fits beside them on one line.
- **A formula error that no empty field caused is reported** (#1036). When any field a formula read was empty, every error of the
  formula became an empty value, and a `valid` rule with such an error let the item pass. Now only an error caused by the empty
  field becomes empty; any other error refuses the write with a message on the field.
- **A required rule can no longer be set on a field that only shows linked items** (#1037). On a one-to-many, a many-to-many or the side of a
  one-to-one without the key the rule refused every update that did not send the links again, even when items were linked. Saving such a
  rule is now refused with a message on the field; every other rule works there as before.
- **Look faults of the item form and the data tables** (#1040). The "Saved" chip is as wide as its words, Discard is one word at every
  width, a label stands next to its box when its neighbour has a help text (the help text goes under the box), Now, Clear and the
  suggested tags are as high as the main buttons, Clear keeps its outline when it is disabled, an empty date or time
  shows "Pick a date" or "Time", the form grows on a very wide window, no heading of a table is cut ("ID", "Collection"), and the eye of a row has a tooltip.
- **The `id-types` self-test step reads the ID type hint as people see it** (#1055). It compares the hint under ID type after taking
  out the invisible marks around its two names, so correct text no longer fails the step. The New collection form still offers four ID
  types, Random code first and chosen, as it did before #985. Whether to keep Random code as the default or move to Time-ordered code
  is not decided yet; that choice stays open, and the form and the step change with it once it is made.
- **Admin layout faults** (#1061). The collections, indexes, relations and jobs lists no longer scroll sideways beside other cards, the
  row buttons of the fields list end where the card's content ends on a wide window, "Add field" and "Add index" are as wide as each
  other, "Turn off" and "Make new recovery codes" are as wide as each other (and as "Change password" on a phone, which follows the
  window width), and a field that is written and not shown again says so under its label, after its own help text if it has one. The
  index headings are shown whole, the articles list fits a 1280 px window, the "Default value" and "Help text" boxes have a hint, the
  rename card says "Rename the field", and the confirm dialog has a hint in its password box and two equal buttons on a phone.
  The layout check has a new rule, `fit`, the marks `data-align-ink-end` and `data-same-width`, and it measures the articles, activity
  and data model lists at 1280 px too. The code boxes that show "1 2 3 4 5 6" in the pictures are the self-test pasting that code itself;
  the page shows empty boxes.
  Not done here: the articles, activity and collections lists beside the open panel (#1123), the days box of the activity filter (#1167), the row
  edges of the fields list on a phone (#1168) and the other faults of the pictures (#1169). A long email address in a page title stays whole in
  the title and in the breadcrumb, and the icon tile stays level with its first line, as #568 and #914 decided.
- **Photos of up to 52 megapixels are resized** (#1072). A JPEG or WebP photo of more than 16 million pixels, which many phones take, was sent whole to
  every visitor; now one of up to 52 million pixels gets its smaller copies (a PNG keeps the limit of 16 million). The memory of all
  resizes together stays near 500 MB, about what two pictures of 16 megapixels took before: a photo of more than 26 million pixels is resized alone, a picture is
  no longer held twice, a request that is given up counts until its work ends, two requests for the same copy make it once, and a large copy is
  read from the store in parts while it is sent.
- **A start that makes decimal columns exact no longer blocks requests in a circle** (#1075). When the row policy of one collection read another
  collection and both read a decimal field being changed, a request and the start could wait for each other, and PostgreSQL ended one of them.
  The start now locks a collection before the ones its row policies read.
- **Every key of a nested change is checked before the change is planned** (#1087). A wrong key in a later field, or in an item further
  down, is refused before the fields ahead of it are read. An `id` that is no key at all (`{"id": true}`) is refused in the words of the
  related collection's kind of key ("must be a UUID"), no longer always as "a whole number". A change with too many items
  (1000 in one field, 5000 in one request) is refused before its items are looked at.
- **A list is read again when its cached answer cannot be read** (#1088). After an upgrade, a list request could be refused with a 400
  because the cache still held a `next` of the earlier version. Such an entry now counts as a miss, and the list comes from the database.
- **A refused ID type of a single item says what is wrong** (#1089). `PATCH /collections/:c` that changes a collection with a single item to
  `id_type: text` now answers a 400 that names `is_single`; before, the answer named no field. The message of this refusal also names the
  collection, so the one to put right is found when `POST /model/import` refuses a large export.
- **A failed settings read behind an email's time is logged** (#1098). When the project's time zone cannot be read, a security email
  still goes out with its time in UTC, and the server log now has a warning that says why.
- **Two release builds of one commit give the same checksums, on Windows too** (#1100). The Windows linker wrote the time of the build
  into `headla.exe`. It no longer does, and the release workflow builds every binary twice and stops when the two differ.
- **Two projects can start for the first time on one PostgreSQL server at the same moment** (#1104). A database role that another start makes
  in the meantime is used, instead of stopping the start with "could not create a database role".
- **The theme and the custom colours are saved apart** (#1111). `PATCH /users/me/preferences` with only `theme` or only `custom_theme`
  writes and logs only that one, so a choice and colours saved at the same moment both stay. The answer shows a language, a time zone or
  a theme that another request saved in the meantime. A stored custom theme that no longer passes the checks no longer hides the choice
  of the light or the dark theme.
- **The start repairs the search switches without checking the rest of the field** (#1116). A stored option or default that today's checks
  refuse no longer keeps the server from starting when the start takes the "Search by words" switch or the search of that field away, and the
  server log names each field the start repaired and what it lost.
- **A filter on a link names the item in a large collection too** (#1121). The chip of a filter on a linked item showed the item's id
  when the item was not among those the value list offers (the first 200). The admin now looks such items up by their ids, one request
  for each link, so the chip and the value box of the filter panel show the item's label. An item the person may not read keeps its id
  in both, and stays in the filter when another item is chosen. The value box of several choices grows with its rows of chips.
- **A request is no longer ended when a start makes decimal columns exact and its collection reads two of the locked ones** (#1125). The start
  now also locks each collection whose row policies lead to two or more of the collections it locks, before those. Such a collection cannot
  be read or written during the change.
- **The refusal to change an administrator's account comes first** (#1129). A caller who is not an administrator and sent a weak
  password, a malformed email address or an unknown status for an administrator got a validation error. They now get the `403` that
  says why, before the values are checked and before a password is hashed.
- **Tests that run side by side no longer take another run's waiting statement for their own** (#1147). The test of the
  full-text index build, the self-test's wait for a session renewal and the clean-up of a test schema looked at the
  connections of the whole database server; they now look only at their own database, and an architecture test holds
  every such statement to it.
- **The merge gate tests functions that return `ApiResult`** (#1149). Their bodies are now replaced by `Ok(())`, `Ok(true)` and the like, and
  by an error; before, every such change was one that does not compile, so a function without a test that checks its answer passed unseen.
  The gate reports the share of the changes that did not compile, and fails for a changed function that has no other kind unless
  `.github/mutants-unviable.txt` lists it with a reason.
- **The tick of a disabled checkbox can be seen** (#1155). It was white on light grey; it is now dark on a grey fill, and the
  words of a disabled checkbox, radio button or switch are dimmed, so it is told from one that can be changed.
- **The role boxes of a person say why they are disabled** (#1155). The boxes that can be changed come first; the disabled ones follow, with
  the reason right under them, and it speaks of giving a role and of taking it away. On a phone the roles are one list. On the page of an
  administrator every role box is disabled for anyone who is not an administrator, with one reason, instead of a refusal after Save. A
  person who may only read users no longer gets a reason per role under the read-only notice.
- **The merge gate mutates the modules of registry folders** (#1159). Their `mod` lines are generated, so the mutation tool never
  found the files: a change of a file codec, a filter operator or a control passed with nothing tried. The gate now shows the tool
  these lines in its scratch copy, and a changed file that the tool does not reach fails the gate by name.
- **The API reference names every `409` of a change of a person** (#1163). The change, the removal, the ended sessions, the two-factor
  reset, the unlock and the invite sent again are refused when the roles of the person changed after the request was checked, and a
  change also when it takes away the last active administrator or its new email address belongs to another person. The reference listed
  no `409` for most of them.
- **Filters on linked items and the sign-in page: gaps closed** (#1165). A filter on a linked item names it also when the address spells
  its key another way (an upper-case UUID, `007`), a filter on a one-to-one link offers and names items as one on a many-to-one does,
  and an item whose name is still being looked up stays in the filter when another one is chosen. The sign-in page no longer stays
  empty when the server does not answer about its look: after five seconds the form comes with the default look.
- **Rules and filters about "today" and "now" hold to the moment** (#1166). Where the clock goes back from 01:00 to 00:00 (Havana, the
  Azores), a day has two midnights: `today` is now the first of them, so the rows of that hour are no longer left out. A read whose
  filter or row policy names `today` or `now` is no longer answered from the cache, where rows stayed readable for up to a minute after
  their time was over. And a wrong key beside a known function, such as `"offset": "-1h"`, is refused with what the function takes
  instead of "Unknown function".
- **Fields and collections lists on a phone** (#1168). The "…" menu of a field row ends where the Columns button above it ends, and the
  drag handles start where the card's content and its title start. The 44 px touch targets of the menu and the handle no longer have a
  transparent side border: the box is the drawn button and the rest of the target is a hit area. The layout check has a new mark,
  `data-align-ink`, for the start edge.
- **Look faults of the #1061 review pictures** (#1169). The item page with the right panel open: the collection tile is centred on its title, the state
  chip stands beside the title, the buttons stay beside it while the head is 32 rem wide (Discard and Delete are their icons there). A version of the history names its fields by their labels, not their keys. A read-only value says why it is
  locked ("Read-only for your role", "Read-only: set in the project"). The media library search box fills its row. A moment in a phone card is one line,
  the two buttons of the tokens head are as wide as each other, and the role of every signed-in person reads "Everyone signed in" in the tokens list. The
  collections an import adds have a header over their two columns. A crumb of the breadcrumb is isolated in right-to-left pages. The self-test step `look-1169` measures each of these (and the Articles ID column, the Activity filters, the form labels, the
  tags box) at the widths the issue names, takes the pictures, and the steps `write-only-field`, `model-import` and `reauth-field` measure their own
  screens. Every sentence that takes a value of the project (the name of a collection, a field, a role, a file or a provider, an address, the value of a filter) gets it set apart from the words around it, page titles included, so a Latin name in an Arabic sentence keeps its order (an arch test reads every message call), and the demo's collection of settings says its label in its data ("Site settings"), which the admin shows in Arabic; a collection a project makes with the same key and no label keeps the words of its key, and another collection with that label keeps the label (#1324). A field the role may never change says so also while a rule locks it. Fields side by side keep their rows when a label wraps on the password form, the e-mail settings, the collection settings and the two-factor form too. What stays open is one issue draft (a name per language for the collections a project makes itself) and the radio "Clear the choice" button, whose common 36 px height is kept; the Collections list
  beside the open panel is part of #1123. The item page keeps its buttons beside the title from a head of 36 rem (the right panel open at 901 px), and from a window of 1024 px from a head of 32 rem (the panel docked from 1200 px), measured at 901, 1024, 1200, 1280, 1340 and 1440 px.
- **Tooltips close and stay as they should** (#1177). A pointer that rests while the page changes no longer keeps the tooltip of the button it left, a tap on a tablet shows no tooltip, leaving a tooltip that the keyboard showed keeps it, and a table that leaves the page before its tooltip closes no longer causes an error.
- **A change of a role or an access policy writes only what the request sends** (#1180). Two changes at the same time, one of the name
  and one of the description, no longer undo each other. Renaming a role runs the name check of a new role: an empty name is refused,
  and so is a name that another role or an access policy has in any case.
- **Item form with the details panel open** (#1186). On a tablet (901 to 1199 px) the panel now slides over the page, so the form keeps a readable width,
  and the Body row has the same gap above it as every other field.
- **Files library toolbar and cards** (#1187). The search box and the two view buttons are one height, and the cards share the room left of the details panel instead of leaving a wide gap.
- **A resized copy is made by one request, and a large one takes less memory** (#1191). Several requests at the same time for the same copy of a small
  picture each made it; now one makes it and the others wait for it, as for a large photo, also when the first request is given up. A copy that was just made and kept no longer
  fails when the file store does not answer a second question about it. A crop no longer holds the picture and its part side by side, and a PNG is
  written straight into its file: a WebP picture of 50 megapixels without loss and with see-through pixels takes 381 MB as a PNG, not 573 MB.
- **The merge gate reads every way to name an alias of `Result`** (#1202). Two files may each have an alias of the same name, and an alias
  may be named through a module that a `use` brings in; before, one alias could hide the other, or a valid change stopped the gate. A test
  now fails when the error in `.cargo/mutants.toml` is lost or no longer compiles.
- **A pinned column keeps the width it has when it is pinned** (#1213). It no longer changes with the rows of the next page, and the pinned
  columns after it stay where they are. The width is saved like one set by hand and stays after the column is unpinned; Reset in the
  Columns menu, or Home on the edge of an unpinned column, makes the column as wide as its content again. In a phone's cards a
  pinned column stands in line with the others.
- **The admin no longer signs a person out while their session is still good** (#1230). Every request whose answer sets or clears the
  refresh cookie (a renewal, a sign-in, the code of a provider's sign-in, a sign-out, a changed password or second factor) waits for the
  one before it, and a renewal that a newer token of the same session overtook keeps the session.
- **A change of an administrator's roles is refused before the roles are read** (#1232). A caller who is not an administrator and
  named a role that does not exist for an administrator was told so. They now get the `403` that says only an administrator can
  change this account, whatever roles the request names.
- **The merge gate names each mutant with its line and column** (#1233), so two on one line can be told apart. An entry of
  `.github/mutants-equivalent.txt` without a line is refused: it excused its change on every line of the file. A mutant whose
  crate cargo did not compile fails the gate as "not compiled", since its tests ran on the unchanged code.
- **Leaving a page or dialog while a request runs no longer stops the admin** (#1234). An answer that comes after its page or dialog is gone is dropped where nothing can show it, in the import of a data model and eleven more forms. While an import runs, its dialog stays open: Cancel, the close button, Escape and a click beside it are off until the server has answered.
- **The S3 file store checks what the store sent** (#1235). A part of a large file is read from a store that ignores `Range`, a file that is
  replaced while it is read no longer fails, and reading a file takes one request, not two. Removing a file lists its resized copies before
  anything is deleted, so a failed list leaves no copies behind without their file. A list whose pages go round ends with an error.
- **`if` in a formula works out only the branch it takes** (#1238). `if(b != 0, a / b, 0)` divided by zero for a `b` of 0, and every write of
  the item was refused with a 400. It gives 0 now. An error in the branch that is not taken no longer refuses a write.
- **A `set` rule sees what the formulas give, and its value fits the field** (#1239). A rule such as "set `shipping` to 0 when `total > 100`"
  read no value on a new item and the old one on an update when `total` is a calculated field. Formulas and `set` rules now give their
  values each after the fields they read, a `set` value for a whole-number field is rounded like the result of a formula, and a `set`
  rule on a calculated field replaces the result of the formula while it applies. A circle through a `set` rule and a formula is refused
  when it is saved.
- **Help a person typed is never put into other words** (#1240). The help text of a field is translated only when Headla made
  that field and the help is still the text Headla wrote for it. Before, any help that equalled a built-in text was shown
  translated, and a translation typed over it was saved in English.
- **The activity log names every system collection** (#1241). Entries about webhooks, relations, indexes and the project itself now show the
  collection's name in the language of the admin. An entry about a webhook opens that webhook; an entry about a relation, an index or the
  project has no link, where it used to lead to an items page that does not exist.
- **The API document describes four inputs and answers as the server takes and sends them** (#1242). The bytes of `GET /assets/{id}` are binary
  content in every media type the server sends, not a list of numbers. A new schedule lists its actions (`publish`, `change`) and gives
  `run_at` as a date and time in UTC. The `limit` of `GET /jobs`, `GET /activity` and the versions of an item says that it starts at -1.
  A client generated from the document now matches the server there.
- **The icon-button rule cannot be passed by writing the button another way** (#1247). The architecture test takes only an `aria-label`,
  or the `label:` of a component that draws it as the name; it matches properties as whole words, so `subtitle:` is no title; and it
  sees an icon drawn by an imported `icon(` or by a longer path.
- **A database fault no longer signs a person out of the admin** (#1251). A renewal of a browser session now asks whether the person may use
  the admin, and reads the account and its roles, before it replaces the refresh token, and the cookie is removed only when the session has
  ended or the person is refused. A sign-in that fails after its session was made ends that session. After a change of the own account the
  question is asked again when it fails, and an answer of `"session": "ended"` means that the session has ended. The API reference names the
  403 of `POST /auth/pending` and `POST /auth/{method}/start`.
- **A second save on a person's page no longer undoes somebody else's change** (#1257). The form kept the values it was opened with, so
  a field another person changed meanwhile was sent back with its old value, and a person with a limited grant was refused for a field
  they had not touched. After a save, every field that was not edited now shows the stored value, and roles given or taken away by others
  stay so. A new field of the requests that add or change people cannot be left out of the check of a grant's column list.
- **A read-only rule on linked items locks the links** (#1296). On a one-to-many, a many-to-many or the side of a one-to-one without the key
  the rule refused every update that sent the links, also the same ones, and let `null` remove them all. The server now compares the links
  sent with those there are: the same links pass, and a request that links or unlinks an item is refused. The Rules tab of such a field no
  longer offers "Required" and "Set a value", and a required rule that a project stored on links before it was refused no longer stops
  changes to other fields. The parts of a rule in the Rules tab no longer overlap.
- **Leaving a page right after changing your password no longer signs you out or drops the change** (#1298). A changed password or second factor, new recovery
  codes, a change of your own account and the delete of a role you hold replace the refresh cookie, as a renewal does. The browser now
  finishes these requests for a page that is left or reloaded, so the new cookie always arrives. The new access token is also kept before
  the next request in line is sent, which saves a needless renewal, and it is not kept when the person signed out meanwhile.
- **An empty field that may hide an error no longer refuses a write** (#1300). Three cases of a calculated field or a form rule: a formula
  that needs a list from an empty `json` field, a condition such as `has_qty && round(price / qty, 2) > 5` with an empty `has_qty`, and a
  formula with a large text or list. Each is empty again, not an error. In the last case the search for the cause of an error now has a
  limit, so one write cannot cost over a hundred times the work of its formula.
- **A list keeps room for its heading and three rows** (#1302). In a low window or with the largest text a list that fills its page was squeezed until no row showed. Now its card stays as tall as its heading and three rows and the page scrolls instead; a list with fewer rows stays as low as its rows. The step `layout-faults` checks, in the activity list and a Settings hub list at 1200 x 800 px with the largest text, that the heading, three rows and every footer button can be scrolled into view, and that a list with no rows leaves no floor on its card.
- **The page header is whole at the largest text size** (#1305). At 1200 px "Sign out" was cut off. The search box now gets narrower first, then the name and
  e-mail go, then the words of "Sign out" (its icon stays with its name), earlier the larger the text. The self-test step `reading` checks every
  button of the header from 1440 to 390 px, in both directions of writing.
- **Presets hold in drafts, scheduled changes and changed grants** (#1309). Changing a grant keeps its place, so another grant's preset no
  longer wins by surprise. A draft or a scheduled change remembers which fields presets filled in and works them out again when it is
  written: a preset changed or removed since no longer blocks its author, and a person who may write what was sent can publish it.
  A preset no longer replaces a value that was sent to the draft before.
- **Built-in help follows only the fields Headla made** (#1313). A `link_order` field in a collection that is no junction, and a field
  of `files` that is not made the way Headla makes it, keep their help as it was typed. A field Headla makes that is made again
  with its translated help is saved in English, so each reader still gets it in their own language.
- **A collection can no longer have the name of one of Headla's own things** (#1315). `indexes`, `access_policies`, `row_policies`, `grants`,
  `settings`, `project`, `sessions`, `api_tokens`, `webhooks` and `jobs` are reserved like `users` and `roles`, because the activity log
  took entries about the items of such a collection for entries of Headla itself. A new collection, an import and a rename refuse these names.
  Rename a collection that already has one, and the entries made from then on link to its items. The log is append-only, so older entries
  keep the old name and still read as entries of Headla itself: they have no link to the item, and those of `api_tokens`, `jobs` and
  `webhooks` link to Headla's own page of that name instead.
- **A wrong address in a setting stops the start** (#1317). A `HEADLA_PWNED_URL` that is no web address (for example `htt€p://x`) was
  accepted in silence, and the check for leaked passwords then let every password pass. A wrong `HEADLA_PUBLIC_URL` went into the links of
  invites and password resets. Headla now refuses to start with either and names the variable; spaces around an address do no harm.
- **A page that has just opened no longer takes the keyboard focus from a control inside it** (#1329). Opening a picker or clicking into a
  field right after a page change keeps the focus there; the heading takes it only when nothing in the page has it.
- **A job worker keeps looking for jobs on a busy database** (#1329). After a look at the queue that took longer than the pause between two
  looks, a worker did nothing for up to 30 seconds; now it goes on, and a job queued meanwhile starts at once.
- **A refused sign-in says the right reason** (#1334). A provider's sign-in that is refused because of the switch "May use the admin"
  comes back with `sign_in_error=no_admin`; every other refusal (`refused`) says again what to do: ask for an invitation, or link the
  provider first. The sign-in page shows one reason at a time and forgets it when a new sign-in starts, and a person who is refused
  although the password is right no longer sees the boxes marked as wrong. On the Details tab, the signed-in role says what cannot be
  changed, the label of "May use the admin" is drawn as the other labels, a reader sees a help line under it that fits "Yes" and "No",
  and the anonymous role no longer shows it. "No key" reads as a value like the others, not as an empty list, and the four tabs of a role fit
  a 360 px wide screen.
- **A formula that reads a `json` field is accepted when it works with one of the values the field can hold** (#1336). Saving a field tried
  its formula and rules with a text in each `json` field, so `max(scores)` was refused although `scores` can hold a list of numbers. The
  check now tries numbers, texts, dates, yes and no, and lists. An error of another field is still refused, and a `json` field can have a
  formula that gives any kind of value.
- **An item that is changed and linked in one request is written once** (#1344). When a one-to-many or one-to-one field changed an item and
  linked it in the same request, Headla made two writes, and form rules judged the first one before the item was finished: a lock or a
  required rule on the link could refuse a change that the item itself accepts. The change and the link are now one write with one activity entry.
- **An API token can require two-factor sign-in for its own role** (#1346). Turning the rule on for the role of the token, or for a role
  it is based on, was refused with `409` "Set up two-factor sign-in for your own account first", which a token can never do. The
  refusal is now only for a person whom the rule would limit to the setup.
- **The access panel says which part was saved** (#1350) when the server refuses the access after its rule, or the removal of the old rule
  after the access.
- **A person whose details are hidden from you** (#1356). Their page offers no password box when your role does not show their status, and
  says why. The details, the versions and the draft notice of an item call someone whose email and name you may not read "Someone you
  cannot see" instead of showing their id.
- **A renamed field is renamed in drafts and scheduled changes** (#1358). A draft or a scheduled change saved before the rename of one of
  its fields still held the old key, so publishing or running it was refused. The rename now changes the key there too, in the same
  transaction.
- **A date with a time and a zone reads in the right order in Arabic** (#1361). The zone is joined after the whole time in every language
  and at every place that shows one, also in the exact time of a token and of the activity page. A date in a list cell is isolated from the text around it,
  so that text cannot change its order.
- **The log of a changed base is right when two changes overlap** (#1387). The entry holds the base that the change replaced, read in its own
  transaction. `POST /roles` answers an `ip_allow` that is not a list of texts with an error on that field, as `PATCH /roles/{id}` does.
- **The icon rules see every way to draw an icon** (#1392). The architecture test for icon-only buttons counts an icon component inside an
  `if` or `match`, knows every component that draws only an icon, and follows a module alias and a `super::` path to the icon helper.
  The rule for icon names compares the names of those calls with the pinned Lucide set too.
- **A database fault during a renewal never costs a session** (#1398). When a person changed their own account while their session was being
  renewed, the renewal read the account again after it had replaced the refresh token, and a fault of that read lost the session. Now the
  token is used last, in one statement that also checks the session: when the session has changed since the account was read, nothing is
  replaced and the account is read again. A session whose person was signed out or suspended meanwhile ends in the same statement.
- **The model export is whole or an error** (#1408). The roles, access policies and grants of `GET /model/export` are read at one moment, so
  a role or policy deleted meanwhile no longer leaves a grant without its holder. When they cannot be read, the answer is an error; before,
  it was a file without them.
- **Dates are read to their end** (#1411). A date such as `2026-13-45` or `2026-01-31 garbage` is refused with the name of its field when an item, a
  default value or a preset is saved, instead of failing in the database.
- **Presets stay right when others change the grant or the field** (#1411). Saving new columns for a grant keeps the presets stored at that
  moment and never brings back older ones; deleting a field takes its presets with it, so a new field of that name starts without one. A preset
  of `now` is refused when the field's earliest or latest time does not allow it; a field that holds only a time of day takes it at any hour.
- **The Rules tab of a link no longer offers "Set a value"** (#1425). The core now answers which rule actions a field can have
  (`actions::offered`), and the Rules tab lists only those: a link to another item offers no "Set a value", and a field that shows
  linked items offers neither that nor "Required". A rule that is already saved stays in the list, so it can be removed.
- **A search result with a long title shows where each word was found** (#1433). When a title of more than 200 characters was cut and only some
  of the words searched for stood in its shown part, the hit had no `snippet`, and nothing showed where the other words matched. `GET /search`
  now gives such a hit the line around a word that the shown part does not hold.
- **The fields Headla gives every file stay** (#1447). `POST /fields/files/{field}/rename` and `DELETE /fields/files/{field}` are refused with
  a 400 for the fields every file has (`title`, `filename`, `storage`, ...), and so is `DELETE /collections/files`: uploads, downloads and the
  media library read them by name. The data model page offers neither for them. Fields a project added are renamed and deleted as before.
- **A failure is no longer answered as if the caller had no right** (#1449). When the server could not read who asks or what they may
  read, `GET /server/info` gave an administrator the public answer without the version, and nothing was logged. It now answers with the
  error, and the cause is in the log. The settings, which leave out the warning about the server secret in that case, log it too.
- **A second project on one PostgreSQL server says which right its user lacks** (#1455). Its first start failed with "must be able to SET
  ROLE", or it started and every request failed. The start now stops with the `GRANT` that a superuser has to run, and
  `docs/install.md` shows how to add a second project, with a Redis of its own.
- **A `set` rule replaces a formula that fails, and one that does not apply refuses nothing** (#1457). With the formula `a / b` and the rule
  "set 0 when `b == 0`", a write with `b = 0` was a 400; it now stores 0. The rule "set `a / b` when `b != 0`" was a 400 for `b = 0`
  although it did not apply; its value is now worked out only while its condition holds. The docs say that the model import refuses an
  export with an older circle through a rule and a formula when it would make all fields of that circle, and takes the export when the
  project already has one of them.
- **A role body names the field of a value of the wrong type** (#1461). `POST /roles` answers a `name`, `description`, `admin_access` or
  `based_on` of the wrong type with a `400` on that field, in the same words as `PATCH /roles/{id}`. `PATCH /roles/{id}` now refuses a
  `name`, `key`, `description` or `require_two_factor` of the wrong type too; before, it answered 200 and left the value as it was.
- **The draft, versions and schedules of an item you may read and not change answer `403` with the reason** (#1465). The ten routes
  below `/items/{collection}/{id}` said `404 Item not found.` before; now they say the same as a refused change of the item, and so do the
  versions of a file. An item you may not read is still `404`, like one that does not exist.
- **Two-factor sign-in no longer answers `500` when the server secret is another one** (#1466). After a restore with another
  `HEADLA_SECRET` the key of an authenticator app cannot be opened. Its codes are now refused and counted like wrong codes, a recovery code
  still signs in, and the server log names the cause once after each start.
- **Files and reserved names** (#1470). `GET /files` pages by cursor again (`after`, and `next` in the answer). The fields every file has
  (`storage`, `filename`, …) can no longer be renamed, which broke every download. A collection of a project that got a name such as `settings`
  before it was reserved is answered with `system: false`, and the admin says that it has to be renamed instead of showing Headla's own settings.
  In the media library the address follows the open file, so the same file opens again from a link, and a link to a file that is gone says so and
  what to do next. Text typed while a save runs is kept there and in the item form, which stays open with it.
- **The page of a role based on another says what its members really get** (#1471). A cell of the Access table shows what the role and its
  base give together, so a level of the role no longer hides a Blocked or a wider level of the base; its menu sets the role's own level
  and opens the base, and it does the same for an access policy; "In plain words" counts them and names them; a long name of a base is
  read whole on a phone; and after a new base is saved, the menus and buttons follow at once when it is the person's own role.
- **SIGTERM stops Headla in order** (#1472). `headla` and `headla worker` treat SIGTERM as Ctrl+C: the log export makes a last pass, running
  jobs finish, and the exit code is 0. `docker stop` no longer waits 10 seconds and kills an idle container.
- **What a grant limited to some fields of people is offered** (#1480). "New user" and its form are open only when somebody can be added: with a role
  that may set the address but no password the invite box stays ticked and says why, and the reason stands in place of the form when no invite can be sent
  or the address may not be set. The form of a new person has only what the role may fill in. The Roles tab of a person says why its boxes are locked. The members of a role have Add member and Remove only
  for who may change the roles of people, and an invited person's page shows no closed "Send the invite again" that another role would not open.
  Locked boxes show no example value and no mark of a required field.
- **A field picked behind a link keeps its words in the rule builder** (#1495). After the picker of a rule row chose a field behind a link
  ("Post's Author's User"), the row, its remove button and the sentence showed the raw key `post.author.user_id`. The self-test step for the
  rule builder now measures the room for the text in the field box against the 80 px it had before the condition got its own box.
- **"Allowed addresses" of a role loses nothing** (#1517). Unsaved networks stay while you look at another tab of the role, a save goes on
  when you leave the tab, and the list can't be changed until the saved one is on the page. Save counts a network that is typed and not
  yet a chip, a list of more than 100 networks is refused with the reason instead of being cut, and a screen reader reads the help and the
  reason of a refusal with the input. The help says what the list on show means, and a refused entry is marked in red.
  A box of tags has no empty line under its tags on a phone, and a click anywhere in it goes to its text field.
- **No change of the data model stops uploads** (#1522). `PATCH /fields/files/{field}` changes only the label, the help text, the control, the
  place and the width of a field every file has. Any other option, such as `unique` on `type`, is refused with a 400 that names it, and so is
  a control that does not take what an upload writes. `PATCH /collections/files` refuses `is_single: true`. The data model page offers only
  what can be changed. An option that was changed before can be set back to what Headla made. Fields a project added are changed as before.
- **Headla starts on an empty database when its user is not a superuser** (#1525). The first start failed with "permission denied for schema
  public" on a managed PostgreSQL. A user with `CREATEROLE` who owns the database is enough now.
- **The log names every reason why a two-factor key cannot be opened** (#1527). One damaged value used up the only log line, so a missing
  server secret stayed unnamed until the next start. Each cause now has its own line: one for damaged values, and one for each missing key.
  The page about backups says what the codes of an authenticator app answer after a restore without the secret.
- **An ordered stop lets the open requests finish** (#1529). When Headla is asked to stop, it takes no new connection, and the requests that
  are open get up to 10 seconds for their answer, over plain HTTP and over TLS; before, the end of the process cut them. The jobs stop after
  the web server, and the last pass of the log export comes at the end and takes at most 5 seconds. Give a container 50 seconds to stop.
- **A Headla that is still starting stops on SIGTERM and Ctrl+C** (#1530, #1690). A start that waits for another one or runs a migration ends
  at once with exit code 0, and a migration that is cut is rolled back. With `--demo` the logins are printed as soon as the demo
  administrator exists, also when the content that follows fails, and a stop waits for all of it, so their passwords are never lost. Demo
  content that fails ends the start with its error, also after a stop was asked. Work that hangs, such as a slow name lookup of the database host,
  holds the exit for 2 seconds at most.
- **A version that holds a deleted field can be put back** (#1539). After a field of a collection, or a field a project had added to the
  files, was deleted, putting back a version from before failed with `400 INVALID_BODY` for everyone. The restore now leaves that field out.
- **Choices can be added to a text field, or taken away, by themselves** (#1540). A `PATCH /fields/{collection}/{field}` with only
  `meta.options.choices` was refused (400) when the choices gave the field another control or format, because the options of the old
  ones were checked against the new ones. They now start empty, as they do when the request names another control.
- **Opening an item you may only read no longer fills the security log** (#1554). The item page and its panel asked for the draft, the
  versions, the scheduled changes, the activity and the list of people whatever the person may do, and each refusal was logged as a failed
  authorization (`authz_fail`). They now ask only for what the person may read. After a save the
  rights on the item are read again first, so a save that closes the item to the person asks for nothing they may no longer read.
- **Opening a page of the management no longer fills the security log** (#1574). The filters of the Activity page, the panels of the project
  settings, of a role and of a person, and the pages of the roles, the API tokens and the sign-in providers asked for the people, the roles,
  the API tokens or the activity whatever the person may do, and each refusal was logged as a failed authorization (`authz_fail`). They now
  ask only for what the person may read, and say in words what they cannot name: "Unknown person" in the activity (not "deleted user"), "Not
  shown" for a role (not its ID). The activity also names a permission by its area and action ("Project settings: Edit"), and its sentences say
  "created a user" or "created an API token". A role whose name is a plural already ("Reviewers") reads as "People with the role Reviewers".
- **The checks of the operating page no longer pass by mistake** (#1577). In [docs/security/operating.md](docs/security/operating.md), the backup check
  also searches the previous secrets and those of a keyring file, and says when it had nothing to search for. The check of the server secret asks the
  running Headla, the Redis check names the answer to look for, and the firewall table has the name servers, the time servers and the renewal of the
  certificate. The keyring file of the examples lies in a folder that Headla can open.
- **Resized copies that are not kept cost less and leave room for others** (#1579). One person, API token or address takes at most a quarter of
  the memory for them (or one larger copy), so a slow reader no longer makes the server refuse everybody else. A copy there is no room for is refused
  before the picture is resized, and a browser that has a copy already gets `304` without a new one being made. Counting the copies of a picture
  reads only file names on a local disk, no longer holds up other pictures, and never forgets a copy that is still being written. See `docs/files.md`.
- **The data model of a very large collection can be changed again** (#1603). Two checks before a change ran into the time limit of a query
  and answered `503`. A new required field now only asks whether the collection has an item, instead of counting all of them, and the
  conversion of a many-to-one into a one-to-one takes the time it needs to look for shared targets. Its preview keeps the limit.
- **An old key works in every form of a write** (#1604). The old key of a renamed field was refused in the object of changes of a list relation
  (`{"create": [...], "update": [...]}`), in the batch form of `PATCH /items/{collection}` (`{"keys": [...], "data": {...}}`) and in the
  `changes` of a schedule. All three read it now. When one part of a request may use an old key and another may not, the server log now
  says `authz_fail` with the reason for the refusal, as it does for a request that may not use it at all.
- **One person cannot hold the memory of all uploads, and a failed write leaves no empty file** (#1612). The uploads of one person, API tokens
  included, now hold a half of the upload budget at most, so somebody who opens many uploads and sends nothing no longer turns away everybody
  else. When the store fails after the client has gone, the file without bytes is removed and the failure is logged. A `title` or `description`
  that is too long is told so as a text, no longer as a file.
- **A file that cannot be written leaves nothing behind** (#1619). When the disk was full, the local driver left a half-written temporary
  file in its folder that nothing cleaned up. It now removes that file.
- **A rebuild of the row policies gives its turn back at once** (#1620). It kept its lock in PostgreSQL until its connection was closed
  in the background. A program that set up a project and then waited for a second one without a pause could stop that one for as long as
  it waited: a server that a test started did not answer within a minute.
- **A write that names a field by its old and its new key is refused** (#1623). While the old key of a renamed field still works,
  `{"name": "a", "title": "b"}` (`name` is the old key of `title`) saved one of the two values and nobody was told. It is now a `400` with
  the answer of a field that does not exist, and nothing is saved; this also holds for nested items, the `data` of a batch and the
  `changes` of a schedule. The two keys in two items of a list still work.
- **A file changed through a relation field of another item keeps the rules of a file** (#1626). A one-to-one with
  `{"id": 5, "filename": "x.exe"}` kept that name as it was sent, and a fact Headla reads from the bytes (`type`, `size`, `checksum`) could be
  written this way. The name is now cleaned and gets an ending of the file's type, and such a fact is refused with a 400 that names it.
- **A file is renamed also while its store does not answer** (#1626). The name then goes by the type found at the upload; before, the whole
  change failed, a title or description sent with it included.
- **The published documentation is true and fit for readers outside the project** (#1627). The pages no longer say that the S3 storage, a search
  language for each collection, the image and file controls and the allowed addresses of a role in the admin are still missing, and the quick
  start clones the repository first. They name no issue number, no internal decision and no test, and an architecture test keeps it so.
- **A slow download goes on when the server has no free file descriptor** (#1629). At the end of the 30 seconds in which nothing seemed to
  move, Headla opened a second handle of the connection for one last try; with no free descriptor it disconnected the client, also one that
  was still reading. The last try needs none now, and any other error of the connection keeps its own text in the log. "Slow
  clients" in `docs/connections.md` says what the limit does not reach: the last part of an answer that the system already holds.
- **A lost database connection is no refusal** (#1631). When the database dropped the connection while the item of a single-item collection was
  looked up, a caller with the right got `403 PERMISSION_DENIED`; the answer is now `503 TEMPORARILY_UNAVAILABLE`, for the current key and for
  an old one that still works. A connection that PostgreSQL ends itself (a restart) gets the same 503 everywhere, and no longer a 500. When
  the old keys can't be read, the answer is that error and not the one of an unknown key. The security event of a look-up that was refused
  names the actor.
- **An export of items that link very many others makes fewer reads in vain** (#1632). It keeps the size of the batch that fitted, and tries a
  larger one only after four such batches.
- **A list of very many items shows its linked items** (#1632). With `HEADLA_MAX_LIMIT` above 65,535, a read of that many items with a field
  such as `tags` failed with a server error, because one statement of PostgreSQL holds no more values. The links are now read in parts.
- **People and roles are read page by page** (#1633). The people page of the admin and every list that offers people or roles work with more
  of them than one answer holds (10,000, or `HEADLA_MAX_LIMIT`). `GET /users` and `GET /roles` now refuse `page` without a `limit` with a `400`;
  they answered the whole list for every page before. `GET /users/me/abilities` says the most entries an answer holds as `max_limit`.
- **A scheduled change ends as failed also when the rights cannot be read** (#1641). When the rights could not be loaded while a change failed, that
  change and the rest of the same run stayed `running` for ever. It now ends as `failed` with a general reason, the log has the cause
  (the code and the fields of the refusal, never a value), and the others still run.
- **The refusal of a key given twice is short, and a JSON body is read once** (#1646). The `detail` of the `400` repeated the key in full,
  so it could be nearly as large as the body; a key of more than 64 characters is now cut after them. The check no longer reads
  every body a second time: the route gets the values the check has read.
- **The answer to a list of items names every item that was saved** (#1648). When the items of `POST` or `PATCH /items/{collection}` could
  not be read back after they were stored (the database stopped answering, or the caller may not read them), the answer held fewer items,
  or none, and the caller could send the list again and make them twice. Such an item is now answered with its `id` alone, as a single one
  is. A list of several new items for an empty single-item collection is refused because it is too long; the message no longer says that
  an item exists.
- **A list of people or roles leaves nobody out when it changes while it is read** (#1656). The admin reads a list that is longer than one
  answer page by page. It now reads the pages once more to see that nobody was deleted meanwhile, and reads the list again when somebody
  was. It also asks how much an answer holds when it does not know that yet, so a long list is no longer refused. `GET /users` and
  `GET /roles` with a `limit` read the roles and the members of the page only, not those of everybody.
- **A short failure of the database ends fewer requests** (#1678). When the old keys of renamed collections and fields can't be read, they
  are read once more before a request to `/items`, `/collections` or `/fields` is answered with an error, and the log names the first
  failure. A read that was ended at the time limit (`HEADLA_QUERY_SECONDS`), or that failed after a wait
  of a second or more, is not made again. A message to the database that Headla formed wrongly (`08P01`) answers `500` again, and no longer a `503` that asks to try again.
- **An export that is refused is refused at once** (#1680). A missing right (`403`) and a wrong field, filter or sort (`400`) are answered
  before the export waits for its turn; while every turn was taken, such a request waited up to 10 seconds and got a `503`.
- **The refusal of a body of the wrong shape is short** (#1685). The `detail` of the `400` repeated a wrong text, or a field or variant
  the route does not know, in full, so it could be nearly as large as the body; such a text is now cut after 64 characters.
- **The item form tells apart choices that load, that could not be loaded and that are none** (#1698). When the choices of a relation field
  could not be loaded, the field is locked, says what it holds (never a key) and why, and a save keeps its links, instead of saying that there
  is nothing to pick. A page you may only read says it too. While the choices load, a saved tag cannot be removed before its name is there.
- **A relation field links or changes files, and never makes one** (#1699). `POST /items/articles` with
  `{"banner": {"filename": "a.png"}}` made a file without bytes: the library listed it, and `GET /assets/{id}` answered 404. A new file in a
  one-to-one, one-to-many or many-to-many field is now refused with a 400 at that field; upload the file first (`POST /files`) and link its
  `id`. The item form no longer offers *Create new* for a one-to-one to the files.
- **A refusal repeats at most 64 characters of a text that was sent** (#1705). Messages that name a wrong field, type, collection, role,
  value or path repeated it in full, so the `detail` and the `errors` of a refusal could be nearly as large as the body; such a text is
  now cut after 64 characters.
- **The refusal of a control, a format or their options is short** (#1713). A long name, option or colour that does not exist was repeated
  in full in the refusal, which could be nearly as large as the body; such a text is now cut after 64 characters.
- **The setup page takes an error away as soon as the form changes** (#1715), so it no longer contradicts the ticked password rules. The
  focus ring of a switch is on the switch itself, not around its words, and a label on two lines leaves no word alone on the second.
- **A demo start that was killed half-way no longer shows logins that do not work** (#1719). When `headla --demo` was killed after it
  had saved the demo accounts and before the demo was finished, the next start printed new passwords that opened no account. It now refuses
  to start, says why and names `headla db reset --demo`, which makes the demo again. A demo start that fails while it adds the content
  names the same command.
- **A stop under load cuts no client that had connected** (#1721). When Headla is asked to stop, it closes its port and still serves the
  clients that had connected but were not taken yet, over plain HTTP and over TLS, also when their handshake is under way. A closed output
  (`headla serve | head`) no longer cuts the open requests at a stop, a web server that ends by an error gives the exit code 1 and a line in
  the log, and a log export sink that is stuck no longer keeps the last entries from the other sinks.
- **The global search finds items with very long texts** (#1731). A collection whose best hits held more than 64 MB of text together was missing
  from the results. It is now read again with fewer hits, down to one, and `matching` still says how many there are.
- **The activity log reads in words** (#1740). The changes of a webhook are named in the language of the admin and its events read "Created,
  Updated, Deleted"; a switch reads Yes or No and a list of values has no brackets, for every collection. An entry about the settings calls
  its item "Project", and an Arabic title keeps a Latin name or id apart from its brackets. The filters stay on one row beside the open
  panel at 1440 px, the close button of the panel keeps the gutter of the panel, and two saves in a row show one message.
- **The offer to require two-factor sign-in survives a failed request** (#1740). When the status of the person's own two-factor sign-in
  cannot be read, or the change of the role is refused, the page says so and keeps the notice; before, it sent the person to the account
  page or took the notice away although nothing was switched on. A person whose right to change the settings leaves out
  `two_factor_offer_closed` no longer sees a notice that they cannot answer. When the role was changed and only
  the answer could not be saved, the next press or the next visit of the start page saves the answer. "Require it" also switches the
  requirement on when somebody else has answered "Not now" meanwhile.
- **The UTC tag of a time box no longer touches the clock button** (#1746). A date and time field keeps a gap of 0.5rem between the zone tag and the clock button, and the clock button sits as far from the border as the calendar button of the date box.
- **A refusal lists at most 20 choices and repeats at most 64 characters of a formula** (#1754). The message about a value that is none of
  the choices of its field listed them all, and so did the one about a formula that reads an unknown field with the fields; they now list
  the first 20 and say how many more there are. The message about a formula that cannot be read repeated the whole line for each error in
  it, up to more than a megabyte; it now names one error and shows the part of the line around it. The message about a formula that cannot
  be worked out cuts the names and values it repeats.
- **The pages of people work without the right to read roles** (#1759). A role that may read people but not roles saw only an error on Users and
  on the page of a person, and each visit was logged as a failed authorization. The pages now ask for the roles only when the person may read
  them; without them the list has no Role column, the page of a person no Roles tab and no line of roles in its panel, and the form of a new
  person no choice of roles.
- **More limits on the page of limits** (#1768). [docs/limits.md](docs/limits.md) now also has the wait for a database connection, the delivery of
  a webhook, the sending of an email, the life of an access token and of the links in emails, the log export, the files store, the name of a file,
  the mail password, the client id and secret of a sign-in provider and the texts in the options of a control or a format. A test refuses a public
  constant that is named like a limit or a time and is neither on the page nor on a list with the reason, and the message of a refusal takes its
  number from the constant. A client id that is too long is refused with "At most 300 characters."
- **The table of connections is held to each place in the code** (#1769). The test of "Every connection" in `docs/connections.md` counted
  files, so a second connection in a file that a row already named passed. It now compares the number of places, knows more ways to
  make a client, a pool or a mail transport, and refuses a row that names no file.
- **Saving a draft no longer answers with a server error** when somebody discards it at the same moment (#1771).
- **A search of a large collection with a link is fast again** (#1772). A word was also looked for in the titles of the related items in a way
  that no index could answer, so PostgreSQL read the whole table: about 0.4 seconds for 100,000 items instead of 2 milliseconds. A related
  collection is now searched only for a word that one of its titles holds, and PostgreSQL no longer compiles the statements of requests (`jit`).
- **A search of a small collection no longer reads the large collection it links to** (#1777). When a row policy limited the related collection,
  each word of a search read all of it: about 0.6 seconds for 1,000,000 items. A collection of fewer than about 5,000 items now looks up only
  the items it links to, which takes less than a millisecond for 50 of them.
- **A coloured choice can be removed or renamed by itself** (#1783). A `PATCH /fields/{collection}/{field}` with only
  `meta.options.choices` was refused (400) when a choice that had a colour was no longer in the list. The colours of choices that no
  longer exist are now dropped from the stored `control_options` and `format_options`; options that the request brings are still checked.
- **A blank `DATABASE_URL` or `REDIS_URL` counts as not set** (#1785). Headla then uses the default address, as the documentation says,
  and no longer an empty one. The self-test and benchmark runner reads the database address and the demo password also from the files that
  `DATABASE_URL_FILE` and `HEADLA_DEMO_PASSWORD_FILE` name, and stops with the reason when one cannot be read.
- **A refusal repeats at most 64 characters of a stored name or title** (#1794). The name of a role, an access policy or a row policy has
  no limit of its own, and a message repeated it in full. Of a list of such names, and of the items that share a target when a link is made
  one-to-one, a refusal shows the first 20 and says how many more there are.
- **A start that lacks a right on the database names the whole cause** (#1800). A database user that holds the roles of Headla
  `WITH SET FALSE` now gets the `GRANT` to run (it says `SET TRUE`, which such a user needs) instead of "must be able to SET ROLE" or a
  project that fails every request. When the sentence about the roles hides another error of a migration, the log keeps that error.
- **A failed read of the roles is told on the pages of people** (#1802). When the roles could not be read, for example because the network
  dropped, Users showed everyone as "Not shown" in the Role column, and the form of a new person had no roles to choose without a word, so a
  person could be saved without one. For a person who may read roles, these pages now say under their heading that the roles could not be
  read, and why, with a button to try again. Until then the list leaves out the roles and the selection, and the forms stay closed. A form
  that is open already stays, with what was typed in it, and people ticked before are no longer selected. On a phone, the description under
  the title of a page uses the whole width.
- **A theme chosen right before a reload stays** (#1804). On a busy server the reloaded page could ask the account before the save of
  the choice had reached it: the page then went back to the older theme until the next reload. The admin now keeps a choice of the
  theme, the text size, the font, the language or the time zone in the browser until the account has answered it (at most one minute);
  the next page shows it and saves it again.
- **The page of the rule operators says which value each one takes** (#1811). `docs/reference/access-rules.md` now tells one value, a list,
  two bounds and `true` or `false` apart, as the server reads them; before, it said "Takes a value." for nearly all of them.
  [docs/permissions.md](docs/permissions.md), [docs/queries.md](docs/queries.md) and the README link to the page.
- **A closed output no longer ends a start** (#1813). `headla --demo | head -1` could end the server while it printed the demo logins and
  leave a half-made demo that no later start completed. A start, a worker, `headla db reset` and `headla secret rotate` now go on when
  nobody reads what they print.
- **A formula that reads a member of a `json` list, or several `json` fields, is no longer refused for one kind of value** (#1828).
  `scores[0]` in a text field and `flag ? upper(name) : 0` were refused with "gives a number", although other values in the `json` fields
  give text. The check now tries lists of texts, of yes and no and of dates as well, and leaves the kind open when several `json` fields
  work only with some values. When a `json` field picks a branch, as in `flag == true ? name : 0`, the kinds
  of every branch count. A refusal names every kind of value the formula gives, not only the first.
- **A search of few items no longer reads the whole collection they link to** (#1831). PostgreSQL could still choose to do so from a few hundred
  items on (about 0.1 seconds for 1,000,000 linked items, now 8 ms for 4,999 items), and a search of a large collection did so even when the
  filter left only a few items that are quick to find.
- **An error in the branch of a formula that no sample value takes is refused when the field is saved** (#1832).
  `if(a > 0, 1, upper(a))` with a number in `a` was accepted, and a later write of an item was refused with a 400. Saving the field is
  refused now, for `if` and for `? :`. Only an error that every value gives counts, so `if(b != 0, a / b, 0)` stays allowed.
  An error that depends on the time (`now()`) counts as in doubt and refuses nothing.
- **Dates with a zone stay in order in Arabic** (#1834). The dates of the schedule, activity, jobs, item history, sessions, webhook
  deliveries and server status are isolated from the text around them, as the tokens and users lists already were.
- **The S3 file store checks its answers more closely** (#1839). A resized copy that is written while its file is removed is removed with it, not
  left for the nightly sweep. An object that comes without a `Content-Length`, for example through a proxy that sends it in chunks, is read up
  to the size limit instead of failing. A picture that grows between the question for its size and its read no longer passes the 64 MiB limit of
  a resize, with any storage driver.
- **Headla fills in `link_order` only in a junction** (#1840). A UUID field of that name in any other collection keeps the value a request
  sends, and a preset may fill it. The `link_order` of a junction can no longer be renamed (400), because new links would then get no order.
- **An item that goes with another one takes its versions, draft and scheduled changes with it** (#1852). When the database deleted an item
  because the item it is linked to was deleted (`on_delete: CASCADE`), what Headla kept of it stayed behind: a new item with the same key
  showed those versions, and a waiting change ran on it. Triggers of the database now forget them in the same transaction, also for a delete
  by SQL. The first start of this version adds the triggers to the collections of a project and removes what was left behind.
- **Versions and the activity log keep every digit of a decimal** (#1855). `GET /items/{collection}/{id}/revisions`, the versions of a file and
  the `before` and `after` of `GET /activity` answer a decimal as text (`"1234.50"`), as the item does; before, they answered a JSON number that
  had lost digits. Putting a version back writes the same digits, and an item with a very small or very large decimal can be put back again.
  A formula reads the stored item in the same way and gives the same results as before. Versions made before this change keep the digits they have.
- **A scheduled change always ends, and is never made twice** (#1856). The change of the item, the end of its schedule and, for a publish, the removal of
  the draft are one transaction. When the server stops in the middle, nothing of that change is written, and it and the others that were due are made at the
  next run. Before, up to 50 due changes were marked as running at once, and a stop left them so for ever: an item that was to be taken down stayed public. A change that the
  database interrupts or keeps waiting is tried again, up to 10 times, and does not hold up the changes of other items.
  The same holds when the database has no free connection, memory or disk space, and when a field that a `change` sets is renamed while it is made.
- **Keys have at most 63 characters, and constraints are found by their column** (#1857). PostgreSQL keeps 63 characters of a name, so with
  a key of 64, or with the names that Headla put together from long keys, "unique" could not be switched on, or two names became one.
  A longer key is refused now, a unique constraint is found by its table and column, and the indexes get their names again after a rename;
  a start also corrects the names that a rename in an older version left behind. The link table of a many-to-many always gets a key that
  fits and that no other link has. The admin takes keys of 63 characters too (60 before).
- **A very small or very large number is accepted in a decimal field** (#1880). A formula such as `price * 2` refused the whole item when its result
  was below 0.00001 or above about 10^16, because JSON prints such a number with an exponent (`2e-6`), and a JSON number that a client sent was
  refused in the same way. The number is written out as a plain decimal now (`0.000002`), up to 30 digits, and the item form shows it so. A text
  with an exponent (`"2e-6"`) is still refused.
- **Nothing is saved for an item that is deleted at the same moment** (#1882). A draft or a scheduled change that was saved while somebody deleted
  its item could be written after the item had gone, and a new item with the same key got it. The save now keeps the item there until it is done:
  a delete that was first makes it answer `404`, and one that comes later waits and takes the draft or the change with it.
- **The limits of a token's role are compared by what they allow** (#1888). A role whose allowed addresses lie inside those of another
  role of the token's maker (`203.0.113.9/32` in `203.0.113.0/24`) has that limit, so its token is made and works; before, it was refused
  because the two lists were not written the same. The answer to a refused token and [docs/permissions.md](docs/permissions.md#api-tokens)
  now say that a block on the role "Signed in" counts too, and that the role of the token needs the same block.
- **A person who works only with files starts in the media library** (#1895). They landed on their own account page. In the permissions of a
  role, Files has a group of its own between Content and Manage, as in the sidebar. The settings of Files no longer offer a folder and a
  place in the sidebar, which had no effect there, and in the menu on a phone a line sets "Text size and font" apart from the sections above.
- **Keys of 64 characters from before the limit of 63 are named at the start and can be repaired** (#1925). PostgreSQL kept 63 characters of
  such a key, so the table or the column has a shorter name than the data model says. Each start now logs these collections and fields:
  rename them in the data model, also to their own first 63 characters, which was refused with an error before. Until then "unique" and the
  search by words can be switched off for them (before, the constraint or the index stayed without an error), but an import refuses an exported model
  that has them. The name of the PostgreSQL schema (`DB_SCHEMA`) has the same limit: with a longer one Headla no longer starts and says why.
  The data is in the schema with the first 63 characters of that name, so set `DB_SCHEMA` to those. Background jobs that still waited under
  the longer name do not run under the new one.
- **A scheduled change fails only when the present data model refuses it** (#1931). A scheduled publish whose draft holds a field that is renamed while it is
  published, and any scheduled change that is checked with the data model from just before a rename, now waits for the next run, which makes it. Before, it
  ended as `failed` for good, for a name that was not its own any more.
- **A read of the project settings beside a save no longer mixes old and new** (#1935). The general settings and the mail settings were read
  one after the other, so a save stored between the two showed in one half of the answer only. One query now reads them all.
- **A busy server no longer signs a person out of the admin** (#1939). When the renewal of an expired access token is answered with `429`
  or a `5xx` error, the admin keeps the session and shows the message of that answer. The next request asks for the renewal again.
- **A page loaded while the server is busy says so** (#1948). When the admin starts and the server answers `429` or a `5xx` error, or cannot
  be reached, the page shows the message of that answer and a "Try again" button instead of the sign-in page. The session is kept, so trying
  again opens the admin. Only a refused session (`401` or `403`) leads to the sign-in page.
- **A draft says that it holds more exactly when publishing it changes more** (#1957). `"hidden": true` no longer appears for a field that was deleted
  after the draft was saved, or for a value that the preset of another person filled in and that your publish would not write. It now does appear for a
  field that you may not read and that only a preset of yours changes at the publish. The admin says "Someone you cannot see", and no longer a bare ID,
  to a person who may not read people.
- **A file store that does not answer no longer holds up the start** (#1961). Headla waits 5 seconds for the store to say whose files it holds, then
  starts with a warning. Before, a store that took the connection and said nothing held up this server, and every other one that started, for a minute.
- **Only the `link_order` of a junction orders links** (#1969). The items of a one-to-many whose collection has a `link_order` field of its own
  read back in key order again, not by that value. `DELETE /indexes/{collection}/{name}` refuses the unique index on the two links of a
  junction while the junction has its `link_order` (400), because new links would then get no order; delete the field first.
- **A test of the email mark also passes after a release** (#1973). It finds the change note in `CHANGELOG.md` once a release has collected it.
- **The nightly sweep of files goes on after a file it cannot remove** (#1985). One such file, for example one with more resized copies in an
  S3-compatible store than a listing may have, ended `files.sweep` every night, and the unused files after it stayed for ever. The sweep now
  names the file in the log, removes the others and reports the failure at the end. It also reads the list of the store a page at a time: a
  list with very long names took up to 500 MB of memory.
- **The name that a sign-in provider gives is stored without extra spaces** (#1990). `Ann  Berg` was stored with the last name ` Berg`, and
  a name that began with a space left the first name empty. The name is now trimmed before it is split into a first and a last name, and
  both parts are trimmed too, as in every other place that stores a name.
- **A long label in a locked setting stays in its place** (#2001). For a person who may not change the mail server, a label that wraps no longer
  grows over the sentence above it: a locked setting shares the rows of its grid as an open one does. The self-test measures the locked form and
  the two-factor form too. In Arabic, what is put into a sentence is set apart from its words whatever it is (time zones, shortcuts,
  dates, limits, the words of an error), and a test judges every placeholder instead of a list of names.
- **A very small or very large number is shown with all its digits** (#2003). The number and currency formats showed a number that JSON
  prints with an exponent as it was (`2e-6`, `EUR 2e-6`) and ignored the places of the format. It is written out now (`0.000002`) and
  rounded to those places, as the item form already did.
- **A scheduled change is checked with one data model from its start to its end** (#2014). When a field was renamed at the very moment its change
  was due, one part of the check could still use the old data model from the cache, and the change ended as `failed` for good. It now waits for the
  next run.
- **A number too large for a whole-number field is refused** (#2015). `1e40` or `9223372036854775808` was accepted and 9223372036854775807
  was stored. The answer is now a 400 that names the field. The same holds for a link to a collection with number keys, for a filter on
  such a field and for the result of a formula.
- **A request with a part that is not carried out is refused** (#2033). A person without the right to change people who sends other `roles` or
  another `status` for their own account (`PATCH /users/me` or `PATCH /users/{id}`) gets a `403` that names the field; before, the answer was
  `200` and the value was left out. The same values as before are no change and stay accepted. `POST /relations` with the kind `m2o` and an
  `alias` answers `422 PROPERTY_NOT_APPLICABLE` naming `alias`, because a many-to-one makes no list on the other side. Nothing is saved.
- **A large whole number sent with a point or an exponent is no longer stored as another number** (#2038). `9007199254740993.0` was accepted
  for a whole-number field and 9007199254740992 was stored. Such a number of 9007199254740992 (2^53) or more is now refused with a 400 that
  names the field, also in a filter and in a link to a collection with number keys. Send it without the point: `9007199254740993` is
  stored exactly.
- **The workflows name the Ubuntu version they run on** (#2050). The newest one has other package names, so the self-test job could not install WebKit. The merge gate
  reads the build of a mutant also when cargo writes it with colours, as it does there. The self-test runs there in a test browser of a fixed
  version, because it never drives a Google Chrome that a person may use, and its failed steps stand in the log.
- **A decimal sent as a long JSON number no longer gets another last digit** (#2055). `123456789012345.25` was stored as
  `123456789012345.23`, because a JSON number was not always read as the nearest binary number. It is now, so a number that a program
  holds in 64 bits and prints in its shortest form is stored with these digits (up to the 30 digits a decimal may have). A number of more than 15 digits that was not made that way can still lie between two
  binary numbers: send it as text, which keeps every digit.
- **Old keys work inside relations** (#224). An old key of a renamed field is read as the new one in a related collection too: in a dotted path of `fields` and `sort` (`author.name`, at any depth, also as `fields[]` and `sort[]`), in a nested `filter` (JSON and bracket form) and in a nested write. An `aggregate` reads the old keys of the collection's own fields only, since an aggregate through a relation is refused. `deep` is not supported, so it reads no old keys. The answer carries `Deprecation` and `Sunset` as it does for the other places.
- **"Only their own" offers only the fields that can hold a person** (#245). The panel of the Access table asks "Who owns an item?" and offers the text fields, the links to users and, through a link, the fields of the linked item (such as "Author's User"). A number, a flag, a fixed choice or a link to another collection is never offered. A missing owner is marked and holds Done, and a saved answer that names a field which cannot hold a person is asked again.
- **Sliders follow every drag** (#247). A press anywhere on the track moves the nearest thumb there and drags it, with a mouse, a pen or a
  finger: the track is a 44 px band (the rail is still drawn thin), it takes the pointer so a drag that leaves it keeps going, and
  `touch-action: none` stops a touch drag from scrolling the page. While dragged, the thumb stays under the pointer and the value snaps to
  the step; let go, the thumb settles on the value. Each thumb is a 44 px target at every width. A slider has a small number box for an
  exact value, and an optional slider field is cleared with a compact button in the same row instead of a full-width Clear button under it.
- **Slider rows line up** (#247). Track, number box and clear button sit in columns of one width, so sliders above each other line up
  and nothing moves when a value is set or cleared; the row is as tall as an input. The lowest and highest values are written under the
  track, a slider with no value shows a hollow grey knob, its lowest and highest values as the hint in its box and a greyed-out clear
  button in its place, a slider that cannot be cleared ends with its number box at the row's edge, a disabled slider's fill keeps a
  muted tint of the accent, and a range slider has a number box for each end.
  The window no longer scrolls on long pages (only the page area does), and on a phone the buttons of a form's toolbar have even gaps.
- **List columns are as wide as their content** (#248). When the rows show, every column nobody sized takes the width its widest
  cell needs, within its minimum, and the last column takes the rest of the row, so a short slug no longer takes room a long title
  needs. Dragging an edge changes only that column. A double-click or Enter on the edge fits the column to its content, the arrow keys
  move it 8 px (32 with Shift), Home forgets the width set for it, and the Columns menu has Narrower and Wider buttons. A pinned column
  keeps its content's width, and unpinning it gives back a column that follows its content.
- **A clearer field editor** (#249). The sheet is called by the field's label ("Edit field: In stock"), an empty Control or Format
  says which default it gives ("Default (Toggle)"), the preview has one heading with "In the form" and "In a table" side by side
  on one line, a yes-or-no field picks its default value from Yes and No and a colour field from the colour control, and option
  labels are short words with an example in the empty box. The sheet no longer slides up on a phone. A phone table with no
  status shows a narrow column, such as a colour swatch, beside the name.
- **Options that say what they are for** (#249). The words of a toggle and of the Yes or no format name where they show ("in the
  form", "in tables"); "Shown as" comes first, with a line saying that an icon or a switch reads the words aloud and shows them on
  hover. The currency option is called "Currency code", with a line on how a code looks. An option's switch stands on the row of
  the boxes beside it, colour examples are written in small letters, and the swatch of a colour box is a circle like every other.
- **Admin pages read as people expect** (#262). A new API token has a Copy button for its secret and its example. An unknown address, a missing item and a missing collection each show a not-found page with a way back. Activity names the person, the item and the collection, and its Action column is only as wide as its labels. The expiry field of a new token is labelled "Expires" and uses the admin's date control, with a grey "No end date" hint. The row button of Activity that opens the quick look is a bordered icon button. "Never" is written in the language of the admin. Sign-in providers has its own entry in the Settings list. The breadcrumb separator reaches 4.5:1 in both themes. Slider thumbs and their keys follow a right-to-left language. A colour's hex text stays left to right. A choice a person typed for their own field is shown as they wrote it, not translated.
- **The admin keeps its session on plain http** (#263). WebKit (Safari) does not store a `Secure` cookie from `http://`, not even on `localhost`, so a
  reload signed the person out there. A cookie at an `http://` address now has no `Secure` (still `HttpOnly` and `SameSite=Strict`); the
  `__Host-` cookie over `https://` keeps `Secure`.
- **The redirect address of a provider is the address the server answers at** (#263). Without `HEADLA_PUBLIC_URL` the public address was
  always `http://127.0.0.1:8800`, even on another port. It now follows the address the server listens on. The card of a provider warns
  when the admin is open at another address than its redirect address.
- **The redirect address of a provider has a copy button** (#263). The box has the font and size of the inputs and is as high as they are, and the copy button
  is as high as the box. At phone width the address breaks only after a slash, so `callback` is never split.
- A number that a field does not take is never changed without a word: a number between two steps of a slider, a fraction in a field of
  whole numbers and a number outside the limits stay in the box, marked, with a message that says what is expected, and the form does
  not save them. The steppers of a number box look the same on a phone and on a wide window (#270).
- **Removed files lose their bytes** (#288). A file removed through `/items/files`, a cascade or SQL used to leave its bytes and resized
  copies on the disk. The nightly job `files.sweep` (04:30 UTC) now forgets every stored key that no file names, once it is older than an
  hour, so an upload that is being stored is never swept.
- **A new user starts with no role, and an invitation says which roles it gives** (#318). The new-user form used to tick the Editor role to begin with, so
  a person invited with only Writer ticked held Writer and Editor. No role is ticked now; the page says, before it sends, "This invitation gives: Writer."
  (or that it gives no role yet), and tests hold that the API gives a person exactly the roles chosen: one, none, and an unknown role is refused.
- **The two-factor tests no longer depend on the wall clock** (#323). The check of an authenticator code asks a clock that the services are given (the wall clock
  on a server), and the tests give them a fixed time in the middle of a 30-second step, so a step can no longer end between making a code and using it
  on a loaded machine. The two-factor and password tests passed 50 runs in a row with eight threads beside eight busy processes.
- **Check: the test browser is safe without `HEADLA_CHROMIUM`** (#335). `headla-check` always starts the test browser with `--headless=old` (never a window), `--use-mock-keychain` and `--password-store=basic` (never
  the macOS keychain), whatever `HEADLA_CHROMIUM` points at; `HEADLA_CHROMIUM_ARGS` still adds flags, but cannot change those three. The flags are written for the browser library the way it reads them
  (its name without dashes; before, a flag came out as `----flag`, which only the windowless wrapper repaired), and the library's own default flags are off so that none is given twice (two values of
  `--password-store` are joined and no longer read).
- **Leaving a page while it starts no longer signs you out** (#344). The admin renews its session when a page opens, and the server
  replaces the refresh cookie at once; a person who clicked a link or reloaded while that renewal was on its way lost the answer with
  the new cookie and landed on the sign-in page. The renewal is now a `keepalive` request that the browser finishes for a page that is
  gone. The self-test leaves a page while the server is renewing its session and checks that the next page is still signed in; it
  also says, when a wait runs out, which page the browser shows.
  The self-test passes three runs in a row again: besides the sign-out above, the message-key test read the files of another
  checkout when two shared one build folder (tests now find the tree when they run), and the languages step checked an Arabic browser
  only when it beat the admin's own copy of the language (it now starts that browser as a first visit).
- **The self-test waits for the job workers** (#356). The mail steps (invite, reset, email) and the webhook page step now wait until
  the workers have finished their jobs, for up to 60 s, instead of 15 s. The webhook step reads the test delivery by its event,
  not the first request the receiver got. Five full self-test runs in a row pass these steps.
- **The Choices box of a text or JSON field has its own label** (#358). The box in the field dialog said the words of the field list ("Choices: …") and so was labelled without its list; it now reads "Choices" in every language.
- **The item toolbar keeps still** (#363). The bar, the title and the fields no longer move when the first change is made, at 1440 and at 390 px: the state chip keeps its place, the changes line has its own row on a phone, and "Discard changes" has the look of Cancel. Both halves of Save share one look and one state; with nothing to save both are disabled, so "Save as draft" needs a change first. The colour popover has its name as a title, a close button and, on a phone, the hex box, and its strip thumb is the size of the area marker.
- **The self-test finds its test browser on every machine** (#378). It uses `HEADLA_CHROMIUM`, then the Playwright cache of the person who runs it, then a `chromium` on the `PATH`. An architecture test fails on any tracked file with a
  home-folder path of one person (a macOS or Linux home folder followed by a name).
- **Activity on a phone** (#386). The self-test now fails when the Activity list scrolls sideways on a phone, so Collection, Item and By can never again sit under the preview button.
- **User pickers no longer stay on "Loading"** (#393, found in the review of #498). A list of people that started loading for a
  picker or a name in a table finishes even when that picker or table leaves the page first, so the next picker shows the people
  instead of loading for the rest of the session.
- **The screenshot run of the components gallery fails when the page lists no section** (#407, found in the review of #498),
  instead of passing without the pictures of its sections.
- **Activity on a phone** (#409). The list shows each entry's action and date whole, with its collection, item and person on the lines below;
  the columns a phone cannot fit no longer squeeze the rows. The details panel is a sheet along the bottom edge, so the page's title and
  the top of the list stay in view, and it closes with its button, a tap outside or Escape.
- **Leaving a page while the session renews no longer signs you out** (#418). When the next page sent the replaced refresh cookie before the answer with the new one had arrived, the server refused it and the admin showed the sign-in page. For 20 seconds after a renewal, the same browser now gets an access token for a replaced cookie (and no new cookie); every other client and a token replaced by a re-authentication are refused as before. The renewal locks the session's row, so two renewals with one token never both succeed.
- **A theme chosen from the header menu shows at once** (#418). The page, the menu and the account page changed only after the account had answered, so the theme editor opened right after a choice could start from the theme before. The choice now shows at once and goes back, with a message, when it cannot be saved. Its save also reaches the account when the page is reloaded right after the choice.
- **Stored security events are never skipped by an old or foreign log file** (#422). A security line of the log export
  now says `"stored":true`, and a file sink reads only such lines to tell how far it has written, so a file from the
  version before (whose `seq` was the order of its process) no longer skips and removes stored events. What a sink says
  it holds counts only when it names an existing row, for the activity list and the security events alike, so a file
  ahead of the database never moves an offset past ids that do not exist yet. A burst of security events is stored in
  one statement and one pass a tenth of a second after the first, and sent events are removed on the timer only.
- **The right panels of a role and of Project settings tell the truth** (#423). A role's "Last changed" now counts the changes of
  its grants, its row policies (a deleted row policy too) and its members, read with the new `role` filter of `GET /activity`,
  and a grant is logged under the role's id. The filter finds member and row policy changes only for a caller who may read
  their values, so it never tells what the log hides. A change of a person's roles keeps the roles before and after in its log
  entry. A fresh demo keeps the log entries that made its roles, so their panel names real dates, and a time the log does not
  hold says "Unknown" instead of "Never". A reader who may not read the log or the list of people sees "Unknown" for those facts
  and still sees the others, instead of the raw error or "a removed user". The built-in roles say "All visitors" and "All
  signed-in users" as the list of roles does, the panel reads one role (`GET /roles/{id}`) instead of all of them, and a failed
  load shows a short message while the error goes to the browser console. Beside the open panel the right edge of the Access
  table fades only while the table scrolls sideways, so a table that fits keeps its Delete buttons in full view.
- **Search review fixes** (#430). Hiding a field switches its search off, in the API and in the field editor; the fields Headla
  hides itself are made with the search off, and every start switches it off for those of projects made before. A link is
  searched only by the title of the related item when the caller may read that title, with no fallback to another column. A
  list without a search no longer works out the links to search through. The admin marks a UUID cell only when the whole term
  is that UUID. The tests now check the SQL of a search through a link and a plan with no sequential scan on the table.
- **The self-test and the tests wait for their own mail or delivery only** (#434). The mail steps wait for the message file
  and the webhook page step for the `webhook.test` request itself, each within one 60 s limit, instead of first waiting for
  every mail or webhook job in the queue (a retrying job of an earlier step made them fail). A job list that answers with an
  error now fails the step and names the status. The integration tests use the same 60 s limit and fail on the wait itself,
  saying how many mails came.
- **Activity and choice labels, review fixes** (#438). The Activity panel lists the item as stored next to its readable name; the
  readable names of system collections come from one list; the token list is read only for a page that names a token; an id with a
  multibyte character is never cut in the middle. A choice shows the text its field gives it in cells, badges, dropdowns and filters,
  the same words everywhere. The item page compares the not-found code with a constant of `headla_wire`.
- The form toolbar of an item is the same at every width: Discard changes is always drawn on an item (a single item too), disabled but readable until a change, and as high as Delete and Save. The row of buttons sits at the right edge, the "Saved" chip stays on the title's line, and the sticky head on a phone is short.
- **One failing self-test step no longer fails the steps after it** (#446). The languages step leaves the admin in English
  however it ends and loads a page only once the account holds the language it picked, every password a step gives an account
  meets the longest password rule any step sets, and the settings guard says why it could not read the settings. A new step,
  `language-left`, plays a page left in Arabic and checks that the admin comes back in English.
- **The self-test puts project settings back** (#463). A step that saves a shared setting (the default language, the shortest
  password, the sign-in picture) now writes back every setting it changed, also when it fails half way, so one failing step no
  longer leaves the admin in another language or a stricter password rule for the steps after it.
- **The self-test's jobs step no longer misses a Retry now and then** (#472). It clicks Retry only once the button is there,
  enabled, not covered and in the same place for three frames in a row, and it counts the retry as done when the job has left
  the Failed list, also when the "1 job queued again" message has already gone.
- **Content list: cleaner look** (#496). The page title no longer shows a focus ring after a page loads, a related item
  shows its title without its id (the id is in the tooltip when the format "Related item title" asks for it), and a self-test
  step keeps the sort marks and the names of the preview buttons right.
- **Every icon-only button has a tooltip and a name** (#511). Hovering or focusing an icon-only button (the eye of a row, the menu
  buttons of the header, the close buttons of dialogs and panels) shows its name in one tooltip, and screen readers hear the same
  name, with its target where there is one ("Preview Getting started"). A tap on a phone shows no tooltip; the keyboard still does.
  An architecture test and a self-test step keep every button and link named.
- **A click on an activity row shows that entry** (#512). The right panel is titled with the event ("Ana created Articles #7"), lists who, the collection and item, the exact time and the address, and shows before and after of each changed field (no empty fields, no code face). The picked row is marked, Escape and the close button close the panel, and an item's history opens its entries in the same panel. One shared component draws it, and an architecture test keeps it one panel.
- **The look review of the text controls keeps its reference pictures up to date** (#517). The reference pictures kept in the
  repository (#520) carry the checksums of the reference page they were made from. Outside CI the `ui-review-403` self-test step
  makes them again with `crates/check/look/review-403/make.sh` when the kept page changed (the script fetches the pinned Node.js
  24.22.3 once, checks its SHA-256 and keeps it in `~/.cache/headla`), using the same test browser and safe flags as the self-test,
  also where `HEADLA_CHROMIUM` is not set. In CI an outdated set fails the step. A missing reference fails the step with the name of
  the picture and of the script, and a failed script fails it even when older pictures are still there. A script that runs longer
  than 15 minutes is stopped, and when the script ends or is stopped every process it started is stopped too, so a process it left
  behind cannot keep the step waiting.
- **The fields API refuses relation properties it would drop** (#519). `POST /fields/{collection}` (also the `fields` of
  `POST /collections`) and `PATCH /fields/{collection}/{field}` used to drop `foreign_key_table`, `related_collection`, `on_delete` and the other
  properties only a relation has when the field was not a relation, and answer as if all was well. They now answer `422 PROPERTY_NOT_APPLICABLE`,
  whose `errors` name the property with the reason `NOT_APPLICABLE`, and nothing is made or changed. A UUID field that points at the users keeps
  `foreign_key_table: "users"` and takes no other such property. A change of a field, a relation included, refuses a value other than the one the
  field has, as a change never sets one. A `null` value, or the value `GET /fields` shows, still counts as no change.
- **The look review compares every control again** (#520). The reference pictures of the text-like controls are kept in the
  repository, and the `ui-review-403` self-test step puts each one beside the picture of its control. A missing reference fails the
  step, which names the picture and the script that makes it, so the review can no longer pass without comparing anything.
- **Phone lists: the preview button sits level with the select box in every row** (#561). The button of a row now has the same 32 px cell as the box, at the top of the row, instead of being centred on the lines the row spans, so the two no longer drift apart with the height of the first lines. The `table` self-test step measures every row, not the first.
On a phone the preview button of a read-only list row sits at the top of the row too, the Filter and Columns buttons share a row in equal halves, the title and subtitle of a page sit close together, and a disabled tool of the rich text toolbar keeps its frame.
- **The merge gate can no longer leave a mutant in the code** (#566). `cargo-mutants` now runs on a scratch copy of the
  tree in the target directory instead of the working tree, so a gate run that is stopped part-way leaves every file as it
  was. A file that still holds a `cargo-mutants` change fails the gate before anything runs. A second run on the same
  checkout fails while the first one lives; the lock ends with the gate process, so a process a test started never
  blocks the next run.
- **A long page title no longer breaks inside a word on a phone** (#568). The title of a user page that is an email address now breaks only after `@` or `.`, and a self-test step measures it at 390 px.
- **An old deny on the Public role is shown as No** (#572). Blocking the public role has had no effect since every caller holds
  it, so its Access table offers No, All and Some only, and a deny stored before reads No with a note that it has no effect.
- **A save keeps the values a person cannot read** (#589). The item form sends only the fields the person may write there
  (create rights on a new item, update rights on a saved one), and a field the person may not read only when the person typed
  into it, so saving a saved item no longer empties a write-only field the person never saw.
- **Test environments created at the same time no longer deadlock** (#658). The shared `auth` functions are written only when they are new or changed, and the write is tried again when PostgreSQL reports a deadlock.
- **The note on the Details tab of a built-in role breaks evenly on a phone** (#679). "Built-in roles are given automatically and cannot be changed." no longer leaves "be changed." alone under a full line, and a self-test step measures the last line of it and of the header description at 390 px and 1440 px.
- **The merge gate leaves no process behind and rebuilds only what changed** (#726). `cargo-mutants` runs in a session
  of its own, and the gate stops every process of that session (test runs in their own process groups too) when the tool
  ends or the gate is interrupted, also by SIGTERM or a closed connection. The session is recorded before the tool starts,
  so a gate killed outright is stopped by `merge_gate.py stop-left` or by the next run. The lock file names its holder in
  one write. The scratch copy stays between runs and only changed files are written again, so unchanged crates are not
  rebuilt, while a mutant a killed run left in the copy is always replaced.
- **Small check and test fixes from merged reviews** (#740). The plural rule of a language is looked up in one place and a language file without a known rule is written to the console; an email content type that cannot be read is refused instead of retried; the change log script writes a missing heading in the order of its sections; the role-areas and role-layout self-test steps name the difference they found; the built-in note of a role uses the whole card.
- On a phone a long email address in the title of a page wraps whole, like its breadcrumb, with no ellipsis, up to three lines; the picture of the page head is sharp and as wide as the phone.
- **A field beside a field with a help text has no empty gap between its label and its box** (#763). The room of the missing help text now stands above the label, so each label stays with its own box and the boxes of a row still line up; a self-test step measures the gap (at most 8 px) and the row at 1440 px.
- **The action button of a row card on a phone is centred** (#764). The eye button (and the select box beside it) of a list row at
  390 px now sits in the middle of the card's height, with the same space above and below it in every card; it used to stand at the
  top-right corner. The self-test measures it on every list.
- **Confirming it's you says what to enter, and a reset of an unknown person uses up no proof** (#791). Every dialog that asks
  for the password again now names the code too when two-factor sign-in is on. Resetting two-factor sign-in for a person who
  does not exist is refused with 403 Forbidden before the administrator's password or code is checked, so no proof is used up.
  The two-factor off form on the account page lines up its fields, and its two buttons share one row.
- **The OpenAPI document describes every system answer exactly** (#829). `Settings` is open to the fields of sections added
  later (`additionalProperties`), the rename answers name the renamed collection or field as its typed shape, and a change of
  a user that is saved while reading the user again failed is described as its own form (the id with `session`). The key of a search hit is a whole number or a UUID. The root,
  the security event counts, a made relation and the model export are built from the shapes the document names. Every API
  test that reads the body of a success answer through the app now checks it against the document, by the route that has
  the request's method; only the tests of the socket framing, TLS and deprecation headers read raw answers, and they read no
  success body. The demo-mode test still scans every raw byte of an answer for a demo password or a password hash, so a
  body that is not JSON cannot hide one.
- **Turning two-factor sign-in on answers one `Cache-Control: no-store` header** (#889). The answer carried the header twice,
  once from the renewed or ended session and once more beside the recovery codes.
- **The recovery codes reach the sign-in page when the session ended** (#889). When renewing the session failed right after
  two-factor sign-in was turned on, the admin signed out and the codes, shown only once, were lost. The sign-in page now shows
  them until the person says they saved them or signs in. Copy and
  Download buttons beside "I have saved them" keep them without typing them over.
- **Turning two-factor sign-in off for a person who is no longer there answers not-found** (#889). Since #781 the turn-off and
  an administrator's reset raise the person's token version, and a missing person was answered as a refused permission. The
  administrator's reset still loads the person first and refuses an unknown one as it always did.
- **Turning two-factor sign-in on no longer loses the recovery codes when the session cannot be renewed** (#896). The change is
  saved and the admin signs out; it now says to sign in again with a code and then make new recovery codes, instead of only
  "Saved. Sign in again.". The admin no longer sends `end_other_sessions` when turning two-factor sign-in on or off: both always
  end the other sessions (#781), so `POST /auth/2fa/enable` takes the code alone and `POST /auth/2fa/disable` the password and
  the code alone (a client that still sends the field is not refused).
- **Layout faults of the #871 review** (#914). The API tokens table sorts by every column and fits its card; the icon tile of a page head stands on the line of its title on a phone; the avatar has one look in the header and in lists; a menu of the permissions grid opens under its cell on a phone; the link form of the rich text editor opens under its Link button; the first tab of a field starts at the edge of its label. Further: a form row keeps its labels on one line; the See menu keeps the column label in view; the two-factor buttons share a row; the panel toggle of the tokens head stays on the title line on a phone; a role's key shows under its label with its rule after it; the head buttons of the data model form an even grid on a phone and their own row in a narrow page; the link form of the editor keeps its inline-start edge in both directions; the code boxes of the two-factor card are as high as the password box and its link stands near them; one avatar shape on every screen. The link form follows a resized window.
- **A list's scroll area ends on a whole row** (#947). The data table sets the height of its scroll area to its header plus a whole
  number of rows, so no list shows a row cut in half above its pager at 1440 x 900 or 1280 x 800.
- **The merge gate tests feature-gated code in mutation testing** (#950). `cargo-mutants` now builds and tests every
  crate with all its features, so a mutant in code behind an optional feature (such as the OpenAPI schemas of
  `headla-wire`) is caught by the tests under that feature instead of surviving where no test could reach it. The
  temporary equivalent-mutant line for `crates/wire/src/search.rs` is gone, and an architecture test refuses any line
  that excuses a mutant because a feature is off. A gate run on a
  copy of the workspace shows that the mutant of `key` in that file is now caught by its own test.
- **Video and audio play in the browser, and a JPEG with stray bytes is a picture again** (#964). MP4, M4V, MOV, WebM, Ogg, MP3 and WAV files are
  told from their first bytes, may be uploaded by default, and `/assets/{id}` sends them with their media type and `Content-Disposition: inline`,
  so a browser plays them and seeks with `Range` requests (before, a video was sent as a download). A JPEG with stray bytes between two segments,
  which image decoders accept, is recognised as a JPEG again; a broken JPEG is still read only up to the fixed limit. The self-test step `files-plays` uploads a short
  WebM video, plays it in a real browser from `/assets/{id}` and seeks to 2 seconds.
- **Look faults found outside #239** (#995). Headla's own `files` collection is named in the language of the admin wherever it is named
  (sidebar, access table, activity, page titles, search, the data model's relation types, the "new item in" window). The page-size select
  shows "100 per page" whole. A value that is only read has a box, the label of the other fields and a lock
  mark; a list of tags reads as words; help lines are darker; a time in a table has no dotted underline; the two cards of an item stay one
  height. The layout check measures every row of a table against its header (also right to left), that no server date or JSON list shows
  as words, the card heights and the read-only page. The table and form faults that remain are moved to
  their own issues.
- **Nested changes read keys in the kind of the related collection** (#996). A key of another kind in a nested link, unlink or update (a
  text for a collection of number or UUID keys, a number for one of text keys) is refused with a 400 that names the field, in the words a
  plain link gets, before any linked item is read and before anything is written.
- **A field body whose options leave out `choices` is accepted again** (#999). `PATCH /fields/{collection}/{field}` with
  `{"meta": {"options": {}}}` (or options with other members only) answers 200 and keeps the stored choices, and `POST /fields/{collection}`
  with such options makes the field without choices. Since #233 both were refused with 400 ("choices: missing"). A body with `choices`
  still sets them.
- **Text typed right after "Save and stay" on a new item stays** (#802). The page that made the item keeps showing it at the item's
  address instead of being drawn anew, and reads what the server stored without replacing what the person typed. Only Discard, a
  loaded draft or a restored version put the stored values back.
- **A rename's panel reads "Name" as a word in every language** (#425). The Changes row of a renamed collection or field is
  written as text, not as a stored key, also in Arabic, which has no capital letters to tell a word from a key. The
  `rename` self-test step now reads the before and after values of that row for the collection rename and for the field rename,
  and the service test checks the field rename it records and its log entry. A rename's Item cell and panel headline name it by
  its keys only ("rn_posts: status → state", no longer a collection label beside field keys), the arrow stays on one line with
  both keys, a search of the list finds a rename by its old key, and the panel's title no longer draws an outline when it takes
  the focus.
- **Item bar on a phone: no empty band, and Discard reads as a button** (#369). An existing item's sticky bar ends just under its
  buttons while nothing changed and does not move at the first change. "Discard" sits in the one row of buttons, first, before Delete
  and Save (as on a wide window), as an outlined button with its icon and the word; the panel toggle stays last. The `form-changes`
  self-test step measures the band, the label and the order at 390 px.
- **One migration file until the first release** (#420). The sixteen files in `migrations/` (up to `0016_role_uuids.sql`) are folded into
  `migrations/0001_initial.sql` in their old order, with the same SQL. `crates/arch/tests/compat_migrations.rs` now fails on any
  other file in `migrations/` and says to edit `0001_initial.sql` instead. `release/fixture.sql` is remade so it records the one
  migration; `release/answers.json` is kept, so the upgrade test still compares with the answers of 0.1.0. Reset your development
  database (`headla db reset`) after pulling this change.
- **Typed times, dates and colours** (#254). Focusing a time, date or colour box selects its text, so retyping 00:00 as 14:45 gives 14:45 (it
  used to append, and saved 00:14) and a retyped date replaces the old one. Text is never repaired into another value: text that is not a
  time, date or colour stays in the box as typed, the box is `aria-invalid` and a message under it names what is expected, and the item form
  refuses to save it and says which field is wrong. Times are read as `930`, `0930`, `9`, `9pm`, `9:30 pm` and `14:45`; dates as eight digits
  in the order of the reader's language as well as `11/28/2026` style and ISO; colours as hex (three or six digits), `rgb()` or a CSS colour
  name (`tomato`). Picking a day keeps the time that is there, and a new date and time starts at the time now instead of midnight. The
  colour preview no longer keeps showing the old colour when the text is not a colour.

### Breaking changes
- **`files` is a reserved name too** (#1378), like the names of Headla's other system collections (#1315). A collection of a project that
  already has a reserved name is no longer reached through `/items` under that name; rename it (`POST /collections/{collection}/rename`).
- **System collections have one address** (#1378). `/items/files` no longer works: read and change files through `/files`. Every request
  below `/items` for a system collection is answered 404 and names the route to use. `PATCH /files/{id}` now also writes the fields a
  project added to its files, `GET /files/{id}` takes `fields` and `rights`, and `files` can no longer be renamed. Links to files
  (`fields=cover.*`, filters, writes) work as before.
- **The export of the files has moved to `GET /files/export`** (#1436), with the same parameters. `/export/files`, like `/export` for every
  other system collection, is answered 404 and names the route to use.
- **Turning your own two-factor sign-in on or off ends your other sessions** (#781; ASVS 5.0.0 V7.4.3). Both changes raise the
  person's token version in the same transaction, so a stolen session does not outlive the owner adding (or removing) a second
  factor; the session that made the change gets new tokens, as after a password change. `POST /auth/2fa/enable` answers the recovery
  codes with `session`, the new access token (the refresh token as a cookie, or in `session` for a client without one), and
  `POST /auth/2fa/disable` answers the new tokens as `POST /auth/password/change` does; when renewing fails, the change is saved and
  `session` is `"ended"`. `end_other_sessions` no longer changes anything for these two. The admin keeps the new tokens.
- **Headla's own names for filter operators, counts and the model export** (#226). Headla is not released, so there are no aliases: the
  names of the API are the ones on [docs/api-names.md](docs/api-names.md) and nothing else. The operators with a short prefix are now
  whole words: `_not_in`, `_not_between`, `_is_null`, `_not_null`, `_is_empty`, `_not_empty`, `_not_contains`, `_not_starts_with`,
  `_not_ends_with`, and the case-insensitive forms end in `_any_case` (`_contains_any_case`, `_not_contains_any_case`,
  `_starts_with_any_case`, `_ends_with_any_case`, `_eq_any_case`, `_neq_any_case`); `_eq`, `_neq`, `_gt`, `_gte`, `_lt`, `_lte`, `_in`,
  `_between`, `_contains`, `_starts_with`, `_ends_with`, `_and` and `_or` stay, and each operator is still one module in `core` and one
  in `db`. The counts are asked for with `count=all,matching` (or `*`) and reported as `{"count": {"all": n, "matching": m}}` beside
  `data`; the jobs list reports `count.matching`. The model is exported from `GET /model/export` (the route that listed the model
  before is gone). Two messages changed: `Your role can't do this.` and `There is no collection called "{x}".` The OpenAPI document and
  the recorded answers follow, and `crates/arch/tests/api_names.rs` fails for any line of the repository that writes an earlier spelling.
- **Licence: Functional Source License (FSL-1.1-ALv2)** (#130). Headla stays free for everyone, with every
  feature, for their own sites, apps and internal tools, commercial ones included, and for professional services
  to clients. Offering Headla, or a product or service that does the same job, to others commercially is not
  allowed. Each release also becomes Apache-2.0 two years after it is released (`LICENSE.md`).
- **Error codes follow one naming rule** (#97; RFC 9457 section 3.1.1; Google API Improvement Proposal AIP-193,
  "Error reason"). The `code` of a problem is `UPPER_SNAKE_CASE` (`[A-Z][A-Z0-9_]+[A-Z0-9]`, 63 characters at
  most), names the **reason** and not a storage detail or an HTTP status word, and is unique to one kind of
  problem (`docs/problems.md`, "The naming rule", and a table of every code with its status and `type`; the test
  `crates/core/tests/problem_codes.rs` holds every code to it). The codes are still free to change, and become
  part of the public API at the first release, so **these codes and their `type` addresses are renamed now**; match
  on the new ones (`type` is `https://headla.com/problems/` plus the new code in kebab case):

  | Before | Now |
  |---|---|
  | `FORBIDDEN` | `PERMISSION_DENIED` |
  | `INVALID_PAYLOAD` | `INVALID_BODY` |
  | `INVALID_QUERY` | `INVALID_QUERY_PARAMETER` (title "Invalid query parameter") |
  | `OTP_REQUIRED` | `SECOND_FACTOR_REQUIRED` |
  | `INVALID_OTP` | `INVALID_SECOND_FACTOR` |
  | `TWO_FACTOR_SETUP_REQUIRED` | `SECOND_FACTOR_SETUP_REQUIRED` |
  | `FAILED_VALIDATION` | `VALIDATION_FAILED` |
  | `RECORD_NOT_UNIQUE` | `DUPLICATE_VALUE` (title "Duplicate value") |
  | `CONFLICT` | `STATE_CONFLICT` |
  | `INVALID_FOREIGN_KEY` | `UNKNOWN_REFERENCE` (title "Unknown reference") |
  | `NOT_FOUND` | `RESOURCE_NOT_FOUND` |
  | `ROUTE_NOT_FOUND` | `UNKNOWN_ROUTE` |
  | `METHOD_NOT_ALLOWED` | `UNSUPPORTED_METHOD` |
  | `UNSUPPORTED_MEDIA_TYPE` | `UNSUPPORTED_CONTENT_TYPE` |
  | `SERVICE_UNAVAILABLE` | `TEMPORARILY_UNAVAILABLE` |
  | `INTERNAL_SERVER_ERROR` | `INTERNAL_ERROR` |

  `INVALID_CREDENTIALS`, `INVALID_TOKEN`, `TOKEN_EXPIRED`, `TOO_MANY_ATTEMPTS`, `SETUP_REQUIRED` and
  `SETUP_CLOSED` already fit and keep their names. The statuses, the `detail` texts and the security events
  (`authz_fail`, `input_validation_fail`, `business_rule_fail`, …) do not change; the admin, the self-test, the
  tests and the docs use the new codes.

### Security
- **A formula cannot hide a loop behind the prefix `br`** (#1035). The reader of formulas knew the text prefixes `r` and `b`, but not the
  two letters together (`br'...'`, in any case), which mark raw text. It read such a text with escapes, so a loop written after it
  was taken for text and ran. All prefixes of the language are now read the same way as the parser reads them.
- **A crafted WebP can no longer make a resize take hundreds of megabytes** (#1083). A lossless WebP may ask the decoder for up to 65,536 groups of
  code tables, whatever its size in pixels: a file of 6 MB with a picture of 10 by 10 pixels took 700 MB. The tables are now counted before the
  decoder starts, and a picture whose tables would take more than 32 MB answers `415`; the picture itself can still be read without a transform.
- **Giving a role needs the right to that role** (#1092). Until now the right to change people was enough to give anyone every role, the
  Administrator role included. Now only an administrator gives or takes away the Administrator role, and anyone else gives or takes away a
  role only when they hold it themselves or may also change roles. This holds when a person is created, changed or invited; roles a
  request leaves as they are need no right. A refusal is a `403` that names the role. People keep the roles they have.
- **Only an administrator changes an administrator's account** (#1093). The right to change people was enough to set a new password
  or email address for an administrator and then sign in as them. A caller who is not an administrator now gets a `403` that says why
  when they change the password, email address, status or roles of a person who holds the Administrator role, reset that person's two-factor
  sign-in, end their sessions, lift their account lock, send their invite again or delete them. Changing the person's name still works.
- **A column list is refused where nothing enforces it** (#1095). `POST /permissions` saved any column list on a system area, and every
  area except the project settings ignored it: a grant on people limited to the first name showed every field. A column list on an
  area without field rules is now refused with `400`, and so is a name that is not a setting on `headla:settings`. A grant without a
  column list is saved as before, and a list stored earlier stays as it is.
- **A change of roles is saved only against the roles it was checked against** (#1106). Two requests that changed the roles of one person
  at the same moment both passed, and the one saved last could bring back a role its caller may not give, the Administrator role included.
  The second one is now refused with `409 STATE_CONFLICT`, and a request that leaves the roles as they are writes no roles.
- **Changing what a person signs in with needs the right to their roles** (#1114). A person who may change people but not give a certain
  role could set a new password for somebody who holds it and sign in as them. Setting another person's password or email address, turning
  their two-factor sign-in off and sending their invite again now need the right to every role that person holds: the caller holds the
  role, may also change roles, or is an administrator. A refusal is a `403` that names the first role without the right. Changing the
  person's name, suspending them, ending their sessions and lifting their account lock work as before.
- **A change of an account is saved only against the roles it was checked against** (#1122). A person who became an administrator at the
  same moment as someone with the right to change people set their password, email address or status, reset their two-factor sign-in,
  ended their sessions, lifted their lock, sent their invite again or removed them still got that change. It is now refused with
  `409 STATE_CONFLICT` and changes nothing.
- **Members of a role hold the grants of the roles it is based on** (#1128). A person or an API token of a role that is based on another
  role has the grants, column lists and row policies of that role too, and of its base in turn. A deny on any of them wins. Members of
  the base gain nothing. The limits of the base (two-factor sign-in, its list of networks) come along too (#1197). `auth.roles()` in a rule
  or a filter now lists these roles too.
- **A mistyped variable in a list or text operator is refused** (#1134). `{"_not_in": {"_fn": "auth.rolez"}}` on a text or JSON
  field, and the same under `_not_contains`, `_neq_any_case` and the other text operators, was compared as plain text, so a row rule
  with it let every row through. An unknown variable, or a key the variable does not take, is now refused there as under the
  comparison operators, also as an element of the list of `_in` and `_not_in`. A variable of one value (`auth.uid`, `auth.role`,
  `auth.person`, `now`, `today`) now works in the list and text operators. A stored row rule that names a mistyped variable lets no row through until it is
  corrected. A variable that cannot be compared with the field (`now` on a number, a yes/no, a UUID or a JSON field) is refused as a
  bad filter under the comparison, range and list operators, no longer answered with a server error; the text operators compare it
  as text.
- **A grant limited to some settings reaches nothing else** (#1140). A role that could change only the project name could also change every
  sign-in provider (the client secret, the address, the sign-up role), send a test email and read the security event counts. The providers
  and the counts now need a grant on `headla:settings` without a column list, and a test email needs every email setting in the list.
  `POST /permissions` also refuses a column list for `insert` and `delete` on `headla:settings` with `400`, since nothing would enforce it.
  If a role of yours is limited to some settings and manages providers, give it the grant without a list.
- **A role can change some fields of people and not the others** (#1141). The right to change people always included their roles,
  email address and password. A grant to add or change people (`headla:users`, `insert` or `update`) can now name the fields: a help desk
  may change `first_name`, `last_name` and `status`; any other field in a request is refused with `403` and its name. Unlocking an
  account, resetting two-factor sign-in, sending an invite again and ending somebody's sessions need the grant without a list. The Access
  table offers Some with a list of fields for Users and for Project settings, and the page of a person sends only what was changed.
  A grant without a list works as before; a list stored on such a grant before lists were refused there (#1095) counts from now on.
- **Reading people follows the grant everywhere** (#1142). A column list on `headla:users` that an earlier version stored showed every field;
  it now limits what is read. The sessions of another person need the read grant without a list, and a caller who may change people and
  not read them gets back only the id of the person they changed.
- **A save of a person writes only the fields its request changes** (#1156). A save used to write every field as it was read a moment
  before, so a new name saved at the same moment as a new password put the old password back, and one saved while an administrator
  suspended the account made it active again. Now both changes are kept, an invite activates only an account that is still waiting for it,
  and a link verifies an email address only while it is the address of the account.
- **A role can be limited to networks** (#1173). A role can hold a list of networks, such as `203.0.113.0/24` or one address. A person or
  an API token whose role has a list is refused with a `403` from any other address: at every request, at sign-in and when a session is
  renewed. Administrators are checked too. Every role starts with an empty list, which allows any address.
  A sign-in with a provider that is refused is now also logged as a security event (`authz_fail`).
- **A rule compares a field of the person only with a text field** (#1175). `auth.person` on a number, a date, a yes/no, a UUID or a
  JSON field was saved without an error, and then every read of the collection by a person the rule applies to failed. The comparison,
  range and list operators now refuse it there with a message that names the field. A stored row rule of this kind lets no row through
  until it is corrected. The README and the security page now say plainly that every signed-in person can change their own first and
  last name at any time, so a rule that protects something compares the email.
- **`_is_null`, `_not_null`, `_is_empty` and `_not_empty` take only true or false** (#1184). Any other value, a mistyped variable
  included, counted as false, so `{"status": {"_is_null": {"_fn": "auth.rolez"}}}` in a row rule meant "has a value" and let rows
  through. Such a value, `null` included, is now refused as a bad filter that names the operator. A stored row rule that holds one
  lets no row through until it is corrected. `true`, `false`, their texts and numbers still work.
- **The limits of a base role bind the roles based on it** (#1197). When a role in the base chain of one of a person's roles requires
  two-factor sign-in, that person must use it too. When such a role has a list of networks, the list binds that person, and the API
  tokens of the based role. The members of the base are not bound by the limits of a role based on it.
- **A reset or invite link works only while the account has the address it was sent to** (#1205). After an administrator changed a
  person's address, a link in the old mailbox still set a password and marked the new address as verified. It is now refused as an invalid
  link. Links sent before this update are refused too: ask for a new reset link, or send the invite again.
- **Security events are stored before they are sent** (#122). The security events of the server log waited in memory for the log export, so a killed process lost the ones still queued. The exporter now stores each one in the database (`headla_security_events`, append-only, removed only once every sink has sent it) before it sends it, so the next process sends it once and in order. The exporter also says so as a `log_events_dropped` event when the queue overflowed while the database refused.
- **A rule compares `auth.uid` and `auth.role` only with a field that can hold them** (#1224). `auth.uid` and `auth.role` on a
  number, a date, a yes/no or a JSON field were saved without an error, and then every read of the collection by a person the rule
  applies to failed. The comparison, range and list operators now refuse them there with a message that names the field; #1288
  says which UUID fields and links still take them. A stored row rule of this kind lets no row through until it is corrected.
- **A formula cannot build a text larger than its result may be** (#1228). The limit of 65,536 bytes was checked only on the final
  value, so a formula that named one long text several hundred times could take the memory of the server on every write. Now
  `concat` and `+` refuse a longer text before they build it, and a formula whose fields hold more than 16 MB together, each counted as
  often as the formula names it, is refused before it runs. An empty field in the formula does not excuse it.
- **A link to another item cannot get its value from a formula or a `set` rule** (#1229). The API accepted one on a many-to-one or one-to-one
  field and stored the computed key without the checks of a link that a client sends. It is now refused with a 400 that names the field,
  also in a model import. A link that already has one keeps what the client sends.
- **The line around a search match has a length limit** (#1231). In a text without spaces (an encoded file, a long address) `GET /search`
  sent the whole text as the `snippet` of a hit, so one answer could grow to many megabytes. A snippet now holds at most 80 characters on
  each side of the match, and a longer word is cut, with `…` where text was left out.
- **A request refused for its address is not a use** (#1255). When a role is limited to networks, a request from outside them no longer
  keeps the session alive and no longer counts as a use of the API token. A sign-in with a provider from outside is refused before an
  account is made, before the provider is linked to an account, and before it counts as a use of a linked one.
- **The title of a search hit has a length limit** (#1264). `GET /search` sent the whole text of the title field for each hit, so one answer
  could grow to many megabytes. A title now has at most 200 characters, and a longer one ends with `…`. When the match lies in the part that
  was cut off, the hit has a `snippet` of the title field.
- **The access panel saves a rule before the access it limits** (#1288). It gave the access first, so when the server refused the rule, the
  role was left with access to every item. A refused rule now changes nothing.
- **`auth.role` is compared with text only, and `auth.uid` never with number keys** (#1288). `auth.role` is the word `authenticated` or
  `anon`, not an id, so on a UUID field or on a link to UUID or number keys a rule with it failed every read; so did `auth.uid` on a link to a
  collection whose items have number keys. The comparison, range and list operators now refuse these pairs with a message that names the
  field and the variable. `auth.uid` still fits a text field, a UUID field and a link to UUID or text keys. A stored row rule that does
  not fit lets no row through until it is corrected, and the server names it when it starts. To compare with a person behind
  a link to number keys, name the field that holds the person: `{"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}}`.
- **A password is written only when what it was checked against has not changed** (#1294). A reset or invite link accepted a moment
  before an administrator gave the account a new address and a new password could still write its own password over them, and a
  person's own change or first password could overwrite one that was set meanwhile. Such a password is now refused and nothing is
  written. A new password or a new address also ends every open reset and invite link of the person.
- **A sign-in with a provider links and counts only when it is allowed** (#1326). The link of a provider by a verified email address, the
  message about it and the time of the last use are written after the code of the second factor and the check of the address. Before the
  code, the answer no longer shows that a role is limited to networks. A sign-in that is waiting for its code is refused when the email
  address of the account changed meanwhile.
- **Members of a role hold the grants of the access policies attached to it** (#1327). They, the role's API tokens and the members of
  every role based on it have the policy's grants, column lists and row policies too. Allows add up, and a deny in any attached policy
  wins over every allow. One policy can be attached to many roles, and a change to it reaches all of them. `auth.roles()` in a rule or a
  filter now lists the ids of these policies too. No request can attach a policy yet, so nothing changes in a project today.
- **The changes of one cell of the Access table run in the order they were asked for** (#1350). "Remove access", or another level, chosen
  while a save of the same cell was running could end before it, and the save then gave the access back. Each change now waits for the one
  before it and goes by the rules the server holds at that moment. An access whose grants cannot be read is no longer half removed.
- **"Remove access" in the access panel removes the access** (#1350). The panel closed before its requests were sent, so the role kept the
  access. Closing the panel while Done was saving stopped it half-way in the same way. Both now go on to their end, also when the page
  is left.
- **A save of the access panel reaches only its own cell** (#1350). When another cell was opened while the save ran, that cell took over the
  rule of the first one, and saving it changed or removed that rule. A refusal is now shown in the panel of its own cell, or, when that is
  closed, in a message that names the cell. A panel that was changed or opened again meanwhile stays open with its edits when the save ends,
  and a rule that replaced the one to take away goes too.
- **The order of people says nothing of a hidden email address** (#1356). `GET /users` ordered people by email address, also for a person
  whose grant hides it, and so told the order of the hidden addresses. They now get the people by id, also where a sort leaves a tie.
- **Only signed-in people who may read the settings see the version of the server** (#1374). `GET /server/info` told everybody the exact
  version, the storage and the cache; these three are now left out unless the caller holds a select grant on `headla:settings` without a
  column list. The project's name and `demo` stay public. The sign-in, setup and recovery pages no longer name the version.
- **Every route is tested with every kind of caller** (#1375). A table says for each of the 138 routes what a visitor, an author, an editor, an
  administrator, a person whose role has no grant, an API token and a member of an access policy get, and a test sends all 966 requests. A new
  route without a line in the table is refused, so a route with a missing access check can no longer be merged unseen.
- **A hidden collection can no longer be told from a missing one by its keys** (#1376). A request for an item with a key of another kind (a
  UUID where the collection has number keys), and a change or removal of several items, answered 404, 400 or 200 for a collection the
  caller holds no right to, and 403 for one that does not exist. Both are 403 now. A new test sends the ID of another person's object, and
  one that does not exist, to every route that takes an ID, as a person and as an API token: the two answers must be equal and nothing may
  change. A new route that takes an ID and is not in the table of that test is refused.
- **A hidden column gets the answer of a missing one** (#1377). A filter, a sort or an aggregate on a column the caller may not read answered
  403 and named the column, and one on a column that does not exist answered 400, so the names of hidden columns could be found by asking.
  Both now get the same status, code and words, also through a relation, and a relation to a collection the caller may not read no longer
  names that collection. A write still answers 403 for a column the caller may read and not write; any other refused column does not exist
  for the caller. The server log keeps the real reason (`authz_fail` with `reason`).
- **A base that would lock you out is refused** (#1387). `PATCH /roles/{id}` refuses a `based_on` whose address list, or that of a role it is
  based on, does not hold the address you use now, when you hold the changed role or one based on it. The `400` names `based_on`.
- **A new password or address also ends a link that is being stored at the same moment** (#1390). A reset or invite link whose request
  overlapped the save could stay open after it. Storing a link now waits for a save of the same person, and a save for the link.
- **An invite sent again while the person accepts the first one is refused** (#1409). The new link was stored after the account had
  become active, and could still set a new password for 60 minutes. The status is now compared in the transaction that stores the
  link: the answer is `409 STATE_CONFLICT`, and no link, message or activity entry is stored.
- **The limit on the text of a formula holds for `upper` and `lower` too** (#1423). They built a text over 65,536 bytes when the result
  of the formula was small, as in `size(upper(body)) > 10`; now such a write is refused before the text exists. A list as the result of
  a formula is measured without writing it out as a whole, so a list that is too large no longer costs its size in memory once more.
- **A refused value of a hidden field no longer names the field** (#1428). A new item without a value for a needed field answered with the name
  of that field, also to a caller who may neither read nor write it. The same held for a value that a default, a preset, a formula or a rule
  gives, and for a value that is taken. The answer now names only fields the caller may read or write, and says in general words that another
  value is not valid. The server log names the field.
- **The old key of a renamed field tells nothing about a hidden field** (#1429). While an old key still worked, a caller who may not read the
  field was refused with its new key in the message, or got the `Deprecation` and `Sunset` headers, and so learned that the field is there and
  what it is called now. An old key is now read only for a caller who may use the field; anyone else gets the answer of a key that does not
  exist. The same holds for the old key of a collection. The server log keeps the real reason (`authz_fail` with `reason`).
- **A link to a person cannot get its value from a formula or a `set` rule** (#1438). A uuid field that points at the people who sign in
  still accepted one, so a computed value could name any person. It is now refused with a 400 that names the field, like on a link to
  another item, and a field that already has one keeps what the client sends; a caller
  who may not see the people gets that field without the idle formula and rule. The field sheet no longer offers "Set a value" on a link or
  on the key, which the server refuses.
- **The access rules say which routes are open to everyone** (#1440). The page about authorization listed the health of the server as guarded by
  `headla:settings`; `GET /server/health` is public, and the page now names every route that asks nobody who they are, the first-run setup
  included, held to the OpenAPI document and the access table by a test. A known fault in the table names its issue, and the paths served
  beside the API are held to the three of the web admin.
- **An item can no longer be linked to an item the caller may not read** (#1445). A write that put the key of a hidden item into a many-to-one
  or one-to-one field was saved, and a key that does not exist was refused, so a caller could find out which items exist and link to them. Both
  get the same `400 UNKNOWN_REFERENCE` at the field now, in a plain write, a nested item, a published draft and a scheduled change. A link
  that stays as it is still saves. The answer to a missing key no longer shows the text of the database.
- **A change or removal of several items is saved whole or not at all** (#1446). `PATCH /items/{collection}` and `DELETE /items/{collection}`
  with several keys wrote one item after another, so a request refused at a later item (hidden, missing, a value that is not valid, a row
  policy) had already changed the ones before it. The list is one transaction now: a refused request changes nothing, writes no activity
  entry and starts no webhook. One request makes at most 5,000 changes, the items its relation fields write included. A key named twice in
  a removal is one item. Two requests that change the same items at the same time in another order can get a 409: nothing was saved, so
  send the request again.
- **A provider sign-in that waits for its code is checked again when the code arrives** (#1452). When the provider was unlinked or the
  account was suspended meanwhile, the sign-in is refused: nothing is linked, no sign-in is recorded and no tokens are given.
- **A deleted field or collection leaves the grants** (#1458). Its name stayed in the column lists, and the grants on a deleted collection
  stayed too, so a new field or collection of the same name had the old access at once. A field now leaves the lists of its collection, and
  so does a field that goes because it read what was deleted; a list that becomes empty gives no field, never every field. A deleted
  collection takes its grants with it.
- **A refused write names no field the person may not read** (#1460). A row policy that refuses a write because a field is empty names the
  field only to a person who may read it; anyone else gets the general refusal of the row policy. In a single-item collection the old key of
  a renamed field works for the write that is really made: the first `PATCH` makes the item and needs the right to fill the field in, every
  later one needs the right to change it. A caller with only the other right is no longer refused under the new key.
- **A known fault in the ID tests hides no other fault** (#1463). A marked line of `object_ids.table` names its issue and exactly what is
  wrong, so a new leak on the same line fails the test. The tests also look at the stored bytes of the files, and try the ID of another
  person's item or file in a draft, in a scheduled change and in the `unlink` of a list. All of them are answered like a missing one.
- **A client that sends its request too slowly is disconnected** (#1487). The headers of a request have to arrive within 30 seconds, or
  the connection is closed; a body that stands still for 30 seconds is refused with `408 BODY_TOO_SLOW`. Before, such a connection
  stayed open for ever, so a few thousand of them could stop the server. A slow upload that keeps moving goes on. A kept connection
  is closed after 30 seconds without a request: see "Slow clients" in `docs/connections.md` for a proxy that keeps connections open.
- **An upload is refused before its bytes are read** (#1488). A caller who may not upload files got the `403` only after the server had taken
  the whole form, up to 25 MiB. The right is now checked first, so the refusal comes before the first byte of the form is read, and before
  a wrong form is answered `415` or `400`.
- **Uploads together take a fixed amount of memory** (#1489). Each upload was held whole in memory and nothing limited how many ran at once, so
  200 uploads of 25 MiB took 5 GB. All uploads that are being read now share a budget of four times `HEADLA_FILES_MAX_BYTES`, at least
  128 MiB. One that finds no room waits up to five seconds, then gets `503`. A form without a field is no longer read to its end. Every
  `503 TEMPORARILY_UNAVAILABLE` answer now has a `Retry-After` header. See `docs/files.md`.
- **A list answers at most 10,000 items** (#1490; OWASP ASVS 5.0.0 V15.2.2). A larger `limit` is a `400` that names the largest and where the
  rest is read, and `limit=-1` now means as many as an answer holds: when there are more, it is the same `400`, never a list that is cut. The
  same number holds for the items a field links. `HEADLA_MAX_LIMIT` sets another number. It holds for every route that takes the items query;
  `GET /users` and `GET /roles` now also read `limit`, `offset` and `page`, and still answer everything without them.
- **A database query of a request ends after a time limit** (#1491). Eight slow queries at once, such as a search over a large collection
  without an index, held every database connection and kept all other requests waiting. PostgreSQL now ends a query that a request started
  after 30 seconds, and the request gets a `503` with the new code `REQUEST_TOOK_TOO_LONG`. `HEADLA_QUERY_SECONDS` sets another limit.
  Migrations, background jobs, changes of the data model and exports keep the time they need.
- **Only a few passwords are hashed at the same time** (#1492). Sign-ins from many addresses at once could take almost 10 GB of memory.
  The server now hashes at most as many passwords at once as the machine has cores, and never more than eight; the others wait for
  their turn. One that waits more than 10 seconds gets `503` with `Retry-After`, the same for every email, and counts no failed attempt.
- **A picture keeps at most 50 resized copies** (#1493). Everybody who may read a picture could fill the disk or the bucket by asking for
  thousands of sizes, because each copy was kept. A further size is still answered, but its copy is not kept, and the copies that are sent without
  being kept take a fixed amount of memory together. See `docs/files.md`.
- **The name of a file ends with an ending of the type its bytes have** (#1494). A text named `invoice.png.bat` was kept and offered for download
  under that name, so the person who saved it could start it with a double click. It is now kept as `invoice.png.bat.txt`: a name with
  another ending, or with none, gets the usual one of the type added, at the upload, when the name is changed (also by a draft or a scheduled change) and when a file kept before is
  downloaded. The docs also say plainly that Headla does not check uploaded files for malware, and what it does instead.
- **Only Headla's own account can read the files it keeps on disk** (#1497). The local driver made its folder and the uploaded files with the
  default rights of the system, so on a usual Linux server every other account could read them. The folder is now made with the rights `0700`
  and each file with `0600`. A folder that exists keeps its rights, and the start warns when it is open to others: close it with `chmod 700`.
- **No call to another server goes to a link-local, unspecified or multicast address** (#1498). A host name that leads to such an IP
  (`169.254.169.254`, for example) is refused when the connection is made, for webhooks, sign-in providers, the breach check, the log export
  and a files store. Before, only a webhook was checked, and only an IP written in its address. Private networks and this machine stay allowed.
- **The operator can list the hosts that Headla may call** (#1499). `HEADLA_OUTBOUND_HOSTS` takes host names and `*.example.com`, separated by
  commas. Webhooks, sign-in providers, the mail server and the public service of the leaked passwords are then called only at a listed host, and an
  address with another one is refused when it is saved. What the operator names in a variable of its own (a files store, the log export) needs no
  place in the list. Without the variable every host may be called, as before. A value that cannot be read stops the start.
- **The websites that may read the API from a browser can be listed** (#1500). `HEADLA_ALLOWED_ORIGINS` takes origins separated by commas
  (`https://www.example.com`), or `none`. Before, every website that a person opened could read what the public role may read, also from an API
  that only a company's own network reaches. Without the variable that stays so. A value that is not an origin stops the start, and
  no setting ever allows the cookie to another website.
- **The secret of a one-time link never reaches a server log** (#1501). The links of an invite, a password reset, a locked account and an email
  change now carry their secret after a `#`, which a browser never sends to a server, and no longer in the query, where the log of a
  reverse proxy could keep it. The page takes it out of the address bar once it has read it. A page that is loaded again asks for the
  link in the email to be opened again. A link sent before the update no longer works; ask for a new one.
- **A server says when its secret is kept in the database it protects** (#1503). Without `HEADLA_SECRET`, Headla makes a secret and keeps it in
  its own database, so whoever gets a copy of the database can open the saved passwords and keys and sign in as anyone. A server that other
  machines can reach now warns of it at every start and names the way out: `HEADLA_SECRET`, `HEADLA_SECRET_PREVIOUS=project` and
  `headla secret rotate`. The page Project settings shows the same sentence to a person who may read and change all settings, and `GET /settings`
  has it as `secret_warning`. A server that only its own machine reaches says nothing; one with
  `HEADLA_TRUSTED_PROXIES` counts as reached by others.
- **The start says when the database account has more rights than Headla needs** (#1504). With a superuser or an account with `BYPASSRLS`,
  one fault in a query of the server reaches far more than its own database. The start now names the account, the right it does not need and
  the rights that are enough: in one line for a database on this machine, and as a warning and the security event `sys_database_account` for
  one on another machine. `docs/connections.md` has the SQL for an account that is enough, and the tests start Headla with exactly that one.
- **A stored password hash is renewed when the cost has been raised** (#1506; OWASP ASVS 5.0.0 V11.2.2 and V11.4.2). A hash that an older
  release made with a lower cost, or with another algorithm, is replaced by one of today after the next complete sign-in with the password. No session
  ends and no notice is sent; a password change at the same moment wins.
- **A known fault in a library is found within a day** (#1510). The check for known faults ran only when somebody changed the code. It
  now also runs every day on `main` and on the last release, and opens one issue for each fault. SECURITY.md says how soon we aim to
  repair one: 7 days when it is critical, 14 when high, 30 when medium, and with the next release when low.
- **The password in `REDIS_URL` is no longer printed at the start** (#1511). The lines that say where Headla runs showed the whole address, so the
  password ended in the log of the system. It is left out now, as the one of the database already was.
- **The rich text sanitiser is checked in a real browser** (#1514). A new self-test step hands the known tricks and 400 generated texts to the sanitiser, sets each result in a page of the test browser and reads the page back: only elements and attributes of the allow list may be there, and no script may run.
- **A photo loses the place where it was taken before others see it** (#1515). Headla takes the camera data (place, time, device, comments,
  previews) out of every JPEG, PNG and WebP picture that is uploaded. The picture data, the colour profile and the turn of the photo stay as
  they are. The new setting "Keep the camera data of photos" (`keep_camera_data`, off by default) keeps the file as it was sent. GIF pictures, videos and
  documents are not changed.
- **A query parameter that is given twice is refused** (#1520). A second `limit`, `search`, `filter[field][_eq]` or any other parameter
  with one value is now a `400` that names it, on every route. Before, some routes read the first and others the last, so a program in
  front of Headla could check another value than the one that counted. The lists `sort`, `fields`, `count`, `aggregate` and `rights` may
  still be repeated.
- **A refused restore or publish no longer tells what a hidden field holds** (#1524). When a version was put back, or a draft or a scheduled
  change was written, and the link in a field the caller may write and not read led to a hidden or deleted item, the answer named the field and
  the key. It now says only that a value the role may not see is a link to nothing, and the server log names the field. This holds for every
  refusal of a saved value, and for the versions of a file. A field that was deleted since is not named either when a draft or a scheduled
  change holds it: the answer is `400 INVALID_BODY` in general words, or that of a hidden field for a person who may have one. The server log
  has the name; for a draft it is in an `input_validation_fail` event, because no right was refused.
- **The security checklist says what is true after the repairs** (#1533). Every row of `docs/asvs.md` whose finding was repaired was judged again:
  seven more requirements of OWASP ASVS 5.0.0 are met, one (V2.3.3, an upload that is broken off) is partly met again, and each open row of level 1 and 2 names the open issue of the part that is left. The page
  says plainly that Headla is judged against level 2 by the project itself, and what only the operator can do. A test fails when an open row
  names an issue that the change log says is done.
- **A browser reads sanitised rich text as it was written** (#1542). An element that HTML does not allow where it stands (a link in a link,
  a heading or a list in a paragraph, an entry of a list in another entry) now ends what is open first, so a browser moves nothing. The
  self-test compares the text and the nesting that the browser reads with what the sanitiser wrote.
  Bold, italics, underlined and struck text and code that end this way go on after it, up to their own end tag; a link does not.
- **Several new items in one request are saved whole or not at all** (#1556). `POST /items/{collection}` with a list made one item after
  another, so a request refused at a later item (a value that is not valid, a unique field, a row policy) had already stored the ones
  before it, and sending it again made them twice. The list is one transaction now: a refused request creates nothing, writes no activity
  entry and starts no webhook. One request makes at most 5,000 changes, the items its relation fields write included. An empty list from a
  caller who may not add items is refused with 403, like a full one.
- **A client that does not read its answer is disconnected** (#1562). An answer that cannot be sent on for 30 seconds ends with its
  connection, over plain HTTP and over TLS. Before, a client that asked for a large file and stopped reading kept its connection and
  the part of the answer in memory for as long as it liked. A slow download that keeps moving goes on. See "Slow clients" in
  `docs/connections.md`.
- **An answer writes at most 100,000 items, those shown in others included** (#1565; OWASP ASVS 5.0.0 V15.2.2). A related item that many
  items show was read once and written into each of them without an end, so a short request could fill the memory of the server. The number is
  ten times the largest `limit`, and more is a `400` before the copies are made. A batch of an export that links more is read in smaller ones;
  only one item that alone links more is refused.
- **The reason of a failed scheduled change is shown only to who may read its fields** (#1568). The reason is written for the person who set the
  change and can name a field, a collection and a key. `GET /items/{collection}/{id}/schedules` showed it to everybody who may read and change
  the item. Headla now keeps which fields the reason speaks of, also when a field is renamed, and a person who may not read all of them gets a
  general sentence.
- **A client that sends its request too slowly is a security event** (#1570). Headers that do not arrive in time and a body that stands
  still are written to the server log as `slow_client` and counted in `GET /server/security-events`; before, they left no trace there.
  A client that is only idle between two requests is not logged. A request whose body stands still now always counts for the rate limit
  of its address, also when an old name of a collection or field is looked up in it. The Caddy examples in `docs/connections.md` and
  `docs/install.md` close idle connections to Headla after 20 seconds, before Headla closes them itself.
- **A deeply nested filter in brackets no longer ends the server** (#1581). One address with thousands of brackets
  (`filter[[[[…`), sent by anyone and to any collection, overflowed the stack and stopped the whole process. A filter in brackets may now
  have at most 127 parts, as deep as the JSON form, and a deeper one is a `400 INVALID_QUERY_PARAMETER` on every route.
- **A key that is given twice in a JSON filter is refused** (#1582). `filter={"slug":{"_eq":"a","_eq":"b"}}` was read as its last `_eq`, and
  nobody was told; it is now a `400` that names the key, and so is a second key in `aggregate`. The same key in two objects of a list
  (`_and`, `_or`) stays allowed. The rule also holds for a request that uses the old key of a renamed field or collection, and the old and
  the new key of one field in one object are refused too.
- **Slow exports and waiting changes no longer hold every database connection** (#1583). The exports of a server take turns: at most three
  read the database at once, and one that waits 10 seconds for its first turn gets a `503` with `Retry-After`. The time limit of a query
  (`HEADLA_QUERY_SECONDS`) now holds for everything a request reads and writes, also for its wait behind a lock: the look-up of a session, or
  a change of a role, a person or the settings. Only a change of the data model keeps the time it needs.
- **The daily check for known faults names the severity and never hides an unfinished check** (#1586). The issue of a fault says critical,
  high, medium or low, the words that SECURITY.md sets the repair times by. When the advisory gives nothing to compute it from, the issue
  says that the maintainer sets it. A check that finds a fault but cannot finish, for example because it cannot read which versions were
  withdrawn, now fails as unfinished and still opens the issue of the fault.
- **A request body that is too large always counts for the rate limit** (#1591). While an old name of a collection or field still worked, a
  JSON write to `/items/...` with a body over 10 MB was refused before it was counted, so a client could send them without end. The
  refusal is now a problem document, `413 BODY_TOO_LARGE`, with the security headers, and a website that may read the API can read it. A
  client that went away in the middle of its body is no longer taken for one whose body is too large.
- **A change of many items keeps one copy of the sent values, and reads each link as the column does** (#1606). `PATCH /items/{collection}`
  with thousands of keys and one long value held a copy of that value for each item while the change was planned, so a body within the
  size limit could use up the memory of the server. Equal values are held once now. In a collection with formulas or rules, a link written
  as `7.0` or `" 7 "` was taken for an emptied link by the later items of the same list and by a lock on linked items; it is read as the
  key 7, as the column reads it.
- **A request waits at most ten seconds for all its password hashes together** (#1607). Making or checking several recovery codes could
  wait ten seconds for each of them. A first password with a wrong ticket and a wrong code for new recovery codes are now refused
  before anything is hashed for them.
- **A key that is given twice in a JSON body is refused** (#1608). `{"title":"a","title":"b"}` was read as its last `title`, and nobody was
  told; it is now a `400 INVALID_BODY` that names the key, on every route, at every depth, and also when the request uses the old key of a
  renamed field or collection. The same key in two items of one list stays allowed. The key `$serde_json::private::RawValue`, whose text was
  read as a part of the body, is refused too.
- **Only Headla's own account can read the emails the log transport writes down** (#1619). With `HEADLA_MAIL=log` (for development) the
  folder and the messages in it had the default rights of the system, so another account of the machine could read an invite or
  password reset link. The folder is now made with the rights `0700` and each file with `0600`. A folder that exists keeps its rights:
  close one from an earlier version with `chmod 700`.
- **The items shown in others take at most 64 MB of an answer** (#1632; OWASP ASVS 5.0.0 V15.2.2). Ten thousand small articles that show one
  author with a long text made an answer of about 1 GB from one short request, although the number of items was allowed. More is now a `400`
  before the copies are made; the answer of a write has only the ids then, and an export reads smaller batches.
- **The reason of a failed scheduled change names a row policy only to who may know it** (#1639). When a row policy refused the change, the reason
  says the name of the policy, which belongs to the role of the person who set the change. `GET /items/{collection}/{id}/schedules` showed it to
  everybody who may read and change the item. Now only the person who set the change and those who may read the row policies get it; anybody else
  gets a general sentence. This holds for changes that failed before the update too.
- **A deleted field takes the reasons that speak of it with it** (#1641). The reason of a failed scheduled change stayed when a field it speaks of
  was deleted. A person who may read a new field with the same key was then told the old reason, which can name a collection and the key of a
  hidden item. Deleting a field now replaces such a reason with a general one, in the same transaction, also for a change that runs at that
  moment.
- **The Redis of the compose file asks for a password** (#1650). The `compose.yaml` of [docs/install.md](docs/install.md) started Redis open to every
  container of its network. The page now makes a `CACHE_PASSWORD`, and Redis lets in one account only, which may use the keys of Headla and
  nothing else.
- **Rich text sanitiser reviewed, fuzzed and fixed** (#167). The project's own sanitiser is kept (a well-known Rust library needs MPL-2.0 crates that `deny.toml` does not allow). It was reviewed against the OWASP XSS Prevention Cheat Sheet (the review is written down in the controls and formats guide) and now runs 20,000 generated inputs per test run against its allow list. The fuzzing found that a link address with an `&` was encoded again on every second pass; an entity in an address is now kept as written.
- **Changes of the permissions no longer hold every database connection behind one long write** (#1680). Each of them makes the row-level
  security policies again, and that waits for a table in use as long as it takes. The rebuilds of a server now wait without a connection, one
  runs at a time, and the next one does the work for all that wait. A rebuild also goes on when its client goes away. The changes themselves
  take turns too, also those whose client went away: only the next one waits with a connection, and one whose turn does not come within the time limit of a query gets a `503`.
- **The items of a list take at most 64 MB of an answer** (#1687; OWASP ASVS 5.0.0 V15.2.2). A list of 10,000 items with long texts was an
  answer of about 1 GB, built whole in memory from one request. Each row is now cut to the fields that are asked for and counted while it is
  read, and the read ends at the limit with a `400` that says how to read less at once. The items that a field shows in others are counted
  while they are read too. One item alone is never refused for its own texts, the answer of a write has only the ids then, and an export
  reads smaller batches.
- **The compose file gives Headla a database account that is no superuser** (#1708). The `compose.yaml` of
  [docs/install.md](docs/install.md) ran Headla with the first account of the PostgreSQL image, a superuser. The first start of the database now
  makes the account `headla`, which owns its database and may make roles, and the administrator `postgres` has a password of its own that
  Headla does not get. [docs/connections.md](docs/connections.md) says how a project that runs with a superuser moves to such an account, and
  [docs/backups.md](docs/backups.md) has the restore for the compose file.
- **`hostaddr` counts as the machine of the database** (#1722). `DATABASE_URL` may name an address that overrides the host
  (`?hostaddr=10.0.0.5`, or `PGHOSTADDR` in the environment). Headla looked only at the host, so with `localhost` as the host a connection
  to another machine could go without TLS, and a superuser there got only a note. The rules for connections to another machine now look at
  the machine that is reached. The start also says that the database account has too many rights as soon as it is connected, so a start that
  fails later has said it too.
- **The entries of the activity and the versions of an item take at most 64 MB of an answer** (#1723; OWASP ASVS 5.0.0 V15.2.2). `GET /activity`
  answers up to 10,000 entries with the item before and after each change, and the versions of an item come with the whole row, so entries of
  items with long texts made one very large answer. They are now counted while they are read, and the read ends at the limit with a `400` that
  says how to read less at once. One entry alone is never refused. The admin then reads such a list in
  smaller parts, so the activity page and the versions of an item stay as they were.
- **The items that several fields show count together while they are read** (#1731; OWASP ASVS 5.0.0 V15.2.2). A list that named nine relation
  fields read up to 64 MB of items for each of them, and more for each level below, before it was refused. Now one count goes through every read
  of the answer, so the reads end when all of them together reach 64 MB.
- **The addresses that Headla never calls include their other forms, and the mail server follows the rule** (#1738). An IPv6 address that
  carries a refused IPv4 address (NAT64 `64:ff9b::/96`, 6to4 `2002::/16`, `::169.254.169.254`) is refused, and so are `100.100.100.200` and
  `fd00:ec2::254`, where some hosting companies hand out the keys of a server. A message is no longer sent to a mail server at such an
  address, also when its name leads there: the job fails and says why.
- **The TLS check of `DATABASE_URL` judges the mode that is used** (#1761). Headla read the first `sslmode` of the address, but the
  connection is made with the last one, which may also be written `ssl-mode` or `%73slmode`. With
  `?sslmode=verify-full&sslmode=disable` the start said nothing and a connection to another machine could go without TLS. The check now
  asks for the mode that the connection is made with. An address of another machine without a mode gets `verify-full` also when it has a
  part after `#`, and `DATABASE_CA_FILE` leaves a mode written `ssl-mode` as it is.
- **A new cipher for sealed values can stand beside the old one** (#1810; OWASP ASVS 5.0.0 V11.2.2). Each version of the sealed format is one entry of a
  table with its key derivation and its cipher: the newest seals, every one opens, and `headla secret rotate` seals old values again. Values sealed
  before still open, and nothing has to be done after the update.
- **`headla db reset` checks the connection before it connects** (#1821). The command, which only runs with `HEADLA_DEV=1`, dropped the
  database before it held `DATABASE_URL` to the TLS rules of a start, so it could reach another machine without TLS. It now first
  checks the settings that a start reads before it connects: an address that may be plain is refused, one without a mode gets `verify-full`,
  and nothing is dropped when one of them would stop the start. The listener and its certificate belong to
  `headla serve` and are not checked. The documentation no longer says that the name `sslmode` may be in capitals; only the mode may.
- **The S3 file store takes no more memory than it needs and deletes only the objects of the file** (#1838). From a store that ignores `Range`,
  Headla keeps only the part it asked for, no longer the whole object for each part. A store that ignores the prefix of a listing gets an error
  before anything is deleted, so no other file and no object of other software in the bucket is removed.
  A part that starts at another place than the one asked for is an error too, never wrong bytes in the middle of a file.
- **A saved change of the permissions always reaches the database policies** (#1844). When the client went away right after the save of a
  grant, a row policy, a deleted role or access policy, or a change of the data model, the row-level security policies were not made again, so
  a right that was taken away could stay in force until the next change or start. The save and the rebuild now go on together, whether or not
  the client waits for the answer.
- **A listing of the S3 file store always ends** (#1848). A store that names a new page on every page was asked for ever, and the list grew in
  memory without an end. The list of the copies of one file now has at most 10 pages, and the list of all files, which the nightly sweep reads,
  at most 2,000, with 1,000 objects and 256 KiB of names counted for each page. A longer list is an error, and nothing is deleted.
- **Only an administrator changes the sign-in providers and the mail server** (#1850). A role that may edit the project settings could point a
  provider or the mail server at a server of its own and reach the account of an administrator. Such a change now needs an administrator, a
  person or an API token with that role, and is otherwise refused with `403` as a whole; the admin shows these parts as read-only. A provider
  never signs in to the account of an administrator by its email address any more: they link it from their account page.
- **Only an administrator chooses a number key** (#1851). In a collection with number keys everybody who may add items, a visitor too, could
  send the largest number as `id`, and every item after it failed. Such an `id` is now refused with `400 VALIDATION_FAILED` and the new reason
  `ADMINISTRATOR_ONLY`, also in a list, in an item that a relation field makes and in a row of a junction. An administrator gives a number from 1 to
  9,007,199,253,740,991. UUID and text keys are as before. The
  counter of a collection only moves up now: a given key used to set it to the largest key that was there, so the keys of deleted items
  were given out again.
- **A publish writes the draft that the person has seen** (#1853). A draft has a `version` that goes up with each save. `POST …/publish` needs the
  version that was looked at (`{"version": 7}`), and a scheduled publish needs it as `draft_version`. When somebody changed the draft meanwhile, nothing is
  written: the publish is a `409`, and the scheduled one ends as failed. Before, whoever could save a draft and not publish could change it after an
  editor had scheduled it, and the new text went live in the name of the editor. A save of the draft at the moment of a publish is no longer lost.
- **An API token is held by the limits of its maker's other roles** (#1854). A token runs with one role, so it was free of what another
  role of the same person blocks, and of the addresses another role is limited to. Such a token is no longer made (`400` at the field `role`),
  and one that is there is refused while its maker holds a role with a block or an address list that the role of the token does not have.
  Tokens made by an administrator work as before.
- **Behind a proxy the address of the client comes from one header only** (#1858). Headla read `Forwarded` before `X-Forwarded-For`, but
  Caddy and nginx write only the second and pass the first on, so any visitor could choose their address and get round the address list of
  a role, the rate limits and the lock after wrong passwords. Now only `X-Forwarded-For` and `X-Forwarded-Proto` are read.
  **Upgrade note:** for a proxy that writes `Forwarded`, set the new `HEADLA_PROXY_HEADER=forwarded`; the log says once after a start
  when a listed proxy sends the header that is not read. The examples for Caddy and nginx now remove a `Forwarded` header of the client.
- **What one visitor can hold open and in memory is limited** (#1859). Before, a visitor could send nearly all of 10 MiB to the sign-in and
  then a byte now and then, a hundred times a minute, until the server had no memory or no open file left. Now the body of a request that is
  no upload has 60 seconds as a whole (`408 BODY_TOO_SLOW`). It may have 64 KiB for signing in and the first-run setup, 1 MiB for anybody
  else who is not signed in, and 10 MiB as before for who is; a larger one is refused before it is read. The bodies of signed-in callers share 64 MiB
  of memory and those of everybody else another 64 MiB (`503` with `Retry-After` when it is full; a body of at most 4 KiB, as for signing in, needs none of it; one
  person or API token has a quarter), one address has at most 100 open requests (the new `429 TOO_MANY_OPEN_REQUESTS`), and the number of
  connections stays below the open files that the system allows. A client that reads an answer very slowly is disconnected after a time that grows
  with the answer; downloads and uploads are not. **Upgrade note:** set `HEADLA_TRUSTED_PROXIES` when a proxy stands in front, or all visitors
  share the 100 requests of its address; add `LimitNOFILE=16384` to a systemd service made from the older example (`docs/install.md`).
- **Nothing that a visitor sends is stored without a limit** (#1860). An `x-request-id` of the client is kept only when it has 1 to 64
  characters of `A-Z a-z 0-9 . _ -`; for any other Headla makes its own id, and the answer has the one that is used. Before, an id of
  any length was stored with each entry of the activity list. A security event names at most 20 refused fields, and the cause of a
  server error is cut in the log at 2,000 characters and stays one line.
- **Visitors can no longer hold every database connection** (#1861). A caller who is not signed in could send filters with thousands of
  conditions, each running for 30 seconds, until everybody else got a `503`. Callers who are not signed in now have four connections of their
  own beside the eight of everybody else, and a query of theirs ends after 10 seconds. A filter, also that of a row policy, holds at most 200
  conditions; `sort` and `aggregate` take at most 20 parts, `fields` 200 names and `search` 100 words. An address longer than 32 KiB is
  refused with `414 ADDRESS_TOO_LONG`. One running `headla` now opens up to 20 connections to PostgreSQL instead of 16. The
  filter panel of a list says so when its filters together would make an address that is too long.
- **Another web page can no longer send the first-run setup** (#1862). `POST /setup` makes the first administrator and asks for no
  sign-in, so any page open in the browser of an operator who reached a fresh server could send it first with a password of its own. It now
  answers `403` to a request whose `Origin` or `Sec-Fetch-Site` names another website, and `/setup` gives no website a CORS permission,
  whatever `HEADLA_ALLOWED_ORIGINS` says. The setup page and a program such as `curl` work as before.
- **The nightly clean-up never deletes the files of another project** (#1863). Each project has an ID in its database, and a small marker beside
  its files names it. Headla does not start on a folder or a bucket that holds the files of another project, and the clean-up reads the marker again
  before it removes anything. `HEADLA_FILES_S3_PREFIX` lets several projects share one bucket, `headla files take-over` makes the files of a place
  this project's after a move, and `headla project new-id` makes a copied database a project of its own.
- **The rate limit works without Redis as well as with it** (#1864). A request to `/items/...`, `/collections/...` or `/fields/...` is
  counted before the data model is read, so a refused one makes no query. The counters kept in memory while Redis is away no longer
  start again all together when there are 20,000 of them: only the one unused for the longest time makes room, and an address over its
  limit makes no counters for made-up tokens.
- **A saved change of the permissions always clears the cache** (#1872). When the client went away right after the save of a role, of an
  access policy and the roles it is attached to, or of the roles or the status of a person (an accepted invite too), the server could go on
  with the old permissions until the next change or until the cached copy expired, so a right that was taken away worked that long. The save,
  the cleared cache and the message to the other instances now go on together, whether or not the client waits for the answer.
- **A locked decimal is held in every digit** (#1881). A `readonly` rule compared the stored and the sent number as binary numbers, which hold
  about 16 digits, so a request could change the digits after them (`0.1234567890123456789` to `0.1234567890123456780`). It is refused now; the
  same value written in another way (`"10"` and `10.0`) still passes.
- **The name of a person has at most 100 characters** (#1883). A longer `first_name` or `last_name` is refused with `400 VALIDATION_FAILED`
  on the field, for the own account, a new person and an invite. Before, a signed-in person could store a name of up to 10 MiB in their own
  account. The spaces around a name are now also left out when a person is changed, as they were for a new one. A longer name that is
  stored already stays until it is changed.
- **A draft says that it holds more than you are shown** (#1884). `GET …/draft` and the answer of a save have `"hidden": true` when the draft holds
  fields that the reader may not see, without naming them. The admin says it in the notice of the draft and beside the form that schedules a publish,
  so nobody makes a value live without knowing that there is one.
- **Two saves of the project settings at the same time keep the changes of both** (#1889). A save read all settings and wrote all of them, so
  a new project name could bring back the mail server, its password or the sender that an administrator had replaced a moment before, and
  the activity log did not say so. A save now reads the settings and writes them in one step; who may change what, and what the log
  names, is decided on what is stored then.
- **The first-run setup refuses a host name that is not the server's own** (#1891). A page could give its own name the address of a fresh
  server after it was loaded (DNS rebinding); the browser then called its requests same-origin, and the page could make the first
  administrator. From a browser, `POST /setup` now takes only an IP address, `localhost` or the host of `HEADLA_PUBLIC_URL`, and answers
  `403` to any other name. Set `HEADLA_PUBLIC_URL` before you do the setup through a proxy. A program such as `curl` works as before.
- **The debug log keeps to the limits too** (#1893). With `RUST_LOG=debug` each line about a request held its whole address, up to 32 KiB,
  query included. It now holds the first 200 characters of the method and of the path, and never the query. The activity entry of a
  failed sign-in also names the program (`User-Agent`, its first 300 characters), as the other sign-in entries do.
- **A locked number is held in every digit, also a long one** (#1910, #1903). A `readonly` rule still compared a number of more than 30 digits
  as a binary number, which holds about 16. A request could change a locked whole number past 2^53 (10000000000000001) with a text of
  zeros and a near number, and the last digits of a long decimal that SQL had put into the column. Both are refused now.
  A number is compared as the field would store it: a float near 1152921504606847000 that would be written as 1152921504606846976 is
  a change.
- **The small preview in the first block of a JPEG goes too** (#1912). That block (JFIF) can hold a preview that shows the photo as it was before a
  crop or an edit. Headla now takes it out of an uploaded photo with the other camera data, and keeps the density of the picture.
- **Slow queries of visitors no longer keep a person from signing in** (#1924). Signing in, renewing a session, a password reset and the first
  set-up shared four database connections with everything visitors ask, so a flood of slow queries answered them with a `503`. Two of the four are
  now kept for them. Visitors have the other two, and one of their exports reads at a time. The number of connections in all
  stays the same.
- **A visitor cannot hide their address behind bytes that are no text** (#1929). A proxy that adds the client's address to the line the client
  sent made one line of both. Headla left out the whole line when the client's part held a byte that is no visible ASCII, so the visitor
  counted as the proxy, or as an address of their choice, for the rate limits, the lock after wrong passwords and the address list of a role.
  The line is now read, and the address that the proxy added counts.
- **A draft is shown with its values before it is published** (#1936). The notice of a draft, and the form that schedules its publish, list the
  values it holds, whole also where the format of a field shows only a part (a date without its time, a rounded number, a Markdown link without its address), and each linked item by its name,
  or by its key when the name can't be read; before, they named only the fields, so somebody could publish values they had never looked at. A draft that lost a field, or in which
  only a field that you may not read was changed, now counts as changed, with words of its own for the second. Your own save is no longer said to be a
  change by somebody else while the page reads the draft again. A draft holds each value as its publish
  will write it (a date and time with an offset in UTC, `"1"` as `true`), so the value shown is the one that goes live. Who saved a draft or a version and is
  not in your list of people is "Someone you cannot see", not a code. The answer of `PATCH …/draft` has `previous_version`, the version the fields were
  added to.
- **The sign-in counters kept in memory have an upper limit** (#1947). While Redis is away, a flood of made-up emails made the memory of
  the failure counters grow for an hour, and each further attempt walked through all of it. Now there are at most 10,000: a new counter
  takes the place of the one unused for the longest time, and a locked one goes last.
- **The names of roles, access policies and row policies have a length limit** (#1953). Only an empty name was refused, so a name of a million
  characters was stored and sent in every answer that lists it. A name now has at most 100 characters, and a longer one is refused at the field
  `name`. A name that is stored already stays, also when it is sent along unchanged with another change.
- **Clients in a TLS handshake count as connections** (#1959). Before, up to 320 clients that had not finished their handshake, or had just
  done so, came on top of the limit on open connections, so a visitor could still use up every open file of a server that is allowed few. Now a client takes
  its place before its handshake. Outside Linux the limit follows what the system really allows: on macOS a raised `ulimit -n` counts, where
  Headla always took 128 connections before, and on Windows the limit is 10,000 connections.
- **What a sign-in saves no longer waits behind signed-in callers** (#1978). The save of a password reset, of the first set-up and of a
  sign-up with a provider is a task of its own, and it took one of the eight database connections of signed-in callers, with their time limit of
  30 seconds. With all eight taken, a password reset answered `503` after its link was used up. These saves now take the connections
  kept for signing in, and their queries end after 10 seconds. An upload, which is kept in such a task too, takes the connections of its request.
- **The address of a sign-in provider is checked more strictly** (#1989). An address with a user name, a password, a query or a fragment in it is
  refused when it is saved; `http://localhost:x@example.com` counted as this machine before. And with `HEADLA_OUTBOUND_HOSTS` set, Google can be
  turned on only when `accounts.google.com`, `oauth2.googleapis.com` and `www.googleapis.com` are all listed, as was already so for the hosts of
  GitHub; before, the save succeeded and every sign-in failed.
- **The flood guard of the sign-in forgets addresses it no longer needs** (#2070). It kept one entry in memory for every client address it had ever
  seen, so a flood from ever new addresses let the memory of the server grow without a limit. An address that has been quiet is now removed.
- **No CPU-feature build flags** (#311). The AVX-512 backend of `curve25519-dalek` has a known fault (RUSTSEC-2026-0620), and Headla's builds never enable it. A test now fails for any config, manifest, CI job or build script that sets a CPU feature or compiler flag (`crates/arch/tests/build_flags.rs`).
- **curve25519-dalek 5.1.0** (#320). The check of security advisories reported RUSTSEC-2026-0620, a bug in the AVX-512 backend of curve25519-dalek 5.0.0, which jsonwebtoken pulls in. Headla never builds that backend, so it was not affected; the lock file now holds 5.1.0 and the check passes again.
- **An attack scan of the running server before each release** (#501). `sh .github/scripts/attack-scan.sh` runs the baseline scan and the
  API scan of OWASP ZAP against a release build, signed in as an administrator and as an author. A finding of Medium or High risk that is
  neither fixed nor listed with a reason in `.github/attack-scan-rules.txt` stops the release.
- **Two changes of the permissions at the same time no longer fail or undo each other** (#501, found by the attack scan). Each change makes
  the row policies of the database again. Two at once could end with status 500, or with the policies of the older one, so a right that was
  just taken away stayed in the database until the next change. One rebuild now runs at a time and reads the permissions when its turn
  comes. A change of a collection or a field, such as a rename, waits for the same turn, and so does each change of a grant or a row
  policy: a row policy that was narrowed while a rename waited for its table is no longer widened again. A change of a grant or a row
  policy that names a key renamed meanwhile is refused (400).
- **Superuser only for the built-in Administrator role, and always one active administrator** (#508). The superuser switch is
  gone from the role page, the New role dialog and the API (a role body that names `is_superuser`, even as `null`, is refused with `400` on `POST /roles` and `PATCH /roles/:id` alike); only
  the first-run setup makes the Administrator role a superuser, and that role keeps its key and cannot be deleted. Other roles
  get their rights through grants; people become administrators by being added to the Administrator role. Deleting the last
  active administrator, taking them out of the role, suspending or deactivating them is refused with `409` and a sentence
  that says why (a refused change of a person names the field, `status` or `roles`, in `errors`; the admin titles the alert with the refused action and marks that field), checked in the transaction of the change with a row lock so two requests at once cannot both pass. An
  architecture test fails for code that writes the superuser flag anywhere else, and an integration test removes the last
  two administrators at the same moment and finds one left. The last administrator also keeps their last way to sign in. A role an earlier build made a superuser with the old switch
  loses the flag when Headla starts, and its people join the Administrator role first; when no role holds the Administrator
  key any more, the superuser role with the most active people takes it. So a start never leaves a project with no active
  administrator, which would open the first-run setup again.
  The Details tab of a role saves its name and description with Cancel and Save in the header of the page, as the page of a
  person does, and the refusal of the last administrator on a person's page has a button that brings the marked field into view.
- **The admin shows each role only the areas it can use** (#544). `GET /users/me/abilities` lists the privileges the signed-in
  person holds on each collection and system resource, made by the same decision the server enforces. Every admin page declares
  what it needs; the sidebar and the Settings hub leave out what the person may not use, and opening such a page by its address
  shows "You don’t have access to this page" with the page's name. An editor no longer sees Settings. The server still refuses
  every call that is not allowed.
  `can_manage` of `/users/me` now comes from the same list: an area is open when the person may read its system resource, as its
  page needs (`settings` and `schema` were open only with the right to change them). When what the person may do cannot be read,
  the admin says so and offers to try again instead of calling every page closed.
- **Content pages show only what the person may do** (#545). The list of a collection shows "New" only to a person who may add
  items and the bulk delete only to one who may delete them; a person who may only read the items gets no selection boxes and a
  short notice. An item that the person may only read opens with its values in read-only boxes, no required star, a "View" crumb
  and a short notice, without Save, Discard or Delete, and Ctrl+S / Cmd+S does nothing on it. Its draft, versions and scheduled
  changes are not shown to them (the server keeps who changed an item, and when, for those who may change it), and the draft
  buttons, "Restore this version", the schedule form and a cancel are drawn only with the right to change. The server still
  refuses every change that is not allowed.
- **Settings pages show only what the person may change** (#546). A person who may see roles, users, API tokens or the data model
  but not change them reads each page with a short notice: every tab of a role and of a person still switches, the fields are
  shown in read-only boxes, and New, Save, Delete, the selection boxes, the changing entries of the "more" menus, the rename of a
  key, the index and field buttons and the level menus of the Access table are not drawn. Adding or removing the members of a role
  needs the right to change users, the new-user form opened by its address is read-only without the right to add users, signing a person's devices out and resetting their two-factor sign-in too, and a person's
  Activity tab is shown only to one who may read the activity log. The server still refuses every change that is not allowed. The read-only fields and switches keep their words in the text colour, so they read as values, not as unavailable controls.
- **Deleting a role ends the sessions of its members** (#575). The delete raises the token version of every person who held
  the role, deny roles included, in its own transaction, before the memberships go; the role's row is held meanwhile, so no
  one joins it in between. A failure of a later step cannot keep an old refresh token working. An administrator who deletes a
  role they hold stays signed in on this device: `DELETE /roles/{id}` then answers `200` with a new access token and a new
  refresh token (cookie or answer) and ends their other sessions.
- **The demo author changes only their own files, and every refusal fits its caller** (#578). The demo author role could change the title and description of anybody's file. It now has the row policy "own files" for changing files (`uploaded_by` is the signed-in person); another person's file answers `403` and stays as it was. A change or removal that a row policy refuses on an item the caller can read is now a `403` with a reason for its kind of caller instead of a `404`: a person is told the item is not theirs, an API token that it belongs to no person, a visitor gets the ordinary refusal, and any other policy is named. An API token is never asked for a field it cannot fill.
- **The ID-tampering test of files proves the routes work** (#579). On `/files/{id}`, `/assets/{id}` and now also
  `/items/files/{id}`, the test first reads the caller's own file (200) before it checks that another person's file answers
  exactly like a missing one, so a route that fails for every file can no longer pass. The check is shown to fail for a broken
  and for a leaking route.
- **A right two-factor code or proof clears the person's wrong tries** (#631). Setting up two-factor sign-in, turning it off, making new recovery codes, authenticating again before a sensitive change and the current password of a password change counted wrong answers but never cleared them, so typing mistakes a person had already put right added up for an hour and could lock them out of the next security change. A right answer now clears the person's count in its scope; the client address keeps its count, so one known answer never buys more guesses. The lock is still checked before any password or code. All five flows count through one helper, and an architecture test fails for a flow that counts by itself.
- **Two changes at once both end every session** (#741). A role change, a password change or a role delete raises the person's token
  version, which ends their sessions. The new version is now worked out by the database in one step, so two such changes at the same
  time raise it twice and a session made between them ends too. The session that made the change is kept only when it had the version
  right before the change; a password change keeps it in the same step as the new password, so renewing it at that moment no longer
  makes the change fail.
- **Every requirement of the security standard is judged** (#8). `docs/asvs.md` now covers all 17 chapters of OWASP ASVS 5.0.0, files,
  cryptography, configuration and secure coding included, and each gap of level 1 and 2 names an open issue. A test compares the number of
  requirements of each chapter with the standard, so none can be left out, and
  each one that does not apply says why.
- **CSV export neutralises formulas** (#90). A header or cell that starts with `=`, `+`, `-`, `@`, a tab, a carriage
  return or a null is written with a leading single quote inside double quotes, so a spreadsheet shows it as text
  instead of running it (OWASP ASVS 5.0.0 V1.2.10). A real negative number in a numeric column keeps its `-`.
- **Post-quantum key exchange for every TLS connection** (#951). The HTTPS listener and the connections to PostgreSQL, Redis, the mail server and outgoing HTTPS now use one crypto provider, aws-lc-rs, and offer the hybrid group X25519MLKEM768 first; a client or server without it still connects with a classical group. Building Headla now needs a C compiler.
- **Real refresh tokens never lock an address** (#853, review of #751). A refresh token whose session ended or was signed out, or
  one two or more renewals old, is known for the idle timeout after it stopped working (`headla_spent_tokens`, digests only; the
  nightly clean-up removes them a day after the longest idle timeout), so a second tab or a client that retries after a role change
  is refused without counting toward the address's renewal limit. When that record cannot be read, a browser's raced cookie still
  gets its access token, a token no session ever held still counts, and the server logs `renewal_lookup_failed` (and `renewal_grace_failed` when the race grace it then tries fails too); a
  token known as never held does not try the race grace.
- **The account lock has no ways around it** (#424, review of #412). A provider sign-in that waits for its two-factor code is
  refused while the account is locked, and no code is checked. The lock's message is its own ("Your account was locked"), goes only
  to active accounts and counts against the password-reset limit, so locking an account again and again cannot flood its owner.
  Every lift of a lock is in the activity list, also when a new password lifts it. Unlocking an account that does not exist is
  `404`, and unlocking always clears the count of failed sign-ins. A lock setting in Settings that is not a whole number now shows
  the server's message instead of seeming to save. The self-test puts back the lock settings it found.
- **A filter, sort or aggregate through a relation cannot reach a column the caller may not read** (#302). Filtering articles by
  `author.email`, sorting by `author.email` or aggregating it was answered even when the role may read articles but not the email of
  authors, so the email could be learned one guess at a time. Every level of the path is now checked against the caller's column grants
  (and the caller must be allowed to read the related collection): the request is `403`, the same answer as for an unreadable field of the
  collection itself. Rows were already limited by row-level security.
- **Logs go to a separate system, business-rule refusals and Redis outages are logged** (#115, #116;
  OWASP ASVS 5.0.0 V16.3.3, V16.3.4, V16.4.3; OWASP Logging Cheat Sheet). An operator can name a **sink** for
  the activity list and the security events: `HEADLA_LOG_EXPORT_FILE` (an append-only file of JSON lines)
  and/or `HEADLA_LOG_EXPORT_URL` with `HEADLA_LOG_EXPORT_SECRET` (a webhook; each batch is a `POST` signed with
  HMAC-SHA256 over `{timestamp}.{body}`). An **offset per sink** (`headla_export_offsets`) moves only after the
  sink accepted a batch, in the transaction that holds the offset row, so entries arrive **once and in order**,
  also after a restart and after a crash between a file's write and the offset; a sink that is down loses nothing.
  The nightly retention now keeps an entry until every sink has it (`headla_forget_activity(cutoff,
  exported_to)`). A request refused by a rule of the application (`409 CONFLICT`, `409 RECORD_NOT_UNIQUE`) is a
  new **`business_rule_fail`** event with the route and the code, never a value. The last-superuser refusals
  are now `409 CONFLICT` (they were `400 INVALID_PAYLOAD`), so they are that event too. A failure of Redis
  after start-up is **one `sys_connect_fail` line per outage** with the reason (a refused certificate is in it)
  and one `sys_connect_ok` when it ends, not one per miss. `docs/security/logging.md` says how to configure the
  export; V16.3.3, V16.3.4 and V16.4.3 are now met.
- **No plain listener on a public address, no `sslmode=require` to another machine** (#114, #119; ASVS 5.0.0
  V12.2.1 and V12.3.2; OWASP REST Security Cheat Sheet, "HTTPS"; PostgreSQL documentation, "Protection Provided
  in Different Modes"). `headla --host 0.0.0.0` (or any address other machines can reach) with neither
  `HEADLA_TLS_CERT` nor `HEADLA_TRUSTED_PROXIES` **stops at start-up** with a message, unless `listen` (or the
  address) is named in `HEADLA_ALLOW_PLAINTEXT`, which starts with a warning. `sslmode=require` in
  `DATABASE_URL` to another machine, which encrypts but does not check the certificate, is refused the same way
  (`postgres` or the host in `HEADLA_ALLOW_PLAINTEXT`), and the message says to use `verify-full` with
  `DATABASE_CA_FILE`. A log export webhook over `http://` to another machine needs `export` named too.
  **Upgrade note:** a deployment that listens on `0.0.0.0` behind a proxy must set `HEADLA_TRUSTED_PROXIES`
  (which it should anyway, for the client address and HSTS).
- **The demo logins have no fixed password** (#102; OWASP ASVS 5.0.0 V6.3.2, ETSI EN 303 645 provision 5.1,
  CWE-1392). Every install makes a **different random password for each of the three demo accounts** when it
  adds the demo content (four groups of five characters, 100 random bits, they pass the password policy).
  Only their hashes are stored; they are **printed once in the terminal** that started the demo and never
  appear in an API answer. `HEADLA_DEMO_PASSWORD` sets one password of your own for all three and has to pass
  the same policy. A demo **listens on 127.0.0.1 only**: `--host 0.0.0.0` (or any address other machines can
  reach) is refused with a message unless `--demo-public` is added. The admin shows a **"Demo project"
  banner** (`GET /server/info` says `"demo": true`). The old fixed passwords are gone from the README, the
  docs, the tests and the self-test, and a test searches the whole repository for them. The self-test uses a
  random password of its own per run, or reads `HEADLA_DEMO_PASSWORD` when it runs against a server.
- **One password policy, a longer minimum, context words and a breach check** (#65, #66, #67). Every way of
  setting a password (the first-run setup, an administrator, a person's own change, a reset link, an invite
  link) calls the same function. There is **no composition rule** any more: the letter-and-number rule of
  the setup and its checklist line are gone, a passphrase of lower-case words passes. The shortest password
  is **15 characters** for an account without two-factor sign-in (the setting `password_min_length` is 15 to
  128, default 15, it was 12 to 128) and **12** with it or when a role requires it (never under 8); a person
  with two-factor sign-in and a shorter password cannot turn it off until they have changed it. A password
  made of the **project name, "headla", the email address or its local part, or the person's name** (also
  with digits, years and symbols) is refused; the list is in `docs/auth-security.md`. A new setting
  `check_breached_passwords`, **off by default**, asks the Pwned Passwords range service about new passwords
  (only five characters of a SHA-1 digest are sent; it fails open and logs); `NOTICE` says no list is bundled.
- **Changing your email address needs your password** (#68). `PATCH /users/me` no longer changes the address.
  `POST /auth/email/change` takes the new address, the password and (with two-factor sign-in) a code, keeps the
  change pending, and queues a confirmation link for the new address and a notice for the old one;
  `POST /auth/email/confirm` (the link's page, on a button click) applies it once and the old address is told.
  **Ending your own sessions asks for the password or a code again** (`DELETE /auth/sessions[/{id}]` with a
  body). The admin has the forms and a dialog; both steps are in the activity list.
- **Email addresses are validated** (#82) with `lettre::Address`, the mail transport's parser, with no control
  characters, at most 254 characters and 64 before the `@`; a bad address is a `400` naming the field `email`.
  The address is stored in lower case as a whole (documented).
- **HTTP hygiene of the API** (#60, #61, #62, #63, #71, #81, #83). Every `401` has a `WWW-Authenticate: Bearer`
  challenge (with `error="invalid_token"` when a token failed, RFC 6750). A known path with a method it lacks is
  `405 METHOD_NOT_ALLOWED` with `Allow` (it was a 404). A request body that is not `application/json` (or
  `+json`) is `415 UNSUPPORTED_MEDIA_TYPE` with `Accept`; a request without a body needs no `Content-Type`.
  Every API answer carries `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`,
  `Content-Security-Policy: default-src 'none'; frame-ancestors 'none'`, `Referrer-Policy: no-referrer` and
  `X-Frame-Options: DENY`. The client address behind a reverse proxy comes from `Forwarded` or
  `X-Forwarded-For` only when the connection is from a proxy listed in `HEADLA_TRUSTED_PROXIES` (CIDR list),
  read from the right; otherwise the headers are ignored. A panic in a handler is caught and answered as a
  `500` problem with a reference (`tower-http` `catch-panic`). Every API request is rate limited per person,
  API token or address (600 reads and 120 writes a minute by default; `HEADLA_RATE_LIMIT`,
  `HEADLA_RATE_LIMIT_WRITES`, 0 = off) with `429` and `Retry-After`. `docs/asvs.md` now has 87 requirements
  met, 50 partly met, 22 not met and 59 not applicable (of 218).
- **Session hardening** (#58). The web admin keeps the access token in memory only: nothing about the
  session is in `localStorage` or `sessionStorage`. The refresh token is an `HttpOnly`, `Secure`,
  `SameSite=Strict` cookie named `__Host-headla_refresh` (`headla_refresh` when the public address is
  `http://`, because browsers refuse the prefix over plain http) that scripts cannot read; the admin signs in with
  `"session": "cookie"` and the answer never holds the refresh token. Requests that use the cookie
  (sign-in, refresh, sign-out) are checked against cross-site requests: the header `X-Headla-Csrf`, Fetch
  Metadata and the `Origin` must match, or the answer is `403`. Sign-out removes the cookie and sends
  `Clear-Site-Data: "storage"`. Scripts and apps keep using the Bearer header and the refresh token in the
  answer, with no cookie. The server enforces an **idle timeout** (24 hours) and an **absolute timeout**
  (30 days, 12 hours without "Keep me signed in") for refresh and access tokens; both are settings
  (`session_idle_hours`, `session_absolute_days`, `session_unremembered_hours`, with a "Sign-in sessions"
  card on the settings page). The admin's pages carry a Content-Security-Policy (no inline script,
  `frame-ancestors 'none'`), `Referrer-Policy: no-referrer`, `X-Frame-Options: DENY` and `nosniff`.
  The `__Host-` prefix needs `Path=/`, so the cookie is not limited to the refresh path.
- **The access token is no longer read from the URL** (#64): `?access_token=` is ignored.
- **`HEADLA_SECRET` must be at least 32 bytes** of random data (#74) and the server refuses to start with
  a shorter or clearly non-random one (`openssl rand -hex 32`). The access-token key is derived from it
  with HKDF (RFC 5869) instead of being the secret itself.
- **Access tokens carry `aud` (the public URL) and the header `typ: at+jwt`** and are refused without
  them, with another value, or without `exp` (#75; RFC 8725, RFC 9068). Tokens made before this update stop
  working: people sign in again.
- **Authenticator lifetimes** (#77, ASVS V6.5.5): a TOTP code is accepted only inside its own 30-second
  step (it was three steps), a reset link lasts 10 minutes (was 30); an invite link stays at 60 minutes,
  as an activation code, with the reason written down.
- **Recovery codes are stored as Argon2id hashes** (#88) instead of a salted SHA-256 digest.
- **Re-authentication replaces the session token** (#89): a sign-in, a password change and a two-factor
  change make a new refresh token and the old one stops; a sign-in from a browser that still holds a
  cookie ends the session behind it; turning two-factor sign-in on or off and new recovery codes offer
  "Also sign out my other sessions" (`end_other_sessions`, on by default in the admin).
- **Standards register and ASVS checklist** (#59): `docs/standards.md` names, for each area, the standard
  and its exact edition (RFC 9457, 9110, 6585, 7519, 8725, 6238, 4226, 5321, 5322, 8314, 3207, 5869, 8446;
  the OWASP Password Storage, Authentication, Credential Stuffing, Session Management, Forgot Password,
  Logging, CSRF, REST Security and Error Handling cheat sheets; NIST SP 800-63B-4 and SP 800-38D;
  PostgreSQL 19 SSL; WCAG 2.2; Rust API Guidelines; SemVer, Keep a Changelog, Conventional Commits,
  Contributor Covenant) and where it applies in Headla. `docs/asvs.md` judges all 218 requirements of the
  ASVS 5.0.0 chapters V1, V2, V3, V4, V6, V7, V8, V9, V12, V14 and V16 (87 met, 50 partly met, 22 not met, 59 not
  applicable), each with code and test evidence. The earlier notes used the 4.0.3 numbers.
  `crates/core/tests/standards_docs.rs` fails when a named path, test or self-test step does not exist
  or a "met" row has no code and test.
- Standard-based tests: RFC 9457 (media type, member types of appendix A, the two examples of section 3,
  no internals), RFC 4226 appendix D HOTP values through the TOTP code path, the Argon2id cost is at
  least an OWASP minimum configuration, the JWT algorithm is pinned and `none`, other algorithms,
  header keys and a wrong issuer are refused (RFC 8725), a password is verified exactly as received,
  long passphrases are accepted, a deleted person is signed out, a forwarded address from a client is not
  believed, a line break in an address or subject cannot inject a header, a password reset does not
  switch two-factor sign-in off.
- The Argon2id cost is now set in code (19 MiB, 2 passes, 1 lane) instead of the library default.
- The queue's retry wait now has jitter (half to all of the exponential wait), so jobs that failed together
  do not return together.
- Review gaps are tracked as issues #60 to #92 (for example 401 without `WWW-Authenticate`, no 405 or 415,
  the access token in the URL, composition rule at setup, email change without re-authentication, no
  transactional outbox, no TLS listener, JWT audience, key rotation, logging of authorization failures,
  `Debug` on public types, WCAG status messages, skip link and page titles).
- Every dependency is pinned to an exact version, CI images to a tag plus digest, and
  the Rust toolchain to 1.100.0 (`rust-toolchain.toml`); `.github/scripts/check-pins.sh`
  checks it.

### Accessibility and layout
- **A page before signing in leaves the keyboard focus in a field you already use** (#1698), as every other page does.
- **Each refusal is announced once** (#755). A refusal from the server is said once in the assertive live region, a second identical one is
  said again, and typing in another box says nothing. The dialog that asks for the password again has no alert region of its own, the
  two-factor off form marks the field the server names, and the dialog marks the first field that names the password or the code.
- **Announcements, a skip link and page titles** (#84, #85, #86; WCAG 2.2 SC 4.1.3 Status Messages, SC 2.4.1
  Bypass Blocks, SC 2.4.2 Page Titled). **One announcer** now serves every notification: two live regions
  that are in the page from the start, `role="status"` (polite) for success and information and
  `role="alert"` (assertive) for errors only, so a screen reader says a save, a copy or an error without the
  person moving the focus, and the first message is not lost. `AppState::notify` (a toast) and the new
  `AppState::announce` (a status message with no toast, used by the copy button) both go through it. A
  **"Skip to content" link** is the first thing the keyboard reaches on every page; it is drawn only while it
  has the focus and moves the focus to the main content. **Every page has a title**, `Page - Project -
  Headla`, also the pages before signing in, and it changes when you move between pages. Three new
  self-test steps check them: `titles`, `skip-link` and `live-region` (the self-test now has 47 steps).
- **One set of form components** (#103; WAI-ARIA Authoring Practices, WCAG 2.2). Select (searchable after
  eight options, clear, groups, icons and colour dots), MultiSelect, Autocomplete, DateInput, DateTimeInput,
  TimeInput, DateRangeInput (typed entry plus a calendar in the shared popover, min and max, week start by
  locale, Today, quick ranges, ISO 8601 in and out), Switch, Checkbox, CheckboxGroup, RadioGroup,
  SegmentedControl, NumberInput (steppers, min, max, step, the locale's decimal mark), Slider, RangeSlider,
  TagsInput, ColorInput, PasswordInput, PinInput (six boxes, paste a whole code, autofill), a Textarea that
  grows, CopyButton, Kbd and FileInput, one folder each in `admin/src/components`, with the size, border,
  focus ring and states of the text input in light and dark. Every built-in select and date input of the
  admin is replaced (footer page size, filters, roles, icon picker, item form) and the two-factor code
  fields are PinInputs; a test fails if one comes back. The gallery at `/admin/components` (superusers,
  linked from nowhere) shows them all in every state; the self-test opens every popover of it with axe-core
  in both themes, pastes a code, types a date, picks a range and filters with the keyboard only.
- **Contrast** (#101; WCAG 2.2 SC 1.4.3 and 1.4.11). The brand stays teal. Filled controls with white text
  and teal text on light surfaces use a darker accessible shade (`#0a7a6e`), the borders of controls are
  darker, the focus ring has its own colour, sign-out is neutral and red is only for what destroys. A test
  (`admin/src/contrast.rs`) reads the stylesheet and checks every text and control pair, light and dark.
- **axe-core** 4.14.1 (vendored unmodified with its licence, in `NOTICE`, injected only by the self-test) runs
  on every page of the admin, signed out and signed in, and on the menus and dialogs opened from them, in
  light and dark, with the WCAG 2.2 A and AA rules; a keyboard pass checks every Tab stop. New
  `docs/accessibility.md`.
- **One popover for every menu, the Columns panel and every tooltip** (#99). It is drawn in a fixed layer no
  card clips, placed against its button (below, above, or scrolling when there is no room), and follows the
  keyboard patterns of the WAI-ARIA Authoring Practices: Enter, Space and the arrow keys open it, focus moves
  in, the arrow keys, Home and End move between items, Escape closes it and returns the focus. The Columns
  panel is no longer cut off on a list of one row.
- **Lists that stay put** (#100). A list fills the window, its toolbar and footer keep one height and the
  footer is in the same place on every list; the checkbox column is sticky on the left (opaque, with a
  divider, also in the header) and pinned columns stack after it; a list shows grey skeleton rows in its own
  columns while it loads and keeps its rows while it reloads, instead of swapping the page for a spinner;
  the font has fallback metrics so the swap moves nothing. The self-test measures the Cumulative Layout Shift
  of every list (limit 0.1) and scrolls a wide list all the way right to click its checkboxes.
- **Readable badges and tooltips** (#104). One label map gives every status-like value (activity actions,
  statuses of content, users, tokens and jobs) a readable label, a colour and an icon; the raw code stays in
  the right panel and the API. A badge column is as wide as its longest label. A cell has a tooltip only when
  its text is cut off or the tooltip says more (WCAG 1.4.13: Escape closes it, the pointer can move onto it);
  time cells show the time in the browser's time zone and the tooltip has the full ISO 8601 time with the
  zone's name.

### Added
- **Indexes on fields, and on several fields together** (#222). A field has an Index switch (`schema.is_indexed` in the API) and a
  collection can have an index on two to eight fields (`POST /indexes/{collection}`, with `?preview=true`; `GET` and `DELETE` too).
  Each is a `CREATE INDEX` in the same transaction as the change, recorded in the new table `headla_indexes` (migration 0005), made
  `NULLS FIRST` so one index serves a sort in both directions, shown in the field list and in an Indexes card of the data model
  page, and listed in `/collections` and `/model/export`. Long text, JSON, fields with no column, unique fields and the primary key
  are refused; a rename and a dropped field take the indexes along; a new many-to-one starts with the switch on.
  `docs/data-model.md` says which filters, sorts and searches an index helps. The benchmark runs the list (a filter on `status`,
  a sort by `-views`, 100,000 items) before and after the index: 745 ms against 7 ms at the 95th percentile, and the budgets say so
  (`list_p95_ms` 12, `list_index_ratio` 0.1).
- **Benchmarks and budgets for speed, memory and size** (#126). `bench/run.sh` (`headla-check --bench`) starts a release server process on a throw-away schema
  with 100,000 posts and measures the latency of the API at the 50th, 95th and 99th percentile under a steady load (list with filter and sort, read one item,
  deep read with two relation levels, create, update, search), the throughput, the resident memory at rest and at the peak, the start-up, the
  size of the binary, the size of the admin download (gzip) and its first paint, and prints the table. The numbers are checked against
  `bench/budgets.json`: more than 10 % over a budget fails the run. `docs/performance.md` has the first numbers, how they were measured and the machine.
- **Light, dark, system and custom themes for each person** (#124). A theme button in the header and an Appearance card on the account
  page choose between "Use system setting" (the default, which follows the operating system live), Light, Dark and "My theme". The
  choice shows at once without a reload, is stored with the account (`GET` and `PATCH /users/me/preferences`, one row in
  `headla_user_preferences`) so it follows the person to every browser, and a script in the head sets it before the first paint, so there
  is no flash of the wrong theme. A person can make their own theme from the light or the dark one by changing eight colours, with a live
  preview, the contrast of every colour pair of the admin checked against WCAG 2.2 while they edit (a failing pair is marked with the
  ratio it has and the one it needs, and the theme cannot be saved; the server refuses it too), reset, and export and import as a small
  JSON file. Only a fixed list of names and `#rrggbb` values is stored, so nothing a person types reaches the CSS. The light theme now
  sets `color-scheme` too. The self-test step `themes` covers all of it, with axe-core on the account page in the light, dark and
  custom theme.
- **Safe renaming of collections and fields** (#2). A collection and a field now have a label (text for the admin) apart from the key (the
  table or the column). `POST /collections/{c}/rename` and `POST /fields/{c}/{f}/rename` change the key in one transaction: the table or
  column, relations, grants and the columns they list, row policies, the title field and the row-level security policies, with the cache
  cleared and the other instances told afterwards; a failure leaves everything as it was. `?preview=true` says what the change touches (the
  admin shows it before it renames), and `alias_days` keeps the old key working for up to a year, answering with `Deprecation` and `Sunset`.
  The data model page has a Label field and a Rename section for a collection and for a field; the self-test step `rename` renames both
  and checks the data, the column grant and the row policy, the old keys, their end and a refused name.
- **Repository hygiene: code owners, Dependabot, and the protections for the public repository** (#213). `.github/CODEOWNERS` makes the
  maintainer the owner of every path; `.github/dependabot.yml` updates `cargo` (the root and `admin/`) and `github-actions` weekly in one
  grouped pull request for each ecosystem, keeping exact pins (and the DCO check leaves Dependabot's commits to the maintainer who
  merges them); `SECURITY.md` names `security@headla.com`; the issue templates ask for the DCO sign-off and the AI disclosure like the
  pull request template. The rulesets for `main` and for `v*` tags are written as importable files (`.github/rulesets/`) and the rest of
  the launch list (secret scanning, push protection, private vulnerability reporting, CodeQL, workflow hardening) in
  `docs/launch-protections.md`; `crates/arch/tests/repository.rs` and `rulesets.rs` check all of it.
- **The admin has a view for each sign-in method** (#202). The sign-in page reads `GET /auth/methods` and draws the view of each
  method the server lists (`SignInView`, one folder in `admin/src/features/auth/methods/` for each method), so the next method needs
  no edit to the sign-in page. The password form is the one it was (now the entry of the `password` method, with the card that
  changes the password in the account page), a method the server lists with no view is left out of the page, and the sign-in
  page falls back to the password form when the list can not be read. The components gallery shows the view of every method,
  and the registry test fails for a method of the server without an admin folder or a gallery entry. The self-test step
  `sign-in-methods` checks the signed-out page against the server's list.
- **One-to-one relations, enforced by the database** (#125). A relation of kind `o2o` is a foreign key with a `UNIQUE`
  constraint (and `NOT NULL` when required) and the `ON DELETE` rule chosen in the editor (`SET NULL`, `CASCADE`, `RESTRICT`); the
  other collection can show the single linked item as a field with no column. Both sides read it deeply and write it nested
  (a key links, an object makes or changes the item, null unlinks) in one transaction; a second link is a 409 that names the field,
  never database text. `POST /relations/convert` turns a many-to-one into a one-to-one after checking the data: if a target is
  linked twice the answer lists those items and the constraint is not added. The item form has a *linked item* control (choose,
  create, open, unlink). The self-test step `one-to-one` does it in the browser. See `docs/data-model.md`.
- **One-to-many and many-to-many are fields of the item, read and written with it** (#217). A relation made with an `alias`
  (`POST /relations`, the "Show on this collection as" box of the dialog) gives the collection a field with no column
  (`type: alias`, kind `o2m` or `m2m`). `GET /items/posts?fields=title,tags.name` returns each post with its tags through the
  junction (a plain `tags` gives the keys; `*` leaves it out), read through the ordinary read with the caller's grants and
  row-level security. An item is saved with its tags in one request and one transaction: a list of keys and new items names
  the whole set, `{create, update, link, unlink}` changes it, every write needs the privilege it would need alone, and a
  refusal anywhere changes nothing. A filter, sort or aggregate on such a field is refused. The item form has a list picker
  (one-to-many) and a tag picker (many-to-many), the data table lists the titles, and `list-picker`, `tag-picker` and
  `related-items` join the controls and formats. The self-test step `relation-fields` does it in the browser.
- **The data model editor makes relations of every kind, previews the SQL, and reorders fields** (#4). A relation is made from a
  recipe of a registry (`core/src/model/recipes`): many-to-one (a field), one-to-many (the field on the many side pointing back) and
  many-to-many (a junction collection with a link to each side), each with a form and a diagram in the admin. `POST /relations` makes
  one in a single transaction and records it in the activity log; `?preview=true` on `POST /collections`, `POST /fields/{collection}`
  and `POST /relations` answers with the SQL instead of running it, and the dialogs show it before Save; `PUT /fields/{collection}`
  puts the fields in a new order (Move up and Move down in the list); and the delete confirmations list what is lost (items,
  fields, links). The self-test step `data-model` builds a blog schema (posts, tags, comments) through the admin and the API.
- **Relation kinds have an admin view** (#197). `admin/src/presentation/relations/<kind>/` holds, for each relation kind of the
  registry, the form that defines a relation of it (for many-to-one: the collection it points at) and its diagram
  (`owner.field -> target.id`, read aloud as a sentence), listed like the controls and formats. The components gallery draws both for
  every kind, and the relations card of a collection draws the diagram of each relation of it. `docs/reference/relations.md` is
  written from the registry, and a relation kind without a database module, an admin view, a gallery entry or a heading in that
  page fails `crates/arch/tests/registries.rs`.

### Changed
- **The last four browser listeners of the admin are in the platform layer** (#208). Key presses (the shell shortcuts and the Escape of
  the table tooltip), the focus of a dialog (kept inside, given back), the cut-off check of a table cell and the rich text area
  (its HTML, the editing commands, asking for an address) are functions of `admin/src/platform` (`keys.rs`, `focus.rs`,
  `measure.rs`, `editing.rs`) with plain Rust types; `shortcuts.rs`, `tip.rs`, `modal.rs` and the rich text editor call them, with
  the same listeners on the same targets removed at the same time. `layer_admin_browser.txt` is gone and `crates/arch/tests/layers.rs`
  holds the rule without a baseline. The `popover` self-test step also checks that a dialog takes the focus, keeps Tab inside and
  gives the focus back.
- **The admin reads every answer of the API as a typed shape of `headla-wire`** (#205). `users`, `access`, `activity`, `settings`,
  `model`, `items` and `auth` now have their shapes next to the jobs ones (`crates/wire/src/<domain>.rs`, the bodies of a change in
  `model_change.rs` and `auth_body.rs`), each tested against a recorded answer and, for the server, against the real answers
  (`crates/server/tests/wire_shapes.rs`). The API builds its answers from the shapes and reads its sign-in, account, token and setup
  bodies as them; `FieldInfo::from_json` is `FieldInfo::from_wire` (the type is a word of `FieldType`); `features/*/api.rs` and the
  pages no longer read JSON by key, and the signed-in person is a typed `Me`. A shape is read by `json_read!`, which lists its
  fields, and not by a derived `Deserialize`: the derive wrote about ten kilobytes of browser code for each struct and the admin is
  downloaded by every visitor. The answers, the OpenAPI document and the migrations are unchanged; the compressed admin WASM is
  1.9 % larger than before (limit 2 %).
- **The deep read is expanded by the item service, not the database crate** (#198). `author.name` and `*,author.*` are now picked
  and expanded in `headla-services` (`items/read/expand.rs`): the service asks the relation kind for the keys, reads each target
  collection through the repository's ordinary read of rows by key with the caller's grants, column grants and row-level
  security, and asks the kind to attach them. The repository only reads rows. The SQL of a deep read is unchanged (a recorded
  copy, `crates/db/tests/deep_read_sql.golden.txt`) and so are the answers.

### Added
- **The final brand: the pulsar logo, navy and cornflower themes, a loading animation** (#209). The admin, its sign-in, setup and
  recovery pages, their footers, the favicon (the colour-on-dark mark on dark tabs, the colour-on-light mark on light tabs) and the
  gallery use the new mark; the old teal look and the old sign-in artwork are gone, with no compatibility shim. The light theme is
  white and near-white with near-black ink and the accent #2f6fe0; the dark theme is space navy (#030409, #0e131f, #192234) with
  ink #e9edf3 and the accent #5a9bfc. Text and links reach 7:1 where a small shift in lightness allowed it, so two tones moved from
  the first brief (link and accent text: #2a63cc to #1c4ca8 in the light theme, #5a9bfc to #7aaeff in the dark one); nothing is
  below 4.5:1 and controls are 3:1 or more, read from the token files by a test that also fails for any teal. The sign-in page has
  a calm navy space panel (glow, a few stars, the logo, drawn by the stylesheet) instead of a picture; a picture set in Settings
  still replaces it. The loading indicator is the mark with its beams pulsing and its ring turning, the sign-in logo glows slowly,
  and all motion stops under `prefers-reduced-motion`. The built-in emails use the cornflower button and the new inks. The
  self-test has a `brand` step, and the keyboard step now checks the focus in both themes.
- **Every admin screen works on a phone and a tablet** (#195). At 390 px and 768 px no screen scrolls sideways except a table's own area,
  nothing is drawn outside the window and no text is cut off; on a phone every button, link and field is at least 44 px. The page
  head, cards and tab strips wrap, the sign-out button has an accessible name at every width, the menu button says whether the
  menu is open, Escape and a tap outside close the phone menu and the right panel, and the right panel no longer comes back open
  after a reload on a phone. The self-test has the steps `phone` (every screen at 390 px and 768 px, with axe-core at 390 px) and
  `phone-setup`, `headla-check --phone` prints their findings, and the screenshot comparison covers 1440, 768 and 390 px.
- **The restructure is closed: no temporary re-exports, six baselines fewer, a final ARCHITECTURE.md** (#165). The paths that
  were kept for one step are gone (`headla_mail::Keyring`, `headla_services::roles`, `headla_db::filters`, the module aliases of
  `headla_api`, the ports re-exported by `headla_jobs`, the server's export facade). The baselines for file size, file docs, crate
  edges, test file names, environment reads and colours in code are deleted because the rules now hold without them; two remain
  (`layer_admin_browser.txt`, `layer_components_up.txt`), each with a draft issue. The self-test runner reads its environment in
  one file and names the crates below the server through `headla::libs`. ARCHITECTURE.md now describes what is, with the map, the
  layer rules, the registries and a "How to add a ..." recipe for each; CONTRIBUTING and the builder prompt agree with it. Behaviour,
  the API, the migration and the admin are unchanged.
- **The self-test steps are grouped by domain, with one list of steps** (#163). Each step file registers its own steps, the
  report lists the same 54 steps, and a test fails for a step folder that is not a domain.
- **A wire crate with the typed shapes of the API, started with the jobs** (#162). The server and the admin share one description
  of a job and of the counts of the queue, tested against recorded answers; the answers are unchanged.
- **Events and permission resources are declared by the domains** (#161). Each domain lists its events and the system resources that
  grants apply to; `docs/reference/events.md` is written from the event catalogue, and the grant check and the privileges page read the
  resource list. The event names and the resources are unchanged.
- **Sign-in methods and second factors are registries with one engine, and the API has generic sign-in routes** (#160). `password`
  is the only method and `/auth/login` is its alias; the same rules (flood guard, one answer to a failure, second factor, session)
  apply to any method that is added. New: `GET /auth/methods`, `POST /auth/{method}/start`, `GET|POST /auth/{method}/callback`
  and `POST /auth/{method}/enrol`.
- **Email templates are a registry, with a template store, and the transports are one module each** (#159). Each built-in
  template is a folder with its variables and its texts, the files of `HEADLA_MAIL_TEMPLATES` still replace them, per language,
  and a recorded file proves every template renders as before.
- **The settings are grouped in sections, one module each** (#158). Project, Security and Email are registry entries that
  read, check and show their own settings; the API, the settings table and the permissions on its columns are unchanged.
- **Relation kinds are a registry, with many-to-one as the first entry** (#157). What a relation kind is, its SQL, how a deep read
  finds its keys and attaches its targets, and how a nested value is read now sit in one module per kind in `core` and in `db`,
  and a shared test runs the same scenario for every kind. Nothing behaves differently.
- **Field types are a registry with one module per type** (#156). What a type is called in the API, how a written value is
  checked, its PostgreSQL type, how it is searched and sorted now sit in one module for each type in `core` and in `db`, and a
  test keeps the enum's variants out of the rest of the code. The stored type names and the SQL are unchanged.
- **The API crate is grouped by domain** (#155). Each domain has its routes, handlers and bodies together under
  `crates/api/src/<domain>/`, and the HTTP plumbing is in `crates/api/src/http/`. The routes and the OpenAPI document are
  unchanged.
- **The db repositories are grouped by domain and the filter operators are a registry** (#154). Each operator is a
  module in `core` (its label) and in `db` (its SQL), the admin's filter row reads the list from core, and a recorded file
  proves the SQL of every operator is the same as before. The filter JSON is unchanged.
- **The services crate is grouped by domain, with wiring only in `lib.rs`** (#153). Sign-in's seven places are one folder
  (`services/src/auth/`), the other loose files moved into their domains, the fakes are in `testing/`, and each domain builds its
  own services. The public names are unchanged. Nothing behaves differently.
- **The core crate is grouped by domain** (#152). Its 24 loose modules moved into the domain folders of `ARCHITECTURE.md`
  (`schema` became `model`); `lib.rs` keeps the re-exports, so no other crate changed, and a test fails for a folder that is
  not on the domain list. Nothing behaves differently.
- **One outbound HTTPS client, and the log export moved out of the binary** (#151). `headla-net` holds the client, the
  plaintext allow-list and the HMAC signing; the breached-password check and the webhook export use it. The log export is in
  `services/src/activity/export/` over a repository trait, with one module per sink (`file`, `webhook`). Nothing behaves
  differently.
- **The database crate no longer depends on the job runner, secrets have their own crate, and the server reads its
  environment in one place** (#150). The outbox ports moved to `core`; `Keyring` and `SecretBox` moved from `headla-mail`
  to `headla-secrets` (the old names still work); every environment variable of the server is read under
  `crates/server/src/config/`. Nothing behaves differently.
- **A message catalogue for the admin, with the sign-in page converted** (#149). The text of the admin can be in a Fluent
  file (`admin/locales/en.ftl`, English is the source) and is written in code with `t!("key")`; a test fails for a key
  that is used and missing, or in the file and unused. The sign-in page reads its text from the file; it looks the same.
- **One module for dates, times and numbers, with a format environment** (#148). Reading a timestamp, the civil-date
  maths and RFC 3339 are in `core::time` and were copied in three places of the admin and two of the server; the browser's
  clock and zone are in `platform::time`, the dates and numbers written for the reader in `admin/src/i18n/`. Every format
  now receives a `FormatEnv` (language, time zone, now). Nothing looks different.
- **The admin stylesheet is split, with a token file per theme** (#147). `admin/styles/` has the light and the dark
  tokens, the base, the components and the features as small files; `order.txt` is their order and the build joins
  them into the one `headla.css`. The theme can be chosen with `[data-theme="dark"]` or `[data-theme="light"]` on the
  root; with nothing set the admin follows the system setting as before. Every colour is a token (the overlay, the
  filled-button text, the sign-in colours and the select's arrow were written in rules before), and a test fails for a
  colour outside the token files. Nothing looks different, in light and in dark.
- **Each feature of the admin owns its routes** (#146, closes #135). A feature's `routes.rs` implements the new
  `Screen` trait (the addresses it answers, the name of each page, its right panel, the page it draws), the app's
  `Route` has one variant for each feature, and the sidebar reads a `NAV` list, so a new page edits one folder.
  A unit test holds every address the admin has had to the same page and the same printed path, and the self-test
  step `routes` passes unchanged. Nothing looks or behaves differently.
- **The admin is organised in features** (#145). `admin/src/features/<domain>` (auth, users, access, model, items,
  settings, activity, jobs, gallery) holds each domain's pages, its calls of the API and its panels; the shell, the
  global state and the route table are in `app/`, and `api/` keeps only the client. Two architecture tests keep the
  layers: components import nothing above them (a baseline lists the ten that still read the app state), and a
  feature uses another only through its `mod.rs`. Nothing looks or behaves differently.
- **One icon system in the admin** (#144). The 30 hand-drawn icons of the buttons, menus and sidebar are the
  Lucide icons of the pinned set now (`icons::icon(name, size)`), so the same kind of icon looks the same on every
  page; only the icons look different (Lucide strokes are a little heavier). The logo keeps its drawing until the
  brand work. A test fails for a hand-drawn icon file, for an `svg` outside the icon components and for an icon name
  that is not in the pinned set.
- **The admin components are grouped by role** (#143). `admin/src/components/` has six folders instead of 42
  loose entries: `inputs`, `overlays`, `navigation`, `data`, `feedback` and `icons`. `components/mod.rs`
  re-exports every component, so no page changed, and a test (`crates/arch/tests/layers.rs`) fails when anything
  but `mod.rs` and the groups sits directly under `components/`. Nothing looks or behaves differently.
- **The admin calls the browser in one place** (#142). `admin/src/platform/` (dom, measure, focus, storage,
  clipboard, download, history, location, locale, time, media, url) is where `web_sys`, `js_sys` and
  `wasm_bindgen` are used; 24 of the 28 files that called the browser now ask the platform layer, and the four
  that listen for events or manage focus are on a baseline that can only shrink
  (`crates/arch/baselines/layer_admin_browser.txt`). The loose helpers have homes: `util/` (ids, timestamps as
  text), `theme/` (the contrast check), `app/title.rs`. Nothing looks or behaves differently.
- **Every control and format is complete, and documented from the registry** (#141, closes #136).
  `crates/arch/tests/registries.rs` fails, and names the part, when a control or format has no server module,
  no admin module, no gallery entry or no heading in its reference page. `docs/reference/controls.md` and
  `formats.md` are written from the registries (a test compares them and an ignored test rewrites them), the
  components gallery draws every control and format, and ARCHITECTURE.md has "How to add a control or a format".
- **The admin side of controls and formats is a registry** (#140). `admin/src/presentation/` has one module per
  control and per format (`controls/<id>`, `formats/<id>`), each with `pub static ENTRY` behind `ControlView` and
  `FormatView`, listed by the same build helper as the server's registries; the item form and the table cells ask
  the registry and no longer match the id. The options editor of the data model page is built from the
  `OptionSpec`s of the core, so the 257-line table of options that repeated them is replaced, and the sample of the
  live preview comes from each control. Nothing looks or behaves differently.
- **Controls and formats are registries** (#139). The control and the format of a field are entries of two
  registries (`crates/core/src/registry.rs`): one file per entry in `crates/core/src/presentation/controls/` and
  `formats/`, each with its typed options, their checks, its defaults, the check of a written value and its tests,
  and a description of its options (`OptionSpec`) that the data model editor and the docs can read. A new control
  or format is a new file: the list of entries is generated from the folder by the new build helper
  `headla-registry-build`. A field stores only the id (the JSON and the database values are the same as before, and
  an unknown id is refused with "There is no control ..."). The HTML sanitiser is passed to the controls as a
  parameter. The `Control` and `Format` enums are removed, and a test keeps them out. The rules of the server are
  listed apart from the descriptions, so the web admin does not grow (0.3 %).
- **The Lucide icon set is pinned** (#134; OWASP ASVS 5.0.0 V15.2). `admin/assets/lucide/VERSION`, `NOTICE` and
  `docs/lucide.md` record the release the icons come from (Lucide 1.80.0, found by comparing the file with the
  published releases), its source and commit, and the SHA-256 of `icons.json`; a test fails when the file changes
  without the record. `.github/scripts/lucide-pack.py` packs a release into the file (it reproduces the shipped
  file byte for byte), and `docs/lucide.md` says how to update it.
- **The target layout is written down** (#138). ARCHITECTURE.md has a "Target layout": the 17 domain folders
  every layer shares, the crate table, the admin layers, the registry pattern (a new kind adds files and edits
  none) and a "Migration status" table of the restructure steps. CONTRIBUTING "Where code goes" points to it,
  and `docs/builder-prompt.md` holds the short rules for whoever writes new code. A test
  (`crates/arch/tests/docs_agree.rs`) keeps the domain list, the crate table and the prompt in agreement. The
  unchanged gate gains the two checks #137 left out: `.github/scripts/gate.py` compares the checksum of every
  migration and the compressed size of the admin WASM (at most 2 % growth) between `main` and a branch.
- **Architecture tests** (#137). The new `crates/arch` checks the structure of the source on every run: a
  file has at most 300 lines and opens with `//!`, crates depend only on the crates the allowed table names,
  `api` names no SQL, `services` no HTTP, `core` no runtime, database or environment, the environment is read
  only in `server/src/config`, and test files are named `*_tests.rs`. What the code does not meet yet is listed in
  `crates/arch/baselines/`: a new offender fails the test, and so does an entry that no longer offends, so the
  lists can only shrink. `crates/api/tests/openapi_golden.rs` holds the generated OpenAPI document to a
  checked-in golden file, and `headla-check --compare <dir> <dir>` compares two folders of screenshots (times and
  ids are masked). CONTRIBUTING.md lists the checks as "the unchanged gate".
- **Field controls and formats** (#1; CommonMark 0.31.2, the OWASP XSS Prevention Cheat Sheet, WCAG 2.2 SC 1.4.1
  and SC 2.5.3, WAI-ARIA Authoring Practices). A field now has a **control** (how its value is edited) and a
  **format** (how it is shown in tables and relation pickers) next to its data type, with typed options that are
  checked when the field is saved and stored complete (`control`, `control_options`, `format`,
  `format_options` on `headla_fields`, in `meta` on the fields endpoint). Controls: text, long text, Markdown
  (with a live preview), rich text, dropdown (one or several, with a colour per choice), radio buttons,
  checkboxes, toggle, slider, number, colour, date, time, date and time, tags, relation picker, code and JSON.
  Formats: plain, badge (a colour per value, always with its words and an icon), yes/no, relative date,
  formatted date, number with unit, link (never to a scheme that can run script) and related item title. They
  come from the data type when nothing is set; a value is checked against its control when it is written. The
  data model editor has a Control and a Format picker, an editor for the options and a live preview.
  **Rich text is sanitised** with an allow list on the server when it is written and again in the admin before
  the editor shows it; Markdown is drawn from elements, never from an HTML string. The image and file controls
  and the image thumbnail format wait for the file storage (#3). The demo articles use a dropdown and a badge
  with colours, Markdown, tags and a relative date. `docs/controls-and-formats.md` lists every control and format
  with its options; seven self-test steps cover them (the self-test has 54 steps). Fixed on the way: adding a
  tag in the tags input panicked (it held a borrow of its text while it emptied it).
- **A new sign-in notice is written with the device row; a mail's window is visible** (#117, #118). The
  new-sign-in email goes to the outbox in the same transaction as the device row, so a process that stops in
  between cannot record a browser without telling the person (`DeviceRepository::seen` takes the notice).
  `mail.send` marks a message as being sent *before* the mail server is called (`headla_processed_messages.state`):
  a run that finds a young mark waits, one that finds an old mark (its worker stopped between the send and the
  record) knows the message may have been delivered and sends it again with the same `Message-ID`, with a
  warning in the log; `docs/email.md` states the window (SMTP has no transaction).
- **Security events in the server log** (#78; OWASP Logging Cheat Sheet, Logging Vocabulary Cheat Sheet, REST Security
  Cheat Sheet, ASVS 5.0.0 V16.3.2, V16.3.3, V16.3.4). A request that is refused is one structured `tracing` event at
  `warn` with the target `headla::security`: `authz_fail` (403), `authn_token_invalid` and `session_expired`
  (a bad or run-out token), `input_validation_fail` (with the **names** of the fields), `excess_rate_limit_exceeded`
  and `sequence_fail` (the first-run or two-factor set-up not done). Each carries the request reference, the
  client address, the actor (user id, `token:<id>` or `anonymous`), the method, the path, the status and the code,
  and never a token, a password or a submitted value. `sys_startup`, `sys_shutdown`, `sys_connect_fail` (PostgreSQL
  or Redis at start-up) and `sys_tls_handshake_fail` are logged too, and the retention job logs
  `activity_retention`. The default log filter is now `warn,headla::security=info`. The events are counted
  (`GET /server/security-events`, needs a select grant on `headla:settings`). A successful sign-in records which
  factors proved who it was (`password`, `password+totp`, `password+recovery_code`) in its activity entry
  (V16.3.1).
- **Log injection is closed** (#78; ASVS V16.4.1, CWE-117). Everything that came from a request is written through
  `headla_core::log::safe` (control characters become visible escapes, long values are cut); the email of a failed
  sign-in no longer passes as "looks like an address" when it holds a control character. `HEADLA_LOG_FORMAT=json`
  writes the server log as one JSON object a line with a UTC `timestamp` (V16.2.4).
- **`docs/security/`** (#79; ASVS V14.1.1, V14.1.2, V14.2.4, V16.1.1, V16.2.x, V6.1.3, V6.3.4, V6.4.4, V7.1.2, V8.1.1):
  the classes of data and how each table is protected and kept, the logging inventory, every authentication pathway
  (and the support procedure for a lost second factor), the session and access rules. Tests fail when a table, a
  security event, an activity action or an authentication route is missing from the pages, when a test they name does
  not exist, or when a log sink other than standard error is added. The nightly clean-up now also forgets used and
  expired links, sessions that timed out and the ids of sent messages.
- **The activity list is append-only** (#80; OWASP Logging Cheat Sheet, "Integrity"; ASVS V16.4.2). A trigger
  refuses `UPDATE`, `DELETE` and `TRUNCATE` on `headla_activity` for every role, the connection user included; the request
  roles have no right to try; entries leave only through `headla_forget_activity(cutoff)`, a function owned by the
  new `NOLOGIN` role `headla_retention`, which a new nightly job (`activity.retention`, 03:45 UTC) calls. The list is
  **kept 365 days**; `HEADLA_ACTIVITY_RETENTION_DAYS` changes it and `0` keeps it for ever. `migrations/0001_initial.sql` is
  edited in place (`db reset` is needed on an existing development database).
- **Tests for the ASVS items that were only true by design** (#87): paste and password managers (V6.2.7), no password
  ageing (V6.2.10), no hints or questions (V6.4.2), HTML set from a string in two places only (V1.2.1, V3.2.2), no other
  origin (V14.2.3), browser storage (V14.3.3), no GET changes data (V3.5.3), HTTP framing on a real socket (V4.2.x), the
  cookie size (V3.3.5), unknown files of the admin (V14.2.5) and no clobbered globals (V3.2.3). Each row of `docs/asvs.md`
  is now "met".
- **Every public type implements `Debug`** (#91; Rust API Guidelines C-DEBUG). The lint `missing_debug_implementations`
  is on for every crate (clippy with `-D warnings` fails without it). Types that hold a secret (users, sessions, tokens,
  request bodies with a password or code, sealed messages, keys, the configuration and the database settings) print
  `[redacted]` for it, with a test per type; types that hold services or connections print their name only.
- **HTTPS from Headla itself, and HSTS** (#72; RFC 8446, RFC 9325, RFC 6797, OWASP ASVS 5.0.0 V12.1.1, V12.1.2
  and V12.2.1). `HEADLA_TLS_CERT` and `HEADLA_TLS_KEY` (PEM files) make the server listen with rustls
  (ring, no OpenSSL): TLS 1.3 and 1.2 only, 1.3 preferred, forward-secret AEAD suites only, no 0-RTT, no plain
  port, a handshake that is slow or fails costs only that connection. `SIGHUP` reads the files again; a pair
  that does not work is logged and the running one stays. Every answer of the API and the admin carries
  `Strict-Transport-Security: max-age=31536000; includeSubDomains`, but only over a secure connection: this
  server's own TLS, or a peer listed in `HEADLA_TRUSTED_PROXIES` that says `X-Forwarded-Proto: https` or
  `Forwarded: proto=https` (never on a client's word, RFC 6797 section 7.1). When `HEADLA_PUBLIC_URL` is
  `http://` on another machine the start prints a warning and no invite, reset or email-change link is made
  (the new-user form asks for a password, as when email is not set up). `docs/connections.md` documents the
  proxy setup (Caddy and nginx). New dependencies, pinned: `tokio-rustls`, and `rcgen` for tests only.
- **Plain connections to another machine are refused** (#73; ASVS V12.3.1 and V12.3.2, RFC 8314 section 5.2).
  PostgreSQL with `sslmode` `disable`, `allow` or `prefer`, `redis://`, SMTP security `none` and an `http://`
  `HEADLA_PWNED_URL` stop the start (or the send, for mail, for good) with the value and the host named,
  unless `HEADLA_ALLOW_PLAINTEXT` names the service (`postgres`, `redis`, `smtp`, `pwned`, `links`) or the host,
  which is logged as a warning. A database on another machine without `sslmode` is `verify-full`; `localhost`,
  loopback addresses and unix sockets are exempt, so development needs no setting. **Breaking:** a
  deployment that reached a remote PostgreSQL or Redis without TLS has to name it or encrypt it.
- **Key rotation** (#76; NIST SP 800-57 Part 1 Rev. 5 section 5.3, OWASP Cryptographic Storage Cheat Sheet,
  ASVS V11.1.1). Every secret has a key id; sealed data is `v2:<key id>:…` (`v1:` data still opens) and an
  access token names its key in `kid`. `HEADLA_SECRET_PREVIOUS` (or `HEADLA_KEYRING_FILE`) lists the secrets
  that were replaced, so old data and tokens still work, and `headla secret rotate` re-seals the SMTP password,
  every two-factor secret and the messages waiting in the outbox and the queue under the current key in one
  transaction, or changes nothing when a value cannot be opened, and logs a `secret_rotated` entry (key ids and
  counts, never a secret) in the activity list. Changing `HEADLA_SECRET` without the previous one no longer
  locks everybody with two-factor sign-in out.
- **Messages and jobs are written with the change that causes them** (#69; transactional outbox pattern,
  microservices.io; RFC 5321 section 4.5.4.1). An invite, a resent invite, a password reset request, an email
  change request and the notices of a changed password or email are rows of a new table, `headla_outbox`,
  committed in the same database transaction as the change (the person, the link, the message and the log
  entry are one transaction), so a rolled-back change queues nothing and a committed one always does. A relay
  in every worker moves the rows to the queue at least once: it inserts the job and removes the row in one
  transaction, a row that is moved twice queues one job (its id is the job's idempotency key), and when the
  queue cannot be written the rows stay and the next pass tries again. An event can start jobs the same way
  (`Context::start_jobs_on`, `Relay`, `Rules`); the in-memory event bus stays for work that may be lost.
  `migrations/0001_initial.sql` is edited in place (new tables `headla_outbox` and `headla_processed_messages`).
- **`mail.send` is idempotent** (#70; idempotent consumer pattern, RFC 5322 section 3.6.4). Each message has a
  stable id that names its outbox row and job, is its `Message-ID` header (`<id@domain>`) and is recorded in
  `headla_processed_messages` as soon as the transport took the message; a job that runs a second time sends
  nothing and keeps its five tries. The log transport writes each message under a temporary name and renames it.
- **The self-test records the time of every step** (#107): each step in the report has `ms`, the report has
  `total_ms`, and its notes name the five slowest steps. `crates/check/repeat-self-test.sh [N]` runs the whole
  self-test N times and prints the pass count and the failing steps of each failed run.
- **Sessions.** A session has a stable id, device (read from the `User-Agent`), IP address, creation
  and last-active time. People list their sessions on the new **Your account** page
  (`/admin/account`) and administrators on the **Sessions** tab of a user page, with "Sign out" per
  session and "Sign out everywhere" (`GET /auth/sessions`, `DELETE /auth/sessions[/{id}]`,
  `GET /users/{id}/sessions`, `DELETE /users/{id}/sessions[/{session}]`).
- **Changing a password signs out every other session** of that person: `POST /auth/password/change`
  needs the current password, deletes the other refresh tokens and refuses their access tokens through a
  per-user **token version** checked on every request; this session stays signed in with a new access token.
  An administrator setting a password, a suspension (any change from active) and a password reset
  from a link end all of the person's sessions. Ending a session also ends its access tokens at once.
- **Two-factor sign-in with TOTP** (`totp-rs`, QR code as an SVG with `qrcode`): setup with QR code and key,
  confirmation with a code, ten recovery codes shown once (salted SHA-256 digests, each single use),
  a code works once, the secret is encrypted at rest. Sign-in answers `OTP_REQUIRED` / `INVALID_OTP`.
  Turning it off and making new recovery codes need the password and a code; administrators can reset it
  for a lost device (`DELETE /users/{id}/2fa`).
- **Roles can require two-factor sign-in** (`require_two_factor`, a switch on the role page): until it is set up
  only `GET /users/me` and the setup answer (`403 TWO_FACTOR_SETUP_REQUIRED`) and the admin shows only the account page.
- **Password policy**: at least 12 characters (the project can raise it), no common password (10,000 most common and
  the common ones of 12+ characters, also with digits or symbols added at the end) and no obvious pattern. The lists
  are bundled (`crates/core/data`, licences in `NOTICE`).
- New problem types `OTP_REQUIRED`, `INVALID_OTP` and `TWO_FACTOR_SETUP_REQUIRED` (`docs/problems.md`).
- Self-test steps `sessions` (sign out from the list, a password change signs the other session out while this
  one goes on, sign out everywhere) and `twofactor` (setup, code at sign-in, recovery code, a role that requires it).
- New dependencies, pinned: `totp-rs` 6.0.0 and `qrcode` 0.15.0.
- Email (`headla-mail`, on `lettre` with `rustls`, no OpenSSL). **Settings → Email** takes the SMTP
  server (host, port, security `none`, `STARTTLS` or `TLS`, user name, from address) and a write-only
  password stored encrypted (AES-256-GCM, key derived from the server secret); the columns are
  private by column permission. A **Send test email** button queues a test message. Every message
  is a `mail.send` job of the queue with five tries, never sent inside a request; the job's
  variables (they hold one-time links) are sealed. The development transport `HEADLA_MAIL=log`
  writes each message to the log and to `target/mail-outbox` (`.txt` and `.eml`). Templates
  (invite, reset, password changed, new sign-in, test) are files with plain text and simple HTML in
  `crates/mail/templates`, replaceable from a folder (`HEADLA_MAIL_TEMPLATES`) and per language
  (`reset.de.txt`). See `docs/email.md`.
- Invites: administrators add a user by email (`POST /users/invite`, "Send an invite by email" on
  the new-user page, "Send the invite again" in the user menu). The user has the status `invited`,
  cannot sign in, and chooses their own password from a one-time link (60 minutes).
- Forgotten passwords: "Forgot your password?" on the sign-in page, `POST /auth/password/forgot`
  (always `202`, "If an account exists for that email, we've sent a reset link.", same timing,
  counted by the rate limiter) and `POST /auth/password/set`. Links are 256-bit random, stored as
  SHA-256 digests, single use, 30 minutes; setting a password ends all sessions of the account. A
  changed password and a sign-in from a browser the account has not used before send a notice.
  New table `headla_one_time_tokens` and `headla_devices`, and the SMTP columns of
  `headla_settings` (the initial migration is edited in place: recreate a development database).
- Encrypted connections: `rustls` for PostgreSQL (`sslmode=disable|prefer|require|verify-ca|verify-full`
  in `DATABASE_URL`, `DATABASE_CA_FILE` for a private authority) including the job queue's pool and
  migrations, and `rediss://` for Redis. The operating system's certificate store is trusted (the
  bundled `webpki-roots` list is not used because of its licence). A test starts a throw-away
  PostgreSQL with a self-signed CA and connects with `verify-full`. See `docs/connections.md`.
- Self-test steps `invite` and `reset` (both flows through the real pages with the log transport).
- Background job queue (`headla-jobs`, on the `apalis` library with PostgreSQL): jobs are typed
  structs with a name and a version, stored as JSON. A failed run is retried with exponential
  backoff (5 s doubling to 5 minutes) up to the job's maximum; a job that keeps failing stays in
  the failed list instead of being dropped, and can be retried from there. Repeating jobs use cron
  syntax and run once per tick across any number of instances (idempotency key per tick). Workers
  run inside `headla` by default; `headla worker` runs workers only and `headla --no-workers`
  (`HEADLA_WORKERS=0`) the web server only. Stopping is graceful: running jobs finish, the rest
  returns to the queue. Headla's own nightly `jobs.cleanup` forgets finished jobs after 7 days.
  The queue tables are in `migrations/0001_initial.sql`; see `docs/jobs.md`.
- Internal events (`headla-events`): `ItemService` and `UserService` publish `item.created`,
  `item.updated`, `item.deleted` and `user.created`, `user.updated`, `user.deleted` after the
  commit (never for a refused write), without waiting for anyone; job handlers subscribe with
  `Rules` and queue jobs.
- A **Jobs** page (superusers by default, grants on the new system area `headla:jobs`) on the
  shared data table: queued, running, done, failed and cancelled jobs with a state and name
  filter, counts, a details panel (payload, error, runs) and Retry or Cancel (row buttons and the
  bulk bar). The settings health panel counts queued, running and failed jobs and the failure rate
  of the last 24 hours. API: `GET /jobs`, `/jobs/stats`, `/jobs/{id}`, `POST /jobs/{id}/retry` and
  `/cancel`; retry and cancel are in the activity list. New problem type `CONFLICT` (409).
- Self-test steps `queue` (a job that fails twice and then succeeds, a job that ends in the failed
  list, a repeating job that runs once per tick on two instances) and `jobs` (the Jobs page).
- First-run setup. A project with no superuser shows a setup page in the admin (project name,
  email, password with its rules ticked off while typing) and the API answers
  `403 SETUP_REQUIRED` to everything except `GET /setup`, `POST /setup` and `GET /server/ping`.
  `POST /setup` makes the first superuser in one locked transaction; afterwards it is
  `409 SETUP_CLOSED` for everyone. There are no default accounts or passwords any more: demo
  content and the demo logins need `headla --demo` or `HEADLA_DEMO=1`, and only go into a
  project that has no superuser. `headla db reset` leaves an empty project;
  `headla db reset --demo` adds the demo content.
- API tokens for apps and scripts (`/tokens`, and an **API tokens** page in the admin): a name,
  a role and an optional last day. The `hla_` secret is shown once and only its SHA-256 digest
  is stored (constant-time compare). Requests with a token run as that role, with its grants
  and row policies. The list shows status and last use, and a token can be revoked at once. A
  new system area `headla:tokens` controls who manages them. This replaces the per-user
  "static token".
- Sign-in rate limit: a flood guard per address (`governor`) plus failure counters per address
  and per email with exponential backoff (1, 2, 4, 8, at most 15 minutes), in Redis with a
  memory fallback. A refused attempt is `429 TOO_MANY_ATTEMPTS`, "Too many attempts. Try
  again in N minutes.", with `Retry-After`.
- Failed sign-ins are `login_failed` entries on the Activity page, with the real reason
  (`unknown_email`, `wrong_password`, `account_not_active`), the address and the request
  reference, and never a password. Requests made with a token are attributed to `token:<id>`.
- Problem types `INVALID_TOKEN`, `TOO_MANY_ATTEMPTS`, `SETUP_REQUIRED`, `SETUP_CLOSED` and
  `NOT_FOUND` in `docs/problems.md`; a server error carries a `reference`.
- `docs/auth-security.md`: how sign-in, setup and tokens work, the design for forgotten
  passwords and email (which waits for #28), and the OWASP ASVS checklist.
- Self-test steps `signin`, `tokens` and `setup`.
- Every API error is an RFC 9457 problem (`application/problem+json`) with `type`
  (`https://headla.com/problems/<kebab-code>`), `title`, `status`, `detail`, `instance`
  (the request path), a stable `code` and `errors` (a `field` and `message` per invalid field).
  One mapping in `crates/api`; nothing from inside the server is ever sent. The problem
  types are described in `docs/problems.md`. A value that is not unique is now a 409.
- One `headla_settings` table holds every project setting (name, default language, sign-in
  picture, shortest password) and `/settings` reads and changes them. The public settings can
  be read signed out; the others need a `select` grant on `headla:settings`, and a grant's
  columns narrow reading and changing. The shortest password applies to new passwords.
- Collections have a Lucide icon (searchable picker with categories, from the bundled
  ISC-licensed set) and a colour (palette or custom): stored on `headla_collections`
  (`icon`, `color`), set when creating or editing a collection, and shown in the sidebar,
  the page header and relation pickers. The licence ships at `/admin/lucide/LICENSE.txt`.
- Every page uses one shared header: title and description, a menu of secondary actions
  and the primary action as a "+" icon button with a tooltip and an accessible name
  ("Create item", "Create user", "Create role", "Create collection").
- A user is a full page at `/admin/users/{id}` (and `/admin/users/new`) with Profile,
  Roles, Sessions (placeholder) and Activity tabs, a back link and breadcrumbs; no dialog.
- Activity entries keep the request reference and, for item changes, the changed fields
  before and after (`before`, `after` on `GET /activity`; cut down to the columns the caller
  may read, and withheld where row policies limit what they see). `GET /activity` also
  filters by `action`, `user`, `collection`, `from` and `to`. Clicking an entry opens it in
  the right panel with who, when, action, address, request, item link and the changes.
- The permission grid uses three-state cells (not set, Allow, Deny, with icons, colours and
  accessible labels) and row presets (No access, Read only, Read and write, Full access)
  that keep column limits.
- App layout: a left sidebar that collapses to icons with tooltip labels (and slides in on
  phones), and a right context panel (selected row, or item details, history and
  translations). Both toggle from the page header or with `[` and `]`, and are remembered per
  user. A dark theme follows the system setting.
- One shared data table for every list (content items, users, activity, roles, role
  policies and members, data model): sticky header, resize, reorder, pin and hide columns, row
  height, row selection with bulk delete and CSV export, keyboard navigation, and settings
  remembered per user and list.
- `sort` on `GET /activity`, `GET /users` and `GET /roles` (unknown keys are a 400), and
  `collection` and `item` filters on `GET /activity`. Sorting is shared pure code in
  `headla-core`.
- The self-test sorts, resizes, pins and hides a column, and collapses and expands both
  panels.
- CI on GitHub Actions: formatting, clippy, build (with the WebAssembly admin),
  unit and integration tests against PostgreSQL and Redis, the browser
  self-test, `cargo deny`, `cargo audit`, coverage and a sign-off check.
- Engineering rules in `CONTRIBUTING.md`: how work flows, tests at every level,
  security and quality rules, and how to disclose AI-assisted contributions.
- `ARCHITECTURE.md`, `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1), issue and pull
  request templates, and `FUNDING.yml`.
- Integration tests against real PostgreSQL and Redis, property tests for the
  filter and query parsers, and benchmarks for filter-to-SQL and permission decisions.
- A layered workspace (controllers, services, repositories) with `headla-check`
  as a separate self-test binary, and `headla db reset` for development.
- The sign-in page with a picture beside the form, set in Settings > Appearance.

### Fixed
- **Stopping the workers, and starting a project beside running workers** (#173). The flaky `stopping_lets_a_running_job_finish_first` had one
  cause with two faces. The `apalis` tables are shared by every project of a database, and the migration ran `CREATE INDEX IF NOT EXISTS` and
  `DROP TRIGGER IF EXISTS` on them again for each new project; both lock the table first, and those locks met the transactions of the workers
  that were already running in a cycle, so PostgreSQL aborted one side ("deadlock detected"): the migration of the new project, or the update
  that marks a job `Done`. The block now does nothing when the objects exist (`migrations/0001_initial.sql`, which is edited in place until
  the first release: reset a development database). And a worker that stopped with a job it had fetched but not run left the row locked by a
  worker that was gone, for the minutes of the queue library's orphan window: `Workers::stop` now puts such jobs (and jobs whose handler was
  dropped at the end of the grace period) back to `Pending`. The tests of the jobs crate wait for conditions and say what the queue held when
  they fail; `migrate_beside_workers` and `handback` fail without the two fixes.
- **A panic in a job handler is a failed job, not a lost one** (#96; OWASP ASVS 5.0.0 V16.5.3 and V16.5.4). The
  runner catches it, logs it with the job's name and id, and returns a retryable failure with the panic's
  message: the job is retried by the usual policy, ends in the failed list with that message, and the worker
  takes the next job (the queue library alone neither retries nor fails it). The outbox relay, the schedule
  tickers and the event rules log a panic in a pass and go on, and a process-wide panic hook logs the message,
  place and thread of any other panic. `docs/asvs.md` V16.5.4 is "met".
- **The self-test and `a_scheduled_job_runs_once_per_tick_with_two_instances` wait for conditions, not for
  time** (#107). Every wait in `crates/check/src/steps` is a condition with a timeout (the email in the
  outbox, a job's state, "the page is still": fonts loaded, no animation, the same layout for five looks in a
  row, or "the browser drew some frames" for a check that something did not happen), and `git grep` finds
  no fixed sleep there. The mail steps (`invite`, `reset`) say where the message is when they fail (rows in
  the outbox, mail jobs by state and error). The schedule test waits until three ticks are queued, stops the
  tickers, lets a worker drain the queue and only then compares the ticks with the runs.
- The right panel on a detail page shows that record, never a list hint: a person's email,
  status, roles, creation and last sign-in; an item's id, dates and author; a collection's
  facts. A page with nothing to show (a new user, settings) has no panel and no button for it.
- Activity details show times in the reader's locale format (25 Nov 2026, 09:17:59) and list
  the bookkeeping fields (`date_created`, `date_updated`, `user_created`, `user_updated`) last,
  folded under "System fields".
- No build output is tracked any more: a stray `admin/target` is gone from the repository and
  `target/` is ignored everywhere.

### Changed
- **Breaking:** the shortest password is 15 characters (12 with two-factor sign-in), `password_min_length`
  ranges from 15, `DELETE /auth/sessions` and `DELETE /auth/sessions/{id}` need the password or a code in the
  body, `PATCH /users/me` refuses an email change, an invalid email address is a `FAILED_VALIDATION` `400`
  naming `email` (it was `INVALID_PAYLOAD`), and `headla_one_time_tokens` has a `payload` column and the
  purpose `email_change`, `headla_settings.check_breached_passwords` is new (the initial migration is edited in
  place: recreate a development database).
- **Breaking for API clients:** a request body must now be sent with `Content-Type: application/json` (it
  was read as JSON whatever the type); `PUT /items/articles` and other known paths with a missing method
  answer `405` instead of `404`; every API answer is `no-store`.
- **Breaking for API clients:** `POST /auth/2fa/disable` answers `200` with a new refresh token (it was
  `204`); `POST /auth/password/change` and the other two-factor endpoints return the new refresh token of
  the session; the access token is only read from the `Authorization` header. `headla_sessions` has
  `absolute_until` and `persistent`, `headla_settings` three session columns, and `headla_recovery_codes`
  has no `salt` column (the initial migration is edited in place: recreate a development database).
- The shortest password is 12 characters everywhere (it was 8; the setting is 12 to 128, default 12). The demo logins
  of `--demo` keep their short passwords.
- Your own password is no longer changed through `PATCH /users/me` or the Settings page: use
  **Your account** (it asks for the current password). The Settings page links to it.
- `headla_sessions` has an id, device, address and activity columns; `headla_users` has `token_version` and the
  two-factor columns; new table `headla_recovery_codes`; `headla_roles.require_two_factor` (the initial migration is
  edited in place: recreate a development database).
- Every wrong sign-in answers 401 "Incorrect email or password.": the same status and body
  for an unknown email, a wrong password and a suspended account, with the same work done
  (Argon2id against a dummy hash). A bad bearer or refresh token is `INVALID_TOKEN`
  (it used to share `INVALID_CREDENTIALS`).
- A missing item, or one a row policy hides, is `404 NOT_FOUND` on read, update and delete
  (it was `403`); a path id that is not a number is `404` too. A missing collection is still `403`.
- A server error shows "Internal server error. Reference: <request id>." and a `reference`
  member; the cause is logged under that reference.
- The development database is empty after `db reset` (use `--demo` for the demo content).
- The per-user static token and `POST /users/{id}/token` are gone: use an API token. The
  initial migration drops `headla_users.token` and adds `headla_api_tokens` (edited in place:
  recreate a development database).
- `headla_meta` is now `headla_settings` (the initial migration is edited in place:
  recreate a development database with `db reset`). `/server/appearance` is gone: read
  `/settings`. Error bodies changed from `{"errors": [{"message", "extensions"}]}` to
  problem details (read `detail`, `code` and `errors`).
- The demo's `site_settings` collection is documented as example content only.
- The initial migration gained `headla_collections.color` and the request reference and
  before/after columns of `headla_activity` (there is no release yet, so it is edited in
  place: recreate a development database with `HEADLA_DEV=1 cargo run -p headla -- db reset`).
- The right panel starts closed at every width and opens when a row is clicked (or
  from the page header); the choice is remembered per user.
- Table columns are sized by field type: ids, flags, numbers, badges and dates are narrow
  and fixed, titles, names and text share the free space, and a table that is too narrow
  scrolls sideways inside itself (pinned columns stay in view, the page never scrolls
  sideways). A dragged width still wins.
- Column headers show a faint arrow on hover and a solid arrow on the sorted column.
- Internal errors are logged; clients only see "Internal server error."
- Tokens use the standard library clock instead of an extra date-time crate.
- The rate limiter keeps its counters per scope (`login`, `reset`, `link`), so reset requests and
  link guesses do not use up sign-in tries. The new-user page invites by email when email is
  ready (it asks for a password only when it is not).

### OWASP ASVS 4.0.3 items checked
- V2.1.1, V2.1.2, V2.1.5, V2.1.6, V2.1.7 (password length, changing a password, common passwords).
- V2.6.1 to V2.6.3 (recovery codes: single use, salted and hashed, rate limited).
- V2.8.1 to V2.8.5 (TOTP: 30-second codes, secret encrypted, a code works once, a reused code is refused and logged,
  rate limited); V2.9 is not met (no hardware keys or WebAuthn).
- V3.2.1, V3.3.1 to V3.3.4, V3.7.1 (sessions: new at sign-in, ended on the server, a password change ends the
  others, people see and end their sessions, sensitive changes need the current password).

### OWASP ASVS 4.0.3: the first notes
- V2.1.1, V2.1.2: the first superuser needs at least 12 characters (more if the project asks),
  at most 128, a letter and a number, and not the email address. Other accounts keep the
  project's minimum (8 by default).
- V2.1.7 is not met yet: passwords are not checked against breached-password lists.
- V2.2.1, V11.1.4: a per-address flood guard and per-address and per-email failure counters
  with exponential backoff and no permanent lockout.
- V2.5.4: no default or shared accounts; the first superuser is made at setup.
- V2.10.4, V3.5.2, V6.3.1: API token secrets come from the operating system's random source,
  are stored only as SHA-256 digests, compared in constant time, and have an owner role, an
  optional expiry, a last-use time and revocation.
- V4.2.1: a hidden item is `404` like a missing one on read, update and delete.
- V7.1.1, V7.1.3, V7.2.1, V7.4.1: no password or token secret is logged; every failed sign-in,
  setup and token change is logged with address and request reference and is visible on the
  Activity page; a server error shows only a request reference.
- V2.5.1, V2.5.2, V2.5.3, V2.5.5, V2.5.6 (credential recovery): a random 256-bit one-time secret
  sent by email, only its digest stored, single use, 30 minutes (invites 60); no hints or
  questions; the old password is never shown; the owner is told of the change. V2.2.3: a notice
  of a sign-in from a new browser. See `docs/email.md` and `docs/auth-security.md`.
