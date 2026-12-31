# Files and the media library

Pictures and documents are uploaded, kept, shown in the admin's media library, used by items and sent back,
resized on request. This page says how it works and what to configure.

## What a file is

A file is an item of the collection `files`, so everything that works for a collection works for it: grants, row
policies, filters, search, sorting, the activity list, relations. The collection is made when the server starts (and
in the demo). A role gets rights on it in *Roles & permissions*, and a row policy can limit who sees which files (for
example `uploaded_by` equal to the signed-in person). It is a system collection
([data-model.md](data-model.md#system-collections)): its items are read and changed through `/files`, never through `/items`.

| Field | What it holds |
|---|---|
| `title` | What the library shows. The file name without its ending when none is given. |
| `filename` | The name a download is saved under. Cleaned: no path, no control characters, no quotes. It ends with [an ending of the type](#the-ending-of-the-name). |
| `type` | The media type, **read from the bytes**, never from what the sender said. |
| `size` | Bytes, as the file is kept: a photo is smaller without its [camera data](#the-camera-data-of-photos). |
| `width`, `height` | Pixels, for a picture. |
| `checksum` | SHA-256 of the bytes that are kept. |
| `description` | Free text. |
| `storage` | The key the bytes are kept under (hidden): a random UUID the database makes. A request cannot set it. |
| `uploaded_by`, `date_created` | Who and when. |

### The ending of the name

The name of a file ends with an ending of the type its bytes have, so a saved file never starts as a program and never opens
as a page. A name with another ending, or with none, is not refused: it gets the usual ending of the type added. A text sent as
`invoice.png.bat` is kept as `invoice.png.bat.txt`, a picture sent as `x.html` as `x.html.png`. Upper and lower case count the same (`photo.JPG` stays).

| Type | Endings, the usual one first |
|---|---|
| PNG, JPEG, GIF, WebP | `png`; `jpg`, `jpeg`, `jfif`; `gif`; `webp` |
| MP4, M4V, MOV, WebM, Ogg video | `mp4`, `m4v`; `m4v`, `mp4`; `mov`; `webm`; `ogv`, `ogg` |
| Ogg sound, MP3, WAV | `ogg`, `oga`, `opus`; `mp3`; `wav` |
| PDF | `pdf` |
| ZIP | `zip`, `docx`, `xlsx`, `pptx`, `odt`, `ods`, `odp`, `epub` (documents and books that are ZIP files inside) |
| Plain text | `txt`, `csv`, `md`, `log`, `json` |

The same rule holds when a `PATCH`, a published draft, a scheduled change, a restored version or a change through a relation field of another item changes the name, and each time a file is sent: a file kept before the rule keeps its
old name in the library until it is changed, and is saved under one that fits. A resized copy in another format gets the ending of
that format (`photo.png` as WebP is saved as `photo.png.webp`). A file whose bytes are of no known type at that moment goes by the type found when it
was uploaded; when there is none either, its ending is `bin`. That type also counts for a draft, a scheduled change and a change through a relation
field, and for a `PATCH` while the store does not answer: the change is saved all the same.

### The camera data of photos

A photo of a phone often says where it was taken, when, and with which device. Whoever may read the file could read that too, so Headla
takes these data out of every JPEG, PNG and WebP picture that is uploaded, before it is kept:

* What goes: EXIF, XMP, IPTC, comments and other texts (also a note of the author or the copyright), previews (also the one that the first
  block of a JPEG can hold), blocks of the device's own, and everything after the end of the picture, where phones put a second picture or a
  short film. A photo with an HDR picture beside the ordinary one keeps the ordinary one.
* What stays: the picture data, byte for byte (nothing is packed again, so nothing is lost), the colour profile, and the turn of the photo, so a
  photo that was taken sideways is still shown upright. A JPEG keeps the density in its first block, and an animation all its frames.

`size` and `checksum` are those of the file as it is kept, so they differ from the file on the phone when something was taken out. A picture without such
data is kept as it was sent.

**To keep the data**, turn on *Settings → Files → Keep the camera data of photos* (`keep_camera_data` in `PATCH /settings`, off by default; it needs
the right to change the settings). Pictures are then kept byte for byte as they were sent, and everyone who may read a photo can read where it was
taken. The setting counts for the uploads that follow. It changes no file that is there: a photo that was kept with its data
has them until it is uploaded again.

Only these three formats are cleaned. A GIF, a video (a phone writes the place into it too), a sound and a document are kept as they were sent.
Each format does this in its own file of the registry of picture formats (`crates/services/src/files/codecs/<id>.rs`).

### Who changes which file in the demo

**The demo author changes only the files the author uploaded.** The demo gives the author role one row policy
named "own files" on `files` for `update` (`uploaded_by` equal to the signed-in person, as the rows it changes and as the check). The
author still reads every file, and has no delete grant on files, so the author removes none. A change of another person's file is
refused with `403 PERMISSION_DENIED` and the file stays as it was. An API token of the author role belongs to no person, so it changes
no file and is told so; a visitor gets the ordinary refusal. The editor and the administrator change every file. A project made with an
earlier demo keeps its policies until the demo is made again (`headla db reset --demo`).

### Fields of the project

A project may add its own fields to `files` in the data model (an alternative text, a licence, a link). `GET /files/{id}` takes the
`fields` and `rights` of an item's read, and `PATCH /files/{id}` changes the title, the filename, the description and every field the
project added, with the checks, grants and rules of any item. The facts Headla keeps (`type`, `size`, `checksum`, …) are refused with a 400
that names the field, also when another item changes the file through a relation field (`{"cover": {"id": 5, "title": "Cat"}}`), and the fields every file has cannot be renamed, because Headla reads them by name. The details of a file in the media library show the added fields under the description.

### Older versions, drafts and scheduled changes

A file has versions, a draft and scheduled changes as any item has ([revisions.md](revisions.md)), below its own address:
`/files/{id}/revisions`, `/draft`, `/publish` and `/schedules`. They hold the metadata, never the bytes: a file's bytes do not change. A draft or
a scheduled change that names a fact Headla keeps is refused as in `PATCH /files/{id}`, and an older version brings back the title, the filename,
the description and the fields of the project only.

### Only an upload makes a file

`POST /files` is the one way to a new file, because it brings the bytes. A relation field of any kind links files (`{"cover": 5}`,
`{"attachments": {"link": [5]}}`) and changes them (`{"cover": {"id": 5, "title": "Cat"}}`), and never makes one: `{"cover": {"filename": "a.png"}}` or
`{"attachments": {"create": [{"filename": "a.png"}]}}` is refused with a 400 at the relation field, and nothing of the request is saved. Upload the
file first, then link its `id`. A caller who may not add files gets the ordinary 403. In the item form a one-to-one to the files offers the files to
choose from and no *Create new*.

The bytes are not in the database. A `Storage` driver keeps them under the key (`crates/services/src/files/storage.rs`).
`HEADLA_FILES_DRIVER` picks the driver at start: `local` (the default, a folder of this machine's disk) or `s3` (a bucket of
an S3-compatible store: S3, MinIO, R2), so several servers, or a server that can lose its disk, share the files. Memory is the
default of a service that was not given another. The drivers are a registry (`crates/services/src/files/drivers`, one file each):
a driver names the variables it reads and builds itself from them, and nothing outside it knows where the bytes are.

### The folder of the local driver

Only the account Headla runs as can read the files on the disk: another account of the machine would read them past
every grant and row policy. The local driver makes its folder, and the folders above it that are missing, with the rights `0700` and each
file with `0600`, whatever the umask of the server is. A file that cannot be written whole (the disk is full) leaves nothing behind.

A folder that exists keeps its rights, because you may have a reason for them. When its group or everybody has any right on it, each start
prints a warning that names the folder and its rights. To close it, run `sudo chmod 700 <folder>`. This also protects
the files an earlier version of Headla left readable, since nobody else can reach them any more.

On Windows the folder and the files get the rights of the folder they are made in, and Headla does not check them.

### One place for each project

Every night Headla removes the stored files that its own database does not name. So a folder, or a prefix in a bucket, holds the files of one project
only. Each project has an ID in its database, and the first project that starts on a place writes that ID into a small file beside the uploads, the
marker `headla-project`. A place that has no marker yet, also one with files from before the marker was known, belongs to the first project that starts on it.

- **The start stops when the marker names another project.** Nothing is removed. Give the project a place of its own: another folder in
  `HEADLA_FILES_DIR`, another bucket, or another prefix in `HEADLA_FILES_S3_PREFIX`.
- **When you moved a project there on purpose**, stop the other project first, then run `headla files take-over` once, with the settings of the project
  that moved. A server of the other project that still runs would go on keeping its uploads there, and they would be removed. The files there are then this
  project's: the next night Headla removes the ones that it does not know, and the other project does not start there any more.
- **The clean-up reads the marker again before it removes anything.** When the marker is missing or names another project, nothing is removed and the
  job `files.sweep` fails with the reason on the Jobs page. The next start of Headla writes a missing marker again.
- When the store does not answer within 5 seconds at the start, Headla starts with a warning, and the clean-up removes nothing until it finds the
  marker. The first upload after that writes the marker before it keeps the file; when the place is another project's, the upload is refused.

A backup of the database holds the ID, so a restored project finds its own files. A copy that runs beside the original has the same ID and is not told
apart from it: give it [an ID and files of its own](backups.md#test-a-restore) before you start it.

### S3-compatible storage

```
HEADLA_FILES_DRIVER=s3
HEADLA_FILES_S3_ENDPOINT=https://s3.eu-central-1.amazonaws.com
HEADLA_FILES_S3_BUCKET=headla-files
HEADLA_FILES_S3_PREFIX=headla/
HEADLA_FILES_S3_REGION=eu-central-1
HEADLA_FILES_S3_ACCESS_KEY=AKIA...
HEADLA_FILES_S3_SECRET_KEY=...
```

| Variable | Meaning | Default |
|---|---|---|
| `HEADLA_FILES_S3_ENDPOINT` | The address of the store: scheme, host and port only. `https://<account>.r2.cloudflarestorage.com` for R2, `http://127.0.0.1:9000` for a MinIO on this machine. | required |
| `HEADLA_FILES_S3_BUCKET` | The bucket; it must exist. 3 to 63 lower-case letters, digits, dots and hyphens (a name a host can carry); any other name stops the start. | required |
| `HEADLA_FILES_S3_PREFIX` | What the name of every object starts with: at most 200 letters, digits, dots, hyphens and underscores, in parts divided by `/`. A `/` at the end is added when it is missing. Projects that share a bucket each need a prefix of their own. | `headla/` |
| `HEADLA_FILES_S3_REGION` | The region the requests are signed for (`auto` for R2). | `us-east-1` |
| `HEADLA_FILES_S3_ACCESS_KEY`, `HEADLA_FILES_S3_SECRET_KEY` | The keys of an account that may put, get, list and delete in the bucket. The secret is never printed or logged. | required |

Headla keeps every object under one prefix of the bucket, `headla/` unless `HEADLA_FILES_S3_PREFIX` names another: a file's bytes are the object
`headla/<key>` and its resized copies `headla/<key>.<copy>`. It writes, reads, lists and deletes nothing outside that prefix, so the bucket may be shared with
other software: the nightly sweep lists its own prefix only and never removes an object at the root of the bucket or under another prefix. When you change
the prefix of a project that has files, move the objects to the new prefix too, the marker included. The marker is written with the condition
`If-None-Match: *`, so of two projects that start at the same moment one gets the place; a store that does not know the condition works too, without
this protection at that one moment.

A store of AWS (`*.amazonaws.com`) is addressed by host (`<bucket>.s3.<region>.amazonaws.com/<key>`), any other store, and a
bucket with a dot in its name (the certificate of AWS covers one label only), by path (`<endpoint>/<bucket>/<key>`), which MinIO
and R2 take. Headla reads an object
up to the size that the same answer of the store gives for it, never up to today's upload limit, so a file kept under a higher limit stays readable after
the limit is lowered; a picture that is resized is read whole up to 64 MiB, whatever the store said of its size before; a file is sent a part at a
time through a signed `Range` request, and a page of the listing is read
up to 8 MiB. Some stores ignore `Range` and send the whole object for each part: Headla then drops the bytes before the part
as they arrive, keeps the part only and stops reading after it, for an object up to `HEADLA_FILES_MAX_BYTES`, or 256 MiB when that is more. Such a
store works, but large files are slow on it. An answer without a `Content-Length` (a proxy may send an object in chunks) is read up to the same
limits, and the log warns of it when a whole object comes that way. A store that ignores the prefix of a listing, or sends another
part than the one asked for, is refused: the request fails, and nothing is deleted. A listing ends whatever the store answers: one
that names a page twice, or that has more pages, objects or text in its names than [limits.md](limits.md#for-the-whole-server) allows, is refused in the same
way. The nightly sweep reads the list of all objects a page at a time, at most 2,000 pages, and keeps only the ID and the age of each file (about 100 MB of memory
for 2,000,000 files). With full pages of 1,000 objects, as most stores send them, that is a list of
2,000,000 objects under the prefix; a store with smaller pages gets there earlier (with pages of 100 at 200,000 objects). With more the sweep
fails, removes nothing and logs why; uploads and downloads go on. An object whose name Headla never writes is left alone. An endpoint that is refused at start is named by its host only, so a key or a password written into it never reaches
the log. Every request is signed with AWS Signature Version 4
(`crates/net/src/sigv4.rs`) and goes through Headla's one outbound client. A plain
`http://` endpoint on another machine stops the start unless `HEADLA_ALLOW_PLAINTEXT` names `files` or its host
([connections.md](connections.md)); a missing setting or an unknown driver stops it too, with the name of the variable. When the
store refuses a request (a wrong secret is answered 403), the request to Headla fails with a plain 500 that says nothing of the
store, the status is logged, and an upload leaves no file without its bytes, also when the client has gone before the store answers.
Removing a file first lists the objects whose keys start
with its key and a dot (its resized copies), then deletes them, then the file's own object, and
lists once more to delete a copy that was written meanwhile. When the first list fails, nothing is
deleted. When this or a later step fails, the nightly sweep removes what is left later, once the store lists them correctly. A file with more
resized copies than one listing may have ([limits.md](limits.md#for-the-whole-server)) stays: the sweep removes the others and then fails, every
night, and the log names the key of the file, until you delete its objects from the bucket by hand.

The driver was tried with MinIO `RELEASE.2025-04-22T22-12-26Z`: it kept a picture uploaded through the API, returned it byte for byte and
resized, and held no object after the file was removed.

## The API

| Route | What it does |
|---|---|
| `POST /files` | Upload, `multipart/form-data` with the file in the field `file` (and optionally `title`, `description`). Needs the `insert` grant on `files`, which is checked before the form is read. `503` with `Retry-After` when too many uploads run at once ([Limits](#limits)). |
| `GET /files`, `GET /files/{id}` | The metadata, with the usual `fields`, `filter`, `search`, `sort`, `limit` and `count`; the list also by cursor (`after`, [api-names.md](api-names.md#pages-by-cursor)). Needs `select`. |
| `PATCH /files/{id}` | Change `title`, `filename`, `description` or a field the project added. Any other field is refused: it is known from the bytes. Needs `update`. |
| `DELETE /files/{id}` | Remove the item, its bytes and its resized copies. Needs `delete`. |
| `GET /files/{id}/revisions`, `GET /files/{id}/revisions/{version}` | The versions of the metadata, newest first (`limit`, `offset`), or one of them. Needs `select` and `update`, and a row policy that lets the caller change this file ([revisions.md](revisions.md)). |
| `POST /files/{id}/revisions/{version}/restore` | Put a version back: its title, filename, description and the fields the project added (not one that was deleted since) are written as a `PATCH` writes them, which is a new version. What Headla knows from the bytes stays as it is. Needs `update`. |
| `/files/{id}/draft`, `/publish`, `/schedules` | The draft and the scheduled changes, as those of an item ([revisions.md](revisions.md#drafts)). Need `select` and `update`. |
| `GET /files/export?format=csv` | The metadata of every file that `filter` and `search` find, as one file ([api-names.md](api-names.md#export)). Needs `select`. |
| `GET /assets/{id}` | The bytes, and the transforms below. Needs `select`. `?download` asks for a save instead of a show. |

An item that links to a file reads the file's fields with it (`GET /items/articles?fields=title,cover.filename`), filters by them
and is linked by the file's `id`, as for any relation. A file removed another way than `DELETE /files/{id}` (a cascade or SQL) loses its bytes at the next
sweep: the job `files.sweep` (every night at 04:30 UTC, [jobs.md](jobs.md)) lists the keys the driver holds and forgets those
that no item of `files` names, with their copies. Bytes younger than an hour are left for the next night, so an upload that
is being stored is never swept, and a key that the database could not have made (not a UUID) is never touched.

### Transforms

`GET /assets/{id}?width=320&height=200&fit=cover&crop=10,10,100,100&format=webp`

| Parameter | Meaning |
|---|---|
| `width`, `height` | Pixels, 1 to 4096. One of them keeps the proportions. |
| `fit` | `cover` (fills both, cuts the overflow, keeps the middle), `contain` (fits inside both), `inside` (as contain, never larger than the picture). Default `cover`. |
| `crop` | `left,top,width,height`, taken first, must be inside the picture. A photo that a phone stored sideways is turned upright before the crop. |
| `format` | `png`, `jpeg`, `webp` or `auto`. Default: the picture's own format. `auto` answers WebP for a PNG to a browser whose `Accept` header names `image/webp` (`image/*` is not enough: older browsers send it and draw no WebP), and the picture's own format in every other case, also when the answer would be wider or higher than a WebP can be (16,384 pixels); each gets its own copy, and the answer carries `Vary: Authorization, Accept`. Headla writes WebP without loss only, so `auto` keeps a photo (JPEG) as JPEG: its WebP copy would be larger. A format alone, without a size or a crop, changes the format at the picture's own size; a picture that has that format already is sent as it is, whatever its size, and no copy is kept (unless a JPEG is asked for at a `quality`). |
| `quality` | 1 to 100, for a JPEG answer that has a size, a crop or a format. Default 80. It changes nothing in a PNG or WebP answer, because both are written without loss. |

A resized copy is made once, also when several requests ask for it at the same time, and kept beside the original (the key, the transform and the format of the copy name it, as in
`<key>.w320-h--cover-c-.webp`), so the second request is a read.

**A picture keeps at most 50 resized copies**, so nobody can fill the disk or the bucket by asking for one size after the other. A
further size, crop, format or quality is answered all the same: the copy is made for that request and not kept, so the next request makes it
again. The copies that are kept stay until the file is removed. The server remembers the count for two minutes after the last
copy it let in, so each of several servers that share a store may let in up to 50 of its own. A copy that is not kept stays in memory until it is sent; those larger than 256 KiB take at most
256 MiB together, and one more is refused with `503` until there is room again. The same person, API token or visitor's address (an IPv6 address counts by its
/64 network) has at most 64 MiB of it at once, or one larger copy, so a reader who is slow on purpose cannot take all of it. When the
picture has no place left and there is no room for about as many bytes as the copy will have (a photo's: for each pixel three in a PNG, one and a half in a
WebP, and in a JPEG 0.1 at quality 10, 0.3 at 80 and 0.9 at 100), the request is refused before the picture is read and resized.

At most two pictures are resized at the same time, and a photo of
more than 26 million pixels is resized alone, so all resizes together take about 530 MB of memory at most, beside the picture files themselves and the copies that are not kept (measured for JPEG and WebP
pictures of 16 to 64 megapixels, also with see-through pixels; the figures are next to `MOST_PIXELS` in `crates/services/src/files/codecs/mod.rs`). The
answer has an `ETag`, and a request with `If-None-Match` gets `304`; no copy is made for a request that names the tag, kept or not (`*` names none, so its copy is made first). **PNG, JPEG and WebP pictures can be resized** (PNG
with a reader and writer written in this repository, JPEG and WebP with the `image` crate, built with those two codecs only).
Each format is an entry of a registry, `crates/services/src/files/codecs/<id>.rs`, whose id is the name `format` takes, so a new
format is a new file;
a picture of another type (GIF) and an animation (WebP or PNG) are sent as they are, with the header
`X-Headla-Transform: unsupported`. A copy carries the colour profile of its original (when it is an RGB profile of at most
2 MiB), so a photo in a wide colour space keeps its colours. A JPEG answer has no see-through pixels: they are drawn on white. JPEG and WebP pictures of more than
52 million pixels (so the photos of 48 and 50 megapixels of common phones are resized) and PNG pictures of more than 16 million are refused from their header, before
their pixels are read (for a WebP also from the header of the frame inside it: a file whose frame has another size than the file says is refused, and so is a file whose lossless frame asks for more than 32 MB of code tables, which a small file can do whatever its size in pixels), and so is a resize of a picture file larger than 64 MiB (`400`), whatever the
upload limit; the picture itself can still be read without a size or a format, and the admin does that when a resize is refused. A damaged
picture answers `415`, and a copy too wide or too high for its format (16,384 pixels for WebP) `400`.

### Parts of a file

`/assets/{id}` answers `Accept-Ranges: bytes`, so a video player or a PDF viewer can ask for a part of a file with one
`Range` header: `bytes=1000-1999` (a part in the middle), `bytes=-500` (the last 500 bytes) or `bytes=1000-` (from byte
1000 to the end). The answer is `206` with `Content-Range: bytes 1000-1999/<size>`. Two ranges in one request, or a range
that starts past the end of the file, get `416` with `Content-Range: bytes */<size>` and the problem `UNSERVABLE_RANGE`; a header that is not a range is
ignored and the whole file is sent. `If-Range` with the file's `ETag` keeps the part; any other value sends the whole file.
A resized copy can be asked for in parts the same way.

The bytes are read from the store a chunk of 256 KiB at a time while they are sent, so the memory one answer takes does not
grow with the file. Only a picture that is resized is read whole (it is no larger than 64 MiB); a resized copy larger than a chunk is read from the store like any file. The type of a
file is told from its first 1 MiB; a JPEG whose metadata is longer is read on, 1 MiB at a time, until its size is found,
but never past its first 4 MiB, whatever the upload limit. A JPEG whose size is not found by then, or one that is broken,
is sent as a download of no known type. Stray bytes between two segments of a JPEG are skipped, as image decoders do.

Video and audio (MP4, M4V, MOV, WebM, Ogg, MP3, WAV) are told from their first bytes too and sent with their media type and
`Content-Disposition: inline`, so a browser plays them from `/assets/{id}` and seeks with `Range` requests. Pictures that
cannot run script are also sent inline; every other type is a download.

## Limits

The settings are here; [limits.md](limits.md) has their numbers, those of pictures and copies too.

| Variable | Meaning | Default |
|---|---|---|
| `HEADLA_FILES_DRIVER` | Where the bytes are kept: `local` or `s3` (see above). | `local` |
| `HEADLA_FILES_DIR` | Where the local driver keeps the bytes ([its rights](#the-folder-of-the-local-driver)). | `headla-files` next to where the server runs |
| `HEADLA_FILES_MAX_BYTES` | The largest file, in bytes. | 26 214 400 (25 MiB) |
| `HEADLA_FILES_TYPES` | The media types that may be uploaded, separated by commas; `image/*` allows every picture. | PNG, JPEG, GIF, WebP, MP4, M4V, MOV, WebM, Ogg, MP3, WAV, PDF, plain text, CSV |

Who may upload is checked before the first byte of the form is read: a caller without the `insert` grant on
`files`, or with an API token that was made by no person, gets the `403` at once, whatever the form holds. The answer to a wrong form
(`415`, `400`) is only for a caller who may upload.

**The uploads that are being read hold a fixed amount of memory together**, whatever their number: four times
`HEADLA_FILES_MAX_BYTES` and at least 128 MiB, so 128 MiB with the default. An upload takes 512 KiB of this budget before its first byte is
read and more as its bytes come in, and gives all of it back when the file is stored, refused or given up (also when the client goes
away). An upload that finds no room waits up to five seconds, each time it needs more, then gets `503 TEMPORARILY_UNAVAILABLE` with
`Retry-After`. The uploads of one person, signed in or with the API tokens that person made, hold a half of the budget at most:
64 MiB with the default, so two of the largest files at once. Further ones of the same person wait, and get the `503`, while the others still
upload. A form in which no field is found within 512 KiB is refused with `400` and not read to its end. Plan the memory of the
server with this budget before you raise `HEADLA_FILES_MAX_BYTES`. The budget is of each server, not of all servers of a project
together (`crates/services/src/files/intake.rs`).

The size is checked as the bytes come in: an upload stops being read as soon as it is over the limit. A value that cannot
be read stops the start with a message that names the variable.

## Security

* The type is read from the first bytes (PNG, JPEG, GIF, WebP, PDF, ZIP, text). A script named like a picture (`logo.svg`
  with `<script>`) is kept as `text/plain`, under the name `logo.svg.txt`; HTML and SVG are never stored as pages or pictures.
* **Headla does not check uploaded files for malware.** What it does instead: the type is read from the bytes, the name ends with an ending of
  that type, a document is sent as a download and never shown in the page, and the content security policy of `/assets` keeps a
  browser from running anything in a file. A harmful document can still be uploaded and downloaded by those who have the rights, so check
  files from people you do not trust with a scanner of your own before you open them.
* The bytes are sent with `X-Content-Type-Options: nosniff`, `Content-Security-Policy: default-src 'none'; style-src
  'unsafe-inline'; sandbox` and `Cache-Control: private, no-cache`. Only PNG, JPEG, GIF and WebP are shown in the page
  (`Content-Disposition: inline`); everything else is an attachment. The type that is sent is read from the bytes at
  every request, not from the item.
* The key is a random UUID, so a file cannot be found by guessing, and a driver accepts only keys of letters, digits,
  `-`, `_` and `.` that do not start with a dot, so a key is never a path.
* Who may read a file is decided at every request by the grants and row policies of `files`; a file that a policy hides is
  answered as a file that is not there (404).
* `GET /files/{id}` and `GET /assets/{id}` answer for a hidden file and for an ID that does not exist with the same bytes, except for the
  path of the request that the answer repeats.
* The files are behind the sign-in, so an `<img src>` cannot fetch them: the admin fetches the bytes with the bearer token and
  shows them from a temporary `blob:` address. The Content-Security-Policy of the admin therefore allows `blob:` in `img-src` (a page
  can only make such an address from bytes it holds; it names no other origin).

## The admin

* **Media library** (`/admin/files`, the entry *Files* of the sidebar): a grid and a list, a search by name or title, a drop zone
  that uploads one file after the other (each with its state, said aloud), and a details panel with the picture, the facts, the
  title, name and description to change, Download and Delete. The open file is in the address (`/admin/files/{id}`), so it can be linked to and
  opened again; closing the details goes back to `/admin/files`.
* **Controls** `image` and `file` for a field that points to the collection of files (a many-to-one to `files`): a picker that
  opens the library in a dialog, with the drop zone to upload on the spot. `image` takes only pictures.
* **Format** `thumbnail`: the picture in a table cell.

To add a file field to a collection: make a many-to-one relation to `files` (*Data model* → the collection → a new relation), then
set the field's control to *Image* or *File* and its format to *Thumbnail*.

## Not done yet

The sign-in picture of Settings cannot be chosen from the library: the setting takes the address of a picture.
