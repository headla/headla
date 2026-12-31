# Access rules: operators and variables

Generated from the operator registry and the variable registry of `headla-core` (`items/filter/operators/`, `items/filter/variables/`): do not edit by hand.
Run `cargo test -p headla-arch --test registries -- --ignored bless` after adding or changing an entry.

A rule is a filter, written as in [queries.md](../queries.md): an object with a field name and, under it, an operator and a value.
`{"status": {"_eq": "draft"}}` keeps the items whose `status` equals `draft`.
Several fields in one object all have to match; `_and` and `_or` take a list of filters.
A value can be a variable, an object with `_fn`: `{"_fn": "auth.uid"}` is the signed-in person.
How a rule limits a role is in [permissions.md](../permissions.md#rules-for-rows); the field types that `auth.uid`, `auth.role` and `auth.person` fit, what `offset` accepts and the time zone of `today` are in the guide, section [Access control](../guide.md#access-control). The examples use the fields `status` (text), `views` (whole number), `seen` (date and time) and `code` (a UUID).

## Operators

### `_eq`

**equals**. Takes one value.

```json
{"status": {"_eq": "draft"}}
```

### `_neq`

**does not equal**. Takes one value.

```json
{"status": {"_neq": "draft"}}
```

### `_contains_any_case`

**contains**. Takes one value.

```json
{"status": {"_contains_any_case": "draft"}}
```

### `_starts_with`

**starts with**. Takes one value.

```json
{"status": {"_starts_with": "Dr"}}
```

### `_gt`

**greater than**. Takes one value.

```json
{"views": {"_gt": 100}}
```

### `_lt`

**less than**. Takes one value.

```json
{"views": {"_lt": 100}}
```

### `_is_null`

**is empty**. Takes `true` or `false`; `false` asks for the opposite.

```json
{"code": {"_is_null": true}}
```

### `_not_null`

**is not empty**. Takes `true` or `false`; `false` asks for the opposite.

```json
{"code": {"_not_null": true}}
```

### `_lte`

**less than or equal to**. Takes one value.

```json
{"views": {"_lte": 100}}
```

### `_gte`

**greater than or equal to**. Takes one value.

```json
{"views": {"_gte": 100}}
```

### `_in`

**is one of**. Takes a list of values.

```json
{"status": {"_in": ["draft", "review"]}}
```

### `_not_in`

**is none of**. Takes a list of values.

```json
{"status": {"_not_in": ["draft", "review"]}}
```

### `_between`

**is between**. Takes a list of exactly two values: the lower bound and the upper bound.

```json
{"views": {"_between": [10, 100]}}
```

### `_not_between`

**is not between**. Takes a list of exactly two values: the lower bound and the upper bound.

```json
{"views": {"_not_between": [10, 100]}}
```

### `_is_empty`

**is blank**. Takes `true` or `false`; `false` asks for the opposite.

```json
{"status": {"_is_empty": true}}
```

### `_not_empty`

**is not blank**. Takes `true` or `false`; `false` asks for the opposite.

```json
{"status": {"_not_empty": true}}
```

### `_contains`

**contains (matching case)**. Takes one value.

```json
{"status": {"_contains": "Draft"}}
```

### `_not_contains`

**does not contain (matching case)**. Takes one value.

```json
{"status": {"_not_contains": "Draft"}}
```

### `_not_contains_any_case`

**does not contain**. Takes one value.

```json
{"status": {"_not_contains_any_case": "draft"}}
```

### `_not_starts_with`

**does not start with**. Takes one value.

```json
{"status": {"_not_starts_with": "Dr"}}
```

### `_starts_with_any_case`

**starts with (any case)**. Takes one value.

```json
{"status": {"_starts_with_any_case": "dr"}}
```

### `_ends_with`

**ends with**. Takes one value.

```json
{"status": {"_ends_with": "ft"}}
```

### `_not_ends_with`

**does not end with**. Takes one value.

```json
{"status": {"_not_ends_with": "ft"}}
```

### `_ends_with_any_case`

**ends with (any case)**. Takes one value.

```json
{"status": {"_ends_with_any_case": "FT"}}
```

### `_eq_any_case`

**equals (any case)**. Takes one value.

```json
{"status": {"_eq_any_case": "DRAFT"}}
```

### `_neq_any_case`

**does not equal (any case)**. Takes one value.

```json
{"status": {"_neq_any_case": "DRAFT"}}
```

## Variables

### `auth.uid`

**the signed-in person**. One value. It is about the signed-in person, so an API token, which is no person, matches nothing.

```json
{"code": {"_eq": {"_fn": "auth.uid"}}}
```

### `auth.person`

**a field of the signed-in person**. One value. It is about the signed-in person, so an API token, which is no person, matches nothing.

```json
{"status": {"_eq": {"_fn": "auth.person", "field": "email"}}}
```

### `auth.role`

**the role of the caller**. One value.

```json
{"status": {"_eq": {"_fn": "auth.role"}}}
```

### `auth.roles`

**the roles of the caller**. A list: only `_in` and `_not_in` take it.

```json
{"status": {"_in": {"_fn": "auth.roles"}}}
```

### `now`

**now**. One value. Its value moves with the time.

```json
{"seen": {"_gte": {"_fn": "now", "offset": "-7d"}}}
```

### `today`

**the start of today**. One value. Its value moves with the time.

```json
{"seen": {"_gte": {"_fn": "today"}}}
```

