# Sign-in, sessions, two-factor, setup and API tokens

How Headla keeps sign-in safe, how sessions and two-factor sign-in work, how a new project
is set up, and how apps and scripts use API tokens. Errors follow [the problem format](problems.md).

## Sign-in failures look the same

`POST /auth/login` answers every failure with **401**, the code `INVALID_CREDENTIALS`
and the detail "Incorrect email or password." The body is the same for

- an email that has no account,
- a wrong password,
- a suspended (or otherwise not active) account.

The work is the same too: an unknown email still runs one Argon2id check against a
dummy hash made with the same parameters, so the time does not tell the cases apart. After a release that raises the
cost this is not quite so for an account whose hash [is not renewed yet](#a-stored-hash-is-renewed): its check is a little faster.

The real reason (`unknown_email`, `wrong_password`, `account_not_active`) goes to two
places and nowhere else:

- the server log (`tracing`, level `warn`) with the client address and the request
  reference, and
- the activity list, as a `login_failed` entry in the collection `users`. The reason and
  the email that was tried are in `after`, so people who may read the activity list can
  see them. An email box that holds something that is not an email address (people paste
  their password there) is written as "(not an email address)". Passwords and tokens are
  never logged.

Other answers keep the same rule. A missing item and an item that the caller's row policy
hides are both `404 RESOURCE_NOT_FOUND` with the same body on read, update and delete. A missing
collection and a collection the caller may not use are both `403 PERMISSION_DENIED`. A server
error says only "Internal server error." and a `reference` (the `x-request-id`); the
cause is in the log under the same reference.

## Slowing down guessing

Two parts, in `crates/services/src/auth/limiter.rs`; the policy itself is pure
arithmetic in `crates/core/src/auth/ratelimit.rs`. [limits.md](limits.md#for-each-caller) lists the numbers beside the other limits.

**What "one client address" means.** An IPv4 address counts whole. An IPv6 address counts
per /64 prefix: every address in one /64 shares one counter, because a home or cloud
connection usually holds a whole /64 and could otherwise take a new address for every few
guesses. An IPv4 address written as IPv6 (`::ffff:1.2.3.4`) counts as the IPv4 address.
This holds for every per-address limit on this page: the flood guard, the sign-in and
two-factor counters, the token-renewal lock and the general request limit.

1. **A flood guard** per client address: the `governor` crate, in memory, 60 sign-in
   attempts a minute whatever their outcome. It also caps the Argon2 work one address can
   cause. An address that has been quiet for a minute at most is swept out of memory while other addresses come in, so a
   flood from many addresses does not fill it.
2. **Failure counters with exponential backoff**, one per client address and one per
   email:

   | Key | Free failures | Then | Longest wait |
   |---|---|---|---|
   | email | 5 | 1, 2, 4, 8, 15 minutes | 15 minutes |
   | client address | 20 | 1, 2, 4, 8, 15 minutes | 15 minutes |

   Failures are forgotten after an hour without a new one, and a successful sign-in
   clears the email's counter. In sign-in, the waiting sign-in (`pending`), `2fa`, `reauth`
   and `change` a right answer clears the person's (or the email's) counter and never the
   address's (items 3 and 4). Nobody is locked out for good.

   Each attempt is counted before its password or code is checked, in one step with the lock check, so a burst of
   requests gets no more tries than the same requests one after another. The attempt that reaches the free
   number sets the lock as it is counted. The accepted cost: while a burst of wrong passwords for one email
   is still being checked, the right password and a right second-factor code for that email get **429** too, until those
   attempts are answered. A right answer, or a fault, takes its attempt back and lifts a lock it set; a wrong one keeps it.
   A sign-in refused after a provider proved who it is (an account that is not active) counts the same way, on the same
   counters.
3. **The code of a provider sign-in that waits for its second factor** (`POST /auth/pending`)
   has counters of its own, with the same backoff. A wrong code counts for the person (5
   free, from all addresses together) and for the client address (20 free, across people).
   A ticket that is not known counts for the address only, on a stricter key of 5. So does one whose
   account is not active any more, or whose provider was unlinked while it waited. A locked
   address is refused before the ticket is looked up; a locked person is refused before the
   code is checked, from any address. A right code clears only the person's counter; the
   address keeps its count. A locked person may still sign in with a password.
4. **The proofs of a signed-in person** count the same way, each in a scope of its own: the
   two-factor setup, turning two-factor off and new recovery codes (scope `2fa`), authenticating
   again before a sensitive change (scope `reauth`) and the current password of a password change
   (scope `change`). The lock is checked before the password or code is; in `reauth` and `change`
   also before the person is read, so a locked request there costs no database read. A wrong answer counts
   for the person (5 free, from all addresses together) and for the client address (20 free); a
   right answer clears only the person's counter, so typing mistakes a person has already put right
   never add up to a lock. The address keeps its count. A person locked in one scope is not locked
   in another. All of these flows go through one helper (`Limiter::attempt`).

The counters live in Redis (a counter with an expiry, and a lock key with the wait as its
expiry), so every instance agrees. When Redis does not answer, each instance counts in
memory. Emails are counted whether or not an account exists, and Redis only sees the
SHA-256 digest of the email, so a lock says nothing about who has an account.

The memory of an instance holds at most 10,000 of these counters. A new one then takes the place of the counter that nobody
used for the longest time, and only of that one. A counter that is locked goes last, so a flood of made-up emails does not
free a locked address. Locked counters leave a tenth of the places to the others, so failures go on being counted.

A refused attempt is `429 TOO_MANY_ATTEMPTS`: "Too many attempts. Try again in N
minutes." with a `Retry-After` header in seconds.

### Passwords hashed at the same time

The limits above count each address and each email, not all of them together. A password check takes 19 MiB of memory and a
processor core for a moment, so sign-ins from many addresses at once could take both from everyone (OWASP ASVS
5.0.0 V15.2.2 and V11.4.2). So the whole server hashes at most as many passwords at once as the machine has cores, and never more than
eight (152 MiB). The code is `crates/services/src/auth/passwords.rs`.

- **What takes a turn.** Every Argon2id hash and check: sign-in, the current password, a new password, and making or checking
  recovery codes. Each waits for its turn, in the order they came. Checking or making several recovery codes takes one turn
  for each code.
- **Waiting too long.** A request waits at most 10 seconds for its turns, all of them together. After that
  nothing more is hashed for it. The answer is
  `503 TEMPORARILY_UNAVAILABLE`, "The server is busy. Try again in a few seconds.", with `Retry-After: 10`. It is the same for
  an email that has an account and one that has none, and it counts no failed attempt. A password link, the ticket of a
  provider sign-in or the code that proves who asks for new recovery codes is not used up by it.
- **Refused before any hash.** A first password with a ticket that is wrong, used or somebody else's takes no turn, and a wrong
  code hashes no new recovery codes.
- **A request that is given up.** Its hash goes on, and keeps its turn until it ends, so closing connections early does not
  let more hashes run.
- **Several instances.** Each server process has turns of its own.

### A stored hash is renewed

A password is stored as an Argon2id hash that names its algorithm, version and cost (19 MiB of memory, 2 passes). When a release raises the
cost, the hashes that are stored cannot be made again, because Headla does not know the passwords. So a sign-in with the password renews
the hash (OWASP Password Storage Cheat Sheet, "Upgrading the Work Factor"; ASVS 5.0.0 V11.2.2 and V11.4.2).

- **When.** After a complete sign-in, the second factor included, when the stored hash has less memory or fewer passes than a hash of
  today, or another algorithm or version. A refused sign-in renews nothing. Someone who never signs in with the password keeps the old hash.
- **A new password wins.** The renewed hash is written only while the hash that was checked is still stored. A password change that finds
  the hash renewed checks the current password once more against the new hash.
- **Nothing else changes.** It is the same password: no session or link ends, no lock is lifted, no notice is sent and the activity list
  gets no entry. The server log names the id of the person.
- **A fault does not stop the sign-in.** When the hash gets no turn or cannot be stored, one line goes to the server log, and the next
  sign-in tries again.

### Every other request

The limits above count failures of sign-in, reset and two-factor attempts. Every API request is also
counted, so a signed-in client or a leaked API token cannot read everything or create rows at full
speed (OWASP ASVS 5.0.0 V2.4.1; OWASP Credential Stuffing Prevention Cheat Sheet, "Defense in Depth").
The code is `crates/services/src/auth/api_limiter.rs` and the layer `crates/api/src/http/middleware/limit.rs`.

- **Who is counted.** A person (the `sub` of a valid access token), an API token (first the address, because a
  token is only known to be real after a look-up, and then a digest of the token, never the secret), or the address
  of the client for everyone else (no token, or one that is not valid, so a forged token cannot make up a
  new person to count for).
- **How much.** 600 reads (`GET`, `HEAD`) and 120 writes (every other method) a minute for each of them,
  counted apart. Set `HEADLA_RATE_LIMIT` and `HEADLA_RATE_LIMIT_WRITES` to other whole numbers (a value of
  0 turns that limit off); a value that is not a number stops the start with a message.
- **How it is counted.** A counter per fixed 60-second window, in Redis (every instance shares it) or, when
  Redis does not answer, in memory of each instance. A caller can therefore make up to twice the limit
  across the border of two windows.
- **Without Redis.** The memory holds at most 20,000 counters. A new one then takes the place of the counter that nobody
  used for the longest time, and only of that one, so a flood of made-up tokens does not start the count of an address again.
  An address over its limit makes no counters for the tokens it sends.
- **Before any other work.** A request is counted before anything is read from the database for it, so a refused one costs no
  query.
- **The answer.** `429 TOO_MANY_ATTEMPTS` as a problem document with `Retry-After` set to the seconds left
  in the window (RFC 6585 section 4; RFC 9110 section 10.2.3). Only `GET /server/ping` is not counted, so a
  liveness probe cannot be locked out. Signing in has its own limits, above. Preflight requests are answered by
  the CORS layer and not counted.
- **A request whose address is not known** (the connection gives no peer address) is counted on one counter
  that every such request shares, with half the limit (at least one request; 0 stays no limit).

### Refresh tokens

A refresh token is a long-lived secret, so guessing one is limited like a password (OWASP ASVS 5.0.0
V2.4.1).

- **Every request counts.** `POST /auth/refresh` and `POST /auth/logout` count on the general limit for the client
  address only (never for a person), on the write counter. A request over the limit gets **429** before any token
  is read.
- **Tokens that are not known lock the address.** Each refresh token these two paths do not know counts one failure
  for the client address: past 20, the address waits 1 minute, doubling up to 15 minutes (failures are forgotten
  after an hour without a new one). Requests without a known address share one key with 5 free failures. A right
  token counts nothing and clears nothing.
- **What counts as not known.** Only a token that matches no stored session, neither as its
  current refresh token nor as the one its last renewal replaced, and that did not stop working within the idle
  timeout. A real token is still refused, but counts nothing, when its session ended (a role or password change
  raised the person's version, the account is no longer active, the idle or absolute timeout passed, a sign-out) or
  when a renewal or a re-authentication replaced it (a cookie sent after the 20-second race grace, a second use
  racing in another tab, a stale tab two or more renewals old). So people behind one office address do not lock it
  after a role change for many of them, also when a second tab or a client that retries sends the same token after
  the first refusal removed the session. The database keeps the SHA-256 digest of every token that stops working in
  `headla_spent_tokens` (a trigger on the sessions table, so no path that removes or renews a session can miss it);
  a token stops being known an idle timeout after that, and the nightly clean-up removes the digest a day after the
  longest idle timeout. When that record cannot be read, the token counts as not known (logged as
  `renewal_lookup_failed`), and a browser's cookie still tries the race grace, so a real raced cookie gets its
  access token and counts nothing (a fault of that try is logged as `renewal_grace_failed`). A token the record
  shows as never held does not try the race grace, so a guess costs no extra write.
- **The lock comes before the look-up.** While an address waits, every refresh and sign-out from it gets **429**
  with `Retry-After`, for a right token too, so a locked address cannot keep guessing. A browser's refresh keeps its
  cookie (the cookie may be right). A browser's sign-out still removes the cookie and sends
  `Clear-Site-Data: "storage"`; its session is not looked up and ends by its idle time.
- **No token, no count.** A request that sends no token, or a browser request that fails the cross-site check, looks
  nothing up and takes no attempt. It is answered as before: **429** while the address is locked, else
  `401` for a refresh with no token and the usual signed-out answer for a browser's sign-out with no cookie. So such
  requests never lock an address that many people share by themselves. A real renewal or sign-out with a token still
  takes its attempt before the look-up: on an address one failure short of its lock, that attempt locks the address
  until the look-up gives it back, and a request from the address in that moment gets **429**, with or without a token.
  This is the accepted cost of counting before the look-up (as for sign-in, item 2).
- **What a locked address may still do.** Sign in again (sign-in has its own limits), make requests with a valid
  access token (they count for the person), and reach `GET /server/ping`.

### The client address behind a reverse proxy

The address of a client is recorded in the activity list and the sessions list and is what the per-address
limits count, and it is what the address list of a role is checked against
([`sessions-and-authorization.md`](security/sessions-and-authorization.md)). A server behind a TLS-ending proxy sees only the proxy's address, so the real client is in
the headers the proxy adds. Anybody can send those headers, so they are believed only from the proxies
you list (OWASP ASVS 5.0.0 V4.1.3; RFC 7239 section 8.1).

Set `HEADLA_TRUSTED_PROXIES` to the addresses or CIDR ranges of your proxies, separated by commas or
spaces (`10.0.0.0/8, 192.168.1.5, fd00::/8`). Empty (the default) trusts nobody: the client is the
address of the connection and the headers are ignored. When the connection comes from a listed proxy,
`X-Forwarded-For` is read **from the right**:
every address that is a listed proxy is passed over and the first one that is not is the client (the
leftmost entry when all are proxies). Whatever a client wrote at the left of the list is never used. A node
that is no address (`unknown`, an obfuscated name) stops the search at the proxy before it. `X-Real-IP` is
not read. Make your proxy replace, not append to, an `X-Forwarded-For` header that arrives
from outside.

**Only one header is read.** A proxy writes `X-Forwarded-For` or `Forwarded` (RFC 7239) and passes the other one on as the client sent
it, so a server that reads both lets every visitor choose an address. Headla reads `X-Forwarded-For`, and `X-Forwarded-Proto` for the
scheme. For a proxy that writes `Forwarded`, set `HEADLA_PROXY_HEADER=forwarded`: then its `for=` and `proto=` are read and the
`X-Forwarded-` headers are not. Any other value stops the start. When a listed proxy sends the header that is not read, the request is
served as usual and the log says so once after each start (`proxy_header_ignored`), with the name of the header and never its value.
Then either the proxy writes that header and `HEADLA_PROXY_HEADER` has to name it, or a client sent it and the proxy should remove it, as
[the examples](connections.md#behind-a-reverse-proxy) do.

A list that cannot be read stops the start and names the entry. A server that ends no TLS
itself and whose list is empty logs a warning when it starts (`proxy_not_trusted`): if a proxy sends it requests,
every client counts as the proxy's address until the proxy is listed. A list that cannot be read gets no such
warning, only the message that stops the start.

### What every answer says

Every API answer is a plain, cache-free document (OWASP REST Security Cheat Sheet, "Security Headers";
OWASP HTTP Headers Cheat Sheet; RFC 9110):

- `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`,
  `Content-Security-Policy: default-src 'none'; frame-ancestors 'none'`, `Referrer-Policy: no-referrer`
  and `X-Frame-Options: DENY`. A route that sets one of them itself keeps its own value. `Strict-Transport-
  Security` goes with every answer over HTTPS ([connections.md](connections.md#strict-transport-security)); `Permissions-Policy` only
  matters for pages.
- Every `401` has `WWW-Authenticate: Bearer realm="headla"` (RFC 9110 section 15.5.2; RFC 6750 section 3).
  When the request presented a token that failed it adds `error="invalid_token"` (and for an expired access
  token `error_description="The access token expired"`). The sign-in itself, which presents no token, gets
  the bare challenge. A `Bearer` challenge never opens a sign-in dialog in a browser.
- A path that exists but not for this method is `405 UNSUPPORTED_METHOD` with `Allow` listing the methods
  it has (RFC 9110 section 15.5.6); a path that does not exist is `404`.
- A request with a body must be `application/json` (or `application/…+json`, a `charset` is fine), or it is
  `415 UNSUPPORTED_CONTENT_TYPE` with `Accept: application/json` (RFC 9110 section 15.5.16). A request
  without a body needs no `Content-Type`. This also means a plain HTML form or a "simple" cross-site
  request cannot send a body at all (OWASP CSRF Prevention Cheat Sheet, "Disallowing simple content types").
- A panic in a handler is caught by a last-resort layer (ASVS 5.0.0 V16.5.4): the client gets the usual
  `500 INTERNAL_ERROR` problem with a `reference`, the message is logged under that reference, and
  the server goes on.

## Locking an account after failed sign-ins

Slowing down guessing counts an address and an email. A guesser who changes address and waits between tries
is not stopped by either, so each account also counts its own failures, from any address (OWASP
ASVS 5.0.0 V6.3.1 and V6.3.2; NIST SP 800-63B section 5.2.2).

- **What counts.** A wrong password and a wrong two-factor code of an existing account. An unknown email has
  no account and counts nowhere. A successful sign-in clears the count.
- **The limit.** Settings > Security, "Lock after this many failed sign-ins" (default 10, from 3 to 100) and
  "Keep the account locked for" (default 15 minutes, from 1 to 1440). The server checks both numbers; a value
  outside its range is refused field by field.
- **While locked.** The right password gets the same answer as a wrong one, `401 INVALID_CREDENTIALS`, before the
  second factor is asked, so a locked account does not show that its password is right. A provider sign-in that
  waits for its two-factor code (`POST /auth/pending`) gets the same answer and no code is checked. Failures do not
  count again while it is locked, and the lock never extends itself.
- **Ending the lock.** It ends by itself at the set time. The owner of an active account gets a message of its own,
  "Your account was locked" (template `account_locked`), with a link that sets a new password; it counts against the
  same per-address and per-email limit as a "forgot my password" request, so locking an account again and again
  cannot flood its owner. Invited and suspended accounts get no message. Any new password lifts the lock: a reset, a
  change of one's own password, a first password and a password an administrator sets. An administrator also lifts
  it on the Users page ("Unlock account"), which is `POST /users/{id}/unlock` in the API (`404` for an account that
  does not exist); unlocking always clears the count of failed sign-ins.
- **Records.** Every lock is an `account_locked` entry in the activity list (it carries the lock's message, so no
  `password_reset_requested` entry is written) and every lift of a lock in force an `account_unlocked` entry, with
  the number of failures and the minutes, or the reason (`password_reset`, `password_changed`, `password_added`,
  `password_set` by an administrator, or `administrator` for an unlock). The
  count and the lock are kept on the account (`headla_users`: `failed_sign_ins`, `locked_until`), so every
  instance agrees. The code is `crates/services/src/auth/lock.rs` (the sign-in) and `crates/services/src/users/lock.rs`
  (the administrator); the policy is `crates/core/src/auth/account_lock.rs`.

## First-run setup

A project that has no active superuser is not set up. Until it is:

- the admin shows the setup page instead of the sign-in page (project name, email,
  password and confirmation, with the password rules ticked off while typing);
- the API answers `403 SETUP_REQUIRED` to everything except `GET /setup`, `POST /setup` and
  `GET /server/ping`.

`POST /setup` takes `project_name`, `email` and `password`, names the project and
creates the first superuser (the role "Administrator") in one transaction that holds an
advisory lock, so two requests at once make exactly one. Afterwards it answers
`409 SETUP_CLOSED` for everyone. The password follows [the one password policy](#passwords)
(at least 15 characters, as the first account has no second factor yet; the page shows the minimum and
ticks the rules off while typing). `GET /setup` tells the page the minimum.

**Only Headla's own page or a program sends the setup.** Whoever sends it first is the administrator, and a fresh server
is often reached through an SSH tunnel on `localhost`, where any page open in the same browser can reach it too. So
`POST /setup` answers `403 PERMISSION_DENIED` when `Sec-Fetch-Site` is there and is not `same-origin` or `none`, or
when `Origin` is there and does not name the host of the request (the check of
[the requests that use the cookie](#where-the-browser-keeps-the-session), without the custom header). A program such as `curl`
sends neither header and is let in.

A page can also give its own name the address of your server after it was loaded (DNS rebinding); the browser then calls its requests
its own. So a request with one of the two headers is taken only when its `Host` is an IP address, `localhost` or the host of
`HEADLA_PUBLIC_URL`, with any port. Any other name gets `403 PERMISSION_DENIED` with a message that names `HEADLA_PUBLIC_URL`:
set it before you do the setup through a proxy.

The answers of `/setup` carry no CORS header, whatever `HEADLA_ALLOWED_ORIGINS`
says, so a preflight from another website gets no permission.

There are no default accounts or passwords. Demo content and the demo logins
(`admin@example.com` and others, see the [guide](guide.md#demo-content-development-only)) exist only when the server is started
with `--demo` or `HEADLA_DEMO=1`, and only in a project that has no superuser yet; a
project that was set up never gets them. `headla db reset` (development only) leaves an
empty project, and `headla db reset --demo` adds the demo content. A `--demo` start on a demo that an
earlier start left half-made (it was killed) is refused, because the passwords of its accounts cannot be
shown again; the message names `headla db reset --demo`.

The demo logins have no fixed password either (OWASP ASVS 5.0.0 V6.3.2; ETSI EN 303 645
provision 5.1; CWE-1392 "Use of Default Credentials"). Each install makes a different random
password for each of the three demo accounts when it adds the demo content: 100 random bits in
four groups of five characters, which pass the password policy. Only their hashes are stored;
the passwords are printed once in the terminal of the person who started the demo and appear
in no API answer. `HEADLA_DEMO_PASSWORD` replaces them with one password of the person's
choice, which has to pass the same policy (the start fails with the reason when it does not).
A demo listens on `127.0.0.1` only: `--host 0.0.0.0` (or any address other machines can reach)
is refused with a message unless `--demo-public` is added. The admin shows a "Demo project"
banner (the public `GET /server/info` says `"demo": true`).

## What the server says of itself

The address of the server (`/`) sends a browser (`Accept: text/html`) to the admin with a `303`, also before the first-run setup. A
program gets the product's name, the project's name and two addresses: `/server/info` and the OpenAPI document,
`/server/openapi`. There is no list of routes beside it.

`GET /server/info` gives everybody the project's name and whether it is a demo, which the sign-in page needs. The exact version, the
storage and the cache are for a signed-in caller (a person or an API token) with a select grant on `headla:settings` without a column list, and are left out for anybody
else (OWASP ASVS 5.0.0 V13.4): a grant given to everybody is not enough, nor is a sign-in whose two-factor setup is not done. A refused
token gets the public answer and is still the security event `authn_token_invalid` or `session_expired`. When the server cannot tell
who asks or what they may read (the database does not answer), it answers with that error instead. The OpenAPI document names the
major version only, and the sign-in, setup and recovery pages name none.

## API tokens

For apps and scripts. A token has a name, a role and optionally an end.

- The secret looks like `hla_` and 64 random hexadecimal characters (244 random bits from
  the operating system) and is shown **once**, when the token is made.
- Only its SHA-256 digest is stored. A presented secret is hashed, found by its digest, and
  the digests are compared in constant time.
- A request with `Authorization: Bearer hla_…` runs as that role and nothing else: its grants,
  its column limits and its row policies, enforced by PostgreSQL row-level security like
  for a person. It has no user, so it holds neither `authenticated` nor `anon`.
- `expires` is one exact moment: an RFC 3339 time with seconds, a fraction when wanted, and an offset
  (`2027-12-31T23:59:59+06:30`, or `Z` for UTC). A plain day answers 400, because the server does not guess whose day it is; so
  does a moment that is not in the future. Left out or empty, the token never ends. The answers give the moment in UTC
  (`2027-12-31T17:29:59Z`). The database compares it with its clock at every request, and at the moment itself the token is
  already over. The admin asks for a day and sends the last second of that day in the time zone the person reads times in.
- The list (`GET /tokens`, or the page API tokens in the admin) shows name, role, the start
  of the secret, status, end, last use and when it was made. The last use is
  updated at most once a minute.
- `DELETE /tokens/{id}` revokes a token for good; it stays in the list as revoked. An
  expired token answers `401 TOKEN_EXPIRED`, any other unusable token `401 INVALID_TOKEN`.
- Managing tokens needs grants on the system area `headla:tokens` (select, insert,
  delete). Someone who is not a superuser can only make a token for a role they hold
  themselves, and only when that role has every block of their other roles (the signed-in role counts too) and, for each address list of
  theirs, a list whose networks lie inside it, else the token would be free of them; the same is checked at each use of the token.
  A request made with a token cannot make tokens.
- Changes to tokens and the requests made with a token are in the activity list: tokens
  appear as `token:<id>` in the person column and as "API token" in the admin.

## Passwords

**One policy, one function** (`headla_core::password_policy`, applied by `crates/services/src/auth/password_check.rs`)
for every way a password is set: the first-run setup, an account made or changed by an administrator, a
person's own change, a reset link and an invite link. It follows NIST SP 800-63B-4 section 3.1.1.2 and
OWASP ASVS 5.0.0 V6.2. A new password must

- have enough **characters** (each Unicode character counts once, at most 128). The length depends on the
  account, because NIST asks 15 for a password that is the only factor and allows less when it is used
  with a second one (never under 8):

  | Account | Shortest password |
  |---|---|
  | without two-factor sign-in | **15** (the setting `password_min_length`, 15 to 128, default 15: the project may ask for more, never fewer) |
  | with two-factor sign-in turned on, or with a role that requires it (so it will be) | **12** |

  The first superuser and an invited person have no second factor yet, so they need 15 (an account made
  for a role that requires two-factor sign-in needs 12). `GET /users/me` tells the admin which minimum applies
  to the signed-in person (`password_min_length`), and the password forms show it. A person with two-factor
  sign-in whose password is shorter than 15 **cannot turn two-factor sign-in off** until they have changed it
  to one of 15 or more (`POST /auth/2fa/disable` answers `400` naming the field `password`); a role that
  requires two-factor sign-in keeps the 12 rule and cannot be turned off at all;
- have **no composition rule**: nothing about upper and lower case, digits or symbols. A passphrase of
  lower-case words with spaces passes (NIST: "SHALL NOT impose other composition rules");
- not be built from a **context-specific word** (ASVS V6.1.2, V6.2.11; NIST: "the name of the service, the
  username, and derivatives thereof"). The list is made for each person and each request: the **project name**,
  the product name **"headla"**, the person's **email address** and its **local part** (also the pieces of the
  local part split at `.`, `_`, `-` and `+`), the **first name**, the **last name** and the two together. Only
  the letters count, in any case, so `CornerShop2026!!`, `corner shop 2026 2026`, `2026-corner-shop` and
  `Corner2Shop` are all "cornershop". Words under three letters are left out. The whole password is compared,
  not a part of it: `my corner shop is great` is fine;
- not be a **common password**: the lowercase password is looked up in the 10,000 most common passwords and
  in the common passwords of 12 characters or more, also after taking digits and symbols off its end
  ("Summer2024!!" is refused because of "summer"); the lists and their licences are in
  `crates/core/data/README.md` and the `NOTICE` file. No list is bundled for the breach check below;
- not be an obvious pattern: three or fewer different characters ("abababababab") or a run of consecutive
  ones ("abcdefghijkl", "123456789012");
- not be in a **breach**, when the project asked for that (ASVS V6.2.12, NIST: "Passwords obtained from
  previous breach corpuses"). This is the setting `check_breached_passwords`, **off by default**: until a person
  who may change settings turns it on in Settings, no request leaves the server. When it is on, the SHA-1 digest of
  the new password is made here and only its first five hexadecimal characters are sent to the Pwned Passwords
  range service (`GET https://api.pwnedpasswords.com/range/{prefix}`, "k-anonymity", with `Add-Padding: true`);
  the answer is searched here. The call is made after every other rule passed, waits at most 3 seconds, and
  **fails open**: if the service does not answer, answers badly or the system has no root certificates, the
  password is allowed and one line goes to the log. `HEADLA_PWNED_URL` points it at a mirror.
  The first-run setup asks once, with a switch (off) on the setup page: `POST /setup` takes the optional field
  `check_breached_passwords`, stores the answer in this setting and applies it to the password of that same
  request; without the field the setting stays off. It stays in Settings, Security afterwards.

The refusal is a `400` validation problem naming the field `password` and saying why, so the person can choose
another. A reset or invite link is looked at first and used up only by a password that passes, and the rules are
checked for the person the link belongs to. The demo logins of `--demo` (development only) do not pass through these rules again when they
are made, because their random passwords and `HEADLA_DEMO_PASSWORD` are checked against them
first; no real account skips them. Passwords are stored as Argon2id.

## Sessions

Signing in makes a **session**: a stored refresh token (only its SHA-256 digest), and an id
that stays the same when the token is renewed. The access token (15 minutes) names the session
(`sid`) and carries the user's **token version** (`tv`). On every request the server refuses a
token whose session is gone (signed out, ended or timed out) or whose version is older than the
user's, so ending a session also ends the access tokens it made, at once, not after 15 minutes.
Checking is one cheap statement that also records "last active" at most once a minute.

### Where the browser keeps the session

This follows the OWASP Session Management Cheat Sheet ("Cookies", "HTML5 Web Storage API"), the
CSRF Prevention Cheat Sheet and ASVS 5.0.0 V3.3 and V7.

- **The access token lives in the admin's memory only.** Nothing about the session is written to
  `localStorage` or `sessionStorage` (a script of the page could read it there). A reload starts
  without it and asks for a new one.
- **The refresh token is a cookie** that scripts cannot read:
  `__Host-headla_refresh=<token>; Path=/; Secure; HttpOnly; SameSite=Strict`, with `Max-Age` when
  the person chose "Keep me signed in" and none otherwise (the browser drops it when it closes).
  The `__Host-` prefix needs `Path=/` (RFC 6265bis section 4.1.3), so the cookie cannot be limited
  to the refresh path; the server reads it only on `POST /auth/login`, `POST /auth/refresh` and
  `POST /auth/logout`, and no other endpoint accepts it as a credential. Browsers refuse a prefixed
  cookie over plain `http://`, even on `localhost`, so a project whose public address
  (`HEADLA_PUBLIC_URL`) is `http://` (development) uses the name `headla_refresh` without the
  prefix. On this machine (`localhost`, a loopback address) it also goes without `Secure`: WebKit (Safari) does not store a
  `Secure` cookie from plain http, not even on `localhost`, so the admin signed out on every reload there. An
  `http://` address on any other host keeps `Secure`: it is most likely a TLS proxy in front whose address nobody set,
  and the cookie must never travel over plain http. A real deployment needs TLS, see ASVS V12.2.1 in [asvs.md](asvs.md), and then
  the cookie has `Secure` and the prefix. Without `HEADLA_PUBLIC_URL` the public address is the address the server listens on
  (`http://127.0.0.1:<port>` for `--host 127.0.0.1`; the default port of the scheme, 443 or 80, is left out). Only the
  name of the configured kind is read, so a cookie another site plants under the other name is ignored.
- **Two ways to sign in.** The admin sends `"session": "cookie"` with the sign-in: the answer has
  only the access token and the cookie, never the refresh token. A script that sends nothing of the
  kind gets `access_token` and `refresh_token` in the answer as before, uses `Authorization: Bearer`,
  and renews with `{"refresh_token": "..."}`; it gets no cookie and needs no CSRF header.
- **Requests that use the cookie are checked** (CSRF; sign-in with `session: cookie`, refresh with
  no token in the body, and sign-out). All of these must hold, or the answer is `403 PERMISSION_DENIED`
  and nothing is touched: the custom header `X-Headla-Csrf` is present (another site cannot add it
  without a CORS preflight, which this server does not allow); `Sec-Fetch-Site`, when the browser
  sends it, is `same-origin` or `none`; and `Origin`, when sent, has the same host as the request.
  `SameSite=Strict` is the first line, these checks the second (defence in depth).
- **What a page of another website may call without a token.** A website with its own sign-in form is a normal client of the
  API, so these routes stay open to the websites of
  [`HEADLA_ALLOWED_ORIGINS`](connections.md#websites-that-may-read-the-api) (every website by default). None of them uses
  something the browser holds:

  | Route | Why another page may call it, or not |
  |---|---|
  | `POST /setup` | It may not: whoever comes first is the administrator ([First-run setup](#first-run-setup)) |
  | `POST /auth/login`, `POST /auth/{method}/start` | It may, with a password it knows, and gets the tokens in the answer. With `session: cookie` it may not: the cookie check refuses it |
  | `POST /auth/{provider}/start` | It may, and gets the address of the provider. The browser does not keep the cookie of the flow for a page of another site (`SameSite=Lax`), so the callback refuses to finish. A page of the same site (another port of `localhost`, a sibling subdomain) can have the cookie kept, but then it cannot read the address |
  | `GET /auth/{method}/callback` | The provider sends the browser there. The cookie of the flow ties the sign-in to the browser that began it, so a page of another site cannot finish one of its own in another person's browser. Over https the prefix `__Host-` of the cookie also stops a sibling subdomain from planting it; at an `http://` address (development) a page of the same site can |
  | `POST /auth/{method}/callback` | It may, but no sign-in method that comes with Headla has this step: the answer is 404 |
  | `POST /auth/pending` | It may, with the one-time ticket and the code. As a browser sign-in (the custom header) it may not |
  | `POST /auth/refresh`, `POST /auth/logout` | It may, with a refresh token in the body. With the cookie it may not |
  | `POST /auth/password/forgot` | It may: the answer is the same for every address, the message goes to the owner of the account, and the limits for each address and each email hold |
  | `POST /auth/password/set` (also accepts an invitation), `POST /auth/email/confirm` | It may, with the one-time token of the emailed link, which no other page has |
- **Signing out** (`POST /auth/logout`) ends the session on the server, answers `204` with the
  cookie removed and `Clear-Site-Data: "storage"`, so the browser also drops what the page stored.
  A cookie that fails to refresh is removed too. Answers that hold tokens carry
  `Cache-Control: no-store`.
- **While the admin is open, only a refusal signs a person out.** When the renewal of an expired access token is
  answered with `401` or `403`, the session has ended for the admin. Any other failure (`429`, `5xx`, no connection)
  keeps it: the request that needed the new token shows the message of that answer, and the next request asks for a
  renewal again. A page that is loaded or reloaded holds no access token yet and follows the same rule: `401` and `403`
  lead to the sign-in page, and after any other failure the page says that the server could not be reached or is busy,
  shows the message of the answer and offers "Try again". Such a failure does not end the session or remove its cookie,
  so a try once the server answers again opens the admin.
- **A refresh token works once**, so the admin sends its renewal as a `keepalive` request: the browser
  finishes it even when the person leaves or reloads the page while it is on its way. Otherwise the
  server would replace the token, the browser would drop the answer with the new cookie, and the next
  page would send the replaced one and be signed out. Every other request that replaces the cookie of a
  running session (a changed password or second factor, new recovery codes, a change of a person, the
  delete of a role) is sent the same way (`admin/src/api/leaving.rs`), unless its body is
  longer than 48 KiB: a browser refuses to keep more than 64 KiB alive.
- **One request at a time changes the cookie.** A renewal, a sign-in, a sign-out, a changed password and every other request of the
  admin whose answer sets or clears the refresh cookie waits until the one before it was answered
  (`admin/src/api/cookie_turn.rs`): of two sent together one would carry a replaced token, be refused and clear the
  cookie of a good session. A new access token in the answer is kept before the next request goes out, so that one is
  sent with it.
- **A browser that races its own renewal stays signed in.** The next page can send the replaced cookie
  before the answer with the new one has arrived. For 20 seconds after a renewal, a replaced cookie sent
  by the browser the session was made in (the same `User-Agent`) gets an access token of the same
  session and no new cookie, so the browser keeps the new one. Any other client, a token sent in the body,
  a later try, and a token replaced by a re-authentication are refused as before; the session itself goes on. The renewal locks the
  session's row, so two renewals with one token never both succeed.
- **The access token is never read from the URL** (`?access_token=` is ignored, so it cannot end up
  in logs, history or a `Referer` header). Only the `Authorization` header carries it.
- **The admin's pages carry security headers**: a Content-Security-Policy with
  `default-src 'none'`, scripts, styles and fonts from this origin only (plus `wasm-unsafe-eval`
  for the WebAssembly), `frame-ancestors 'none'`, `object-src 'none'`, `base-uri 'none'`;
  `Referrer-Policy: no-referrer`; `X-Frame-Options: DENY`;
  `X-Content-Type-Options: nosniff`. The admin has no inline script (the loader is `boot.js`).
  The API's own answers have their stricter set, see [What every answer says](#what-every-answer-says).

**Browser requirements** (ASVS V3.1.1): a current browser with WebAssembly, cookies with the
`__Host-` prefix and `SameSite`, Content-Security-Policy level 3 and Fetch Metadata; HTTPS for
anything but `localhost`. A browser without them cannot use the admin; the API works from any client.

### Timeouts

The server enforces both, for the refresh token and the access tokens of the session (a request with
an access token whose session timed out is `401`, although the token itself has not expired). The
values are settings (`GET`/`PATCH /settings`, "Sign-in sessions" on the settings page, for those who
may change settings; they are not public):

| Setting | Default | Range | Meaning |
|---|---|---|---|
| `session_idle_hours` | 24 | 1 to 720 | A session not used for this long ends. Each refresh or request counts as use. |
| `session_absolute_days` | 30 | 1 to 365 | A session ends this long after the sign-in, however busy it is. Renewing does not move it. |
| `session_unremembered_hours` | 12 | 1 to 168 | The absolute limit for a sign-in without "Keep me signed in" (never above the absolute days). |

Why these numbers: the admin edits content, so a working day should not need a second sign-in
(OWASP's low-value examples allow 30 minutes to a day; ASVS V7.3 asks only that the times are
documented and justified), the 15-minute access token keeps a stolen one short-lived, and the 30-day
limit forces a fresh sign-in (and a second factor) at least monthly. An organisation with stricter
needs lowers the settings; an unremembered session ends at the browser's close or after 12 hours.

### Re-authentication

A sign-in, and a change of password or of a second-factor setting, makes a **new refresh token**; the
one before stops working at once (the session id stays). A sign-in from a browser that still holds a
session cookie ends the session behind that cookie. A browser gets the new token as a new cookie. After
a password change, and after turning two-factor sign-in on or off, the other sessions end;
making new recovery codes offers "Also sign out my other sessions" (on by default; `end_other_sessions` in the request).

### The access token

A JWT signed with HMAC-SHA-256 (`alg` is fixed, `none` and other algorithms are refused, RFC 8725
sections 3.1 and 3.2). Header `typ: at+jwt` (RFC 9068; compared as a media type). Claims: `iss` and `aud`
(the public URL), `sub`, `roles`, `exp` (required), `iat`, `sid`, `tv`. A token with another `aud`, `typ` or `iss`,
or no `exp`, is refused (RFC 8725 sections 3.8, 3.9 and 3.11). The key is not `HEADLA_SECRET` itself: it is
derived from it with HKDF (RFC 5869) for the purpose "access-token", as the keys for sealed messages and
two-factor secrets are for theirs. A `HEADLA_SECRET` from the environment must be at least 32 bytes of
random data (`openssl rand -hex 32`); the server refuses to start with a shorter one or one with fewer
than 10 different characters. Without the variable the project makes its own 32 random bytes.

What ends sessions:

| Event | Result |
|---|---|
| The person changes their password (`POST /auth/password/change`, current password needed) | Every OTHER session ends (refresh tokens deleted, access tokens refused through the raised version). This one stays signed in with a new access token. |
| An administrator sets a user's password, or the user stops being active (suspended, archived, ...) | Every session of the user ends; the version rises, so reactivating the account does not bring old tokens back. |
| A password is set from a reset link | Every session ends. |
| A session is idle for the idle timeout, or reaches its absolute timeout | The session ends, for its refresh token and its access tokens. |
| A sign-in from a browser that holds a session cookie | The session behind the cookie ends. |
| The person turns two-factor sign-in on or off (`POST /auth/2fa/enable`, `POST /auth/2fa/disable`) | Every OTHER session ends through the raised version (ASVS 5.0.0 V7.4.3). This one stays signed in with new tokens. |
| New recovery codes, with "Also sign out my other sessions" | Every other session ends. |
| "Sign out" on one session or "Sign out everywhere" (after the person authenticates again) | The session (or all of them, this one too) ends. |
| "Sign out" in the header | This session ends (nothing is asked). |
| An administrator resets someone's two-factor sign-in | Every session of the person ends. |
| No role of the person may use the admin any more (`admin_access`) | A browser session ends when it is next renewed (`403`, at most 15 minutes later) or when the person changes their own password or second factor; the session of an API client stays. See [who may use the admin](security/sessions-and-authorization.md). |

**A saved change is reported as saved, even when this session cannot be renewed.** A change of your own
roles (`PATCH /users/me`, `PATCH /users/{id}` with your own id), of your own password
(`POST /auth/password/change`), of your own second factor (`POST /auth/2fa/enable`, `POST /auth/2fa/disable`) or the
delete of a role you hold (`DELETE /roles/{id}`) ends every session of yours and then renews the one the change came
from. The change is saved first. If renewing this session fails, the answer is still a success: the user answer and the
answer of turning two-factor on (beside the recovery codes) carry `"session": "ended"`, and the password change,
turning two-factor off and the role delete answer `{"data": {"session": "ended"}}`. A browser's refresh cookie is removed in that answer, the failure is written to the
log, and the person signs in again; the admin says "Saved. Sign in again." and shows the sign-in page. After turning
two-factor on, the recovery codes of that answer go with the sign-out, so the admin says instead to sign in again with a
code and then make new recovery codes. When a role
delete is saved but rebuilding the database policies fails afterwards, this session is renewed all the same and the
answer is the error, with the renewed session (new access token; the refresh token as a cookie, or in the member for
a client without one) as its `session` member; when renewing failed too, that member is `"ended"`. Such an error answer
also has `"saved": true`, so a client knows the delete stands; a delete of a role the caller does not hold whose rebuild
fails answers the same error with `"saved": true` and no `session`. A change of your own
roles renews this session before it reads the user again: if that read fails, the answer is still a success, with the
user's `id` and `session`.

Changing your own password or your own email address through `PATCH /users/me` is refused: the first would
not ask for the current password and could not keep this session going, the second has its own steps
([below](#changing-your-email-address)).

**Ending your own sessions asks you to authenticate again** (OWASP Authentication Cheat Sheet, "Require
Re-authentication for Sensitive Features"; ASVS 5.0.0 V7.5.2): `DELETE /auth/sessions/{id}` and
`DELETE /auth/sessions` need a JSON body with the `password`, or, with two-factor sign-in on, a `code` of the
authenticator app (or a recovery code). Without one, or with a wrong one, the answer is `400` naming the field
`password` or `code`, and wrong answers count against the limit of re-authentication attempts (the same
backoff as sign-in); a right answer clears the person's count, and the address keeps its own. The admin asks for it in a dialog and shows the server's message in it. An administrator
ending somebody else's sessions needs the `headla:users` grant and no password.

The **Sessions** list is on your account page (`/admin/account`) and on the Sessions tab of a
user page: device and browser (read from the `User-Agent`, such as "Firefox on Linux"), IP
address, when it began and when it was last active, with "Sign out" per session and "Sign out
everywhere". API: `GET /auth/sessions`, `DELETE /auth/sessions/{id}`, `DELETE /auth/sessions`;
for another person `GET /users/{id}/sessions`, `DELETE /users/{id}/sessions/{session}` and
`DELETE /users/{id}/sessions` (needs the `headla:users` select or update grant without a column list). Nothing in the
list is a secret.

**A change of somebody's account is saved only while they hold the roles it was checked against**. Only an administrator
may change the account of an administrator, and that is decided from the roles the person has when the request reads them. The write locks
the person's row and compares the roles again in its own transaction: a new password, address or status, a removal, a two-factor reset,
ended sessions, a lifted lock or an invite sent again is refused with `409 STATE_CONFLICT`, and changes nothing, when the roles changed
in between. A change by an administrator, or of one's own account, needs no comparison; a new list of roles is always compared.

**A save of a person writes only the fields its request changes**. The other columns stay as they are stored, not as the
request read them, so two changes at the same moment are both kept: a new name never brings back an old password or lifts a suspension. A
value the request repeats is no change. Two fields are decided from what is stored at the write: an invite makes an account active only
while it is `invited`, and a link verifies an address only while it is the address of the account.

## Two-factor sign-in (TOTP)

Authenticator apps (RFC 6238: SHA-1, 6 digits, 30 seconds), with the `totp-rs` crate; the QR
code is an SVG made with `qrcode`.

- **Setup** (account page): `POST /auth/2fa/setup` makes a secret and returns the key, the
  `otpauth://` link and the QR code; it does nothing until `POST /auth/2fa/enable` gets a right
  code. That turns it on and returns **ten recovery codes, shown once**, with `session`: the new
  access token (and the refresh token as a cookie, or in `session` for a client without one) of this
  session. Turning it on ends every other session of the person; the body is the code
  alone, and turning it off takes the password and the code alone; an `end_other_sessions` field an older client still
  sends is ignored. Ending sessions and an administrator's reset take the password and the code alone too; only
  new recovery codes read `end_other_sessions`. A wrong code counts
  against the limit of two-factor attempts (scope `2fa`, [above](#slowing-down-guessing), item 4); the right
  one clears the person's wrong codes.
- **The secret** is stored encrypted (AES-256-GCM, key derived from the server secret with the
  purpose "totp-secret"). When no key of the server opens it (a restore with another `HEADLA_SECRET`), its codes are answered and
  counted like wrong codes, and the log names each cause once after each start (`two_factor_key_not_opened`). A recovery
  code still works, and an administrator can reset it.
- **Sign-in**: `POST /auth/login` with a right email and password for an account with two-factor
  sign-in answers `401 SECOND_FACTOR_REQUIRED`; send the same request again with `otp`. A wrong code is
  `401 INVALID_SECOND_FACTOR` and counts like a wrong password for the rate limit; a wrong password never
  tells whether two-factor is on.
- **A code works once, for 30 seconds** (ASVS V6.5.5 and V6.5.1): only the code of the current
  30-second step is accepted, no earlier or later step, and the newest step used is stored so that
  code is refused a second time. RFC 6238 section 5.2 suggests accepting one earlier step for clock
  drift and network delay; ASVS 5.0.0 V6.5.5 asks for a lifetime of at most 30 seconds, and the
  stricter one is followed ([standards.md](standards.md)). The cost: a person who types a code in the
  last second of its step may have to type the next one. The server clock is the only clock used.
- **Recovery codes** (`abcd-ef01-2345`, 48 random bits) are stored only as **Argon2id** hashes
  (PHC strings with their own random salt, so there is no salt column): 48 bits is under the 112 bits
  ASVS V6.5.2 asks for a look-up secret to be stored unhashed, so they are hashed with a password
  hashing algorithm. Each works once, in any case and with spaces or dashes. Ten new ones replace
  the old ones (`POST /auth/2fa/codes`, password and a code needed). A wrong password or code
  counts in scope `2fa`; both right clear the person's count, not the address's.
- **Turning it off** (`POST /auth/2fa/disable`) needs the password and a code, counted like new
  recovery codes. It ends every other session of the person and answers `200` with a new
  access token and a new refresh token for this one, as a password change does. An administrator
  can reset it for someone who lost their device (`DELETE /users/{id}/2fa`, `headla:users`
  update grant; that of an administrator only another administrator; that of anybody else only a caller with the right to every role
  the person holds); that also signs them out everywhere. The reset asks the administrator to
  authenticate again (OWASP Authentication Cheat Sheet, "Require Re-authentication for
  Sensitive Features"; ASVS 5.0.0 V7.5.1): the request takes the same JSON body as
  `DELETE /users/{id}/sessions`, the administrator's `password`, or a `code` when they have two-factor
  sign-in on, checked by `Reauth`. Without one, or with a wrong one, the answer is `400` naming the field,
  and wrong answers count against the limit of re-authentication attempts (scope `reauth`). So a stolen
  access token alone cannot remove anyone's second factor. A reset of one's own second factor is refused
  (`403`): it goes through `POST /auth/2fa/disable`, which asks for the password and a code. The admin's
  Reset dialog asks for the password (and offers the code field when the administrator has two-factor
  sign-in on), and the administrator's own user page offers no reset.
- **Roles can require it** (`require_two_factor` on `headla_roles`, a switch on the role page).
  A person with such a role, or with a role based on it, who has not set it up can sign in but the API only answers
  `GET /users/me` and the setup endpoints; everything else is `403 SECOND_FACTOR_SETUP_REQUIRED`,
  and the admin shows only their account page until it is done. It then cannot be turned off.
  Requiring it for a role you hold, or for one that a role of yours is based on, before you have it yourself, is refused (`409`).
  An API token is no person: the rule never limits it, and a token that may change roles can turn the rule on for its own role too.
- **The setup offers it for administrators.** The Administrator role starts without the requirement, and nobody is forced to use it.
  So the first administrator, and any person who may change both roles and the setting that keeps the answer, sees one notice on their start page:
  "Require two-factor sign-in for administrators", with the buttons "Require it" and "Not now". "Require it" leads through the person's
  own two-factor setup first (the account page, up to the saved recovery codes) and then switches the requirement on for the
  Administrator role, so they never lock themselves out; a person who has two-factor sign-in already gets it switched on at once.
  When a request fails, the page says so and the notice stays for another try. When only the answer could not be saved, the next visit of
  the start page saves it.
  "Not now" changes nothing else. Either answer is kept with the project (the private setting `two_factor_offer_closed`, in the
  security section of `GET /settings`, `PATCH /settings`), so the notice comes once; the switch stays on the role page. The API has
  no endpoint for it: the offer uses the requirement of a role and that setting.

## Forgotten passwords, invites and email

Built in [email.md](email.md). The rules it follows:

- **Same answer for every address.** `POST /auth/password/forgot` answers `202` with the same
  body whether or not the address has an account: "If an account exists for that email, we've sent
  a reset link." The request takes at least 400 ms either way and the email itself is a queued job,
  so the time does not tell the cases apart. An empty or malformed address gets the same answer.
- **Same limits.** The request is counted against the client address and the email (scope
  `reset`, the email as a SHA-256 digest) with the limiter above, so it can neither be used to
  find accounts nor to flood a mailbox. Wrong link guesses are counted per client address
  (scope `link`).
- **A secret that is safe to mail.** 244 random bits, stored only as a SHA-256 digest, single use,
  valid **10 minutes** for a reset (ASVS V6.5.5 limits out-of-band authentication requests to 10
  minutes) and 60 minutes for an invite, which is an activation code and not an authentication request
  (ASVS V6.4.1), so a new colleague has time to reach it; a newer request replaces the older link. The queued message
  holds the link sealed, so the Jobs page never shows it.
- **The secret never reaches a server log** (OWASP ASVS 5.0.0 V14.2.1). The links of an invite, a reset, a lock and an
  email change carry it after a `#` (`/admin/set-password#token=…`), and a browser never sends that part to a server: it cannot stand in
  the log of a reverse proxy while the link still works. The page reads it, takes it out of the address bar and the history entry, keeps
  it in memory only and sends it in the body of the `POST`. A page that is loaded again has forgotten it and asks for the link to be
  opened again; the link still works, because only its use ends it.
- **Setting the password** (`POST /auth/password/set`) checks the password rules, takes the
  secret in one statement (two requests at once cannot both win), sets the password, ends every
  session of the account and logs `password_reset` or `invite_accepted` in the activity list. A
  wrong, expired or used secret gets one answer (`401 INVALID_TOKEN`).
- **A link belongs to the address it went to.** The link keeps that address, and it works only while the account has
  it: after a change of address a reset or invite link in the old mailbox gets the same `401 INVALID_TOKEN`, sets no
  password and verifies no address. A new link has to be sent.
- **A new password or a new address ends the open links.** The save that stores it marks every open reset and invite link of the
  person as used, in the same transaction. Links of other people and other kinds of tickets stay.
  Storing a link locks the person's row first, as the save does, so a link that is being stored at that moment is ended too.
- **A password is written only when what it was checked against has not changed.** The rules and the hash take time, so the save
  compares once more, under the lock of the person's row: the address the link went to, the hash that the current password was checked
  against, or that the account still has no password. When it is not true any more nothing is written (no password, no activity
  entry, no notice, no ended session), and the answer is the ordinary refusal: `401 INVALID_TOKEN` for a link, a wrong current
  password for a person's own change, "has a password already" for a first password.
- **Invites.** An invited user (`status: invited`) has no password and cannot sign in until they
  choose one from the link; the administrator never types or sees a password. An invite sent again stores its link only while the
  account is still `invited`: the status is compared under the lock of the person's row, in the transaction that stores the link.
  When the person accepts the first invite at that moment, the answer is `409 STATE_CONFLICT` and nothing is stored: no link, no
  message and no activity entry.
- **Tell the owner.** A changed password, and a sign-in from a browser the account has not used
  before (a digest of the user agent, never the first sign-in ever), send a notice.

## Changing your email address

The email address is where a password reset goes, so changing it is a step towards taking an account over.
It takes two steps and the address stays as it is until the second (OWASP Authentication Cheat Sheet,
"Changing A User's Registered Email Address"; ASVS 5.0.0 V7.5.1, V6.3.7). The code is
`crates/services/src/users/account/`.

1. **Ask** (`POST /auth/email/change`, on the account page): the new address, the **password**, and a **code**
   when two-factor sign-in is on. A wrong password or code is a `400` naming the field and counts against the
   limit of re-authentication attempts. The new address is checked like every address
   ([below](#email-addresses)) and may not be the current one. The new address is kept as a **pending change**
   in a one-time link (244 random bits, only the SHA-256 digest stored, valid 60 minutes, a newer request
   replaces the older). Two messages are queued as jobs: a **confirmation link** to the **new** address
   (`/admin/confirm-email#token=…`) and a **notice** to the **old** address that says who asked, when, for
   which address, and what to do if it was not them. If email is not set up the request is a `409` and nothing
   is stored. Whether the new address belongs to another account is not told here (a signed-in person could
   find out who has an account); it fails at the second step.
2. **Confirm** (`POST /auth/email/confirm`, from the page the link opens): the link is used up once and
   applies the change. The page applies it on a click of its button and not when it opens, so a program that
   only previews links (a mail scanner) cannot use the link. The old address gets a last message that the
   address was changed. A link of another kind (a reset or an invite) is not accepted here, and an email
   link is not accepted by the set-password page.

Both steps are in the activity list (`email_change_requested` with the new address, `email_changed` with the
old and the new). Sessions are not ended by the change.

## Email addresses

Every address that is stored (a new user, an invite, the setup, the address of a change) is checked with
`lettre::Address`, the parser the mail transport uses for the recipient, so an address that is stored can be
sent to (RFC 5322 section 3.4.1; ASVS 5.0.0 V2.2.1, V1.3.11). On top of it: control characters (CR, LF, tab, NUL)
are refused, the whole address has at most **254** characters and the part before the `@` at most **64**
(RFC 5321 section 4.5.3.1). A bad address is a `400` that names the field `email` and says what is wrong.
The address is stored in **lower case as a whole**: RFC 5321 section 2.4 says the local part may be
case-sensitive, but a server that treats `Ann@` and `ann@` as two people is rare, and lower case keeps one
person to one account (the domain is case-insensitive anyway). A tag (`ann+news@example.com`) and a subdomain
pass.

## Security checklist (OWASP ASVS 4.0.3)

This table uses the item numbers of ASVS 4.0.3, as the project did when it was written. The current
checklist, against ASVS 5.0.0 with evidence and a status for each requirement, is [asvs.md](asvs.md).

| Item | How it is met |
|---|---|
| V2.1.1, V2.1.2 | At least 15 characters for an account without two-factor sign-in and 12 with it (never under 8; the project can ask for more of the first); up to 128 are accepted and longer ones refused. |
| V2.1.5, V2.1.6 | A password is changed with the current one (`POST /auth/password/change`). |
| V2.1.7 | New passwords are checked against the 10,000 most common passwords, the common passwords of 12 or more characters and the context words of the project and the person, against obvious patterns and, when the project turns the setting on, against the Pwned Passwords range service. |
| V2.2.1, V11.1.4 | Flood guard, per-address and per-email failure counters with exponential backoff, no permanent lockout. |
| V2.4.1 | Argon2id with a random salt (unchanged). |
| V2.6.1, V2.6.2, V2.6.3 | Recovery codes (look-up secrets) are used once, stored as Argon2id hashes, and guesses are rate limited. |
| V2.8.1 | A time-based code lasts 30 seconds: only its own step is accepted. |
| V2.8.2, V2.8.3 | The TOTP secret is stored encrypted with a key derived from the server secret; the algorithm is HMAC-SHA-1 of RFC 6238, the one authenticator apps support. |
| V2.8.4, V2.8.5 | A time-based code works once: the newest step used is stored, and an older or equal step is refused and counted as a wrong code (logged as a failed sign-in, `wrong_otp`). |
| V2.8.6, V2.8.7 | Not applicable: no physical OTP generators and no biometrics. |
| V2.9 | Not met: no cryptographic authenticators (WebAuthn, hardware keys). |
| V2.2.3 | A sign-in from a new browser and a changed password send an email to the owner. |
| V2.5.1, V2.5.2, V2.5.3, V2.5.5, V2.5.6 | Credential recovery by a one-time emailed link: random secret of 244 bits, digest stored, single use, 10 minutes; no hints or questions; the old password is never shown; the owner is told of the change. Details in [email.md](email.md). |
| V2.5.4 | No default or shared accounts: the first superuser is made at setup. |
| V2.10.4 | API token secrets are stored only as SHA-256 digests; refresh tokens already were. |
| V3.5.2 | API tokens are static secrets, so each has an owner role, an optional expiry, a last-use time and revocation. |
| V4.2.1 | A hidden item is `404` like a missing one on read, update and delete. |
| V6.3.1 | Token secrets use the operating system's random source. |
| V7.1.1 | Passwords and token secrets are never logged. |
| V7.1.3, V7.2.1 | Every failed sign-in and each use of setup, and every token change, is logged with address and request reference; failed sign-ins are visible on the Activity page. |
| V7.4.1 | Server errors show only a request reference; the cause is logged under it. |
| V3.2.1 | A new session (new refresh token and id) is made at every sign-in, never reused; a re-authentication replaces the refresh token. |
| V3.3.1 | Signing out ends the session on the server: its refresh token is deleted and its access tokens are refused at once. |
| V3.3.2 | A refresh token is single use (renewing replaces it) and the session ends after 24 hours without use or 30 days in all (12 hours without "Keep me signed in"); both limits are settings. |
| V3.3.3 | A password change ends every other session. |
| V3.3.4 | People see their sessions (device, address, last active) and can end any of them; administrators can too. |
| V3.7.1 | The password and two-factor changes need the current password (and a code). |
