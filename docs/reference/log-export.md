# Log export sinks

Generated from the sink registry (`crates/services/src/activity/export/sinks`): do not edit by hand.
A sink is a place the log export sends the activity list and the security events to ([security/logging.md](../security/logging.md)); each one names the variables it reads, and a variable that is not set is off. With no sink set nothing is sent.
Run `cargo test -p headla-services --test log_export_reference -- --ignored bless` after adding or changing a sink.

## file

An append-only file of JSON lines, created for its owner only, each batch flushed to disk before it counts as sent. Make it append-only for the application's account (`chattr +a`, or a file owned by another account that the application can only append to).

| Variable | What it is | Input |
|---|---|---|
| `HEADLA_LOG_EXPORT_FILE` | The file the entries are appended to | text |

## webhook

A webhook: each batch is one `POST` of `{"version":1,"entries":[…]}` signed with HMAC-SHA256. The address is `https://` to another machine (`http://` only on this machine, or when `export` or the host is named in `HEADLA_ALLOW_PLAINTEXT`), and the secret is at least 32 characters (`openssl rand -hex 32`) and required with the address: the start fails without it.

| Variable | What it is | Input |
|---|---|---|
| `HEADLA_LOG_EXPORT_URL` | The address that gets each batch | text, or a file named in `HEADLA_LOG_EXPORT_URL_FILE` |
| `HEADLA_LOG_EXPORT_SECRET` | The key that signs every delivery | text, or a file named in `HEADLA_LOG_EXPORT_SECRET_FILE` |

