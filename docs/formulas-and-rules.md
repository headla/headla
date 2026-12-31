# Calculated fields and form rules

A field can work its value out from other fields (a **formula**), and can change how the form behaves when other fields have
certain values (**rules**). Both are written in CEL, the Common Expression Language (the `cel` crate, pinned exactly), so the
language is a public specification and not something Headla invented.

## Who decides

The server. It works a formula out on every create and update, whatever the client sent for that field, and it enforces the
rules that refuse a write. The admin runs the same code (`headla_core::items::rules::evaluate`, compiled into the admin) only to
preview: a calculated field shows its result while you type, a hidden field is not drawn, a locked field is shown as text.

Example: fields `a`, `b` and `c` with the formula `c = a + b`. Typing 1 in `a` and 4 in `b` shows 5 in `c` at once. Saving through
the admin or the API stores `c = 5`; a `c` sent by the client is ignored.

## Formulas

`meta.formula` of a field (`PATCH /fields/{collection}/{field}`, or in the body of a new field), for example `price * quantity`,
`first_name + " " + last_name` or `published_at != null`.

- A formula reads the other fields of the same item by their keys, numbers, text, dates (as ISO text) and booleans.
- **Every number is a double**: `7 / 2` is `3.5`, and `price * 2` works whatever the types of the fields. A whole result is stored as a whole number.
- A field that is empty makes a formula that needs it empty (not an error). Use `coalesce(x, 0)` to give it a value.
- Only an error that an empty field causes becomes empty. Any other error is reported, whichever fields are empty:
  `coalesce(b, 0) + upper(a)` with an empty `b` and a number in `a` is refused, because `upper` needs text. An error is reported only
  when it is certain that no value in the empty field would help, and in doubt the formula is empty: `hours_between(end, concat(day, 'T09:30:00+00:00'))`
  is empty while `day` is, and `a / coalesce(b, 0)` while `b` is, but `coalesce(b, 1) / 0` is refused. A part that reads no empty field and
  fails is reported, also in the branch of `? :` that an empty field picked, with two exceptions:
  - One side of `&&` or `||` fails and the other side is neither true nor false yet, because a field is empty: the right value there would
    skip the failing side. So `has_qty && round(price / qty, 2) > 5` is empty while `has_qty` is, also with a `qty` of 0.
  - Finding the cause would take too much work, because the formula reads a large text or list (the search reads at most 4 MB in all its
    tries): the formula is empty while a field it reads is. The limits on text below do not depend on this search.
- A formula may read another calculated field; a circle is refused when it is saved, also one that goes through a `set` rule.
- Functions (a registry: one file each in `crates/core/src/items/expr/functions/`): `round(x, digits)`, `min(...)`, `max(...)`,
  `sum(...)`, `if(condition, a, b)`, `concat(...)`, `lower(text)`, `upper(text)`, `now()`, `days_between(end, start)`,
  `hours_between(end, start)`, `coalesce(...)`. CEL's own operators and functions (`size`, `startsWith`, `==`, `&&`, ...) work too.
- `if(condition, a, b)` works out its condition and then only the value the condition picks, like `condition ? a : b`. So
  `if(b != 0, a / b, 0)` gives 0 for a `b` of 0. Every other function works out all its values before it runs.
- Limits ([their numbers](limits.md#for-one-value)): at most 1000 characters, 24 levels of brackets, and no loops (`all`, `exists`, `map`, `filter` are refused), so the cost of a
  formula grows with its length. A formula cannot do I/O.
- Limits on text (`crates/core/src/items/expr/text_limit.rs`), so one formula cannot take the memory of the server:
  - The result has at most 65,536 bytes, and so has every text that `concat`, `+`, `upper` or `lower` makes on the way to it. A longer text is refused
    before it is built, also when the result would be small: `size(concat(body, body)) > 10` is refused for a `body` of 40,000 bytes.
    `size(body) < 1000 ? body + body : body` and `if(size(body) < 1000, body + body, body)` ask for the length first.
  - The fields a formula reads hold at most 16,777,216 bytes (16 MB) together, each counted as often as the formula names it; a member
    of a list counts 32 bytes beside its text. A formula over this limit is refused before it runs. `size(body) > 10` works for a long text.
  - A write that breaks one of these limits is a 400 on the field of the formula and stores nothing, also when another field is empty,
    whatever the size of the text and also when a value in the empty field would make it shorter. Only the first exception above stays:
    the step is in one side of `&&` or `||`, and the other side is neither true nor false yet. The answer has the fixed sentence of every formula that fails, which does not name the limit.
- A formula is checked when the field is saved: unknown fields, a formula that reads its own field, a text added to a number, a result
  that does not fit the type of the field, and circles are refused with a message on the field. The formula is tried with a usual value
  of each field. A `json` field can hold a number, a text, a yes or no, a date or a list, so it is tried with each of them and one that
  works is enough: `max(scores)` is accepted, and `concat(scores, 'x') + upper(a)` with a number in `a` is refused, because no value of
  `scores` helps. The members of a list can be of each kind too, so `scores[0]` fits a text field as well as a number field. A formula
  that reads several `json` fields and works only with some of the values is accepted for every type, because each field can hold a
  value of another kind. When a `json` field picks a branch, the kinds of every branch count: `flag == name ? 0 : 'x'` fits a number
  field and a text field. A refusal names every kind the formula gives: `flag == true ? 0 : 'x'` in a yes/no field "gives text or a number".
- A branch of `if` or `? :` that no sample value takes is tried on its own. It is refused only for an error that every value of its
  fields gives, also with any of them empty, and not when one side of `&&` or `||` may skip the error: `if(a > 0, 1, upper(a))` with a
  number in `a` is refused, and `if(b != 0, a / b, 0)` and `if(size(day) > 5, days_between(day, start), 0)` are accepted. A branch that reads a link is not judged, because nothing is known of
  what the link holds. The check runs at one moment, so an error of a part that calls `now()` refuses nothing, nor does an error that a
  side of `&&` or `||` with `now()` may skip: `if(a > 5, 100 / days_between(now(), start), 0)` is accepted. A branch that the time picks
  has to work like every other one. Such an error in a formula or rule that was saved before this check stops only a change of its own field or of a
  field it reads.
- The admin shows a calculated field as a result (never an input) with its formula as help text.

## Rules

`meta.rules` of a field is a list of `{action, when, value?, message?}`. `when` is an expression over the other fields. Actions
(a registry: one file each in `crates/core/src/items/rules/actions/`):

| Action | Does | Server |
|---|---|---|
| `show` | the field is shown only while `when` is true | none (the form only) |
| `required` | the field is required while `when` is true | refuses an empty value (400, on the field) |
| `readonly` | the field is locked while `when` is true | refuses a change of an existing item (400, on the field) |
| `set` | the field gets the value of the expression `value` while `when` is true | writes it, whatever the client sent |
| `valid` | the item is refused when `when` is false, with `message` | refuses (400, on the field, with the message) |

A `readonly` rule on a number compares every digit, however many there are: `"10"` and `10.0` are the same value and pass,
`0.1234567890123456789` and `0.1234567890123456780` are not. A value that is no plain number passes only as the same text.
The value is compared as the field would store it.

A `required` rule cannot be set on a field that has no column of its own (the linked items of a one-to-many or many-to-many, and the
side of a one-to-one without the key): the item holds no value there that could be checked, so saving the rule is a 400 on that field.
A `set` rule cannot be set there either (see below), and the Rules tab offers neither. A project that stored such a rule
before it was refused can change its other fields; the rule has to go when the field itself is changed.

A `readonly` rule on such a field locks **which items are linked**. The server compares the links in the request with those there are: a
request that sends the same links passes, also with changes to the linked items themselves, and one that links, unlinks or makes an item
through the field is a 400 on it. That holds too for an entry that does it with its own field that points back
(`{"id": 1, "parts_of": null}`). The lock is on the field, so it does not stop a change made from the other side: to stop that too, set
a rule on the field of the linked items that points back.

A `set` rule, like a formula, cannot be set on the key, on a link to another item, of any kind of relation, or on a uuid field that points
at the people who sign in: saving it is a 400 on that field, through the API and the model import, and the field sheet offers neither. A
computed key would pass by the checks of the links a client sends, and a computed person could be anyone. A link that was saved with one
before this was refused keeps what the client sends; take the formula or the rule away with a change of that field. A caller who may
not see what the link points at gets the field without that formula and rule.

Conditions are judged on the item as it will be after the write. A condition that cannot be decided because a field is empty is
unknown: `valid` lets it pass, the others do not apply. A rule that cannot be worked out for another reason is a 400 on its field,
also when some field is empty. The value of a `set` rule is worked out only while its condition holds, so "set `a / b` when `b != 0`" is no
problem for a `b` of 0.

Order of work, on the server and in the form of the admin:

1. The formulas and the `set` rules give their values, each field after the fields that its formula and its `set` rules read, whatever the
   order of the fields in the collection. So a `set` rule sees what the formulas give now, and a formula sees what a `set` rule gives:
   with `total = price * quantity`, a rule that sets `shipping` to 0 when `total > 100`, and `grand = total + shipping`, the work goes
   `total`, `shipping`, `grand`.
2. On one field the formula comes first, then its `set` rules from the top of the list down. A `set` rule that applies on a calculated
   field replaces the result of the formula, also when the formula fails: with the formula `a / b` and a rule that sets 0 when `b == 0`, a
   write with `b = 0` stores 0. A formula that fails while no `set` rule gives the field a value is a 400. A `set` rule that reads its own
   field is passed over after a failed formula, until a rule above it gave a value, because there is no result it could read.
3. The other rules are judged on the values that came out.

A `set` rule may read its own field (`slug == null`), and two fields may fill each other in through `set` rules alone. A circle that
goes through a formula is refused when it is saved, for example a rule that sets `shipping` when `grand > 100` while `grand` reads
`shipping`: no order gives values on which the rule and the formula agree. A circle through a rule that was saved before it was refused stops
only a change of a field in it. The model import counts every field it makes as changed. An export that holds such a circle is refused as a
whole when the import would make all fields of the circle, for example in an empty project, with an answer that names the fields. Change the
formula or the rule in the project the export comes from (or in the export) and import again. A project that already has one of these fields
takes the export: the import leaves that field as it is, and a field that is there cannot read one that is missing, so no circle closes.

The problems are RFC 9457 problems with an entry in `errors` for each field, like every other validation problem.

## Data model editor

The field sheet has a **Formula** option and a **Rules** tab: a list of rules, each with an action, a condition, a value (for `set`) and a
message (for `valid`), with a small builder for the condition (pick a field, an operator and a value); an **Advanced** mode writes the condition as text, and a condition that does not fit the builder opens there.

## Not done yet

- Storing a simple formula as a PostgreSQL generated column (`GENERATED ALWAYS AS ... STORED`).
- A key rename of a field that a formula or rule reads is refused (change the formula first); so is deleting such a field.

## How the server keeps them true

- An update works out its formulas from the stored row read `FOR NO KEY UPDATE` in the same transaction as the write, so two writes at the
  same time cannot each use the old value of the other's field.
- Nested items written through a relation go through the same rules. This includes an item that only gets another owner, or none, through
  the owner's field, and the junction item of a many-to-many link: a rule that refuses it refuses the whole request.
  Formulas and rules read the real key of a linked item, also when the same request makes that item. An item that one request both changes
  and links through its owner's field is written once, so they judge the values it ends with.
- A collection made through `POST /collections` or the model import has its formulas and rules checked like those of a single field.
- The value of a formula or a `set` rule for a whole-number field is rounded to the nearest whole number (halves away from zero).
  A result that does not fit 64 bits refuses the write, with the field named.

## Items that exist already

A formula is worked out when an item is written. Adding or changing a formula does not rewrite the stored items: they get the value the next time each one is saved.
