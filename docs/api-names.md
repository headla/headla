# The names of the API

Headla's query language and routes use Headla's own words: readable, whole words, one meaning each. There is
no alias for another spelling: a name that is not on this page is an error (`400 INVALID_QUERY_PARAMETER` for a filter or a count).
The routes of the items stay `/items/{collection}`.

## Filter operators

A filter is JSON (`filter={"status": {"_eq": "published"}}`) or in brackets (`filter[status][_eq]=published`). `_and` and `_or` take a
list of filters. Each operator is one module in `crates/core/src/items/filter/operators/` (its id, its label and whether it takes a value)
and one in `crates/db/src/query/operators/` (its SQL), so a new operator is two new files and edits nothing.

| Operator | Meaning | Not | Any case |
|---|---|---|---|
| `_eq` | equals | `_neq` | `_eq_any_case`, `_neq_any_case` |
| `_gt`, `_gte`, `_lt`, `_lte` | greater, greater or equal, less, less or equal | | |
| `_in` | is one of a list | `_not_in` | |
| `_between` | between two bounds (both included) | `_not_between` | |
| `_is_null` | has no value (`true`) or has one (`false`) | `_not_null` | |
| `_is_empty` | is null or an empty text, list or object | `_not_empty` | |
| `_contains` | the text contains | `_not_contains` | `_contains_any_case`, `_not_contains_any_case` |
| `_starts_with` | the text starts with | `_not_starts_with` | `_starts_with_any_case` |
| `_ends_with` | the text ends with | `_not_ends_with` | `_ends_with_any_case` |

"Any case" ignores upper and lower case. `_is_null`, `_not_null`, `_is_empty` and `_not_empty` take `true` or `false` (the texts
"true", "false", "1" and "0" and a whole number count as well, 0 as false); any other value, a variable included, is refused.

## Counts

`GET /items/{collection}?count=all,matching` adds the counts to the answer:

```json
{"data": [ … ], "count": {"all": 6, "matching": 2}}
```

`all` is how many items of the collection the caller may read, `matching` how many of them the filter and the search find (the page
holds `limit` of them). `estimate` is about as many as `matching`, read from the database's statistics instead of counting
the rows: it costs the same on two million rows as on ten, and it is planned as the caller, so the caller's row policies are part of it. The planner guesses the share of rows a row
policy lets through more roughly than a filter's (a role that reads 292 of 2,009 rows got an estimate of 49), so under a policy the estimate
says the order of size, not a close number.
`count=*` asks for `all` and `matching` (not the estimate) and a request with no `count` has no `count` in the answer. Any other value is
a 400. `GET /jobs` always reports `{"count": {"matching": n}}`. Each count is one module in `crates/core/src/items/counts/` (what it
means) and one in `crates/db/src/repositories/items/counts/` (its SQL).

## Pages by cursor

`page` and `offset` make PostgreSQL read and drop every row before the page, so a page deep in a large list is slow. `after` pages by
cursor: `after=start` asks for the first page, and the answer says where the next one starts:

```json
{"data": [ … ], "next": "5b34392c3132385d"}
```

`after=<next>` then asks for the page after it, as fast as the first; `next` is `null` after the last page. A cursor holds the values
the last row sorts by; a client treats it as opaque. When those values are too long for a cursor (a long text) it holds only
the row's `id`, and the next page starts after the place that row has when the page is asked for; when the row has been deleted by then, or the
caller may no longer read it, the answer is a 400 and the list begins again with `start`. An export has no such limit: it always goes on to its last row.

`after` does not mix with `page`, `offset` or `aggregate` (a 400), and pages a list
sorted by the collection's own fields (a sort by a related item's field, `author.name`, pages with `page`). A search without a sort is not
ranked when it pages by cursor: it is in the order of the key.

## Export

`GET /export/{collection}?format=csv` answers every item the filter and the search find, as the caller may read them, in a file
(`Content-Disposition: attachment`). It reads `fields`, `filter`, `search`, `locale` and `sort` like a list (a column the caller may not read is
left out; a search without `locale` is read in the language the caller chose, as on the list) and leaves `limit`, `page`, `offset`,
`after` and `count` alone, even with a value a list would refuse. It sits beside `/items` and not under it, so `/items/{collection}/export`
still reads the item whose key is `export`. A system collection is refused there with a 404 that names its route, as below `/items`; the files
have an export of their own, `GET /files/export`, which reads the same parameters. A field of several related items (`tags.name`) is one
cell of their values joined by ", ",
and a singleton is exported as its one item. A related item's fields are named one by one (`author.name`): a wildcard into
a related item (`author.*`, `*.*`) is refused with 400, since it names no column. The rows are read a thousand at a time by cursor (fewer when they
show very many or very large linked items, see [paging](queries.md#paging)) and each batch is sent before the next is read, so a large export starts at once and its
memory stays flat. Three batches are read at once in the whole server; an export that waits 10 seconds for its first one gets a `503` with
`Retry-After` ([performance.md](performance.md#the-time-limit-of-a-query)). Each format is one module in
`crates/services/src/items/export/formats/`; `csv` writes a header line of the field names and neutralises a cell a spreadsheet would
run as a formula, with the same rule as the admin's table.

## The root and the server

`GET /` answers a program with `name`, `project` and `links` (`info`: `/server/info`, `openapi`: `/server/openapi`); a browser is sent to
the admin. `GET /server/openapi` is the OpenAPI document (`application/openapi+json`), which lists every route. `GET /server/info`
answers `project` and `demo` to everybody, and `version`, `storage` and `cache` to a signed-in caller who may read the project settings.

Every operation of the document has an `operationId` of its own, which client generators make their method names from. It is made of the
path and the method (`crates/api/src/http/openapi/operation_id.rs`), never of the name of a handler: the words of the path, a parameter as
`by_<name>`, then the action (`list` or `read`, `create`, `set`, `update`, `delete`), such as `roles_list` and `roles_by_id_update`. A `GET`
is a `list` when `data` in its answer is a list (`activity_list`), and a `read` when it is one thing (`settings_read`). A `POST` to a path
that ends in its own action adds none: `auth_login`, `users_by_id_invite`. An ID that was in a release stays
([upgrades.md](upgrades.md#the-policy)).

## The model

`GET /model/export` returns every collection and field (`{"version": 1, "collections": […], "fields": […]}`) and needs the `headla:schema`
privilege. It also holds the `indexes`, and the `roles`, `access_policies` and `grants` the caller may see, all three as they are at one
moment; when one of them cannot be read, the export is an error. `POST /model/import` reads that body back: it makes the
collections, fields, indexes and relations the project does not have yet, in one transaction, and needs `headla:schema` insert.
`?preview=true` answers the SQL it would run instead. The answer names the collections it made or changed (`collections`) and those it
left (`kept`, each with a `reason`): a collection that exists with another ID type is left as it is. Roles, access policies and grants of
the export are not read.

## Messages

| Message | When |
|---|---|
| `Your role can't do this.` | the caller's role has no grant for the request (`403 PERMISSION_DENIED`) |
| `There is no collection called "{x}".` | a collection is named that does not exist |
