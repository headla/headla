# Controls

Generated from the control registry (`crates/core/src/presentation/controls`): do not edit by hand.
A control is how the value of a field is edited in the item form; see [controls-and-formats.md](../controls-and-formats.md).
Run `cargo test -p headla-arch --test registries -- --ignored bless` after adding or changing a control.

## text

**Text**. One line of text.

* Icon: `type`
* Data types: `string`, `uuid`
* Default for: `string`, `uuid`

| Option | Label | Input | Default |
|---|---|---|---|
| `placeholder` | Placeholder | text | `""` |
| `max_length` | Most characters | whole number | `null` |

## slug

**Page address**. The end of a page address (a slug): lower-case letters and digits joined by hyphens.

* Icon: `link`
* Data types: `string`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `placeholder` | Placeholder | text | `""` |
| `max_length` | Most characters | whole number | `null` |
| `follows` | Follows the field | text | `""` |

## long-text

**Long text**. Several lines of text.

* Icon: `text-align-start`
* Data types: `text`, `string`
* Default for: `text`

| Option | Label | Input | Default |
|---|---|---|---|
| `placeholder` | Placeholder | text | `""` |
| `rows` | Lines | whole number | `6` |
| `max_length` | Most characters | whole number | `null` |

## markdown

**Formatted text**. Text formatted with simple signs (Markdown), with Write and Preview tabs.

* Icon: `file-text`
* Data types: `text`, `string`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `placeholder` | Placeholder | text | `""` |
| `rows` | Lines | whole number | `8` |
| `max_length` | Most characters | whole number | `null` |
| `preview` | Live preview | switch | `true` |

## rich-text

**Rich text**. Formatted text; the HTML is sanitised before it is stored.

* Icon: `text-cursor-input`
* Data types: `text`, `string`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `placeholder` | Placeholder | text | `""` |

## dropdown

**Dropdown**. One value out of the choices of the field, with a colour for some of them.

* Icon: `chevron-down`
* Data types: `string`
* Default for: `string` with choices
* It picks from the choices of the field, so the field needs some.

| Option | Label | Input | Default |
|---|---|---|---|
| `colors` | Colour of each choice | a colour of the palette for each choice | `{}` |

## dropdown-multiple

**Dropdown (several)**. Several of the choices of the field, in a dropdown, stored as a list.

* Icon: `list-checks`
* Data types: `json`
* Default: never; it is chosen.
* It picks from the choices of the field, so the field needs some.
* The stored value is a list of words.

| Option | Label | Input | Default |
|---|---|---|---|
| `colors` | Colour of each choice | a colour of the palette for each choice | `{}` |
| `min` | Fewest choices | whole number | `null` |
| `max` | Most choices | whole number | `null` |

## radio

**Radio buttons**. One of the choices of the field, all shown at once.

* Icon: `circle-dot`
* Data types: `string`
* Default: never; it is chosen.
* It picks from the choices of the field, so the field needs some.

| Option | Label | Input | Default |
|---|---|---|---|
| `layout` | Layout | one of `vertical`, `horizontal` | `"horizontal"` |

## checkboxes

**Checkboxes**. Several of the choices of the field, all shown at once, stored as a list.

* Icon: `square-check`
* Data types: `json`
* Default: never; it is chosen.
* It picks from the choices of the field, so the field needs some.
* The stored value is a list of words.

| Option | Label | Input | Default |
|---|---|---|---|
| `layout` | Layout | one of `vertical`, `horizontal` | `"horizontal"` |
| `min` | Fewest choices | whole number | `null` |
| `max` | Most choices | whole number | `null` |

## toggle

**Toggle**. Yes or no, with the words you choose next to it.

* Icon: `toggle-left`
* Data types: `boolean`
* Default for: `boolean`

| Option | Label | Input | Default |
|---|---|---|---|
| `label_on` | Words for yes in the form | text | `"Yes"` |
| `label_off` | Words for no in the form | text | `"No"` |

## slider

**Slider**. A number on a scale between a lowest and a highest value.

* Icon: `sliders-horizontal`
* Data types: `integer`, `float`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `min` | Lowest | number | `0.0` |
| `max` | Highest | number | `100.0` |
| `step` | Count in steps of | number | `1.0` |

## number

**Number**. A number typed in, with steppers.

* Icon: `hash`
* Data types: `integer`, `float`
* Default for: `integer`, `float`

| Option | Label | Input | Default |
|---|---|---|---|
| `min` | Lowest | number | `null` |
| `max` | Highest | number | `null` |
| `step` | Count in steps of | number | `null` |
| `placeholder` | Placeholder | text | `""` |

## color

**Colour**. A colour, stored as #rrggbb.

* Icon: `palette`
* Data types: `string`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `presets` | Colours to choose from | words, separated by commas | `[]` |

## date

**Date**. A day, stored as midnight UTC of that day.

* Icon: `calendar`
* Data types: `dateTime`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `min` | Earliest day | text | `null` |
| `set_when_field` | Fill in with the time when the field | text | `null` |
| `set_when_value` | becomes | text | `null` |
| `max` | Latest day | text | `null` |

## time

**Time**. A time of day, stored on 1970-01-01 UTC.

* Icon: `clock`
* Data types: `dateTime`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `min` | Earliest time | text | `null` |
| `max` | Latest time | text | `null` |
| `step` | Minutes between the times offered | whole number | `null` |

## datetime

**Date and time**. A day and a time, stored as an instant read as UTC.

* Icon: `calendar-clock`
* Data types: `dateTime`
* Default for: `dateTime`

| Option | Label | Input | Default |
|---|---|---|---|
| `min` | Earliest | text | `null` |
| `set_when_field` | Fill in with the time when the field | text | `null` |
| `set_when_value` | becomes | text | `null` |
| `max` | Latest | text | `null` |
| `step` | Minutes between the times offered | whole number | `null` |

## tags

**Tags**. A list of words, stored as a list; the words may be suggested.

* Icon: `tags`
* Data types: `json`
* Default: never; it is chosen.
* The stored value is a list of words.

| Option | Label | Input | Default |
|---|---|---|---|
| `suggestions` | Suggested tags | words, separated by commas | `[]` |
| `lowercase` | Lower case | switch | `false` |
| `max_tags` | Most tags | whole number | `null` |

## relation

**Relation picker**. An item of another collection, picked from a list.

* Icon: `link`
* Data types: `integer`
* Default for: `integer`

| Option | Label | Input | Default |
|---|---|---|---|
| `limit` | Items listed at most | whole number | `200` |
| `default_to_me` | Start with the signed-in person's own item | switch | `false` |

## list-picker

**List picker**. A list of items of another collection, each picked from the items that exist.

* Icon: `list-checks`
* Data types: `alias`
* Default for: `alias`

| Option | Label | Input | Default |
|---|---|---|---|
| `limit` | Items listed at most | whole number | `200` |

## tag-picker

**Tag picker**. Items of another collection linked as tags, added by typing and taken away one by one.

* Icon: `tags`
* Data types: `alias`
* Default for: `alias`

| Option | Label | Input | Default |
|---|---|---|---|
| `limit` | Items listed at most | whole number | `200` |

## linked-item

**Linked item**. The one item that is linked: choose it, make a new one, open it or unlink it.

* Icon: `link-2`
* Data types: `integer`, `alias`
* Default for: `integer`, `alias`

| Option | Label | Input | Default |
|---|---|---|---|
| `limit` | Items listed at most | whole number | `200` |

## image

**Image**. A picture from the media library: choose one or upload a new one, see it and remove it again. Only pictures. For a field that points to the collection of files.

* Icon: `image`
* Data types: `integer`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `limit` | Files listed at most | whole number | `24` |

## file

**File**. A file from the media library: choose one or upload a new one, see its name and remove it again. For a field that points to the collection of files.

* Icon: `file`
* Data types: `integer`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `limit` | Files listed at most | whole number | `24` |

## user

**User**. A person who can sign in, found by name or email; the form shows the name and stores the id.

* Icon: `user`
* Data types: `uuid`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `offer` | People offered | one of `active`, `everyone` | `"active"` |

## code

**Code or JSON**. Text in a monospace editor; JSON is checked as it is written.

* Icon: `code`
* Data types: `json`, `text`, `string`
* Default for: `json`

| Option | Label | Input | Default |
|---|---|---|---|
| `language` | Language | one of `plain`, `json`, `html`, `css`, `javascript`, `sql`, `yaml`, `markdown` | `"plain"` |
| `line_numbers` | Line numbers | switch | `true` |
| `rows` | Lines | whole number | `10` |

