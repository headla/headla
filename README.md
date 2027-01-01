# Headla

**A headless CMS written in Rust.** You describe your content as collections and fields, edit it in a web admin, and any website or
app reads it through a REST API. Everything is in one program; your data stays in your own PostgreSQL.

> **Early alpha:** expect breaking changes before version 1.0.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/admin-dark.webp">
  <img src="docs/pictures/admin-light.webp" alt="The web admin of Headla: an article with its title, text, picture, author and status">
</picture>

## What you get

- **Your own data model.** Each collection is a real PostgreSQL table, with fields, relations, drafts, versions and scheduled changes.
- **A REST API** with filters, sorting, search, related items, totals and CSV export, described by an OpenAPI document.
- **A web admin** at `/admin`, with light and dark themes. No Node.js, nothing else to install.
- **Permissions that PostgreSQL enforces:** roles, access policies, single fields, and rules for rows.
- **Sign-in** with a password, two-factor codes, Google, Microsoft, GitHub or any OpenID provider, and tokens for apps.
- **Files, webhooks, email and background jobs** are part of it.

## Install

**Try it with Docker.** Save this as `compose.yaml` in an empty folder:

```yaml
services:
  headla:
    image: headla/headla:0.1.1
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

```sh
docker compose up
```

Open <http://localhost:8800/admin> and create your administrator. This file is for your own computer only: its password is public.

For a real server, choose one way:

| Way | For |
|---|---|
| [Docker](docs/install.md#the-container-image) | [`headla/headla`](https://hub.docker.com/r/headla/headla) on Docker Hub, with a Compose file that also starts PostgreSQL and Redis |
| [The program](docs/install.md#the-binary) | one file for Linux, macOS or Windows from the [releases](https://github.com/headla/headla/releases) |
| [From source](docs/install.md#build-from-source) | with the Rust toolchain |

To see it with example content, start the program in an empty database with `headla --demo`; the terminal shows the demo logins once.

## Documentation

| | |
|---|---|
| Start | [Install](docs/install.md) · [Guide](docs/guide.md) · [Upgrades](docs/upgrades.md) · [Backups](docs/backups.md) |
| Content | [Data model](docs/data-model.md) · [Controls and formats](docs/controls-and-formats.md) · [Versions and drafts](docs/revisions.md) · [Files](docs/files.md) |
| API | [Reference](docs/reference/api.md) · [Queries](docs/queries.md) · [Errors](docs/problems.md) · [Webhooks](docs/webhooks.md) |
| People | [Permissions](docs/permissions.md) · [Sign-in providers](docs/sign-in-providers.md) · [Email](docs/email.md) |
| Running it | [Connections and secrets](docs/connections.md) · [Limits](docs/limits.md) · [Jobs](docs/jobs.md) · [Performance](docs/performance.md) |
| Security | [What is done and what is not](docs/security/README.md) · [A safe server](docs/security/operating.md) · [Report a weakness](SECURITY.md) |

## Licence

Headla is free to use, change and host yourself, for people and for companies of any size. Every feature is included. You may not sell
Headla, or a service that does the same job, to others. Each release becomes open source under Apache-2.0 two years after it was published.

The licence is the [Functional Source License](LICENSE.md) (FSL-1.1-ALv2); its text is what counts. The name and the logo are reserved:
see [TRADEMARKS.md](TRADEMARKS.md). Questions: contact@headla.com

## Taking part

[CONTRIBUTING.md](CONTRIBUTING.md) says how to report a fault and how to change the code, and [ARCHITECTURE.md](ARCHITECTURE.md) how it
is built. Headla is written and reviewed with the help of AI coding tools; a maintainer decides what is built and released.
