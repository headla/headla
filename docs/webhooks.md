# Webhooks

A webhook tells another service that content changed: a static site rebuilds, a cache clears. It is the first thing of the
automations domain; later automation actions are new files beside it in `crates/services/src/automations/actions/`.

## A webhook

| Field | |
|---|---|
| `name` | What it is for (1 to 80 characters). |
| `url` | Where deliveries go. `https://` always; `http://` only for this machine (`localhost`, `127.0.0.1`, `[::1]`), so a receiver in development works and nothing travels in the clear to another machine. No user name or password in the address, no spaces, at most 2048 characters. An address that is an IP which [Headla never calls](connections.md#where-headla-never-calls) (such as `169.254.169.254`, `0.0.0.0`, `::` or a multicast IP) is refused, and a host name that leads to one is refused [when a delivery is sent](#where-a-delivery-never-goes). |
| `collections` | The collections it listens to. None listed means every collection. |
| `events` | `created`, `updated`, `deleted` (at least one): the item events `item.created`, `item.updated`, `item.deleted`. |
| `enabled` | The on/off switch. A webhook that is off is sent nothing, also for a delivery queued before it was switched off. |

Only administrators manage webhooks: every route needs a grant on the resource `headla:webhooks` (superusers hold every grant,
nobody else holds this one unless an administrator gives it). The Webhooks page is under Settings, Developers, and shows for people who may read them.

## The key

Each webhook has a key that signs its deliveries (`whsec_` and 244 random bits). It is **shown once**: in the answer that makes the
webhook (`201`, field `secret`) and in the answer of `POST /webhooks/{id}/secret`, which makes a new key (the old one stops working
at once). A list or a read never has it. It is stored sealed with the server secret (AES-256-GCM, purpose `webhook-secret`) and
`headla secret rotate` seals it again with the others. The activity entry of a webhook says what changed and never the key.

## A delivery

When an item is created, changed or deleted, the change writes its event to the outbox in the same transaction (see
[jobs.md](jobs.md)). The relay turns it into a `webhooks.dispatch` job, which finds the switched-on webhooks that listen to the event
and the collection and queues one `webhooks.deliver` job for each, once per webhook however many times the dispatch runs.
Delivery is at least once.

A delivery is a `POST` of a small JSON body:

```json
{"event":"item.updated","collection":"articles","item":7,"time":"2026-11-29T10:00:00Z","delivery":"6f1c…"}
```

`delivery` is the same for every attempt of one delivery, and so is the body, so a receiver can ignore a repeat. The headers:

| Header | |
|---|---|
| `X-Headla-Event` | `item.created`, `item.updated`, `item.deleted` or `webhook.test`. |
| `X-Headla-Delivery` | The `delivery` id. |
| `X-Headla-Timestamp` | Seconds since 1970 when this attempt was sent. |
| `X-Headla-Signature` | `sha256=` and the lower-case hexadecimal HMAC-SHA256, under the key, of `{timestamp}.{body}`. |

The receiver computes the same HMAC over the timestamp, a dot and the raw body, compares in constant time, and may refuse a timestamp
that is too old. (The same signature, `headla_net::sign`, signs the log export.)

An attempt that does not get a `2xx` answer within 10 seconds fails. The job runs again after a growing wait (about 5, 10, 20, 40 and
80 seconds, each with jitter), six runs in all; after the last, the job stays in the failed list of the Jobs page (`webhooks.deliver`),
where **Retry** gives it all its runs again. Redirects are not followed. The receiver's answer is not kept, only its status.

Every attempt is recorded (`headla_webhook_deliveries`): its attempt number, the status (`ok`, `retry` when more attempts follow,
`failed` when none are left), the receiver's HTTP status, the reason for a failure and how long it took. The newest 100 attempts of a
webhook are kept. [limits.md](limits.md#for-the-whole-server) lists these numbers with the other limits.

## The API

| Endpoint | |
|---|---|
| `GET /webhooks`, `POST /webhooks` | List (newest first); make (`201`, with `secret`). |
| `GET /webhooks/{id}`, `PATCH /webhooks/{id}`, `DELETE /webhooks/{id}` | Read; change the fields that are given; delete with its deliveries. |
| `POST /webhooks/{id}/secret` | A new key, shown once. |
| `POST /webhooks/{id}/test` | Send a signed test delivery (`webhook.test`) now, with no retry, and answer with its record. |
| `GET /webhooks/{id}/deliveries` | The latest attempts, newest first. |

A field that is not valid is a `400` problem that lists the field (`url`, `events`, `collections`, `name`); `select`, `insert`,
`update` and `delete` on `headla:webhooks` read, make, change (also the key and the test) and delete. Errors are
[problems](problems.md).

## Where a delivery never goes

A host name is not looked up when the webhook is saved, because it can lead somewhere else later. It is looked up for each new
connection. Headla drops every IP it gets that it never calls (link-local, `0.0.0.0`, `::`, multicast and a few more) and connects to one of the others;
the look-up that is checked is the one that is used. When no other IP is left, nothing is sent: the attempt fails, its record says that
the host leads to an address that Headla does not call, and it is tried again like any other failure. The rule holds for
[every call to another server, with the whole list](connections.md#where-headla-never-calls).

## What is not covered

A receiver in a private network (`10.0.0.0/8`, `192.168.0.0/16`, `fd00::/8`) or on this machine is a normal case, so a webhook may lead
there: a person who may make webhooks is an administrator. When the server must not reach such a network,
[a firewall for outgoing calls](security/operating.md#8-a-firewall-for-outgoing-calls) is the guard.
