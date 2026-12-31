# Accessibility

The web admin follows [WCAG 2.2](https://www.w3.org/TR/WCAG22/) (W3C Recommendation of 12 December
2024) at **level AA**, and the keyboard patterns of the
[WAI-ARIA Authoring Practices Guide](https://www.w3.org/WAI/ARIA/apg/patterns/) for menu buttons and
dialogs. This page says what that means in the admin, how it is checked, and what is not done yet.

## What the admin does

| Criterion | What the admin does |
|---|---|
| 1.4.1 Use of Color | A badge has its words and an icon besides its colour: one label map for every status-like value (`admin/src/components/data/status.rs`). |
| 1.4.3 Contrast (Minimum) | Every text colour on every surface it is used on has at least 4.5:1, light and dark. |
| 1.4.10 Reflow | A list scrolls inside its card, never the page; at 375 px wide nothing needs two-dimensional page scrolling. |
| 1.4.11 Non-text Contrast | Borders of inputs, buttons and checkboxes, and the focus ring, have at least 3:1. |
| 1.4.12 Text Spacing | Text has no inline spacing styles that a person's own spacing could not override. |
| 1.4.13 Content on Hover or Focus | A cell's tooltip only appears when the text is cut off or says more than the cell shows. It can be dismissed with Escape, the pointer can move onto it, and it stays until the pointer leaves or Escape is pressed. |
| 1.4.13 Content on Hover or Focus (icon-only buttons) | Every icon-only button (class `icon-btn`) shows its `aria-label` in one tooltip on hover and on keyboard focus (`admin/src/components/overlays/icon_tips.rs`). Escape, a click or scrolling removes it and the pointer can move onto it. A phone shows none for a tap. No such button has a native `title`. |
| 2.1.1 Keyboard | Everything works with the keyboard: menus open with Enter, Space or the arrow keys; the arrow keys, Home and End move in a menu; Escape closes it and the focus returns to its button; the list moves with the arrow keys. |
| 2.4.1 Bypass Blocks | The first thing the keyboard reaches on every signed-in page is a "Skip to content" link (technique G1). It is drawn only while it has the focus, with the focus ring; Enter moves the focus to `main#content` (past the header and the whole navigation) and leaves the address as it is, because the admin's own router owns the address bar. |
| 2.4.2 Page Titled | Every page, also the sign-in, set-up, forgot-password and set-password pages, has the title `Page - Project - Headla` (for example `Users - Headla Demo - Headla`; `Page - Headla` while the project name is unknown or is "Headla"). It is set on every change of page, with no reload, and the project name is read from the public `/server/info` so that the pages before signing in have it too. |
| 2.4.7 Focus Visible and 2.4.11 Focus Not Obscured | Every Tab stop draws a focus ring in the focus colour and is not covered by a sticky header, a pinned column or a popover. |
| 1.4.1 Use of Color, in the field controls | A colour of a dropdown choice is a dot before its words; a badge has its words, its own icon for each colour and the colour. The palette is six named colours whose text pairs are checked for contrast in both themes. |
| 2.1.2 No Keyboard Trap, in the code editor | Tab leaves the code editor like any field; there is no key that inserts a tab. |
| 2.5.3 Label in Name, in the rich text toolbar | Every toolbar button is named by the words it shows (the short ones, B, I and H, are in their names), and the toolbar is a WAI-ARIA `toolbar` with a name. |
| 2.5.8 Target Size (Minimum) | Buttons, checkboxes and links are at least 24 by 24 CSS pixels (or have that much space around them). |
| 3.2.3 Consistent Navigation and 3.2.4 Consistent Identification | Every list page has the same toolbar, table and footer, in the same places; the same value has the same label, colour and icon on every page. |
| 4.1.3 Status Messages | One announcer (`admin/src/components/feedback/notifications.rs`) serves every notification: a toast (`AppState::notify`) and a status message without a toast such as "Copied" (`AppState::announce`). It holds two live regions that are in the page from the start, so even the first message is announced: `role="status"` (polite) for success and information, `role="alert"` (assertive) for errors only. Only added messages are said (`aria-atomic="false"`, `aria-relevant="additions"`), so a second toast does not read the first again. A toast stays 3.5 seconds, an error 6. |
| 4.1.2 Name, Role, Value, in the field controls | The Markdown text and preview are tab panels named by their Write and Preview tabs (a region with a name when side by side), and Ctrl+Alt+P switches them with the change said in a polite status; the rich text area is a `textbox` that says it is multi-line; the code editor says in a polite status whether its JSON parses; a relation field's label is for its picker. The slider, the radio group, the checkbox group, the select and the multi-select are the components of the section "The form components". |
| 4.1.2 Name, Role, Value | Menu buttons say `aria-haspopup`, `aria-expanded` and `aria-controls`; popovers have a role and a name; the list is a `grid` with row and column counts. |

## The form components

Every field of the admin comes from one set in `admin/src/components`, one folder for each, built on
the shared popover and drawn with the same size, radius, border, focus ring and states (normal,
hover, disabled, read-only, invalid) as the text input, in the light and the dark theme. No
browser-built-in select, date, time, checkbox, radio, slider, number or colour control is left. They are all shown in every state on the
gallery at `/admin/components` (superusers only, linked from nowhere).

| Component | Pattern (WAI-ARIA Authoring Practices) | Keyboard |
|---|---|---|
| Select | Combobox, "Select-Only Combobox" example: a `combobox` button, a `listbox` popup, `aria-activedescendant`; a search box after eight options | Enter, Space, Arrow Down and Up open it; Arrow keys, Home, End, Page Up and Down move; type-ahead; Enter or Tab choose; Escape closes |
| MultiSelect | Combobox with a multi-select Listbox | the same, Enter switches an option on or off and the list stays open; Backspace in an empty search removes the last chip |
| Autocomplete | Combobox with list autocomplete | Arrow keys move through the suggestions, Enter takes one, Escape closes |
| DateInput, DateTimeInput, DateRangeInput | Dialog (Modal) and the "Date Picker Dialog" example: a grid of days, one day in the Tab sequence | Arrow keys by day and week, Home and End by week, Page Up and Down by month (Shift: year), Enter or Space choose, Escape closes and the focus returns to the button |
| TimeInput | text field with a format | Arrow Up and Down change the minute, Page Up and Down the hour |
| NumberInput | Spinbutton | Arrow Up and Down step, Page Up and Down ten steps, Home and End the limits |
| Slider, RangeSlider | Slider, Slider (Multi-Thumb) | arrows, Home, End, Page Up and Down; the thumbs keep their order; a drag from anywhere on the 44 px track, with a mouse or a finger, keeps the thumb under the pointer and snaps the value; a number box for an exact value (one for each end of a range); the lowest and highest values under the track |
| ColorPicker (the Colour control) | two Sliders: the area (saturation and brightness, its value said in words) and the hue strip | Left and Right change the saturation, Up and Down the brightness, Page Up and Down the brightness by ten, Home and End the saturation; on the hue strip the arrows turn it a degree, Page Up and Down ten, Home and End the ends; Shift takes ten steps. A mouse or a finger drags either (the page does not scroll); the marker is ringed white and black, so it shows on any colour |
| Switch | Switch | Space (and Enter) |
| Checkbox, CheckboxGroup | Checkbox | Space |
| RadioGroup, SegmentedControl | Radio Group | arrows choose and move, around the ends, skipping disabled ones; one stop in the Tab sequence |
| PinInput | a group of single-character fields | typing moves on, Backspace goes back, arrows move, a whole code can be pasted or autofilled (`autocomplete="one-time-code"`) |
| TagsInput, ColorInput, PasswordInput, Textarea, CopyButton, Kbd, FileInput | text fields with chips, swatches, a show button, growing height, a "Copied" said through the shared announcer, a key, a drop zone | Enter or comma adds a tag; swatches are a radio group |

Dates and times are shown and typed in the browser's locale (the order of day, month and year, the
separator and the first day of the week) and go in and out as ISO 8601; a date and time says in which time zone it is read.
Times in the lists, their tooltips and the right panel are shown in one zone (SC 3.2.4, the same time reads the same everywhere): the
zone the person chose on the account page, else the project's default (Settings, Project), else the browser's. The tooltip writes the
full ISO 8601 time with the offset of that instant and names the zone. An old zone name a browser reports
(`Asia/Rangoon`) is shown and stored as the zone it links to in the tz database's `backward` file (`Asia/Yangon`).
The security emails say when in the same zone as the admin, the person's, else the project's, else UTC, with the offset of that moment and
the zone's name.
Numbers are typed with the locale's decimal separator (`12,5` or `12.5`) and kept as the exact text that was typed (`1,234.50` is `1234.50`):
the stepper adds its step to the number, so 19.99 goes to 20.99 and back to 19.99.

WCAG 3.3.2 "Labels or Instructions": every field has a visible label or an `aria-label`, an
instruction such as the password policy is tied to the field with `aria-describedby`, and an invalid
field says so with `aria-invalid` and a message. The axe-core sweep opens every popover of the gallery
in both themes.

## Themes of each person

Each person can follow the system, choose light or dark, or make their own theme ([themes.md](themes.md)). A custom theme is
checked against the same colour pairs as the built-in ones: a pair that fails is marked with its ratio and the
theme cannot be saved, on the page and on the server. The choice applies without a reload, and the first paint has the right theme.

## Colours

The brand is the pulsar logo with space navy, white and cornflower; there is no teal. The light theme has white
and near-white surfaces (`--surface` #ffffff, `--page` #f4f6fa), near-black ink (`--gray-9` #0b0f17) and the accent
`--primary` #2f6fe0 for filled controls with white text (4.7:1). The dark theme has navy surfaces (`--page` #030409,
`--surface` #0e131f, raised #192234), ink #e9edf3, secondary text #a9b4c6 and the accent #5a9bfc, with navy text on filled controls
(7.3:1). Sign-out is neutral, not red; red is only for things that destroy. The built-in emails use the same
brand: they start with the mark (a PNG sent with the message; it is decorative, with an empty `alt`, and the live wordmark
"Headla" beside it names the brand, [email.md](email.md)), and have near-black ink on white and the cornflower button with white text.

Where a small shift in lightness reached 7:1 (AAA) for body text and links, the tone was shifted from the first brief, and
never below 4.5:1 anywhere:

| Token | First brief | Now | Why |
|---|---|---|---|
| `--primary-text` (light) | #2a63cc, 5.2:1 on the page | #1c4ca8, 7.3:1 on the page, 7.9:1 on a card | links and accent text reach AAA |
| `--primary-text` (dark) | #5a9bfc, 6.6:1 on a card | #7aaeff, 7.7:1 on a card | links and accent text reach AAA |
| `--gray-6` (light) | – | #445063, 7.5:1 on the page | secondary text reaches AAA |
| `--gray-6` (dark) | #a9b4c6 | #a9b4c6, 8.9:1 on a card | unchanged |

`admin/src/theme/contrast.rs` reads the token files `admin/styles/tokens/light.css` and `dark.css` and checks every pair of tokens that is used
as text on a surface and every control border, in both themes, with the contrast formula of WCAG 2.2
(relative luminance, SC 1.4.3 and 1.4.11): 4.5:1 for text, 3:1 for controls, and 7:1 for body text and links on cards and
the page. It also fails for any token with a teal hue and for the old teal values. A new colour that fails fails the build.

## Motion

Motion is small and purposeful. The loading indicator is the mark with its beams pulsing (opacity) and its ring turning slowly
(`admin/src/components/feedback/loader.rs`, used for the first load and for long waits), and the logo of the sign-in panel glows
slowly. Everything stops under `prefers-reduced-motion` (`styles/base/base.css` turns animations and transitions off).

## The popover

Every menu, the Columns panel and every tooltip of a table uses one component
(`admin/src/components/overlays/popover.rs`). It is drawn in a fixed-position layer, so no card or scrolling
area clips it, and it is placed against its button: below when it fits, above when it does not, and
on the side with more room with its own scrolling when neither fits
(`admin/src/components/overlays/placement.rs`).

## axe-core

The self-test (`headla-check`) runs [axe-core](https://github.com/dequelabs/axe-core) 4.14.1 on every
page of the admin, signed out and signed in, and on the menus and dialogs opened from them, in the
light and in the dark scheme, with the WCAG 2.0, 2.1 and 2.2 A and AA rules. **Zero violations** is
the bar. axe-core is vendored unmodified in `crates/check/vendor/axe-core` (Mozilla Public License
2.0, listed in `NOTICE`), pinned by its SHA-256, and
injected only by the self-test. It is not part of the server or the admin.

axe finds about a third of the problems a person would meet. The self-test adds a keyboard pass with the focus checks,
and checks of the tooltips, the popovers and the sticky columns, whose behaviour no rule can see.

## Not done yet

- **Screen-reader testing of the announcements.** The live regions, the skip link and the titles are
  checked in the page; how each screen reader says them has not been listened to.
- **Screen-reader testing.** The roles and names are checked by axe; nobody has yet listened to the
  admin with a screen reader.
