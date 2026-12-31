# The words the server writes itself, in English (the source). Every other file in this folder has every key of this one,
# and the folder has exactly the languages of the admin (`admin/locales`): `crates/core/src/i18n/i18n_tests.rs` fails otherwise.
# One `key = text` per line, `{ $name }` placeholders.

## The title of each problem type: `problem-<code in kebab case>`.
problem-permission-denied = Permission denied
problem-invalid-body = Invalid request body
problem-invalid-query-parameter = Invalid query parameter
problem-invalid-credentials = Invalid credentials
problem-invalid-token = Invalid token
problem-token-expired = Token expired
problem-too-many-attempts = Too many attempts
problem-too-many-open-requests = Too many open requests
problem-second-factor-required = Code required
problem-invalid-second-factor = Invalid code
problem-second-factor-setup-required = Two-factor setup required
problem-setup-required = Setup required
problem-setup-closed = Setup closed
problem-validation-failed = Validation failed
problem-duplicate-value = Duplicate value
problem-state-conflict = Conflict
problem-property-not-applicable = Property not applicable
problem-unknown-reference = Unknown reference
problem-resource-not-found = Not found
problem-unknown-route = Route not found
problem-unsupported-method = Method not allowed
problem-unsupported-content-type = Unsupported media type
problem-body-too-slow = Request body too slow
problem-body-too-large = Request body too large
problem-address-too-long = Request address too long
problem-unservable-range = Range cannot be sent
problem-temporarily-unavailable = Service unavailable
problem-request-took-too-long = Request took too long
problem-internal-error = Internal server error

## The fixed messages of problems (a message the server builds from names stays English).
problem-permission-denied-detail = Your role can't do this.
problem-invalid-credentials-detail = Incorrect email or password.
problem-invalid-token-detail = The token is not valid.
problem-token-expired-detail = Token expired.
problem-too-many-attempts-detail-one = Too many attempts. Try again in { $minutes } minute.
problem-too-many-attempts-detail-other = Too many attempts. Try again in { $minutes } minutes.
problem-too-many-open-requests-detail = Too many requests from your address are open at once. Try again when some of them have ended.
problem-second-factor-required-detail = Enter the code from your authenticator app.
problem-invalid-second-factor-detail = That code is not right.
problem-second-factor-setup-required-detail = Set up two-factor sign-in first.
problem-setup-required-detail = Finish the first-run setup first.
problem-setup-closed-detail = Setup is already done.
problem-request-took-too-long-detail = The request took too long. Try again later, ask for less with a filter, or index the fields it filters and sorts by.
problem-temporarily-unavailable-detail = The server is busy. Try again in a few seconds.
problem-body-too-slow-detail = The request body arrived too slowly. Send the request again.
problem-body-too-large-detail = The request body is too large. Send less in one request.
problem-address-too-long-detail = The address of the request is too long. Ask for less in one request.
problem-internal-error-detail = Internal server error.
problem-reference = { $detail } Reference: { $reference }.

## The built-in roles, while they keep the name and description they were made with.
role-anon-name = Anonymous
role-anon-description = Visitors who are not signed in
role-authenticated-name = Signed in
role-authenticated-description = Every signed-in user
role-administrator-name = Administrator
role-administrator-description = Full access to everything

## The help of the fields Headla makes itself, while nobody has changed it.
field-help-primary-key = Primary key, assigned automatically
field-help-primary-key-given = Primary key, given when the item is made; it never changes
field-help-link-order = The order the links were made in. Headla fills it in.
field-help-files-storage = Where the file is stored
field-help-files-title = What the library shows
field-help-files-filename = The name a download is saved under
field-help-files-type = What kind of file it is, read from its content
field-help-files-size = Bytes
field-help-files-pixels = Pixels, for a picture
field-help-files-checksum = SHA-256 of the bytes
field-help-files-uploaded-by = Who uploaded it

## The filter operators: `operator-<id without the first underscore, with hyphens>`.
operator-between = is between
operator-contains = contains (matching case)
operator-contains-any-case = contains
operator-ends-with = ends with
operator-ends-with-any-case = ends with (any case)
operator-eq = equals
operator-eq-any-case = equals (any case)
operator-gt = greater than
operator-gte = greater than or equal to
operator-in = is one of
operator-is-empty = is blank
operator-is-null = is empty
operator-lt = less than
operator-lte = less than or equal to
operator-neq = does not equal
operator-neq-any-case = does not equal (any case)
operator-not-between = is not between
operator-not-contains = does not contain (matching case)
operator-not-contains-any-case = does not contain
operator-not-empty = is not blank
operator-not-ends-with = does not end with
operator-not-in = is none of
operator-not-null = is not empty
operator-not-starts-with = does not start with
operator-starts-with = starts with
operator-starts-with-any-case = starts with (any case)
