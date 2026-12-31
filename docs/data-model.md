# The data model: collections, fields and relations

A **collection** is a table, a **field** is one of its columns, and a **relation** says that items of one collection point at
items of another. The data model editor (Data model in the admin, `/collections`, `/fields` and `/relations` in the API) makes
all three, shows the SQL before it runs (`?preview=true`) and records every change in the activity log. The recipes and kinds
below are generated into [reference/relations.md](reference/relations.md).

## Relations

| Relation | Stored as | What the item holds |
|---|---|---|
| Many-to-one | a column with a foreign key | the id of one item of the other collection |
| One-to-many | a many-to-one on the many side | a field with no column that lists the items that point back |
| Many-to-many | a junction collection with a many-to-one to each side | a field with no column that lists the linked items |
| One-to-one | a column with a foreign key **and a `UNIQUE` constraint** | the id of one item; the other side shows that one item |

A field with no column (`has_column` is false for its type) is read from the other collection and written by the nested write.
It is left out of `CREATE TABLE`, `ADD COLUMN`, filters, sorts and aggregates, and `fields=*` does not read it: name it
(`fields=tags` gives the keys, `fields=tags.name` the items).

### Which items a write may link

A write links only to an item the caller may read. This holds for a key in a link column (many-to-one, one-to-one, the two
sides of a junction) as for the links of a list, whether the write is plain, has nested items, publishes a draft, restores a version or
is a scheduled change. A key of an item that is hidden from the caller and one that does not exist get the same `400 UNKNOWN_REFERENCE`,
which names the field, and nothing is saved (`INVALID_BODY` for the links of a list).

* **A link that stays as it is saves**, also when the caller may not read the linked item, so a form can send back what it loaded.
* **A key that a preset fills in** is not the caller's choice, so it is not checked against what the caller may read.
* A draft may hold any key; the check comes when it is published, with the rights of the person who publishes.
* **A saved link in a field the caller may not read** (a version that is put back, a draft, a scheduled change) is refused without the name of
  the field and without the key, because the caller did not send them.
* A field that points at the users has a rule of its own, below: people are linked by their id.

### A field that points at the users

A `uuid` field made with `"schema": {"foreign_key_table": "users"}` holds the id of a person who can sign in. The
admin draws it with the user picker and shows the person's name (the `user` control and the `user-name` format, unless the field
chooses others). The ids of the users are text, so no foreign key can keep the link; a trigger on the collection's table refuses an id
that is no person instead (`UNKNOWN_REFERENCE`, 400), and deleting a person empties every field that held them. The link is set when
the field is made; it is not a relation of the list above, so `fields=user_id.email` does not read the person.

Any other field that is not a relation cannot point at a collection. A new field that names another collection is refused with
`400 INVALID_BODY`. Any other property only a relation has (`on_delete`, `junction_collection`, …), and on a change of
a field any of them, is refused with `422 PROPERTY_NOT_APPLICABLE` (see [problems.md](problems.md)). Nothing is made or
changed. A new relation made through `POST /fields` refuses the same way every such property it would not keep: a delete rule
other than its default, and any junction or related field; `/relations` makes those. The users link takes
`foreign_key_table: "users"` only, and a change of a field never re-points it or a relation.

### One-to-one

A user and their profile, an order and its invoice, a product and its specification sheet. The collection that holds the key has
a field of kind `o2o`; the other collection can have a field of kind `o2o-inverse` that shows the single linked item (an object,
not a list).

* **Made** in the editor (type "Relation (one-to-one)") or with `POST /relations`:
  `{"kind": "o2o", "collection": "profiles", "related": "members", "field": "member", "alias": "profile", "required": false,
  "on_delete": "SET NULL"}`. `field` is the key on `collection`; `alias` is the optional field on `related` that shows the item.
* **Enforced by the database**: the key column is `UNIQUE` (PostgreSQL, "Constraints"), so two writers cannot link the same item.
  It is `NOT NULL` when the relation is required. `on_delete` is `SET NULL` (the default), `CASCADE` (the item that holds the
  link is deleted too) or `RESTRICT` (the target cannot be deleted while it is linked; the answer is a 409). A required relation
  cannot be `SET NULL`, and cannot be added to a collection that already has items.
* **Read from either side**, deeply: `fields=member.name` on the profile, `fields=profile.bio` on the member. A target the caller
  may not read (grants, column grants, row-level security) is null, like for any other relation.
* **Written from either side**, one request and one transaction. A value is the key of an item (links it), an object with an `id`
  (changes that item and links it), an object without one (makes the item and links it), or `null` (unlinks).
  `{"name": "Cy", "profile": {"bio": "new"}}` makes a member and a profile together; `{"bio": "new", "member": {"name": "Dee"}}`
  makes the member first, then the profile. Every write needs the privilege it would need alone.
  A key has to be of the kind the related collection holds (its ID type); any other is a 400 that names the field.
* **A second link is a 409** problem (RFC 9457) that names the field, never database text: `DUPLICATE_VALUE` when the key side
  takes a target that is already held ("Value for field "member" in collection "profiles" has to be unique"), `STATE_CONFLICT`
  when the other side asks for an item that another item holds. Nothing is moved from one item to another unasked.
* **Turning a many-to-one into a one-to-one** (`POST /relations/convert`, or "Make one-to-one" in the dialog of the field)
  first checks the data. If a target is linked by more than one item the answer is a 409 that lists them ("order 1 is held by
  items 1, 2") and the constraint is not added. `?preview=true` shows the SQL.
* **In the item form** the field is a *linked item* control: it shows the one item, with Choose (a searchable list), Create (a
  dialog for a new item that is saved together with this one; not for a file, which [only an upload
  makes](files.md#only-an-upload-makes-a-file)), Open and Unlink.

## Decimals

A field of type `float` (the admin calls it Decimal; `decimal` is another name for the same type) holds an exact decimal number. The
column is a PostgreSQL `numeric`, and a decimal sent as text is never read as a binary float: 19.99 stays 19.99, `1234.50` stays
`1234.50`, and 0.1 + 0.2 as a sum of values is 0.3.

- **Writing:** send a number (`19.99`) or text (`"1234.50"`). Text keeps the places you wrote. A value is a plain decimal: an optional
  sign, digits and a point with digits (no exponent, no grouping marks), at most 30 digits in all. Anything else is refused with a
  validation problem that names the field. Only a JSON number may have an exponent, because many programs print a very small or very large
  number that way: `2e-6` is kept as `0.000002`, and the text `"2e-6"` is refused.
- **Numbers of more than 15 digits:** send them as text. A JSON number with a point or an exponent is read as the nearest 64-bit binary
  number and kept with the digits that number prints. Up to 15 digits these are always the digits you sent. So they are for a number that
  your program held in 64 bits itself and printed in its shortest form, which can take 17 digits (`123456789012345.25`). Any other number of
  16 digits or more can lie between two binary ones and is then kept as another number: `98765432109876.543` is kept as
  `98765432109876.55`, and the text `"98765432109876.543"` keeps every digit.
- **Reading:** an item answers a decimal as **text**, `"price": "19.99"`, so the answer holds every digit. Read it with a decimal type, not
  a float. The versions of an item and the activity log answer it as the same text, and a version that is put back keeps every digit.
  A formula calculates with binary floats. Filters (`filter[price][_gt]=19.99`), sorting and search compare the exact values. An aggregate (`aggregate[sum]=price`) answers
  a JSON number.
- **Limits** of the Number control (`min`, `max`) and its `step` are decimals too, compared exactly.
- **The admin** keeps the number as the text that was typed (the form sends it as text), adds the step to it exactly (19.99 with a step of 1
  goes to 20.99 and back to 19.99, keeping the places), and shows it as it was typed with the digits grouped for the reader's language,
  right-aligned in tables (whole numbers are grouped too). A format option `decimals` shows a fixed number of places.
- **Older projects:** a decimal field made before decimals were exact has a `double precision` column. The next start of Headla makes it
  `numeric` (each value becomes the shortest decimal that reads back the same), keeps its row policies and indexes, and writes an activity
  entry for each field. While a table is rewritten, nobody can read or write that collection, nor a collection whose row policies read its
  decimal fields, nor one whose row policies lead to two or more of these collections; another running instance keeps serving all others.
  The first start takes longer on a large table. Digits the old column had already rounded do not come back. When PostgreSQL refuses the
  change (a view you made reads the column), the start goes on, the log names the collection, the fields go on working as before, and the
  next start tries again: drop the view, start, and make it again.

## Whole numbers

An `integer` field holds whole numbers from -9223372036854775808 to 9223372036854775807. Send one as a JSON number (`42`) or as text
(`"42"`). A number with a point or an exponent is taken when it is whole (`42.0`, `1e3`) and smaller than 9007199254740992 (2^53), plus or
minus: such a number is read as the nearest binary float, which can be another number from there on. Anything else is refused with a validation
problem that names the field.

## Labels and keys

A collection and a field have two names. The **key** is the name of the table or the column, and the one the API uses
(`/items/articles`, `fields=title`). The **label** is only text the admin shows (navigation, titles, table headers, form labels). It
is set in `meta.label` (`PATCH /collections/{c}` and `PATCH /fields/{c}/{f}`, at most 100 characters, empty clears it) and falls back
to the key written as words. Changing a label changes nothing else.

## Folders and order in the sidebar

A collection has a **folder** and a **place** in the sidebar of the admin, set in `meta.group` and `meta.sort` (`PATCH /collections/{c}`
and the model page). The folder is a name of at most 60 characters without control characters (empty clears it): collections with
the same name are shown together under one heading in Content, and a collection without one is shown on its own. The place is a
whole number from 0 to 10000; a lower one comes first and equal ones follow the order of their labels. Neither changes anything in
the API: `/items` and the keys stay as they are. A new collection takes the next place after the last one.

`files` is the exception: it belongs to Headla and has a section of its own in the sidebar, Files, after Content. A folder or a place set
for it is stored but does not move it there, so its model page does not offer the two settings.

## System collections

Some collections belong to Headla and not to the project: the files, the users, the roles, the settings and so on. `GET /collections` and
`GET /collections/{collection}` say so with `system`: `true` for a system collection (`files`), `false` for one the project made. A
system collection is read and changed through its own route only (`/files`, `/users`, `/roles`, …); every request below `/items`, or to `/export`, that
names one is answered 404 `UNKNOWN_ROUTE`, and the detail names the route. Links are not touched: an item that points at a file reads,
filters by and writes the link as before (`fields=cover.*`, `filter[cover][type][_eq]=image/png`), but no link makes a new file
([files.md](files.md#only-an-upload-makes-a-file)).

A project may have made a collection before its name was reserved (a collection `settings` or `jobs`). It belongs to the project, so its `system`
is `false`, but `/items` refuses it: the name leads to Headla's own route. Rename it (`POST /collections/{collection}/rename`); its items stay as
they are. The admin says so on its content page and on its page of the data model.

`files` stays as Headla made it: a rename or a delete of the collection, or of a field every file has (`title`, `filename`, `storage` and
the others of `headla_core::files::OWN_FIELDS`), is refused with a 400, because `/files` and `/assets` read them by name. Of
these fields the label, the help text, the control, the place and the width can be changed. Every other option (`unique`, choices, a
formula, a rule, …) is refused with a 400 that names it, because it could stop uploads, and so is a control that does not take every value
an upload writes (a slider for `size`) and `is_single` for the collection. An option that was changed before goes back to what Headla
made. A project may add fields of its own, which are read and written through `/files`
too ([files.md](files.md#fields-of-the-project)), and rename and delete those.

The one list of them, with their routes, is `crates/core/src/model/system.rs`. No collection of a project can take a name of that list,
or a name that starts with `headla_` or `_sqlx`.

## Layout of the item form

Each field says how the item form lays it out, in `meta` (`PATCH /fields/{c}/{f}`, or when the field is made). **`width`** is `full` (the
whole row) or `half` (two half-width fields stand side by side); `null` leaves it to the control (long text, rich text, Markdown and code take
the whole row, every other control half). **`section`** is a heading of at most 80 characters without control
characters: the field starts a section at that heading, and the section runs to the next field that has one; the fields before the first
heading stand under none. **`collapsible`** lets a person fold that section; it needs a heading, so asking for it without one is a 400, and
taking the heading away takes the fold with it. A folded section opens by itself when a field in it has an error. The form follows the
order of the fields (drag them on the model page), and on a phone every field is a full row. In the details
rail every field is a row of its own; headings work there too. None of this changes the items or the API of `/items`.

## Renaming a key

`POST /collections/{collection}/rename` and `POST /fields/{collection}/{field}/rename` take
`{"to": "new_key", "alias_days": 30}` and need the `headla:schema` update privilege. The new key follows the rules of any key
(at most 63 lowercase letters, digits and underscores, starting with a letter; not taken by a collection, a field or an old key that
still works; not reserved). The
primary key cannot be renamed, and neither can the [`link_order`](#id-types) of a junction (400).

**Reserved** for a collection are the names of the API's own routes and of the things the activity log is about: `users`, `roles`,
`permissions`, `activity`, `fields`, `collections`, `relations`, `server`, `indexes`, `access_policies`, `row_policies`, `grants`,
`settings`, `project`, `sessions`, `api_tokens`, `webhooks` and `jobs`, and every name that starts with `headla_` or `_sqlx`. A new
collection, an import and a rename refuse them (409).

* **One transaction.** `ALTER TABLE … RENAME TO` (or `RENAME COLUMN`), the names of the indexes,
  the collection and its fields, the relations (the collection, the junction and the fields of a one-to-many, a many-to-many and a
  one-to-one that read the key), the grants with the columns they list and the presets they hold, the field keys inside the conditions of the row policies
  (also inside `_and`, `_or`, functions such as `year(field)` and through relations), the title field, the drafts and
  the scheduled changes that have not run (a change that is over keeps the key it was set with; the fields that the reason of a failed one speaks of are renamed), and the old keys that still
  work. The row-level security policies of every table are then made again from the new model. A failure at any step (a name
  clash, for one) drops the transaction and nothing has changed.
* **A key from before the limit.** An older Headla took a key of 64 characters, and PostgreSQL kept 63 of them as the name of the table or
  the column. The log names such keys at each start until they are renamed. The new key may be those 63 characters.
* **After the commit** the cache is cleared, the permission engine is rebuilt and the other instances are told (the same path as a
  change to a grant), so every instance answers to the new key.
* **Show first.** `?preview=true` changes nothing and answers with `impact`: the relations, the roles with a grant, the grants that
  list the field as a column, the row policies and what clients have to change. The admin shows this before its Rename button.
* **An old key that keeps working.** With `alias_days` above 0 (at most 365) the old key is read as the new one until the period
  ends: the collection in the path of `/items`, `/collections` and `/fields`, and the field keys of a request to `/items`, each read in
  the collection it belongs to: the path of `fields` and `sort` (`author.name`, at any depth, also as `fields[]` and `sort[]`),
  `filter` (JSON and bracket form, nested under a relation too), `aggregate` (both forms, the collection's own fields only: an aggregate
  through a relation is refused) and the keys of a write in each of its forms: an item, a list of items, the `data` of a batch
  (`{"keys", "data"}`), the `changes` of a schedule, and nested writes, also as an object of changes (`{"create", "update"}`).
  The old and the new key of one field (or two of its old keys) in one object of a write or a filter are one key given twice: the request is
  refused (400) with the answer of a field that does not exist, and nothing is saved. In two items of a list each key works.
  `deep` is not supported. The answer uses the new key
  and carries `Deprecation: @<unix time>` (the moment of the rename, RFC 9745, as the deprecated routes send it) and
  `Sunset` (the end, as an HTTP date); a refused request (status 400 and up) carries neither, so a caller without permission learns
  nothing about the old key. Permissions are those of the new key. **An old key works only for a caller who may use what it names**: a
  field they may read (or, in the body of a write, may fill in when the item is made, or change when it is changed; the first
  `PATCH` of a single-item collection makes the item and every later one changes it) and a collection they hold any right on. On `/collections` and `/fields` it is what the model shows them (a collection or field they may read, create or update,
  or everything with `select` on `headla:schema`); a request that changes the model also works with the right that change needs
  (`update` for a change or a rename, `delete` for a deletion). For anyone else the request keeps the key as it was sent, so it gets the status,
  the headers and the words of a key that never existed, and neither the new key nor the notice; the server log says
  `authz_fail` with the reason, also when another part of the same request may use the old key. While an old key works nothing else can take it, and renaming
  back to it ends its alias. A key that names a field of another collection is read through that collection's aliases only; a key
  that no alias holds is left as it is.
* **The activity log is append-only**, so entries made before keep the old key. A collection made before its name was reserved can be
  renamed too, but its older entries still read as entries of Headla itself: they have no link to the item, and those of `api_tokens`,
  `jobs` and `webhooks` link to Headla's own page of that name. Only entries made after the rename link to their items. The rename is
  an entry of its own: the action `rename`
  of `collections` or `fields` with the old and the new key in `before` and `after`; the activity list shows it as "Renamed", with the old and the new key in its Item cell ("rn_posts → rn_articles"; for a field "rn_posts: status → state"; keys only, and the arrow stays on one line with both keys).

## ID types

Each collection has an **ID type**, chosen when it is made (`POST /collections` with `meta.id_type`, the "ID type" choice of the New
collection form) and shown in `GET /collections` (`meta.id_type`), in `/model/export` (a collection of the export posted to `POST /collections` keeps it, and so does each collection of a whole export read back
with `POST /model/import`; a collection of an export with no ID type, made before ID types, is a `number` collection) and in the right
panel of the collection on the data model page (on a phone also on the second line of the ID field):

<!-- id-types:begin (generated from the ID type registry; run the bless test of crates/arch/tests/registries.rs) -->
| ID type | Name in the admin | Key | What it shows of an item |
|---|---|---|---|
| `number` | Generated number | `1, 2, 3` from a counter (`bigserial`) | how many items there are |
| `uuid4` | Random code | a random UUID (version 4), the default | nothing: the safe choice for public pages and addresses |
| `uuid7` | Time-ordered code | a UUID (version 7) whose first 48 bits are the time in milliseconds | when the item was made; new rows go at the end of the primary key index, which stays compact |
| `text` | Text you type | a key the person types (1 to 64 letters, digits, `-` or `_`, starting with a letter; unique; never changes) | what the person writes in it |
<!-- id-types:end -->

A collection made without `meta.id_type` gets the default, `uuid4`, through the API as in the admin. Every collection made before ID types
keeps numbers. An unknown type is a 400 that lists the known ones. The API never changes shape: a key is a JSON string for a UUID and a
JSON number for a number, in answers, filters and paths. Headla makes the UUID keys itself (one key generator, `Key::random` and
`Key::time_ordered` in `headla-core`), because PostgreSQL 16 and 17 have no `uuidv7()`.

### Who gives a key

A new item may come with its own `id`, a key of the kind of its collection. What is allowed depends on the ID type:

* **UUID** (`uuid4`, `uuid7`) and **text** keys: everyone who may add items may give one. An app that works offline makes its own UUIDs.
* **Number** keys: only an administrator, because a given number moves the counter of the collection for everybody. Anybody else who sends
  one gets `400 VALIDATION_FAILED`, with the reason `ADMINISTRATOR_ONLY` on the field `id`, and nothing is written. This holds for a single
  item, for each item of a list, for an item that a relation field makes (`{"comments": {"create": [{"id": 7, "text": "Hi"}]}}`) and for a row of a junction
  collection. Leave `id` out, and the answer has the number.

An administrator gives a number from 1 to 9,007,199,253,740,991. JSON clients hold whole numbers exactly up to 2^53 - 1; the limit is a million
below it, so the items after it have such keys too. The counter then goes on from the given key when that is ahead of it: after an item with the key 500 the next one
gets 501. It never moves down, so the key of a deleted item is not given out again. A number can be left out: an item that is refused after
its number was taken leaves a gap.

An `id` that names an item that is there (in a path, in a link, in `{"update": [{"id": 7, …}]}`) is no given key, and everyone who may change the item sends
it. An `id` in the body of `PATCH /items/{collection}/{id}` changes nothing: the key of an item stays.

`PATCH /collections/:c` with `meta.id_type` changes a UUID collection between `uuid4` and `uuid7`: only items made after that get keys of
the new type, and keys that exist, also those held in other tables, are never rewritten. A change between a number and a UUID is refused
(400), because the key column would have to change type. The settings of a UUID collection on the data model page offer the same
switch ("ID type"); a number collection has no such choice.

A collection of a **single item** (`meta.is_single`) can't have the ID type `text`: nobody is asked for a key when its one item is saved for
the first time. `POST /collections`, `PATCH /collections/:c` and `POST /model/import` refuse the two together with a 400 that names
`is_single` (its message names the collection, so the one to put right is found in a large export; the import makes nothing), and the New
collection form turns one off while the other is chosen. A collection that was given both before this rule keeps them; `PATCH` it with `meta.is_single: false` and its items can be made with their keys.

A relation makes no key of its own: the key column of a many-to-one or one-to-one has the type of the related collection's key (a UUID
column for a UUID collection), and the foreign key requires it; a filter on such a link takes the related item's key. `GET /fields`
names that kind on each link as `schema.related_key` (`number`, `uuid` or `text`), also when the caller cannot read the related
collection, so a client checks a key the way the server will (the admin's form, filter and default do). The junction
collection of a many-to-many is called `<collection>_<related>` unless the request names it, with the fields `<collection>_id` and
`<related>_id`; a key that would be longer than 63 characters, or that is the junction of two other collections, is cut and ends in a
hash of the two keys. It is a collection of its own with a random UUID key by default, like any other collection (`junction_id_type`
chooses another when the relation is made), and a `UNIQUE` index on its two key columns, so one pair is linked once (`GET /collections`
shows it with `"unique": true`). It also gets a hidden, read-only `link_order` field: Headla writes a time-ordered UUID into each new link,
so the targets of a many-to-many read back in the order they were linked whatever the junction's keys are; a value that a request sends for
it is ignored. A collection is a junction while a `UNIQUE` index covers exactly two of its links, so that index cannot be dropped while the
junction has its `link_order` (400): delete the field first. In any other collection a UUID field
called `link_order` is a field like the others, with the value a request gives it, and orders nothing. A link collection without the
`link_order` of a junction reads back in key order when its keys keep the order of making (a number or a time-ordered UUID), else in the order of the
targets' own keys, the same on every read.

ID types are a registry: one module in `crates/core/src/model/id_types/` (the kind of key and how a new one is made) and one in
`admin/src/features/model/id_types/` (its name and its line of help). Each ID
type names a kind of key, also a registry: one module in `crates/core/src/model/key_kinds/` (how a key is read and described) and one in
`crates/db/src/query/key_kinds/` (the SQL types of the key and link columns, how a key is bound).

System rows that nobody sees in a public address and that grow fastest (sessions, the outbox, API tokens, webhook deliveries, jobs) are
named by a time-ordered UUID (`headla_core::items::system_id`; a job's id is that UUID written as a ULID, the form the queue reads); users
and roles by a random one. Every activity entry gets a time-ordered UUID too, in its `key` column; its counter `id` stays the offset the
log export resumes from, because that must follow the order of commits, and the number `/activity` answers. The security events keep
their counter `id` for the same reason; see [Tables that keep a counter](#tables-that-keep-a-counter). A secret (a token, a reset link, the
refresh token of a session) is never a UUID: it keeps a full-entropy random value. What each costs is in
[performance.md](performance.md#id-types).

### Tables that keep a counter

A few system tables keep a whole number from a counter (`id bigserial`) as their key. This is on
purpose: the activity log and the security events are **ordered streams**, not public keys. Their number is the order in which
rows were committed, and the log export resumes from it ("everything up to here"). A time-ordered UUID cannot take that place: two
rows of the same millisecond sort only by their random part, so the order inside one transaction would be lost, and the export
would need another offset scheme. Moving any of these columns to `uuid` changes the type of a column and the shape of the API,
which only a major version may do (a migration marked `-- headla:breaking <major>`, with the export offsets).

| Table | Why it keeps a counter |
|---|---|
| `headla_activity` | The order of the activity log and the offset of the log export (`headla_export_offsets.last_id`); `GET /activity` and the activity of an item answer with it. Each entry also has a time-ordered UUID in `key`. |
| `headla_security_events` | The order of the security log and the offset of its export; `headla_forget_security_events(exported_to)` removes the rows up to that number. |
| `headla_revisions` | The saved versions of an item. The API names a revision by its version within the item (1, 2, 3), so the key is internal and stays a counter. |
| `headla_schedules` | Planned changes of an item: few per item, and `DELETE /items/{collection}/{id}/schedules/{schedule}` names one by its number. |
| `headla_relations` | Settings of the data model: a handful of rows, made by an administrator. |
| `headla_aliases` | Old names of renamed collections and fields: a handful of rows, each working until its `expires_at`. |
| `headla_grants` | Settings of a role: a handful of rows per role. |
| `headla_row_policies` | Settings of a role; `PATCH` and `DELETE /policies/{id}` name a rule by its number. |
| `headla_identities` | Sign-in providers linked to a person: one or two per person; `POST /auth/identities/{id}/unlink` names one by its number. |
| `headla_recovery_codes` | Ten per person; the number only marks which code was used and is never shown. |

A new system table gets a time-ordered UUID (`headla_core::items::system_id`). A new table with a counter needs its row here
first.

## What a deletion takes with it

`DELETE /fields/{collection}/{field}` and `DELETE /collections/{collection}` need the `headla:schema` delete privilege. Everything below goes
in the same transaction, so a deletion that fails has changed nothing. What is made later under the same name starts without the old access.

* **A deleted field** takes its column with the values, every index that covers it, and the fields of other collections that read its link
  (a one-to-many, a many-to-many or the other side of a one-to-one). It is no longer the title field.
  The versions, drafts and scheduled changes saved before keep its value. The reason of a failed scheduled change that speaks of the field is
  replaced by a general one, and so is every reason of a change that runs while a field of its collection is deleted, so nobody who may
  read a later field of the same name is told it.
* **In the grants**, each of these fields leaves the column lists and the presets. A list that becomes empty stays an empty list: the
  grant then gives no field but the `id`, and never every field.
* **A deleted collection** takes its table with the items, its fields, indexes and row policies, every grant on it, of roles and access
  policies alike, the versions, drafts and scheduled changes of its items, and the fields of other collections that read from it, which
  leave the grants as above. A many-to-one that pointed at it stays as a field that is no link any more.

## Indexes

A list with a filter and a sort on a large collection reads and sorts the whole table unless an **index** lets PostgreSQL walk straight
to the rows. A collection has an index on `id` only; an index on another field is asked for, and costs a little on every write and some
disk, so it is made where lists need it. The benchmark ([performance.md](performance.md)) lists 100,000 items with a filter on `status`
and a sort by `-views`: 745 ms at the 95th percentile without an index, 7 ms with one on `status` and `views`.

* **One field.** `schema.is_indexed` of a field (`true` when it is made, in `POST /fields/{collection}`, and `true` or `false` in
  `PATCH /fields/{collection}/{field}`; the admin has an Index switch in the dialog of the field and an "indexed" badge in the field
  list). The index is made with `CREATE INDEX` in the same transaction that adds or changes the field, and `?preview=true` shows it.
* **Several fields.** `POST /indexes/{collection}` with `{"fields": ["status", "views"]}` makes one index over two to eight fields, in
  that order (`?preview=true` for the SQL; `GET /indexes/{collection}` lists them, `DELETE /indexes/{collection}/{name}` drops one;
  they are also in `GET /collections` as `indexes` and in `/model/export`). The Indexes card of a collection in the admin does the
  same. They need the `headla:schema` privileges (select, insert, delete) that changing a field needs, and each change is an entry of
  the activity log.
* **What is refused.** An index on a field with no column (one-to-many, many-to-many), on long text (`text`: a value can be too large
  for an index) and on JSON (it is only compared whole), on the primary key (indexed already) and on a unique field (its constraint is
  an index, and a one-to-one is unique). An index on one field is the `index` option, not `POST /indexes`; the same fields in the
  same order twice are a 409. A field that becomes unique gives up its own index. The unique index of a junction is
  [not dropped](#id-types) while its `link_order` is there (400).
* **Kept with the model.** The indexes are rows of `headla_indexes`. A renamed field is renamed in the indexes that cover it (and a
  renamed collection takes them along), and the index gets the name its new keys give, so read the name again before a `DELETE`; a
  deleted field takes every index that covers it with it.

### Which lists an index helps

Headla sorts ascending with the empty values first and descending with them last, and an index is made the same way (`NULLS FIRST`),
so one index serves a sort in both directions.

| Request | An index helps when |
|---|---|
| `filter` with `_eq`, `_in`, `_gt`, `_gte`, `_lt`, `_lte`, `_between` on a field | the index starts with that field |
| `filter` on one field and `sort` by another (the list above) | one index on the two fields, the filtered one first (`["status", "views"]`) |
| `sort` by a number, a date or a yes/no field, with `limit` | an index starts with that field, or a field the filter fixes with `_eq` comes first |
| `sort` by a short text or a uuid field | no: they sort as lower-case text, which the index does not hold |
| `_starts_with`, `_contains`, `_ends_with` and the `any_case` operators | no: a B-tree index cannot find a part of a word |
| `search` | no: a text field has [an index of its own](search.md#indexes) for it |
| a relation: the items of one author, `filter[author][_eq]=…` | an index on the key field (`author`) |

An index on the key of a many-to-one helps those lists, and the item form of the other side, which reads the items that point back.
The editor therefore starts a new many-to-one with the Index switch on. PostgreSQL's `EXPLAIN` on the same
`WHERE` and `ORDER BY` says whether it uses an index.

See also [controls-and-formats.md](controls-and-formats.md) and [reference/relations.md](reference/relations.md).

## Model import

`POST /model/import` reads the body of `GET /model/export` back into a project; the head of the data model page has an
**Export** and an **Import** button beside **New collection** (on a phone they are icons with the same names). Only what the project lacks
is made: a new collection with its fields, a field a collection lacks, an index on several fields. Each collection keeps its ID type, its
icon, colour, description, folder, place, names and title field; a place another collection of the project already has goes after the
others instead. A collection that exists with another ID type is reported in `kept` and left as it is, and so is an index the project has
on the same fields when one of the two is unique and the other is not. Every name and value is checked as `POST /collections`, `POST /fields` and
`POST /indexes` check them, except that the "Search by words" switch of a field that is not searched, which an older export may hold, is read as
off, and the whole import is one transaction: when any part fails, nothing is made. The plan is pure code in
`core/src/model/import.rs`: first the new collections with their plain fields, then the relations with a column (so a collection may
point at itself or at one that points back), then the fields that read the links (one-to-many, many-to-many), the indexes, and last the
order of the fields as the export had it. `?preview=true` shows the SQL. Roles, access policies and grants are not imported.
