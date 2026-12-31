# What the operator does for a safe server

Headla protects what it can reach: its answers, its sign-ins, its rows in the database. The machine around it belongs to you. This page is the
one list of what only you can do, and each point has a command that shows whether it is done. It answers the parts of OWASP ASVS 5.0.0 that a program
cannot meet by itself: V6.2.12 (leaked passwords), V12.2.2 (the certificate), V13.2.1 (accounts of their own), V13.3.2 (who may read a secret), V16.2.2 (the clocks) and V16.4.2 (the
protection of the logs).

The commands are for the server that [install.md](../install.md#the-binary) describes: Ubuntu 24.04 with systemd, the settings in
`/etc/headla/headla.env`, the database `headla`. Write your own names where they differ. For containers, read [the last part](#with-containers) first.

Go through the list when the server is new. Run the checks again after every upgrade and a few times a year.

1. [A certificate of a public authority](#1-a-certificate-of-a-public-authority)
2. [A clock that is right](#2-a-clock-that-is-right)
3. [A database account of its own](#3-a-database-account-of-its-own)
4. [A Redis account of its own](#4-a-redis-account-of-its-own)
5. [The server secret](#5-the-server-secret)
6. [The folder of the files](#6-the-folder-of-the-files)
7. [The server log and the log export](#7-the-server-log-and-the-log-export)
8. [A firewall for outgoing calls](#8-a-firewall-for-outgoing-calls)
9. [Backups without the secret](#9-backups-without-the-secret)
10. [The check for leaked passwords](#10-the-check-for-leaked-passwords)

## 1. A certificate of a public authority

People and programs must be able to tell your server from another one that pretends to be it. Only a certificate that their browser trusts by itself does that. A
self-signed one teaches people to click a warning away.

**What to do:** get the certificate from a public authority and let a program renew it. With Caddy in front, as in
[install.md](../install.md#behind-a-proxy-with-tls), both happen without you. When Headla serves HTTPS itself, see
[Serving HTTPS](../connections.md#serving-https).

**Headla itself:** does not start on an address that other machines can reach when there is neither a certificate nor a trusted proxy, and not with a certificate and a
key that do not belong together. It sends no invite and no password link while `HEADLA_PUBLIC_URL` is not an `https://` address.

**It cannot see:** who signed the certificate, when it ends, and what the proxy in front of it does.

**Check:** from another computer, not from the server:

```sh
curl -fsS -w '\n' https://cms.example.com/server/ping
openssl s_client -connect cms.example.com:443 -servername cms.example.com < /dev/null 2> /dev/null \
  | openssl x509 -noout -issuer -enddate -checkend 1209600
```

The first command answers `"pong"`; with a certificate that is not trusted it fails and says why. The second one names the authority and the last day, and has to end with
*Certificate will not expire*: that is, not within the next 14 days. If it says *will expire*, the renewal does not work.

## 2. A clock that is right

The codes of authenticator apps, the end of a session and the signature of a webhook are all judged by the clock of the server. The logs of Headla, the proxy and the
database can be put side by side only when their clocks agree.

**What to do:** let every machine set its clock over the network. Ubuntu does it from the start; if it was switched off, `sudo timedatectl set-ntp true` turns it on again.

**Headla itself:** writes every time in UTC, in the server log and in the activity list. It neither checks the clock nor warns about it.

**It cannot see:** that the clock is wrong.

**Check:** on the server, and on the machine of the database if that is another one:

```sh
timedatectl show --property NTPSynchronized --value
sudo -u postgres psql -Atc "SELECT now() AT TIME ZONE 'UTC'"; date -u '+%F %T'
```

The first command has to say `yes`. The two times have to be the same, up to a second.

## 3. A database account of its own

Headla needs a PostgreSQL account that owns its database and may make roles (`CREATEROLE`). It does not need a superuser, and a superuser is dangerous: one fault in Headla would
then reach every database and the files of that machine.

**What to do:** make the account as in [install.md](../install.md#1-postgresql-and-redis), and use it for Headla alone. Replace its password once a year, and at once when it
leaked or when someone who knew it leaves:

```sh
NEW=$(openssl rand -hex 24)
sudo -u postgres psql <<SQL
ALTER ROLE headla PASSWORD '$NEW';
SQL
echo "$NEW"
```

It has to answer `ALTER ROLE`. Write the new password into `DATABASE_URL` (`sudo nano /etc/headla/headla.env`), and then `sudo systemctl restart headla`. Until then the running Headla cannot open new connections, so do
both in one go. PostgreSQL does not keep the day of the change; write it down.

A database on another machine can ask for a **client certificate** instead of a password. Give the account a line with the method `cert` in `pg_hba.conf`, and name the two files in the address:

```sh
# in /etc/headla/headla.env
DATABASE_URL=postgres://headla@db.example.com:5432/headla?sslmode=verify-full&sslcert=/etc/headla-db/client.crt&sslkey=/etc/headla-db/client.key
```

The name in the certificate (CN) is the name of the account. The certificate has to be one of version 3 (`openssl x509 -noout -text` shows it): Headla refuses the older
version 1, which `openssl x509 -req` makes when it is given no extensions. Headla reads the files as the user `headla`, so they cannot lie in `/etc/headla`, which only root may open.

**Headla itself:** refuses a database on another machine without a checked TLS connection ([connections.md](../connections.md#postgresql)), and runs the requests of people in
database roles without rights of their own. With a superuser, or an account that has
`BYPASSRLS`, it starts too, and says at every start which of the two rights the account has: in one line (`note:`) for a database on this machine, and as a warning and the security
event `sys_database_account` for one on another machine. [This is how a project leaves such an account](../connections.md#leave-a-superuser).

**It cannot see:** who else knows the password, and how old it is.

**Check:** which account is Headla connected with, and what may it do?

```sh
sudo -u postgres psql -d headla -c "SELECT DISTINCT a.usename, r.rolsuper, r.rolbypassrls, a.client_addr
  FROM pg_stat_activity a JOIN pg_roles r ON r.rolname = a.usename
  WHERE a.datname = current_database() AND a.pid <> pg_backend_pid()"
```

There is one line, with the account of Headla, and both `rolsuper` and `rolbypassrls` are `f`. Any other account in the list is a program or a person that uses the database of Headla.

## 4. A Redis account of its own

Redis asks nobody for a password until you tell it to. Whoever reaches it can then read what Headla keeps there for speed, and take away the counters that stop somebody from guessing passwords.

**What to do:** switch the open account off and give Headla one that may use only its own keys, which all begin with `headla:`. Redis keeps only a digest of the password:

```sh
CACHEPASS=$(openssl rand -hex 24)
sudo tee -a /etc/redis/redis.conf > /dev/null <<REDIS
user default off
user headla on #$(printf %s "$CACHEPASS" | sha256sum | cut -d ' ' -f 1) ~headla:* &headla:* +@read +@write +@connection +@pubsub +@scripting +time -@dangerous
REDIS
sudo systemctl restart redis-server
echo "redis://headla:$CACHEPASS@127.0.0.1:6379"
```

Write the last line into `REDIS_URL` in `/etc/headla/headla.env`, and then `sudo systemctl restart headla`. To replace the password, change it in both files in the same way.

**Headla itself:** refuses a Redis on another machine without TLS. When Redis refuses the account, Headla goes on without it, only slower, and says so in its log.

**It cannot see:** that Redis is open to everybody.

**Check:**

```sh
redis-cli ping
curl -fsS -w '\n' http://127.0.0.1:8800/server/health
sudo ss -Hltn | grep -E ':(5432|6379) '
```

The first command has to be refused with `NOAUTH`. In the answer of the second one, `checks.postgres` and `checks.redis` both have to be `ok`. Read the words: the command succeeds even when Redis is
missing. `down (reads go to Postgres)` means that Headla cannot use Redis: the account or the password in `REDIS_URL` is wrong, or Redis does not run. The third one shows where the two listen: `127.0.0.1` and `[::1]`
are this machine only; any other address needs a firewall in front of it.

## 5. The server secret

`HEADLA_SECRET` signs the sign-ins and seals the password of the mail server, the two-factor secrets and the keys of the webhooks. Whoever has it can forge a sign-in.

**What to do:** set it yourself, as in [install.md](../install.md#3-the-settings), so that it is not in the database it protects. Only root may read the settings: systemd hands them to
Headla, so the account `headla` needs no right to the file. Replace the secret once a year, and at once when it leaked or when someone who knew it leaves
([how](../connections.md#rotating-the-secret)).

A file named in `HEADLA_KEYRING_FILE` is read by Headla itself, as the user `headla`. So it cannot lie in `/etc/headla`, which only root may open: Headla would not start. Give it a folder that `headla` may open,
and rights for `headla` alone:

```sh
sudo install -d -m 750 -o root -g headla /etc/headla-keys
sudo touch /etc/headla-keys/keys
sudo chown headla:headla /etc/headla-keys/keys
sudo chmod 600 /etc/headla-keys/keys
```

Write the secrets into it with `sudo nano /etc/headla-keys/keys`, one a line and the current one first. One line in the settings then takes the place of `HEADLA_SECRET` and `HEADLA_SECRET_PREVIOUS`:

```sh
# in /etc/headla/headla.env
HEADLA_KEYRING_FILE=/etc/headla-keys/keys
```

`HEADLA_SECRET_FILE` does the same for one secret, and the other secrets have such a form too ([the list](../connections.md#secrets-from-files)): keep those files in the same folder, with the same rights. If you run a secret store (a key vault), let it write them there.

**Headla itself:** does not start with a secret that is too short or not random. It never writes a secret to a log or an answer. Without one it makes its own and keeps it in the database;
when its listen address, `HEADLA_PUBLIC_URL` or `HEADLA_TRUSTED_PROXIES` shows that other machines reach the server, it says so at every start and on the page Project settings, with the way out. It warns at the start of a file
of one of these other forms that every account of the machine may read (not on Windows).

**It cannot see:** who may read the keyring file, `/etc/headla/headla.env` and the key of the certificate, and who else has a copy.

**Check:**

```sh
sudo stat -c '%a %U %n' /etc/headla /etc/headla/headla.env
sudo sh <<'CHECK'
ENVIRON=/proc/$(systemctl show --property MainPID --value headla)/environ
grep -qaz -e '^HEADLA_SECRET=.*[^[:space:]]' -e '^HEADLA_SECRET_FILE=.*[^[:space:]]' -e '^HEADLA_KEYRING_FILE=.*[^[:space:]]' "$ENVIRON"
case $? in
  0) echo 'Headla was given a secret.' ;;
  1) echo 'Headla was given no secret: it is in the database.' ;;
  *) echo 'The running Headla could not be read, so this says nothing about the secret.' ;;
esac
CHECK
```

The answer is `700 root`, `600 root` and *Headla was given a secret*. The last one asks the Headla that is running, because the secret can also be set outside this file, for example in the systemd unit. With
secrets in files, `sudo sh -c "stat -c '%a %U %n' /etc/headla-keys/*"` has to say `600 headla` for each of them.

## 6. The folder of the files

Headla decides at each request who may see an uploaded file. Another account of the same machine does not ask Headla: it opens the file on the disk.

**What to do:** close the folder for everybody but Headla:

```sh
sudo mkdir -p /etc/systemd/system/headla.service.d
sudo tee /etc/systemd/system/headla.service.d/private-files.conf > /dev/null <<'UNIT'
[Service]
StateDirectoryMode=0700
UMask=0077
UNIT
sudo systemctl daemon-reload
sudo systemctl restart headla
```

If `HEADLA_FILES_DIR` names a folder outside `/var/lib/headla`, close that one with `sudo chmod 700` and give it to the user `headla`. If the files are in a bucket, switch off public access to the bucket, and use an access key that
may open this bucket only.

**Headla itself:** names a file after a random number, never after what a person typed. It makes the folder and the files so that only its own account can open them, and each start warns of
a folder that is open to others ([files.md](../files.md#the-folder-of-the-local-driver)). It does not close such a folder itself.

**It cannot see:** that a bucket is public, or who may open the folder on Windows.

**Check:** an account that has nothing to do with Headla tries to look in:

```sh
sudo -u nobody ls /var/lib/headla/files
```

It has to be refused with *Permission denied*.

## 7. The server log and the log export

The server log holds the addresses of people and what was refused. The activity list says who changed what. An intruder who can change them hides what they did.

**What to do:** three things.

- **Decide who reads the server log.** On Ubuntu these are root and the members of the groups `adm` and `systemd-journal`. Take out whoever does not need it: `sudo gpasswd --delete NAME adm`.
- **Decide how long it is kept.** This keeps it for 90 days, also over a restart of the machine:

  ```sh
  sudo mkdir -p /etc/systemd/journald.conf.d
  sudo tee /etc/systemd/journald.conf.d/keep.conf > /dev/null <<'JOURNAL'
  [Journal]
  Storage=persistent
  MaxRetentionSec=90day
  JOURNAL
  sudo systemctl restart systemd-journald
  ```

- **Send a copy to another place.** The best place is another machine, which an intruder on this one cannot change: set `HEADLA_LOG_EXPORT_URL` and `HEADLA_LOG_EXPORT_SECRET`
  ([logging.md](logging.md#sending-the-logs-to-a-separate-system)). Or write a file that can only grow, and let your log program carry it away:

  ```sh
  sudo install -d -m 750 -o root -g headla /var/log/headla
  sudo install -m 600 -o headla -g headla /dev/null /var/log/headla/export.jsonl
  sudo chattr +a /var/log/headla/export.jsonl
  echo 'HEADLA_LOG_EXPORT_FILE=/var/log/headla/export.jsonl' | sudo tee -a /etc/headla/headla.env > /dev/null
  sudo systemctl restart headla
  ```

  Root can take the mark away again, so the file alone, without a copy elsewhere, does not stop an intruder who is root.

**Headla itself:** writes no password, token or key to a log, and lets nobody change or delete an entry of the activity list. It does not start with an export address without TLS to another machine, or
without a secret of at least 32 characters. When the export fails, one line in the server log says so, and no entry is lost.

**It cannot see:** who reads the server log, how long it is kept, and what happens to the copy. The owner of the database can take the protection of the activity list away.

**Check:**

```sh
getent group adm systemd-journal
sudo lsattr /var/log/headla/export.jsonl
sudo -u postgres psql -d headla -c "SELECT sink, last_id, (SELECT max(id) FROM headla_activity) AS newest
  FROM headla_export_offsets WHERE sink NOT LIKE 'security:%'"
```

The first command names the people who may read the log, after the last colon of each line; nothing there means only root. The second one shows an `a` among the signs before the name (only for a file). In the third one each export has a line, and `last_id` is the same as `newest` a few
seconds after a change. No line means that nothing is exported.

## 8. A firewall for outgoing calls

An administrator can enter addresses that Headla then calls: a webhook, a sign-in provider, the mail server. Someone who takes over such an account could use Headla to reach machines that only your
network can see, or the address `169.254.169.254`, where many hosting companies hand out the keys of the server.

**What to do:** forbid Headla the private networks. This holds for Headla only, not for the other programs of the machine:

```sh
sudo mkdir -p /etc/systemd/system/headla.service.d
sudo tee /etc/systemd/system/headla.service.d/outgoing.conf > /dev/null <<'UNIT'
[Service]
IPAddressDeny=169.254.0.0/16 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 100.64.0.0/10 fe80::/10 fc00::/7
UNIT
sudo systemctl daemon-reload
sudo systemctl restart headla
```

The rule works in both directions. If the database, Redis, the mail server, the proxy or the name server is on a private address, allow that one in the same file, for example `IPAddressAllow=10.0.0.5`; what is allowed wins.

Name the hosts that Headla may call as well. An administrator can then enter no other for a webhook, a sign-in provider or the mail server ([what the list covers](../connections.md#the-hosts-that-headla-may-call)):

```sh
# in /etc/headla/headla.env
HEADLA_OUTBOUND_HOSTS=hooks.example.com,smtp.example.com,api.pwnedpasswords.com
```

A firewall in front of the server can be stricter, and let out only what this project and its server use ([every connection of Headla](../connections.md#every-connection), with its limits):

| For | Where | Port |
|---|---|---|
| PostgreSQL, Redis | the hosts in `DATABASE_URL` and `REDIS_URL` | 5432, 6379, or the one in the address |
| Email | the mail server in *Settings* | 465 or 587 |
| Files in a bucket | the host in `HEADLA_FILES_S3_ENDPOINT` | 443 |
| The check for leaked passwords, when it is on | the host in `HEADLA_PWNED_URL`, else `api.pwnedpasswords.com` | 443 |
| Sign-in providers, webhooks | the addresses that administrators entered | 443 |
| The log export | the host in `HEADLA_LOG_EXPORT_URL` | 443 |
| Looking up the names of all these hosts (DNS) | the name servers that `resolvectl status` shows | 53, UDP and TCP |
| The clock of point 2 (NTP) | the time servers of the machine | 123, UDP |
| Renewing the certificate of point 1, when a program on this server does it | the public authority that signs it | 443 |

The server needs its own updates too: let it reach the package servers of its system.

**Headla itself:** never calls a link-local address such as `169.254.169.254`, whether it is written as a number or an ordinary name leads to it. This holds for webhooks, sign-in providers, the check for leaked passwords, the log export, a files store and the mail server ([every address it never calls](../connections.md#where-headla-never-calls)). It refuses any webhook without TLS to another machine. It follows no redirect of a webhook.

**It cannot see:** which private networks it should stay out of, so it calls an address in one. Nor does it know a NAT64 gateway with a prefix of its own. It keeps to the hosts of `HEADLA_OUTBOUND_HOSTS` only when you set it.

**Check:** a program that runs under the same rule as Headla tries the forbidden address:

```sh
systemctl show --property IPAddressDeny headla
sudo sh -c 'echo $$ > /sys/fs/cgroup/system.slice/headla.service/cgroup.procs && exec curl -sS --max-time 5 -o /dev/null -w "%{http_code}\n" http://169.254.169.254/'
```

The first command lists the networks. The second one has to fail and end with `000`. Any other number is an answer, and means that the rule does not work: some virtual servers and containers do not support it, and then the firewall in front of the server has to do it.

For the list of hosts, look at what the running Headla was given:

```sh
sudo sh -c 'tr "\\0" "\\n" < /proc/$(systemctl show --property MainPID --value headla)/environ' | grep '^HEADLA_OUTBOUND_HOSTS='
```

No line means that Headla may call every host.

## 9. Backups without the secret

A backup holds everything that the secret seals. Whoever finds both in one place can open it all, and forge a sign-in at the running server.

**What to do:** follow [backups.md](../backups.md). Keep the secret in a password manager, not in the folder of the backup, and copy that folder to another machine, encrypted.

**Headla itself:** makes no backup, and says nothing about a missing one.

**It cannot see:** where your backups are, who can read them, and whether they can be restored. [Try it](../backups.md#test-a-restore).

**Check:** does a file of the backups hold the secret, and who can open the folder?

```sh
sudo sh <<'CHECK'
ENVIRON=/proc/$(systemctl show --property MainPID --value headla)/environ
value() { tr '\0' '\n' < "$ENVIRON" | sed -n "s/^$1=//p"; }
content() { FILE=$(value "$1"); if [ -n "$FILE" ]; then cat "$FILE"; echo; fi; }
SECRETS=$({
  value HEADLA_SECRET
  content HEADLA_SECRET_FILE
  { value HEADLA_SECRET_PREVIOUS; content HEADLA_SECRET_PREVIOUS_FILE; } | tr -s ',[:space:]' '\n'
  content HEADLA_KEYRING_FILE
} | sed 's/^[[:space:]]*//; s/[[:space:]]*$//' | grep -vE '^(#.*|project)?$')
UNREAD=
for NAME in HEADLA_SECRET_FILE HEADLA_SECRET_PREVIOUS_FILE HEADLA_KEYRING_FILE; do
  FILE=$(value "$NAME")
  if [ -n "$FILE" ] && ! cat "$FILE" > /dev/null 2>&1; then UNREAD=yes; fi
done
if [ -z "$SECRETS" ]; then
  echo 'No secret was found, so there was nothing to search for. This says nothing about the backups.'
else
  printf '%s\n' "$SECRETS" | grep -rlaF -f - /var/backups/headla
  case $?$UNREAD in
    0*) echo 'These files hold a secret.' ;;
    1) echo 'No file holds a secret.' ;;
    *) echo 'Not everything could be read, so there may be more files with a secret.' ;;
  esac
fi
CHECK
sudo stat -c '%a %U %n' /var/backups/headla
```

The first command takes every secret that the running Headla was given, the previous ones and those in files too, and has to answer *No file holds a secret*. Otherwise it names the files that do. Only that sentence
is a pass: *nothing to search for* means that Headla does not run, that the file of its secret or its keyring file could not be read, or that the secret is in the database. The command cannot look into compressed or encrypted files, and it does not
know a secret that Headla no longer uses. The second one says `700 root`.

If point 5 showed that the secret is in the database, then every backup holds it: set a secret of your own first. The same is true as long as the word `project` stands among the previous secrets.

## 10. The check for leaked passwords

Many passwords are known from the breaches of other sites, and those are the first that an intruder tries. Headla always refuses the common ones, from lists that come with it. The much larger check asks a service on
the internet, so whether it runs is your decision.

**What to do:** turn on *Refuse passwords that appeared in a data breach*. The first-run setup asks for it once; afterwards it is in *Settings*, *Security*. The server has to reach the service, or a copy of it that you
name in `HEADLA_PWNED_URL`.

**Headla itself:** keeps the check off until somebody turns it on. When it is on, each new password is checked, the one of the first administrator too, and only five characters of its digest leave the server
([how](../auth-security.md)). When the service does not answer, the password is allowed and one line in the server log says so.

**It cannot see:** whether a password that was set before the check was on is a leaked one. It is checked when the person sets a new one.

**Check:** is it on, and does the server reach the service?

```sh
sudo -u postgres psql -d headla -Atc "SELECT check_breached_passwords FROM headla_settings"
curl -sS --max-time 5 -o /dev/null -w '%{http_code}\n' https://api.pwnedpasswords.com/range/00000
sudo journalctl -u headla --since '-30 days' | grep 'the breached-password check could not run'
```

The first command has to say `t`; `f` means that only the lists that come with Headla are used. The second one has to say `200`; with `HEADLA_PWNED_URL`, put that address in the place of `https://api.pwnedpasswords.com`.
The third one has to show nothing: each line is a new password that was allowed without the check.

## With containers

The points are the same, and most of the commands are not. With the `compose.yaml` of [install.md](../install.md#the-container-image):

- **The certificate, the clock and the journal of the machine** (1, 2 and part of 7) are checked as above, on the machine that runs the containers. The log of Headla is in the log of its container: how long it is kept is a
  setting of Docker.
- **The database account** (3) is the one of point 3 already: `headla` owns its database and is no superuser. The administrator `postgres` has a password of its own, `DB_ADMIN_PASSWORD` in `.env`, which Headla does not get. This is
  the check of point 3, with the same answer:

  ```sh
  cd /opt/headla
  sudo docker compose exec -T db psql -U postgres -d headla -c "SELECT DISTINCT a.usename, r.rolsuper, r.rolbypassrls, a.client_addr
    FROM pg_stat_activity a JOIN pg_roles r ON r.rolname = a.usename
    WHERE a.datname = current_database() AND a.pid <> pg_backend_pid()"
  ```

  A new `DB_PASSWORD` in `.env` alone does not change the password in the database. Change it there first:

  ```sh
  cd /opt/headla
  NEW=$(openssl rand -hex 24)
  sudo docker compose exec -T db psql -U postgres <<SQL
  ALTER ROLE headla PASSWORD '$NEW';
  SQL
  ```

  It has to answer `ALTER ROLE`. Then, in the same terminal, write it into `.env` and start Headla again with it:

  ```sh
  sed -i "s/^DB_PASSWORD=.*/DB_PASSWORD=$NEW/" .env
  sudo docker compose up -d
  ```

  A start that warns of a superuser (`sys_database_account`) comes from an older `compose.yaml`: [leave that account](../connections.md#leave-a-superuser).
- **Redis** (4) has the account of point 4 already: `headla`, with the password for the cache in `.env`, for the keys of Headla only. Nobody gets in without a password.
  `sudo docker compose exec cache redis-cli ping` has to be refused with `NOAUTH`, and the health answer is checked as in point 4. To replace the password, write a new one into `.env`
  and then `sudo docker compose up -d`, which starts both containers again with it.
- **The secret** (5) is in `.env`, in a folder that only you can open. Whoever may use Docker on the machine can read it too, so treat the group `docker` like root.
- **The files** (6) are in a volume that only root and the container can open.
- **Outgoing calls** (8) need the firewall in front of the server: the rule for systemd does not reach into a container.
- **The check for leaked passwords** (10) is turned on in the same place. The first command of the check is
  `sudo docker compose exec -T db psql -U postgres -d headla -Atc "SELECT check_breached_passwords FROM headla_settings"`, and the third one reads
  `sudo docker compose logs headla` in the place of the journal.
