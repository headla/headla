# API: Access

Generated from the OpenAPI document (`crates/api/tests/openapi.golden.json`) and the examples in `crates/arch/api-examples/access.json`: do not edit by hand.
Run `cargo test -p headla-arch --test api_reference -- --ignored bless` after changing either.

Roles, access policies, grants (`/permissions`) and row policies (`/policies`): who may do what. The token, the errors and every other part are in [api.md](api.md).

## Routes

### `GET /access-policies`

**Answers**

* `200`: Every access policy, by name. Holds: object with `data` (list of [AccessPolicy](#accesspolicy))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/access-policies \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /access-policies`

**Body** (`application/json`): [NewAccessPolicy](#newaccesspolicy)

**Answers**

* `200`: The new access policy, with no permissions. Holds: object with `data` ([AccessPolicy](#accesspolicy))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `409`: A role or an access policy has that name
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/access-policies \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"name":"Blog writers","description":"Write and change blog posts"}'
```

### `GET /access-policies/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: One access policy. Holds: object with `data` ([AccessPolicy](#accesspolicy))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such access policy
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/access-policies/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /access-policies/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Body** (`application/json`): [AccessPolicyChange](#accesspolicychange)

**Answers**

* `200`: The access policy after the change. Holds: object with `data` ([AccessPolicy](#accesspolicy))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such access policy
* `409`: A role or another access policy has that name
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/access-policies/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"description":"Write, change and publish blog posts"}'
```

### `DELETE /access-policies/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `204`: Deleted, with its grants and row policies

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such access policy
* `409`: The access policy is attached to a role; the answer names every such role
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/access-policies/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /permissions`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `role` | query | text | no | Only the entries of this role (its id or key) or access policy (its id); one that does not exist has none. |

**Answers**

* `200`: Grants. Holds: object with `data` (list of [Grant](#grant))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/permissions \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'role=editor'
```

### `POST /permissions`

**Body** (`application/json`): [GrantBody](#grantbody)

**Answers**

* `200`: The saved grant. Holds: object with `data` ([Grant](#grant))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/permissions \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "role": "editor",
  "collection": "articles",
  "privilege": "update",
  "effect": "allow",
  "columns": [
    "title",
    "body"
  ]
}'
```

### `DELETE /permissions/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Answers**

* `204`: Deleted

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/permissions/42 \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /policies`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `role` | query | text | no | Only the entries of this role (its id or key) or access policy (its id); one that does not exist has none. |

**Answers**

* `200`: Row policies. Holds: object with `data` (list of [Policy](#policy))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/policies \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'role=author'
```

### `POST /policies`

**Body** (`application/json`): object

**Answers**

* `200`: The new row policy. Holds: object with `data` ([Policy](#policy))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/policies \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "role": "author",
  "collection": "articles",
  "privilege": "select",
  "name": "Published articles",
  "using": {
    "status": {
      "_eq": "published"
    }
  }
}'
```

### `PATCH /policies/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Body** (`application/json`): object

**Answers**

* `200`: The changed row policy. Holds: object with `data` ([Policy](#policy))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/policies/42 \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "name": "Published and featured articles",
  "using": {
    "status": {
      "_eq": "published"
    },
    "featured": {
      "_eq": true
    }
  }
}'
```

### `DELETE /policies/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes |  |

**Answers**

* `204`: Deleted

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/policies/42 \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /roles`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `sort` | query | text | no | The fields to sort by, at most 20, separated by commas; a leading `-` sorts newest or largest first. |
| `limit` | query | whole number | no | How many entries to answer with, at most 10,000 (the server can set another number); a larger number is a 400. `GET /jobs` and the versions of an item or a file answer 200 at most, whatever larger number is asked for. -1 and 0 are read by each route in its own way: `GET /activity`, `GET /users` and `GET /roles` answer every entry for -1 (a 400 when there are more than an answer holds) and none for 0, `GET /jobs` answers 25 (its default) for both, and the versions of an item answer 1 entry for both. Left out, `GET /users` and `GET /roles` answer every entry as for -1, the others a page. At least -1. |
| `offset` | query | whole number | no | How many entries to skip. At least 0. |
| `page` | query | whole number | no | The page of `limit` entries to answer with; pages count from 1; 0 is read as 1. `GET /users` and `GET /roles` have no default `limit`: there a `page` without a `limit` is a 400, and so is one with a `limit` of -1. At least 0. |

**Answers**

* `200`: Every role with its members (a page of them with `limit`). Holds: object with `data` (list of [Role](#role))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/roles \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'sort=name'
```

### `POST /roles`

**Body** (`application/json`): [NewRoleBody](#newrolebody)

**Answers**

* `200`: The new role. Holds: object with `data` ([Role](#role))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/roles \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "name": "Reviewer",
  "description": "Reads every draft",
  "admin_access": true,
  "based_on": "editor"
}'
```

### `GET /roles/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: One role. Holds: object with `data` ([Role](#role))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such role
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/roles/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /roles/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Body** (`application/json`): object

**Answers**

* `200`: The changed role. Holds: object with `data` ([Role](#role))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such role
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/roles/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"description":"Reads and comments on every draft","require_two_factor":true}'
```

### `DELETE /roles/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: Deleted, and the caller held the role: a new access token and a new refresh token (cookie or answer) for this session; every other session of the caller is signed out. When renewing this session failed, `{"session": "ended"}`: sign in again. When the delete is saved but rebuilding the database policies fails, the error answer has `saved: true` and, when the caller held the role, the renewed session as its `session` member. Holds: object with `data` ([RenewedOrEnded](#renewedorended))
* `204`: Deleted; every member of the role is signed out

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such role
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/roles/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

### `PUT /roles/{id}/access-policies/{policy}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | The id or key of the role. |
| `policy` | path | text | yes | The id of the access policy. |

**Answers**

* `200`: The role with the access policy attached, also when it was before. Holds: object with `data` ([Role](#role))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such role or no such access policy
* `422`: The public role, the signed-in role and the Administrator role take no access policy
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PUT https://cms.example.com/roles/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/access-policies/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

### `DELETE /roles/{id}/access-policies/{policy}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | The id or key of the role. |
| `policy` | path | text | yes | The id of the access policy. |

**Answers**

* `204`: The role does not have the access policy, also when it had not before

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: No such role or no such access policy
* `422`: The public role, the signed-in role and the Administrator role take no access policy
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/roles/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/access-policies/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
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

### AccessPolicyChange

`PATCH /access-policies/{id}`: what changes; what is left out stays.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `description` | text or `null` | no |  |
| `name` | text or `null` | no |  |

### AccessToken

The tokens a sign-in, a refresh or a password change answers with. A client that keeps its refresh token in a cookie does not get it in the answer.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `access_token` | text | yes |  |
| `expires` | whole number | yes | Seconds until it ends. |
| `refresh_token` | text or `null` | no |  |

### Ended

`"ended"`: the change is saved, renewing the caller's session failed, and they sign in again.

It is: one of `ended`.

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

### GrantBody

`POST /permissions`: role (an access policy by its id too; default anon), collection, privilege, effect (default allow), columns, presets.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `collection` | text | no |  |
| `columns` | list of text or `null` | no |  |
| `effect` | text | no |  |
| `presets` | object or `null` | no | The fields the server fills in when a write leaves them out, each with its value: a fixed one, `{"_fn": "auth.uid"}` or `{"_fn": "now"}`. Only for a grant that allows `insert` or `update` on a collection, at most 50. Left out: the grant that is replaced keeps its presets; `null` or `{}`: it has none. |
| `privilege` | text | no |  |
| `role` | text | no | The role (its id or key) or the access policy (its id) that holds the grant. |

### NewAccessPolicy

`POST /access-policies`: a new access policy, with no permissions.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `description` | text | no |  |
| `name` | text | yes |  |

### NewRoleBody

`POST /roles`

| Member | Type | Required | Meaning |
|---|---|---|---|
| `admin_access` | `true` or `false` or `null` | no | "May use the admin": left out, it is on. |
| `based_on` | text or `null` | no | The id or key of the role the new role is based on, whose permissions its members have too; left out or null: none. |
| `description` | text | no |  |
| `ip_allow` | list of text or `null` | no | The networks (`203.0.113.0/24`) or single addresses its people and tokens may come from, at most 100; left out, any address. |
| `name` | text | no |  |

### Policy

One row policy: which rows of a collection a role or an access policy sees or may write. `using` and `check` are filter documents (the filter language of `/items`, which has no fixed keys), or none.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `check` | any value | no | What new or changed rows must satisfy. |
| `collection` | text | yes |  |
| `id` | whole number | yes |  |
| `name` | text | yes |  |
| `privilege` | text | yes |  |
| `role` | text | yes | The id of the role or of the access policy the rule belongs to. |
| `using` | any value | no | Which existing rows are visible or affected. |

### RenewedOrEnded

The answer of a saved change that renews the caller's session: the new tokens, or `{"session": "ended"}`.

It is: [AccessToken](#accesstoken) or [SessionEnded](#sessionended).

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

### SessionEnded

`{"session": "ended"}`: the answer of a saved change whose renewal of the caller's session failed.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `session` | [Ended](#ended) | yes |  |

