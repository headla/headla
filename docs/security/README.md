# Security documentation

What the OWASP ASVS 5.0.0 asks to have written down, kept where the code is.

| Page | What it says | ASVS 5.0.0 |
|---|---|---|
| [Data classification and protection](data-protection.md) | The classes of data Headla holds, where each is stored, how it is protected, kept and logged | V14.1.1, V14.1.2, V14.2.4 |
| [Logging inventory](logging.md) | What is logged at each layer, the security events, the format and time, integrity and retention | V16.1.1, V16.2.1 to V16.2.5, V16.3, V16.4 |
| [Authentication pathways](authentication.md) | Every way to prove who you are, the controls on each, and what to do when a second factor is lost | V6.1.3, V6.3.4, V6.4.4 |
| [Sessions and authorization](sessions-and-authorization.md) | The session timeouts and the number of parallel sessions; the access rules | V7.1.1, V7.1.2, V8.1.1 |
| [Keys and algorithms](cryptography.md) | Every key: what it protects, who has it, how it is replaced; every algorithm and why it is allowed; the way to new ones | V11.1.1, V11.1.2, V11.1.4, V13.1.4 |
| [What the operator does](operating.md) | The ten things that Headla cannot do for the server it runs on, each with a command that checks it | V6.2.12, V12.2.2, V13.2.1, V13.3.1, V13.3.2, V16.2.2, V16.4.2 |

## Known limits

Headla is judged against level 2 of the ASVS by the project itself; nobody else has checked it. Every requirement that is not met, or only
partly, is an open row of [`docs/asvs.md`](../asvs.md). These, and what is left to you, are the points to know before you put it to use:

- **Uploaded files are not scanned for malware.** Check files of people you do not trust with a scanner of your own
  ([files.md](../files.md)).
- **A video keeps the place it was taken**, and a document the name of its author, when others open the file. A JPEG, PNG or WebP picture
  loses such data when it is uploaded, unless the project keeps them ([files.md](../files.md#the-camera-data-of-photos)).
- **Do the first set-up right after the first start.** Until the first administrator exists, whoever reaches the server can become it. A
  page of another website is refused, also one that gives its own name the address of your server.
- **A refresh token that is used again is refused, but its session goes on.** The browser that renewed it is the exception:
  for 20 seconds it gets one access token more ([auth-security.md](../auth-security.md)). A second use can mean that somebody copied the
  token, and RFC 9700 asks to end the session then. When you suspect it, end the session: on your account page, or as an administrator on
  the page of the person.
- **Nobody has a quota.** The size of one file has a limit, the number of files of a person has none.
- **Headla may call every host until you list them.** Who may set up a webhook or the project settings chooses the address. Name the hosts in
  [`HEADLA_OUTBOUND_HOSTS`](../connections.md#the-hosts-that-headla-may-call); a [firewall](operating.md#8-a-firewall-for-outgoing-calls) can be stricter.
- **New passwords are checked against lists that come with Headla.** The larger check, against passwords known from breaches, asks a
  service on the internet, so it is off until you turn it on: the first-run setup asks once, and it is a setting afterwards
  ([how to check it](operating.md#10-the-check-for-leaked-passwords)).

One thing to do yourself: **set `HEADLA_SECRET`**. Without it the server secret lies in the database it protects ([step 5](operating.md#5-the-server-secret)).

Related: [`docs/asvs.md`](../asvs.md) (the checklist, each row pointing here where it is answered),
[`docs/standards.md`](../standards.md) (the standards followed), [`docs/auth-security.md`](../auth-security.md)
(the controls in detail), [`docs/connections.md`](../connections.md) (TLS and keys),
[`docs/releases.md`](../releases.md#the-attack-scan) (the attack scan of a running server before each release).

The build fails when a page of this folder no longer matches the code: they list every table of the schema, every security event and
activity action, every route of the authentication controllers, every key purpose and cryptographic library, and only variables that the
configuration reads.
