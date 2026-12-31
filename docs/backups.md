# Back up and restore

A backup of Headla is three things that belong together. This page says how to save them, how to bring them back on a new server
and how to try that before you need it.

## What has to be saved

| | What it holds | Where it is |
|---|---|---|
| **The database** | Everything except the bytes of the files: collections, items, people, roles, settings, history | The PostgreSQL database in `DATABASE_URL` |
| **The files** | The bytes of the uploaded pictures and documents | The folder in `HEADLA_FILES_DIR`, or the bucket in `HEADLA_FILES_S3_BUCKET` ([files.md](files.md)) |
| **The server secret** | The key that opens what Headla seals before it stores it | `HEADLA_SECRET`, or the file in `HEADLA_SECRET_FILE` or in `HEADLA_KEYRING_FILE`. When none of them is set, Headla made a secret itself and it is in the database |

Save your other settings too (the environment of Headla, a TLS certificate, your own email templates): without them you have to write
them again. Redis is only a cache, so there is nothing in it to save.

### What is lost without the secret

The items, the files, the accounts and the passwords of people do not need the secret. These things are sealed with it, and **nobody can open them again
without it**, not even with the whole database:

- **Two-factor sign-in**: the code of an authenticator app is refused like a wrong code (`401 INVALID_SECOND_FACTOR` at sign-in), and the
  server log names the reason (`two_factor_key_not_opened`). A recovery code still works, once. A person without one needs an administrator to
  [reset it](security/authentication.md).
- **The password of the mail server**: no email goes out until you type it again in *Settings*.
- **The client secrets of the sign-in providers**: signing in with a provider fails until you enter them again.
- **The signing keys of the webhooks**: make a new key for each webhook ([webhooks.md](webhooks.md#the-key)) and give it to the receiver.
- **Emails that were waiting** to be sent.

Headla starts without a warning when the secret is missing or is another one. The faults show later, so check it yourself.

## Back up

The commands are for a server where PostgreSQL and Headla run side by side (with containers, see [below](#back-up-containers)), with the database `headla`, the files in `/var/lib/headla/files`
and the settings in `/etc/headla/headla.env`. Write your own names where they differ. Run them as root (`sudo -i`), one block after the
other. When a command ends with an error, the backup is not complete.

**Take the database first and the files second.** Headla can go on running. A file uploaded in between is then an extra in the files, which
does no harm. The other way round, the database would name a file that the backup does not have. A file that somebody deletes in between is missing
from the backup; stop Headla during the backup if that matters.

1. Make a folder that only root can read. Keep this terminal open: the next steps use `$BACKUP`.

   ```sh
   umask 077
   BACKUP=/var/backups/headla/$(date +%Y-%m-%d-%H%M)
   mkdir -p "$BACKUP"
   ```

2. Save the database:

   ```sh
   sudo -u postgres pg_dump --format=custom headla > "$BACKUP/database.dump"
   ```

3. Save the files. (The folder also holds a small file `headla-project`, the [marker of the project](files.md#one-place-for-each-project). Keep it with the others.)

   ```sh
   tar -C /var/lib/headla/files -cf "$BACKUP/files.tar" .
   ```

4. Check that both can be read. The first number is the parts of the database, the second the files; neither may be 0.

   ```sh
   pg_restore --list "$BACKUP/database.dump" | grep -c -v '^;'
   tar -tf "$BACKUP/files.tar" | grep -c -v '/$'
   ```

5. Show the secret and write it down. Write down the version of Headla too, because a restore needs the same one: an administrator sees it in the
   panel beside *Settings*, as *Server version*.

   ```sh
   grep -E '^[[:space:]]*(export[[:space:]]+)?HEADLA_(SECRET|SECRET_PREVIOUS|KEYRING)(_FILE)?=' /etc/headla/headla.env
   case $? in
     0) ;;
     1) echo 'This file names no secret. Look at the running Headla too.' ;;
     *) echo 'The file could not be read, so this says nothing about the secret.' ;;
   esac
   ```

   The secret can also be set somewhere else: in the systemd unit (`Environment=`, or another `EnvironmentFile=`), in a script that starts Headla (look into
   that one yourself), or in the settings of a container. So when the file shows none, ask the Headla that is running:

   ```sh
   ENVIRON=/proc/$(systemctl show --property MainPID --value headla)/environ
   grep -qazE '^HEADLA_(SECRET|SECRET_PREVIOUS|KEYRING)(_FILE)?=.' "$ENVIRON"
   case $? in
     0) tr '\0' '\n' < "$ENVIRON" | grep -E '^HEADLA_(SECRET|SECRET_PREVIOUS|KEYRING)(_FILE)?=.' ;;
     1) echo 'Headla was given no secret: it is in the database.' ;;
     *) echo 'The running Headla could not be read, so this says nothing about the secret.' ;;
   esac
   ```

   Only the sentence *it is in the database* means that there is nothing more to save. After any other answer, find the secret first.

   **Keep the secret apart from the backup**, for example in a password manager. Whoever has both can open everything that is sealed. If the
   secret is in the database, the backup alone is enough for that. When the name ends in `_FILE`, save the content of that file.

   You need to do this once, and again each time you [replace the secret](connections.md#rotating-the-secret). **Then add the new secret and keep the old
   one**, each with the days it was in use: a backup made before the change opens only with the secret of its own day. Throw an old secret away when
   the last backup from its time is gone.

6. Copy the folder to another machine, encrypted. It holds the email addresses of people, the hashes of their passwords and everything they wrote. A backup
   on the same disk is lost together with the disk.

Other set-ups:

- **PostgreSQL on another machine, or a managed one**: use `pg_dump --format=custom "$DATABASE_URL"` in step 2. `pg_dump` must not be older than the
  server. **The address needs `sslmode=verify-full`**: Headla checks the server without it, but `pg_dump`, `psql` and `pg_restore` do not, and the whole
  database could travel unencrypted or to a wrong server. If the address has no `sslmode`, add `?sslmode=verify-full` at its end (`&sslmode=verify-full`
  when it has a `?` already).
  These programs also have to be told which certificates to trust, with `export PGSSLROOTCERT=…` before the command. For a private certificate authority it is the
  file that Headla has in `DATABASE_CA_FILE`. For a public one it is the word `system` (programs of PostgreSQL 16 or newer), or the file of the
  machine with all public authorities (`/etc/ssl/certs/ca-certificates.crt` on Debian and Ubuntu).
  To restore there, see [PostgreSQL on another machine](#postgresql-on-another-machine).
- **Files in a bucket**: copy every object under the prefix `headla/` (or the one in `HEADLA_FILES_S3_PREFIX`) to another bucket with the tool of your store, after the database, and keep the
  names as they are. A copy that also deletes what is gone at the source is no backup: a mistake would reach it too.

### Back up containers

These commands are for the [image of Headla](releases.md#running-the-image) in a container `headla`, with the volume `headla-files`, and PostgreSQL in a
container `db`. The steps are the same; only the commands of the steps 2 to 5 differ. The image of Headla has no shell and no `tar`, so another
small container reads the volume.

With the `compose.yaml` of [install.md](install.md#the-container-image), Compose puts the name of its folder before each name: write `headla-db-1` instead of `db`,
`headla-headla-1` instead of `headla` in the two `docker inspect` commands, and `headla_files` instead of `headla-files`. The secret and the passwords are in
`/opt/headla/.env`; save that file apart from the backup, as you do with the secret.

`-U postgres` is the administrator of the database, not the account of Headla. If the container `db` was made with another `POSTGRES_USER`, there is no user
`postgres`: write that name after `-U` in every command on this page. With `POSTGRES_USER: headla`, from an older version of our `compose.yaml`, Headla runs as a superuser, and the user is `headla`: back up with `-U headla`
in every command on this page until you [leave it](connections.md#leave-a-superuser). After that move the administrator is `postgres` and `headla` is no superuser, so write
`-U postgres` in the commands of a later restore or go back.

```sh
docker exec db pg_dump -U postgres --format=custom headla > "$BACKUP/database.dump"
docker run --rm -v headla-files:/files:ro debian:12-slim tar -C /files -cf - . > "$BACKUP/files.tar"
```

Check both. Neither number may be 0:

```sh
docker exec -i db pg_restore --list < "$BACKUP/database.dump" | grep -c -v '^;'
tar -tf "$BACKUP/files.tar" | grep -c -v '/$'
```

Show the settings of the container and write down every `HEADLA_…` line and `DATABASE_URL`. When there is no `HEADLA_SECRET`, no
`HEADLA_SECRET_FILE` and no `HEADLA_KEYRING_FILE` in the list, the secret is in the database:

```sh
docker inspect --format '{{range .Config.Env}}{{println .}}{{end}}' headla
docker inspect --format '{{.Config.Image}}' headla
```

The last line is the image with its version. If it ends with `latest`, write down the *Server version* that the admin shows instead.

## Restore on a new server

The new server has PostgreSQL (the same major version or a newer one) and the **same version of Headla** as the backup, with its system user
`headla`. Headla has not been started yet: its first start would fill the database. Run the commands as root. For containers, see
[Restore containers](#restore-containers); for a PostgreSQL that is managed or not on this machine, see
[PostgreSQL on another machine](#postgresql-on-another-machine); to go back on a server that already has the project, see
[Go back on the same server](#go-back-on-the-same-server).

1. Copy the folder of the backup to the new server, and say where it is:

   ```sh
   BACKUP=/var/backups/headla/2026-01-31-0200
   ```

2. Make the database user, the roles and an empty database. The three roles `headla_…` belong to the whole PostgreSQL server, so they are not
   in the backup, and the restore stops without them:

   ```sh
   DB_PASSWORD=$(openssl rand -hex 24)
   sudo -u postgres psql -v ON_ERROR_STOP=1 <<SQL
   CREATE ROLE headla LOGIN CREATEROLE PASSWORD '$DB_PASSWORD';
   CREATE ROLE headla_anon NOLOGIN NOINHERIT NOBYPASSRLS;
   CREATE ROLE headla_authenticated NOLOGIN NOINHERIT NOBYPASSRLS;
   CREATE ROLE headla_retention NOLOGIN;
   GRANT headla_anon, headla_authenticated, headla_retention TO headla WITH ADMIN OPTION;
   CREATE DATABASE headla OWNER headla TEMPLATE template0;
   SQL
   ```

   The database user needs the name it had in the old `DATABASE_URL`, because the tables belong to it. If that was `postgres`, write
   `ALTER ROLE postgres PASSWORD '$DB_PASSWORD';` instead of the first `CREATE ROLE`, and `postgres` instead of `headla` after `TO` and after `OWNER`.

3. Load the database. It is loaded whole or not at all:

   ```sh
   sudo -u postgres pg_restore --exit-on-error --single-transaction --dbname=headla < "$BACKUP/database.dump"
   ```

4. Put the files back, and give them to the user Headla runs as:

   ```sh
   mkdir -p /var/lib/headla/files
   tar -C /var/lib/headla/files -xf "$BACKUP/files.tar"
   chown -R headla:headla /var/lib/headla
   ```

5. Compare the files with the database, which knows the checksum of each one:

   ```sh
   sudo -u postgres psql -d headla -At -F '  ' -c 'SELECT checksum, storage FROM files' > "$BACKUP/checksums"
   (cd /var/lib/headla/files && sha256sum --check --quiet "$BACKUP/checksums") && echo 'Every file is there.'
   ```

   A line with `FAILED` names a file that is missing or damaged; take it from an older backup.

6. Write the settings into `/etc/headla/headla.env`, as they were on the old server, with two differences: `DATABASE_URL` gets the new password
   (`echo "$DB_PASSWORD"` shows it), and `HEADLA_PUBLIC_URL` the new address if it changed. **`HEADLA_SECRET` has to be
   the one of the day of this backup**, not a newer one. If the old server had no `HEADLA_SECRET` that day, set none here either: it came back with the database.

7. Start Headla:

   ```sh
   systemctl start headla
   curl -fsS --retry 10 --retry-connrefused http://127.0.0.1:8800/server/health
   ```

8. Look at it as a person does: sign in at `/admin` with the password you had, with the code of your authenticator app if you use one, and open an item with a
   picture. An accepted code shows that the secret is the right one.

With **files in a bucket**, skip the steps 4 and 5 and copy the objects into the bucket of the new server, under the same names (`headla/…`), **before** you
start Headla.

### Restore containers

The machine has PostgreSQL in a container `db`, with nothing in it yet, and no container `headla`. Make that container without `POSTGRES_USER`, so that its first user is `postgres`: with `POSTGRES_USER=headla`
the first `CREATE ROLE headla` stops with "already exists". (With our `compose.yaml`, see
[below](#restore-with-the-compose-file) first.) Do step 1 above, and then:

1. Make the database user, the roles and an empty database:

   ```sh
   DB_PASSWORD=$(openssl rand -hex 24)
   docker exec -i db psql -U postgres -v ON_ERROR_STOP=1 <<SQL
   CREATE ROLE headla LOGIN CREATEROLE PASSWORD '$DB_PASSWORD';
   CREATE ROLE headla_anon NOLOGIN NOINHERIT NOBYPASSRLS;
   CREATE ROLE headla_authenticated NOLOGIN NOINHERIT NOBYPASSRLS;
   CREATE ROLE headla_retention NOLOGIN;
   GRANT headla_anon, headla_authenticated, headla_retention TO headla WITH ADMIN OPTION;
   CREATE DATABASE headla OWNER headla TEMPLATE template0;
   SQL
   ```

   As in step 2 above, the user needs its old name; if that was `postgres`, change the same lines.

2. Load the database:

   ```sh
   docker exec -i db pg_restore -U postgres --exit-on-error --single-transaction --dbname=headla < "$BACKUP/database.dump"
   ```

3. Fill a new volume with the files, and give them to the user of the image, who has the number 65532:

   ```sh
   docker volume create headla-files
   docker run --rm -i -v headla-files:/files debian:12-slim sh -c 'tar -C /files -xf - && chown -R 65532:65532 /files' < "$BACKUP/files.tar"
   ```

4. Compare the files with the database:

   ```sh
   docker exec db psql -U postgres -d headla -At -F '  ' -c 'SELECT checksum, storage FROM files' > "$BACKUP/checksums"
   docker run --rm -i -v headla-files:/files:ro -w /files debian:12-slim sha256sum --check --quiet - < "$BACKUP/checksums" && echo 'Every file is there.'
   ```

5. Write the settings you saved into a file `headla.env` that only you can read, one `NAME=value` a line and **without quotation marks**, because Docker would take
   them as part of the value. `DATABASE_URL` gets the new password (`echo "$DB_PASSWORD"` shows it). `HEADLA_SECRET` has to be the one of the day of this
   backup; if there was none that day, leave it out. A file named by a variable that ends in `_FILE` has to be mounted at that path, and the user 65532 must be able to read it.

6. Start the same version of Headla, in the network where it reaches `db` under the name in `DATABASE_URL`:

   ```sh
   VERSION=1.2.0
   docker run -d --name headla --network headla -p 8800:8800 --env-file headla.env \
     -v headla-files:/var/lib/headla/files "headla/headla:$VERSION"
   sleep 10
   docker logs headla
   ```

   The log says *Headla is running*. If it does not yet, look again a little later. Then look at it as in step 8 above.

> **Warning.** Never start Headla with an old database on the bucket or folder of a running project. Every night Headla removes the
> files that its database does not name, so it would delete the newer files of the running project. An empty database is another project, and Headla
> does not start with it [on the files of the first one](files.md#one-place-for-each-project); an old copy has the ID of the project, so Headla cannot tell.

### Restore with the compose file

With the `compose.yaml` of [install.md](install.md#the-container-image), the first start of the database makes the user `headla` and the empty database. Only the three
roles are missing.

1. Put `compose.yaml` and the saved `.env` into `/opt/headla`, as [install.md](install.md#the-container-image) has them, with the version of Headla that made the backup.
   `HEADLA_SECRET` in `.env` has to be the one of the day of this backup. The passwords of the database may be new ones. A `.env` that was saved with an older
   compose file has no `DB_ADMIN_PASSWORD`, and then the database does not start with the present file. Add the value that it lacks
   (`cd /opt/headla && printf '\nDB_ADMIN_PASSWORD=%s\n' "$(openssl rand -hex 24)" >> .env`), and `CACHE_PASSWORD` the same way if it is missing. Do not start Headla yet, only the database:

   ```sh
   cd /opt/headla
   docker compose create
   docker compose up -d --wait db
   ```

2. Make the three roles:

   ```sh
   docker exec -i headla-db-1 psql -U postgres -v ON_ERROR_STOP=1 <<SQL
   CREATE ROLE headla_anon NOLOGIN NOINHERIT NOBYPASSRLS;
   CREATE ROLE headla_authenticated NOLOGIN NOINHERIT NOBYPASSRLS;
   CREATE ROLE headla_retention NOLOGIN;
   GRANT headla_anon, headla_authenticated, headla_retention TO headla WITH ADMIN OPTION;
   SQL
   ```

3. Do the steps 2 to 4 of [Restore containers](#restore-containers), with `headla-db-1` instead of `db` and `headla_files` instead of `headla-files`. Leave out
   `docker volume create`: the volume is there.

4. Start Headla with `docker compose up -d`. `docker compose logs headla` says *Headla is running*. Then look at it as in step 8 above.

### PostgreSQL on another machine

This is also the way for a managed PostgreSQL, where the administrator is not a superuser. The administrator needs the right to make roles and databases, and the
server has to allow the extensions `hstore` and `pg_trgm`. `psql` and `pg_restore` run on the machine of Headla and must not be older than the `pg_dump` that made
the backup. Follow [Restore on a new server](#restore-on-a-new-server); only the commands of the steps 2, 3 and 5 differ.

- **Step 2.** Say how the administrator connects, and make the same roles and the empty database. `GRANT headla TO CURRENT_USER` is new here: only a superuser may
  give a database to another user without it.

  ```sh
  ADMIN_URL='postgres://admin:password@db.example.com:5432/postgres?sslmode=verify-full'
  DB_PASSWORD=$(openssl rand -hex 24)
  psql "$ADMIN_URL" -v ON_ERROR_STOP=1 <<SQL
  CREATE ROLE headla LOGIN CREATEROLE PASSWORD '$DB_PASSWORD';
  CREATE ROLE headla_anon NOLOGIN NOINHERIT NOBYPASSRLS;
  CREATE ROLE headla_authenticated NOLOGIN NOINHERIT NOBYPASSRLS;
  CREATE ROLE headla_retention NOLOGIN;
  GRANT headla_anon, headla_authenticated, headla_retention TO headla WITH ADMIN OPTION;
  GRANT headla TO CURRENT_USER;
  CREATE DATABASE headla OWNER headla TEMPLATE template0;
  SQL
  ```

  Before that, `export PGSSLROOTCERT=…` says which certificates to trust, as in [the backup](#back-up): the file of a private authority, or `system` for a
  public one.

- **Step 3.** Load the database as its own user, not as the administrator. Two functions in it belong to `headla_retention`, and without a superuser that role needs
  the right to create in the schema while they are loaded:

  ```sh
  DATABASE_URL="postgres://headla:$DB_PASSWORD@db.example.com:5432/headla?sslmode=verify-full"
  psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -c 'GRANT CREATE ON SCHEMA public TO headla_retention'
  pg_restore --exit-on-error --single-transaction --dbname="$DATABASE_URL" < "$BACKUP/database.dump"
  psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -c 'REVOKE CREATE ON SCHEMA public FROM headla_retention'
  ```

- **Step 5.** Write the list of checksums with this command; the second command of the step stays:

  ```sh
  psql "$DATABASE_URL" -At -F '  ' -c 'SELECT checksum, storage FROM files' > "$BACKUP/checksums"
  ```

To [go back on the same server](#go-back-on-the-same-server), stop Headla, set `BACKUP` and `ADMIN_URL`, and set `DATABASE_URL` to the address in the settings of Headla,
with `sslmode=verify-full` as in [the backup](#back-up).
Then set the present database aside, and load the backup with the three commands of step 3 here:

```sh
psql "$ADMIN_URL" -v ON_ERROR_STOP=1 <<SQL
GRANT headla TO CURRENT_USER;
ALTER DATABASE headla RENAME TO headla_aside;
CREATE DATABASE headla OWNER headla TEMPLATE template0;
SQL
```

At the end, `psql "$ADMIN_URL" -c 'DROP DATABASE headla_aside'` removes what you set aside. All other steps stay as they are.

If Headla itself runs in a container, these commands stay the same. For the files, the settings and the start, use the steps 3, 5 and 6 of
[Restore containers](#restore-containers); in its step 4, write the list with the command of step 5 here.

Two set-ups are not covered without a superuser: a project whose user in the old `DATABASE_URL` was `postgres`, and one with `DB_SCHEMA` set.

### What comes back with it

A restore brings back the day of the backup, also where that is not wanted. People and API tokens that were removed since then work again, old passwords
are valid again, and rights that were taken away are back. Go through *Users*, *Roles & permissions* and the API tokens before you let people in. The messages, webhooks and
scheduled changes that were waiting on that day run when Headla starts.

After a break-in, also [replace the secret](connections.md#rotating-the-secret) and the passwords.

## Go back on the same server

This is the way back after an upgrade that went wrong, or after a mistake that destroyed content. The server already has the roles of the database, so
they stay as they are. The present database and files are set aside, not deleted, until you have seen that the restore is good. The disk needs room for both.

1. Stop Headla, and `headla worker` too if you run it by itself. Say which backup you want:

   ```sh
   systemctl stop headla
   BACKUP=/var/backups/headla/2026-01-31-0200
   ```

2. Set the present database aside and make an empty one. The owner is the user in `DATABASE_URL`:

   ```sh
   sudo -u postgres psql -v ON_ERROR_STOP=1 <<SQL
   ALTER DATABASE headla RENAME TO headla_aside;
   CREATE DATABASE headla OWNER headla TEMPLATE template0;
   SQL
   ```

   If it says that other users are using the database, a program is still connected to it: stop that one too.

3. Load the database of the backup:

   ```sh
   sudo -u postgres pg_restore --exit-on-error --single-transaction --dbname=headla < "$BACKUP/database.dump"
   ```

4. Set the present files aside and put those of the backup in their place:

   ```sh
   mv /var/lib/headla/files /var/lib/headla/files-aside
   mkdir /var/lib/headla/files
   tar -C /var/lib/headla/files -xf "$BACKUP/files.tar"
   chown -R headla:headla /var/lib/headla/files
   ```

   If the folder is a disk of its own, `mv` refuses. Then copy its content to another place first, and leave out the `mv` and the `mkdir`.

5. Compare the files with the database, as in step 5 of [Restore on a new server](#restore-on-a-new-server).

6. After an upgrade, install the old version of Headla again: **the one that made the backup**. If you replaced the secret since then, put the secret of
   that day back into `/etc/headla/headla.env`. Everything else in that file stays, also the password of the database.

7. Start Headla. It empties its cache in Redis by itself when it starts.

   ```sh
   systemctl start headla
   curl -fsS --retry 10 --retry-connrefused http://127.0.0.1:8800/server/health
   ```

8. Look at it as in step 8 of [Restore on a new server](#restore-on-a-new-server), and read [What comes back with it](#what-comes-back-with-it).

9. When you are sure that you need nothing more from the time after the backup, remove what you set aside:

   ```sh
   sudo -u postgres dropdb headla_aside
   rm -r /var/lib/headla/files-aside
   ```

With **files in a bucket**, leave out the steps 4 and 5. Before step 7, copy the objects that are missing in the bucket back from your copy. Headla later removes the
files that were uploaded after the backup, so copy the bucket first if you want to keep them.

**With containers**, the order is the same:

1. Say which backup you want, and save the present settings into the file `headla.env`. They are only in the container, so they are lost when it is removed:

   ```sh
   umask 077
   BACKUP=/var/backups/headla/2026-01-31-0200
   docker inspect --format '{{range .Config.Env}}{{println .}}{{end}}' headla > headla.env
   cat headla.env
   ```

   Go on only when you see `DATABASE_URL` with its password in the list. Write down the ports, the network and the mounted files too, if they differ from step 6 of
   [Restore containers](#restore-containers); `docker inspect headla` shows them.

   Now stop and remove the container; its volume stays. If you run `headla worker` in a container of its own, do the same with that one first (`docker ps` shows its
   name), because an open connection stops step 2:

   ```sh
   docker stop headla && docker rm headla
   ```

2. Set the database aside and make an empty one:

   ```sh
   docker exec -i db psql -U postgres -d postgres -v ON_ERROR_STOP=1 <<SQL
   ALTER DATABASE headla RENAME TO headla_aside;
   CREATE DATABASE headla OWNER headla TEMPLATE template0;
   SQL
   ```

3. Do the steps 2 to 6 of [Restore containers](#restore-containers) with a **new** volume: write `headla-files-restored` instead of `headla-files` in every command. Step 5
   is done already: `headla.env` has the present settings with the present password of the database. Only if you replaced the secret since the backup, put the secret of
   that day back into it. `VERSION` is the version that made the backup. Start `headla worker` again in the same way, if you had one.

4. When you are sure, remove what you set aside:

   ```sh
   docker exec db dropdb -U postgres headla_aside
   docker volume rm headla-files
   ```

**With the `compose.yaml`** of [install.md](install.md#the-container-image), the settings are in the two files, so nothing is lost with a container. In step 1, only set `BACKUP`
and run `docker compose stop headla` in `/opt/headla`. Do step 2 with `headla-db-1` instead of `db`. For step 3, write `files-restored` instead of `files` in both places of
`compose.yaml` and run `docker compose create`; then do the steps 2 to 4 of [Restore containers](#restore-containers) with `headla-db-1` and `headla_files-restored`, put the version
and the secret of that day into the two files, and run `docker compose up -d`. At the end, remove `headla_aside` as in step 4 and the volume `headla_files`.

## Test a restore

A backup that was never restored is only a hope. Try it after you set it up, and then a few times a year:

1. Follow [Restore on a new server](#restore-on-a-new-server) on another machine, not beside the running project. A virtual machine that you throw away afterwards is enough.
2. Before you start Headla there, change its settings, so the copy does nothing in the outside world:

   | Setting | Value in the test | Why |
   |---|---|---|
   | `HEADLA_WORKERS` | `0` | No email, no webhook and no scheduled change runs a second time, and no file is removed |
   | `HEADLA_LOG_EXPORT_FILE`, `HEADLA_LOG_EXPORT_URL` | leave them out | The copy does not write into the real log |
   | `HEADLA_FILES_DIR`, or `HEADLA_FILES_S3_BUCKET` | a folder or a bucket of its own, with a copy of the files | A file deleted in the copy would be gone in the real project |
   | `HEADLA_PUBLIC_URL` | the address of the test machine | Links lead to the copy |
   | `REDIS_URL` | a Redis of its own, or leave it out | The copy does not share the cache of the real project |

   A copy that stays, such as a staging server, runs its nightly clean-up too, so it always needs a folder or a bucket of its own. The copy has the ID of the real project, so
   Headla cannot tell the two apart. Run these commands once on the copy, with its new settings and before its first start. The first one gives it an ID of its own, so it never starts on
   the files of the real project; the second one makes the copied files its own:

   ```sh
   headla project new-id
   headla files take-over
   ```

3. Do the checks: compare the files, start Headla and look at it. Look at the newest item: is it as new as the backup should be?
4. Write down how long it took. That is how long you are offline when it happens.
5. Delete the machine: it holds the same personal data as the real one.

## Before an upgrade

Back up right before you install a new version of Headla. The first start of the new version changes the database, and nothing changes it back: the way
back to the old version is [Go back on the same server](#go-back-on-the-same-server), with this backup. What was written after the backup is then lost. So
show the secret while Headla still runs (step 5 of [Back up](#back-up)), stop Headla (`systemctl stop headla`), do the other steps, and then upgrade.
[upgrades.md](upgrades.md) says what a new version may change.
