//! The index of the API reference: how a request is sent, what an error looks like, and every route with a link to its section.

use super::part::PARTS;
use super::route::Route;
use super::{shapes, BLESS};
use serde_json::Value;

/// What holds for every route.
const INTRO: &str = "\
The API answers JSON under the address of your server; the examples use `https://cms.example.com`. An OpenAPI document of the
same routes, for client generators, is `release/openapi.json` of each release. Filters, sorting, fields, aggregates and paging are
explained in [queries.md](../queries.md).

A query parameter with one value is given once: a second one is refused with `400` and the code `INVALID_QUERY_PARAMETER`, whatever its
value is. A list (`sort`, `fields`, `count`, `aggregate`, `rights`) may be repeated, and its values are added together.

## The token

Send the access token of `POST /auth/login`, or an API token of `POST /tokens`, as `Authorization: Bearer <token>`. In the examples it is
in the variable `TOKEN`. A request without a token gets what the public role may do, and `403` where that role has no right.

The routes of the own account (`/users/me`, `/auth/sessions`, `/auth/2fa`, `/auth/identities`, `/auth/password/change`,
`/auth/password/add`, `/auth/email/change` and the routes below them, and `/auth/{method}/enrol`) need the access token of a
signed-in person: they answer `403` to a request without a token and to an API token.

## The id of a request

Every answer has the header `x-request-id`. The activity list and the server log name the same id, so you can find what a request did.
You can give the id yourself in the header `x-request-id` of the request: 1 to 64 characters of `A-Z a-z 0-9 . _ -`. Headla ignores any
other value and makes its own id, as it does when there is none. The answer has the id that was used.

## Errors

Every error is a problem (`application/problem+json`, RFC 9457). Each route lists the statuses to expect; any other status of 400 or
more has the same shape. The codes are in [problems.md](../problems.md).

";

/// The page.
pub(super) fn page(doc: &Value, all: &[Route]) -> String {
    let mut out = format!(
        "# API reference\n\nGenerated from the OpenAPI document (`crates/api/tests/openapi.golden.json`): do not edit by hand.\nRun `{BLESS}` after changing the API.\n\n{INTRO}"
    );
    for name in ["Problem", "FieldProblem"] {
        out.push_str(&shapes::section(doc, name));
    }
    out.push_str("## Routes\n\n");
    for part in &PARTS {
        out.push_str(&format!("### [{}]({})\n\n", part.title, part.file()));
        for route in all.iter().filter(|r| part.holds(r)) {
            out.push_str(&format!(
                "* [`{}`]({}#{})\n",
                route.key(),
                part.file(),
                route.anchor()
            ));
        }
        out.push('\n');
    }
    out
}
