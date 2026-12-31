# API: Signing in

Generated from the OpenAPI document (`crates/api/tests/openapi.golden.json`) and the examples in `crates/arch/api-examples/auth.json`: do not edit by hand.
Run `cargo test -p headla-arch --test api_reference -- --ignored bless` after changing either.

Sessions, passwords, two-factor sign-in, sign-in providers, API tokens and the first-run setup. The rules behind them are in [auth-security.md](../auth-security.md) and [sign-in-providers.md](../sign-in-providers.md). The token, the errors and every other part are in [api.md](api.md).

## Routes

### `GET /auth/2fa`

**Answers**

* `200`: Whether two-factor sign-in is on or required. Holds: object with `data` ([TwoFactorStatus](#twofactorstatus))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/auth/2fa \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /auth/2fa/codes`

**Body** (`application/json`): [Reauth](#reauth)

**Answers**

* `200`: Ten new recovery codes, shown once; the old ones stop working; a new refresh token (cookie or answer). Holds: object with `data` ([RecoveryCodes](#recoverycodes))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/2fa/codes \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"password":"a long sentence of your own","code":"123456"}'
```

### `POST /auth/2fa/disable`

**Body** (`application/json`): [Proof](#proof)

**Answers**

* `200`: Two-factor sign-in is off; every other session of the person is signed out, and this one gets a new access token and a new refresh token (cookie or answer). When renewing this session failed, `{"session": "ended"}`: sign in again. Holds: object with `data` ([RenewedOrEnded](#renewedorended))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `409`: A role requires it
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/2fa/disable \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"password":"a long sentence of your own","code":"123456"}'
```

### `POST /auth/2fa/enable`

**Body** (`application/json`): [EnableTwoFactor](#enabletwofactor)

**Answers**

* `200`: Two-factor sign-in is on; the recovery codes, shown once. Every other session of the person is signed out, and `session` holds a new access token and a new refresh token (cookie or answer) for this one; when renewing it failed, `session` is `"ended"`: sign in again. Holds: object with `data` ([CodesAndSession](#codesandsession))

**Errors**

* `400`: The code is not right
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/2fa/enable \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"code":"123456"}'
```

### `POST /auth/2fa/setup`

**Answers**

* `200`: A new secret, its otpauth link and QR code (SVG); it does nothing until confirmed. Holds: object with `data` ([Enrollment](#enrollment))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `409`: Already on
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/2fa/setup \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /auth/email/change`

**Body** (`application/json`): [ChangeEmail](#changeemail)

**Answers**

* `200`: A confirmation link was queued for the new address and a notice for the old one; the address changes when the link is used. Holds: object with `data` ([PendingEmail](#pendingemail))

**Errors**

* `400`: Not a valid address, or a wrong password or code
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `409`: Email is not set up
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/email/change \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"new_email":"ada@example.com","password":"a long sentence of your own"}'
```

### `POST /auth/email/confirm`

Needs no token.

**Body** (`application/json`): [ConfirmEmail](#confirmemail)

**Answers**

* `200`: The address is changed. Holds: object with `data` ([EmailChanged](#emailchanged))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The link is not valid, expired or used
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/email/confirm \
  -H 'Content-Type: application/json' \
  -d '{"token":"the-token-of-the-link"}'
```

### `GET /auth/identities`

**Answers**

* `200`: How the signed-in person signs in: whether there is a password, and the linked providers. Holds: object with `data` ([SignInMethods](#signinmethods))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/auth/identities \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /auth/identities/fresh`

**Body** (`application/json`): [Fresh](#fresh)

**Answers**

* `200`: The address of a linked provider to sign in with again; the sign-in gives a ticket for a link, an unlink or a new password. Holds: object with `data` ([Redirect](#redirect))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/identities/fresh \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"provider":"google"}'
```

### `POST /auth/identities/link`

**Body** (`application/json`): [Fresh](#fresh)

**Answers**

* `200`: The address of the provider to send the person to, after they proved who they are. Holds: object with `data` ([Redirect](#redirect))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: Not proved, or the provider is not turned on
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/identities/link \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"provider":"google","password":"a long sentence of your own"}'
```

### `POST /auth/identities/{id}/unlink`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | whole number | yes | The linked provider's id. |

**Body** (`application/json`): [Fresh](#fresh)

**Answers**

* `204`: Unlinked

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `409`: That is the last way to sign in
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/identities/42/unlink \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"password":"a long sentence of your own"}'
```

### `POST /auth/login`

Needs no token.

**Body** (`application/json`): [Login](#login)

**Answers**

* `200`: An access token; the refresh token in a cookie (`session: cookie`) or in the answer. Holds: object with `data` ([AccessToken](#accesstoken))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: Incorrect email or password, or SECOND_FACTOR_REQUIRED / INVALID_SECOND_FACTOR for an account with two-factor sign-in (application/problem+json)
* `403`: With `session: cookie`: the person's roles do not let them use the admin; without it they sign in to the API (application/problem+json)
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"email":"ada@example.com","password":"a long sentence of your own"}'
```

### `POST /auth/logout`

Needs no token.

**Body** (`application/json`): [RefreshBody](#refreshbody)

**Answers**

* `204`: Signed out; for the cookie the cookie is removed and `Clear-Site-Data: "storage"` is sent

**Errors**

* `400`: The body or a query parameter is not valid
* `415`: The body is not application/json
* `429`: Too many refresh tokens that are not known from this address; a browser is still signed out: the cookie is removed and `Clear-Site-Data: "storage"` is sent (application/problem+json)

**Example**

```sh
curl -X POST https://cms.example.com/auth/logout \
  -H 'Content-Type: application/json' \
  -d '{"refresh_token":"the-refresh-token"}'
```

### `GET /auth/methods`

Needs no token.

**Answers**

* `200`: The sign-in methods: id, label, description, icon and flow (credentials, redirect, challenge or email_link). Holds: object with `data` (list of [Method](#method))

**Errors**

* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/auth/methods
```

### `POST /auth/password/add`

**Body** (`application/json`): [AddPassword](#addpassword)

**Answers**

* `204`: The password is added to the account

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `409`: The account has a password already
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/password/add \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"ticket":"the-ticket-of-the-fresh-sign-in","password":"a long sentence of your own"}'
```

### `POST /auth/password/change`

**Body** (`application/json`): [ChangePassword](#changepassword)

**Answers**

* `200`: A new access token and a new refresh token (cookie or answer) for this session; every other session is signed out. When renewing this session fails the password is still changed and the answer is `{"session": "ended"}`: sign in again. Holds: object with `data` ([RenewedOrEnded](#renewedorended))

**Errors**

* `400`: Wrong current password, or the new one does not meet the rules
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/password/change \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
  "current_password": "a long sentence of your own",
  "new_password": "another long sentence of your own"
}'
```

### `POST /auth/password/forgot`

Needs no token.

**Body** (`application/json`): [Forgot](#forgot)

**Answers**

* `202`: The same answer for every address: if an account exists, a reset link was queued. Holds: object with `data` ([Message](#message))

**Errors**

* `400`: The body or a query parameter is not valid
* `415`: The body is not application/json
* `429`: Too many requests (application/problem+json)

**Example**

```sh
curl -X POST https://cms.example.com/auth/password/forgot \
  -H 'Content-Type: application/json' \
  -d '{"email":"ada@example.com"}'
```

### `POST /auth/password/set`

Needs no token.

**Body** (`application/json`): [SetPassword](#setpassword)

**Answers**

* `204`: The password is set; sign in with it

**Errors**

* `400`: The password does not meet the rules
* `401`: The link is not valid, expired or used
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/password/set \
  -H 'Content-Type: application/json' \
  -d '{"token":"the-token-of-the-link","password":"a long sentence of your own"}'
```

### `POST /auth/pending`

Needs no token.

**Body** (`application/json`): [Pending](#pending)

**Answers**

* `200`: An access token: the code of the second factor finished a provider sign-in. Holds: object with `data` ([AccessToken](#accesstoken))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The ticket is not valid, or the code is wrong
* `403`: With the `X-Headla-CSRF` header (a browser): the person's roles do not let them use the admin; without it they sign in to the API (application/problem+json)
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/pending \
  -H 'Content-Type: application/json' \
  -d '{"ticket":"the-ticket-of-the-sign-in","otp":"123456"}'
```

### `GET /auth/providers`

**Answers**

* `200`: Every sign-in provider with what is set for it (never the client secret). Holds: object with `data` (list of [ProviderSettings](#providersettings))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not change settings, or only some of them
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/auth/providers \
  -H "Authorization: Bearer $TOKEN"
```

### `PUT /auth/providers/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | The provider's id. |

**Body** (`application/json`): [ProviderChange](#providerchange)

**Answers**

* `200`: The provider as saved. Holds: object with `data` ([ProviderSettings](#providersettings))

**Errors**

* `400`: A value is not valid, or the provider cannot be turned on yet
* `401`: The token is not valid or ran out
* `403`: The caller is no administrator
* `404`: There is no such entry
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X PUT https://cms.example.com/auth/providers/google \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"enabled":true,"client_id":"the-client-id","client_secret":"the-client-secret"}'
```

### `POST /auth/refresh`

Needs no token.

**Body** (`application/json`): [RefreshBody](#refreshbody)

**Answers**

* `200`: New tokens (the new refresh token replaces the cookie, or is in the answer for a client that sent one in the body). Holds: object with `data` ([AccessToken](#accesstoken))

**Errors**

* `400`: The body or a query parameter is not valid
* `403`: A role of the person may not be used from this address: the session and the cookie stay, and the token works again from an allowed address. Or, with the cookie, the person may no longer use the admin: the session has ended and the cookie is removed (application/problem+json)
* `415`: The body is not application/json
* `429`: Too many refresh tokens that are not known from this address; the cookie is kept (application/problem+json)

**Example**

```sh
curl -X POST https://cms.example.com/auth/refresh \
  -H 'Content-Type: application/json' \
  -d '{"refresh_token":"the-refresh-token"}'
```

### `GET /auth/sessions`

**Answers**

* `200`: The caller's sessions. Holds: object with `data` (list of [Session](#session))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/auth/sessions \
  -H "Authorization: Bearer $TOKEN"
```

### `DELETE /auth/sessions`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `return` | query | text | no | `count`: answer 200 with how many sessions ended. |

**Body** (`application/json`, may be left out): [Proof](#proof)

**Answers**

* `200`: With `return=count`: how many sessions ended (`ended`). Holds: object with `data` ([SessionsEnded](#sessionsended))
* `204`: Every session, this one too, is signed out; the body holds the password, or a code, of the person. With `return=count` the answer is 200 and says how many ended (`ended`)

**Errors**

* `400`: No or wrong password or code
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/auth/sessions \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"password":"a long sentence of your own"}'
```

### `DELETE /auth/sessions/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Body** (`application/json`, may be left out): [Proof](#proof)

**Answers**

* `204`: Signed out; the body holds the password, or a code, of the person (they authenticate again)

**Errors**

* `400`: No or wrong password or code
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/auth/sessions/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"password":"a long sentence of your own"}'
```

### `GET /auth/{method}/callback`

Needs no token.

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `method` | path | text | yes | The id of the sign-in method. |
| `code` | query | text | no | The code the provider gives for a finished sign-in; Headla trades it for the person's account. |
| `state` | query | text | no | The value Headla sent with the person when the sign-in began; it must come back unchanged. |
| `error` | query | text | no | Set by the provider instead of `code` when the person cancelled or the sign-in failed. |

**Answers**

* `200`: An access token, for a method that sends the person away and takes them back. Holds: object with `data` ([AccessToken](#accesstoken))
* `303`: A provider's sign-in is finished: the browser is sent back to the admin

**Errors**

* `400`: The body or a query parameter is not valid
* `404`: The method has no callback
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -G https://cms.example.com/auth/google/callback \
  --data-urlencode 'code=the-code-of-the-provider' \
  --data-urlencode 'state=the-state-of-the-start'
```

### `POST /auth/{method}/callback`

Needs no token.

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `method` | path | text | yes | The id of the sign-in method. |

**Body** (`application/json`): object

**Answers**

* `200`: An access token, for a method that is answered with a form. Holds: object with `data` ([AccessToken](#accesstoken))

**Errors**

* `400`: The body or a query parameter is not valid
* `404`: The method has no callback
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

No built-in sign-in method uses this route yet; the body is what the method asks for.

```sh
curl -X POST https://cms.example.com/auth/the-method/callback \
  -H 'Content-Type: application/json' \
  -d '{"otp":"123456","remember":true}'
```

### `POST /auth/{method}/enrol`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `method` | path | text | yes | The id of the sign-in method. |

**Body** (`application/json`): object

**Answers**

* `200`: The method was set up for the signed-in person. Holds: object with `data` ([Enrolled](#enrolled))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: The token is not valid or ran out
* `403`: Not signed in
* `404`: The method cannot be set up this way
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

No built-in sign-in method uses this route yet; the body is what the method asks for.

```sh
curl -X POST https://cms.example.com/auth/the-method/enrol \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{}'
```

### `POST /auth/{method}/start`

Needs no token.

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `method` | path | text | yes | The id of the sign-in method. |

**Body** (`application/json`): object

**Answers**

* `200`: An access token, as `/auth/login` answers. Holds: object with `data` ([SignedInOrSent](#signedinorsent))

**Errors**

* `400`: The body or a query parameter is not valid
* `401`: Incorrect credentials, or SECOND_FACTOR_REQUIRED / INVALID_SECOND_FACTOR (application/problem+json)
* `403`: With `session: cookie`: the person's roles do not let them use the admin; without it they sign in to the API (application/problem+json)
* `404`: There is no such method that starts with credentials
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/auth/password/start \
  -H 'Content-Type: application/json' \
  -d '{"email":"ada@example.com","password":"a long sentence of your own"}'
```

### `GET /setup`

Needs no token.

**Answers**

* `200`: Whether the project still needs its first-run setup. Holds: object with `data` ([SetupStatus](#setupstatus))

**Errors**

* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/setup
```

### `POST /setup`

Needs no token.

**Body** (`application/json`): [NewSetup](#newsetup)

**Answers**

* `200`: The first superuser exists; sign in with it. Holds: object with `data` ([SetupDone](#setupdone))

**Errors**

* `400`: Invalid name, email or password (application/problem+json)
* `403`: The request comes from a page of another website, or from a browser at a host name that is not an IP address, `localhost` or the host of `HEADLA_PUBLIC_URL` (application/problem+json)
* `409`: Setup is already done (SETUP_CLOSED)
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/setup \
  -H 'Content-Type: application/json' \
  -d '{
  "email": "ada@example.com",
  "password": "a long sentence of your own",
  "project_name": "My project"
}'
```

### `GET /tokens`

**Answers**

* `200`: Every API token, newest first, with its status and last use (never the secret). Holds: object with `data` (list of [ApiToken](#apitoken))

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl https://cms.example.com/tokens \
  -H "Authorization: Bearer $TOKEN"
```

### `POST /tokens`

**Body** (`application/json`): [NewToken](#newtoken)

**Answers**

* `201`: The new token, with its secret (shown only this once). Holds: object with `data` ([ApiToken](#apitoken))

**Errors**

* `400`: Invalid name, role or end (application/problem+json)
* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `415`: The body is not application/json
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X POST https://cms.example.com/tokens \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"name":"Website build","role":"editor","expires":"2027-12-31T23:59:59+06:30"}'
```

### `DELETE /tokens/{id}`

**Parameters**

| Name | In | Type | Required | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes |  |

**Answers**

* `204`: Revoked

**Errors**

* `401`: The token is not valid or ran out
* `403`: The caller may not do this
* `404`: There is no such entry
* `429`: Too many requests: wait the seconds of `Retry-After`

**Example**

```sh
curl -X DELETE https://cms.example.com/tokens/0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77 \
  -H "Authorization: Bearer $TOKEN"
```

## Shapes

### AccessToken

The tokens a sign-in, a refresh or a password change answers with. A client that keeps its refresh token in a cookie does not get it in the answer.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `access_token` | text | yes |  |
| `expires` | whole number | yes | Seconds until it ends. |
| `refresh_token` | text or `null` | no |  |

### AddPassword

`POST /auth/password/add`: the ticket of a sign-in with a provider and the password to add.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `password` | text | no |  |
| `ticket` | text | no |  |

### ApiToken

One API token, as `GET /tokens` lists it. The `secret` is in the answer that makes the token, once, and never in a list.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `created` | text | yes |  |
| `expires` | text (a date and time) or `null` | no | The moment the token ends, in UTC; at that moment it is already over (none: never). |
| `id` | text | yes |  |
| `last_used` | text or `null` | no |  |
| `name` | text | yes |  |
| `prefix` | text | yes | The first characters of the secret, to tell tokens apart. |
| `role` | text | yes | The role whose grants the requests of the token run under. |
| `secret` | text or `null` | no |  |
| `status` | text | yes | `active`, `expired` or `revoked`. |

### ChangeEmail

`POST /auth/email/change`: the new address, and the proof of who is asking.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `code` | text | no |  |
| `new_email` | text | no |  |
| `password` | text | no |  |

### ChangePassword

`POST /auth/password/change`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `current_password` | text | no |  |
| `new_password` | text | no |  |

### CodesAndSession

Two-factor sign-in turned on: the recovery codes, shown once, and `session`, the new tokens of the caller's session (every other session of theirs ended), or `"ended"` when renewing it failed.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `recovery_codes` | list of text | yes |  |
| `session` | [TokensOrEnded](#tokensorended) | yes |  |

### ConfirmEmail

`POST /auth/email/confirm`: the secret of the link sent to the new address.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `token` | text | no |  |

### EmailChanged

The answer of the use of the link: the new address.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `email` | text | yes |  |

### EnableTwoFactor

`POST /auth/2fa/enable`: the code of the authenticator. Turning it on signs the other sessions out in any case, so the body asks nothing about them; an `end_other_sessions` field an older client may still send is ignored.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `code` | text | no |  |

### Ended

`"ended"`: the change is saved, renewing the caller's session failed, and they sign in again.

It is: one of `ended`.

### Enrolled

`POST /auth/{method}/enrol`: the method is set up for the signed-in person.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `enrolled` | `true` or `false` | yes |  |

### Enrollment

What a person scans to set up two-factor sign-in: the secret, its `otpauth` link and the QR code (SVG).

| Member | Type | Required | Meaning |
|---|---|---|---|
| `qr_svg` | text | yes |  |
| `secret` | text | yes |  |
| `uri` | text | yes |  |

### Forgot

`POST /auth/password/forgot`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `email` | text | no |  |

### Fresh

What a person gives to prove who they are again: the password (or a code of the second factor), or the ticket a sign-in with a provider gave.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `code` | text | no |  |
| `password` | text | no |  |
| `provider` | text | no |  |
| `ticket` | text | no |  |

### Linked

One provider an account is linked to.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `created` | text | yes |  |
| `email` | text | yes |  |
| `id` | whole number | yes |  |
| `label` | text | yes |  |
| `provider` | text | yes |  |

### Login

`POST /auth/login`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `email` | text | no |  |
| `otp` | text or `null` | no | The authenticator or recovery code, for an account with two-factor sign-in. |
| `password` | text | no |  |
| `remember` | `true` or `false` or `null` | no | "Keep me signed in" (left out: yes). |
| `session` | text or `null` | no | `cookie`: the refresh token comes as an `HttpOnly` cookie, never in the answer (the web admin); left out for scripts. |

### Message

The one answer a request that must not tell whether an account exists gives.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `message` | text | yes |  |

### Method

A sign-in method, as `GET /auth/methods` lists it.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `description` | text | yes |  |
| `flow` | text | yes | `credentials`, `redirect`, `challenge` or `email_link`. |
| `icon` | text | yes |  |
| `id` | text | yes |  |
| `label` | text | yes |  |

### NewSetup

`POST /setup`: the project's name and its first superuser.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `check_breached_passwords` | `true` or `false` or `null` | no | Check new passwords against known leaks (`check_breached_passwords`); left out means off. |
| `email` | text | no |  |
| `password` | text | no |  |
| `project_name` | text | no |  |

### NewToken

`POST /tokens`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `expires` | text or `null` | no | The moment the token ends: an RFC 3339 time with seconds and an offset (`2027-12-31T23:59:59+06:30`, or `Z` for UTC), in the future. A plain day is refused. Left out or empty: never. |
| `name` | text | no |  |
| `role` | text | no |  |

### Pending

`POST /auth/pending`: the ticket of a provider sign-in that waits for the code of the second factor, and the code.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `otp` | text | no |  |
| `ticket` | text | no |  |

### PendingEmail

The answer of a request to change the email address: the address the link was sent to.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `pending_email` | text | yes |  |

### Proof

The proof of who is asking, for ending sessions: the password and, with two-factor sign-in, a code.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `code` | text | no |  |
| `password` | text | no |  |

### ProviderChange

`PUT /auth/providers/{id}`: what changes; what is left out stays. The secret is written here and never read back.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `allowed_domains` | list of text or `null` | no |  |
| `client_id` | text or `null` | no |  |
| `client_secret` | text or `null` | no |  |
| `enabled` | `true` or `false` or `null` | no |  |
| `issuer` | text or `null` | no |  |
| `signup_enabled` | `true` or `false` or `null` | no |  |
| `signup_role` | text or `null` | no |  |
| `trust_mfa` | `true` or `false` or `null` | no |  |

### ProviderSettings

A provider as an administrator sees it. The client secret is never part of it: only whether one is saved.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `allowed_domains` | list of text | yes |  |
| `client_id` | text | yes |  |
| `default_issuer` | text | yes |  |
| `enabled` | `true` or `false` | yes |  |
| `id` | text | yes |  |
| `issuer` | text | yes |  |
| `kind` | text | yes | `oidc` or `oauth`. |
| `label` | text | yes |  |
| `redirect_uri` | text | yes | The address to give the provider as the redirect address. |
| `secret_saved` | `true` or `false` | yes |  |
| `signup_enabled` | `true` or `false` | yes |  |
| `signup_role` | text | yes |  |
| `trust_mfa` | `true` or `false` | yes |  |

### Reauth

A proof with the wish to sign the person's other sessions out too (`POST /auth/2fa/codes`). `POST /auth/2fa/disable` signs them out in any case and takes the password and the code alone.

Every member of [Proof](#proof), and:

| Member | Type | Required | Meaning |
|---|---|---|---|
| `end_other_sessions` | `true` or `false` | no | Default: `false`. |

### RecoveryCodes

The recovery codes (shown once), with the new refresh token for a client that has no cookie.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `recovery_codes` | list of text | yes |  |
| `refresh_token` | text or `null` | no |  |

### Redirect

The answer of `POST /auth/{provider}/start` and of the link and re-authentication starts: where to send the person.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `redirect` | text | yes |  |

### RefreshBody

`POST /auth/refresh` and `/auth/logout`

| Member | Type | Required | Meaning |
|---|---|---|---|
| `refresh_token` | text | no |  |

### RenewedOrEnded

The answer of a saved change that renews the caller's session: the new tokens, or `{"session": "ended"}`.

It is: [AccessToken](#accesstoken) or [SessionEnded](#sessionended).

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

### SessionEnded

`{"session": "ended"}`: the answer of a saved change whose renewal of the caller's session failed.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `session` | [Ended](#ended) | yes |  |

### SessionsEnded

The answer of ending every session of a person: how many the server ended.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `ended` | whole number | yes | At least 0. |

### SetPassword

`POST /auth/password/set`: the secret of the emailed link and the password chosen.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `password` | text | no |  |
| `token` | text | no |  |

### SetupDone

The answer of `POST /setup`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `done` | `true` or `false` | yes |  |

### SetupStatus

`GET /setup`: whether the project still has no superuser, and the shortest password it will accept.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `needed` | `true` or `false` | yes |  |
| `password_min_length` | whole number | yes | At least 0. |

### SignInMethods

The ways an account signs in: whether it has a password, and the providers it is linked to.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `has_password` | `true` or `false` | yes |  |
| `providers` | list of [Linked](#linked) | yes |  |

### SignedInOrSent

The answer of a start of a sign-in: the tokens of a method that signs in at once, or the address of the provider to send the person to.

It is: [AccessToken](#accesstoken) or [Redirect](#redirect).

### TokensOrEnded

The caller's session after a saved change: the new tokens, or `"ended"`.

It is: [AccessToken](#accesstoken) or [Ended](#ended).

### TwoFactorStatus

Where a person stands with two-factor sign-in.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `enabled` | `true` or `false` | yes |  |
| `recovery_codes_left` | whole number | yes | At least 0. |
| `required` | `true` or `false` | yes | A role of theirs requires it. |

