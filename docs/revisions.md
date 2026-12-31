# Revisions, drafts and scheduled changes

Every change to an item is kept as a version that can be compared and put back, changes can wait as a draft until they are
published, and a change can be set for a time. The routes are under `/items/{collection}/{id}`; those of a file
are under `/files/{id}` with the same names and answers (`GET /files/{id}/revisions`), because `/items` refuses the collection `files`.

## Who may see and do what

Everything here follows the grants and the row policies of the collection of the item, and is stricter than reading the item:

* **Seeing** the versions, the draft and the schedules of an item needs the right to **read** the collection and to **change** the item
  (the grant `update`, and the row policy for `update` must let the person change that row). A visitor who may read a public item does not see who edited
  it, when, or what waits unpublished. What is shown is limited to the columns the person may read.
* **What the routes answer** to someone who may not: `403` when the grant is missing, and also when the person may read the item but the row policy
  for `update` leaves it out. The second one gives the reason in the same words as a refused `PATCH /items/{collection}/{id}`, and says nothing
  about the versions, the draft or the schedules. The versions of a file answer in the same way. An item the person may not read is `404`,
  exactly like one that does not exist.
* **Putting a version back, saving or publishing a draft, scheduling** is an ordinary update by the person: their column grants, the row policy and the
  validation apply, and the result is a new version. A refusal of a value that was saved earlier names its
  field, and what it holds, only when the person may read that field.
  A field that was deleted after the save is left out of a version that is put back. A draft or a scheduled change that holds one is refused, and
  the field is not named to anyone, as it is not shown in the draft either; the server log names it.
* A draft and a scheduled change also show what the **presets** of the person's grants fill in, and Headla keeps which fields those are. Nobody sent
  them, so they are worked out again when the change is written to the item, from the presets that the person who publishes, or whose schedule
  runs, has then. A preset that was changed since gives its new value; one that is gone, or that this person does not have (an administrator has
  none), leaves the field of the item as it is. A preset never replaces a field that was sent to the draft before.
* A **scheduled change runs as the person who set it**, with their grants checked again when it runs. If they have lost the right, or the item is
  now hidden from them, the schedule ends as `failed` with the reason and nothing is written. A change set with an API token cannot run later (a token
  is not a person) and ends as failed too.
* The **reason of a failed change** is written for the person who set it, and can name a field and what it holds. Headla keeps which fields it speaks
  of. Somebody else who lists the schedules gets the reason only when they may read all of those fields, and otherwise a general sentence.
  When one of those fields is deleted, any field of the collection is deleted or one of those fields gets another key in the moment the failure is
  kept, or the rights cannot be read just before the change or when it fails, a general reason
  that names no field is kept for everybody; the change still ends as `failed`. So it is when the reason speaks of a field that this collection
  does not have, such as one of another item that the change would have saved with it.
* A reason that says the **name of a row policy** is shown only to the person who set the change and to those who may read the row policies (the
  privilege `select` on **Roles & permissions**). Anybody else gets the general sentence.

## Revisions

A revision is the whole row after a change, who made it, when, the request, and the fields that changed (before and after). It is written in the
transaction of the change, so there is one if and only if the change committed. The versions of an item count from 1. An item that is deleted takes its
versions, its draft and its schedules with it, in the same transaction and whatever way it goes: by a request, with another item it is linked to
(`on_delete: CASCADE`), or by SQL. Triggers on the table of each collection (`headla_items_deleted`, `headla_items_truncated`) do it, also when
the person who deletes may not see the item. The activity list (`GET /activity`) still records the change itself.

A draft or a scheduled change is only written for an item that is there: when somebody deletes the item at the same moment, either the delete is first
and the save answers `404`, or the delete waits for the save and takes what it wrote. Other changes of the item do not wait for the save,
unless they give another value to a field that has to be unique: PostgreSQL makes such a change wait like a delete.

A [decimal](data-model.md#decimals) is a text in a version and in an activity entry, as in the item (`"1234.50"`), so it holds every digit, and a version
that is put back writes the same digits.

| Route | What it does |
|---|---|
| `GET /items/{collection}/{id}/revisions` | The versions, newest first (`limit`, `offset`), at most 200 at once and [at most 64 MB of them](queries.md#paging). |
| `GET /items/{collection}/{id}/revisions/{version}` | One version. |
| `POST /items/{collection}/{id}/revisions/{version}/restore` | Put a version back: its fields (not the key, not the fields Headla fills in, only the columns the person may write, and not a field that was deleted since) are written as an update. Answers the item. |

The versions of a file (its title, filename, description and the fields the project added) are under `/files/{id}/revisions`, with the same three
routes and rules ([files.md](files.md#the-api)). Its draft and its scheduled changes, described below for an item, are under `/files/{id}` too.

`HEADLA_REVISIONS_KEEP` is how many versions of each item are kept (default 50; `0` keeps all of them). A job at 04:15 UTC forgets the older ones.

## Drafts

A draft holds the fields of an item that differ from the live item, one draft for each item. The API serves the item as it is until the draft is published.
A draft has a `version`, a number that goes up with each save. A draft that is thrown away and made again has a version that no draft had before.

**What is published is what the person who publishes has seen.** `POST …/publish` names the `version` of the draft that was looked at:
`{"version": 7}`. When the draft has another version by then, the answer is `409 STATE_CONFLICT`, and the item and the draft stay as they are: read
the draft again, look at it and publish its new version. Without a version the answer is `400`. The version is checked in the transaction that writes
the item and removes the draft, so somebody who saves the draft at the same moment loses nothing: either the publish is refused, or the save waits in a new
draft.

The version stands for the whole draft. A person who may not read every field of it gets the draft without those fields, and the version all the same.
When a publish by that person would change those fields too, the draft says `"hidden": true`, without their names or how many there are; otherwise it has no
`hidden`. The publish is not refused for that alone: it is an ordinary update by the person who publishes, so it is refused when they may not change one of
those fields, and otherwise it makes their values live with the rest. Who must not publish a value unseen needs the right to read that field, or no right to
change it.

The publish fills in the [presets](permissions.md) of the person who publishes, so `hidden` also counts a field that only a preset of theirs would change,
whether the draft holds it or not (a preset such as the time of now is never kept in a draft).

Two kinds of saved values are never made live, so `hidden` does not count them. One is a value that a preset of the person who saved the draft filled in:
the presets of the person who publishes take its place. The other is the value of a field that is gone.
A field that was deleted after the save is no longer part of the collection; the publish of a draft that still holds one is refused with `400`.

A draft holds plain fields only: a field that has no column, one that Headla fills in, or one that makes or changes another item cannot wait in a draft.
Each value is kept as the publish will write it, so what is looked at is what goes live: a boolean sent as `"1"` is `true`, and a date and time sent with an
offset is the same moment in UTC (`2026-01-31T10:30:00+06:30` is `2026-01-31T04:00:00Z`).

| Route | What it does |
|---|---|
| `GET /items/{collection}/{id}/draft` | The draft (`version`, `data`, `user`, `updated_at`, and `hidden` when your publish of it would change fields you may not read), or `null`. |
| `PATCH /items/{collection}/{id}/draft` | Add fields to the draft (a field named again takes the new value). The item is not changed. Answers the draft with its new `version`, in `presets` the fields that your [presets](permissions.md) filled in at this save, and in `previous_version` the version the fields were added to (`null` when there was no draft): when that is not the one you looked at, somebody else saved in between. |
| `DELETE /items/{collection}/{id}/draft` | Throw the draft away. |
| `POST /items/{collection}/{id}/publish` | Make the draft live, in the `version` of the body: its fields are written as an update by the person, and the draft is gone. Answers the item. |

## Scheduled changes

`POST /items/{collection}/{id}/schedules` with `{"run_at": "2026-12-01T09:00:00Z", "action": "publish", "draft_version": 7}` makes the draft live at that time; with
`{"run_at": …, "action": "change", "changes": {"status": "archived"}}` it sets those fields (that is how an item is unpublished: its status field is set to the
value that means so). The time is in UTC (it ends with `Z` or `+00:00`), in the future and at most five years ahead. A `publish` needs a draft when it is set,
and `draft_version` is the `version` of it that was looked at: without it the answer is `400`, and `409` when the draft was changed meanwhile.
When the draft was changed after that, or is gone, at the time of the publish, nothing is written, the draft stays, and the schedule ends as `failed`
with the reason "The draft was changed after this was scheduled." Set the publish again for the new draft.
`GET …/schedules` lists them (those still to happen first, then the newest that are over, each `pending`, `done`, `failed` with `error`, or
`cancelled`), and `DELETE …/schedules/{id}` cancels one that has not run.

A job (`items.publish_due`) looks every minute for what is due, and makes at most 50 changes in one run, one after the other.

### After a stop or an error

Every scheduled change ends as `done`, `failed` or `cancelled`, and none is made twice:

* The change of the item, the end of the schedule and, for a publish, the removal of the draft are saved together or not at all. When the server
  stops in the middle of a change, the item and the draft are as they were, and the change is still `pending`.
* What is `pending` and due is made at the next run. A change whose time came while no server ran is made in the first minutes after the
  start, however late that is.
* A change that the data model of now refuses ends as `failed`: when one is refused, Headla compares the data model that it was checked with to the one in
  the database, and a change that was checked with an older one waits for the next run. So a collection or a field, also one that only the
  draft of a publish names, can get another name at any moment. The end is final, and the others of the run still have their turn.
* A change that nothing refuses and that cannot be made now stays `pending`, and the next run tries it again: the database is away for a moment or has
  no free connection, memory or disk space, a query takes longer than a request may (`HEADLA_QUERY_SECONDS`, also for a wait behind a lock),
  another change of the same items comes first, or the data model changes while it is made or just before.
  The others have their turn before it. After 10 tries, those that a stop interrupted among them, the next run ends it as `failed` with a reason
  that asks to look at the item, and it is never made by itself after that.
* The changes of one item are made in the order of their times: a later one waits until the earlier one has ended.
* When two servers take up the same change at the same moment, one of them makes it, and what the other one wrote is undone.
* When a change is cancelled in the moment it is made, either the cancel comes first and nothing is changed, or it is answered with `404` because the
  change is done.

## The admin

* The right panel of an item page lists its **versions** (who, when, which fields). A version opens **side by side with the item now**: each field with its
  value in both, the fields that differ marked in words, and **Restore this version**, which asks first and is itself saved as a new version.
* The Save menu has **Save as draft**: what the form changed is saved as the draft and the item stays as it is. An item with a draft shows a notice with
  the values it holds, each written whole whatever the format of its field leaves out in a list (the day and the clock of a moment, all digits of a
  number, the source of a Markdown text with the address of every link and picture, a person with their email or their ID), **Load into the form**, **Publish** and **Discard draft** (it asks first). **Publish** makes the draft live that the notice shows. When
  somebody has saved the draft meanwhile, nothing is published, and the notice names the fields of the new draft and says that it was changed, also when a
  field went, or when only a field that the person may not read can have changed. **Publish** then waits until the draft was loaded into the form. What the
  person saves themselves is no such change. When the publish would change fields that the person may not read, the notice says that publishing it changes fields that are not shown to
  them, and so does the form of a scheduled publish. A linked item is shown by its name; one that the field does not offer to choose from has its key
  beside the name, and one whose name you may not see or that could not be loaded is said to be so, with its key. Until the names are there, **Publish** waits.
* The panel also has **Scheduled changes**: publish the draft at a time, or, for a collection with a `status` field that has choices, set the status to a
  value that means unpublished at a time; and a button to cancel one that has not run. The form says when the draft it would publish was
  saved and what it changes, with the values, and waits until a changed draft was loaded, as **Publish** does; the notice then says so too, and offers the new
  draft. The list says when a draft was changed after its publish was set, so it will not be published. The time of a change is typed in UTC; the lists show times in the person's time zone.
