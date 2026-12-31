# Email

Headla sends these messages: an **invite** (an administrator adds a person, who
chooses their own password), a **password reset**, the three messages of an **email change**
(a confirmation link to the new address, a notice to the old one when it is asked for and another
when it is done, see [auth-security.md](auth-security.md)), and notices (the password was changed,
a sign-in from a browser the account has not used before). It also sends a **test email**
from Settings. The code is in `crates/mail` (`headla-mail`, built on `lettre` with
`rustls`, no OpenSSL).

## Set it up

Open **Settings → Email** and fill in:

| Field | Meaning |
|---|---|
| Server, Port | The SMTP server, for example `smtp.example.com` and `587`. A server at [an address that Headla never calls](connections.md#where-headla-never-calls), such as `169.254.169.254`, gets no message; the job on the **Jobs** page says so. |
| Security | `STARTTLS` (usually port 587), `TLS` (usually port 465) or `None` (not encrypted; only for a server on the same machine). The server's certificate is checked against the operating system's trusted roots. |
| User name, Password | Optional. The password is write-only: the page only says whether one is saved. |
| From address | `team@example.com` or `Team <team@example.com>`. |

**Send test email** queues a message to the address you type (your own when empty). It goes
through the job queue like every other message; if it does not arrive, look at the **Jobs**
page for the `mail.send` job and its error. A role limited to some settings needs every email setting in its list to send one.

The same settings are in the API (`GET` and `PATCH /settings`): `smtp_host`, `smtp_port`,
`smtp_security`, `smtp_username`, `smtp_password` (write-only; reads show
`smtp_password_set`) and `mail_from`. They are private columns: only people whose role may
read them see them, and an administrator by default.

**Only an administrator changes them**, signed in or with an API token of that role: whoever chooses the mail server can read every
password reset link. A role with the right to edit the project settings sees these fields locked. A `PATCH /settings` with another value
for one of them is refused with `403` as a whole and saves nothing; a value sent as it is counts as no change. All of this
is decided on the settings as they are stored when the change is written, so another change at the same moment never brings back an older
mail server, password or sender. Such a role can still send a test email, which always goes through the saved server.

The SMTP password is stored **encrypted** (AES-256-GCM, a fresh random nonce each time).
The key is derived (HKDF-SHA256) from the server secret (`HEADLA_SECRET` when set, else the
project's own generated secret) with the purpose "smtp-password". The password is never
logged and never sent back. Changing the server secret makes a saved password unreadable;
type it again.

The public address that links point to is `HEADLA_PUBLIC_URL` (for example
`https://cms.example.com`). Without it, links point to `http://127.0.0.1:8800`.

## Messages are jobs

Nothing is sent inside a request. A service puts the message in the outbox
(`headla_mail::Outbox`) and returns. The message is a row of the `headla_outbox` table that is
written **in the same database transaction as the change that causes it**: an invited person, the
link and the message are committed together, or none of them is (the transactional outbox pattern,
[jobs.md](jobs.md)). A relay moves the row to the queue as a `mail.send` job, and a worker delivers
it. If the queue cannot be written, the row stays in the outbox and the relay tries again, so a
message is never lost between the commit and the queue. A failed delivery (the server is down, a
wrong password) is tried five times in all, with growing waits, then stays in the failed list of the
Jobs page, where it can be retried once the settings are fixed.

Every message has an id that never changes (a UUID, made when the message is written). It names the
outbox row and the job, it is the `Message-ID` header (`<id@domain>`, the domain of the from
address, RFC 5322 section 3.6.4), and it is recorded in `headla_processed_messages`. A job that runs
a second time (a worker stopped before the job was marked done) finds the id and sends nothing.

### A worker that stops after the send

"Sent" and "the job is done" are two writes, and SMTP has no transaction, so a window cannot be closed
completely: a worker that stops after the mail server accepted the message and before Headla wrote
that down cannot know whether it was delivered (RFC 5321 section 4.5.4.1: the sender keeps the message
until the receiver accepts it, so after a lost acknowledgement a receiver may see it twice; the
idempotent consumer pattern, microservices.io, records the id in the same transaction that applies the
message, which a mail server does not allow). Headla makes the window **visible and short-lived** with a
mark made *before* the send, in these steps:

1. Before the mail server is called the id is marked `sending` in `headla_processed_messages`
   (`state`), with the time. After the mail server took the message the mark becomes `done`. A failed
   send removes the mark, so an ordinary retry never waits for it.
2. A run that finds `done` sends nothing. A run that finds a `sending` mark younger than 60 seconds
   (longer than one send can take: 20 seconds a step) assumes another run is on it, sends nothing and
   is retried after the usual wait (5, 10, 20, 40 seconds; after the fifth the job is in the failed list
   of the Jobs page with that reason, where it can be retried).
3. A run that finds a `sending` mark older than 60 seconds knows that the run which made it is gone
   and that the message **may have been delivered**. It takes the mark over (only one run can), writes a
   warning to the server log (`an earlier run of this message stopped before it was recorded as sent`)
   and sends the message **again with the same `Message-ID`**. So the worst case is still at least once,
   never lost, and a receiver that drops a repeated `Message-ID` shows it once. A message that matters
   more than a repeat (a reset link) is better repeated than lost.

A message holds a one-time link, so the job's variables are **sealed** (the same cipher, with
the purpose "mail-jobs"): the payload on the Jobs page shows the address and the template,
never the link.

When email is not ready (no server saved and no log transport), nobody can be invited by
email: the new-user form asks for a password as before.

## Flows

### Invite

An administrator opens **Users → New user**. When email is ready the form offers "Send an
invite by email" (on by default) and asks for no password. `POST /users/invite` makes the
user with the status `invited`, who cannot sign in, and queues the invite. The link, valid 60
minutes, opens a page where the person chooses a password; that makes the account `active`.
"Send the invite again" in the user's menu replaces the old link with a new one, only while the account is still `invited`;
it needs the right to every role of the person, and without it the page shows the button closed, with the reason.

### Forgotten password

The sign-in page links to "Forgot your password?". `POST /auth/password/forgot` answers
`202` with the same text for every address: "If an account exists for that email, we've sent a
reset link." The request takes at least 400 ms either way (the work for a known address is a
queued job, so it does not show in the time), and is counted against the client address and
the email like a failed sign-in ([auth-security.md](auth-security.md)). A link works for 10
minutes, once, and a newer request replaces the older link. `POST /auth/password/set` takes the
secret and the new password, applies the password rules, ends every session of the account,
and queues a "password was changed" notice.

### New device

A successful sign-in from a browser the account has not used before (compared by a SHA-256
digest of the user agent) queues a notice with the time, the browser and the address. The
first sign-in ever of an account sends nothing. The notice is written to the outbox **in the same
transaction as the device row** (`DeviceRepository::seen` takes the message), so a process that stops
in between cannot record the browser without telling the person: the next sign-in from it is still a new
one.

## One-time links

Links are made like API tokens: 244 random bits from the operating system. Only the SHA-256
digest is stored (`headla_one_time_tokens`), with the purpose, the account, the address and the expiry.
An invite or reset link works only while the account has the address it was sent to, and a new password or a new
address of the person ends their open invite and reset links.
The secret stands after a `#` (`/admin/set-password#token=…`, `/admin/confirm-email#token=…`), so no server and no proxy ever sees
it in an address; the page takes it out of the address bar once it has read it ([auth-security.md](auth-security.md)).
Using a link takes it in one statement, so two requests at once cannot both succeed. A wrong,
expired or used secret has one answer (`401 INVALID_TOKEN`), and wrong guesses are counted
per client address. Reset links last 10 minutes, invites and the confirmation of a new address 60
([limits.md](limits.md#for-each-caller) has the other limits).

## Templates

Each message has a plain-text and a simple HTML version, one folder for each template in
`crates/mail/src/templates/builtin/<id>/` (`en.txt`, `en.html`; `invite`, `reset`, `password_changed`, `new_sign_in`, `email_change_confirm`,
`email_change_notice`, `email_changed`, `sign_in_method_changed`, `test`, `account_locked`). The first line of the text file is
`Subject: …`; `{{name}}` places are filled with the variables (`project`, `name`, `link`,
`minutes`, `lock_minutes`, `when`, `device`, `ip`, `new_email`) and HTML-escaped in the HTML version. The built-in files
are the defaults.

`when` is the moment of the change, and a template never formats a time itself. It is written in the time zone the person chose in
their profile, else in the project's default time zone, else in UTC, always with the offset of that moment and the name of the zone:
`2026-11-26 00:00 UTC+06:30 (Asia/Yangon)`, or `2026-11-25 17:30 UTC`. So an email says the same time as the admin (WCAG 2.2, SC
3.2.4). The offset, summer time included, is read from the zone rules of PostgreSQL (`offset_at`), so Headla carries no zone rules
of its own; `core/src/time/zone.rs` (`Zone::moment`) writes the text.

### The mark in an email

Every built-in HTML message starts with the Headla mark. Mail clients do not draw SVG, and many block a
picture written into the HTML as a `data:` address, so the message carries a small PNG of the mark
(`crates/mail/src/brand/headla-mark.png`, 96 by 112 pixels, shown at 48 by 56, under 3 KB) as an inline part next to the
HTML (`multipart/related`, RFC 2387), and the HTML shows it with `<img src="cid:headla-mark" …>`. A picture fetched from
the server was the other way, and it was left out: it needs the public address of the project in every message, it fails
for a server that is not reachable from the reader's mail client, and a fetched picture tells the server when, and from
where, a message is opened (a tracking pixel). With the attached picture nothing is fetched when a message is read.

The PNG is cropped to the mark, so its left edge is the picture's edge and lines up with the text below, and the thin
orbit ring is drawn about four times as wide as in the brand file so it still shows at 48 pixels. It has an opaque white
ground, so the near-black core stays visible when a client paints its own dark background. The header is a one-row
table: the picture, with its size set and an empty `alt`, and the word "Headla" as live text beside it in the brand ink
(22 px, bold); the 12 px gap belongs to the picture's cell. A client that leaves a blocked picture out still shows the word at the text edge, and
a screen reader reads the word once. (A browser draws its own placeholder for a sized picture that failed to load; mail clients that block images do not load it at all.) The plain-text version has no picture.
Only a message whose HTML names `cid:headla-mark` carries the PNG: a template from a folder that leaves the image out
sends none. The PNG is drawn from `admin/assets/brand/headla-mark-colour-on-light.svg` by
`python3 .github/scripts/mail-mark-png.py`; run it again when the mark changes.

To change a text without a new build, point `HEADLA_MAIL_TEMPLATES` at a folder with files of
the same names (`reset.txt`, `reset.html`). Every message is sent in English, whatever
language a person chose for the admin, so name the files without a language code. A template that misses a variable, or uses an
unknown one, is refused.

## Development: the log transport

`HEADLA_MAIL=log` sends nothing. Each message is written to the server log and to the folder
`HEADLA_MAIL_DIR` (default `target/mail-outbox`) as `<time>-<n>.txt` and `.eml`. Open the
file, copy the link. Email counts as ready, so the invite flow works with no SMTP server. A file appears under its final name only
when it is complete (it is written under another name and renamed). The files hold one-time links, so only the account Headla
runs as can read them: the folder is made with the rights `0700` and each file with `0600`. A folder that exists keeps its
rights; close it with `chmod 700`. The server log holds the same text, so keep it as private.

## Security notes (OWASP ASVS 4.0.3, V2.5 credential recovery)

| Item | How it is met |
|---|---|
| V2.5.1 | The secret is only in the email: it is not shown to the administrator and not kept in the clear anywhere (the job's variables are sealed). |
| V2.5.2 | No password hints or knowledge-based questions. |
| V2.5.3 | Recovery never reveals the old password. |
| V2.5.4 | No default or shared accounts. |
| V2.5.5 | The owner gets a notice when the password changes. |
| V2.5.6 | A random secret of 244 bits, only its digest stored, single use, 10 minutes (invite and email change: 60). |
| V2.2.3 | Notice of a sign-in from a new browser. |
