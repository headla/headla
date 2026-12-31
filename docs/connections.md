# Encrypted connections, HTTPS and keys

Headla talks TLS to PostgreSQL, Redis and the mail server, and can serve HTTPS itself, with `rustls`
(no OpenSSL on the machine) and one crypto provider, `aws-lc-rs`. Every one of these connections offers the
hybrid post-quantum key exchange X25519MLKEM768 first and falls back to a classical group (X25519, P-256,
P-384) only when the other side does not support it, or speaks TLS 1.2 only. Traffic of a connection that uses X25519MLKEM768 cannot be
decrypted later by a quantum computer when it is recorded today; that of a connection with a classical group can (NIST IR 8547). Hashes, HMAC, AES-256 and Argon2 are not affected and stay as they are. The same settings apply to the main database pool, the migrations and
the job queue's own pool. This page also says how the server secret is kept, replaced and rotated.

## What Headla connects to

This is every connection that leaves the server, and the one port that is open to others. A firewall has to let through the rows this
project uses, and nothing more ([an example](security/operating.md#8-a-firewall-for-outgoing-calls)). The operator chooses an address with an
environment variable ([the list](install.md#environment-variables)). In three rows a **person** with a right in Headla chooses it, and can so
make the server call a machine of their choice, also one in your own network: the mail server, the sign-in providers and the webhooks. Superusers have
these rights, and nobody else until somebody grants them. [The hosts that Headla may call](#the-hosts-that-headla-may-call) says how you limit that choice, and
[Where Headla never calls](#where-headla-never-calls) what is always refused.

### Every connection

| What for | Who chooses the address | Protocol and port | Time limit | Connections at once | When it does not answer | In the code |
|---|---|---|---|---|---|---|
| **In:** the API and the admin. The only port that Headla opens | The operator: `--host` and `--port` | HTTP, or HTTPS with `HEADLA_TLS_CERT`; TCP 8800 on `127.0.0.1` when nothing else is set | [30 seconds without progress](#slow-clients); 10 seconds for the TLS handshake | No limit of its own; 256 TLS handshakes | Headla itself answers here | `crates/server/src/serve.rs` |
| **Out:** PostgreSQL, for all content and the job queue | The operator: `DATABASE_URL` | PostgreSQL, with TLS to another machine; TCP 5432 or the port in the address | 5 seconds to get a connection; [30 seconds for a query of a request, 10 for one of a caller who is not signed in](performance.md#the-time-limit-of-a-query) | 8 for requests, 4 more for callers who are not signed in (2 for what visitors ask and 2 kept for signing in), and 8 for the job queue, for each running `headla` or `headla worker`; with `DB_SCHEMA` one more for a moment at the start | The start stops with the reason. Later a request that gets no connection is answered `503` with the code [`TEMPORARILY_UNAVAILABLE`](problems.md#temporarily_unavailable): when all 8 are taken, and for a caller who is not signed in when the 2 of visitors are, or for a sign-in the 2 kept for it | `crates/db/src/pool.rs` (3 places) |
| **Out:** PostgreSQL, to make the database new (`headla db reset`, for development only) | The operator: `DATABASE_URL`; the connection goes to the database `postgres` of that server, after a short one to the project's own database that reads its ID | As above | 5 seconds to connect | 1 at a time | The command stops with the reason; when the ID cannot be read, nothing is dropped; only a database that does not exist or holds no ID gets a new one | `crates/db/src/reset.rs` (2 places) |
| **Out:** Redis, the cache and the counters that instances share | The operator: `REDIS_URL` | Redis, with TLS to another machine; TCP 6379 or the port in the address | 2 seconds to connect, 0.3 seconds for an answer | 1 for commands, and 1 more in `headla` for messages between instances | Headla goes on without it, slower, and tries again after 5 seconds | `crates/cache/src/lib.rs` |
| **Out:** the mail server | An administrator, in the project settings | SMTP with STARTTLS or TLS; the port in the settings, usually TCP 587 or 465 | 20 seconds for each step | 1 for each message, closed after it; at most 4 in each process that runs jobs | The message is tried five times in all, then it is in the failed list of the [Jobs page](jobs.md) | `crates/mail/src/transports/smtp.rs` |
| **Out:** sign-in providers, while somebody signs in with one | An administrator, on the page of the sign-in providers; the provider's own discovery document names further addresses | HTTPS; TCP 443 or the port in the address; `http://` only on this machine | 10 seconds for each call | 1 for each sign-in under way, no limit in all | That sign-in fails; the other ways to sign in work | `crates/services/src/auth/providers/real.rs` |
| **Out:** [webhooks](webhooks.md) | A person with `insert` or `update` on `headla:webhooks` | HTTPS; TCP 443 or the port in the address; `http://` only on this machine | 10 seconds for each attempt | At most 4 deliveries in each process that runs jobs, and 1 for each test that a person sends | The delivery is tried six times in all, then it is in the failed list of the Jobs page. A test is tried once | `crates/services/src/automations/deliver.rs` |
| **Out:** the check for leaked passwords, when a person switched it on in the settings | The operator: `HEADLA_PWNED_URL`, else `api.pwnedpasswords.com` | HTTPS; TCP 443 or the port in the address | 3 seconds | 1 for each password that is being chosen, no limit in all | The password is accepted, and the server log says that it was not checked | `crates/server/src/pwned.rs` |
| **Out:** the [log export](security/logging.md#sending-the-logs-to-a-separate-system) | The operator: `HEADLA_LOG_EXPORT_URL` | HTTPS; TCP 443 or the port in the address | 15 seconds for each batch | 1 for each running `headla` or `headla worker` | Nothing is lost: the same entries are sent again on the next pass, every 2 seconds | `crates/services/src/activity/export/sinks/webhook.rs` |
| **Out:** a [files store](files.md) (the `s3` driver) | The operator: `HEADLA_FILES_S3_ENDPOINT`; for a store of Amazon the name of the bucket stands in front of the host | HTTPS; TCP 443 or the port in the address | 60 seconds for each request; the start of Headla waits 5 seconds for the store, then goes on with a warning | 1 for each request to the store, no limit in all | The upload or the download fails with a `500`; everything else works | `crates/services/src/files/s3.rs` |
| **Out:** the look-up of the host names above (DNS) | The operator: the name servers of the operating system | DNS; port 53, UDP and TCP | The limit of the connection that needs the name | The operating system decides | The connection fails like one to a server that does not answer | `crates/net/src/resolver.rs`, `crates/mail/src/transports/smtp.rs` |

The last column names the file that makes the connection, and the number of places in it when there is more than one.

HTTPS becomes plain HTTP, and PostgreSQL, Redis and SMTP go without TLS, only where the next section allows it.

## Plain connections are refused

A connection to **another machine** without TLS lets anyone on the path read the passwords, tokens
and one-time links in it. So at start-up (and, for mail, when a message is sent) Headla refuses
what could travel unencrypted unless the operator names it in `HEADLA_ALLOW_PLAINTEXT`
(OWASP ASVS 5.0.0 V12.2.1, V12.3.1 and V12.3.2; RFC 8314 section 5.2):

| Connection | Refused when the host is not this machine and… | Default for a remote host |
|---|---|---|
| The listener (`--host`) | the address is not this machine (`0.0.0.0`, `::`, a LAN address) and there is **neither** a certificate (`HEADLA_TLS_CERT`) **nor** a trusted proxy (`HEADLA_TRUSTED_PROXIES`) | serve HTTPS, or listen on `127.0.0.1` behind a proxy |
| PostgreSQL (`DATABASE_URL`) | `sslmode` is `disable`, `allow` or `prefer` (the connection can be plain), or `require` (it is encrypted, but the server's certificate is not checked) | no `sslmode` means `verify-full` |
| Redis (`REDIS_URL`) | the scheme is `redis://` | use `rediss://` |
| Mail server (Settings → Email) | the security is `none` (the message fails for good, with the reason on the Jobs page) | `STARTTLS` or `TLS` |
| Breach check (`HEADLA_PWNED_URL`) | the address is `http://` | `https://` |
| Files store (`HEADLA_FILES_S3_ENDPOINT`) | the address is `http://`: the files and the signed requests would travel in clear | `https://` |
| Links in email (`HEADLA_PUBLIC_URL`) | the address is `http://`: no invite or reset is sent, because its link would carry a one-time secret in clear (OWASP Forgot Password Cheat Sheet, "URL Tokens") | `https://` |

*This machine* is `localhost`, `127.0.0.0/8`, `::1` or a unix socket: nothing leaves the machine, so
development needs no setting. The refusal says which value, which host, and how to allow it.

A `HEADLA_PWNED_URL` or a `HEADLA_PUBLIC_URL` that is no web address at all (no `https://` or `http://` in front, no host, a user
name, a query) stops the start too, and the message names the variable. Nothing in `HEADLA_ALLOW_PLAINTEXT` allows it.

For PostgreSQL the rule looks at the machine that is reached, not only at the name in the address: `?hostaddr=10.0.0.5` in `DATABASE_URL`,
or `PGHOSTADDR=10.0.0.5` in the environment, makes the connection one to another machine, also when the host is `localhost`. To allow it,
name that address. With `verify-full` the certificate still has to name the host. A `hostaddr` on this machine with a host on another one
is a tunnel, and is judged by the host.

The `sslmode` that counts is the one the connection is made with: of several in one address the last one, also when it is written
`ssl-mode`. The mode may be in capitals (`sslmode=VERIFY-FULL`), the name may not: `SSLMODE=verify-full` is ignored, as if the
address had no mode.

`headla db reset` makes the same checks for PostgreSQL, Redis, the breach check, the files store and the log export before it connects,
and reads the secret, web address and limit settings with them: when one of these would stop a start, nothing is dropped. It opens no
listener, so it does not check the address `headla serve` listens on or its certificate.

`HEADLA_ALLOW_PLAINTEXT` takes service names (`postgres`, `redis`, `smtp`, `pwned`, `links`, `listen`, `files`,
`export`) and host names, separated by commas: `HEADLA_ALLOW_PLAINTEXT=redis,db.internal`. A host name allows
every service on that host. Whatever it allows is logged as a warning at start-up.

**The listener.** `headla --host 0.0.0.0` with no certificate and no trusted proxy would serve passwords
and tokens in clear to the network, and nothing in the address says that a proxy in front ends TLS, so
the start stops with a message (OWASP ASVS V12.2.1; OWASP REST Security Cheat Sheet, "HTTPS": secure REST
services must only provide HTTPS endpoints). Any one of these makes it start: a certificate and key
(`HEADLA_TLS_CERT`, `HEADLA_TLS_KEY`); a trusted proxy (`HEADLA_TRUSTED_PROXIES`, see "Behind a reverse
proxy"); an address on this machine (`127.0.0.1`, the default); or `listen` (or the address) in
`HEADLA_ALLOW_PLAINTEXT`, which starts with a warning. A demo on a public address needs
`--demo-public` as well.

**`sslmode=require`.** It encrypts, but it does not check who answers, so a machine in the middle can
present its own certificate and read everything (PostgreSQL documentation, "Protection Provided in
Different Modes": `require` does not protect against a man in the middle, `verify-full` does; OWASP ASVS
V12.3.2). It is a managed-service habit, so the refusal says what to do: `sslmode=verify-full`, with
`DATABASE_CA_FILE` when the provider's authority is not a public one (see "Managed services"). Naming
`postgres` or the host in `HEADLA_ALLOW_PLAINTEXT` accepts it with a warning.

## The hosts that Headla may call

Three rows of the table above are addresses that a person enters. `HEADLA_OUTBOUND_HOSTS` names the hosts they may choose from, and Headla then calls
no other (OWASP ASVS 5.0.0 V13.2.4 and V13.2.5):

```
HEADLA_OUTBOUND_HOSTS=hooks.example.com,*.example.org,smtp.example.com
```

Separate the hosts by commas. `*.example.org` stands for every name below `example.org`, also `a.b.example.org`, but not for `example.org` itself nor for
`example.org.evil.test`. An IP address can stand in the list too. Write no `https://`, no port and no path; a name with other letters than a to z goes in its `xn--` form. Without the variable, or
with an empty one, every host may be called. A value that cannot be read stops the start.

| Call | With a list |
|---|---|
| Webhooks | the host has to be listed |
| Sign-in providers | each host has to be listed, also those that the provider's discovery document names |
| The mail server | the host has to be listed |
| The check for leaked passwords | `api.pwnedpasswords.com` has to be listed; the host in `HEADLA_PWNED_URL` does not |
| The log export, a files store | need no place in the list: you name them in `HEADLA_LOG_EXPORT_URL` and `HEADLA_FILES_S3_ENDPOINT` |
| PostgreSQL, Redis | need no place in the list: you name them in `DATABASE_URL` and `REDIS_URL` |

The providers that Headla knows use these hosts:

| Provider | Hosts |
|---|---|
| Google | `accounts.google.com`, `oauth2.googleapis.com`, `www.googleapis.com` |
| Microsoft | `login.microsoftonline.com` |
| GitHub | `github.com`, `api.github.com` |

One of these providers can only be turned on when each of its hosts is listed; the error names the first one that is missing. A provider with another
address of its own needs the host of that address, and those that its discovery document names.

The list is checked twice. A person who saves an address with another host gets an error at that field, which says that the operator has to allow the host. And each call is checked
before a connection is made, so a list that you make shorter counts from the next start on, also for addresses that were saved before. A webhook or a provider whose host you
took away can still be switched off. A refused delivery and a refused message say why in the deliveries of the webhook and on the [Jobs page](jobs.md); a
refused call to a provider or to the service of the leaked passwords is in the server log.

**When the check for leaked passwords is on and its service is not listed**, every password passes that check, as when the service does not answer.

## Where Headla never calls

Webhooks, sign-in providers, the breach check, the log export and a files store all go through one HTTPS client. It never connects to
these IPs, and neither does the connection to the mail server (OWASP ASVS 5.0.0 V1.3.6):

| Refused | Examples | Why |
|---|---|---|
| Link-local | `169.254.0.0/16`, `fe80::/10` | hosting companies hand out the keys of a server at `169.254.169.254` |
| Two single addresses | `100.100.100.200`, `fd00:ec2::254` | some hosting companies hand out the keys of a server there |
| Unspecified | `0.0.0.0`, `::` | names no machine, and leads to this one |
| Multicast | `224.0.0.0/4`, `ff00::/8` | names a group of machines, not a server |

The rule holds for an IP written in the address and for each IP a host name leads to. The name is looked up when the connection is made,
the refused IPs are dropped, and Headla connects to one of the rest, so a name cannot change between the check and the call. When none is
left, nothing is sent and the call fails with the reason. An IPv6 address that carries an IPv4 address is judged by the IPv4 address too, because a
gateway may take it out and call it: `::ffff:169.254.169.254`, `::169.254.169.254`, NAT64 (`64:ff9b::/96`) and 6to4 (`2002::/16`).

Private networks (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `fc00::/7`) and this machine stay reachable, because a receiver there is a
normal case; [a firewall](security/operating.md#8-a-firewall-for-outgoing-calls) can forbid them. It is also the guard for what Headla cannot
know: a NAT64 gateway with a prefix of its own, and another address at which your hosting company hands out keys. The operator alone chooses the
addresses of PostgreSQL and Redis, so the rule does not reach them.

## PostgreSQL

Put `sslmode` in `DATABASE_URL`:

| `sslmode` | Meaning |
|---|---|
| `disable` | No TLS. Fine on one machine; refused for another machine unless allowed. |
| `allow`, `prefer` | TLS when the server offers it, else plain. Not safe against an attacker in the middle. Refused for another machine unless allowed. |
| `require` | TLS, with no check of the server's certificate. Refused for another machine unless allowed (then warned about): use `verify-full`. |
| `verify-ca` | TLS, and the certificate must be signed by a trusted authority. |
| `verify-full` | The same, and the certificate must name the host you connect to. **The default for another machine.** |

```
DATABASE_URL='postgres://headla:secret@db.example.com:5432/headla?sslmode=verify-full'
```

On this machine the library default (`prefer`) stays, so a local PostgreSQL without TLS works.

### The account of Headla

Give Headla an account of its own that owns its database and may make roles, and no more (OWASP ASVS 5.0.0 V13.2.2). A
superuser of PostgreSQL runs this in a new server, with a password of your own (`openssl rand -hex 24`):

```sql
CREATE ROLE headla LOGIN CREATEROLE PASSWORD 'a-long-random-password';
CREATE DATABASE headla OWNER headla;
```

| Right | Needed | Why |
|---|---|---|
| Owner of the database | yes | Headla makes its tables, and changes them with the data model |
| `CREATEROLE` | yes | Headla makes the database roles that the requests of people run in, which have no rights of their own |
| `SUPERUSER` | no | One fault in a query of the server would reach the files of the database host and every other database on it |
| `BYPASSRLS` | no | The account would pass over the row policies of every database on the server |

Headla also starts with an account that has too many rights, and says so at every start: which account it is, which of the
two rights it has, and what is enough. For a database on this machine that is one line that begins with `note:`; for another
machine it is a warning and the security event `sys_database_account` ([logging.md](security/logging.md#security-events-in-the-server-log)).
Headla reads the rights of the account itself, not those of roles it is a member of. Without `DATABASE_URL` Headla uses the account
`postgres` on this machine, which is a superuser: that is meant for trying it out.

### Leave a superuser

A project that already runs with a superuser keeps its content and gets the account above. [Back it up](backups.md) first, and then stop Headla, and
`headla worker` too if you run it by itself.

Which way is yours depends on the user in `DATABASE_URL`:

| The user | What to do |
|---|---|
| `headla`, with a `compose.yaml` that has `POSTGRES_USER: headla` | Steps 1, 2 and 3 |
| `postgres`, on a server without containers | Steps 2 and 3 |
| `postgres`, in containers (with Compose, or a container `db` started by itself, as in [backups.md](backups.md#back-up-containers)) | Steps 2 and 3, with the container commands named there |
| Another superuser, which somebody made later | [Take the rights away](#take-the-rights-away) |

PostgreSQL never takes the rights of a superuser from the first account of a server, so in the first three cases Headla gets a new account.

With a compose file of your own (one that is not from the installation page), go to its folder instead of `/opt/headla`, and write the names of your own service
and database where the commands have `db` and `headla` (`-d headla` and `ALTER DATABASE headla`). The new account is `headla` in every case. When the first
account of your server has another name (`POSTGRES_USER: cms`), do steps 2 and 3, and write that name where they have `postgres`: after `-U` and in `'postgres'::regrole`.

1. With containers, the first account has the name that the new one needs. Call it `postgres`, as the present
   [compose file](install.md#the-container-image) does, and give it a password of its own. PostgreSQL renames no account that is connected, so a second
   superuser does it and is removed again:

   ```sh
   cd /opt/headla
   sudo docker compose stop headla
   (umask 077; touch .env; chmod 600 .env; printf '\nDB_ADMIN_PASSWORD=%s\n' "$(openssl rand -hex 24)" >> .env)
   . ./.env
   sudo docker compose exec -T db psql -U headla -d postgres -v ON_ERROR_STOP=1 -c 'CREATE ROLE mover LOGIN SUPERUSER'
   sudo docker compose exec -T db psql -U mover -d postgres -v ON_ERROR_STOP=1 <<SQL
   ALTER ROLE headla RENAME TO postgres;
   ALTER ROLE postgres PASSWORD '$DB_ADMIN_PASSWORD';
   SQL
   sudo docker compose exec -T db psql -U postgres -d postgres -v ON_ERROR_STOP=1 -c 'DROP ROLE mover'
   ```

2. In the same terminal, write the commands that make the account and give it the tables, views, functions and schemas that belonged to `postgres`. The password is
   `DB_PASSWORD`. With the compose file of the installation page, step 1 has read it from `.env`; if you start here, run `cd /opt/headla && . ./.env` first. In every
   other case (a container `db` without Compose, a server without containers, a compose file of your own) make a new one with `DB_PASSWORD=$(openssl rand -hex 24)`.

   With a compose file of your own, make it also when your `.env` has a `DB_PASSWORD` already, because that can be the password of `postgres`. Keep the new one under a
   name of its own, in a file that only you can read:

   ```sh
   (umask 077; touch .env; chmod 600 .env; printf '\nHEADLA_DB_PASSWORD=%s\n' "$DB_PASSWORD" >> .env)
   ```

   Then, in every case:

   ```sh
   umask 077
   cat > move.sql <<SQL
   BEGIN;
   SELECT format('CREATE ROLE headla LOGIN CREATEROLE PASSWORD %L', '${DB_PASSWORD:?}')
   WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'headla')
   \gexec
   GRANT headla_anon, headla_authenticated, headla_retention TO headla WITH ADMIN OPTION;
   ALTER DATABASE headla OWNER TO headla;
   SELECT format('ALTER %s %s OWNER TO headla', kind, name) FROM (
     SELECT 'pg_namespace'::regclass AS class, oid, nspowner AS owner, 'SCHEMA' AS kind, oid::regnamespace::text AS name FROM pg_namespace
     UNION ALL
     SELECT 'pg_class'::regclass, oid, relowner, 'TABLE', oid::regclass::text FROM pg_class WHERE relkind IN ('r', 'p', 'v', 'm')
     UNION ALL
     SELECT 'pg_proc'::regclass, oid, proowner, 'ROUTINE', oid::regprocedure::text FROM pg_proc
   ) AS things
   WHERE owner = 'postgres'::regrole AND oid >= 16384
     AND NOT EXISTS (SELECT 1 FROM pg_depend d WHERE d.classid = class AND d.objid = things.oid AND d.deptype = 'e')
   \gexec
   COMMIT;
   SQL
   ```

   Then carry them out, with containers:

   ```sh
   sudo docker compose exec -T db psql -U postgres -d headla -v ON_ERROR_STOP=1 < move.sql
   rm move.sql
   ```

   or without them:

   ```sh
   sudo -u postgres psql -d headla -v ON_ERROR_STOP=1 < move.sql
   rm move.sql
   ```

   The file makes the account only when it does not exist yet, so it can be carried out again; use the same `DB_PASSWORD` then, because the account keeps
   its first one. The last line of the answer has to be `COMMIT`. After an error nothing of this step has changed. For a container `db` that was started without Compose, write
   `docker exec -i db psql -U postgres -d headla -v ON_ERROR_STOP=1 < move.sql` in the place of the command with `docker compose exec -T db`.

3. With a compose file of your own (one that is not from the installation page), keep it: another file can have other volume names or another major version of
   PostgreSQL, and then the server would start with an empty database, or not at all. Change only the user and the password in `DATABASE_URL`
   (`postgres://headla:${HEADLA_DB_PASSWORD}@…`, with the host and the database as they are), leave the volumes, the image of PostgreSQL and its `POSTGRES_…` settings alone,
   and run `sudo docker compose up -d`. If the whole `DATABASE_URL` stands in your `.env`, write the password itself into it. The rest of this step is not for you.

   With the file of the installation page, write the present [compose file](install.md#the-container-image) in the place of the old one, with your own address and the version of Headla you
   run. Keep `.env`; if the page has a value that yours lacks (`CACHE_PASSWORD`), add it. If `.env` has no `DB_ADMIN_PASSWORD` (step 1 is the only place that adds it),
   add it and set it for the role `postgres`, which the present file needs for `POSTGRES_PASSWORD`:

   ```sh
   printf '\nDB_ADMIN_PASSWORD=%s\n' "$(openssl rand -hex 24)" >> .env
   . ./.env
   sudo docker compose exec -T db psql -U postgres -d postgres -v ON_ERROR_STOP=1 <<SQL
   ALTER ROLE postgres PASSWORD '$DB_ADMIN_PASSWORD';
   SQL
   ```

   Then start it with `sudo docker compose up -d`. Without containers, write the new user and password into `DATABASE_URL`
   (`postgres://headla:…@127.0.0.1:5432/headla`; `echo "$DB_PASSWORD"` shows the password) and start Headla.

The start then says nothing about the account. `docker compose logs headla` can still show the warning of the starts before the move, when the
container is the same one. The warning of a start stands above its own line *Headla is running*, so only the lines of the last start count. Show them with
`docker compose logs --since 1m headla`, right after you started it.

With a container `db` that was started without Compose, there is no compose file: save its settings first (`(umask 077; docker inspect --format '{{range .Config.Env}}{{println .}}{{end}}' headla > headla.env)`, as in
[Go back on the same server](backups.md#go-back-on-the-same-server); they are only in the container and are lost with it, `HEADLA_SECRET` too), then stop and remove the container
`headla` (`docker rm headla`), write the new user and password into `DATABASE_URL` in `headla.env`, and start it again as in [Restore containers](backups.md#restore-containers).

A backup made with the old account (the user `postgres`) gives its tables to that user. When you restore it for the account `headla`, for example to
[go back on the same server](backups.md#go-back-on-the-same-server), Headla starts without rights on its own tables. Restore it as the administrator, `-U postgres`, and then write `move.sql` again as in step 2 and carry it out as above (with Compose, `cd /opt/headla && . ./.env`
first; when `DB_PASSWORD` is no longer set, write `DB_PASSWORD=$(openssl rand -hex 24)`: an account that exists keeps its password). It finds the tables that belong to `postgres` and gives them to `headla`.
Or go back to the old account.

#### Take the rights away

A superuser that is not the first account of the server keeps its name, its password and its tables. Run this as `postgres`, with its name instead of `headla`
after `ROLE` and after `TO`. In a container `db`, run the same lines with `docker exec -i db psql -U postgres -v ON_ERROR_STOP=1` in the place of
`sudo -u postgres psql -v ON_ERROR_STOP=1`:

```sh
sudo -u postgres psql -v ON_ERROR_STOP=1 <<SQL
ALTER ROLE headla NOSUPERUSER NOBYPASSRLS CREATEROLE;
GRANT headla_anon, headla_authenticated, headla_retention TO headla WITH ADMIN OPTION;
ALTER DATABASE headla OWNER TO headla;
SQL
```

### Which authorities are trusted

The operating system's certificate store (the "native roots": macOS keychain, the
`ca-certificates` package on Linux, the Windows store). We use it and not the bundled
`webpki-roots` list because that list's licence (CDLA-Permissive-2.0) is not in our
`cargo deny` policy, and the system store follows what you already manage for the machine.

A server with a private certificate authority (most self-hosted setups, and some managed
services) needs the authority's certificate as a PEM file:

```
DATABASE_CA_FILE=/etc/headla/db-ca.pem
```

With `DATABASE_CA_FILE` and no `sslmode` in the URL the connection is `verify-full`. With an
explicit `sslmode` that one is used (`verify-ca` or `verify-full` use the file).

### Managed services

Download the service's CA bundle and set `DATABASE_CA_FILE` to it, with `sslmode=verify-full`:

| Service | CA |
|---|---|
| Amazon RDS / Aurora | the regional or global RDS bundle |
| Google Cloud SQL | the instance's server CA certificate |
| Azure Database for PostgreSQL | the DigiCert roots in Azure's documentation (often already in the system store) |
| Supabase, Neon | public authorities: the system store is enough, no file needed |

A wrong certificate, a wrong host name or an expired certificate fails the connection at
start-up with the reason (the password is removed from the message).

## Redis

Use the `rediss://` scheme (two s) for TLS:

```
REDIS_URL='rediss://:password@cache.example.com:6380'
```

The server's certificate is checked against the operating system's roots. Redis is only a cache:
when it cannot be reached (or the certificate is refused) Headla keeps working without it and
logs the reason. `redis://` to another machine is refused (see above).

## Serving HTTPS

Headla can end TLS itself:

```
HEADLA_TLS_CERT=/etc/headla/fullchain.pem     # the certificate and the chain, PEM
HEADLA_TLS_KEY=/etc/headla/privkey.pem        # the private key, PEM
HEADLA_PUBLIC_URL=https://cms.example.com
headla --host 0.0.0.0 --port 443
```

Both files or neither; a missing, unreadable or mismatched pair stops the start with the file named.
With them there is **no plain-HTTP port**: a plain client gets no answer (OWASP ASVS V12.2.1).

* **Protocols:** TLS 1.3 and TLS 1.2 only, 1.3 preferred (RFC 8446; RFC 9325 section 3.1.1; ASVS V12.1.1).
  rustls has no older version, no compression and no renegotiation, and 0-RTT early data is off.
* **Key exchange:** X25519MLKEM768 first, then X25519, P-256 and P-384 for a client that does not offer it.
  Current browsers, OpenSSL 3.5 and Go 1.24 offer it already. TLS 1.2 has no post-quantum group.
* **Cipher suites:** rustls's defaults: the TLS 1.3 AEAD suites and, for 1.2, only ECDHE with AES-GCM or
  ChaCha20-Poly1305, so every suite is forward secret and none is CBC (RFC 9325 section 4.2; V12.1.2).

* **Certificate:** Headla serves what you give it. ASVS V12.2.2 asks for a publicly trusted
  certificate; get one from a public authority (Let's Encrypt through ACME is the usual way) and renew it
  before it expires.
* **`SIGHUP`** reads both files again, with no restart: `kill -HUP $(pidof headla)` after a renewal
  (certbot's `--deploy-hook`). New connections use the new certificate; open ones are not cut. A pair
  that cannot be read or does not match is logged and the running certificate stays.
* **Slow clients** cannot hold the listener: each handshake has 10 seconds and the number at once is capped. What comes after it has
  the [limits of every connection](#slow-clients).

### Certificate key types

A certificate key of **P-256 (`prime256v1`), P-384 (`secp384r1`) or RSA-3072 or larger** gives 128-bit
security or more ([NIST SP 800-57 Part 1 Rev. 5](https://csrc.nist.gov/pubs/sp/800/57/pt1/r5/final),
table 2). RSA-2048 gives only 112 bits: do not use it for a new certificate.

No classical key is safe for good. The draft
[NIST IR 8547](https://csrc.nist.gov/pubs/ir/8547/ipd) plans the end of RSA and elliptic-curve signatures:
keys of 112-bit security (RSA-2048, P-224) are deprecated after 2030, and all of them, keys of
P-256, P-384 and RSA-3072 included, are disallowed after 2035. Plan to move to post-quantum certificates
when public authorities issue them. This command lists the key of every certificate in the chain file
(`prime256v1` is P-256; an RSA key shows its size in bits):

```
openssl crl2pkcs7 -nocrl -certfile /etc/headla/fullchain.pem | openssl pkcs7 -print_certs -text -noout \
  | grep -E "Subject:|Public-Key:|ASN1 OID:"
```

To check the chain a running server sends, save it with one command and use `chain.pem` in the
command above:

```
openssl s_client -connect cms.example.com:443 -showcerts </dev/null 2>/dev/null \
  | sed -n '/BEGIN CERT/,/END CERT/p' > chain.pem
```

With a reverse proxy in front of Headla, the proxy's certificate is the one browsers see, so run the
same check there. Let the proxy offer post-quantum key exchange (X25519MLKEM768) as in the
[proxy examples](#behind-a-reverse-proxy): traffic of a connection that uses it cannot be read later when it is recorded today.

### Strict-Transport-Security

An answer, from the API or the admin, carries `Strict-Transport-Security: max-age=31536000;
includeSubDomains` (RFC 6797) **only when it went out over a secure connection**: Headla's own TLS, or
a connection from a proxy listed in `HEADLA_TRUSTED_PROXIES` that says the client used HTTPS
(`X-Forwarded-Proto: https`, or `Forwarded: proto=https` with `HEADLA_PROXY_HEADER=forwarded`; the last proxy's word counts). RFC 6797 section
7.1 forbids the header over plain HTTP, and a client cannot fake it: from any other peer the headers are
ignored. There is no `preload`; that is for the site's owner to decide.

## Slow clients

A client that sends its request or reads the answer too slowly, by accident or on purpose, does not keep its connection (OWASP ASVS
5.0.0 V15.2.2). The limits are the same over plain HTTP and over TLS, and they are constants of `crates/api/src/http/edge.rs`
([limits.md](limits.md#for-the-whole-server) has the other limits):

| What | Limit | When it is over |
|---|---|---|
| The line and the headers of a request (`HEADERS_LIMIT`) | 30 seconds for all of them together | The connection is closed, without an answer |
| A body that stands still (`BODY_PAUSE_LIMIT`) | 30 seconds without a byte | `408` with the code [`BODY_TOO_SLOW`](problems.md#body_too_slow), then the connection is closed |
| A whole body that is no upload (`BODY_LIMIT`) | 60 seconds, however it moves | The same `408` |
| An answer that stands still (`ANSWER_PAUSE_LIMIT`) | 30 seconds in which the client takes in nothing | The connection is reset; the answer stays incomplete |
| A whole answer that is no file (`ANSWER_LIMIT`) | 60 seconds of waiting for the client in all, and a second more for each part of the size below that it takes in | The same |
| What adds that second (`ANSWER_BYTES_A_SECOND`) | 32 KiB | |

A slow upload that keeps moving goes on for as long as it takes: every byte starts the time of the body again.
A slow download of a file goes on in the same way. A list or an export has a time that grows with what the client takes in, so a client on a slow
line gets all of it, and one that takes a few bytes now and then does not hold it for hours. Only the time in which Headla waits for the
client counts, not the time it takes to read the database. A client that stops reading on purpose, such as a player that has loaded enough of a video, is
disconnected too and asks for the rest with a `Range` request when it needs it.

The limit on an answer does not reach its last part. Once Headla has handed the end of an answer to the operating system, at most the send
buffer of one connection (about 4 MB with the usual settings of Linux, `net.ipv4.tcp_wmem`) and often a whole smaller file, nothing
of Headla waits any more. The connection then ends in the normal way, at once or after the 30 seconds without a further request, and is
not reset, so the system goes on offering those bytes. Linux gives up on a client that takes none of them about six minutes after the end
(measured with its usual settings); a client that takes a few now and then holds them for longer. This costs memory of the system, but no
memory, open file or task of Headla. Where that matters, put a [reverse proxy](#behind-a-reverse-proxy) that limits the connections of each address in front.

A request that comes too slowly, in its headers or its body, is the security event `slow_client`, in the server log and in the counts of `GET /server/security-events`
([logging.md](security/logging.md#security-events-in-the-server-log)). A request whose body stands still also counts for the rate limit, like every other request.

A connection that is kept for a further request waits for its headers in the same way, so it is closed after 30 seconds without
one; that is no security event. A proxy that keeps connections to Headla open should let go of them earlier, or it may send a request on a connection that
is just being closed: `keepalive_timeout 20s;` in the `upstream` block of nginx, `keepalive 20s` in the `transport http` block
of Caddy, as in the [example](#behind-a-reverse-proxy).

## Stopping the server

When Headla is asked to stop (Ctrl+C or SIGTERM), it closes its port at once, so a new connection is refused, and it closes the connections that
wait between two requests. A request whose headers have arrived is open: it gets its whole answer, with `Connection: close`, over plain HTTP
and over TLS. A client that had connected before the stop is served too, also when Headla had not taken its connection yet or its TLS
handshake is under way; when nothing has arrived on a connection, Headla waits up to 2 seconds for the first bytes. All of them together have
10 seconds (`REQUESTS_LIMIT` in `crates/server/src/stop.rs`); what is left then is cut, so a
client that never finishes cannot hold the stop. When the web server itself ends by an error, Headla stops with exit code 1, so a service
manager starts it again. The [background jobs](jobs.md#running-workers) stop after that, and the
[log export](security/logging.md#sending-the-logs-to-a-separate-system) makes its last pass at the end, for at most 5 seconds.

## What one client can hold

A client that is quick enough can still open many requests. What it can hold of the server that way has a limit too
(`crates/api/src/http/holds.rs`; [limits.md](limits.md) has every number):

* **The size of a body** depends on who sends it: 64 KiB under `/auth` and `/setup`, where every body has a few fields; 1 MiB for any other
  request of a caller who is not signed in; 10 MiB for who is. A `Content-Length` over it is refused with `413` before a byte of the body is
  read, and so is a body without one as soon as it is larger.
* **The memory of all bodies together** is 64 MiB for signed-in callers and 64 MiB for everybody else, so visitors who fill their part do
  not keep a signed-in person from saving. A body whose `Content-Length` is at most 4 KiB takes no room: signing in and renewing a session, which
  come from nobody known yet, go on too. One person, API token or address has a quarter of its room at most. A body takes room for its
  `Content-Length`, or for the largest size it may have when it has none, before it is read, and keeps it until the request is answered.
  Without room the request waits for up to 5 seconds and then gets `503` with `Retry-After`. Uploads have a room of their own ([files.md](files.md#limits)).
* **The open requests of one address** are 100 at most. A further one gets `429` with the code
  [`TOO_MANY_OPEN_REQUESTS`](problems.md#too_many_open_requests). A request is open until the client has the whole answer, so one that reads slowly counts for as
  long as it reads. `GET /server/ping` is always answered. An IPv6 address counts by its network, as for the rate limits.
* **The connections of the whole server** stay below the open files that the system allows the process, which Headla reads at its start: 512
  files are left for the database, stored files and calls to other machines (a half when the system allows few), and there are never more than
  10,000 connections. A client beyond that waits until another connection ends. Over TLS a client counts from before its handshake, so clients
  that never finish it cannot use up the files either. [install.md](install.md#4-the-service) sets the number for a service. On macOS a program often gets only
  256 files, which leave room for 128 connections; `ulimit -n 16384` in the shell that starts Headla raises that. Windows allows so many
  that the 10,000 connections are the limit. A system that does not tell its number is taken to allow 256 files.

Connections have no limit for each address: one that sends no request is closed after 30 seconds, but somebody who opens thousands of them
again and again can keep others waiting. A reverse proxy that limits the connections of each address keeps such a client away from Headla.
Headla has to know the address behind the proxy (`HEADLA_TRUSTED_PROXIES`), or all visitors share the 100 requests of the proxy.

## Behind a reverse proxy

The other way is to let a proxy end TLS and speak plain HTTP to Headla on a private network (or
`127.0.0.1`). Then:

1. Run `headla` on `127.0.0.1:8800`. A private address works only with `HEADLA_TRUSTED_PROXIES` set (step 3), or
   `listen` named in `HEADLA_ALLOW_PLAINTEXT`: a listener that other machines can reach, with neither a
   certificate nor a trusted proxy, is refused.
2. `HEADLA_PUBLIC_URL=https://cms.example.com`: links in email use it. Without it, or with `http://`, no
   invite or reset is sent, and the start prints a warning.
3. `HEADLA_TRUSTED_PROXIES=127.0.0.1` (the proxy's address or range): the real client address, and
   HSTS, come from the proxy's headers, and only from there. Headla reads `X-Forwarded-For` and `X-Forwarded-Proto`; for a
   proxy that writes `Forwarded` instead, set `HEADLA_PROXY_HEADER=forwarded`.
4. The proxy redirects `http://` to `https://` (Headla has no plain listener to do it), ends TLS 1.2 and
   1.3 only, and sets `X-Forwarded-For`, `X-Forwarded-Proto` and `Host`. It also removes a `Forwarded` header of the client, as both examples
   do: they do not write that header, so whatever stands in it is the client's own claim.

Caddy (gets and renews a public certificate by itself, sets the forwarded headers, and from version 2.10
offers X25519MLKEM768 by itself):

```
cms.example.com {
    encode /admin/* zstd gzip {
        match {
            header Content-Type text/javascript*
            header Content-Type text/css*
            header Content-Type image/svg+xml*
            header Content-Type application/wasm*
        }
    }
    reverse_proxy 127.0.0.1:8800 {
        header_up -Forwarded
        transport http {
            keepalive 20s
        }
    }
}
```

nginx (`ssl_ecdh_curve` with X25519MLKEM768 needs nginx built with OpenSSL 3.5 or later; with an older
OpenSSL, leave that line out. `http2 on;` needs nginx 1.25.1 or later; before 1.25.1, as in Ubuntu 24.04,
leave `http2 on;` out and write `listen 443 ssl http2;`):

```
server {
    listen 80;
    server_name cms.example.com;
    return 301 https://$host$request_uri;
}
server {
    listen 443 ssl;
    http2 on;
    server_name cms.example.com;
    ssl_certificate     /etc/letsencrypt/live/cms.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/cms.example.com/privkey.pem;
    ssl_protocols TLSv1.2 TLSv1.3;
    ssl_ecdh_curve X25519MLKEM768:X25519;
    location / {
        gzip off;
        proxy_pass http://127.0.0.1:8800;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $remote_addr;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header Forwarded "";
        client_max_body_size 10m;
        location /admin/ {
            proxy_pass http://127.0.0.1:8800;
            gzip on;
            gzip_comp_level 6;
            gzip_vary on;
            gzip_types text/javascript text/css image/svg+xml application/wasm;
        }
    }
}
```

`location /admin/` stands inside `location /`, so it takes over the headers that are set there.

### Compression

Headla does not compress what it sends. Both examples let the proxy compress the files of the admin, whose WebAssembly alone is several
megabytes, and nothing else:

- **Only the paths under `/admin/`.** An answer of the API can hold a secret beside a text that the caller chose. When such an answer is
  compressed, its size tells whether the two are alike, so somebody who can make a browser send requests and watch the encrypted
  connection can guess the secret piece by piece ([BREACH](https://www.breachattack.com)). The files under `/admin/` are the same for
  everyone and hold no secret.
- **`gzip off` for the rest.** The settings of the whole nginx can turn compression on for every site, and those that Ubuntu and Debian
  install do.
- **The types are named**, because nginx compresses only HTML by itself. JSON is not among them: it is what the API answers with.

## Websites that may read the API

A page of another website can call the API from a browser, but the browser shows it the answer only when Headla
allows that website (CORS, `Access-Control-Allow-Origin`). By default every website may read what the public role
may read (`*`). For an API that only people inside a company can reach, that is too much: any website a person there
opens could read it. `HEADLA_ALLOWED_ORIGINS` names the websites that may (OWASP ASVS 5.0.0 V3.4.2):

```
HEADLA_ALLOWED_ORIGINS=https://www.example.com,http://localhost:3000
```

| Value | A listed website | Another website |
|---|---|---|
| not set, or empty | | `Access-Control-Allow-Origin: *` |
| origins, separated by commas | its own origin | no header: the browser keeps the answer from the page |
| `none` | | no header |

* An origin is the scheme (`https://` or `http://`), the host and the port when it is not the default one, with **no
  path**, also no `/` at the end. `https://example.com` and `https://www.example.com` are two origins; there is no
  pattern for subdomains. A value that is not a list of origins stops the start and names the entry.
* With a list (or `none`) every answer says `Vary: Origin`, so a cache keeps the answers for two websites apart.
* `Access-Control-Allow-Credentials` is never sent, whatever the setting: a page of another website never gets an
  answer to a request with the cookie. It signs in with a token in the `Authorization` header.
* The admin comes from Headla's own origin and needs no entry.
* The [first-run setup](auth-security.md#first-run-setup) (`/setup`) is for that origin and for programs only: its answers carry none of
  these headers, whatever the setting.
* The list tells browsers what a page may read. It is no access control: a program that is not a browser can call the
  API as before, and what it may read is decided by its role.

## Secrets from files

A secret store or a container platform hands a secret over as a file. A variable, on the other hand, can be read in the environment of the
process by everything that runs under the same account, and it can end in a crash report. So every variable that holds a secret has a second
form, `<NAME>_FILE`: the path of a file that holds the value.

| Variable | Its file | What it holds |
|---|---|---|
| `DATABASE_URL` | `DATABASE_URL_FILE` | The address of PostgreSQL, with its password |
| `REDIS_URL` | `REDIS_URL_FILE` | The address of Redis, with its password |
| `HEADLA_SECRET` | `HEADLA_SECRET_FILE` | The server secret |
| `HEADLA_SECRET_PREVIOUS` | `HEADLA_SECRET_PREVIOUS_FILE` | The secrets it replaced, separated by commas, spaces or line breaks |
| `HEADLA_FILES_S3_ACCESS_KEY` | `HEADLA_FILES_S3_ACCESS_KEY_FILE` | The id of the access key of the file store |
| `HEADLA_FILES_S3_SECRET_KEY` | `HEADLA_FILES_S3_SECRET_KEY_FILE` | The secret of that access key |
| `HEADLA_LOG_EXPORT_URL` | `HEADLA_LOG_EXPORT_URL_FILE` | The address of the webhook of the log export (it often holds a token) |
| `HEADLA_LOG_EXPORT_SECRET` | `HEADLA_LOG_EXPORT_SECRET_FILE` | The key that signs each delivery to it |
| `HEADLA_DEMO_PASSWORD` | `HEADLA_DEMO_PASSWORD_FILE` | The password of the demo accounts |

For example, `DATABASE_URL_FILE=/run/secrets/database_url` with the whole address in that file.

* The value is the content of the file without its last line break. Headla reads it once, when it starts: a changed secret needs a restart.
* **Give each secret one way.** When a variable and its `_FILE` form are both set, or the file is missing, empty or not readable for the
  account of Headla, nothing starts. The message names the variable and never the value. A variable that is there but blank counts as not set.
* When every account of the machine may read the file, Headla starts with a warning that names it. `chmod o-r` takes that right away. Some
  container platforms give their secrets the rights `0444`; most have a setting for it (`mode`, `defaultMode`).

`HEADLA_KEYRING_FILE` is another thing: a file with several server secrets, one a line ([below](#rotating-the-secret)). It cannot be combined with
`HEADLA_SECRET` or `HEADLA_SECRET_PREVIOUS`, in either form. `HEADLA_TLS_KEY` and `HEADLA_TLS_CERT` have always been paths.

## The server secret and its keys

`HEADLA_SECRET` (at least 32 random bytes: `openssl rand -hex 32`) is the root of every key Headla
uses: the key that signs access tokens and the keys that seal the SMTP password, the two-factor
secrets, the client secrets of the sign-in providers, the signing keys of the webhooks and the variables of queued messages (AES-256-GCM,
one key per purpose derived with HKDF, RFC 5869). [Keys and algorithms](security/cryptography.md) lists each of them, with every other key and
algorithm. Without it the project makes a random secret of its own and keeps it in the database.

That is fine on your own machine. On a server that others can reach, whoever gets a copy of the database then has the secret too: they
can read what is sealed with it and sign in as anyone. So a server without `HEADLA_SECRET` (or `HEADLA_KEYRING_FILE`) warns at every start
when it listens on an address that is not this machine's, when `HEADLA_PUBLIC_URL` names another machine, or when
`HEADLA_TRUSTED_PROXIES` names a proxy in front of it.
**Project settings** in the admin shows the same sentence to a person who may read and change all settings; in the API it is `secret_warning`
of `GET /settings`, for a signed-in caller who may read all of them. To move to a secret of your own, follow the steps below with
`HEADLA_SECRET_PREVIOUS=project` as the old one. The warning goes with the first restart that has `HEADLA_SECRET`, but what was sealed
before still needs the old secret until `headla secret rotate` has run.

Each secret has a **key id** (8 hexadecimal characters derived from it; it tells nothing about the
secret). Sealed data is written `v2:<key id>:…` and an access token names its key in the `kid`
header, so after a change old data and old tokens still say which key they need.

### Rotating the secret

Replace the secret on a schedule you set from your risk (NIST SP 800-57 Part 1 Rev. 5 section 5.3 lists
the factors; once a year is a reasonable default, and at once if it leaked or someone who knew it left),
and in any case well before one key has sealed 2^32 values (NIST SP 800-38D section 8.3, far away here).

1. Make the new secret: `openssl rand -hex 32`.
2. Start Headla with the **new** one as current and the **old** one as previous:
   `HEADLA_SECRET=<new>` and `HEADLA_SECRET_PREVIOUS=<old>` (several previous secrets are separated by
   commas, newest first; the word `project` stands for the secret kept in the database, which is what an
   install that never set `HEADLA_SECRET` has been using). The same can be one file,
   `HEADLA_KEYRING_FILE=/etc/headla-keys/keys` with one secret a line, the current one first (`#` lines and
   blank lines are skipped); a keyring file cannot be combined with the two variables. The user `headla` has to be
   able to read it, so it cannot lie in `/etc/headla` ([how to make it](security/operating.md#5-the-server-secret)). Everything still
   works: data sealed with the old key opens, and new data is sealed with the new one.
3. Run `headla secret rotate` once (with the same environment). In **one database transaction** it opens
   every sealed value with whichever key sealed it and seals it again with the current key: the SMTP
   password, every two-factor secret, the client secret of every sign-in provider, the signing key of every webhook, and the messages waiting in the outbox or the queue. If any value
   cannot be opened (its key is not in the keyring) nothing is changed and the command says which. It
   writes a `secret_rotated` entry in the activity list with the key ids, the version of the sealed format and how many values it
   re-sealed (never a secret; OWASP Logging Cheat Sheet: log "use or rotation of cryptographic keys").
4. Remove `HEADLA_SECRET_PREVIOUS` (or the old line of the keyring file) and restart. A second
   `headla secret rotate` re-seals nothing: everything is under the current key.

After an update of Headla that brings a new version of the sealed format, run `headla secret rotate` once without changing the secret: it moves everything
to the new version and says so ([more](security/cryptography.md#a-new-version-of-the-sealed-format)).

Run `headla worker` and `headla` with the same keys; a process that lacks the previous key cannot
open data that is still sealed with it. **Access tokens** are not migrated: they live minutes, those
signed with the old key keep working until step 4 and then expire, and new ones are signed with the new key.
Sessions need not end.

Keep the secret out of the database host's backups of the same disk, out of the repository and out of
logs; a leaked secret is replaced the same way, and then every person with two-factor sign-in can keep
signing in because their secret was re-sealed, not lost.
