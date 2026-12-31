# Data classification and protection

What Headla holds, in which class, where, how it is protected, how long it is kept and how it is
logged. It answers OWASP ASVS 5.0.0 V14.1.1 (sensitive data is identified and classified, including
data that is only encoded, such as the payload of a JWT), V14.1.2 (each class has documented
requirements: encryption, integrity, retention, logging, access) and V14.2.4 (the controls are
implemented as documented). Other pages of this folder: [logging](logging.md),
[authentication](authentication.md), [sessions and authorization](sessions-and-authorization.md).

## The classes

| Class | What it is | At rest | In transit | Retention | Logged | Access |
|---|---|---|---|---|---|---|
| **S1 Secret** | A key or a credential, or something that can be used as one: the server secret, the SMTP password, a two-factor secret, an access or refresh token, an API token, a one-time link, a recovery code, a password | Never in clear. Passwords, recovery codes: Argon2id hashes. Tokens, links, device and session identifiers: SHA-256 digests. The SMTP password, two-factor secrets and the variables of queued messages: AES-256-GCM under a key derived (HKDF) from the server secret, with a key id. The server secret itself is in the environment, or in `headla_settings.secret` when the operator set none | TLS (own listener or the proxy's; `docs/connections.md`); a one-time link only to the address it belongs to | Until used up, replaced, expired or revoked; see the table below | **Never.** Not in the server log, the activity list, an error, `{:?}` output or the jobs list | The server process only. No API answer carries one, except the secret of a new API token, shown once to the person who made it, and the two-factor secret and recovery codes shown once at set-up |
| **S2 Personal** | Data that identifies a person: email address, name, last sign-in time, IP address and user agent of sessions and activity entries, the device list | In PostgreSQL, readable by the database's operator; not encrypted by Headla | TLS, as for secrets | Until the account is deleted; the activity list keeps entries 365 days (see below) | Email and names appear in activity entries (who did what); an email that does not look like an address is never written to a log; IP addresses are in the activity list and the server log | Users: themselves, and anyone with a grant on `headla:users`. Activity: a grant on `headla:activity`. Sessions: the person and administrators |
| **C Content** | The items of the project's collections, and their before and after values in the activity list | In PostgreSQL | TLS, as for secrets | The project owner's decision; the activity list keeps the changes 365 days | The change (collection, item, who, when, the fields before and after) in the activity list; never in the server log | By grants and row policies of the roles (`docs/security/sessions-and-authorization.md`) |
| **P Public** | The project name, the language, the sign-in picture, the published content the `anon` role may read, what the API says without signing in | In PostgreSQL | TLS, as for secrets | The project owner's decision | The refused requests only | Anyone who can reach the API, signed in or not |

Data that is only encoded is classified by what it holds: the payload of an **access token** (a JWT)
holds the user id, the roles, the session id, the token version, the issuer and audience and the
times, which is S2 (personal) and is not secret from its holder, and its signature is S1. The
`Message-ID` of an email is a random identifier and is P.

## Where each kind of data is stored

Every table of the schema (`migrations/0001_initial.sql`) and what it holds. Tables of collections
(`articles`, `authors`, and the ones a project makes) are class C.

| Table | Holds | Class | Protection | Retention |
|---|---|---|---|---|
| `headla_settings` | Project name, language, sign-in picture, session timeouts, the SMTP settings and password, the project secret (when `HEADLA_SECRET` is not set), the ID of the project (also in the marker beside its files), the revision | P; the SMTP password and the project secret S1 | The SMTP password is sealed (`v2:<key id>:…`); the project secret is read only by the server and no API answer includes it; the mail server, its account and the from address are changed by an administrator only; the row is readable only with a grant on `headla:settings` | For the life of the project |
| `headla_users` | Email, names, status, last access, the password hash, the two-factor secret (sealed) and its last step, the token version | S2; hash and two-factor secret S1 | Argon2id hash; sealed two-factor secret; neither is serialised into any answer | Until the user is deleted |
| `headla_roles`, `headla_user_roles`, `headla_role_policies`, `headla_grants`, `headla_row_policies` | Roles and access policies, who has a role, which policies a role has, what each may do, row conditions | P/S2 | Changes need a grant and are logged in the activity list | For the life of the project |
| `headla_collections`, `headla_fields`, `headla_relations` | The shape of the project's content | P | Changes need a grant and are logged | For the life of the project |
| `headla_sessions` | A session: the digest of its refresh token, user, user agent, IP address, times | S1 digest, S2 | Only the SHA-256 digest of the refresh token is stored | Deleted at sign-out and when it ends; a session that timed out is removed by the nightly clean-up a day after it ended |
| `headla_spent_tokens` | The digest of a refresh token no session holds any more (replaced by a renewal or a new sign-in, or its session ended), whether it ended, and when | S1 digest | Only the SHA-256 digest; the renewal limit uses it to tell a real token from a guess for the idle timeout | Removed by the nightly clean-up a day after the longest idle timeout (31 days) |
| `headla_one_time_tokens` | The digest of an invite, reset or email-change link or of a ticket of a provider sign-in, the person, the purpose, the address an invite or a reset went to or the new address of an email change; for a provider sign-in that waits for its code, the provider and the person's subject and address there | S1 digest, S2 | Only the digest; single use; 10, 60 and 60 minutes, a ticket 5 | Used or expired links are removed by the nightly clean-up a day later |
| `headla_recovery_codes` | The Argon2id hash of each recovery code, and whether it was used | S1 | Argon2id hash with its own salt; each code works once | Until two-factor is turned off or the codes are renewed |
| `headla_devices` | A digest of the user agent of each browser a person signed in from | S2 | A digest only | Until the user is deleted |
| `headla_api_tokens` | Name, role, prefix, expiry, last use and the SHA-256 digest of an API token | S1 digest | Only the digest; the secret is shown once; revocation keeps the row | Revoked tokens stay listed |
| `headla_activity` | The log of changes: action, who, collection, item, address, request reference, the fields before and after | S2 and C | Append-only: a trigger refuses UPDATE, DELETE and TRUNCATE for everybody; the request roles have no right to change it; only `headla_forget_activity()` removes entries | 365 days by default (`HEADLA_ACTIVITY_RETENTION_DAYS`, 0 keeps for ever), removed nightly |
| `headla_outbox` | Messages and jobs waiting to be queued, with their sealed variables | S1 (sealed) | The variables of a message (one-time links) are sealed; the row goes when it is queued | Minutes |
| `headla_export_offsets` | For each sink of the log export (`file`, `webhook`) the id of the last activity entry it has taken, and under `security:<sink>` the id of the last security event | P | A number and a time; no entry text | For the life of the project |
| `headla_security_events` | The security events of the server log, one JSON object each (kind, time, event, message: request reference, address, path, status, codes; never a value that was typed) | S2 | Append-only like `headla_activity`: a trigger refuses UPDATE, DELETE and TRUNCATE for everybody; only `headla_forget_security_events()` removes rows, and only those that every sink has sent | Until every sink has sent them; stored only while the log export is on |
| `headla_revisions` | The whole row of an item after each change, who made it, when, the request, and the fields that changed | Class of the item | System table, no right for the request roles; read only through the service after the grants and row policies of the collection (the right to read and to change the item) and trimmed to the readable columns; written in the transaction of the change | The newest `HEADLA_REVISIONS_KEEP` (50) for each item, forgotten nightly; gone with the item and with the collection |
| `headla_drafts` | The unpublished fields of an item, which of them presets filled in, and who saved them | Class of the item | As `headla_revisions`; checked against the collection and the person's write grants when saved | Until published or discarded; gone with the item |
| `headla_schedules` | A change of an item set for a time: when, what (and which fields presets filled in), who set it, how it ended | P | As `headla_revisions`; run as the person who set it with their grants checked again | Kept after it ran (`done`, `failed` with the reason and the fields it speaks of, `cancelled`); gone with the item |
| `headla_processed_messages` | The ids of the messages that were sent, and for a moment of those being sent (`state`) | P | A random id only | 7 days, removed nightly |
| `headla_aliases` | The old key of a renamed collection or field, the new key and when the old one stops working | P | Written only by a rename, which needs a grant and is logged | Until `expires_at`; an ended alias is removed by the next rename |
| `headla_indexes` | The name of each index of a collection and the fields it covers | P | Changes need the schema privileges and are logged | For the life of the collection; gone with it |
| `headla_user_preferences` | A person's choice of theme, their custom theme colours, text size, font, time zone and the language of their admin | S2 | Each person reads and changes only their own row; a custom theme and a language are checked before they are stored | Until the user is deleted |
| `headla_identities` | Which sign-in provider knows a person, the subject it calls them, the address it gave, when linked and last used | S2 | Linking and unlinking need a fresh sign-in; one subject belongs to one account | Until unlinked or the user is deleted |
| `headla_auth_providers` | The settings of a sign-in provider: client id, issuer, sign-up rules and the client secret | P; the client secret S1 | The client secret is sealed (`client_secret_enc`) and never in an answer; changes need an administrator (checked for a person and for an API token) | For the life of the project |
| `headla_auth_flows` | A provider sign-in in progress: the digest of its `state`, the nonce, the PKCE verifier, the browser binding digest, the person for a link | S1 | Only digests of the `state` and of the browser binding; used once | 10 minutes; expired flows are removed when the next one starts |
| `headla_webhooks` | Name, address, collections and events of a webhook, who made it, and the key that signs its deliveries | P; the key S1 | The key is sealed (`secret_enc`) and shown once when the webhook is made; only an administrator, or a role with a grant on `headla:webhooks`, manages webhooks | Until deleted |
| `headla_webhook_deliveries` | Each attempt to deliver: the event, the collection and item id, the result, the status code and the time it took; not the receiver's answer | P | Read by an administrator, or a role with a grant on `headla:webhooks` | The newest 100 of each webhook; gone with the webhook |

Outside the tables: the **files** (`HEADLA_FILES_DIR`) hold the bytes of uploaded files, class C or P as the owner chooses, each under a random UUID that a request cannot set; who may read one is decided at every request by the grants and row policies of the collection `files`, the type that is sent is read from the bytes, and a removed file takes its bytes and resized copies with it; the **job queue** (`apalis.jobs`) holds the payload of jobs (a message's
variables are sealed; finished jobs are removed after 7 days; failed ones stay until retried), and
**Redis** holds only a cache of reads (class C and P, flushed on every write) and counters of failed
attempts keyed by a digest, never by an address or an email in clear.

## The controls, by requirement

| Requirement | Control |
|---|---|
| Secrets are never written to a log | Log fields are chosen, not dumped; every type that holds a secret prints `[redacted]`; the security events carry no token, password or submitted value |
| Secrets are not cached | Every API answer says `Cache-Control: no-store`; Redis holds no secret |
| Secrets are stored hashed or sealed | See the table |
| Sealed data can be moved to a new key | Key ids and `headla secret rotate` |
| Integrity of the audit trail | The activity list is append-only |
| Data is not sent to third parties | The admin loads nothing from another origin; the only call Headla makes by itself is the optional breached-password check (five characters of a digest) |
| Browser storage holds nothing sensitive | Layout settings only; the access token lives in memory and the refresh token is an `HttpOnly` cookie |
| Encryption in transit | TLS 1.3 and 1.2; plain connections to other machines are refused |
