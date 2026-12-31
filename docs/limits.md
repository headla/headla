# Limits: how much a caller and the server may do

The limits that a caller or the person who runs Headla meets: how much one caller may ask for, how much the whole server does at once,
what costs most, and which checks look at several values together. The other pages explain a limit and link here for its number. A few
numbers of the work inside stand only on the page that explains it: how long Headla waits for Redis in
[connections.md](connections.md#every-connection), and what one step of reading a file takes in [files.md](files.md#limits).

- **Setting** is what changes the limit: a variable of the environment ([install.md](install.md#environment-variables)) or a field of the
  project settings. "Fixed" means that only a new version of Headla changes it.
- **Answer** is what the caller gets when the limit is reached. Every answer is described in [problems.md](problems.md).
- **In the code** names the constant that holds the number: `core::items::query::MAX_LIMIT` stands in `crates/core/src/items/query.rs`.
- A size in MiB counts in powers of two, a size in MB in powers of ten.

## For each caller

A caller is a person, an API token or, for a visitor, the address the request comes from. An IPv6 address counts by its network, so a
whole home connection is one address.

| What | Limit | Setting | Answer | In the code |
|---|---|---|---|---|
| Reads (`GET`, `HEAD`) | 600 a minute | `HEADLA_RATE_LIMIT` | `429 TOO_MANY_ATTEMPTS` with `Retry-After` | `core::auth::ratelimit::READS_PER_MINUTE` |
| Writes (every other method) | 120 a minute | `HEADLA_RATE_LIMIT_WRITES` | `429 TOO_MANY_ATTEMPTS` with `Retry-After` | `core::auth::ratelimit::WRITES_PER_MINUTE` |
| Sign-in attempts from one address, right or wrong | 60 a minute | fixed | `429 TOO_MANY_ATTEMPTS` with `Retry-After` | `services::auth::limiter::FLOOD_PER_MINUTE` |
| Failed attempts for one email or person before a wait | 5 | fixed | `429 TOO_MANY_ATTEMPTS` with `Retry-After` | `core::auth::ratelimit::EMAIL_FREE` |
| Failed attempts from one address before a wait | 20 | fixed | `429 TOO_MANY_ATTEMPTS` with `Retry-After` | `core::auth::ratelimit::ADDRESS_FREE` |
| The wait after them, which doubles with each further failure | from 1 minute to 15 minutes | fixed | `429 TOO_MANY_ATTEMPTS` with `Retry-After` | `core::auth::ratelimit::FIRST_LOCK_SECS`, `core::auth::ratelimit::LONGEST_LOCK_SECS` |
| How long failures are remembered | 60 minutes after the last one | fixed | none | `core::auth::ratelimit::FAILURE_MEMORY_SECS` |
| Failed sign-ins that lock an account | 10 | `account_lock_failures` | `401 INVALID_CREDENTIALS`, also for the right password | `core::auth::account_lock::DEFAULT_FAILURES` |
| How long the account stays locked | 15 minutes | `account_lock_minutes` | the same | `core::auth::account_lock::DEFAULT_MINUTES` |
| How long the link of an email works that sets a new password | 10 minutes | fixed | `401 INVALID_TOKEN` | `services::auth::onetime::RESET_MINUTES` |
| How long an invite works | 60 minutes | fixed | `401 INVALID_TOKEN` | `services::auth::onetime::INVITE_MINUTES` |
| How long the link works that confirms a new email address | 60 minutes | fixed | `401 INVALID_TOKEN` | `services::auth::onetime::EMAIL_CHANGE_MINUTES` |
| How long a person has to come back from a sign-in provider | 10 minutes | fixed | the sign-in fails | `services::auth::providers::flow::FLOW_SECONDS` |
| How long a sign-in with a provider proves who you are, or waits for the second factor | 5 minutes | fixed | `403 PERMISSION_DENIED` for the proof, `401 INVALID_TOKEN` for the second factor | `services::auth::onetime::PROVIDER_TICKET_MINUTES` |
| How long an access token works | 15 minutes | fixed | `401 TOKEN_EXPIRED` | `core::users::user::ACCESS_TOKEN_TTL_MS` |
| How long the browser may still send the refresh token that a renewal replaced | 20 seconds | fixed | `401 INVALID_TOKEN` | `services::auth::renewal::RACE_GRACE_SECS` |
| Memory of the uploads of one person | the room of all uploads divided by 2 | `HEADLA_FILES_MAX_BYTES` | a wait, then `503 TEMPORARILY_UNAVAILABLE` with `Retry-After` | `services::files::intake::PARTS` |
| Memory of the pictures that are sent to one caller and not kept | the room of all of them divided by 4, or one larger picture | fixed | `503 TEMPORARILY_UNAVAILABLE` with `Retry-After` | `services::files::unkept::CALLERS` |
| Requests that are open at once from one address, signed in or not | 100 | fixed | `429 TOO_MANY_OPEN_REQUESTS` with `Retry-After` | `api::http::holds::MOST_OPEN_REQUESTS` |
| Memory of the bodies of one caller that are being read, uploads aside | the room of these bodies divided by 4 | fixed | a wait, then `503 TEMPORARILY_UNAVAILABLE` with `Retry-After` | `api::http::holds::CALLERS` |

Requests whose address is not known share one counter with half the limit. How the counting works is in
[auth-security.md](auth-security.md#slowing-down-guessing). How long a session lasts is a setting of the project too
([timeouts](auth-security.md#timeouts)).

## For one request

| What | Limit | Setting | Answer | In the code |
|---|---|---|---|---|
| The body of a request under `/auth` or `/setup` | 64 KiB | fixed | `413 BODY_TOO_LARGE` | `api::http::holds::MAX_FEW_FIELDS_BYTES` |
| The body of any other request of a caller who is not signed in | 1 MiB | fixed | `413 BODY_TOO_LARGE` | `api::http::holds::MAX_VISITOR_BODY_BYTES` |
| The body of any other request | 10 MiB | fixed | `413 BODY_TOO_LARGE` | `api::http::middleware::MAX_BODY_BYTES` |
| The address of a request, with its parameters | 32 KiB | fixed | `414 ADDRESS_TOO_LONG` | `api::http::middleware::MAX_ADDRESS_BYTES` |
| An uploaded file | 25 MiB | `HEADLA_FILES_MAX_BYTES` | `400 VALIDATION_FAILED` on `file` | `core::files::limits::DEFAULT_MAX_BYTES` |
| The title or the description of an upload | 8 KiB | fixed | `400 VALIDATION_FAILED` on the field | `api::files::form::MOST_TEXT` |
| The id that a client gives its request (`x-request-id`) | 64 characters | fixed | none, Headla makes its own id for a longer one or one of another form ([the form](reference/api.md#the-id-of-a-request)) | `core::activity::sent::MAX_REQUEST_ID_LEN` |
| The name of the program that sends a request (`User-Agent`), where it is stored | 300 characters | fixed | none, a longer name is cut | `core::activity::sent::MAX_AGENT_LEN` |
| The fields of the upload form that are read | 8 | fixed | the rest is not read | `api::files::form::MOST_FIELDS` |
| Items of an answer when `limit` is not given | 100 | the parameter `limit` | none, more are on the next page | `core::items::query::DEFAULT_LIMIT` |
| Items of a list, and of all its lists of linked items together | 10,000 | `HEADLA_MAX_LIMIT` | `400 INVALID_QUERY_PARAMETER` | `core::items::query::MAX_LIMIT` |
| All items of an answer, those shown in others included | 10 times as many | `HEADLA_MAX_LIMIT` | `400 INVALID_QUERY_PARAMETER` | `core::items::max_limit::IN_ALL` |
| Memory of the items of a list | 64 MB | fixed | `400 INVALID_QUERY_PARAMETER` | `core::items::max_limit::ITEM_BYTES` |
| Memory of the items shown in others | 64 MB | fixed | `400 INVALID_QUERY_PARAMETER` | `core::items::max_limit::SHOWN_BYTES` |
| Changes of a write, nested items and links included | 5,000 | fixed | `400 INVALID_BODY` | `services::items::write::graph::MOST_WRITES` |
| Items that one relation field changes in a write | 1,000 | fixed | `400 VALIDATION_FAILED` on the field | `services::items::write::graph::MOST_PER_FIELD` |
| The largest number key that an administrator gives to a new item ([why](data-model.md#who-gives-a-key)) | 9,007,199,253,740,991 | fixed | `400 VALIDATION_FAILED` on `id` | `core::model::key_kinds::number::MOST_GIVEN` |
| Parts in brackets of a parameter such as `filter[author][name][_eq]` | 127 | fixed | `400 INVALID_QUERY_PARAMETER` | `core::items::query::MAX_BRACKETS` |
| Relations that a filter or `fields` follows one after the other | 5 | fixed | `400 INVALID_QUERY_PARAMETER` for a filter; `fields` follows no further | `core::items::MAX_RELATION_DEPTH` |
| Conditions of a filter, those of all its groups and relations together | 200 | fixed | `400 INVALID_QUERY_PARAMETER` | `core::items::query_size::MOST_CONDITIONS` |
| Fields in `sort` | 20 | fixed | `400 INVALID_QUERY_PARAMETER` | `core::items::query_size::MOST_SORTS` |
| Figures in `aggregate` | 20 | fixed | `400 INVALID_QUERY_PARAMETER` | `core::items::query_size::MOST_AGGREGATES` |
| Names in `fields` | 200 | fixed | `400 INVALID_QUERY_PARAMETER` | `core::items::query_size::MOST_FIELDS` |
| Words of a search | 100 | fixed | `400 INVALID_QUERY_PARAMETER` | `core::items::query_size::MOST_WORDS` |
| The cursor in `after` | 4,096 characters | fixed | `400 INVALID_QUERY_PARAMETER` | `core::items::cursor::MAX_CURSOR` |
| Terms of a search that are looked for | 8 | fixed | the rest is not looked at | `core::items::search::MOST_TERMS` |
| A term of a search | 100 characters | fixed | the term is cut | `core::items::search::MOST_CHARS` |
| Hits of each collection in the global search | 5, and 20 when `limit` asks for them | the parameter `limit` | `400 INVALID_QUERY_PARAMETER` | `core::search::everywhere::PER_COLLECTION`, `core::search::everywhere::MOST_PER_COLLECTION` |
| Versions of an item in one list | 200 | fixed | a larger `limit` counts as this one | `services::items::revisions::MOST_LISTED` |
| Jobs in one list | 200 | fixed | a larger `limit` counts as this one | `core::jobs::MAX_JOB_PAGE` |
| A side of a resized picture | 4,096 pixels | fixed | `400 INVALID_QUERY_PARAMETER` | `core::files::transform::MOST_SIDE` |
| A side of a WebP picture that is made | 16,384 pixels | fixed | `400 INVALID_QUERY_PARAMETER` | `services::files::codecs::webp::MOST_SIDE` |
| Pixels of a JPEG or WebP picture that is resized | 52,000,000 | fixed | `415 UNSUPPORTED_CONTENT_TYPE` | `services::files::codecs::MOST_PIXELS` |
| Pixels of a PNG picture that is resized | 16,000,000 | fixed | `415 UNSUPPORTED_CONTENT_TYPE` | `core::files::png::MOST_PIXELS` |
| Memory for the code tables of a lossless WebP picture that is resized | 32 MB | fixed | `415 UNSUPPORTED_CONTENT_TYPE` | `core::files::lossless::MOST` |
| The file of a picture that is resized | 64 MiB | fixed | `400 INVALID_QUERY_PARAMETER` | `services::files::serve::RESIZE_MOST` |
| The colour profile that a resized copy keeps | 2 MiB | fixed | the copy has no profile | `core::files::profile::MOST_PROFILE` |

[queries.md](queries.md#paging) explains the limits of an answer and [files.md](files.md#limits) those of files. An export has no largest
number of items ([why](queries.md#paging)).

## For the whole server

These hold for one running Headla, whoever asks. Several servers of one project have their own each.

| What | Limit | Setting | Answer | In the code |
|---|---|---|---|---|
| Connections to PostgreSQL for people, API tokens and Headla's own work | 8 | fixed | a wait | `db::pool::POOL_SIZE` |
| Connections to PostgreSQL for callers who are not signed in, beside those | 2 | fixed | a wait | `db::visitors::VISITOR_POOL_SIZE` |
| Connections to PostgreSQL kept for signing in, beside those | 2 | fixed | a wait | `db::visitors::SIGN_IN_POOL_SIZE` |
| How long a request waits for a connection | 5 seconds | fixed | `503 TEMPORARILY_UNAVAILABLE` with `Retry-After` | `db::pool::LONGEST_WAIT` |
| One database query of a request | 30 seconds | `HEADLA_QUERY_SECONDS` | `503 REQUEST_TOOK_TOO_LONG` | `db::request_time::REQUEST_LIMIT` |
| One database query of a caller who is not signed in | 10 seconds, or the row above when it is shorter | `HEADLA_QUERY_SECONDS` makes it shorter | `503 REQUEST_TOOK_TOO_LONG` | `db::visitors::VISITOR_LIMIT` |
| The largest value of that setting | 86,400 seconds | none | Headla does not start | `server::query_limit::MOST_SECONDS` |
| Passwords and recovery codes hashed at once | one for each core, at most 8 | fixed | a wait | `services::auth::passwords::MOST_AT_ONCE` |
| How long a request waits to hash | 10 seconds | fixed | `503 TEMPORARILY_UNAVAILABLE` with `Retry-After` | `services::auth::passwords::LONGEST_WAIT` |
| Exports of people and API tokens that read the database at once | 3 | fixed | a wait | `services::items::export::turns::AT_ONCE` |
| Exports of callers who are not signed in that read the database at once, beside those | 1 | fixed | a wait | `services::items::export::turns::VISITORS_AT_ONCE` |
| How long an export waits to begin | 10 seconds | fixed | `503 TEMPORARILY_UNAVAILABLE` with `Retry-After` | `services::items::export::turns::LONGEST_WAIT` |
| Memory of all uploads that are being read | 4 of the largest files, and at least 128 MiB | `HEADLA_FILES_MAX_BYTES` | a wait | `services::files::intake::LARGEST_FILES`, `services::files::intake::LEAST` |
| How long an upload waits for memory | 5 seconds | fixed | `503 TEMPORARILY_UNAVAILABLE` with `Retry-After` | `services::files::intake::PATIENCE` |
| Memory of all other bodies that are being read, and as much again for callers who are not signed in | 64 MiB | fixed | a wait | `api::http::holds::ROOM` |
| A body that says it is this small takes none of that memory | 4 KiB | fixed | none | `api::http::holds::SMALL` |
| How long a request waits for that memory | 5 seconds | fixed | `503 TEMPORARILY_UNAVAILABLE` with `Retry-After` | `api::http::holds::PATIENCE` |
| Pictures resized at once | 2, and a large one alone | fixed | a wait | `services::files::turns::RESIZES_AT_ONCE` |
| Resized copies kept of one picture | 50 | fixed | none, a further copy is made and not kept | `services::files::copies::MOST_COPIES` |
| Memory of the pictures that are sent and not kept | 256 MiB | fixed | `503 TEMPORARILY_UNAVAILABLE` with `Retry-After` | `services::files::unkept::MOST_BYTES` |
| The size of a file that is read from its start for a part of it (only the part is kept), from an S3-compatible store that ignores `Range` | 256 MiB, or the largest upload when that is more | `HEADLA_FILES_MAX_BYTES` | the answer ends early | `services::files::unkept::MOST_BYTES` |
| Background jobs that run at once | 4 | fixed | none, a job waits in the queue | `jobs::runner::JOBS_AT_ONCE` |
| The wait before a failed job runs again, which doubles with each further failure | from 5 seconds to 5 minutes | fixed | none | `jobs::retry::FIRST_WAIT`, `jobs::retry::LONGEST_WAIT` |
| One delivery of a webhook | 10 seconds | fixed | it fails and runs again | `services::automations::actions::webhook::TIMEOUT` |
| Runs of one delivery of a webhook | 6 | fixed | it stays in the list of failed jobs | `services::automations::jobs::MOST_RUNS` |
| One step of sending an email | 20 seconds | fixed | it fails and runs again | `mail::transports::smtp::SMTP_TIMEOUT` |
| How long an email that is being sent keeps a second run from sending it too | 60 seconds | fixed | the second run waits and tries again | `mail::mailer::SENDING_STALE` |
| Runs of one email | 5 | fixed | it stays in the list of failed jobs | `mail::message::MAX_ATTEMPTS` |
| Connections of clients at once | the open files that the system allows, less 512 (or a half of them when they are few), and at most 10,000 | the limit of the system ([install.md](install.md#4-the-service)) | a wait | `server::connections::capacity::SPARE_FILES`, `server::connections::capacity::MOST_CONNECTIONS` |
| TLS handshakes at once, which count as connections too | 256 | fixed | a wait | `server::tls::listener::HANDSHAKES` |
| One TLS handshake | 10 seconds | fixed | the connection is closed | `server::tls::listener::HANDSHAKE_LIMIT` |
| The headers of a request, or the next request of a kept connection | 30 seconds | fixed | the connection is closed | `api::http::edge::HEADERS_LIMIT` |
| A body that stands still | 30 seconds | fixed | `408 BODY_TOO_SLOW` | `api::http::edge::BODY_PAUSE_LIMIT` |
| A whole body that is no upload | 60 seconds | fixed | `408 BODY_TOO_SLOW` | `api::http::edge::BODY_LIMIT` |
| An answer that the client does not take in | 30 seconds | fixed | the connection is reset | `api::http::edge::ANSWER_PAUSE_LIMIT` |
| The waits of a whole answer for its client, downloads of files aside | 60 seconds, and a second more for each 32 KiB that the client takes in | fixed | the connection is reset | `api::http::edge::ANSWER_LIMIT`, `api::http::edge::ANSWER_BYTES_A_SECOND` |
| Open requests when Headla stops | 10 seconds | fixed | the connection is closed | `server::stop::REQUESTS_LIMIT` |
| The first bytes on a new connection when Headla stops | 2 seconds | fixed | the connection is closed | `server::connections::arrival::FIRST_BYTES` |
| Running jobs when Headla stops | 30 seconds | fixed | the job runs again on another worker, or after the start | `jobs::runner::STOP_LIMIT` |
| The last log export when Headla stops | 5 seconds | fixed | none, the rest is sent after the next start | `server::stop::LAST_EXPORT_LIMIT` |
| Entries in one batch of the log export | 200 | fixed | none, the rest is in the next batch | `services::activity::export::run::BATCH` |
| One batch of the log export to a web address | 15 seconds | fixed | none, the same entries are sent again | `services::activity::export::sinks::webhook::TIMEOUT` |
| Security events that wait for the log export | 10,000 | fixed | none, the oldest are dropped and counted | `services::activity::export::events::CAPACITY` |
| One request to the files store | 60 seconds | fixed | `500 INTERNAL_ERROR` | `services::files::s3::TIMEOUT` |
| The list of the resized copies of one file in an S3-compatible store | 10 pages, each counted as 1,000 objects and 256 KiB of names | fixed | `500 INTERNAL_ERROR` when the file is removed, and its bytes and copies stay in the store; a new resized copy is made and not kept | `services::files::s3_list::MOST_COPY_PAGES`, `services::files::s3_list::PAGE_KEYS`, `services::files::s3_list::PAGE_TEXT` |
| The list of all objects in an S3-compatible store, which the nightly sweep reads | 2,000 pages, each counted as 1,000 objects and 256 KiB of names | fixed | none, the sweep fails and deletes nothing | `services::files::s3_list::MOST_PAGES`, `services::files::s3_list::PAGE_KEYS`, `services::files::s3_list::PAGE_TEXT` |
| How long Headla goes on without Redis before it tries again | 5 seconds | fixed | none | `cache::client::RETRY_AFTER` |
| The answer of a sign-in provider | 1 MiB within 10 seconds | fixed | the sign-in fails | `services::auth::providers::http::MAX_BODY`, `services::auth::providers::http::TIMEOUT` |
| The answer of the service that knows leaked passwords | 1 MiB within 3 seconds | fixed | none, the password counts as not leaked | `server::pwned::MAX_BODY`, `services::auth::breach::TIMEOUT` |

The nightly sweep holds one page of the list of all objects at a time. The files that a list of the full length names take about
a hundred MB of memory more, until the sweep ends.

### What is kept

| What | Limit | Setting | Older ones | In the code |
|---|---|---|---|---|
| Versions of an item | 50 | `HEADLA_REVISIONS_KEEP` | are deleted | `server::jobs::KEEP_REVISIONS` |
| Entries of the activity list | 365 days | `HEADLA_ACTIVITY_RETENTION_DAYS` | are deleted | `server::jobs::KEEP_ACTIVITY_DAYS` |
| Jobs that are done | 7 days | fixed | are deleted | `server::jobs::KEEP_DONE_DAYS` |
| Recorded deliveries of a webhook | 100 | fixed | are deleted | `core::automations::model::KEEP_DELIVERIES` |

## For one value

Too long or too many is `400 VALIDATION_FAILED` on the field that holds the value, unless the table says something else.

| What | Limit | Answer | In the code |
|---|---|---|---|
| A password | 128 characters | on `password` | `core::auth::password_policy::MAX_PASSWORD_LEN` |
| An email address | 254 characters, of them 64 before the `@` | on `email` | `mail::address::MAX_ADDRESS_LEN`, `mail::address::MAX_LOCAL_LEN` |
| The first and the last name of a person | 100 characters each | on `first_name` or `last_name`; a longer name that a sign-in provider gives is cut | `core::users::person_name::MAX_PERSON_NAME_LEN` |
| The name of an API token | 80 characters | on `name` | `core::auth::api_tokens::MAX_TOKEN_NAME_LEN` |
| A language | 35 characters | on `language`; for the parameter `locale` `400 INVALID_QUERY_PARAMETER` | `core::users::language::MOST_CHARS` |
| The name of the project | 100 characters | on `project_name` | `core::settings::MAX_NAME_LEN` |
| The address of the sign-in picture | 2,048 characters | on `signin_image_url` | `core::settings::MAX_PICTURE_URL_LEN` |
| The host, the user name and the sender of the mail settings | 254 characters each | on the field | `core::mail::settings::MAX_MAIL_TEXT_LEN` |
| The password of the mail server | 256 characters | on `smtp_password` | `core::mail::settings::MAX_MAIL_PASSWORD_LEN` |
| The client id of a sign-in provider | 300 characters | on `client_id` | `services::auth::providers::settings::MAX_CLIENT_ID_LEN` |
| The client secret of a sign-in provider | 1,024 characters | on `client_secret` | `services::auth::providers::settings::MAX_CLIENT_SECRET_LEN` |
| The name of a file | 120 characters | none, a longer name is cut | `core::files::name::MOST` |
| The key of a role | 64 characters | on `key` | `core::access::role::KEY_MAX` |
| The name of a role, an access policy or a row policy | 100 characters | on `name` | `core::model::names::MAX_LABEL_LEN` |
| The allowed addresses of a role | 100 | on `ip_allow` | `access::rules::address::MAX_ENTRIES` |
| The conditions of `using` and of `check` of a row policy | 200 each | `400 INVALID_BODY` | `core::items::query_size::MOST_CONDITIONS` |
| The values that a grant fills in | 50 | `400 INVALID_BODY` | `access::rules::presets::MOST` |
| The key of a collection or a field | 63 characters | `400 INVALID_BODY` | `core::model::names::MAX_KEY_LEN` |
| The name of the PostgreSQL schema (`DB_SCHEMA`) | 63 characters | the start stops with the reason | `core::model::names::MAX_KEY_LEN` |
| The label of a collection or a field | 100 characters | on `label` | `core::model::names::MAX_LABEL_LEN` |
| What one item of a collection is called, and several | 40 characters each | on `singular` or `plural` | `core::model::names::MAX_NOUN_LEN` |
| A folder of the sidebar | 60 characters | on `group` | `core::model::names::MAX_FOLDER_LEN` |
| A section heading of the item form | 80 characters | on `section` | `core::model::names::MAX_SECTION_LEN` |
| The fields of an index | 8 | on `fields` | `core::model::index::MOST_FIELDS` |
| How long an old key works after a rename | 365 days | on `alias_days` | `core::model::rename::MOST_ALIAS_DAYS` |
| The placeholder of a control | 200 characters | on `control_options` | `core::presentation::blocks::MAX_PLACEHOLDER_LEN` |
| The words of a control or a format for a yes and for a no | 40 characters each | on `control_options` or `format_options` | `core::presentation::blocks::MAX_YES_NO_LEN` |
| The unit of a number | 16 characters | on `format_options` | `core::presentation::formats::number_with_unit::MAX_UNIT_LEN` |
| The choices that have a colour | 200 | on `control_options` or `format_options` | `core::presentation::palette::MAX_COLORS` |
| The colours that a colour control suggests | 24 | on `control_options` | `core::presentation::controls::color::MAX_PRESETS` |
| The tags that a tags control suggests | 200 | on `control_options` | `core::presentation::controls::tags::MAX_SUGGESTIONS` |
| A tag | 100 characters | on the field; for a suggestion on `control_options` | `core::presentation::controls::tags::MAX_TAG_LEN` |
| The field and the value that fill in a date | 60 characters each | on `control_options` | `core::presentation::dates::MAX_SET_WHEN_LEN` |
| The key of an item in a collection with text keys | 64 characters | on the field | `core::items::text_key::MAX_LEN` |
| The digits of a decimal | 30 | on the field | `core::items::decimal::MAX_DIGITS` |
| How far ahead a change may be scheduled | 5 years | on `run_at` | `core::items::revisions::MOST_AHEAD_SECS` |
| How many runs try to make a scheduled change that the database or a stop interrupts each time | 10 | the change ends as `failed` ([revisions.md](revisions.md#after-a-stop-or-an-error)) | `core::items::revisions::MOST_TRIES` |
| A formula or a condition | 1,000 characters | on the field | `core::items::expr::lex::MAX_SOURCE` |
| Brackets inside each other in a formula | 24 | on the field | `core::items::expr::lex::MAX_DEPTH` |
| Operators of a formula | 48 | on the field | `core::items::expr::lex::MAX_OPERATORS` |
| Items of one call or list in a formula | 16 | on the field | `core::items::expr::lex::MAX_ITEMS` |
| The result of a formula, and each text on the way to it | 64 KiB | on the field | `core::items::expr::lex::MAX_RESULT_BYTES` |
| What a formula reads | 16 MiB | on the field | `core::items::expr::text_limit::MAX_READ_BYTES` |
| The rules of a field | 20 | on the field | `core::items::rules::MAX_RULES` |
| The message of a rule | 200 characters | on the field | `core::items::rules::MAX_MESSAGE` |
| The name of a webhook | 80 characters | on `name` | `core::automations::check::MAX_WEBHOOK_NAME_LEN` |
| The address of a webhook | 2,048 characters | on `url` | `core::automations::check::MAX_WEBHOOK_URL_LEN` |
| The collections of a webhook | 100 | on `collections` | `core::automations::check::MAX_WEBHOOK_COLLECTIONS` |

[formulas-and-rules.md](formulas-and-rules.md#formulas) explains the limits of a formula. A number in the options of a control or a
format has a smallest and a largest value; the answer names both. The length of a text field of your own collections is an option of its
control.

## What costs most

| What | Why it costs | What keeps it from stopping the others |
|---|---|---|
| Resizing a picture | All pixels are in memory, and a core works on them | Turns by the number of pixels, so a large picture is resized alone; a copy is made once and kept; the pixels are counted from the header, before they are read ([files.md](files.md#transforms)) |
| Uploading a file | It is in memory until it is stored | One room for all uploads, of which one person has a half; the right to upload is checked before the first byte is read ([files.md](files.md#limits)) |
| Holding many requests or connections open | Each takes memory and an open file of the system | A size and a time for each body, a room for those of signed-in callers and another for everybody else's, a number of open requests for each address and of connections for the server ([connections.md](connections.md#what-one-client-can-hold)) |
| Searching, filtering or sorting without an index | PostgreSQL reads the whole table, on one of a few connections | The time limit of a query, and the number of its conditions; visitors have a few connections of their own, so their slow queries keep only other visitors waiting; an index makes it cheap ([performance.md](performance.md#the-time-limit-of-a-query), [search.md](search.md#indexes)) |
| Counting the items of a large collection | Every row is read | The time limit of a query; `count=estimate` reads the statistics instead ([performance.md](performance.md#two-million-rows)) |
| A list with many or large items | The answer is built in memory | The number of items and their memory, counted while the rows are read ([queries.md](queries.md#paging)) |
| An export | It reads a whole collection | It goes on in batches that take turns, so exports never hold all connections, and none while a client reads slowly ([performance.md](performance.md#the-time-limit-of-a-query)) |
| Checking or setting a password, making recovery codes | Each hash takes memory and a core on purpose | Turns for the whole server, and the limits of attempts for each address and email ([auth-security.md](auth-security.md#passwords-hashed-at-the-same-time)) |
| Writing many items in one request | Each has its checks, its rules and its version | The number of changes in one request, and the rate limit of writes |
| Formulas and rules | They run at every write | The limits of a formula, which has no loops ([formulas-and-rules.md](formulas-and-rules.md#formulas)) |
| Webhooks, email and other background work | It waits for other servers | It runs as jobs, a few at once, beside the requests; `headla worker` moves it to a process of its own ([jobs.md](jobs.md#running-workers)) |
| Changing the data model of a large collection | PostgreSQL checks or writes every row, or builds an index | Only who may change the data model can ask for it; it has no time limit, so do it at a quiet hour |

## Checks that look at several values together

A value can be right alone and wrong beside another one. These are the checks of Headla itself; the rules of your own fields are in
[formulas-and-rules.md](formulas-and-rules.md#rules).

| What is looked at together | Refused | Answer |
|---|---|---|
| The status and the roles of all people | A change that takes away the last active administrator | `409 STATE_CONFLICT` |
| The roles of a person before and after the check | A change of a person whose roles somebody else changed meanwhile | `409 STATE_CONFLICT` |
| A role that requires two-factor sign-in, and your own account | Requiring it for a role you hold before you have it; turning it off while a role of yours requires it | `409 STATE_CONFLICT` |
| The password and the linked providers of an account | Removing the last way to sign in | `409 STATE_CONFLICT` |
| A password, the name of the project and the name and email of the person | A password made of one of them | `400 VALIDATION_FAILED` on `password` |
| The two longest lives of a session | A session without "Keep me signed in" that lasts longer than one with it | `400 VALIDATION_FAILED` on `session_unremembered_hours` |
| A role and the roles it is based on | A loop, and a base that is a built-in or the Administrator role | `400 VALIDATION_FAILED` on `based_on` |
| A role or an access policy, and the roles that use it | Deleting it while a role is based on it or has it | `409 STATE_CONFLICT` |
| The allowed addresses of a role, and the address you use now | A list that would lock you out | `400 VALIDATION_FAILED` on `ip_allow` or `based_on` |
| The values a grant fills in, its right and its collection | Values for a grant that blocks or only reads, or for a field that is not there | `400 INVALID_BODY` |
| The type of a field and its other properties | A property that the type cannot have | `422 PROPERTY_NOT_APPLICABLE` |
| The fields of an index | A field named twice or of a type without an index; for the same fields as another index `409 STATE_CONFLICT` | `400 VALIDATION_FAILED` on `fields` |
| All formulas and rules of a collection | Formulas that read each other in a circle, and a result that does not fit the type of the field | `400 VALIDATION_FAILED` on the field |
| The fields of an item | A write that breaks a `required`, `readonly` or `valid` rule, judged on the item as it will be | `400 VALIDATION_FAILED` on the field |
| A value and those of the other items | A second one in a unique field | `409 DUPLICATE_VALUE` |
| A one-to-one link and the items that are linked already | A second link to the same item; changing a relation to one-to-one while items share a target | `409 STATE_CONFLICT` or `409 DUPLICATE_VALUE` |
| An item and those that link to it | Deleting it while a relation forbids that | `409 STATE_CONFLICT` |
| The time, the action, the changes and the draft version of a schedule | A time that has passed, a publish with changes or without a version, a change with a version or without changes | `400 VALIDATION_FAILED` on `run_at`, `changes` or `draft_version` |
| A publish and the draft of the item | A publish, now or scheduled, when there is no draft, or of another version of the draft than the one there is | `404 RESOURCE_NOT_FOUND` when there is none now, else `409 STATE_CONFLICT` |
| The crop of a picture and its size | A crop that is not inside the picture | `400 INVALID_QUERY_PARAMETER` |
