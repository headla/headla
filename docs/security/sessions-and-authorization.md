# Sessions and authorization

The session policy and the access rules, in one place. It answers OWASP ASVS 5.0.0 V7.1.1 and V7.1.2
(the session timeouts and the number of parallel sessions are documented and justified) and V8.1.1
(the function-level and the data-specific access rules are documented). Details of the session
machinery are in [`docs/auth-security.md`](../auth-security.md). Other pages:
[data classification](data-protection.md), [logging](logging.md), [authentication](authentication.md).

## Sessions

A sign-in makes a **session**: a refresh token (a `__Host-headla_refresh` cookie for the admin, `HttpOnly`,
`Secure`, `SameSite=Strict`; only its digest is stored) and a session id. The access token (15 minutes) names
the session and the user's token version; the server checks both on every request, so ending a session ends
its access tokens at once.

A session carries the token version of its person, and a refresh token renews only while that version is still
the person's current one. Raising the version therefore ends every session of the person in the same
transaction as the change that raised it. Deleting a role raises the version of each of its members in the
delete's own transaction, deny roles included: their sessions end, and a step after the delete that
fails (the rebuild of the database policies) cannot undo that. An administrator who deletes a role they hold
gets a new access token and a new refresh token for the session that made the change (`DELETE /roles/{id}`
answers `200` instead of `204`); their other sessions end.

A renewal uses the refresh token last. It reads the account and the roles, signs the new access token, and then replaces the token
in one statement that checks the session, its token version and the account again. So a database fault during a renewal costs nobody their
session: the same token renews at the next try, for a browser and for an API client. A person signed out or suspended after the read
gets no new token, and the session ends in that statement. When the person's own change kept the session at a new version meanwhile, nothing
is replaced and the renewal reads the account again.

| Rule | Value | Why |
|---|---|---|
| Idle timeout (`session_idle_hours`) | 24 hours, 1 to 720; every refresh and request counts as use | The admin edits content: a working day should not need a second sign-in |
| Absolute lifetime (`session_absolute_days`) | 30 days, 1 to 365, from the sign-in; renewing does not move it | A fresh sign-in, with a second factor, at least monthly |
| Without "Keep me signed in" (`session_unremembered_hours`) | 12 hours, 1 to 168, never above the absolute days; the cookie goes when the browser closes | A shared computer |
| Access token | 15 minutes | A stolen one is short-lived |
| **Parallel sessions** | **Not limited.** Each is listed with its device, address and last use on the account page, and the person (or an administrator) can end any of them or all | A person has several devices; a cap would sign one out silently, and the list lets them see and end an unknown one |
| A new browser | The owner gets an email at the second new browser; a changed password sends one too | An unknown sign-in is noticed |

The timeouts are settings (`GET`/`PATCH /settings`, "Sign-in sessions" on the settings page) for those who
may change settings. What ends a session: sign-out, a password change (the others), an administrator's
password change or the account no longer being active, a reset link, turning two-factor on or off
(the other sessions, always), new recovery codes with "Also sign out my other sessions", and the two timeouts (the table is in `docs/auth-security.md`).

**A role change ends the person's other sessions** (OWASP ASVS 5.0.0 V7.2.4, a new session token after a change
of privilege). A change of a person's roles raises their token version in the same transaction as the new roles, so every
session they have ends at once: their access tokens are refused and their refresh tokens no longer renew. When a person changes
their own roles, the answer carries new tokens for the session they are in (`session` in the answer of `PATCH /users/{id}` or
`PATCH /users/me`) and only their other sessions end. A change that leaves the role set as it is (a new name, or the same roles
in another order) ends nothing.

## Authorization

Authorization is decided in the service layer, never in a controller and never in the browser: a controller
reads the caller and calls a service, and the service asks the permission engine (`crates/access`) before it
touches a repository. The admin only hides what the API would refuse.

**Who is the caller.** A person with an access token, a script with an API token (which has one role), or
nobody (`anon`). A caller has one or more **roles**; every signed-in person also has `authenticated`.

**Function-level rules: grants.** A **grant** says that a role may use a **privilege** (`select`, `insert`,
`update`, `delete`) on a **resource**: a collection of the project, or one of the system resources:

| Resource | What it guards |
|---|---|
| a collection (`articles`, …) | Its items |
| `headla:users` | People: list, create, invite, change, delete, reset two-factor, end sessions; which roles they may give and which fields they may write is limited (see below) |
| `headla:roles` | Roles and access policies, their grants and row policies; update changes the permissions of every role |
| `headla:schema` | Collections, fields and relations |
| `headla:settings` | The project settings, email settings, sign-in providers and the security event counts |
| `headla:tokens` | API tokens |
| `headla:jobs` | The job list, retry and cancel |
| `headla:activity` | The activity list |
| `headla:webhooks` | Webhooks, their signing keys and deliveries |

The rules of the decision (`crates/access/src/decide.rs`): a **deny beats an allow**; nothing is allowed
that no grant allows; the built-in **Administrator** role, the only superuser role, may do everything; an unknown collection or item gives the same
`403 PERMISSION_DENIED` as one the caller may not see, whatever the key or the body of the request (it does not tell what exists), and a hidden item is `404` like
a missing one on read, update and delete. An item the caller reads but whose row policy for update or delete leaves it out is
`403`, with a reason that fits the caller (a person, an API token, a visitor; `crates/services/src/items/write/refusal.rs`), also on
the routes of its draft, its versions and its scheduled changes. Every
request that is refused is logged as `authz_fail`.

**Open to everyone** (once the project is set up; before that only the ping and the two setup routes answer). These routes ask no grant, because a
visitor needs them to sign in or because they show nothing private: `GET /`, `GET /server/ping`, `GET /server/health` (whether
PostgreSQL and Redis answer, for a load balancer or a monitor), `GET /server/info`, `GET /server/openapi`, `GET /settings` (only
the public settings; the others need `headla:settings`), `GET /setup`, `GET /auth/methods`, `POST /auth/login`,
`POST /auth/{method}/start`, `GET /auth/{method}/callback`, `POST /auth/{method}/callback` (for a sign-in method that is answered with
a form; there is none now, so everyone gets `404`), `POST /auth/pending`, `POST /auth/refresh`, `POST /auth/logout`,
`POST /auth/password/forgot`, `POST /auth/password/set`, `POST /auth/email/confirm` and `POST /setup` (it makes the first administrator,
so it is open until the project is set up; from then on it refuses everyone with `409`; a page of another website, and a browser at a host name that is not surely the server's own, are always refused with `403`). A ticket, token or password in the request is
checked, not who asks. The list holds every route whose description in the OpenAPI document names no sign-in. The files of the web admin (the address /admin and all below it) are public too and hold no data of the project.

**Another person's object looks like a missing one.** A route that names an object in its path or body gives the same answer for an object the
caller may not reach and for an ID that does not exist, to a person and to an API token, and changes nothing. For an area the caller holds no
right to (people, roles, the model, tokens, jobs, webhooks), every ID is refused alike.

**A write links only to an item the caller may read**. The keys a request puts into link columns are read as the caller before the
write runs (`crates/services/src/items/write/link_check.rs`): a hidden item and a missing one get the same `400 UNKNOWN_REFERENCE`, and nothing is
saved. A link the item has already is left alone.

**Signing in never takes rights away**. A signed-in caller may do at least what the public may read, unless a deny
of their own role says otherwise. Every signed-in person and every API token holds the grants of the public role (`anon`), its
row policies and column lists included, in the checks of the server (`crates/access/src/enforcer.rs`) and in the claims
PostgreSQL reads (`Caller::claims`). Only the grants come along: the public role is never one of the caller's roles, so its
settings, such as requiring two-factor sign-in, reach no one who signs in. The public role cannot hold a deny:
`POST /permissions` refuses one with `400`, and the admin's Access table does not offer Blocked for it. A deny stored on it before
no longer applies: the table shows it greyed as "Not applied", and its tooltip says it no longer applies.

**An access policy** holds grants, denies, column lists and row policies like a role, stored under its own id.
It has no members. While it is attached to no role, no role is linked to it and no caller's claims name it, so whatever it holds, it
lets nobody in and refuses nobody.

**A policy attached to a role** (table `headla_role_policies`). The members of the role, its API tokens, and the members of
every role based on it hold the policy's grants, column lists and row policies. Allows add up, and a deny in any attached policy wins
over every allow. `Snapshot::held` (`crates/core/src/model/held.rs`) is the one function that says which policies a caller holds; the
permission engine, the column lists and the claims for PostgreSQL follow it, so an attached or detached policy counts from the next
request on. The built-in roles and the Administrator role take no policy. A link planted in the database whose sides are not a role and a
policy is dropped when it is loaded, and again by that function, so it can never make a member an administrator.
`PUT` and `DELETE /roles/{id}/access-policies/{policy}` attach a policy and detach it. They need `update` on `headla:roles`, as a
grant does, and refuse the built-in roles and the Administrator role with `422`. Each change is an entry of the role in the activity log.
A policy that is attached to a role cannot be deleted (`409`, with the names of the roles): with it a deny would go, and everyone who holds
it would silently gain access. The delete holds the policy's row while it looks, so a role that gets the policy at the same moment counts.

**A role based on another role**. The members of a role, and its API tokens, hold the grants, column lists and row
policies of the role it is based on, of the base of that role and so on. Allows add up, and a deny on any of these roles wins. The
direction is one way: the members of the base gain nothing. The limits that guard those grants come along too (below);
the base's name and its switch "May use the admin" do not. Holding the grants of a base is not holding the role, so nobody may give
it to a person or make a token for it because of that. The Administrator role and the built-in roles are never a base and have none. The one function that reads the
chain is `Snapshot::base_chain` (`crates/core/src/model/held.rs`), which ends at a loop. The roles it finds are in `Caller::held`,
which the column lists and the claims for PostgreSQL read (`auth.roles()` and `auth.read_roles()`), and are links of the permission
engine, so a changed base counts from the next request on, without a new sign-in. A base is set with `based_on` of `POST /roles` and
`PATCH /roles/{id}`, which needs `update` on `headla:roles`, as a grant does, also for a new role. `check_base`
(`crates/access/src/rules/based_on.rs`) refuses a loop and any base from or to the public role, the signed-in role and the Administrator
role, so a base never reaches administrator rights. A role that is a base cannot be deleted. The activity log keeps the base before and after.

**The limits of a base role bind the roles based on it**. Otherwise a role based on "Finance" would hold the grants of
"Finance" without what guards them. When any role in the base chain of one of a person's roles requires two-factor sign-in, that
person must use it: until it is set up only the setup answers, and it cannot be turned off. When any role in that chain has a list
of networks, the list binds the person, and the API tokens of the based role, too; the strictest list still wins. The direction is
one way: a limit of the based role does not bind the members of the base. In a loop planted in the database, a limit of any
role binds the members of all of them. Which roles count is written once, in
`crates/access/src/rules/limits.rs`; both rules read it.

**Data-specific rules.** A grant may name **columns** (a person sees and writes only those; a field outside
the list is refused on write and left out on read). Of the system resources `headla:settings` and `headla:users` have field rules:
`POST /permissions` refuses a column list on any other with `400`, since nothing would enforce it, and refuses a name that is
not a field of the area; a list stored before this rule is left as it is. The list counts for reading and changing settings, the
only two things done to them, so one on `insert` or `delete` is refused too. A grant limited to some settings reaches nothing the area
guards beside them: the sign-in providers and the security event counts need a grant without a list, and a test email needs every email
setting in it (`crates/access/src/areas.rs`).

**Which fields of people a caller reads.** A grant to read people can be limited to `email`, `first_name`, `last_name`, `roles`,
`status`, `last_access`, `time_zone` and `locked_until`, so editors can pick a person by name and not see an
address. `UserService` takes the other values out of the record before it answers (`crates/services/src/users/seen.rs`), so every
route that shows a person follows: the list, one person, and the answer of a change, which also shows nothing but the id to a
caller who may change people and not read them. The `id` is always there. A sort or filter of `GET /users` by a hidden field is
refused with `403`; the list has no search of its own, and the search boxes of the admin look only at what was answered. A person
reads their own record in full (`GET /users/me`). Where a person is signed in (`GET /users/{id}/sessions`) is no field of theirs,
so it needs the grant without a list. `GET /users/me/abilities` says which fields a limited read has (`read_fields`), and the
admin draws no column or box for the others. No other service reads a full record past `UserService`,
except the code that proves who someone is. People are not stored
in a collection table, so no database policy takes part.

**Which fields of people a user manager writes**. A list on `insert` or `update` of `headla:users` names `email`,
`first_name`, `last_name`, `roles`, `status` and `password`: a help desk may change names and the status and not the roles or the
password. Creating, inviting and changing a person refuse any other field of the request with `403` and its name, before anything is
applied. The lists of several grants join, and a deny refuses the whole call. An account made with `POST /users` always sets `email` and
`password`, so the list has to name both. People still change their own name without a list, but their own `roles` and `status` need it
too: without the right, another role set or status is refused with `403` and its name, and the values as they are stay accepted. Unlocking an account, resetting two-factor sign-in, sending an invite again and ending the sessions of somebody else need the grant
without a list. People are not a collection, so no database policy takes part: the service is the enforcement
(`crates/services/src/users/fields.rs`). Deleting people has no field rules, so a list there is refused.

**Row policies.** A **row policy** adds a condition per role,
collection and privilege (for example "authors write only their own articles": `author.user_id =
auth.uid()`). A variable is refused on a field whose column cannot hold each of its values, because every read under such a rule would fail:
`auth.uid` (a UUID) fits a text or UUID field and a link to UUID or text keys, `auth.role` (the word `authenticated` or `anon`) fits text only. A stored rule
that does not fit makes no database policy, so it lets no row through, and the start of the server names it with the reason. A rule may also name the email, the first name or the last name of the signed-in person (`auth.person`):
`Db::request_tx` reads them from the people table by the `sub` claim in the statement that sets the claims, so they are never taken
from the caller, and an API token or a visitor has none and meets no such comparison. A rule on a name protects nothing: every signed-in person can change their own first and
last name at any time, without a check (`UserService::apply_own`), and so meet it at will. A rule that protects something compares the
email, which people change only with their password and a confirmation of the new address. Row policies are real PostgreSQL row-level security: a request runs in a transaction as the
database role `headla_anon` or `headla_authenticated`, with the caller's claims set, so the database
itself withholds the rows even if the Rust code asked for them. Administrators skip it. Policies are rebuilt
when grants change, in every instance (a message through Redis).

**Presets fill a field in**. An allow grant for `insert` or `update` can hold presets: fields, each with a fixed value,
`{"_fn": "auth.uid"}` (the person the write is recorded under, for an API token the one who made it) or `{"_fn": "now"}` (without an offset). When a caller
who holds the grant writes an item and leaves such a field out, the server fills it in; a field that was sent is never replaced. The
column check comes first and looks only at what was sent, so a preset may fill a field that the caller may not write, and sending
that field is still refused. If several grants name one field, the one with the lowest id counts; a grant that is changed keeps its id, and
so its place. A draft or a scheduled change keeps which fields presets filled in, and these are worked out again for the person who writes it. The filled row is then judged by the
check rules of PostgreSQL like any other, so a preset carries no row past a rule or a deny. A preset fills only a plain column: never the
key, a field Headla fills in or works out, or an item to make through a relation. Administrators hold no grants and get none.
`checked_write` (`crates/access/src/presets.rs`) is the only caller of the column check, so no write path can skip the presets. `POST /permissions` sets them
and refuses with `400` what would make a write fail or store a wrong value (`crates/access/src/rules/presets.rs`): presets on a deny, on another
privilege or on a system area, a field no preset can fill, a value the field's own check refuses, a variable that does not fit the
type, `now` where the field's earliest or latest time refuses it (a time of day is left to each write), and the signed-in person on the public role. The activity log keeps the
presets before and after each change, shown to administrators only, also in a project that has a collection of its own called `grants` from
before that name was reserved.
Someone who does not manage roles sees in `GET /permissions` only the presets of fields they may read, because a preset may fill in a
hidden field. Changing the columns of a grant keeps the presets that are stored at that moment, whatever this instance had cached; changing it to a deny drops them, and deleting a field takes its presets out of every grant.

**Columns count at every level of a query.** A `filter`, a `sort` or an `aggregate` may use only columns the person may read, and
that holds through a relation too: filtering articles by `{"author": {"email": …}}`, sorting by `author.email` or aggregating
`author.email` is refused when the person may not read `email` of authors, or may not read authors at all,
at any depth (`crates/access/src/related.rs`). Without that, a person could learn a hidden value one guess at a time. A `search` reads
the columns of the collection itself, and a nested `fields` read leaves out what the person may not read.

**What a person may not read does not exist for them** (ASVS V8.2.3). A hidden column and a missing one get the same status,
code and words, so nobody can find the names of hidden columns by asking. `check_read_columns` (`crates/access/src/columns.rs`) gives both
answers, with the words of `crates/core/src/items/unknown.rs`, which the database layer says too. A write names a refused column (`403`)
only to a person who may read it. The log keeps the real reason (`authz_fail` with `reason`). The answers are in
[problems.md](../problems.md), "A field the caller may not read".

The same holds for the old key of a renamed field or collection while it still works: it is read as the new key only for a
caller who may use what it names (`Access::may_name`, `crates/access/src/named.rs`). For anyone else it stays as it was sent, so no answer
gives the new name or the `Deprecation` and `Sunset` headers. Every request is counted for the rate limit, and refused when it is over the limit, before
the old keys, its token or its body are read. A right to change the model or to write a field opens the old key only to the request that makes that change;
a `PATCH` of a single-item collection that has no item yet makes it, so it needs the right to fill the field in.
What a caller may use comes from the same read of the model as the old keys. When that read fails, it is made
once more, except when it was ended at the time limit or failed after a wait of a second or more. When no read works, every caller gets the same error for every key, a person who
is not signed in too, so the error tells nobody which key means something. Only a request that is refused before that, for its token, by the rate limit or because the person still has to set up two-factor
sign-in, is told that instead.

A value can be refused in a field that the person did not name, such as a needed field that is hidden from them. Every write of
an item passes its refusal through `only_known` (`crates/access/src/known.rs`): it leaves out the fields the person may neither read nor
write, and the log keeps them.
Values that were saved earlier (a version that is put back, a draft, a scheduled change) pass through `only_seen` too: the caller did not
send them, so a refusal names only fields they may read. A deleted field is left out of a version
that is put back; in a draft or a scheduled change it is refused and named to nobody. A caller who may have hidden fields gets the answer of a hidden one; only the log tells the two apart.

**The model shows what the person may use**. Every answer about the data model (the collections, fields and
relations routes, the model export, and the answer to every change of the model) is the caller's model view
(`crates/access/src/model_view.rs`): a collection appears when the person may read, create or update its items, and a field when
any of their grants covers its column, with `can_read`, `can_create` and `can_update` saying which. A link, title field, index or
control option never names a column or collection the person may not see, and the list of relations leaves out a link whose
target is hidden. There are two exceptions. A person who may read the whole model (`headla:schema` select) sees every field, also one no
grant of theirs covers, with the rights their grants give (often none). A person who changes the model gets the collection
they changed even when they may not read it, with the field they just added (they chose its key); no other field they may not
see is in that answer. A change, rename or new order that names a field they may not see goes through, and the answer leaves that
field out (a change of the field itself answers `204` with no body).

**Superuser is not a setting**. Only the built-in Administrator role is a superuser: the first-run setup makes it
(`crates/db/src/repositories/auth/setup.rs`), no field of the API sets the flag (a role body that names `is_superuser` is
`400`), and no other code writes it. The Administrator role keeps its key and
cannot be deleted; other roles get their rights only through grants, and a person becomes an administrator by being added to
the Administrator role.

**Giving a role needs the right to that role**. The right to change people (`headla:users`) alone does not give a
person every role. When a caller creates, changes or invites a person, each role the request gives or takes away is checked before
anything is written (`check_roles` in `crates/services/src/users/membership.rs`):

- only an administrator gives or takes the Administrator role;
- anyone else gives or takes a role only when they hold it themselves, or also may change roles (`headla:roles` update).

Taking a role away follows the same rule, because a role can hold a deny and losing it widens access. Roles the request leaves as they
are need no right, so a user manager can still change the name of a person whose roles they do not hold. An API token holds its one role.
The refusal is `403 PERMISSION_DENIED`, names the role, and is logged as `authz_fail`. People keep the roles they have.

The rights are checked against the roles the person had when the request read them, so the save holds only for those roles. The transaction of the change locks the person's row and reads their roles again (`still_as_checked` in
`crates/db/src/repositories/users/role_change.rs`); when another request changed them since, nothing is saved and the answer is
`409 STATE_CONFLICT`, which names no field. A request that leaves the roles as they are writes no roles, so it never brings back a role
that was taken away at the same moment.

**The roles privilege is a strong one.** `headla:roles` update allows changing the permissions of every role, the caller's own roles
included: its grants, column lists and row policies. A person who holds it can therefore reach everything that a grant can give, so give
it only to people who may decide about all access. It does not allow giving or taking the Administrator role.

**Only an administrator changes an administrator's account**. The right to change people (`headla:users`) does not reach
the account of a person who holds the Administrator role, also when it is one of several roles: a caller who is not an administrator
cannot set their password, change their email address or status, reset their two-factor sign-in, end their sessions, lift their
account lock, send their invite again or delete them. Otherwise that one right would be enough to set a new password for an
administrator and sign in as them. The refusal is `403 PERMISSION_DENIED`, says why, and comes before anything is written. For a new
password, address or status it also comes before the value is checked or hashed, so a weak password gets the same `403`. A
new role set is refused in the same way before its roles are looked up, so a role that does not exist gets the same `403` too. Their names can still be changed, and a request that sends the address, the status and the roles as they are changes nothing. People keep the use of their own
account page. The check is `check_account` in `crates/services/src/users/membership.rs`.

**Only an administrator changes what decides who can sign in**. The right to change the project settings does not reach:

- the sign-in providers: a provider says which verified address signs in, so whoever sets its address could name anybody's;
- the mail server, its account and the from address: password reset links and invites go through them.

`crates/core/src/settings/changers.rs` says for every setting who changes it and why. A request that would change one of these from a caller who
is no administrator is `403 PERMISSION_DENIED` as a whole, and nothing of it is saved. A setting sent with its present value is no change; a mail
password that is sent always is one, so nobody is told whether they guessed it. An API token counts by its role. And no provider ever leads to
the account of an administrator by its email address: they sign in and link it from their account page (`crates/core/src/auth/identity.rs`).

**Who may use the admin**. Each role has a switch, "May use the admin" (`admin_access` of a role in the API), which is on for
every existing and every new role. **It does not limit the API and it protects no data**: a person who may not use the admin still
signs in to the API with the tokens in the answer, and reads and writes exactly what their grants allow. To keep someone from data,
change the grants. The switch is for people who have no business in the admin, such as the customers of a shop who sign in through the
shop's own front end.

- One own role with the switch on is enough. A person with no role of their own follows the switch of the signed-in role
  (`authenticated`). The Administrator role always may, and turning its switch off is `400` (`crates/access/src/rules/panel.rs`).
- The rule is asked where the refresh cookie of a browser is written, and that is one function (`browser_cookie` in
  `crates/api/src/auth/handlers/refresh.rs`), so it holds for a password, for every other sign-in method, for the code after a provider
  sign-in and for each renewal.
- A refused person gets `403 PERMISSION_DENIED` ("This account may not use the admin."), logged as `authz_fail`; the session just made is
  ended and no cookie is set. A provider's callback sends the browser back to the sign-in page with `sign_in_error=no_admin` instead, which
  is logged as `authz_fail` too, and the server log says `panel_refused`.
- When the roles cannot be read (the database is away for a moment), nobody gets a cookie, and nobody is signed out for it: a
  sign-in ends the session it made (when that fails too, the server log says `sign_in_not_ended`, and the session runs out by itself). A
  renewal asks, and reads the account and the roles for the new access token, before it replaces the refresh token, so the browser keeps a
  cookie that works and tries again. Only an ended session or a refusal removes the cookie. After a change of the own account the question
  is asked twice; without an answer the change is saved, the session is ended and the answer says so.
- A renewal checks the address list of the person's roles first (below). From an address outside it the renewal is refused, and
  the session, the cookie and the token stay, also for a person whose switch went off.
- Turning the switch off ends an open browser session at its next renewal, so at most 15 minutes later (the life of an access token). To
  end it at once, sign the person out.
- When a person changes their own password or second factor after the switch went off, the change is saved and their browser session ends.

`GET /users/me` says it as `admin_access`.

**Changing what a person signs in with needs the right to their roles**. Otherwise a caller could set a new password for a
person who holds a role the caller may not give, and sign in as them. For another person who is no administrator, these four need the
right to every role that person holds, the same right that giving the role asks for (hold it, or `headla:roles` update):

- setting a new password;
- changing the email address;
- turning their two-factor sign-in off;
- sending their invite again.

The refusal is `403 PERMISSION_DENIED`, names the first role the caller has no right to and both ways to that right, and comes before
anything is written. The page of the person disables these four controls, each with a reason beside it that names both ways.
Changing the person's name, suspending them, ending their sessions, lifting their account lock and deleting them give the caller no way in, so
they need no right to the roles. People change their own password, address and two-factor sign-in on their account page as before. Both
rules read one decision (`first_without_right` in `crates/services/src/users/membership.rs`); the check is `check_sign_in` there.

**Rules that protect the rules.** There is always at least one active administrator who can sign in: deleting the last one,
taking them out of the Administrator role, suspending, archiving or drafting them is `409 STATE_CONFLICT`
(`crates/db/src/repositories/access/administrators.rs`); a refused change of a person names its field in `errors` (`status`
or `roles`), so a client can tell this refusal from any other conflict. A role an earlier build made a superuser loses the
flag each time Headla starts (`crates/db/src/repositories/auth/setup.rs`). The check runs in the transaction of the change, after the
Administrator role's row is locked, so two requests at once cannot each remove one of the last two; unlinking a sign-in
method never removes the last one (`crates/core/src/auth/identity.rs`). A role
that a person holds, or that one of their roles is based on, cannot be made to require two-factor sign-in by that person before they
have it themselves, nor can a base that requires it be given to a role they hold; a person cannot change their own roles or status without a grant; changes to roles, grants and policies are in
the activity list and go through the same checks as any change.

**A role can be limited to networks**. A role can hold a list of networks (`ip_allow` of `headla_roles`): entries such
as 203.0.113.0/24, 2001:db8::/32 or one address. A caller is refused when one of their own roles, or a role one of these is based
on, has a list that does not hold their address:

- an empty list, which every role starts with, allows any address;
- the strictest wins: with several roles, every role that has a list must hold the address;
- when a list applies and the address is not known, the caller is refused;
- an entry that cannot be read matches nothing, so a list of only such entries refuses everyone;
- lists on the public role (`anon`) and the signed-in role (`authenticated`) are ignored;
- administrators are checked like everyone else, and an API token by the list of its role and of the roles that one is based on. A token of a
  person whose other roles have a list or a block that its role lacks is not made, and refused when they get such a role later. A list
  whose networks all lie inside those of the other role counts as the same limit, and a block on the signed-in role counts too.

The one check (`crates/services/src/auth/network.rs`; the rule is `crates/access/src/rules/address.rs`) runs for every request with an
access token or an API token, at the end of every sign-in before a session is made, before a sign-in with a provider makes an
account (by the list of the role that new people get), and at a renewal before the refresh token is
looked up further: the session stays, and renews again from an address the role allows. A sign-in with a provider links the provider to
an account by a verified address, and records the use of a linked one, only after this check at its end. With two-factor
sign-in on, the check comes after the code, so the answer before the code is the same from every address and does not show that a role
has a list. The ticket that waits for the code carries the link; it is refused when the account no longer has that verified address, when a provider
that was linked is unlinked meanwhile, and when the account is not active any more. The refusal is `403 PERMISSION_DENIED` with a reason
that does not say what the list holds. It is logged as `authz_fail`, also when a sign-in with a provider sends the browser back to the
admin, and a second line (`role_address_refused`) names the person or the token. The check comes before the grants and only
refuses: the grants, the denies and the row policies count as before. A refused request is no use: it does not keep the session from
ending when it is idle, and it does not change when the API token or the linked provider was last used. Signing out and asking for a password link work from anywhere,
since neither gives access.

`POST /roles` and `PATCH /roles/{id}` set the list (`ip_allow`) with the same `headla:roles` privilege as every other change of
a role; an empty list clears it, and `GET /roles` shows it. Entries are saved in their normal form (203.0.113.7 becomes 203.0.113.7/32,
203.0.113.9/24 becomes 203.0.113.0/24), without repeats. The check is `check_list` in `crates/access/src/rules/address.rs`; a refusal is a
`400` that names `ip_allow`:

- an entry that is not a network or an address, which the message names;
- more than 100 entries;
- a list on the public role or the signed-in role, where it would be ignored;
- a list that does not hold the present address of the caller when the caller holds the role or one based on it, so nobody locks
  themselves out with one save. It does not protect other people of the role, nor the caller when their address changes later.

In the same way a role the caller holds, or one of theirs is based on, does not get a base (`based_on`) whose list, or that of a role the
base is based on, does not hold their present address: a `400` that names `based_on`.

The activity entry of the change holds the list before and after, and that of a changed base the base; both are read in the transaction of
the change, so two changes at once each log what they replaced. A change that does not name the list never writes it, so a rename made
from an older copy of the role does not bring back a list that was cleared.

*The address is only as good as the trusted-proxy setting.* It is the address of the connection, or, when the connection comes from
a proxy of `HEADLA_TRUSTED_PROXIES`, the client that proxy reports ("The client address behind a reverse proxy" in
[`docs/auth-security.md`](../auth-security.md)). Behind a proxy that is not listed every caller has the proxy's address: a list then
refuses everyone, or, when it holds the proxy, lets everyone in. Set the proxies before a list.

*When everyone is locked out*, clear the list in the database, with the schema of the project as the `search_path`:

```sql
UPDATE headla_roles SET ip_allow = '{}' WHERE key = 'administrator';
```

Without `WHERE` it clears the list of every role. No restart is needed. With Redis the server keeps its copy of the roles for up to
5 minutes, so the change can take that long.

**What the admin shows.** After sign-in the admin reads `GET /users/me/abilities` once (and again when the data model is
read again): the privileges the person holds on every collection and system resource, made by the same decision as every check
above (`Access::abilities`, `crates/access/src/abilities.rs`). Every page of the admin says what it needs (`Screen::needs`);
the sidebar and the Settings hub leave out the pages the person may not use, an address of such a page shows "You don't have
access to this page" in place of the page, naming it. This is for clarity only: the server refuses the same calls on its own.
The content pages follow the same list (`admin/src/app/state/rights.rs`): "New" needs `insert`; Save, Discard,
Restore, the draft buttons, the schedule form and a cancel need `update`; Delete and the bulk delete need `delete`. The versions,
the draft and the scheduled changes are read only by a person who may change the item, as the server allows. A person who may only read a collection sees
its items with every field disabled and a short notice, and the save shortcut does nothing for them.
The settings pages follow the same rule: on roles, users, API tokens and the data model, New needs `insert` on the
page's resource (`headla:roles`, `headla:users`, `headla:tokens`, `headla:schema`), every Save, switch, rename, move and level menu
needs `update`, and every Delete, revoke and the selection of a list need `delete`. Adding or removing the members of a role, signing
a person's devices out and resetting their two-factor sign-in need `update` on `headla:users`, as the server asks. A person who may
only read a page sees it with its fields disabled and a short notice, and every tab still switches.
The pages of people ask for the roles only when the person may read roles too: without that right the list has no Role column, the page
of a person no Roles tab and the panel no line of roles, and only the server says that an account is an administrator's.
