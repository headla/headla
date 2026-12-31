# Common passwords

Two sorted lists of lower-case words, one entry per line, used by `crates/core/src/auth/common_passwords.rs` to
refuse common passwords.

- `common-base.txt`: the 10,000 most common passwords, from the `10k-most-common.txt` list of
  [SecLists](https://github.com/danielmiessler/SecLists) (`Passwords/Common-Credentials`),
  MIT licence, Copyright (c) 2018 Daniel Miessler.
- `common-long.txt`: the entries of 12 or more characters of the `100k-most-used-passwords-NCSC.txt`
  list of the same repository, which is the UK National Cyber Security Centre's list of the
  most used passwords. It contains public sector information licensed under the
  [Open Government Licence v3.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/).
  Entries that are only a hexadecimal encoding were left out, and words already in the first
  list are not repeated.

Both were lower-cased and sorted, with duplicates removed. The licence of SecLists is in
`LICENSE-SecLists.txt` and the Open Government Licence attribution in `LICENSE-OGL.txt`. The notices are
repeated in the repository's `NOTICE`.

# Time zones

`time-zones.txt`, read by `crates/core/src/time/zones.rs`: the names of the IANA time zone database (tzdata 2026f; the database is in
the public domain). The zones people choose are the names of its `zone.tab` and UTC; the other zones are marked `~`; each link (the
`backward` file and the other links) is `old>new`, so an old name such as `Asia/Rangoon` is read as `Asia/Yangon`. It was written
from the `tzdata.zi` and `zone.tab` files of the system's zone database.
