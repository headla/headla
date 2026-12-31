# API: Files

Generated from the OpenAPI document (`crates/api/tests/openapi.golden.json`) and the examples in `crates/arch/api-examples/files.json`: do not edit by hand.
Run `cargo test -p headla-arch --test api_reference -- --ignored bless` after changing either.

Uploading, describing, downloading and resizing files. More is in [files.md](../files.md); the query parameters of the list are in [queries.md](../queries.md). The token, the errors and every other part are in [api.md](api.md).

## Routes

### `GET /assets/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |
| `width` | query | whole number | no | At least 0. |
| `height` | query | whole number | no | At least 0. |
| `fit` | query | text | no | cover, contain or inside. |
| `crop` | query | text | no | left,top,width,height. |
| `format` | query | text | no | png, jpeg, webp or auto (WebP for a PNG when the `Accept` header names `image/webp`, else the picture's own format); the picture's own format when not given. WebP is written without loss only, so auto keeps a JPEG as JPEG. A picture that has the format already is sent as it is when no size, crop or quality is asked for. |
| `quality` | query | whole number | no | 1 to 100, for a JPEG answer; it changes nothing in a PNG or WebP answer, which is written without loss. At least 0. |
| `download` | query | `true` or `false` | no |  |

**Answers**

* `200`: The bytes of the file, or of its resized copy (PNG, JPEG or WebP). Holds the bytes: `image/png`, `image/jpeg`, `image/gif`, `image/webp`, `video/mp4`, `video/x-m4v`, `video/quicktime`, `video/webm`, `video/ogg`, `audio/ogg`, `audio/mpeg`, `audio/wav`, `application/pdf`, `application/zip`, `text/plain`, `application/octet-stream`
* `206`: The part of the bytes one `Range` asks for, with `Content-Range`. Holds the bytes: `image/png`, `image/jpeg`, `image/gif`, `image/webp`, `video/mp4`, `video/x-m4v`, `video/quicktime`, `video/webm`, `video/ogg`, `audio/ogg`, `audio/mpeg`, `audio/wav`, `application/pdf`, `application/zip`, `text/plain`, `application/octet-stream`
* `304`: The request has these bytes

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `416`: The `Range` is outside the file, or asks for more than one part (`UNSERVABLE_RANGE`)
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/assets/42 \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'width=800' \
  --data-urlencode 'format=webp' \
  -o photo.webp
```

### `GET /files`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `fields` | query | text | no | The fields to answer with, at most 200, separated by commas; `*` for all, `author.name` for a field of a related entry. The lists of linked entries hold together at most as many as `limit` may be, at every level, and an entry counts each time it is shown; more is a 400. So is an answer with more than ten times that number of entries in all, those that a field shows alone included, and one whose own entries, or whose entries shown in others, take more than 64 MB. The answer of a write that would hold more has only the ids. |
| `filter` | query | text | no | A filter as a JSON object (`{"status": {"_eq": "published"}}`); `filter[status][_eq]=published` is the same. It holds at most 200 conditions, those of all its groups together. |
| `search` | query | text | no | Words to search for in the text fields, at most 100. |
| `locale` | query | text | no | The locale of the person who searches (`en-US`, `de`): a day with the year last in `search` (`11/29/2026`) is read in the order it writes days in. When left out, the language the signed-in person chose; with neither, only the days that cannot be mixed up are read. |
| `sort` | query | text | no | The fields to sort by, at most 20, separated by commas; a leading `-` sorts newest or largest first. |
| `limit` | query | whole number | no | How many entries to answer with (100 when left out), at most 10,000 (the server can set another number); -1 for as many as an answer holds. A larger number, or -1 when there are more, is a 400: read them page by page with `after` (`page` where a list has no `after`) or with the export. At least -1. |
| `offset` | query | whole number | no | How many entries to skip. At least 0. |
| `page` | query | whole number | no | The page of `limit` entries to answer with; pages count from 1; 0 is read as 1. At least 0. |
| `count` | query | text | no | The counts to add: `all`, `matching`, `estimate` (about as many as `matching`, from the statistics) or `*` for the two exact ones, separated by commas. |
| `aggregate` | query | text | no | Aggregates as a JSON object (`{"sum": ["views"], "count": "*"}`), at most 20 figures. |
| `after` | query | text | no | Pages by cursor: `start` for the first page, then the `next` of the answer before. As fast deep into a large list as on its first page; not with `page`, `offset` or `aggregate`, and only with a sort by the collection's own fields. |

**Answers**

* `200`: Files, the counts asked for with `count`, and with `after` the cursor of the next page (`next`). Holds: [Listed](#listed)

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/files \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'fields=id,title,filename' \
  --data-urlencode 'sort=-id' \
  --data-urlencode 'limit=20'
```

### `POST /files`

**Body** (`multipart/form-data`): [UploadForm](#uploadform). The file in the field `file`, optionally `title` and `description`

**Answers**

* `200`: The new file's metadata. Holds: [Data](#data)

**Errors**

* `400`: The file is empty or larger than the project accepts
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: Not multipart/form-data, or a type this project does not accept
* `429`: Too many requests: wait the seconds of `Retry-After`
* `503`: Too many files are being uploaded at once: there was no room for this one within a few seconds

**Example**

```sh
curl -X POST https://cms.example.com/files \
  -H "Authorization: Bearer $TOKEN" \
  -F 'file=@photo.jpg' \
  -F 'title=Team photo'
```

### `GET /files/export`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `format` | query | text | no | The format of the file: `csv` (when left out). |
| `fields` | query | text | no | The fields to export, at most 200, separated by commas; `*` for all, `author.name` for a field of a related entry. A field the caller may not read is left out. An export has no largest number of entries; one entry that alone shows more than ten times as many linked entries as `limit` of a list may be, or more than 64 MB of them, is a 400, or breaks the download off when it is not among the first. |
| `filter` | query | text | no | A filter as a JSON object (`{"status": {"_eq": "published"}}`); `filter[status][_eq]=published` is the same. It holds at most 200 conditions, those of all its groups together. |
| `search` | query | text | no | Words to search for in the text fields, at most 100. |
| `locale` | query | text | no | The locale of the person who searches (`en-US`, `de`), as a list reads it; when left out, the language the signed-in person chose. |
| `sort` | query | text | no | The fields to sort by (the collection's own), at most 20, separated by commas; a leading `-` sorts newest or largest first. |

**Answers**

* `200`: The metadata of every file the filter and the search find, as the caller may read it, in the order of `sort`. Holds the bytes: `text/csv`

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/files/export \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'format=csv' \
  --data-urlencode 'fields=id,title,filename' \
  --data-urlencode 'sort=title' \
  -o files.csv
```

### `GET /files/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |
| `fields` | query | text | no | The fields to answer with, at most 200, separated by commas; `*` for all, `author.name` for a field of a related entry. The lists of linked entries hold together at most as many as `limit` may be, at every level, and an entry counts each time it is shown; more is a 400. So is an answer with more than ten times that number of entries in all, those that a field shows alone included, and one whose own entries, or whose entries shown in others, take more than 64 MB. The answer of a write that would hold more has only the ids. |
| `filter` | query | text | no | A filter as a JSON object (`{"status": {"_eq": "published"}}`); `filter[status][_eq]=published` is the same. It holds at most 200 conditions, those of all its groups together. |
| `search` | query | text | no | Words to search for in the text fields, at most 100. |
| `locale` | query | text | no | The locale of the person who searches (`en-US`, `de`): a day with the year last in `search` (`11/29/2026`) is read in the order it writes days in. When left out, the language the signed-in person chose; with neither, only the days that cannot be mixed up are read. |
| `sort` | query | text | no | The fields to sort by, at most 20, separated by commas; a leading `-` sorts newest or largest first. |
| `limit` | query | whole number | no | How many entries to answer with (100 when left out), at most 10,000 (the server can set another number); -1 for as many as an answer holds. A larger number, or -1 when there are more, is a 400: read them page by page with `after` (`page` where a list has no `after`) or with the export. At least -1. |
| `offset` | query | whole number | no | How many entries to skip. At least 0. |
| `page` | query | whole number | no | The page of `limit` entries to answer with; pages count from 1; 0 is read as 1. At least 0. |
| `count` | query | text | no | The counts to add: `all`, `matching`, `estimate` (about as many as `matching`, from the statistics) or `*` for the two exact ones, separated by commas. |
| `aggregate` | query | text | no | Aggregates as a JSON object (`{"sum": ["views"], "count": "*"}`), at most 20 figures. |
| `rights` | query | text | no | update,delete: say beside the file whether the caller may change and delete it. |

**Answers**

* `200`: One file's metadata, and the rights asked for. Holds: [OneItem](#oneitem)

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/files/42 \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /files/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Body** (`application/json`): object

**Answers**

* `200`: The changed metadata: the title, the filename, the description and the fields the project added. Holds: [Data](#data)

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/files/42 \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"title":"Team photo","description":"The team in front of the office"}'
```

### `DELETE /files/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Answers**

* `204`: Deleted, with its bytes and resized copies

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/files/42 \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /files/{id}/draft`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Answers**

* `200`: The draft of the item (its version, its fields, who saved it, when), or null when it has none. `hidden` is true when your publish of it would also change fields that you may not read, and is left out otherwise. Holds: [Data](#data)

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/files/42/draft \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /files/{id}/draft`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Body** (`application/json`): object

**Answers**

* `200`: The draft after the fields were added to it; the item itself is not changed. `presets` names the fields that your presets filled in at this save, `previous_version` is the version of the draft that the fields were added to (null when there was none), and `hidden` is true when your publish of it would also change fields that you may not read. Holds: [Data](#data)

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/files/42/draft \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"title":"Team photo 2027"}'
```

### `DELETE /files/{id}/draft`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Answers**

* `204`: The draft is thrown away

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/files/42/draft \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /files/{id}/publish`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Body** (`application/json`): [Publish](#publish)

**Answers**

* `200`: The item after its draft was made live (a new version). Holds: [Data](#data)

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The draft was changed since the version in the body; nothing is written
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/files/42/publish \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"version":1}'
```

### `GET /files/{id}/revisions`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |
| `limit` | query | whole number | no | How many entries to answer with, at most 10,000 (the server can set another number); a larger number is a 400. `GET /jobs` and the versions of an item or a file answer 200 at most, whatever larger number is asked for. -1 and 0 are read by each route in its own way: `GET /activity`, `GET /users` and `GET /roles` answer every entry for -1 (a 400 when there are more than an answer holds) and none for 0, `GET /jobs` answers 25 (its default) for both, and the versions of an item answer 1 entry for both. Left out, `GET /users` and `GET /roles` answer every entry as for -1, the others a page. At least -1. |
| `offset` | query | whole number | no | How many entries to skip. At least 0. |
| `page` | query | whole number | no | The page of `limit` entries to answer with; pages count from 1; 0 is read as 1. `GET /users` and `GET /roles` have no default `limit`: there a `page` without a `limit` is a 400, and so is one with a `limit` of -1. At least 0. |

**Answers**

* `200`: The versions of the file's metadata, newest first: who, when, the metadata and what changed (a decimal is a text, as in the file); paged with `limit` and `page` or `offset`. Holds: [List](#list)

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/files/42/revisions \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'limit=20'
```

### `GET /files/{id}/revisions/{version}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |
| `version` | path | whole number | yes |  |

**Answers**

* `200`: One version of the file's metadata (a decimal is a text, as in the file). Holds: [Data](#data)

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/files/42/revisions/2 \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /files/{id}/revisions/{version}/restore`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |
| `version` | path | whole number | yes |  |

**Answers**

* `200`: The file's metadata after the version was put back (a new version); what is known from the bytes stays as it is. Holds: [Data](#data)

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/files/42/revisions/2/restore \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /files/{id}/schedules`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Answers**

* `200`: The changes set for the item: those still to happen first. Holds: [List](#list)

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/files/42/schedules \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /files/{id}/schedules`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Body** (`application/json`): [NewSchedule](#newschedule)

**Answers**

* `200`: The change that was set: `publish` makes the draft live at `run_at` when it still has the version `draft_version`, `change` sets the fields of `changes`. Holds: [Data](#data)

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The item has no draft to publish, or it was changed since the version `draft_version`; nothing is set
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/files/42/schedules \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"action":"change","run_at":"2027-01-15T09:00:00Z","changes":{"title":"Team photo 2027"}}'
```

### `DELETE /files/{id}/schedules/{schedule}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |
| `schedule` | path | whole number | yes |  |

**Answers**

* `204`: The change is cancelled

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/files/42/schedules/42 \
  -H "Authorization: Bearer $TOKEN"
```

## Shapes

### Counts

The counts of a list: `all` (every entry the caller may read), `matching` (the entries the filter and search find) and `estimate` (about as many as `matching`, from the database's statistics: fast on any size).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `all` | whole number | no |  |
| `estimate` | whole number | no |  |
| `matching` | whole number | no |  |

### Data

`{"data": …}`: the answer of an item or file route. What `data` holds is the project's own fields, described by the route's answer text; every other route names its shape with `envelope::Data`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `data` | any value | yes |  |

### ItemRights

What the caller may do with one item, beside the item in the answer to `GET /items/{collection}/{id}?rights=update,delete`: the row policies of the item decide, as before a write. A right that was not asked for is left out.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `delete` | `true` or `false` | no |  |
| `update` | `true` or `false` | no |  |

### List

`{"data": […]}`: a list of things that hold the project's own fields (the versions of an item, the changes set for it), described by the route's answer text.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `data` | list of any value | yes |  |

### Listed

`{"data": […], "count": {…}}`: a list of items or files, with the counts asked for with `count` (left out when none was asked for).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `count` | [Counts](#counts) | no |  |
| `data` | object; or list of object | yes | The items; for a collection that holds one item, that item alone. |
| `next` | text or `null` | no | With `after`: the cursor of the next page (`after=<next>`), null after the last page; left out without `after`. |

### NewSchedule

What is sent to set a change for a time.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `action` | one of `publish`, `change` | yes | What happens then: `publish` makes the draft live, `change` sets the fields of `changes`. |
| `changes` | any value | no | The fields a `change` sets, by name and without the id; left out for a `publish`. |
| `draft_version` | whole number or `null` | no | The `version` of the draft a `publish` is for, which it needs; left out for a `change`. When the draft has changed by then, the publish ends as failed and writes nothing. |
| `run_at` | text (a date and time) | yes | When it happens: a moment in UTC (it ends with `Z` or `+00:00`), in the future and at most five years ahead. |

### OneItem

`{"data": …, "rights": {…}}`: one item (`GET /items/{collection}/{id}`), with the rights asked for with `rights` beside it (left out when none were asked for).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `data` | any value | yes |  |
| `rights` | [ItemRights](#itemrights) | no |  |

### Publish

What is sent to make a draft live.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `version` | whole number | yes | The `version` of the draft that was looked at. When the draft has changed since, nothing is written. |

### UploadForm

The upload form as the OpenAPI document describes it (only a description: `super::form` reads the form).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `description` | text or `null` | no |  |
| `file` | file | yes |  |
| `title` | text or `null` | no |  |

