# Themes: light, dark, system and your own

Each person chooses how the admin looks: **Use system setting** (the default), **Light**, **Dark** or **My theme** (colours they
chose). The choice is made from the theme button in the header or on the account page ("Appearance"), shows at once without a reload,
and is stored with the account, so it is the same in every browser they sign in on. A choice from the header menu shows before the
account has answered; if the account refuses it, the theme before comes back with a message, and a reload right after the choice
still shows and saves it (the save is a `keepalive` request, and the next page shows a choice that is not answered yet).

## How it works

* **Tokens.** Every colour of the admin is a token (`admin/styles/tokens/light.css`, with the dark ones laid over them in
  `dark.css`). The build selects the dark tokens with `:root[data-theme="dark"]` and, for "system", with
  `@media (prefers-color-scheme: dark)` on `:root:not([data-theme="light"])`, so "system" follows the operating system as it
  changes. Each theme sets `color-scheme`, so scrollbars and native controls match. No colour is written outside the token files.
* **The root element** carries `data-theme` (`system`, `light` or `dark`; for a custom theme, the one it started from) and
  `data-theme-choice` (`system`, `light`, `dark` or `custom`). A custom theme also sets custom properties on the root.
* **No flash.** `admin/assets/theme-init.js` is a blocking script in the head, before the stylesheet. It reads the copy the admin keeps
  in local storage (`headla.theme`) and sets the attributes and properties before the first paint. It ignores anything that is not a
  known word, a token name or a colour. After the profile loads the account's choice wins and the copy is renewed, except
  over a choice the account had not answered when the page before was left: the admin keeps such a choice (of the theme, the text size,
  the font, the language or the time zone) under `headla.choices.<user id>`, each for one minute from the moment it
  was chosen, shows it and saves it again. Signing out clears
  the browser's storage, so the sign-in page follows the system.
* **Storage.** `headla_user_preferences` (one row for each person who chose): the choice and the custom theme as JSON.
  `GET /users/me/preferences` reads it and `PATCH /users/me/preferences` saves `{"theme": "dark"}` and, when it changes,
  `"custom_theme": {…}` (leave it out to keep the saved theme, send `null` to remove it). The preferences are also in `GET /users/me`.
  A body that names neither `theme` nor `custom_theme` (a language, a time zone) does not write the theme and logs no theme change.
  The choice and the custom theme are two preferences: a body that names one of them neither writes nor logs the other, so a choice and
  colours saved at the same moment both stay. The choice `custom` is refused while there are no colours for it.
  They belong to the signed-in person: there is no id in the path, so nobody reads or changes another person's.

## Text size and font

On the account page ("Appearance") each person also chooses the **text size** (Small 90 %, Default 100 %, Large 115 %, Larger 130 %)
and the **font** (Default, which is the system font of the device, with Inter as the fallback, or the high-legibility Atkinson Hyperlegible, bundled under the SIL Open Font Licence;
nothing is loaded from another host). Both are stored with the account like the theme (`headla_user_preferences.text_size` and
`.font`), saved with `PATCH /users/me/preferences` (`{"text_size": "larger", "font": "atkinson"}`; a word that is not listed is a 400 on
its field and nothing is stored) and are in `GET /users/me` too. The root element carries `data-text-size` and `data-font`;
`admin/styles/base/reading.css` turns the first into a scale of the root size (the browser's own size, 16 px by default), and every length of
the stylesheet is in rem (N px is N/16 rem), so the whole admin grows with it. In px are only lengths up to 2 px, the 44 px touch
target with what completes or centres it, the units of a drawing and the 16 px a phone field needs. `theme-init.js` sets both before the first paint from a copy in local storage (`headla.reading`).

## A custom theme

A person starts from the light or the dark theme and changes eight colours: **accent**, **background**, **surface**, **text**,
**border**, **success**, **warning** and **danger**. The editor shows the admin with the theme while they edit (a theme that
fails contrast is not drawn on the page, so the editor never becomes unreadable: the last readable one stays) and a small sample of
buttons, badges and a field.

* **Contrast is checked while they edit, and again by the server.** From the eight colours the code makes every token the
  stylesheet reads (the other tokens stay those of the base) and checks every colour pair of the admin (`pairs.rs`: text on cards
  and on the page, accent text, filled buttons, badges and their tints, borders at 3:1, the focus ring) against the WCAG 2.2
  minimum (SC 1.4.3 and 1.4.11). A pair that fails is marked on the colours it is made of with the ratio it has and the ratio it
  needs ("body text on a card is 2.10:1 and needs 4.5:1"), and **Save is off** until every pair passes. The server refuses a theme
  that fails (`400`, whatever the choice), so the check cannot be skipped by calling the API.
* **Reset, export, import.** Reset goes back to the colours of the base. Export saves a small JSON file
  (`{"version": 1, "base": "dark", "colours": {"accent": "#7aaeff", …}}`). Import reads one and puts it in the editor, where the same
  checks apply.
* **No CSS injection.** Only the fixed names above and `#rrggbb` values are stored: `CustomTheme::parse` refuses any other key,
  any value that is not exactly seven characters of hex, any extra field and a version it does not know. The tokens are made from
  the parsed numbers (`#rrggbb` and `rgba(r, g, b, a)`), never from the text a person typed, and the admin and the head script set
  a property only when its name is a token name and its value is such a colour. Tests cover values such as
  `#fff;} body{display:none}`, `url(…)`, `</style><script>…` and `expression(…)`.
* **A project accent** set by an administrator can be added later as one more set of tokens: nothing writes a colour outside them.

## Where the code is

| Part | Place |
|---|---|
| colour maths, built-in tokens, the pairs and the check, the custom theme | `crates/core/src/users/theme/` |
| storing the preferences | `migrations/0001_initial.sql` (the `headla_user_preferences` theme columns), `crates/db/src/repositories/users/preferences.rs` |
| reading and saving them | `crates/services/src/users/preferences.rs`, `crates/api/src/users/preferences.rs` |
| the page: attributes, properties, local copy | `admin/src/platform/theme.rs`, `admin/src/theme/apply.rs`, `admin/assets/theme-init.js` |
| the choices the account has not answered yet | `admin/src/app/state/choices/` |
| the header menu, the appearance card, the editor | `admin/src/app/shell/theme_menu.rs`, `admin/src/features/users/pages/account/appearance/` |
| text size and font | `crates/core/src/users/reading.rs`, `admin/src/theme/reading.rs`, `admin/src/platform/reading.rs`, `admin/styles/base/reading.css`, `admin/src/features/users/pages/account/appearance/reading.rs` |

See also [accessibility.md](accessibility.md).
