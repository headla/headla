# Controls and formats

A field has a **data type** (what is stored), a **control** (how the value is edited in the item form) and
a **format** (how the value is shown in collection tables and in relation pickers). The data type decides
which controls and formats fit, and which ones a new field gets, so a field works without any setup. The
product says "controls" and "formats" everywhere; "formatter" is only the developer word for the admin code
that applies a format (`admin/src/presentation/formats`).

The control and the format are two columns of `headla_fields` next to their options:
`control`, `control_options`, `format` and `format_options` (the options are `jsonb`). They are set in
the data model editor (two pickers, an editor for the options of the one you chose, and a live preview of how
the field is edited and how it looks in a table) or through the API.

## In the API

`GET /fields` and `GET /fields/{collection}/{field}` send the four values in `meta`:

```json
"meta": {
  "control": "dropdown",
  "control_options": {"colors": {"published": "green", "draft": "grey", "archived": "orange"}},
  "format": "badge",
  "format_options": {"colors": {"published": "green", "draft": "grey", "archived": "orange"}}
}
```

`control` and `format` are always set: what the field chose, else what its data type gives (the table below).
The options are always **complete**, every default filled in, so a client never has to know the defaults.
`POST /fields/{collection}` takes the same four keys in `meta`; `PATCH /fields/{collection}/{field}` takes them
in `meta` (or at the top of the body). A `null` control or format goes back to the one the data type gives. A new
control or format starts with empty options (the options of the old one do not apply to it) unless the same
request brings options. The same holds when only the choices change and the field gets another control or format from its
data type: the first choices make a `string` field a `dropdown` shown as a `badge`, and without choices it is a `text` again.
When the choices change and the control or the format stays, its options stay too, except the `colors` of choices that no longer exist:
they are dropped. A renamed choice is a new one, so send its colour with the change. Options that the request brings are checked as they are.

**The options are typed and checked when a field is saved.** A control that does not fit the data type, a
format that does not fit, a control that picks from choices on a field without choices, an unknown option, an
option of the wrong type and a value out of range are all refused with `400 VALIDATION_FAILED`, and `errors`
names the part (`control`, `control_options`, `format` or `format_options`) and says what is wrong and what
fits. Nothing is stored unchecked.

**A value written to the field is checked against its control** too: a list control stores a list of words, a
slider stays on its scale, a colour is `#rrggbb`, a date stays between the earliest and the latest, text stays
within its longest length, code that is JSON has to parse.

## Defaults by data type

| Data type | Control | Format |
|---|---|---|
| `string` | `text` (with choices: `dropdown`) | `plain` (with choices: `badge`) |
| `text` | `long-text` | `plain` |
| `integer`, `float` | `number` | `plain` |
| `boolean` | `toggle` | `yes-no` |
| `dateTime` | `datetime` | `formatted-date` |
| `json` | `code` | `plain` |
| `uuid` | `text` | `plain` |
| `m2o` (relation) | `relation` | `related-item-title` |
| one-to-many (relation) | `list-picker` | `related-items` |
| many-to-many (relation) | `tag-picker` | `related-items` |
| one-to-one (relation) | `linked-item` | `related-item-title` |

A many-to-one relation to the collection of files can use the controls `image` and `file` and the format `thumbnail`; they are never the
default, so choose them ([files.md](files.md#the-admin)).

## Controls

Every control is a shared component of the admin (see [the form components](accessibility.md#the-form-components), or one of
its own for Markdown, rich text and code); none is the browser's own element. The form keeps every value as text and a list as JSON text.

| Control | Data types | Stores | Options (default) |
|---|---|---|---|
| `text` | `string`, `uuid` | text | `placeholder` (""), `max_length` (none, 1 to 100000) |
| `slug` | `string` | a slug | `placeholder`, `max_length`, `follows` ("": the key of a field the slug is made from until it is edited by hand) |
| `long-text` | `text`, `string` | text | `placeholder`, `rows` (6; 2 to 40), `max_length` (none, 1 to 1000000) |
| `markdown` | `text`, `string` | Markdown text | `placeholder`, `rows` (8), `max_length`, `preview` (true: Write and Preview tabs, one shown at a time; side by side from the field's menu on a wide window) |
| `rich-text` | `text`, `string` | sanitised HTML | `placeholder` |
| `dropdown` | `string` with choices | one choice | `colors` (a colour of the palette for some of the choices: `{"live": "green"}`) |
| `dropdown-multiple` | `json` with choices | a list of choices | `colors`, `min` (none), `max` (none, 1 to 1000) |
| `radio` | `string` with choices | one choice | `layout` (`vertical` or `horizontal`) |
| `checkboxes` | `json` with choices | a list of choices | `layout`, `min`, `max` |
| `toggle` | `boolean` | true or false | `label_on` ("Yes"), `label_off` ("No"), each up to 40 characters |
| `slider` | `integer`, `float` | a number | `min` (0), `max` (100), `step` (1); `min` is less than `max`, `step` is above 0 and at most the span; whole numbers for an integer field |
| `number` | `integer`, `float` | a number | `min`, `max`, `step` (none), `placeholder` |
| `color` | `string` | `#rrggbb` | `presets` (up to 24 colours written `#rrggbb`) |
| `date` | `dateTime` | midnight UTC of the day | `min`, `max` (`YYYY-MM-DD`), `set_when_field`, `set_when_value` (none) |
| `time` | `dateTime` | the time of day on 1970-01-01 UTC | `min`, `max` (`HH:MM`), `step` |
| `datetime` | `dateTime` | an instant, read as UTC | `min`, `max` (`YYYY-MM-DDTHH:MM`), `step`, `set_when_field`, `set_when_value` (none) |
| `tags` | `json` | a list of words | `suggestions` (up to 200), `lowercase` (false), `max_tags` (none, 1 to 1000) |
| `relation` | `m2o` | the id of an item | `limit` (200; 1 to 200): how many items the picker lists; `default_to_me` (false) |
| `list-picker` | one-to-many | links to items | `limit` (200) |
| `tag-picker` | many-to-many | links to items | `limit` (200) |
| `linked-item` | one-to-one | the link to one item | `limit` (200) |
| `user` | `uuid` | the id of a person | `offer` (`active` or `everyone`; `active`) |
| `image`, `file` | `m2o` to `files` | the id of a file | `limit` (24; 1 to 100): how many of the newest files the dialog lists; `image` takes pictures only |
| `code` | `json`, `text`, `string` | JSON, or text | `language` (`plain`, `json`, `html`, `css`, `javascript`, `sql`, `yaml`, `markdown`), `line_numbers` (true), `rows` (10; 2 to 60) |

A colour of the palette is one of `grey`, `green`, `blue`, `orange`, `red`, `violet`: names, not hex codes,
because each is a colour pair of the admin whose text is checked for contrast in both themes (WCAG 2.2 SC 1.4.3).
A colour is **never the only sign**: the dropdown shows it as a dot before the words of the choice, and a badge
has its words and its own icon (SC 1.4.1 Use of Color). A key of `colors` has to be one of the field's choices.

Notes on single controls:

* **Dropdown, radio buttons, checkboxes.** They pick from the `choices` of the field (a comma-separated list in
  the editor, `meta.options.choices` in the API). A control that picks from choices on a field without choices
  is refused. A value that is not a choice is refused when written.
* **Markdown.** The text is stored as it is. The preview parses it as CommonMark (pulldown-cmark) and draws
  elements; there is no HTML string anywhere, so `<script>` or `onerror=` in the text is shown as text and never
  runs, a link goes only to `https:`, `http:`, `mailto:` or `tel:`, and an image is drawn as its description.
  The text and the preview show one at a time behind the Write and Preview tabs: an empty field opens
  on Write, a field with text on Preview; Ctrl+Alt+P (⌘⌥P on a Mac) switches from anywhere in the field, says
  which tab is shown in a polite status and moves the focus to it. On a window at least 801 px wide a small menu at
  the end of the tabs puts the two side by side; it is off by default.
* **Rich text.** The editor is an editable area with a toolbar (bold, italic, heading, lists, quote, link, clear
  formatting). The value is HTML, and **both ends sanitise it** with the same allow list
  (`crates/core/src/items/html.rs`): the server when the value is written, the admin before the editor shows it.
  Twenty elements stay (`p br strong b em i u s del a ul ol li h2 h3 h4 blockquote code pre hr`), a link keeps only
  its address when that is `https:`, `http:`, `mailto:` or `tel:` (and always gets `rel="noopener noreferrer"`), text
  is escaped, and scripts, styles, event handlers, images, frames and forms are removed. The output is rebuilt
  from the allow list, not copied. See "Rich text and V1.3.1" below.
* **Dates and times.** All three controls use the shared date and time components; the stored value is
  an ISO 8601 instant in UTC and the field says so. A `date` stores midnight, a `time` the time of day on
  1970-01-01.
* **Code.** Monospace, with line numbers; for JSON it says at once whether the text parses (a polite status, so
  a screen reader hears it) and has a button that writes it out indented.

## Formats

A format only changes what is shown: the stored value, the API and the item form do not change.

| Format | Data types | Shows | Options (default) |
|---|---|---|---|
| `plain` | every type | the value; numbers in the number font, JSON in the code font; a text cut short with "…" when it is longer than `max_length`, the whole text in the tooltip | `max_length` (none: never cut; 4 to 2000) |
| `badge` | `string`, `json` | a badge with the words, an icon and a colour per value (a list shows one badge each) | `colors` (a colour of the palette for each value; the others are grey) |
| `yes-no` | `boolean` | "Yes" and "No" as a badge, a tick or a cross, or a switch; the icon and the switch carry the words for a screen reader and as the tooltip | `yes` ("Yes"), `no` ("No"), each up to 40 characters; `display` (`words`, `icon` or `switch`) |
| `relative-date` | `dateTime` | "2 days ago", "in 3 hours"; the full time in the tooltip; the date itself when it is further away than `date_after_days` | `date_after_days` (none: always in words; 1 to 3650) |
| `formatted-date` | `dateTime` | the date, the time or both in the reader's language and time zone | `style` (`date`, `time` or `datetime`) |
| `number-with-unit` | `integer`, `float` | "12.5 kg", "€40" | `unit` (up to 16 characters), `position` (`after` or `before`), `decimals` (none, 0 to 10) |
| `currency` | `integer`, `float` | an amount with the sign of its currency in the reader's language ("€1,840.00") | `currency` (a code of ISO 4217, three capital letters; "EUR"), `decimals` (2; 0 to 4) |
| `link` | `string`, `text` | a link, when the value is an address that cannot run script | `prefix` (`""`, `https://`, `http://`, `mailto:` or `tel:`), `new_tab` (false) |
| `color-swatch` | `string` | a colour written `#rrggbb` as a small swatch; the code in the tooltip and for a screen reader | `show_code` (false: write the code beside the swatch) |
| `related-item-title` | `m2o` | the title of the related item | `show_id` (false) |
| `related-items` | one-to-many, many-to-many | the titles of the first related items and how many more there are | `shown` (3) |
| `thumbnail` | `m2o` to `files` | the picture of the file, small | `width` (80) |
| `user-name` | `uuid` | the name of the person | `show_email` (false) |

`link` never makes a link to `javascript:`, `data:` or anything else that is not one of the four schemes: the
value is then shown as text. The grouping of digits
in a number follows the reader's locale.

A field edited with the Colour control shows its colour as a swatch in a table whatever its format is (`plain` or `badge` too), so a
table never shows `#0e9f8e` as words; only a value written `#rrggbb` becomes a swatch, nothing else reaches the style of
the page. The field editor shows each format's options with a live preview, and the preview of a many-to-one shows the sample item
by the field its collection is labelled by.

## Rich text and V1.3.1

OWASP ASVS 5.0.0 V1.3.1 asks that HTML from a WYSIWYG editor is sanitised "using a well-known and secure HTML
sanitization library or framework feature". The well-known library for Rust pulls in crates under the
MPL-2.0, which `deny.toml` does not allow (only permissive licences), so the sanitiser is **written for
Headla and kept strict**: it rebuilds the output from a list of twenty elements instead of copying the input. The requirement is therefore
partly met. The sanitiser is tried against the known ways round a filter (nested tags, NUL bytes, entities in a scheme, comments, `svg` and
`math` mutation vectors, unquoted and quoted attributes) and against generated texts, also in a real browser,
which has to read the same text and the same nesting as the sanitiser wrote. It also gets every element in every other one, and has to
make the same of the typed text as of the sanitised one (without the link, see below). The browser check makes its texts from a start number. The number
gives the same texts only while the lists of tricks and pieces stay as they are, and a new line in one of them changes most texts. So
repeat a failure from the text that it prints, not from the number.

What makes it hold, after the OWASP XSS Prevention Cheat Sheet ("HTML Sanitization"):

* the output is rebuilt, never copied: only the twenty listed names are written, from the list, and only a
  link carries attributes (`href`, `target="_blank"`, `rel`);
* an address is checked after the browser's own clean-up (white space and control characters removed, any
  case) and must begin with `https://`, `http://`, `mailto:` or `tel:`, so an entity in the scheme is no link;
  when an element has two `href`s, the first is read, as a browser reads it;
* attribute values are read with both quotes and none, with `/` between attributes and with no space after a
  quote, so no attribute can hide inside another;
* the elements whose content a browser does not read as text (`script`, `style`, `textarea`, `svg`, `math`
  and others) are dropped with their content, up to an end tag in any case; none of them is ever written, so
  a second parse cannot change what the output means;
* an element that HTML does not allow where it stands ends what is open first, as a browser does it: a heading or a
  list ends the paragraph before it, a link ends the link it stands in, an entry of a list ends the entry before it.
  So a browser reads the text and the nesting that were written, and moves nothing. Formatting that ends this way (`b`, `strong`, `em`, `i`,
  `u`, `s`, `code`) goes on before the next word, up to its own end tag, as in a browser. A link does not go on, although a browser
  would go on with it: its address would be written again for every block, and a short text could become a huge one. For the same reason
  the same formatting goes on only once, however often it was open;
* every loop moves forward and nesting stops at 64, so the time is linear in the length of the text.

## Where the code is

* `crates/core/src/presentation/`: the controls and the formats are **registries** (`crates/core/src/registry.rs`).
  `controls/<id>.rs` and `formats/<id>.rs` hold one entry each: its typed options and their checks, its
  defaults for a data type, the check of a written value (a control may clean the value: tags, rich text), the
  description of its options (`OptionSpec`, which the data model editor and the docs read) and its tests. A
  field stores only the id; the registry looks it up (`check.rs`). The descriptions (`ControlSpec`,
  `FormatSpec`: label, icon, types, defaults, options) and the rules the server enforces (`ControlRules`,
  `FormatRules`: checking and normalising options, checking a written value) are two traits of the same entry,
  listed apart, so the web admin, which only reads the descriptions, does not carry the code of the checks. Shared parts are `options.rs`, `values.rs`,
  `dates.rs`, `palette.rs` and the traits in `spec.rs`. The sanitiser is `crates/core/src/items/html.rs`, passed to
  the controls as a parameter (`CleanEnv`).
* `crates/db` stores the four columns; `crates/services/src/model` applies a patch and checks it;
  `crates/api/src/model/dto.rs` sends and reads them.
* `admin/src/presentation/`: the admin half of the two registries. `controls/<id>` is the editor of one control and
  `formats/<id>` the cell of one format (each with `pub static ENTRY`, listed by `build.rs`); `options/` is the options
  editor, built from the `OptionSpec`s of the core; `shared/` holds what entries share (the form around an editor, the
  readers of options, the pure parts of formats). `admin/src/features/model/pages/model/presentation/` has the pickers and the preview.

## Adding a control or a format

Add two files, one on each side, with the same id (the file name is the id with `_` for `-`):

* `crates/core/src/presentation/controls/<id>.rs` (or `formats/<id>.rs`): `pub static ENTRY` of a type that
  implements `ControlSpec` and `ControlRules` (or `FormatSpec` and `FormatRules`): the description, the options
  (described once, as `OptionSpec`s) and their checks, the defaults for a data type, and the tests. The module writes
  its entry with one `control_entry!` (or `format_entry!`) call and imports `entry::prelude::*`; options several controls
  list the same way (a placeholder, the longest text, the layout of choices, the items a picker lists) and the common
  checks of a value come from `presentation/blocks.rs`, so the module holds only what makes it different.
* `admin/src/presentation/controls/<id>.rs` (or a folder `<id>/mod.rs` when it has parts of its own) or
  `formats/<id>.rs`: `pub static ENTRY` of a type that implements `ControlView` (the editor, whether it needs the
  whole width, the sample of the preview) or `FormatView` (the cell, and the tooltip).

The lists of entries are generated from the folders when the crates are built (`crates/registry-build`), so no list,
enum, match, route or docs page is edited, and the options editor of the data model page is built from the
`OptionSpec`s, so it needs nothing either. `registry_tests.rs` of each side checks that the entry is complete: the
options are described once and match what the checks accept, every data type still has exactly one default control
and format, an icon is a Lucide icon, and the admin has a view for every id of the core. The reference pages
[reference/controls.md](reference/controls.md) and [reference/formats.md](reference/formats.md) are written from the
registries (`cargo test -p headla-arch --test registries -- --ignored bless`), and the components gallery
(`/admin/components`) shows every entry through its `gallery()`.

## The slug control and the typed boxes

* **`slug`** keeps what is typed or pasted a slug: lower case, accents written without them (`Ü` is `u`, `ß` is `ss`), every run of spaces and
  symbols one hyphen, no hyphen at either end (the one that ends the text stays while it is typed and goes when the box is left).
  `headla_core::presentation::slug` is the one converter, in the admin and in the check of the server: a value that is not a slug (`Not A Slug`) is
  refused with `400` at its field. With the option `follows` (the demo's articles follow `title`) the slug is made from that field as it is typed,
  until a person edits the slug by hand. Letters of scripts with no Latin form here are symbols to it. It is never the default of a type.
* The **date** and **time** boxes take only the characters of their kind while a person types (a date: digits, `.`, `-`, `/`, a space; a time:
  digits, `:`, `.`, a space and the letters of am and pm); pasted text is cleaned the same way, and a text with the right characters that is not
  a date or a time still gets its message.
* The **number** box is as wide as its range asks (the longest limit, else ten characters, with room for the steppers), not the width of the form.
