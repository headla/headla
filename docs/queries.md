# Asking for items

`GET /items/{collection}` and `GET /files` take the same query parameters: which fields to answer with, which items to find, in which order, how
many, and what to count or add up. This
page explains them with the demo collections `articles` and `authors`. The routes themselves are in the [API reference](reference/api.md).

The requests below are written so that they can be read. In a real request the value of a parameter is percent-encoded; `curl` does it
with `-G --data-urlencode`:

```sh
curl -G https://cms.example.com/items/articles \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'filter={"status":{"_eq":"published"}}' \
  --data-urlencode 'sort=-published_on'
```

An answer never holds more than the caller may read: an item a row policy hides is not found and not counted, and using a field the
caller may not read in a filter or a sort is refused.

## Fields

`fields` is a list of field names, separated by commas. Without it every field is answered. A dot reaches into a related item:

```text
GET /items/articles?fields=id,title
GET /items/articles?fields=*,author.name
```

`*` is every field of the item itself, and `author.*` every field of its author. A relation that is only named (`author`) is answered as the
key of the related item.

## Filters

`filter` is a JSON object: a field, an operator and a value. Several fields in one object all have to match; `_and` and `_or` take a
list of filters. A dot becomes a nested object, so a related item can be filtered by too:

```text
GET /items/articles?filter={"status":{"_eq":"published"}}
GET /items/articles?filter={"views":{"_gte":100},"featured":{"_eq":true}}
GET /items/articles?filter={"_or":[{"status":{"_eq":"draft"}},{"views":{"_lt":10}}]}
GET /items/articles?filter={"author":{"name":{"_starts_with":"M"}}}
```

A short filter can be written with brackets instead:

```text
GET /items/articles?filter[status][_eq]=published
```

A filter holds at most 200 conditions together, in all its groups and relations, in JSON and in brackets: each operator is one, however many
values its list has. More is refused with `400`. The whole address of a request has at most 32 KiB, written as it is sent (percent-encoded); a
longer one is refused with `414`. When a filter does not fit:

- write it as JSON, where the brackets would repeat a long path for each condition;
- ask for a list of values with one `_in`, not with one `_eq` for each value;
- filter by a field of the related items (`{"author":{"team":{"_eq":"north"}}}`), not by a long list of their keys;
- send a long list of keys in several requests, a few hundred keys in each.

Either form may be nested 127 levels deep, so a filter has at most 127 parts in brackets; a deeper one is refused with `400`. A filter
through relations ends sooner: it follows at most five of them.

| To find | Operators |
|---|---|
| a value | `_eq`, `_neq`, `_in`, `_not_in` |
| a range | `_gt`, `_gte`, `_lt`, `_lte`, `_between`, `_not_between` |
| part of a text | `_contains`, `_starts_with`, `_ends_with` |
| something or nothing | `_is_null`, `_not_null`, `_is_empty`, `_not_empty` |

[api-names.md](api-names.md) lists every operator, with those that ignore upper and lower case and those that say the opposite.
[reference/access-rules.md](reference/access-rules.md) says which value each operator takes, with an example.

A value can be a moment that is worked out for each request. This finds what was published in the last seven days:

```text
GET /items/articles?filter={"published_on":{"_gte":{"_fn":"now","offset":"-7d"}}}
```

`search` finds words in the text fields and can be used together with `filter`; [search.md](search.md) says what a word matches.

```text
GET /items/articles?search=content
```

## Sorting

`sort` is a list of fields, separated by commas. A `-` in front sorts the largest or newest first. The second field decides between items that
are equal in the first:

```text
GET /items/articles?sort=-published_on
GET /items/articles?sort=status,-views
GET /items/articles?sort=author.name
```

`sort` takes at most 20 fields; more is refused with `400`, and so are more than 200 names in `fields` and more than 100 words in `search`.

## Paging

[limits.md](limits.md#for-one-request) lists the numbers of this section beside the other limits.

An answer holds 100 items unless `limit` says otherwise, and never more than 10,000; a server can be given another number with
`HEADLA_MAX_LIMIT`. `limit=-1` asks for as many as an answer holds. A larger `limit` is answered with `400`, and so is `limit=-1` when there
are more items: a list is never cut without a word. Read a longer list page by page, or as a file with
[`GET /export/{collection}`](reference/api-items.md), which sends the items while it reads them.

The same number holds for the lists of linked items (`tags`, `tags.name`, `author.articles.title`). All the lists of the answer count
together, at every level, and an item counts each time it is shown: ten articles of one author with `author.articles.title` hold a hundred
linked items. A field that holds one item (`author.name`) does not count here. When there are more, the answer is a `400`: ask for fewer items at
once, or read the linked items from their own collection with a filter.

All the items of an answer together, those that a field shows alone included, are at most ten times that number: 100,000, unless the server
sets another number. Ten articles with `author.name` are twenty items. So a list of 10,000 articles with their author is answered, and so is
one with nine such fields; more is a `400` in the same words.

The items of a list take at most 64 MB of memory together, on every server. Only the fields that are asked for count: a list of 10,000
articles with their titles is answered, and one with a text of 100 KB in each is a `400`. Name the fields you need (`fields=id,title`), ask
for fewer items at once with `limit`, or use the export. One item alone is never refused for its own texts, however long they are. In a list
read with `after`, the fields it is sorted by count too.

The items shown in others take at most 64 MB more, those of every field and level together. What counts, for both, is the
memory and not the length of the answer: each value of a list takes 72 bytes and each field of an object 110 to 350 bytes, because an object
keeps room for more fields, and texts and names add their length. So a JSON field with a long list of small numbers takes many times its text.
An item counts here each time it is shown: a hundred articles that show the same author
with a text of 1 MB are 100 MB, and so a `400` in the same words. Name the fields you need (`author.name` and not `author.*`), or ask for
fewer items at once.

The entries of the activity (`GET /activity`) and the versions of an item or a file take at most 64 MB of memory together too, each with the
item before and after the change. More is a `400`: ask for fewer entries at once with `limit` and read on with `page` or `offset`. The whole
entry counts, also the values that the answer leaves out because you may not read them. One entry alone is never refused.

The answer of a write is never refused for any of these: it names the ids of the items and nothing else.

An export has no largest number of items. It reads them in batches, and a batch that shows more than those 100,000 items, or
takes more than 64 MB for its own items or for those shown in them, is read in smaller ones. Only one item that alone shows more cannot be exported with the field that links them: the export is a `400`, or its download breaks
off when the item is not among the first. Export the linked items from their own collection then.

`GET /users` and `GET /roles` answer everybody and every role unless `limit` asks for a page, and `GET /activity` pages by number; the same
largest number holds for all of them. These two have no usual page, so there `page` without a `limit` is a `400`. `GET /users/me/abilities`
says the largest number of the server as `max_limit`, so a client that needs a whole list knows how long its pages may be.

There are two ways to go on to the next page.

**By number**, with `page` (from 1) or `offset` (how many items to skip). It is simple, and gets slower the deeper the page is:

```text
GET /items/articles?limit=2&page=2
GET /items/articles?limit=2&offset=2
```

**By cursor**, with `after`. Every page is as fast as the first, so use it to read a long list from start to end. Ask with `after=start`; the answer has a `next`, which is the `after` of the
following page and `null` after the last one:

```text
GET /items/articles?limit=2&sort=title&after=start
```

`after` cannot be used together with `page`, `offset` or `aggregate`, or with a sort by a field of a related item.

`count` adds how many items there are. `all` counts every item the caller may read, `matching` those that the filter and the search find, and
`estimate` is a quick guess for very large collections:

```text
GET /items/articles?fields=id&filter={"status":{"_eq":"published"}}&limit=2&count=all,matching
```

```json
{"data": [{"id": 1}, {"id": 2}], "count": {"all": 6, "matching": 3}}
```

## Aggregates

`aggregate` answers one row of figures instead of the items. It is a JSON object of a function and the fields it works on, or the
same in brackets. The functions are `count`, `countDistinct`, `sum`, `avg`, `min` and `max`; `count` also takes `*`, for the items themselves. A filter
and a search are applied first. One request asks for at most 20 figures:

```text
GET /items/articles?aggregate={"count":"*","sum":["views"]}
GET /items/articles?aggregate[max]=views&filter[status][_eq]=published
```

```json
{"data": [{"count": 6, "sum": {"views": 5149}}]}
```

## One value or a list

A parameter with one value is given once. A second one is refused, whatever its value is: two `limit`, two `search`, two `filter`, or
`filter[status][_eq]` twice. This holds for every route and every parameter, also for one the route does not know.

A list may be split over several parameters, and its values are added together: `sort`, `fields`, `count` and `aggregate`, and `rights`
of one item. These two ask for the same:

```text
GET /items/articles?fields=id,title&sort=status,-views
GET /items/articles?fields=id&fields=title&sort=status&sort=-views
```

`filter` as JSON and filters in brackets can be used together; an item then has to match both. Two filters in brackets of which one is the
beginning of the other (`filter[status]` and `filter[status][_eq]`) are refused: one would replace the other.

The same holds inside the JSON of `filter` and `aggregate`: a key stands once in each object, and a second one is refused by its name.
`{"views":{"_gte":1,"_gte":9}}` is an error. The same key in two objects is not: `{"_and":[{"views":{"_gte":1}},{"views":{"_lte":9}}]}`.
The old and the new key of a renamed field ([data-model.md](data-model.md#renaming-a-key)) are one key: a filter that has both in one object is refused.

## Mistakes

A parameter that cannot be read (an unknown operator, a `limit` that is not a number or is too large, `after` together with `page`, a second
`limit`, a key twice in one object of a filter) is answered with `400` and the code `INVALID_QUERY_PARAMETER`; the `detail` of the problem says
what is wrong. [problems.md](problems.md) lists every code.
