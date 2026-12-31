# API: Data model

Generated from the OpenAPI document (`crates/api/tests/openapi.golden.json`) and the examples in `crates/arch/api-examples/model.json`: do not edit by hand.
Run `cargo test -p headla-arch --test api_reference -- --ignored bless` after changing either.

Collections, fields, relations and indexes. What they mean is in [data-model.md](../data-model.md); the controls and formats of a field are in [controls.md](controls.md) and [formats.md](formats.md). The token, the errors and every other part are in [api.md](api.md).

## Routes

### `GET /collections`

**Answers**

* `200`: Readable collections. Holds: object with `data` (list of [Collection](#collection))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/collections \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /collections`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `preview` | query | `true` or `false` | no | `true`: answer with the SQL the change would run instead of running it. |

**Body** (`application/json`): [NewCollection](#newcollection)

**Answers**

* `200`: The new collection, or its SQL. Holds: object with `data` ([CollectionOrSql](#collectionorsql))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `422`: PROPERTY_NOT_APPLICABLE: a relation-only property for a field that is not a relation
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/collections \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "collection": "events",
  "meta": {
    "icon": "calendar",
    "id_type": "uuid7"
  },
  "fields": [
    {
      "field": "name",
      "type": "string"
    },
    {
      "field": "starts_on",
      "type": "dateTime"
    }
  ]
}'
```

### `PUT /collections`

**Body** (`application/json`): [CollectionOrder](#collectionorder)

**Answers**

* `200`: The collections the caller may read, in the new order. Holds: object with `data` (list of [Collection](#collection))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

The order names every collection once, `files` too.

```sh
curl -X PUT https://cms.example.com/collections \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "collections": [
    {
      "collection": "articles"
    },
    {
      "collection": "authors"
    },
    {
      "collection": "site_settings"
    },
    {
      "collection": "files"
    }
  ]
}'
```

### `GET /collections/{collection}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |

**Answers**

* `200`: One collection. Holds: object with `data` ([Collection](#collection))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/collections/articles \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /collections/{collection}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |

**Body** (`application/json`): [CollectionChange](#collectionchange)

**Answers**

* `200`: The changed collection. Holds: object with `data` ([Collection](#collection))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/collections/articles \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"meta":{"description":"Blog posts and news","title_field":"title"}}'
```

### `DELETE /collections/{collection}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |

**Answers**

* `204`: Deleted

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/collections/articles \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /collections/{collection}/rename`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |
| `preview` | query | `true` or `false` | no | `true`: answer with the SQL the change would run instead of running it. |

**Body** (`application/json`): [RenameBody](#renamebody)

**Answers**

* `200`: What the rename touches, and the renamed collection. Holds: object with `data` ([Renamed](#renamed))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The new key is taken
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/collections/articles/rename \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"to":"posts","alias_days":30}'
```

### `GET /fields`

**Answers**

* `200`: Fields of readable collections. Holds: object with `data` (list of [Field](#field))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/fields \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /fields/{collection}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |

**Answers**

* `200`: Fields of one collection. Holds: object with `data` (list of [Field](#field))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/fields/articles \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /fields/{collection}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |
| `preview` | query | `true` or `false` | no | `true`: answer with the SQL the change would run instead of running it. |

**Body** (`application/json`): [FieldBody](#fieldbody)

**Answers**

* `200`: The new field, or its SQL. Holds: object with `data` ([FieldOrSql](#fieldorsql))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `415`: The body is not application/json
* `422`: PROPERTY_NOT_APPLICABLE: a relation-only property for a field that is not a relation
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/fields/articles \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"field":"subtitle","type":"string","meta":{"help_text":"One line under the title"}}'
```

### `PUT /fields/{collection}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |

**Body** (`application/json`): [FieldOrder](#fieldorder)

**Answers**

* `200`: The fields in their new order. Holds: object with `data` (list of [Field](#field))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

The order names every field of the collection once, `id` too.

```sh
curl -X PUT https://cms.example.com/fields/articles \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "fields": [
    "id",
    "title",
    "slug",
    "status",
    "author",
    "body",
    "views",
    "featured",
    "published_on",
    "tags",
    "date_created",
    "date_updated",
    "cover"
  ]
}'
```

### `GET /fields/{collection}/{field}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |
| `field` | path | text | yes |  |

**Answers**

* `200`: One field. Holds: object with `data` ([Field](#field))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/fields/articles/title \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /fields/{collection}/{field}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |
| `field` | path | text | yes |  |

**Body** (`application/json`): [FieldChange](#fieldchange)

**Answers**

* `200`: The changed field. Holds: object with `data` ([Field](#field))
* `204`: Changed; the caller may not see the field

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `415`: The body is not application/json
* `422`: PROPERTY_NOT_APPLICABLE: a relation-only property for a field that is not a relation
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/fields/articles/title \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"meta":{"required":true,"help_text":"Shown at the top of the page"}}'
```

### `DELETE /fields/{collection}/{field}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |
| `field` | path | text | yes |  |

**Answers**

* `204`: Deleted

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/fields/articles/title \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /fields/{collection}/{field}/rename`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |
| `field` | path | text | yes |  |
| `preview` | query | `true` or `false` | no | `true`: answer with the SQL the change would run instead of running it. |

**Body** (`application/json`): [RenameBody](#renamebody)

**Answers**

* `200`: What the rename touches, and the renamed field. Holds: object with `data` ([Renamed](#renamed))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The new key is taken
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/fields/articles/title/rename \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"to":"headline","alias_days":30}'
```

### `GET /indexes/{collection}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |

**Answers**

* `200`: The indexes on several fields of the collection (needs a select grant on headla:schema). Holds: object with `data` (list of [Index](#index))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/indexes/articles \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /indexes/{collection}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |
| `preview` | query | `true` or `false` | no | `true`: answer with the SQL the change would run instead of running it. |

**Body** (`application/json`): [NewIndex](#newindex)

**Answers**

* `200`: The new index, or its SQL. Holds: object with `data` ([IndexOrSql](#indexorsql))

**Errors**

* `400`: Fewer than two fields, a field that cannot be indexed, or a field that is not there
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The same fields are indexed in the same order already
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/indexes/articles \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"fields":["status","published_on"]}'
```

### `DELETE /indexes/{collection}/{name}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `collection` | path | text | yes |  |
| `name` | path | text | yes |  |

**Answers**

* `204`: Dropped

**Errors**

* `400`: The index on the two links of a junction that still has its link_order
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/indexes/articles/articles_status_published_on_45be3a1a \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /model/export`

**Answers**

* `200`: Every collection and field. Holds: object with `data` ([ModelExport](#modelexport))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/model/export \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /model/import`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `preview` | query | `true` or `false` | no | `true`: answer with the SQL the change would run instead of running it. |

**Body** (`application/json`): [ModelImportBody](#modelimportbody)

**Answers**

* `200`: What the import made and left, or its SQL. Holds: object with `data` ([ImportedOrSql](#importedorsql))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

`model.json` holds the `data` of `GET /model/export`.

```sh
curl -X POST https://cms.example.com/model/import \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d @model.json
```

### `GET /relations`

**Answers**

* `200`: Many-to-one relations. Holds: object with `data` (list of [Relation](#relation))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/relations \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /relations`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `preview` | query | `true` or `false` | no | `true`: answer with the SQL the change would run instead of running it. |

**Body** (`application/json`): [NewRelation](#newrelation)

**Answers**

* `200`: The collections the relation changed, or its SQL. Holds: object with `data` ([RelationOrSql](#relationorsql))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/relations \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"kind":"m2o","collection":"articles","related":"authors","field":"reviewer"}'
```

### `POST /relations/convert`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `preview` | query | `true` or `false` | no | `true`: answer with the SQL the change would run instead of running it. |

**Body** (`application/json`): [Conversion](#conversion)

**Answers**

* `200`: The collections the conversion changed, or its SQL. Holds: object with `data` ([RelationOrSql](#relationorsql))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `409`: Items share a target, so the many-to-one can not become a one-to-one
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/relations/convert \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"collection":"articles","field":"author"}'
```

## Shapes

### AccessPolicy

One access policy: a named, reusable set of permissions. It has no members and is never an administrator.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `description` | text | yes |  |
| `id` | text | yes | The UUID of the policy; it never changes. |
| `name` | text | yes |  |
| `roles` | list of text | yes | The ids of the roles the policy is attached to. |

### Choice

One choice of a field with a fixed set of values: the text shown and the value kept.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `text` | text | yes |  |
| `value` | text | yes |  |

### ChoiceValues

The choices of a field, as the values alone.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `choices` | list of text | yes |  |

### Choices

The options of a field that has choices.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `choices` | list of [Choice](#choice) | yes |  |

### Collection

One collection, as `GET /collections` shows it.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collection` | text | yes |  |
| `indexes` | list of [Index](#index) | yes | The indexes on several fields. |
| `meta` | [CollectionMeta](#collectionmeta) | yes |  |
| `schema` | [Table](#table) | yes |  |
| `system` | `true` or `false` | yes | Does it belong to Headla (`files`)? Such a collection is read and changed through its own route, never through `/items`. |

### CollectionChange

`PATCH /collections/{collection}`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `meta` | [CollectionMetaChange](#collectionmetachange) | no |  |

### CollectionMeta

The options of a collection.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collection` | text | yes |  |
| `color` | text | yes |  |
| `description` | text | yes |  |
| `group` | text or `null` | no | The folder of the sidebar it is in (none: on its own). |
| `hidden` | `true` or `false` | yes |  |
| `icon` | text | yes |  |
| `id_type` | text | yes | The ID type of its items: `uuid4` (a random UUID), `uuid7` (a time-ordered UUID) or `number`. |
| `is_single` | `true` or `false` | yes |  |
| `label` | text or `null` | no | What it is called (none: its key written as words). |
| `plural` | text or `null` | no | What several items are called (none: "items"). |
| `search_language` | text | yes | The text search configuration its long texts are searched in: `simple` (whole words, any language) or a language such as `english`, whose words are found by their stems. |
| `singular` | text or `null` | no | What one item is called (none: "item"). |
| `sort` | whole number | no | Where it stands in the sidebar: lower first (0 is not written). |
| `title_field` | text or `null` | no | The field that names an item (none: the first short text). |

### CollectionMetaChange

What `PATCH /collections/{collection}` changes; what is left out stays.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `color` | text or `null` | no | `#rrggbb`; empty: the default colour; not given: unchanged. |
| `description` | text or `null` | no | Empty: none; not given: unchanged. |
| `group` | text or `null` | no | The folder of the sidebar; empty: none; not given: unchanged. |
| `icon` | text or `null` | no | An icon name; empty: the default icon; not given: unchanged. |
| `id_type` | one of `number`, `uuid4`, `uuid7`, `text` | no | The ID type of items made from now on: only one with the same kind of key (`uuid4` and `uuid7` switch). |
| `is_single` | `true` or `false` or `null` | no | Does the collection hold one item (a page of settings, say); not given: unchanged. |
| `label` | text or `null` | no | What the admin calls the collection; empty: its key written as words; not given: unchanged. |
| `plural` | text or `null` | no | What several items are called; empty: "items"; not given: unchanged. |
| `search_language` | text or `null` | no | The search language of its long texts, a text search configuration such as `english`; empty: `simple`; not given: unchanged. |
| `singular` | text or `null` | no | What one item is called; empty: "item"; not given: unchanged. |
| `sort` | whole number or `null` | no | Where it stands in the sidebar: lower first; not given: unchanged. |
| `title_field` | text or `null` | no | `null`: no title field; not given: unchanged. |

### CollectionOrSql

A new collection, or with `preview=true` the SQL that would make it.

It is: [Collection](#collection) or [SqlPreview](#sqlpreview).

### CollectionOrder

`PUT /collections`: every collection once, first to last.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collections` | list of [CollectionPlace](#collectionplace) | yes |  |

### CollectionPlace

One collection of the new order.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collection` | text | yes |  |
| `group` | text or `null` | no | The folder it is in from now on; empty: on its own; not given: its folder stays. |

### Conversion

`POST /relations/convert`: a many-to-one field to make one-to-one, and the optional alias on the other side.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `alias` | text or `null` | no |  |
| `collection` | text | yes |  |
| `field` | text | yes |  |

### ExportedIndex

An index of `GET /model/export`: the collection it is on, its name and its fields in order.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collection` | text | yes |  |
| `fields` | list of text | yes |  |
| `name` | text | yes |  |

### Field

One field, as `GET /fields` shows it.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `can_create` | `true` or `false` | yes |  |
| `can_read` | `true` or `false` | yes | What the caller may do with the column: a field is listed when it may do at least one of them. A field the caller may create or update and not read is listed with `can_read` false. |
| `can_update` | `true` or `false` | yes |  |
| `collection` | text | yes |  |
| `field` | text | yes |  |
| `meta` | [FieldMeta](#fieldmeta) | yes |  |
| `schema` | [FieldSchema](#fieldschema) | yes |  |
| `type` | text | yes | A word of the field types of `headla-core`. |

### FieldBody

`POST /fields/{collection}`, and each of the fields given with a new collection: a new field.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `field` | text | yes | The new key: a small letter first, then small letters, digits or `_`; at most 63 characters. |
| `meta` | [FieldMetaBody](#fieldmetabody) | no |  |
| `schema` | [FieldSchemaBody](#fieldschemabody) or `null` | no |  |
| `type` | one of `string`, `text`, `integer`, `float`, `boolean`, `dateTime`, `json`, `uuid`, `m2o`, `o2m`, `m2m`, `o2o`, `o2o-inverse` | no | The type of the new field; left out: `string`. |

### FieldChange

`PATCH /fields/{collection}/{field}`: what a change of a field sets; what is left out stays. The key, the type and what the field holds do not change here.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `meta` | [FieldMetaChange](#fieldmetachange) | no |  |
| `schema` | [FieldSchemaChange](#fieldschemachange) or `null` | no |  |

### FieldMeta

How a field is kept and edited.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collapsible` | `true` or `false` | yes | Can a person fold the section this field's heading starts? |
| `control` | text | yes | How the value is edited (always set: the one the type gives, when none was chosen). |
| `control_options` | any value | yes | The options of the control, complete (a document the control reads). |
| `format` | text | yes | How the value is shown in tables (always set). |
| `format_options` | any value | yes |  |
| `formula` | text or `null` | no | The formula that works the value out from the other fields; none for a field that is typed in. |
| `full_text` | `true` or `false` | yes | Is a long text also found by its words, in the search language of its collection? Off by default. |
| `help_text` | text | yes |  |
| `hidden` | `true` or `false` | yes |  |
| `kind` | list of text or `null` | no | What the field is besides its type: `m2o`, or a value Headla fills in (`date-created`, …); none for a plain field. |
| `label` | text or `null` | no |  |
| `options` | [Choices](#choices) or `null` | no |  |
| `place` | text | yes | Where the item form puts the field: `main` (the writing column) or `details` (the rail). Always set: the place of the control when none was chosen. |
| `readonly` | `true` or `false` | yes |  |
| `required` | `true` or `false` | yes |  |
| `rules` | list of [RuleShape](#ruleshape) | no | The form rules of the field. |
| `searchable` | `true` or `false` | yes | Does the search box of the list look in the field? |
| `section` | text or `null` | no | The heading of the section that starts at this field in the item form, if any. |
| `width` | text or `null` | no | How much of a row of the item form the field takes: `full` or `half`; none: as its control needs. |

### FieldMetaBody

The `meta` of a new field: what a change may set too, and what the field holds. What is left out is the type's own.

Every member of [FieldMetaChange](#fieldmetachange), and:

| Member | Type | Required | Meaning |
|---|---|---|---|
| `kind` | list of text or `null` | no | `["m2o"]` for a relation, or a value Headla fills in (`date-created`, …). Only a new field says it; a change keeps it. |

### FieldMetaChange

The `meta` of a change of a field; what is left out stays.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collapsible` | `true` or `false` or `null` | no | Can a person fold the section? Only under a heading. |
| `control` | text or `null` | no | `null`: the control the type gives. |
| `control_options` | object or `null` | no |  |
| `format` | text or `null` | no | `null`: the format the type gives. |
| `format_options` | object or `null` | no |  |
| `formula` | text or `null` | no | The formula that works the value out; `null` or empty text removes it. |
| `full_text` | `true` or `false` or `null` | no | Is a long text also found by its words, in the search language of its collection? Only a long text that is searched and not hidden may. |
| `help_text` | text or `null` | no |  |
| `hidden` | `true` or `false` or `null` | no |  |
| `label` | text or `null` | no |  |
| `options` | [ChoiceValues](#choicevalues) or `null` | no |  |
| `place` | text or `null` | no | `main` or `details`; `null`: the place of the control. |
| `readonly` | `true` or `false` or `null` | no |  |
| `required` | `true` or `false` or `null` | no |  |
| `rules` | list of [RuleShape](#ruleshape) or `null` | no | The form rules of the field; the list replaces the rules the field has. |
| `searchable` | `true` or `false` or `null` | no | Does the search box of the list look in the field? |
| `section` | text or `null` | no | The heading of a section; `null` or empty text takes it away. |
| `width` | text or `null` | no | `full` or `half`; `null`: as the control needs. |

### FieldOrSql

A new field, or with `preview=true` the SQL that would make it.

It is: [Field](#field) or [SqlPreview](#sqlpreview).

### FieldOrder

`PUT /fields/{collection}`: the names of the fields in the order they are to have.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `fields` | list of text | yes |  |

### FieldSchema

What the database knows of a field.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `default_value` | any value | yes |  |
| `foreign_key_column` | text or `null` | no |  |
| `foreign_key_table` | text or `null` | no |  |
| `has_auto_increment` | `true` or `false` | yes |  |
| `is_indexed` | `true` or `false` | yes | An index on this field alone speeds up lists that filter or sort by it. |
| `is_nullable` | `true` or `false` | yes |  |
| `is_primary_key` | `true` or `false` | yes |  |
| `is_unique` | `true` or `false` | yes |  |
| `junction_collection` | text or `null` | no | …or the junction collection and its field (a many-to-many). |
| `junction_field` | text or `null` | no |  |
| `name` | text | yes |  |
| `on_delete` | text or `null` | no | What happens to the link when the target is deleted. |
| `related_field` | text or `null` | no | For a field with no column: the field of the other collection that points back (a one-to-many)…. |
| `related_key` | text or `null` | no | For a link: the kind of key of the collection it points at (`number`, `uuid`, `text`), as the server reads and checks the keys the link holds, also for a collection the caller does not see. Not written for a field that is no link. |

### FieldSchemaBody

The `schema` of a field that is made or changed.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `default_value` | any value | no | A value of the field's type (null: none). |
| `foreign_key_table` | text or `null` | no | The collection a relation field points at. A change may only repeat the one the field has. |
| `is_indexed` | `true` or `false` | no | An index on this field alone. |
| `is_unique` | `true` or `false` | no |  |

### FieldSchemaChange

The `schema` of a change of a field: what a change names is set and what it leaves out stays (a new field's `FieldSchemaBody` is the type's own for what is left out).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `default_value` | object or `null` | no | A value of the field's type; `null`: none. |
| `foreign_key_table` | text or `null` | no | The collection a relation field points at. A change may only repeat the one the field has. |
| `is_indexed` | `true` or `false` or `null` | no | An index on this field alone. |
| `is_unique` | `true` or `false` or `null` | no |  |

### Grant

One grant: a role or an access policy may (or may not) use a privilege on a collection or a system resource, on all columns or on a list of them.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collection` | text | yes |  |
| `columns` | list of text or `null` | no | The columns the grant covers; none: all of them. |
| `effect` | text | yes | `allow` or `deny`. |
| `id` | whole number | yes |  |
| `presets` | object or `null` | no | The fields the server fills in when a write leaves them out, each with its value: a fixed one, `{"_fn": "auth.uid"}` or `{"_fn": "now"}`. Left out when there are none. |
| `privilege` | text | yes | `select`, `insert`, `update` or `delete`. |
| `role` | text | yes | The id of the role or of the access policy that holds the grant. |

### Impact

What a rename touches, in words, as lists of lines.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `column_grants` | list of text | yes |  |
| `grants` | list of text | yes |  |
| `other` | list of text | yes |  |
| `relations` | list of text | yes |  |
| `row_policies` | list of text | yes |  |

### ImportedOrSql

What a model import made, or with `preview=true` the SQL it would run; both with the collections it leaves.

It is: [ModelImported](#modelimported) or [ModelImportPreview](#modelimportpreview).

### Index

An index on several fields of a collection.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `fields` | list of text | yes | The fields it covers, in order. |
| `name` | text | yes |  |
| `unique` | `true` or `false` | no | No two items may hold the same values in these fields (the two links of a junction collection); not written when false. |

### IndexOrSql

A new index, or with `preview=true` the SQL that would make it.

It is: [Index](#index) or [SqlPreview](#sqlpreview).

### KeptCollection

A collection of the export that the import leaves as it is (it has another ID type in the project), and why.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collection` | text | yes |  |
| `reason` | text | yes |  |

### MadeRelation

The kind of a relation that was made or converted, and the collections it changed.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collections` | list of text | yes |  |
| `kind` | text | yes | `m2o`, `o2m`, `m2m` or `o2o`. |

### ModelChange

What the import does to one collection: its name as the admin shows it, whether it is new, whether it is the link table of a many-to-many, and how many fields, relations and indexes it gets.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collection` | text | yes |  |
| `fields` | whole number | yes | At least 0. |
| `indexes` | whole number | yes | At least 0. |
| `label` | text | yes |  |
| `link` | `true` or `false` | yes |  |
| `made` | `true` or `false` | yes |  |
| `relations` | whole number | yes | At least 0. |

### ModelExport

`GET /model/export`: every collection, field and index the caller may read, and the roles, access policies and grants they may see (a grant belongs to a role or an access policy).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `access_policies` | list of [AccessPolicy](#accesspolicy) | yes |  |
| `collections` | list of [Collection](#collection) | yes |  |
| `fields` | list of [Field](#field) | yes |  |
| `grants` | list of [Grant](#grant) | yes |  |
| `indexes` | list of [ExportedIndex](#exportedindex) | yes |  |
| `roles` | list of [Role](#role) | yes |  |
| `version` | whole number | yes | At least 0. |

### ModelImportBody

`POST /model/import`: what the import reads of a model export.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collections` | list of [Collection](#collection) | yes | The collections of the export, as `GET /model/export` writes them. |
| `fields` | list of [Field](#field) or `null` | no | The fields of every collection, in their order; a collection with none gets only its key. |

### ModelImportPreview

`?preview=true`: the SQL the import would run, what it would change per collection, and what it would leave.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `changes` | list of [ModelChange](#modelchange) | yes |  |
| `kept` | list of [KeptCollection](#keptcollection) | yes |  |
| `sql` | list of text | yes |  |

### ModelImported

What an import did: the collections it made or changed (empty when the project held everything), and what it left.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collections` | list of text | yes |  |
| `kept` | list of [KeptCollection](#keptcollection) | yes |  |

### NewCollection

`POST /collections`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collection` | text | yes | The new key: a small letter first, then small letters, digits or `_`; at most 63 characters. |
| `fields` | list of [FieldBody](#fieldbody) | no |  |
| `meta` | [NewCollectionMeta](#newcollectionmeta) | no |  |

### NewCollectionMeta

The options a new collection starts with; what is left out is empty (or `false`).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `color` | text | no |  |
| `description` | text | no |  |
| `icon` | text | no |  |
| `id_type` | one of `number`, `uuid4`, `uuid7`, `text` | no | The ID type of the items; left out: `uuid4`. |
| `is_single` | `true` or `false` | no | Default: `false`. |
| `search_language` | text | no | The search language of its long texts, a text search configuration such as `english`. Empty: `simple`, whole words in any language. |

### NewIndex

`POST /indexes/{collection}`: an index on several fields, in the order they are to have.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `fields` | list of text | yes | At least 2 entries. |

### NewRelation

`POST /relations`: a relation made from a recipe (`kind`: `m2o`, `o2m` or `m2m`), with the names the recipe needs.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `alias` | text or `null` | no |  |
| `collection` | text | yes |  |
| `field` | text or `null` | no |  |
| `junction` | text or `null` | no |  |
| `kind` | text | yes |  |
| `on_delete` | text or `null` | no |  |
| `related` | text | yes |  |
| `required` | `true` or `false` | no |  |

### Relation

One link (the field of a collection that holds the id of an item of another), as `GET /relations` shows it.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collection` | text | yes |  |
| `field` | text | yes |  |
| `related_collection` | text or `null` | no |  |
| `schema` | [RelationSchema](#relationschema) | yes |  |

### RelationOrSql

A relation that was made or converted, or with `preview=true` the SQL that would do it.

It is: [MadeRelation](#maderelation) or [SqlPreview](#sqlpreview).

### RelationSchema

What happens to a link when its target goes.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `on_delete` | text | yes |  |

### RenameBody

`POST …/rename`: the new key and the days the old key keeps working (0: it stops at once). The API reads a missing `alias_days` as 0, so the document does not require it; 365 is the most it takes.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `alias_days` | whole number | no | At least 0. At most 365. |
| `to` | text | yes | The new key: a small letter first, then small letters, digits or `_`; at most 63 characters. |

### Renamed

The answer of a rename: what it touches, and the renamed item once it is made (nothing while only asked, or when the caller may not see the renamed field).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `impact` | [Impact](#impact) | yes |  |
| `made` | [RenamedItem](#renameditem) or `null` | no |  |

### RenamedItem

The renamed collection or field, as `/collections` and `/fields` show it.

It is: [Collection](#collection) or [Field](#field).

### Role

One role, as `GET /roles` shows it.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `access_policies` | list of text | yes | The ids of the access policies attached to the role: its members also have their permissions. |
| `admin_access` | `true` or `false` | yes | "May use the admin": a person may open a browser session of the admin when one of their own roles has this on. It does not limit the API. |
| `based_on` | text or `null` | no | The id of the role this role is based on: its members also have the permissions of that role. Left out when there is none. |
| `built_in` | `true` or `false` | yes | The roles every visitor and every signed-in person has (they cannot be changed or given). |
| `description` | text | yes |  |
| `id` | text | yes | The UUID of the role; it never changes. |
| `ip_allow` | list of text | yes | The networks people and tokens with this role may come from (`203.0.113.0/24`; one address is `203.0.113.7/32`); empty: any address. |
| `is_superuser` | `true` or `false` | yes | The built-in Administrator role, the only superuser role: it may do everything. |
| `key` | text or `null` | no | The optional key a script may find the role by; none when the role has no key. |
| `name` | text | yes |  |
| `require_two_factor` | `true` or `false` | yes | A person with this role must sign in with a second factor. |
| `users` | list of text | yes | The ids of the people who hold the role. |

### RuleShape

One form rule of a field: when `when` holds, the action does its work.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `action` | text | yes | `show`, `required`, `readonly`, `set` or `valid`. |
| `message` | text or `null` | no | `valid`: what to say when the condition does not hold. |
| `value` | text or `null` | no | `set`: the expression that gives the value. |
| `when` | text | yes | The condition, an expression over the fields of the item. |

### SqlPreview

The SQL a change would run (`?preview=true` on a `POST`).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `sql` | list of text | yes |  |

### Table

The table of a collection.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `name` | text | yes |  |

