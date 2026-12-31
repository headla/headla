# Search

The search box of a collection list (`GET /items/{collection}?search=…`) is type-aware, understands several words, uses
indexes, ranks what it finds and never looks further than the caller may. The global search (`GET /search?search=…`, Ctrl+K in the admin) asks
the same search of every collection at once.

## The terms

The input is cut into **terms**: words separated by white space; a phrase in double quotes is one term (`"headless content" cms` is two terms).
An unclosed quote takes the rest of the input. A term is cut at 100 characters and at most 8 terms are used; an input of more than 100 words is refused with `400`. An input with no term finds everything.
[limits.md](limits.md#for-one-request) has the other limits.

**Every term has to match some searchable field** (AND across the terms, OR across the fields). So `headless content` finds a title that has both
words, apart and in any order, and `"headless content"` only one that has the two together.

## What a term matches

A term is read for what it could be, and each kind of field is matched in the way that fits it. A term can be several things at once: `42` is a
number and also text.

| Field | A term matches when | Index |
|---|---|---|
| Short text (`string`) | the term is anywhere in the text, whatever the case (`ILIKE`; `%`, `_` and `\` in the term mean themselves) | trigram GIN index (`pg_trgm`) |
| Long text (`text`) | the same, or, when its "Search by words" switch is on (`meta.full_text`), the words of the term are words of the text, in their order, in the search language of the collection (full text: `to_tsvector(language, col) @@ websearch_to_tsquery(language, term)`) | trigram GIN index, and, with the switch on, a GIN index on `to_tsvector(language, col)` |
| UUID | the term is a UUID (RFC 9562, 8-4-4-4-12 hexadecimal digits, any case) and equals the value | the index of the column, if it has one (a unique or indexed field) |
| Whole number | the term is a whole number that fits 64 bits and equals the value | the index of the column |
| Decimal | the term is a plain decimal (no exponent) and equals the value exactly | the index of the column |
| Date and time | the term is a day and the value is on that day, in UTC. Days are read as `2026-11-29` (also `2026-11-29T10:30`), `2026/11/29` and `29.11.2026` | the index of the column, if it has one |
| Boolean | the term is `true` or `yes`, or `false` or `no`, and equals the value | – |
| JSON | the term is anywhere in the text of the value (only when the field is switched on) | none |
| A link to another collection | the term is in the **title** of the item it links to (the title field of that collection, else its first text field), when the caller may read that collection and that title | the trigram index of the related collection |

A choice (a status) is a text field, so `published` finds it as text. A day written with slashes and the year last (`11/29/2026` or `29/11/2026`:
which comes first is a matter of the person's country) is read in the date order of the search: the `locale` parameter of the request
(a language tag such as `en-US`; a value that is not one is refused), else the language the signed-in person chose, on every route that
reads `search` (the items query fills it in once for all of them). English in the United States,
the Philippines and Canada reads month first, most other languages day first, and a few that write the year first (Japanese, Chinese,
Korean, Swedish …) read no slashed day with the year last (`headla_core::time::date_order`). So `03/04/2026` is 4 March for `en-US` and 3 April for `en-GB`, and
`11/29/2026` is a day for `en-US` and text for `en-GB`: a day that does not exist in that order is not read the other way. A search with no
order (an API client that names no locale, or a person who chose no language) matches these forms as text. The admin sends the language the
person chose, else the browser's, and leaves the parameter out when the browser's tag is not one the server reads.

## Full text and ranking

A long text (`text`) whose **"Search by words"** switch is on (`meta.full_text`, off for a new field; set in the field editor of the data model page
or with `PATCH /fields/{collection}/{field}` and `{"meta": {"full_text": true}}`) is also matched by its words through a `tsvector` (PostgreSQL 16
documentation, chapter 12 "Full Text Search"), in the **search language** of its collection. The switch is refused (400, `full_text`) on any
other type and on a field that is not searched: one whose *Include in search* is off, or a hidden one. A field that has it on and is then taken out of
the search or hidden loses it, and its index, in the same change (a start does the same for a field stored that way before, names
each one in the server log, and checks nothing else of it; a hidden long text whose *Include in search* is on is still found, by its letters
only), and the field editor shows the switch disabled with the reason. With it off the text has no full-text index and is found by its letters only, so a collection pays for the index only where it is wanted;
the long texts of a project made before this switch keep it on. The term goes to `websearch_to_tsquery` in double quotes, so it is always its words
and never an operator ("-rust" is the word "rust", not "without rust"). The search language is a text search configuration of PostgreSQL, chosen in the collection settings of the data model page
("Search language") or with `PATCH /collections/{collection}` and `{"meta": {"search_language": "english"}}`, and shown in `meta.search_language`. The
default is `simple`: it lower-cases the words and keeps every one, in any language. A language such as `english` also reduces each word to its stem and
leaves out its stop words, so "running" finds "We run every morning" and "runs" finds both "run" and "running"; `simple` finds them only by their whole
words. The admin offers the 29 configurations of PostgreSQL 16; the server takes any plain name (small letters, digits and `_`) that the database has
(`pg_ts_config`) and refuses another with a 400 that names `search_language`. The full-text match is OR-ed with the letters (`ILIKE`), so nothing the
search found before is lost. Its GIN index (`headla_fts_<random>`) is made with every long text field whose switch is on (and when the switch is turned
on; it is dropped when the switch is turned off), in the language of its collection; a change of language drops the indexes of the collection's long
texts and makes them again in the new language, in the same transaction (writes to the table wait
for it; the same language again builds nothing). A project made before full-text search gets the index of each of its long text
fields at the first start of this version (once: the start makes only the indexes that are missing; on a big table that first start takes longer).

A list that is searched **without a `sort`** is ranked: the rows whose searchable text holds the terms most come first (`ts_rank` of each term in each
searchable text column the caller may read, summed), a word of a short text (a title, weight `A`) weighing more than one of a long text (weight `D`);
rows that rank the same keep the order of their keys. A `sort` that is asked for wins, and an input with no term is not ranked.

## The global search

`GET /search?search=…&limit=…` searches every collection the caller may read (a single-item collection is left out). Each collection is read with the
ordinary list read and the same `search`, so the grants, the column grants and the row policies of the caller apply exactly as in that collection's
list, and a collection the caller may not read is never asked. The answer is one group for each collection that has a hit, in the order of the
data model: `collection`, `matching` (how many of its items match in all) and `hits`, the best `limit` of them (5 when left out, 1 to 20; another
value is a 400). When the best hits of a collection hold more than 64 MB of text together, that collection gives fewer of them, at least one, and
`matching` still says how many there are. A hit has its `key`, its `title` (the collection's title field when the caller may read it, else the key; at most
200 characters, a longer one is cut and ends with `…`) and a `snippet`: the line around the first match of a term the title does not show,
first in the title field itself (behind the cut), then in the other searchable text fields (any field the search looks at whose type is text, a
hidden field whose search was switched on included). It has about 40 characters on each side widened to whole words (by at most 40 more
characters, then the word is cut, so a text without spaces gives a short line too), with `…` where text was left out. It is null when a title
that fits shows at least one of the terms, and when the shown part of a cut title holds every term. When the title shows no term, or the item
has none, the line can be around any of the terms. Only the key, the title and the searchable text fields the caller may read are read. An input with no term finds nothing (`[]`).

## Which fields are searched

Each field has a **searchable** switch (data model editor, *Include in search*, with the hint "Searching the Articles list also looks in this field."; `meta.searchable` in the API). It is **on** for what a person reads and **off by
default for a hidden field** (a token or an internal note should not be found) **and for JSON**. A field that is switched off is never matched, whoever
asks. `PATCH /fields/{collection}/{field}` with `{"meta": {"searchable": true}}` changes it. Hiding a field later (`{"meta": {"hidden": true}}`)
switches its search off as well, unless the same request switches it on; the fields Headla hides itself (the key of a file, the time stamps, the order of a junction's links) are off too. Every start switches the search off
again for a hidden field whose value Headla fills in, so a project made before this rule (its stamps stored with the search on) is repaired without a
migration; to search such a field, show it first. Any other hidden field keeps the switch as it was set.

## Permissions

The search runs in the caller's request transaction, so the row policies of PostgreSQL decide which rows can match, and it is made against the collection
**as the caller may read it**: a column the caller has no grant to read is not looked at, so a person cannot find out a value in a column they cannot see
by searching for it. A related title is searched only when the caller may read the related collection and its title column (and the row policies of that
collection apply too); when the caller may not read the title, the link is not searched at all (no other column takes its place).

## Indexes

A text or string field gets a `pg_trgm` GIN index when it is made (and the existing ones got theirs in the migration). The extension is created in the
schema `public`, because an extension in the schema of a project would go with it. Where it cannot be created (no right to, or it is not installed)
the migration says so in a notice and the search still works, with a scan of the table. The index is kept when a field is switched off (it costs
writes, and not much). A term of fewer than 3 characters cannot use a trigram index and scans.

PostgreSQL answers a search for a UUID with an index scan on the column and one for a word with a bitmap scan of the trigram index. On a small
table it may still read all rows, because that is cheaper.

No index answers "this field, or the title of the linked item", so Headla first asks whether any related title holds the word at all. When none
does, the link is left out of that search and the indexes can answer it (2 ms instead of 0.4 s on 100,000 items). A word that a related title does
hold is searched with a scan of the table.

That question is not asked when the caller has fewer than about 5,000 items in the collection (the estimate of `count=estimate`): each item then looks
up the item it links to by its key. This matters when a row policy with a condition limits the related collection: PostgreSQL may not use the
trigram index of its titles then, and the question reads that whole collection (0.6 s for 1,000,000 items; the look-ups of 50 items take
less than a millisecond, those of 4,999 items about 8 ms).

In a larger collection the same is done for a filter that leaves fewer than about 5,000 items, when PostgreSQL expects to find them for less than the
question costs. An index on the filtered field usually makes it so. When finding them costs more, for example because the filter has no index and the
question is cheap, the question is asked first, so that the index of the searched text can answer.

## The admin

The rows of a list mark the parts that matched (`<mark>`) in text cells that are shown as they are (the plain format); a badge, a number or a date keeps its
look. A mark has a yellow background (the `--mark` token, dark amber in the dark theme) and no padding, so the text of its line stays on the column's edge.
The search box has a clear button inside it at its end: one press empties the box and shows the whole list again, and the focus stays in the box.
On a phone a list whose rows open a page stacks each row: the name runs across the row on the first line and the other cells sit under it. The terms the admin marks are the ones the server searched for (`headla_core::items::search`).

The header has a **search button** that looks like a search box: "Search", with the keys Ctrl K (⌘K on a Mac) in one key cap at its end,
240 px wide and, on a window 1280 px wide or more, in the middle of the bar, so a longer name beside it never moves it. On a phone it is the search
icon alone, a 44 px button of the header's row (below 440 px the theme button gives it its place; the account page has the same choice of theme).
**Ctrl+K** (⌘K) opens the same dialog from any page, even while typing in a field. The dialog follows the WAI-ARIA combobox pattern inside a modal
dialog: the focus stays in its box, the hits are listed under it in groups (the collection's name and how many were found: "5 of 12"), each a link
row with the collection's icon, its title, the line where another field matched and an arrow, the words found marked. The first hit is chosen as
soon as the hits show; Arrow Down and Arrow Up choose another (going round at the ends, the list scrolls to it), Enter opens the chosen hit (and
nothing while the hits of a newer text are still coming), Escape or a click outside closes the dialog and the focus goes back where it was. A hit
opens its item, and a file opens the media library. "All results" opens `/admin/search?search=…`, the same search with up to 20 hits of each
collection, as wide as the page, with a clear button in its box; the page keeps its text in the address, so a reload or Back shows the same search.
"All results" chosen while that page is open gives the page the new text. Chosen on a page with unsaved changes, it first asks
"Discard your changes?": Discard opens the page with the text, Keep editing stays and forgets it. On a phone the dialog is a sheet from the top edge that ends under its
hits, with a close button in its box, and "All results" is a button as wide as the dialog.
