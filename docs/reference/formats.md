# Formats

Generated from the format registry (`crates/core/src/presentation/formats`): do not edit by hand.
A format is how the value of a field is shown in tables and relation pickers; see [controls-and-formats.md](../controls-and-formats.md).
Run `cargo test -p headla-arch --test registries -- --ignored bless` after adding or changing a format.

## plain

**Plain**. The value as it is; numbers in the number font, JSON in the code font.

* Icon: `baseline`
* Data types: `string`, `text`, `integer`, `float`, `boolean`, `dateTime`, `json`, `uuid`, `integer`
* Default for: `string`, `text`, `integer`, `float`, `json`, `uuid`

| Option | Label | Input | Default |
|---|---|---|---|
| `max_length` | Cut text after | whole number | `null` |

## badge

**Badge**. A badge with the words, an icon and a colour for each value.

* Icon: `badge`
* Data types: `string`, `json`
* Default for: `string` with choices

| Option | Label | Input | Default |
|---|---|---|---|
| `colors` | Colour of each value | a colour of the palette for each choice | `{}` |

## yes-no

**Yes or no**. "Yes" and "No", or the words you choose.

* Icon: `check`
* Data types: `boolean`
* Default for: `boolean`

| Option | Label | Input | Default |
|---|---|---|---|
| `display` | Shown as | one of `words`, `icon`, `switch` | `"words"` |
| `yes` | Words for yes in tables | text | `"Yes"` |
| `no` | Words for no in tables | text | `"No"` |

## relative-date

**Relative date**. How long ago or how far ahead, in words; the full time is in the tooltip.

* Icon: `timer`
* Data types: `dateTime`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `date_after_days` | Show the date after this many days | whole number | `null` |

## formatted-date

**Formatted date**. The date, the time or both, in the reader's language and time zone.

* Icon: `calendar-days`
* Data types: `dateTime`
* Default for: `dateTime`

| Option | Label | Input | Default |
|---|---|---|---|
| `style` | Shows | one of `date`, `time`, `datetime` | `"datetime"` |

## number-with-unit

**Number with unit**. A number with a unit, before or after it, with a number of decimal places.

* Icon: `ruler`
* Data types: `integer`, `float`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `unit` | Unit | text | `""` |
| `position` | Unit stands | one of `after`, `before` | `"after"` |
| `decimals` | Decimal places | whole number | `null` |

## currency

**Currency**. An amount of money with its currency sign, written the way the reader's language writes it.

* Icon: `banknote`
* Data types: `integer`, `float`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `currency` | Currency code | text | `"EUR"` |
| `decimals` | Decimal places | whole number | `2` |

## link

**Link**. A link, when the value is an address that cannot run script.

* Icon: `external-link`
* Data types: `string`, `text`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `prefix` | Written before the value | one of ``, `https://`, `http://`, `mailto:`, `tel:` | `""` |
| `new_tab` | Opens in a new tab | switch | `false` |

## color-swatch

**Colour swatch**. A colour as a small swatch of it; the colour code is in the tooltip and read out by a screen reader.

* Icon: `palette`
* Data types: `string`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `show_code` | Show the colour code | switch | `false` |

## related-item-title

**Related item title**. The title of the related item, and its id in the tooltip if you like.

* Icon: `link-2`
* Data types: `integer`, `integer`, `alias`
* Default for: `integer`, `integer`, `alias`

| Option | Label | Input | Default |
|---|---|---|---|
| `show_id` | Show the id in the tooltip | switch | `false` |

## related-items

**Related items**. The titles of the related items, the first few and how many more.

* Icon: `list`
* Data types: `alias`, `alias`
* Default for: `alias`, `alias`

| Option | Label | Input | Default |
|---|---|---|---|
| `shown` | Titles shown | whole number | `3` |

## thumbnail

**Thumbnail**. The picture of the file, small, with its name as the text for a screen reader. For a field that points to the collection of files.

* Icon: `image`
* Data types: `integer`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `width` | Width in pixels | whole number | `80` |

## user-name

**Person's name**. The name of the person the field holds, found among the people who can sign in. Only the values of a draft show the ID, for a person whom no email tells apart.

* Icon: `user`
* Data types: `uuid`
* Default: never; it is chosen.

| Option | Label | Input | Default |
|---|---|---|---|
| `show_email` | Show the email too | switch | `false` |

