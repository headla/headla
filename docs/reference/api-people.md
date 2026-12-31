# API: People

Generated from the OpenAPI document (`crates/api/tests/openapi.golden.json`) and the examples in `crates/arch/api-examples/people.json`: do not edit by hand.
Run `cargo test -p headla-arch --test api_reference -- --ignored bless` after changing either.

The people of the project, their invites, preferences and sessions. The token, the errors and every other part are in [api.md](api.md).

## Routes

### `GET /users`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `sort` | query | text | no | The fields to sort by, at most 20, separated by commas; a leading `-` sorts newest or largest first. |
| `limit` | query | whole number | no | How many entries to answer with, at most 10,000 (the server can set another number); a larger number is a 400. `GET /jobs` and the versions of an item or a file answer 200 at most, whatever larger number is asked for. -1 and 0 are read by each route in its own way: `GET /activity`, `GET /users` and `GET /roles` answer every entry for -1 (a 400 when there are more than an answer holds) and none for 0, `GET /jobs` answers 25 (its default) for both, and the versions of an item answer 1 entry for both. Left out, `GET /users` and `GET /roles` answer every entry as for -1, the others a page. At least -1. |
| `offset` | query | whole number | no | How many entries to skip. At least 0. |
| `page` | query | whole number | no | The page of `limit` entries to answer with; pages count from 1; 0 is read as 1. `GET /users` and `GET /roles` have no default `limit`: there a `page` without a `limit` is a 400, and so is one with a `limit` of -1. At least 0. |

**Answers**

* `200`: Every user (a page of them with `limit`), each with the fields the caller may read (a grant to read people can be limited to some fields; the others are left out). A sort or filter by a hidden field is refused. Holds: object with `data` (list of [User](#user))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/users \
  -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'sort=last_name'
```

### `POST /users`

**Body** (`application/json`): [NewUser](#newuser)

**Answers**

* `200`: The new user. Holds: object with `data` ([User](#user))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/users \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "email": "grace@example.com",
  "password": "a long sentence of your own",
  "first_name": "Grace",
  "last_name": "Hopper",
  "roles": [
    "editor"
  ]
}'
```

### `POST /users/invite`

**Body** (`application/json`): [InviteBody](#invitebody)

**Answers**

* `200`: The invited user (status invited); the invite is queued by email. Holds: object with `data` ([User](#user))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `409`: Email is not set up
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/users/invite \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "email": "katherine@example.com",
  "first_name": "Katherine",
  "last_name": "Johnson",
  "roles": [
    "editor"
  ]
}'
```

### `GET /users/me`

**Answers**

* `200`: The signed-in user. Holds: object with `data` ([Me](#me))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/users/me \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /users/me`

**Body** (`application/json`): object

**Answers**

* `200`: The changed user; after a change of their own roles also `session`, new tokens for this session, or `"ended"` when renewing it failed (the change is saved; sign in again). Holds: object with `data` ([ChangedUser](#changeduser))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `409`: The person's roles changed after the request was checked: load the person again and repeat it; or the change takes away the last active administrator
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/users/me \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"first_name":"Ada"}'
```

### `GET /users/me/abilities`

**Answers**

* `200`: What the signed-in person may do: the privileges they hold on each collection and system resource, and the most entries one answer of this server holds (`max_limit`). Holds: object with `data` ([Abilities](#abilities))

**Errors**

* `401`: The token is not valid or ran out
* `403`: Not signed in
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/users/me/abilities \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /users/me/preferences`

**Answers**

* `200`: The theme the signed-in person chose, their custom theme, the language and the time zone they chose for the admin, the size of the text and the font. Holds: object with `data` ([Preferences](#preferences))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/users/me/preferences \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /users/me/preferences`

**Body** (`application/json`): object

**Answers**

* `200`: The saved preferences. Holds: object with `data` ([Preferences](#preferences))

**Errors**

* `400`: An unknown theme, a colour that is not #rrggbb, colours that fail the contrast minimum, a language that is not a language tag, a time zone that is not one, or a text size or font that is not listed
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/users/me/preferences \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"theme":"dark","language":"en","time_zone":"Europe/London"}'
```

### `GET /users/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: One user, with the fields the caller may read. Holds: object with `data` ([User](#user))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/users/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

### `PATCH /users/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Body** (`application/json`): object

**Answers**

* `200`: The changed user. A change of the roles signs the person out everywhere; a person who changed their own roles also gets `session`, new tokens for this session, or `"ended"` when renewing it failed (the change is saved; sign in again). Holds: object with `data` ([ChangedUser](#changeduser))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The person's roles changed after the request was checked: load the person again and repeat it; or the new email address belongs to another user; or the change takes away the last active administrator
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PATCH https://cms.example.com/users/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"roles":["author"],"status":"active"}'
```

### `DELETE /users/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `204`: Deleted

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The person's roles changed after the request was checked: load the person again and repeat it; or the change takes away the last active administrator
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/users/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

### `DELETE /users/{id}/2fa`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Body** (`application/json`, may be left out): [Proof](#proof)

**Answers**

* `204`: Two-factor sign-in is off for the person (lost device) and they are signed out everywhere; the body holds the password, or a code, of the administrator

**Errors**

* `400`: No or wrong password or code
* `401`: The token is not valid or ran out
* `403`: No update grant on users, or the caller's own account (turned off through /auth/2fa/disable)
* `404`: There is no such entry
* `409`: The person's roles changed after the request was checked: load the person again and repeat it
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/users/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/2fa \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"password":"a long sentence of your own"}'
```

### `POST /users/{id}/invite`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `204`: A new invite link was queued

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: Already accepted; or email is not set up; or the person's roles changed after the request was checked: load the person again and repeat it
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/users/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/invite \
  -H "Authorization: Bearer $TOKEN"
```

### `GET /users/{id}/sessions`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `200`: A person's sessions: device, address, created and last active. Holds: object with `data` (list of [Session](#session))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/users/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/sessions \
  -H "Authorization: Bearer $TOKEN"
```

### `DELETE /users/{id}/sessions`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |
| `return` | query | text | no | `count`: answer 200 with how many sessions ended. |

**Body** (`application/json`, may be left out): [Proof](#proof)

**Answers**

* `200`: With `return=count`: how many sessions ended (`ended`). Holds: object with `data` ([SessionsEnded](#sessionsended))
* `204`: Every session of the person is signed out. With `return=count` the answer is 200 and says how many ended (`ended`)

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The person's roles changed after the request was checked: load the person again and repeat it
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/users/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/sessions \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"password":"a long sentence of your own"}'
```

### `DELETE /users/{id}/sessions/{session}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |
| `session` | path | text | yes |  |

**Body** (`application/json`, may be left out): [Proof](#proof)

**Answers**

* `204`: Signed out

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The person's roles changed after the request was checked: load the person again and repeat it
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/users/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/sessions/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"password":"a long sentence of your own"}'
```

### `POST /users/{id}/unlock`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `204`: The account lock of the person is lifted (an account that is not locked is left as it is)

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: The person's roles changed after the request was checked: load the person again and repeat it
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/users/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77/unlock \
  -H "Authorization: Bearer $TOKEN"
```

## Shapes

### Abilities

What the signed-in person may do. A collection or resource that is not listed is one they may not use at all.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `granted` | list of [Granted](#granted) | yes |  |
| `max_limit` | whole number | yes | The most entries one answer of this server holds: the largest `limit` of a list. A longer list is read page by page. At least 0. |
| `superuser` | `true` or `false` | yes | A superuser may do everything, also on a collection made after this was read. |

### AccessToken

The tokens a sign-in, a refresh or a password change answers with. A client that keeps its refresh token in a cookie does not get it in the answer.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `access_token` | text | yes |  |
| `expires` | whole number | yes | Seconds until it ends. |
| `refresh_token` | text or `null` | no |  |

### CanManage

Which admin areas the signed-in person may manage.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `activity` | `true` or `false` | yes |  |
| `jobs` | `true` or `false` | yes |  |
| `roles` | `true` or `false` | yes |  |
| `schema` | `true` or `false` | yes |  |
| `settings` | `true` or `false` | yes |  |
| `tokens` | `true` or `false` | yes |  |
| `users` | `true` or `false` | yes |  |
| `webhooks` | `true` or `false` | yes |  |

### ChangedUser

The answer of a change of a user: the person as they are now, with the fields the caller may read; when the caller changed their own roles, also `session`: the new tokens of their session, or `"ended"` when renewing it failed. When the change is saved and reading the person again failed, only their id and `session` are there.

Every member of [User](#user), and:

| Member | Type | Required | Meaning |
|---|---|---|---|
| `session` | [TokensOrEnded](#tokensorended) | no |  |

### Ended

`"ended"`: the change is saved, renewing the caller's session failed, and they sign in again.

It is: one of `ended`.

### Granted

The privileges held on one collection or system resource (`articles`, `headla:users`).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `insert_fields` | list of text | no | The fields of a system resource a new item may be made with; left out when every field may be written. |
| `on` | text | yes |  |
| `privileges` | list of text | yes | `select`, `insert`, `update` or `delete`; never empty. |
| `read_fields` | list of text | no | The fields of a system resource a read is limited to; left out when every field may be read. |
| `update_fields` | list of text | no | The fields of a system resource a change may name; left out when every field may be written. |

### InviteBody

`POST /users/invite`

| Member | Type | Required | Meaning |
|---|---|---|---|
| `email` | text | no |  |
| `first_name` | text | no |  |
| `last_name` | text | no |  |
| `roles` | list of text | no | Default: `[]`. |

### Me

The signed-in person, as `GET /users/me` shows them: the person and what the admin should show them.

Every member of [User](#user), and:

| Member | Type | Required | Meaning |
|---|---|---|---|
| `admin_access` | `true` or `false` | yes | They may open a browser session of the admin ("May use the admin" of their roles); it does not limit the API. |
| `can_manage` | [CanManage](#canmanage) | yes |  |
| `mail_ready` | `true` or `false` | yes | Whether email can be sent now (so the admin offers invites). |
| `password_min_length` | whole number | yes | The shortest password they may choose now. At least 0. |
| `preferences` | [Preferences](#preferences) | yes |  |
| `superuser` | `true` or `false` | yes |  |
| `two_factor` | `true` or `false` | yes | Two-factor sign-in is on for them. |
| `two_factor_required` | `true` or `false` | yes | A role of theirs requires two-factor sign-in. |
| `two_factor_setup_required` | `true` or `false` | yes | It is required and not set up yet: only the setup is allowed until it is. |

### NewUser

`POST /users`: a new person with a password, or (the same shape without one) what an invite needs.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `email` | text | no |  |
| `first_name` | text | no |  |
| `last_name` | text | no |  |
| `password` | text or `null` | no |  |
| `roles` | list of text | no |  |

### Preferences

The theme the person chose: `system`, `light`, `dark` or `custom`, and the custom theme they made (a document `headla-core` reads and checks; null when there is none).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `custom_theme` | any value | yes |  |
| `font` | text | yes | The font of the text: `default` or `atkinson`. |
| `language` | text or `null` | no | The language they chose for the admin (a language tag); left out when they chose none (the language of the browser). |
| `text_size` | text | yes | The size of the text: `small`, `default`, `large` or `larger`. |
| `theme` | text | yes |  |
| `time_zone` | text or `null` | no | The time zone they chose; left out when they chose none (the project's default, else the browser's). |

### Proof

The proof of who is asking, for ending sessions: the password and, with two-factor sign-in, a code.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `code` | text | no |  |
| `password` | text | no |  |

### Session

One session of a person, as `GET /auth/sessions` and `GET /users/{id}/sessions` show it.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `created` | text | yes |  |
| `current` | `true` or `false` | yes | The session of the request that asked for the list. |
| `device` | text | yes | What the browser said it was: `Firefox on Linux`. |
| `id` | text | yes |  |
| `ip_address` | text or `null` | no |  |
| `last_active` | text | yes |  |

### SessionsEnded

The answer of ending every session of a person: how many the server ended.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `ended` | whole number | yes | At least 0. |

### TokensOrEnded

The caller's session after a saved change: the new tokens, or `"ended"`.

It is: [AccessToken](#accesstoken) or [Ended](#ended).

### User

One person, as `GET /users`, `GET /users/{id}`, and the writes of `/users` show them. A field is left out when the caller may not read it (a grant to read people can be limited to some fields); the id is always there.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `email` | text | no |  |
| `first_name` | text | no |  |
| `id` | text | yes |  |
| `last_access` | text or `null` | no | When they last signed in (null: never). |
| `last_name` | text | no |  |
| `locked_until` | text or `null` | no | When the account lock ends, while the account is locked; none when it is not. |
| `roles` | list of text | no | The ids of the roles they hold. |
| `status` | text | no | `active`, `invited`, `suspended` or `archived`. |
| `time_zone` | text or `null` | no | The time zone the person chose; none: the project's default, else their browser's. |

