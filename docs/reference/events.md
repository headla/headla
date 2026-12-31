# Events

Generated from the event catalogue (`headla_core::event_catalogue`, listed by each domain in `core/src/<domain>/events.rs`): do not edit by hand.
An event is what a service says happened, after a change was committed; see [jobs.md](../jobs.md).
Run `cargo test -p headla-arch --test registries -- --ignored bless` after adding or changing an event.

## item.created

An item of a collection was created.

* Data: `collection`, `id`
* Published by: `ItemService`

## item.updated

An item of a collection was changed.

* Data: `collection`, `id`
* Published by: `ItemService`

## item.deleted

An item of a collection was deleted.

* Data: `collection`, `id`
* Published by: `ItemService`

## user.created

An account was created (also by an invitation).

* Data: `id`
* Published by: `UserService`

## user.updated

An account was changed.

* Data: `id`
* Published by: `UserService`

## user.deleted

An account was deleted.

* Data: `id`
* Published by: `UserService`

