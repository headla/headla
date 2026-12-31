# Install Headla

Two ways: [try it on your own computer](#try-it-with-docker), which takes a minute, or put it [on a real server](#on-a-real-server).

## Try it with Docker

Save this as `compose.yaml` in an empty folder:

```yaml
services:
  headla:
    image: headla/headla:0.1.0
    ports: ["127.0.0.1:8800:8800"]
    environment:
      DATABASE_URL: postgres://postgres:only-for-trying@db/postgres
      HEADLA_ALLOW_PLAINTEXT: db,listen
    volumes: ["files:/var/lib/headla/files"]
    depends_on: { db: { condition: service_healthy } }
  db:
    image: postgres:16
    environment: { POSTGRES_PASSWORD: only-for-trying }
    volumes: ["database:/var/lib/postgresql/data"]
    healthcheck: { test: pg_isready -h 127.0.0.1 -U postgres, interval: 2s, retries: 30 }
volumes: { files: , database: }
```

Start it with [Docker](https://docs.docker.com/get-started/get-docker/):

```sh
docker compose up
```

Open <http://localhost:8800/admin> and create your administrator. Your content stays when you stop it with Ctrl+C;
`docker compose down -v` deletes everything.

This file is for trying Headla on your own computer only: its password is public, and the connections have no TLS. The log warns about
that, and about Redis, which is optional.

## On a real server

This part takes a server with nothing on it to a running Headla behind HTTPS. The commands are for Ubuntu 24.04; on another
system only the names of the packages differ.

1. Install [what Headla needs](#what-headla-needs): PostgreSQL and, if you like, Redis.
2. Install Headla in **one** of three ways: [the binary](#the-binary), [the container image](#the-container-image) or
   [a build from source](#build-from-source).
3. [Check that it runs](#check-that-it-runs).
4. [Create the first administrator](#the-first-administrator), before anyone else can reach the server.
5. [Put a proxy with TLS in front](#behind-a-proxy-with-tls).
6. Go through [what the operator does for a safe server](security/operating.md): ten short points, each with a command that checks it.

The settings of all three ways are the same [environment variables](#environment-variables).

## What Headla needs

| | Version | |
|---|---|---|
| PostgreSQL | 16 | Required. Every change of Headla is tested with PostgreSQL 16; other versions are not tested. |
| Redis | 7 | Optional: a cache. Headla works without it, only slower, and says so in its log. |
| Operating system | Linux (x86_64, aarch64; glibc 2.35 or later: Ubuntu 22.04, Debian 12 or newer), macOS (Apple silicon, Intel), Windows (x86_64) | The container image is for Linux on x86_64 and aarch64. |

Headla is one program. The web admin is inside it, and nothing else has to be installed: no Node.js, no web server, no OpenSSL.

## The binary

### 1. PostgreSQL and Redis

```sh
sudo apt-get update
sudo apt-get install -y postgresql redis-server curl openssl
```

Make a database user and a database. The user needs `CREATEROLE`, because Headla makes the database roles its row-level security
works with; it does not have to be a superuser, and Headla says so at
every start when it is one ([the account of Headla](connections.md#the-account-of-headla)).

```sh
DB_PASSWORD=$(openssl rand -hex 24)
sudo -u postgres psql -v ON_ERROR_STOP=1 <<SQL
CREATE ROLE headla LOGIN CREATEROLE PASSWORD '$DB_PASSWORD';
CREATE DATABASE headla OWNER headla;
SQL
```

Keep this terminal open: a later step writes `$DB_PASSWORD` into the settings.

#### A second project on the same PostgreSQL server

Each project has a user and a database of its own. The database roles that Headla makes, `headla_anon`, `headla_authenticated` and
`headla_retention`, belong to the whole server: the first project makes them at its first start, and the user of the second may not use them
until a superuser says so. Start the first project once, then run this as the superuser (`sudo -u postgres psql`), here for a project
`shop` beside `headla`, with a password of your own:

```sql
CREATE ROLE shop LOGIN CREATEROLE PASSWORD 'another-long-random-password';
CREATE DATABASE shop OWNER shop;
GRANT headla_anon, headla_authenticated, headla_retention TO shop WITH ADMIN OPTION;
REVOKE CONNECT ON DATABASE headla, shop FROM PUBLIC;
```

Without the third line the second project does not start, and its log names the statement to run. **Do not leave out the last line**: both users may
use the same roles, and PostgreSQL lets every user connect to every database unless you take that away. The user of one project could then read
the content of the other.

**Give the second project a Redis of its own too.** Two projects on one Redis share the cache: one could answer a request with the content of the
other. They would also share the counters that stop somebody from guessing passwords. Neither a database number at the end of the address nor
leaving `REDIS_URL` out keeps them apart: the messages between instances ignore the number, and without the variable Headla uses the Redis on
port 6379. These commands start a second Redis on port 6380:

```sh
sudo cp -p /etc/redis/redis.conf /etc/redis/redis-shop.conf
sudo install -d -o redis -g redis -m 750 /var/lib/redis/shop
sudo sed -i -e 's|^port .*|port 6380|' \
  -e 's|^pidfile .*|pidfile /run/redis-shop/redis-server.pid|' \
  -e 's|^logfile .*|logfile /var/log/redis/redis-server-shop.log|' \
  -e 's|^dir .*|dir /var/lib/redis/shop|' /etc/redis/redis-shop.conf
sudo systemctl enable --now redis-server@shop
```

The second Redis keeps its data in a folder of its own (`dir`): two servers that write the same files damage them.
If your settings name an `aclfile` or `include` other files, give the copy its own.

Write `REDIS_URL=redis://127.0.0.1:6380` into the settings of `shop`. If the first Redis already has
[an account of its own](security/operating.md#4-a-redis-account-of-its-own), the copy has the same one: give it another password in
`/etc/redis/redis-shop.conf`, restart `redis-server@shop`, and write that account into the address.

The second project also needs its own settings file, `HEADLA_SECRET`, `HEADLA_FILES_DIR`, system user, service and `--port`.

### 2. The program

Take the version and the platform from the [releases](https://github.com/headla/headla/releases). On an ARM server the platform is
`aarch64-unknown-linux-gnu`.

```sh
VERSION=0.1.0
PLATFORM=x86_64-unknown-linux-gnu
curl -fLO "https://github.com/headla/headla/releases/download/v$VERSION/headla-$VERSION-$PLATFORM.tar.gz"
curl -fLO "https://github.com/headla/headla/releases/download/v$VERSION/SHA256SUMS"
sha256sum --check --ignore-missing SHA256SUMS
tar -xzf "headla-$VERSION-$PLATFORM.tar.gz"
sudo install -m 755 "headla-$VERSION-$PLATFORM/headla" /usr/local/bin/headla
```

`sha256sum` has to answer `OK`. If it does not, delete the download and start again.

### 3. The settings

The settings hold passwords, so only the administrator of the server may read them:

```sh
sudo install -d -m 700 /etc/headla
sudo tee /etc/headla/headla.env > /dev/null <<ENV
DATABASE_URL=postgres://headla:$DB_PASSWORD@127.0.0.1:5432/headla
REDIS_URL=redis://127.0.0.1:6379
HEADLA_SECRET=$(openssl rand -hex 32)
HEADLA_PUBLIC_URL=https://cms.example.com
HEADLA_TRUSTED_PROXIES=127.0.0.1
HEADLA_FILES_DIR=/var/lib/headla/files
ENV
sudo chmod 600 /etc/headla/headla.env
```

Write your own address instead of `https://cms.example.com`. Keep a copy of `HEADLA_SECRET` in a safe place: without it the saved
mail password and the two-factor sign-ins cannot be opened again.

### 4. The service

Headla runs as a user of its own, starts with the server and starts again after a crash:

```sh
sudo useradd --system --home-dir /var/lib/headla --shell /usr/sbin/nologin headla
sudo tee /etc/systemd/system/headla.service > /dev/null <<'UNIT'
[Unit]
Description=Headla
Wants=network-online.target
After=network-online.target postgresql.service redis-server.service

[Service]
User=headla
EnvironmentFile=/etc/headla/headla.env
StateDirectory=headla
WorkingDirectory=/var/lib/headla
ExecStart=/usr/local/bin/headla
# Headla ends its running jobs before it stops when it gets this signal.
KillSignal=SIGINT
Restart=on-failure
# Each connection of a client is an open file; the usual 1024 leave room for 512 of them.
LimitNOFILE=16384

[Install]
WantedBy=multi-user.target
UNIT
sudo systemctl daemon-reload
sudo systemctl enable --now headla
```

`LimitNOFILE` is how many files and connections the program may have open. Headla never takes more connections than it leaves room for
([connections.md](connections.md#what-one-client-can-hold)).

It listens on `127.0.0.1:8800`, which only this server can reach. `sudo journalctl -u headla` shows its log. The first start makes the
tables, which takes a few seconds; then [check that it runs](#check-that-it-runs).

## The container image

For a real server. `headla/headla` holds the same program, for x86_64 and aarch64. It runs as an unprivileged user and has no shell. You need
[Docker](https://docs.docker.com/engine/install/) with Compose 2.23.1 or newer (`docker compose version` shows it):

```sh
sudo apt-get update
sudo apt-get install -y docker.io docker-compose-v2 curl openssl
```

Make a folder with the passwords and one file that describes the three containers:

```sh
sudo install -d -m 700 -o "$USER" /opt/headla
cd /opt/headla
cat > .env <<ENV
DB_ADMIN_PASSWORD=$(openssl rand -hex 24)
DB_PASSWORD=$(openssl rand -hex 24)
CACHE_PASSWORD=$(openssl rand -hex 24)
HEADLA_SECRET=$(openssl rand -hex 32)
ENV
chmod 600 .env
cat > compose.yaml <<'YAML'
services:
  headla:
    image: headla/headla:0.1.0
    restart: unless-stopped
    # Headla ends its running jobs before it stops when it gets this signal.
    stop_signal: SIGINT
    depends_on:
      db:
        condition: service_healthy
    ports:
      - "127.0.0.1:8800:8800"
    environment:
      DATABASE_URL: postgres://headla:${DB_PASSWORD}@db:5432/headla
      REDIS_URL: redis://headla:${CACHE_PASSWORD}@cache:6379
      # The database and the cache are on the private network below, which no other machine can reach.
      HEADLA_ALLOW_PLAINTEXT: db,cache
      HEADLA_SECRET: ${HEADLA_SECRET}
      HEADLA_PUBLIC_URL: https://cms.example.com
      # The proxy on this server reaches the container from the first address of the private network.
      HEADLA_TRUSTED_PROXIES: 172.30.0.1
    volumes:
      - files:/var/lib/headla/files
  db:
    image: postgres:16
    restart: unless-stopped
    environment:
      # The administrator of the database, `postgres`. Headla does not use that account.
      POSTGRES_PASSWORD: ${DB_ADMIN_PASSWORD}
      DB_PASSWORD: ${DB_PASSWORD}
    configs:
      - source: account
        target: /docker-entrypoint-initdb.d/account.sql
    volumes:
      - database:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U headla -h 127.0.0.1"]
      interval: 3s
      retries: 20
  cache:
    image: redis:7
    restart: unless-stopped
    user: redis
    environment:
      CACHE_PASSWORD: ${CACHE_PASSWORD}
    # Nobody gets in without a password, and the account of Headla may use its own keys only.
    command:
      - sh
      - -c
      - |
        exec redis-server - <<CONF
        user default off
        user headla on >$$CACHE_PASSWORD ~headla:* &headla:* +@read +@write +@connection +@pubsub +@scripting +time -@dangerous
        CONF
configs:
  # PostgreSQL carries this out once, at its first start: the account of Headla, which is no superuser, and its database.
  account:
    content: |
      \getenv password DB_PASSWORD
      CREATE ROLE headla LOGIN CREATEROLE PASSWORD :'password';
      CREATE DATABASE headla OWNER headla;
networks:
  default:
    ipam:
      config:
        - subnet: 172.30.0.0/24
          gateway: 172.30.0.1
volumes:
  files:
  database:
YAML
```

Write your own address instead of `https://cms.example.com`, then start it:

```sh
sudo docker compose up -d
```

Only this server can reach it, on `127.0.0.1:8800`. `sudo docker compose logs headla` shows its log. Two warnings
about connections without TLS are expected: they are the ones inside the private network. Uploaded files are in the volume
`files` and the database in the volume `database`; both stay when the containers are replaced.

Headla uses the account `headla` of the database, which owns its database and is no superuser. The administrator `postgres` is for you:
`sudo docker compose exec db psql -U postgres -d headla` opens the database, without a password, because the command runs inside the container.
The passwords of the database in `.env` count at the first start only;
[operating.md](security/operating.md#with-containers) says how to replace the one of Headla. A project that was made with an older version of this file, with
`POSTGRES_USER: headla`, runs as a superuser: [this is how it leaves it](connections.md#leave-a-superuser).

Next, [check that it runs](#check-that-it-runs).

## Build from source

You need Git, a C compiler and [Rust](https://rustup.rs). The version of Rust, with the WebAssembly target for the web admin, is
named in `rust-toolchain.toml`, and `rustup` installs it by itself.

```sh
sudo apt-get update
sudo apt-get install -y git curl build-essential
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none
. "$HOME/.cargo/env"
git clone https://github.com/headla/headla.git
cd headla
rustup toolchain install
cargo build --release --locked -p headla
sudo install -m 755 target/release/headla /usr/local/bin/headla
```

The result is the same one program, with the web admin inside. Go on with [the binary](#the-binary), without its step 2.

## Check that it runs

```sh
curl -fsS http://127.0.0.1:8800/server/ping
```

The answer is `"pong"`. Until the first administrator exists, every other address of the API refuses with `SETUP_REQUIRED`. After
that, this one looks at PostgreSQL and Redis too:

```sh
curl -fsS http://127.0.0.1:8800/server/health
```

If there is no answer, the log says why. Headla checks these settings before it starts, and stops with a message when it cannot use one:
the secret, the proxies, the rate limits, the certificate, the storage and the limits of the files, the webhook of the log export, and
connections without TLS to another machine.

**Other settings are not checked.** With a value Headla cannot read, `HEADLA_REVISIONS_KEEP`, `HEADLA_ACTIVITY_RETENTION_DAYS`,
`HEADLA_WORKERS`, `HEADLA_LOG_FORMAT`, `RUST_LOG`, `HEADLA_MAIL`, `HEADLA_DEMO` and `HEADLA_DEV` work as if they were not set, and no
message says so. The [table](#environment-variables) names the values they take.

## The first administrator

A new Headla has no accounts and no default password. **Whoever opens it first creates the administrator**, so do this before the
proxy lets other people in.

From your own computer, open a tunnel to the server and then <http://localhost:8800/admin> in the browser:

```sh
ssh -L 8800:127.0.0.1:8800 you@cms.example.com
```

Any other name than `localhost`, an IP address or the host of `HEADLA_PUBLIC_URL` is refused here, so that no other website can send
the setup. **To do the setup through a proxy, set `HEADLA_PUBLIC_URL` to the address people use first** and start Headla again.

The page asks for the name of the project, your email address and a password of at least 15 characters. Without a browser, do the
same on the server. This asks for the password, so it does not stay in the history of the shell:

```sh
read -rsp 'Password: ' PASSWORD
curl -fsS http://127.0.0.1:8800/setup -H 'Content-Type: application/json' --data-binary @- <<JSON
{"project_name": "My project", "email": "you@example.com", "password": "$PASSWORD"}
JSON
unset PASSWORD
```

(A password with `"` or `\` in it needs the browser.) The answer is `{"data":{"done":true}}`, and from then on the setup is closed for good.

## Behind a proxy with TLS

Headla speaks plain HTTP on `127.0.0.1:8800`, and a proxy on the same server speaks HTTPS to the world. Point the name of your site at
the server and open the ports 80 and 443. [Caddy](https://caddyserver.com) gets the certificate and renews it by itself:

```sh
sudo apt-get install -y caddy
sudo tee /etc/caddy/Caddyfile > /dev/null <<'CADDY'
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
CADDY
sudo systemctl reload caddy
curl -fsS https://cms.example.com/server/health
```

`header_up -Forwarded` removes a header in which a visitor could claim another address: Caddy passes it on and writes `X-Forwarded-For` itself,
the only one that Headla reads ([why](auth-security.md#the-client-address-behind-a-reverse-proxy)).

`keepalive 20s` lets Caddy close an idle connection to Headla before Headla closes it itself, after 30 seconds
([why](connections.md#slow-clients)).

`encode` compresses the files of the admin, which Headla sends as they are: a first visit then loads about a third of the bytes. Keep it to
`/admin/`: the answers of the API must stay uncompressed ([why](connections.md#compression)).

Now open `https://cms.example.com/admin` and sign in.

Two settings belong to the proxy, and both are already in the examples above:

* `HEADLA_PUBLIC_URL` is the address people use. Links in email are made with it; without an `https://` address no invite is sent.
* `HEADLA_TRUSTED_PROXIES` is the address the proxy comes from. Without it Headla sees every person at the address of the proxy.

[connections.md](connections.md#behind-a-reverse-proxy) has an example for nginx. Headla can also serve HTTPS itself, without a proxy:
see [Serving HTTPS](connections.md#serving-https).

## Settings

Headla reads its settings from the environment when it starts, so a change needs a restart. The options of the command line
(`headla --help`) choose the address and the port: `--host` and `--port`.

### Environment variables

This is every variable Headla reads. A variable that is not set has the default of the table. [limits.md](limits.md) says what each limit
among them protects and what a caller gets when it is reached.

| Variable | What it does | Default |
|---|---|---|
| `DATABASE_URL` | The address of PostgreSQL. A database on another machine needs TLS ([connections.md](connections.md#postgresql)). | `postgres://postgres@localhost:5432/headla` |
| `DATABASE_CA_FILE` | A PEM file with the certificate authority to trust for TLS to PostgreSQL. | the authorities of the operating system |
| `DB_SCHEMA` | The PostgreSQL schema to work in: a lowercase letter, then lowercase letters, digits or `_`, [no longer than PostgreSQL keeps](limits.md#for-one-value). | the default schema of the database, normally `public` |
| `REDIS_URL` | The address of Redis; `rediss://` for TLS. | `redis://127.0.0.1:6379` |
| `HEADLA_SECRET` | The server secret, at least 32 random bytes (`openssl rand -hex 32`). It signs and seals everything Headla signs and seals. | made once and kept in the database |
| `HEADLA_SECRET_PREVIOUS` | The secrets that `HEADLA_SECRET` replaced, newest first, separated by commas ([how to replace it](connections.md#rotating-the-secret)). | none |
| `HEADLA_KEYRING_FILE` | A file with the secrets, one a line, the current one first; used instead of the two variables above. | none |
| `DATABASE_URL_FILE`, `REDIS_URL_FILE`, `HEADLA_SECRET_FILE`, `HEADLA_SECRET_PREVIOUS_FILE`, `HEADLA_FILES_S3_ACCESS_KEY_FILE`, `HEADLA_FILES_S3_SECRET_KEY_FILE`, `HEADLA_LOG_EXPORT_URL_FILE`, `HEADLA_LOG_EXPORT_SECRET_FILE`, `HEADLA_DEMO_PASSWORD_FILE` | A file that holds the value of the variable of that name without `_FILE`; used instead of that variable ([secrets from files](connections.md#secrets-from-files)). | none |
| `HEADLA_PUBLIC_URL` | The address people use, for links in email, for signing in with a provider and for the [first setup](#the-first-administrator) through a proxy: `https://` or `http://`, a host and perhaps a port and a path. Any other value stops the start. With an `http://` address of another machine no invite and no password reset is sent, unless you allow it ([what may travel unencrypted](connections.md#plain-connections-are-refused)). | the address Headla listens on |
| `HEADLA_TRUSTED_PROXIES` | The proxies whose word about the address of a person is believed: addresses and ranges, separated by commas (`127.0.0.1`, `10.0.0.0/8`). | none |
| `HEADLA_PROXY_HEADER` | The one header in which those proxies name the address of a person: `x-forwarded-for` (with `x-forwarded-proto` for HTTPS) or `forwarded`. The other one is ignored ([why](auth-security.md#the-client-address-behind-a-reverse-proxy)). Any other value stops the start. | `x-forwarded-for` |
| `HEADLA_TLS_CERT` | A PEM file with the certificate and its chain: Headla then serves HTTPS itself. Needs `HEADLA_TLS_KEY`. | none: plain HTTP |
| `HEADLA_TLS_KEY` | A PEM file with the private key of the certificate. | none |
| `HEADLA_ALLOW_PLAINTEXT` | The services and hosts that may be used without TLS, separated by commas ([the names](connections.md#plain-connections-are-refused)). | none: only this machine |
| `HEADLA_ALLOWED_ORIGINS` | The websites whose pages may read the API in a browser, separated by commas (`https://www.example.com`), or `none` ([connections.md](connections.md#websites-that-may-read-the-api)). | every website |
| `HEADLA_OUTBOUND_HOSTS` | The hosts that Headla may call, separated by commas; `*.example.com` stands for every name below that host ([what it covers](connections.md#the-hosts-that-headla-may-call)). A value that cannot be read stops the start. | every host |
| `HEADLA_RATE_LIMIT` | How many reads a minute one caller may make; `0` is no limit. | `600` |
| `HEADLA_RATE_LIMIT_WRITES` | How many writes a minute one caller may make; `0` is no limit. | `120` |
| `HEADLA_MAX_LIMIT` | The most items one answer holds, a whole number above 0 (with the items shown in others, ten times as many); more are read page by page or with the export ([paging](queries.md#paging)). | `10000` |
| `HEADLA_QUERY_SECONDS` | How many seconds one database query of a request may take, from `1` to `86400` ([what happens then](performance.md#the-time-limit-of-a-query)); one of a caller who is not signed in never more than 10. Any other value stops the start. | `30` |
| `HEADLA_PWNED_URL` | The service that knows leaked passwords, asked when that check is on in the settings. A value that is not an `https://` or `http://` address stops the start. | `https://api.pwnedpasswords.com` |
| `HEADLA_FILES_DRIVER` | Where uploaded files are kept: `local` (a folder) or `s3` (a bucket) ([files.md](files.md)). | `local` |
| `HEADLA_FILES_DIR` | The folder of the `local` driver. | `headla-files`, in the folder Headla is started in; `/var/lib/headla/files` in the container image |
| `HEADLA_FILES_S3_ENDPOINT` | The address of the store of the `s3` driver. | none: required with `s3` |
| `HEADLA_FILES_S3_BUCKET` | The bucket of the `s3` driver; it has to exist. | none: required with `s3` |
| `HEADLA_FILES_S3_PREFIX` | What the name of every object starts with. Projects that share a bucket each need a prefix of their own ([files.md](files.md#one-place-for-each-project)). | `headla/` |
| `HEADLA_FILES_S3_REGION` | The region of the bucket (`auto` for R2). | `us-east-1` |
| `HEADLA_FILES_S3_ACCESS_KEY` | The id of the access key for the bucket. | none: required with `s3` |
| `HEADLA_FILES_S3_SECRET_KEY` | The secret of that access key. | none: required with `s3` |
| `HEADLA_FILES_MAX_BYTES` | The largest file that may be uploaded, in bytes. | `26214400` (25 MiB) |
| `HEADLA_FILES_TYPES` | The media types that may be uploaded, separated by commas (`image/*,application/pdf`). | pictures, video, audio, PDF, plain text and CSV |
| `HEADLA_REVISIONS_KEEP` | How many versions of each item are kept; `0` keeps all. Any value that is not a whole number up to 4294967295 (`all`, `-1`) counts as not set: **older versions are then deleted**. | `50` |
| `HEADLA_ACTIVITY_RETENTION_DAYS` | How many days the activity list is kept; `0` keeps it for ever. Any value that is not a whole number up to 4294967295 (`10y`, `-1`) counts as not set: **older entries are then deleted**. | `365` |
| `HEADLA_WORKERS` | `0`, `false` or `no` leaves the background jobs to `headla worker`, which runs as a process of its own. | on |
| `HEADLA_LOG_FORMAT` | `json` writes the log as one JSON object a line. | readable text |
| `RUST_LOG` | What the log holds: `error`, `warn`, `info` or `debug`, for all of Headla or for one part. | `warn,headla::security=info` |
| `HEADLA_LOG_EXPORT_FILE` | A file that also gets every activity entry and security event ([logging.md](security/logging.md)). | none |
| `HEADLA_LOG_EXPORT_URL` | A webhook that gets the same. Needs `HEADLA_LOG_EXPORT_SECRET`. | none |
| `HEADLA_LOG_EXPORT_SECRET` | The key that signs each delivery to that webhook, at least 32 characters. | none |
| `HEADLA_MAIL_TEMPLATES` | A folder with email texts that replace the built-in ones ([email.md](email.md#templates)). | none |
| `HEADLA_MAIL` | For development: `log` writes email to the log and a folder instead of sending it. | email is sent |
| `HEADLA_MAIL_DIR` | That folder. | `target/mail-outbox` |
| `HEADLA_DEMO` | For trying Headla out: `1`, `true` or `yes` adds example content and three accounts to an empty project. Never for a real project. | off |
| `HEADLA_DEMO_PASSWORD` | One password for the three demo accounts, at least 15 characters. | a random one for each, shown once at the start |
| `HEADLA_DEV` | For development: `1` allows `headla db reset`, which **deletes the database**. Never on a real server. | off |

## What to back up

Three things belong together: the PostgreSQL database, the folder or bucket of the files, and `HEADLA_SECRET`. Redis holds nothing that
has to be kept. For a new version, replace the program or the number of the image and start again; [upgrades.md](upgrades.md) says what
an upgrade may change.

## The last step

Headla runs. Some things that keep it safe are not in its hands: the clock, the accounts of the database and of Redis, who may read the files and the log, and
what the server may call. [What the operator does for a safe server](security/operating.md) is the list, and each point has a command that checks it.
