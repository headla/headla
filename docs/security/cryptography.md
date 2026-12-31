# Keys and algorithms

Every key and every algorithm of Headla: what each one is for, who has it, how long it lives, and what happens when an algorithm is broken one day.
The life of a key follows [NIST SP 800-57 Part 1 Rev. 5](https://csrc.nist.gov/pubs/sp/800/57/pt1/r5/final): it is made, kept, used for one purpose, replaced and
destroyed. The page answers OWASP ASVS 5.0.0 V11.1.1 (the policy for keys), V11.1.2 (the inventory), V11.1.4 (the way to new algorithms) and V13.1.4 (when each secret is replaced).
How to set up TLS and how to replace the server secret, step by step, is in [connections.md](../connections.md).

The rules for every key:

- **One key, one purpose.** A key that signs does not encrypt, and the server secret is never used as a key itself.
- **Random, from the operating system.** No key is made from a password or a name. One key comes from it by a detour: the two-factor secret is made by a generator in the server
  process (ChaCha12) that the operating system seeds.
- **Never shown twice.** No key is in a log, in the activity list or in an error. An answer of the API carries one only at the moment it is made, for the
  person who made it. There is one exception, for development only: `HEADLA_MAIL=log` sends no email but writes each message, with its one-time link, to the log
  and to a folder ([logging.md](logging.md)).
- **Replaced on a schedule, and at once when it leaked** or when someone who knew it leaves.
- **Destroyed** by deleting it. A key in the memory of the server is gone when the process ends; Headla does not overwrite the memory. A copy in a backup lives as long as the backup.

## Keys

### The server secret

| Key | Protects | Made | Kept | Who has it | Replaced | Destroyed |
|---|---|---|---|---|---|---|
| `HEADLA_SECRET` | Every key of the next table is made from it | By you: `openssl rand -hex 32`. Headla refuses one that is shorter than 32 bytes or clearly not random | In the settings of the server, or in the file that `HEADLA_KEYRING_FILE` names | You, and the server process | Once a year, with `headla secret rotate` ([how](../connections.md#rotating-the-secret)) | Remove it from `HEADLA_SECRET_PREVIOUS` or the keyring file after the rotation |
| The project's own secret | The same, when you set none | By Headla at the first start, 244 random bits | In the database that it protects (`headla_settings.secret`), so set one of your own; a server that others can reach says so at every start | The server process, and everyone who can read the database or a backup of it | By setting `HEADLA_SECRET`, with the word `project` as the previous secret, and the same rotation | The row stays, but opens nothing in the running database after the rotation; it still opens older backups |

### Keys made from the server secret

Each is 32 bytes, made with HKDF-SHA-256 from the server secret and the purpose, so one says nothing about another. They exist only in the memory of the server process, are
made again at every start, and are replaced and destroyed together with the secret they come from.

| Purpose | What the key does | How long what it protects lives |
|---|---|---|
| `access-token` | Signs access tokens (HMAC-SHA-256) | 15 minutes. After a rotation the old key checks old tokens until you remove the old secret |
| `smtp-password` | Seals the password of the mail server (AES-256-GCM) | Until the password is changed or removed in the settings |
| `totp-secret` | Seals the two-factor secrets (AES-256-GCM) | Until the person or an administrator turns two-factor sign-in off |
| `provider-secret` | Seals the client secrets of the sign-in providers (AES-256-GCM) | Until another client secret is entered |
| `webhook-secret` | Seals the signing keys of the webhooks (AES-256-GCM) | Until the key is renewed or the webhook is deleted |
| `mail-jobs` | Seals the variables of messages that wait to be sent, one-time links among them (AES-256-GCM) | Until 7 days after the message was sent; a message that failed stays until it is sent again |
| `key-id` | Protects nothing: 4 bytes of it are the public name of a secret, in sealed data and in the `kid` of an access token | As long as the secret |

### Keys that Headla makes for people and programs

| Key | Protects | Made | Kept | Who has it | Replaced | Destroyed |
|---|---|---|---|---|---|---|
| Signing key of a webhook (`whsec_…`) | The deliveries: the receiver sees that they come from Headla and are unchanged | At random (244 bits) when the webhook is made | Sealed, in `headla_webhooks` | The server, and the receiver you gave it to. Shown once | Once a year: `POST /webhooks/{id}/secret`; the old key stops working at once ([webhooks.md](../webhooks.md#the-key)) | With the webhook |
| API token | What its role may do | At random (244 bits) | Only its SHA-256 digest, in `headla_api_tokens` | The program you gave it to. Shown once | Before the day it expires, or once a year when it has none: make a new one, then revoke the old one | Revoked in the admin; only the digest stays |
| Refresh token of a session | The session of a person | At random (244 bits) at each sign-in and each renewal | Only its SHA-256 digest, in `headla_sessions`; the digest of one that was replaced or has ended, in `headla_spent_tokens` | The browser of the person (a cookie that scripts cannot read) or the program that signed in | At each renewal | At the sign-out or when the session [times out](sessions-and-authorization.md). The digest stays in `headla_spent_tokens`, to tell an old token from a guess, until a nightly clean-up 31 days later |
| One-time link (invite, new password, new address) | One change of one account | At random (244 bits) | Only its SHA-256 digest, in `headla_one_time_tokens` | The person who gets the email | Never: ask for a new link | When it is used, or after 10 minutes (new password) or 60 minutes (the other two) |
| Ticket of a sign-in with a provider | The step after the provider: the code of the second factor, or a change that asks who you are again | At random (244 bits) | Only its SHA-256 digest, in `headla_one_time_tokens` | The browser of the person | Never: sign in again | When it is used, or after 5 minutes |
| Secrets of a sign-in with a provider that is under way: the `state`, the nonce, the PKCE verifier and the binding to the browser | That the answer of the provider belongs to this sign-in and to this browser | At random (244 bits each) at the start of each sign-in | In `headla_auth_flows`: the `state` and the binding only as SHA-256 digests, the nonce and the verifier as they are, because Headla has to compare the one and send the other | The server; the browser has the `state` and the binding (a cookie that scripts cannot read), the provider the `state` and the nonce, and the verifier at the end | Never: each sign-in has its own | When the provider sends the person back. After 10 minutes they no longer work, and the next sign-in with a provider deletes them |
| Two-factor secret | The second step of a sign-in | At random (160 bits) when the person sets it up | Sealed, in `headla_users` | The server, and the authenticator app of the person | When the person sets it up again, for example on a new phone | When two-factor sign-in is turned off |
| Recovery code | The same, when the phone is lost | At random (48 bits) | Only its Argon2id hash, in `headla_recovery_codes` | The person. Shown once | When the person asks for new codes | When it is used |

### Keys that you bring

Headla uses these and cannot replace them. The commands that check them are in [What the operator does](operating.md).

| Key | Protects | Made | Kept | Who has it | Replaced | Destroyed |
|---|---|---|---|---|---|---|
| Private key and certificate of the server (`HEADLA_TLS_KEY`, `HEADLA_TLS_CERT`) | The connections of browsers and programs | By your certificate program: P-256, P-384 or RSA-3072 and larger ([key types](../connections.md#certificate-key-types)) | In a file on the server, or at the proxy in front of it | You, and the server or the proxy | With every new certificate, before the old one ends; `SIGHUP` reads both files again | Delete the old file. When the key leaked, have the authority revoke the certificate too |
| Password or client certificate of the database account (`DATABASE_URL`) | Everything in the database | By you: `openssl rand -hex 24`, or a client certificate | In the settings of the server | You, the server and PostgreSQL | Once a year ([how](operating.md#3-a-database-account-of-its-own)) | The new password ends the old one |
| Password of the Redis account (`REDIS_URL`) | The cache and the counters of failed sign-ins | By you: `openssl rand -hex 24` | In the settings of the server | You, the server and Redis | Once a year ([how](operating.md#4-a-redis-account-of-its-own)) | The new password ends the old one |
| Keys of the file store (`HEADLA_FILES_S3_ACCESS_KEY`, `HEADLA_FILES_S3_SECRET_KEY`) | The uploaded files in a bucket | By the store | In the settings of the server | You, the server and the store | Once a year: make a new pair at the store, restart Headla with it, then delete the old pair ([files.md](../files.md)) | At the store |
| Key of the log export (`HEADLA_LOG_EXPORT_SECRET`) | The exported log entries: the receiver sees that they come from Headla and are unchanged | By you: `openssl rand -hex 32` | In the settings of the server | You, the server and the receiver | Once a year, at both ends in one go ([log-export.md](../reference/log-export.md)) | The receiver stops accepting it |
| Password of the mail server | Sending email in your name | By your mail provider | Sealed, in `headla_settings` | You, the server and the mail provider | Once a year: change it there, then in the settings | At the mail provider |
| Client secret of a sign-in provider | The exchange of a sign-in code for the identity of a person | By the provider | Sealed, in `headla_auth_providers` | You, the server and the provider | Before the day the provider ends it, or once a year ([sign-in-providers.md](../sign-in-providers.md)) | At the provider |

Two kinds of public keys are not secret, but Headla relies on them. The **certificate authorities** it trusts are those of the operating system, and the ones you add for the database
([connections.md](../connections.md)). The **signing keys of a sign-in provider** are read from the provider over HTTPS at each sign-in and are not stored.

## Algorithms

### Algorithms by library

Headla writes no cipher and no hash function of its own. The one exception is HMAC-SHA-256 for outgoing signatures: a few lines around the SHA-256 of a library, tested with the published values of RFC 4231.

| Library | Algorithms | Used for | Why it is allowed there |
|---|---|---|---|
| `rustls`, `tokio-rustls`, `hyper-rustls` | TLS 1.3 and 1.2 with AWS-LC: X25519MLKEM768, X25519, P-256, P-384; AES-GCM, ChaCha20-Poly1305; RSA and ECDSA signatures of certificates | Every encrypted connection: of browsers to Headla, and of Headla to PostgreSQL, Redis, the mail server, sign-in providers, webhooks, the file store, the receiver of the log export and the check of leaked passwords. With a certificate of its own (`HEADLA_TLS_CERT`) Headla signs each full handshake with that key; at other servers it checks the signature | Every cipher suite is authenticated and forward secret; the first key exchange is post-quantum |
| `aes-gcm` | AES-256-GCM with 96 random bits as the nonce | Sealing the secrets in the database | NIST SP 800-38D. The limit of 2^32 values for one key is far away |
| `hkdf` | HKDF-SHA-256 | One key for each purpose from the server secret | RFC 5869. The input is a random secret, not a password |
| `argon2` | Argon2id, 19 MiB, 2 passes, 1 lane, a salt for each hash | Passwords and recovery codes | RFC 9106, with a cost that the OWASP Password Storage Cheat Sheet recommends |
| `sha2` | SHA-256; HMAC-SHA-256 for signatures | The digests of tokens and links that are stored in their place, the signatures of webhooks and of the log export, requests to the file store (AWS Signature Version 4), PKCE, checksums of files, `ETag` headers and names of cached values, of the counters of failed sign-ins (an email address or a person) and of known browsers | FIPS 180-4 and FIPS 198-1. A digest without a salt is enough for a random value of 244 bits, and is never used for a password. For an email address or the name of a browser it only avoids writing the value itself: whoever guesses the value can check the guess |
| `jsonwebtoken` | HMAC-SHA-256 (HS256) for access tokens; RS256, RS384, RS512, PS256, PS384, PS512, ES256 and ES384 for what a sign-in provider signed | Access tokens, and checking the identity token of a provider | RFC 7518. The algorithm of an access token is fixed in the code, so a token cannot choose a weaker one. Headla signs no token with RSA or ECDSA, it only checks those of a provider |
| `totp-rs` | TOTP: HMAC-SHA-1, 6 digits, 30 seconds; ChaCha12 as a random generator | The codes of authenticator apps, and making their secret | **SHA-1**, because RFC 6238 has it as the default and many apps know no other. The known attacks on SHA-1 make two texts with the same digest; that does not help against HMAC, and a code lives 30 seconds and works once |
| `sha1` | SHA-1 | The optional check of new passwords against known breaches | **SHA-1**, because the service names passwords by this digest. It protects nothing: five of its 40 characters leave the server, and it is never stored |
| `uuid` | Random bits of the operating system | Tokens, links, keys and the names of temporary files; two UUIDs of version 4 are one key | The source is the random generator of the operating system. The time-ordered IDs of version 7 name things and are never a secret |
| `sqlx` | SCRAM-SHA-256; TLS as above; SHA-384 | Signing in to PostgreSQL; the checksums of the migrations | SHA-384 (FIPS 180-4) only notices that a migration was changed after it ran. PostgreSQL chooses the method, and SCRAM-SHA-256 is its default. Do not set `md5` or `password` in `pg_hba.conf`: Headla would answer them too |
| `redis` | TLS as above | The connection to Redis | A connection to another machine without TLS is refused, unless you name it in `HEADLA_ALLOW_PLAINTEXT` |
| `lettre` | TLS as above | The connection to the mail server | The password goes as plain text inside the encrypted connection, as mail servers expect. A mail server on another machine without TLS is refused, unless you name it in `HEADLA_ALLOW_PLAINTEXT` |
| `rcgen`, `chromiumoxide` | Test certificates; TLS of the test browser's driver | Tests only | Not in the program you install |

### Libraries without cryptography

Headla uses these libraries directly too. None of them encrypts, signs, hashes to protect something, or makes a secret:

| Library | Used for |
|---|---|
| `axum`, `tower`, `tower-http`, `http`, `http-body-util`, `hyper-util`, `bytes`, `form_urlencoded` | HTTP requests and answers |
| `tokio`, `futures`, `futures-util`, `async-trait` | Work that runs side by side |
| `serde`, `serde_json`, `thiserror`, `utoipa` | Reading and writing JSON, errors, and the description of the API |
| `tracing`, `tracing-subscriber` | The log |
| `sea-query`, `sea-query-sqlx` | Building SQL |
| `apalis`, `apalis-core`, `apalis-cron`, `apalis-postgres`, `cron` | The job queue and its schedules |
| `casbin`, `cel` | The rules of permissions, and calculated fields |
| `governor` | Counting requests for the rate limits |
| `image`, `qrcode`, `pulldown-cmark` | Pictures, QR codes and Markdown |
| `dioxus`, `gloo-net`, `gloo-timers`, `js-sys`, `wasm-bindgen`, `wasm-bindgen-cli-support`, `wasm-bindgen-futures`, `web-sys` | The admin in the browser |
| `criterion`, `proptest` | Tests and measurements only |

### MD5 in the database

MD5 is broken as a cryptographic hash, and Headla protects nothing with it. PostgreSQL has it built in, and these are the only places that use it, to make a name or to notice a change:

| File | Calls | What for |
|---|---|---|
| `migrations/0001_initial.sql` | 2 | The random part of the name of a search index, and the random part of the new IDs that older roles got once. An index name and a role ID are no secrets |
| `crates/db/src/repositories/model/full_text.rs` | 1 | The random part of the name of a full-text index |
| `crates/db/src/rls/db_roles.rs` | 3 | The mark that shows whether the functions of the `auth` schema are those of this version, so a start writes them again only when they are not. It finds an accident, not an attacker: whoever can change these functions already owns the database |

## The way to new algorithms

An algorithm is replaced in a release of Headla, not by a setting, so no installation can be talked into a weak one. What has to happen to the data depends on where the algorithm is used:

- **Sealed values** start with the version of their format and the name of their key (`v2:<key id>:`). A new cipher gets a new version, the old one can still be opened, and
  `headla secret rotate` seals everything again ([how a version is added](#a-new-version-of-the-sealed-format)).
- **Access tokens** live 15 minutes, so a new signature needs no change to stored data.
- **Password hashes** name their algorithm and cost themselves (`$argon2id$v=19$m=19456,t=2,p=1$…`), so old and new ones can stand side by side. When a release raises the
  cost, the next sign-in with the password renews the stored hash.
- **Digests of tokens** cannot be converted, because the token itself is not stored. New tokens get the new hash, and the old digests are looked up as before until their tokens have ended or been replaced.
- **Signatures of webhooks** name their algorithm in front of the value (`sha256=`), so a second one can be sent beside it while receivers change.
- **TLS** gets new algorithms with the library. Certificates are yours to replace.
- **Authenticator codes** stay with SHA-1 for as long as the common apps do. The way out is another second step, not another hash.

**Quantum computers.** A large one would break RSA and elliptic curves, but not AES-256, SHA-256 or HMAC-SHA-256, which would keep a strength of 128 bits for what Headla does with them. So the data in the
database is not at risk, and the work is in the connections and in signatures:

- **Key exchange is done.** Traffic that is recorded today could be decrypted later, so Headla already offers X25519MLKEM768 (ML-KEM, FIPS 203, together with X25519) first on every TLS 1.3 connection. A client or server that
  does not know it, or only speaks TLS 1.2, still gets a classical exchange.
- **Certificates wait for the public authorities.** A signature cannot be forged after the fact, so there is time. The draft [NIST IR 8547](https://csrc.nist.gov/pubs/ir/8547/ipd) ends
  RSA and elliptic-curve signatures after 2035; change to a post-quantum certificate when your authority offers one.
- **Identity tokens of sign-in providers** are signed with RSA or elliptic curves by the provider. Headla has to follow when providers change.

### A new version of the sealed format

`crates/secrets/src/secret_box.rs` has one table, `VERSIONS`, with an entry for each version: its name, how its key is made from the server secret, and the functions that
seal and open. The first entry seals. Every entry opens the values that carry its name, and no other version is tried for them. The code that seals the password of the
mail server, a two-factor secret or a message does not know which version is in use.

To add one:

1. Write the function that seals and the one that opens. The cipher has to be authenticated, so that a changed value is refused, and comes from a library. What it needs
   beside the key, such as the nonce, goes into the bytes that it returns.
2. Give the version a key of its own: put its name behind the purpose (`smtp-password-v3`; no slash, because these pages read a name with one as a file), so that no key is used by two ciphers. The derivation gives 32 bytes; a cipher with a
   shorter key takes the first of them.
3. Put the entry in front of the others, with the next name (`v3`). Change no other entry and take none out: a database or a backup may still hold a value of it.
4. Add a value that another program sealed in the new version to the recorded values in `crates/secrets/src/secret_box_tests.rs`. The tests fail for a version without one.
5. List on this page the algorithm, the library if it is new, and each new purpose under "Keys made from the server secret": every sealed purpose with the ending of step 2
   (`smtp-password-v3` and so on). The build fails for one without a row, and for a derivation in this file that is not the purpose with a fixed text behind it.

After the update to such a release, new values are sealed in the new version and the old ones still open. The operator runs `headla secret rotate` once, with the same
`HEADLA_SECRET`, and everything is sealed again: the command says that the values are in the new version now, and the `secret_rotated` entry in the activity list names it. An older release cannot open values of the new version, so make a backup before the update.

Look at this page once a year, and whenever NIST or the IETF withdraws an algorithm that is in it. The build fails when the code makes a key
for a new purpose from the server secret (a version of the sealed format with a key of its own makes one for each sealed purpose), uses HKDF outside the one function for it, or gets a library that is not listed here. The keys made for people and programs and the keys that you bring are listed by hand.
