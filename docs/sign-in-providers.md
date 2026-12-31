# Sign in with Google, Microsoft, GitHub or another OpenID provider

People can sign in to the admin with an account they already have at a provider, next to (or instead of) a password. An
administrator turns each provider on in **Settings, Sign-in providers**. One person has one account with any number of ways
to sign in: a password, any number of linked providers, and two-factor sign-in on top.

This page says how to set each provider up and what Headla does with it. The security rules are in
[security/authentication.md](security/authentication.md); the OWASP ASVS 5.0.0 V10 rows are in [asvs.md](asvs.md).

## Before you start

1. Give Headla its real public address, with `https://`, as `HEADLA_PUBLIC_URL` (for example `https://cms.example.com`). The
   address a provider sends the person back to is made from it, and a provider that is not on this machine will not send people
   to an `http://` address. Without it, the address is the one the server listens on. The admin shows a warning on the card when
   the page is open at another address than the redirect address, because the provider would send people to a page they do not
   use.
2. Open **Settings, Sign-in providers**. Each provider shows its **redirect address**: copy it, you give it to the provider.
   It is always the public address followed by `/auth/<provider>/callback`, for example
   `https://cms.example.com/auth/google/callback`.
3. Make the app at the provider (below), then write the **client id** and **client secret** it gives you in the card of the
   provider, turn on **Allow sign-in with ...** and save.

The client secret is written once. It is stored encrypted with the keyring (the same keys as the SMTP password) and is never
shown again: the card only says that one is saved. Leave the box empty to keep it, type a new one to replace it. A provider can
only be turned on with a client id and a client secret (and, for another OpenID provider, its address).
`headla secret rotate` seals the client secrets again together with everything else.

## Google

1. In the Google Cloud console, open **APIs & Services, Credentials** and choose **Create credentials, OAuth client ID**. If it
   asks, set up the **OAuth consent screen** first (the app name and a contact address; choose **Internal** if only people of
   your organisation will sign in).
2. Application type **Web application**. Under **Authorized redirect URIs** add the redirect address from the card.
3. Copy the client id and the client secret into the card of Google.

Headla asks Google for `openid email profile` and uses the `sub` claim to know the person. Google says whether the address is
verified; only a verified address can link to an account that exists, or make a new one.

## Microsoft

1. In the Microsoft Entra admin center, open **App registrations, New registration**. Choose who may sign in:
   *accounts in any organizational directory and personal Microsoft accounts* is the widest choice.
2. Under **Redirect URI** choose **Web** and give the redirect address from the card.
3. Open **Certificates & secrets, New client secret** and copy the secret's **Value** (not its id) into the card, and the
   **Application (client) ID** as the client id.
4. The address of the provider is `https://login.microsoftonline.com/common/v2.0` unless you say otherwise. It lets people of any
   directory sign in. To allow one organisation only, make the app single-tenant and write
   `https://login.microsoftonline.com/<directory id>/v2.0` as the address in the card.

Microsoft puts the directory in the `iss` claim of every token, so Headla accepts the `common` address for a token whose issuer
names a directory, and checks the issuer of each token against the directory in it.

## GitHub

1. In GitHub, open **Settings, Developer settings, OAuth Apps, New OAuth App**. Give the redirect address from the card as the
   **Authorization callback URL**.
2. Choose **Generate a new client secret** and copy the client id and the secret into the card.
3. For GitHub Enterprise Server write its base address (for example `https://git.example.com`) as the address in the card.

GitHub does not make ID tokens for people, so Headla uses OAuth 2.0 with PKCE, then reads the person from the API: the numeric
user id is the identity (a login name can change hands) and the address counts as verified only when it is the **primary**
address and GitHub lists it as verified. A person with no verified primary address gets no account and no link.

## Another OpenID provider

Use this for a company directory or any provider that follows OpenID Connect Discovery (Keycloak, Auth0, Okta, Authentik and
many more).

1. At the provider, add a **confidential web client** that uses the **authorization code flow** with PKCE, and give it the
   redirect address from the card. The provider must sign ID tokens with RS256, RS384, RS512, PS256, PS384, PS512, ES256 or
   ES384 and give the `email` and `email_verified` claims.
2. In the card, write the address of the provider (the **issuer**: the address that has
   `/.well-known/openid-configuration` below it), the client id and the client secret. The address starts with `https://`
   (`http://` is only for this machine) and has no user name, password, query or fragment in it.

Headla reads the discovery document, checks that its issuer is the address you gave, and takes the key set it names.

## Who may sign up

Each provider has its own sign-up rules:

- **Let new people sign up with it** is off by default. When it is off, a person who has no account and signs in with the
  provider is refused and told to ask for an invitation.
- **Role of new accounts** is the role a new account gets. It is never a role with full access, and the server refuses one.
- **Allowed email domains** limits sign-up to people whose verified address is at one of these domains. Leave it empty to allow
  any.

A person who signs up is made with the name the provider gave, a verified address and no password. They can add a password
later (see below).

## One account, many ways to sign in

- **Linking by email is safe.** An account is never taken over because an address matches. A provider is linked to an existing
  account only when the person signed in to that account first (from **Your account**), or when the provider says the address is
  verified **and** the address of the existing account is verified too. An address an administrator changes is unverified again
  until the person confirms it. **The account of an administrator is never linked by its address**: an administrator signs in and links
  the provider from **Your account**. Otherwise the person is told to sign in to their account and link the provider from there.
- **Link and unlink** are sensitive, so the person proves who they are again first: with the password (and a code when
  two-factor sign-in is on), or, for an account with no password, by signing in again with a provider the account has. That sign-in
  gives a ticket that works once, for 5 minutes.
- **An account never loses its last way to sign in.** Unlinking the last provider of an account with no password is refused; add
  a password first (**Your account, Add a password**, proved by signing in with the provider again).
- **Every link, unlink and new password is a security event** in the activity list (`identity_linked`, `identity_unlinked`,
  `identity_signed_up`, `password_added`) and the person gets an email about it.
- **Two-factor sign-in still applies.** An account that requires a code asks for it after a provider sign-in, unless the
  administrator turned on **Trust the provider's own multi-factor sign-in** and the provider said (with `amr` containing `mfa`)
  that the person used it.

## What the flow does

The flow is the authorization code flow with PKCE (RFC 7636, `S256` only), as RFC 9700 asks: there is no implicit flow. For each
sign-in Headla makes an unguessable `state`, a `nonce` and a PKCE verifier, keeps them on the server (only the digest of the
`state`), and ties the flow to the browser that began it with a cookie. The callback must bring the same `state`, from the same
browser, within 10 minutes, once. The ID token is checked: signature against the provider's key set, issuer, audience, expiry and
`nonce`. Nothing the provider sends is trusted before that, and no token is ever written into an address: the callback sets the
refresh cookie and sends the browser to the admin.

## How long the session lasts

A sign-in with a provider makes an ordinary Headla session, with the timeouts of every other one (Settings, Security: 24 hours
without use, 30 days in all, 12 hours in all without "Keep me signed in"; [auth-security.md](auth-security.md#timeouts)). When it
has ended, the person signs in at the provider again. The provider's own session is another one:

- Signing out of Headla does not sign the person out at the provider, and the provider does not tell Headla when the person signs
  out there.
- An account that is closed at the provider cannot start a new session here, but a session that is open goes on until it ends by
  itself. Suspend the person in Headla to end it at once.

## For scripts

| Call | What it does |
|---|---|
| `GET /auth/methods` | The sign-in methods that are turned on (providers that are off are not listed) |
| `POST /auth/{provider}/start` | The address of the provider to send the person to |
| `GET /auth/{provider}/callback` | Where the provider sends the browser back; it answers with a redirect to the admin |
| `GET /auth/identities` | How the signed-in person signs in |
| `POST /auth/identities/link`, `/auth/identities/fresh`, `/auth/identities/{id}/unlink`, `POST /auth/password/add` | Link, prove again, unlink, add a password |
| `GET /auth/providers`, `PUT /auth/providers/{id}` | What an administrator sets. Reading it needs the right to change settings, without a list of fields; saving it needs an administrator (a person or an API token with that role), anybody else gets `403`. The secret is never in the answer |

## When it does not work

- *The provider says the redirect address is not valid.* The address in the provider's app must be the redirect address of the
  card, character for character. A project served at a different address than `HEADLA_PUBLIC_URL` makes a different one.
- *"The sign-in with the provider could not be finished."* The reason is in the server log (it never goes to the browser). The
  usual ones: a wrong client secret, a flow older than 10 minutes, a provider that does not give an `email`, or a clock that is
  far off.
- *"This account may not use the admin."* The person's roles have "May use the admin" off (Roles, the role, Details). The browser comes
  back with `sign_in_error=no_admin`; the sign-in page says the same for a password sign-in and for a session that was refused at its
  renewal.
- *"This account cannot sign in this way."* The browser comes back with `sign_in_error=refused`: sign-up is off for the provider, the
  address is not at an allowed domain, the provider did not say the address is verified, an account with that address exists and has
  to link the provider first, or a role of the person may not be used from their network.
