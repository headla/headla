# Authentication pathways

Every way to prove who you are to Headla, with the controls on each. It answers OWASP ASVS 5.0.0
V6.1.3 (all authentication pathways are documented with their strength) and V6.3.4 (there are no
undocumented pathways, and the strength is consistent), and gives the support procedure that V6.4.4
asks for when a second factor is lost. The details of each control are in
[`docs/auth-security.md`](../auth-security.md). Other pages: [data classification](data-protection.md),
[logging](logging.md), [sessions and authorization](sessions-and-authorization.md).

## The pathways

| Pathway | Endpoint | What proves who | Strength and controls | Logged |
|---|---|---|---|---|
| Password sign-in | `POST /auth/login` | Email and password | Argon2id verify, one answer for an unknown email, a wrong password and a suspended account, and the same work for each. Password: 15 characters or more (12 with two-factor), not common, not made of the project name or the person's own words, optionally checked against breached passwords. Flood guard, and failure counters per address and per email with 1, 2, 4, 8, 15 minute waits, no permanent lockout | `login`, `login_failed` (with the real reason), the factors used |
| Second factor, authenticator code | `POST /auth/login` with `otp` | A 6-digit TOTP code | RFC 6238 (SHA-1, 30 seconds), only its own step is accepted and a step works once; a wrong code counts like a wrong password; the secret is sealed at rest | `login` with `password+totp`; `login_failed` |
| Second factor, recovery code | `POST /auth/login` with `otp` | One of ten recovery codes | 48 random bits, stored as Argon2id hashes, each works once, guesses are counted | `login` with `password+recovery_code` |
| Sign-in with a provider | `POST /auth/{provider}/start`, then `GET /auth/{provider}/callback` (Google, Microsoft, GitHub, any OpenID provider an administrator turned on) | The person's account at the provider | OpenID Connect code flow or OAuth 2.0 with PKCE `S256`, an unguessable `state` and `nonce` kept on the server (the digest of the state only), the flow tied to the browser by a `HttpOnly` cookie, one use, 10 minutes; the ID token is checked (signature against the provider's key set with asymmetric algorithms only, `iss`, `aud`, `exp`, `nonce`); GitHub's address counts only when it is the verified primary one. The callback sets the refresh cookie and sends the browser to the admin: no token is ever in an address. The engine then applies the same rules as for a password, including the second factor (unless the administrator trusts the provider's own `mfa`) | `login` with the provider and the factors, `identity_signed_up`, `identity_linked` |
| Linking, unlinking and adding a password | `GET /auth/identities`, `POST /auth/identities/link`, `POST /auth/identities/fresh`, `POST /auth/identities/{id}/unlink`, `POST /auth/password/add`, `POST /auth/pending` | The access token, and proof of who the person is again: the password (or a code), or a fresh sign-in with a provider the account has | A provider is linked only by the signed-in person, or when the provider says the address is verified and the account's address is verified too; an account never loses its last way to sign in; every link and unlink is told to the person by email; a ticket works once for 5 minutes | `identity_linked`, `identity_unlinked`, `password_added` |
| Generic sign-in routes | `GET /auth/methods`, `POST /auth/{method}/start`, `GET` and `POST /auth/{method}/callback`, `POST /auth/{method}/enrol` | What the method asks for (`password`, `google`, `microsoft`, `github` and `oidc` are registered) | Every method gives a proof and the engine (`crates/services/src/auth/engine.rs`) applies the same rules to it: the flood guard, one answer to every failure, a second factor after any method that does not cover it, the session. `POST /auth/{method}/start` of `password` is `POST /auth/login`, which stays as its alias; `callback` and `enrol` answer 404 for a method that has no such step | the same entries as `POST /auth/login` |
| Refresh token | `POST /auth/refresh` | The refresh token (a cookie, or in the body) | 244 random bits, a digest stored, single use (each renewal replaces it), bound to a session with an idle and an absolute timeout | `session_expired` when it has run out |
| Access token | every API request, `Authorization: Bearer` | A signed token | HS256 with a key derived from the server secret, a key id, `typ` `at+jwt`, issuer and audience, 15 minutes, checked against the session and the user's token version on every request | `authn_token_invalid`, `session_expired` |
| Sign-out | `POST /auth/logout` | The refresh token or the access token | Ends the session on the server | `logout` |
| API token | every API request, `Authorization: Bearer`; made with `POST /tokens` | A static secret of 244 random bits | Shown once, only a digest stored, belongs to one role, optional expiry, last use, revocable (`DELETE /tokens/{id}`) | `create`, `revoke`; `authn_token_invalid` |
| Password reset | `POST /auth/password/forgot`, then `POST /auth/password/set` | A link sent to the address | 244 random bits, a digest stored, **10 minutes**, one use, the same answer for a known and an unknown address, rate limited; the new password follows the policy; every session ends | `password_reset_requested`, `password_reset` |
| Invite | `POST /users/invite` and `POST /users/{id}/invite` (an administrator), then `POST /auth/password/set` | A link sent to the address | As the reset link, **60 minutes**; the account is `invited` and cannot sign in until the person chooses a password | `invite`, `invite_accepted` |
| Password change | `POST /auth/password/change` | The current password (and a code when two-factor is on) | The new password follows the policy; every other session ends | `password_changed` |
| Email change | `POST /auth/email/change`, then `POST /auth/email/confirm` | The password and a code, then a link sent to the **new** address | The old address gets a notice and a last notice; the link works once for 60 minutes | `email_change_requested`, `email_changed` |
| Two-factor settings | `GET /auth/2fa`, `POST /auth/2fa/setup`, `POST /auth/2fa/enable`, `POST /auth/2fa/disable`, `POST /auth/2fa/codes` | The password, and a code to turn it off or renew the codes | Recovery codes shown once; turning it on or off ends every other session and renews this one (new codes: other sessions can end with it) | `two_factor_enabled`, `two_factor_disabled`, `two_factor_codes_renewed` |
| Sessions | `GET /auth/sessions`, `DELETE /auth/sessions`, `DELETE /auth/sessions/{id}` | The access token; ending others needs the password or a code | A person sees and ends their sessions | `session_ended`, `sessions_ended` |
| First-run setup | `GET /setup`, `POST /setup` | Nothing: it is open while the project has no superuser, but refuses a request of a page of another website, and of a browser at a host name that is not surely the server's own (`403`) | Makes the first superuser, then closes for good (`SETUP_CLOSED`); until then the API refuses everything else; the password follows the policy | `create` |
| An administrator makes a user | `POST /users`, with a grant on `headla:users` | The administrator's own sign-in | The password follows the policy; the person is told by the same notices | `create` |
| An administrator sets a person's password | `PATCH /users/{id}`, with an update grant on `headla:users` and the right to every role of the person (a person cannot set their own this way: `PATCH /users/me` refuses it) | The administrator's own sign-in | The password follows the policy; every session of the person ends and the person is told by a notice | `update` |
| An administrator resets two-factor | `DELETE /users/{id}/2fa`, with an update grant on `headla:users` and the right to every role of the person; never for one's own account (`403`) | The administrator's own sign-in, and their password or a code again | Ends every session of the person; wrong passwords count against the re-authentication limit | `two_factor_reset` |

There is no other way in: no default or shared account (the first superuser is made at set-up), no
password hint or question, no
authentication by a header other than the bearer token, and no endpoint other than these sets a password.

The strength is the same wherever a password is set: the one function `check` of the password policy is
called by the first-run set-up, an administrator, a person's own change, a reset link and an invite link.
A login from the admin and one from a script go through the same `POST /auth/login`.

## Losing a second factor: the support procedure

ASVS V6.4.4 asks that losing a second factor is handled with identity proofing at the level of the
enrolment: here the enrolment was an invite or a set-up by someone who can be recognised, so the proof is
the same kind.

1. **The person has a recovery code**: they sign in with the code in place of the authenticator code, then
   turn two-factor off and on again on their account page (or renew the codes). Nothing else is needed.
2. **The person has no recovery code**: they ask an administrator. The administrator must be sure it is
   the person, by a means that does not depend on the lost device or on the account's email alone: a call
   or a video call to a number or a person they already know, in person, or the person's manager. A
   request that arrives only by email, even from the account's own address, is not enough: whoever holds the
   mailbox could be the attacker.
3. The administrator resets it (`DELETE /users/{id}/2fa`, the **Reset two-factor** action on the user's
   page), after entering their own password (or a code) again. That turns two-factor off, removes the recovery codes, ends every session of the person and writes
   a `two_factor_reset` entry with the administrator's name.
4. The person signs in with the password, sets two-factor up again and keeps the **new** recovery codes
   somewhere safe. A role that requires two-factor forces this at once.
5. The administrator notes how the person was recognised, in the organisation's own ticket; the activity list
   has the reset itself.

An administrator who loses their own second factor and the codes, with no other administrator, uses the
database: the operator turns it off for the account in `headla_users` (`totp_enabled`) and does the same
checks.
