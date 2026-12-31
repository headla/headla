# API reference

Generated from the OpenAPI document (`crates/api/tests/openapi.golden.json`): do not edit by hand.
Run `cargo test -p headla-arch --test api_reference -- --ignored bless` after changing the API.

The API answers JSON under the address of your server; the examples use `https://cms.example.com`. An OpenAPI document of the
same routes, for client generators, is `release/openapi.json` of each release. Filters, sorting, fields, aggregates and paging are
explained in [queries.md](../queries.md).

A query parameter with one value is given once: a second one is refused with `400` and the code `INVALID_QUERY_PARAMETER`, whatever its
value is. A list (`sort`, `fields`, `count`, `aggregate`, `rights`) may be repeated, and its values are added together.

## The token

Send the access token of `POST /auth/login`, or an API token of `POST /tokens`, as `Authorization: Bearer <token>`. In the examples it is
in the variable `TOKEN`. A request without a token gets what the public role may do, and `403` where that role has no right.

The routes of the own account (`/users/me`, `/auth/sessions`, `/auth/2fa`, `/auth/identities`, `/auth/password/change`,
`/auth/password/add`, `/auth/email/change` and the routes below them, and `/auth/{method}/enrol`) need the access token of a
signed-in person: they answer `403` to a request without a token and to an API token.

## The id of a request

Every answer has the header `x-request-id`. The activity list and the server log name the same id, so you can find what a request did.
You can give the id yourself in the header `x-request-id` of the request: 1 to 64 characters of `A-Z a-z 0-9 . _ -`. Headla ignores any
other value and makes its own id, as it does when there is none. The answer has the id that was used.

## Errors

Every error is a problem (`application/problem+json`, RFC 9457). Each route lists the statuses to expect; any other status of 400 or
more has the same shape. The codes are in [problems.md](../problems.md).

### Problem

An error answer: problem details (RFC 9457), `application/problem+json`. Match on `code`, never on `detail`.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `code` | text | yes | A stable code in `UPPER_SNAKE_CASE`. |
| `detail` | text | yes |  |
| `errors` | list of [FieldProblem](#fieldproblem) | yes | One entry per field that is not valid; empty for every other problem. |
| `instance` | text | no | The path of the request that failed. |
| `reference` | text | no | Only on a server error: the request's reference, which is also in the server log. |
| `status` | whole number | yes | At least 0. |
| `title` | text | yes |  |
| `type` | text | yes | `https://headla.com/problems/` and the code in kebab case. |

### FieldProblem

Why one field of a request is not valid.

| Member | Type | Required | Meaning |
|---|---|---|---|
| `code` | text | yes |  |
| `field` | text | yes |  |
| `message` | text | yes |  |

## Routes

### [Signing in](api-auth.md)

* [`GET /auth/2fa`](api-auth.md#get-auth2fa)
* [`POST /auth/2fa/codes`](api-auth.md#post-auth2facodes)
* [`POST /auth/2fa/disable`](api-auth.md#post-auth2fadisable)
* [`POST /auth/2fa/enable`](api-auth.md#post-auth2faenable)
* [`POST /auth/2fa/setup`](api-auth.md#post-auth2fasetup)
* [`POST /auth/email/change`](api-auth.md#post-authemailchange)
* [`POST /auth/email/confirm`](api-auth.md#post-authemailconfirm)
* [`GET /auth/identities`](api-auth.md#get-authidentities)
* [`POST /auth/identities/fresh`](api-auth.md#post-authidentitiesfresh)
* [`POST /auth/identities/link`](api-auth.md#post-authidentitieslink)
* [`POST /auth/identities/{id}/unlink`](api-auth.md#post-authidentitiesidunlink)
* [`POST /auth/login`](api-auth.md#post-authlogin)
* [`POST /auth/logout`](api-auth.md#post-authlogout)
* [`GET /auth/methods`](api-auth.md#get-authmethods)
* [`POST /auth/password/add`](api-auth.md#post-authpasswordadd)
* [`POST /auth/password/change`](api-auth.md#post-authpasswordchange)
* [`POST /auth/password/forgot`](api-auth.md#post-authpasswordforgot)
* [`POST /auth/password/set`](api-auth.md#post-authpasswordset)
* [`POST /auth/pending`](api-auth.md#post-authpending)
* [`GET /auth/providers`](api-auth.md#get-authproviders)
* [`PUT /auth/providers/{id}`](api-auth.md#put-authprovidersid)
* [`POST /auth/refresh`](api-auth.md#post-authrefresh)
* [`GET /auth/sessions`](api-auth.md#get-authsessions)
* [`DELETE /auth/sessions`](api-auth.md#delete-authsessions)
* [`DELETE /auth/sessions/{id}`](api-auth.md#delete-authsessionsid)
* [`GET /auth/{method}/callback`](api-auth.md#get-authmethodcallback)
* [`POST /auth/{method}/callback`](api-auth.md#post-authmethodcallback)
* [`POST /auth/{method}/enrol`](api-auth.md#post-authmethodenrol)
* [`POST /auth/{method}/start`](api-auth.md#post-authmethodstart)
* [`GET /setup`](api-auth.md#get-setup)
* [`POST /setup`](api-auth.md#post-setup)
* [`GET /tokens`](api-auth.md#get-tokens)
* [`POST /tokens`](api-auth.md#post-tokens)
* [`DELETE /tokens/{id}`](api-auth.md#delete-tokensid)

### [Items](api-items.md)

* [`GET /export/{collection}`](api-items.md#get-exportcollection)
* [`GET /items/{collection}`](api-items.md#get-itemscollection)
* [`POST /items/{collection}`](api-items.md#post-itemscollection)
* [`PATCH /items/{collection}`](api-items.md#patch-itemscollection)
* [`DELETE /items/{collection}`](api-items.md#delete-itemscollection)
* [`GET /items/{collection}/{id}`](api-items.md#get-itemscollectionid)
* [`PATCH /items/{collection}/{id}`](api-items.md#patch-itemscollectionid)
* [`DELETE /items/{collection}/{id}`](api-items.md#delete-itemscollectionid)
* [`GET /items/{collection}/{id}/draft`](api-items.md#get-itemscollectioniddraft)
* [`PATCH /items/{collection}/{id}/draft`](api-items.md#patch-itemscollectioniddraft)
* [`DELETE /items/{collection}/{id}/draft`](api-items.md#delete-itemscollectioniddraft)
* [`POST /items/{collection}/{id}/publish`](api-items.md#post-itemscollectionidpublish)
* [`GET /items/{collection}/{id}/revisions`](api-items.md#get-itemscollectionidrevisions)
* [`GET /items/{collection}/{id}/revisions/{version}`](api-items.md#get-itemscollectionidrevisionsversion)
* [`POST /items/{collection}/{id}/revisions/{version}/restore`](api-items.md#post-itemscollectionidrevisionsversionrestore)
* [`GET /items/{collection}/{id}/schedules`](api-items.md#get-itemscollectionidschedules)
* [`POST /items/{collection}/{id}/schedules`](api-items.md#post-itemscollectionidschedules)
* [`DELETE /items/{collection}/{id}/schedules/{schedule}`](api-items.md#delete-itemscollectionidschedulesschedule)
* [`GET /search`](api-items.md#get-search)

### [Files](api-files.md)

* [`GET /assets/{id}`](api-files.md#get-assetsid)
* [`GET /files`](api-files.md#get-files)
* [`POST /files`](api-files.md#post-files)
* [`GET /files/export`](api-files.md#get-filesexport)
* [`GET /files/{id}`](api-files.md#get-filesid)
* [`PATCH /files/{id}`](api-files.md#patch-filesid)
* [`DELETE /files/{id}`](api-files.md#delete-filesid)
* [`GET /files/{id}/draft`](api-files.md#get-filesiddraft)
* [`PATCH /files/{id}/draft`](api-files.md#patch-filesiddraft)
* [`DELETE /files/{id}/draft`](api-files.md#delete-filesiddraft)
* [`POST /files/{id}/publish`](api-files.md#post-filesidpublish)
* [`GET /files/{id}/revisions`](api-files.md#get-filesidrevisions)
* [`GET /files/{id}/revisions/{version}`](api-files.md#get-filesidrevisionsversion)
* [`POST /files/{id}/revisions/{version}/restore`](api-files.md#post-filesidrevisionsversionrestore)
* [`GET /files/{id}/schedules`](api-files.md#get-filesidschedules)
* [`POST /files/{id}/schedules`](api-files.md#post-filesidschedules)
* [`DELETE /files/{id}/schedules/{schedule}`](api-files.md#delete-filesidschedulesschedule)

### [Data model](api-model.md)

* [`GET /collections`](api-model.md#get-collections)
* [`POST /collections`](api-model.md#post-collections)
* [`PUT /collections`](api-model.md#put-collections)
* [`GET /collections/{collection}`](api-model.md#get-collectionscollection)
* [`PATCH /collections/{collection}`](api-model.md#patch-collectionscollection)
* [`DELETE /collections/{collection}`](api-model.md#delete-collectionscollection)
* [`POST /collections/{collection}/rename`](api-model.md#post-collectionscollectionrename)
* [`GET /fields`](api-model.md#get-fields)
* [`GET /fields/{collection}`](api-model.md#get-fieldscollection)
* [`POST /fields/{collection}`](api-model.md#post-fieldscollection)
* [`PUT /fields/{collection}`](api-model.md#put-fieldscollection)
* [`GET /fields/{collection}/{field}`](api-model.md#get-fieldscollectionfield)
* [`PATCH /fields/{collection}/{field}`](api-model.md#patch-fieldscollectionfield)
* [`DELETE /fields/{collection}/{field}`](api-model.md#delete-fieldscollectionfield)
* [`POST /fields/{collection}/{field}/rename`](api-model.md#post-fieldscollectionfieldrename)
* [`GET /indexes/{collection}`](api-model.md#get-indexescollection)
* [`POST /indexes/{collection}`](api-model.md#post-indexescollection)
* [`DELETE /indexes/{collection}/{name}`](api-model.md#delete-indexescollectionname)
* [`GET /model/export`](api-model.md#get-modelexport)
* [`POST /model/import`](api-model.md#post-modelimport)
* [`GET /relations`](api-model.md#get-relations)
* [`POST /relations`](api-model.md#post-relations)
* [`POST /relations/convert`](api-model.md#post-relationsconvert)

### [People](api-people.md)

* [`GET /users`](api-people.md#get-users)
* [`POST /users`](api-people.md#post-users)
* [`POST /users/invite`](api-people.md#post-usersinvite)
* [`GET /users/me`](api-people.md#get-usersme)
* [`PATCH /users/me`](api-people.md#patch-usersme)
* [`GET /users/me/abilities`](api-people.md#get-usersmeabilities)
* [`GET /users/me/preferences`](api-people.md#get-usersmepreferences)
* [`PATCH /users/me/preferences`](api-people.md#patch-usersmepreferences)
* [`GET /users/{id}`](api-people.md#get-usersid)
* [`PATCH /users/{id}`](api-people.md#patch-usersid)
* [`DELETE /users/{id}`](api-people.md#delete-usersid)
* [`DELETE /users/{id}/2fa`](api-people.md#delete-usersid2fa)
* [`POST /users/{id}/invite`](api-people.md#post-usersidinvite)
* [`GET /users/{id}/sessions`](api-people.md#get-usersidsessions)
* [`DELETE /users/{id}/sessions`](api-people.md#delete-usersidsessions)
* [`DELETE /users/{id}/sessions/{session}`](api-people.md#delete-usersidsessionssession)
* [`POST /users/{id}/unlock`](api-people.md#post-usersidunlock)

### [Access](api-access.md)

* [`GET /access-policies`](api-access.md#get-access-policies)
* [`POST /access-policies`](api-access.md#post-access-policies)
* [`GET /access-policies/{id}`](api-access.md#get-access-policiesid)
* [`PATCH /access-policies/{id}`](api-access.md#patch-access-policiesid)
* [`DELETE /access-policies/{id}`](api-access.md#delete-access-policiesid)
* [`GET /permissions`](api-access.md#get-permissions)
* [`POST /permissions`](api-access.md#post-permissions)
* [`DELETE /permissions/{id}`](api-access.md#delete-permissionsid)
* [`GET /policies`](api-access.md#get-policies)
* [`POST /policies`](api-access.md#post-policies)
* [`PATCH /policies/{id}`](api-access.md#patch-policiesid)
* [`DELETE /policies/{id}`](api-access.md#delete-policiesid)
* [`GET /roles`](api-access.md#get-roles)
* [`POST /roles`](api-access.md#post-roles)
* [`GET /roles/{id}`](api-access.md#get-rolesid)
* [`PATCH /roles/{id}`](api-access.md#patch-rolesid)
* [`DELETE /roles/{id}`](api-access.md#delete-rolesid)
* [`PUT /roles/{id}/access-policies/{policy}`](api-access.md#put-rolesidaccess-policiespolicy)
* [`DELETE /roles/{id}/access-policies/{policy}`](api-access.md#delete-rolesidaccess-policiespolicy)

### [Settings and operation](api-settings.md)

* [`GET /`](api-settings.md#get-)
* [`GET /activity`](api-settings.md#get-activity)
* [`GET /jobs`](api-settings.md#get-jobs)
* [`GET /jobs/stats`](api-settings.md#get-jobsstats)
* [`GET /jobs/{id}`](api-settings.md#get-jobsid)
* [`POST /jobs/{id}/cancel`](api-settings.md#post-jobsidcancel)
* [`POST /jobs/{id}/retry`](api-settings.md#post-jobsidretry)
* [`GET /server/health`](api-settings.md#get-serverhealth)
* [`GET /server/info`](api-settings.md#get-serverinfo)
* [`GET /server/openapi`](api-settings.md#get-serveropenapi)
* [`GET /server/ping`](api-settings.md#get-serverping)
* [`GET /server/security-events`](api-settings.md#get-serversecurity-events)
* [`GET /settings`](api-settings.md#get-settings)
* [`PATCH /settings`](api-settings.md#patch-settings)
* [`POST /settings/mail/test`](api-settings.md#post-settingsmailtest)
* [`GET /webhooks`](api-settings.md#get-webhooks)
* [`POST /webhooks`](api-settings.md#post-webhooks)
* [`GET /webhooks/{id}`](api-settings.md#get-webhooksid)
* [`PATCH /webhooks/{id}`](api-settings.md#patch-webhooksid)
* [`DELETE /webhooks/{id}`](api-settings.md#delete-webhooksid)
* [`GET /webhooks/{id}/deliveries`](api-settings.md#get-webhooksiddeliveries)
* [`POST /webhooks/{id}/secret`](api-settings.md#post-webhooksidsecret)
* [`POST /webhooks/{id}/test`](api-settings.md#post-webhooksidtest)

