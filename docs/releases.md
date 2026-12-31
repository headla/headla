# Releases

A release is made by pushing a version tag. `.github/workflows/release.yml` does the rest.

## Cutting a release

1. On `main`, set the version in `[workspace.package]` of `Cargo.toml` (semantic versioning; a pre-release looks like `1.2.0-rc.1`).
2. Run `python3 .github/scripts/changelog.py release`, then rename `## Unreleased` in `CHANGELOG.md` to
   `## [1.2.0] - <date>` and start a new, empty `## Unreleased` above it.
3. Run `sh .github/scripts/release-baseline.sh` (see [upgrades.md](upgrades.md)) and commit everything in one pull request. It runs the
   benchmark suites and [the attack scan](#the-attack-scan) first and writes nothing when one of them fails: a release needs a scan that
   ends with `ATTACK_SCAN_OK`.
4. After it merges, tag the merge commit and push the tag: `git tag -s v1.2.0 && git push origin v1.2.0`.

The workflow refuses a tag that is not `v` followed by the workspace version.

## The attack scan

`sh .github/scripts/attack-scan.sh` attacks a running Headla with [OWASP ZAP](https://www.zaproxy.org). It starts a release
build on 127.0.0.1 with a new demo project in a database of its own (`<your database>_attack_scan`), signs in as the demo administrator
and then, on a fresh project, as the demo author, and runs two scans as each:

- the **baseline scan** follows the links from the start pages and judges the answers (headers, cookies, what they give away);
- the **API scan** asks every route of the OpenAPI document with real IDs, queries and bodies, and then tries every attack ZAP knows on
  every value: injection, reflected input, redirects, paths outside the folder and more.

It needs PostgreSQL, Redis and Java 17 or newer (`openjdk-21-jre-headless` on Ubuntu). The first run downloads the official Linux package of
ZAP, about 250 MB, at the version and SHA-256 pinned in `.github/scripts/zap-tools.sh`, into `HEADLA_ZAP_DIR` (default
`~/.cache/headla-zap`); there is no container. A run takes about an hour (62 minutes on a build server with 32 cores that had other
work too), so run it on a build server, not on a laptop. It cannot be pointed at another server: it attacks only the one it starts.

The findings go to `attack-scan/summary.md` in the target directory, and ZAP's full reports to `admin/` and `author/` beside it. The run
fails for:

- a finding of Medium or High risk that `.github/attack-scan-rules.txt` does not list;
- an answer with status 500, whatever ZAP thinks of it: the cause stands in `server.log` beside the reports;
- a scan that proves nothing: ZAP or the server ended early, a route was not asked, the person was signed out on the way, or too few routes
  answered them (the administrator has to reach 9 of 10 GET routes, the author half; `reached.txt` lists what each route answered).

For each finding, fix the fault with a test that would have found it. Only when the scanner is wrong, or the behaviour is meant, add a line to
the rules file: `<alert> <risk> <method> <path> # <reason>`. The line accepts that alert at that risk in that place only; end the path with
`?<parameter>` when the finding is about one parameter. The same goes for a
Low finding, which does not fail the run but is shown as `NOT LISTED` until somebody decides.

ZAP does not scan the pages of the admin as a browser does, because it reads no WebAssembly; the browser self-test covers them.

## What the workflow makes

- **Binaries.** One `headla` binary per platform, with the web admin embedded (the server's build script builds it), for
  Linux x86_64 and aarch64 (`*-unknown-linux-gnu`, built on Ubuntu 22.04, glibc 2.35 or newer), macOS aarch64 and x86_64,
  and Windows x86_64. Each is packed with `LICENSE.md`, `NOTICE` and `README.md`: `headla-<version>-<target>.tar.gz`, or
  `.zip` for Windows. The same input gives a byte-identical archive: every time in it, the gzip header's included, is the
  time of the release commit. The binary is the same in every build of a commit too: the workflow builds each one twice, from
  an empty target folder, and stops before anything is published when the two differ. On Windows the server's build script
  passes `/Brepro` to the linker, which would otherwise write the time of the link into `headla.exe`.
- **Container image.** `headla/headla:<version>` on Docker Hub (and `latest` when no released version is higher, so a patch on an older line leaves it alone), for
  linux/amd64 and linux/arm64. It holds the same Linux binary on a distroless Debian 12 base (no shell, no package
  manager), runs as an unprivileged user, and carries its own SBOM and build provenance as attestations.
  The workflow publishes it on the GitHub container registry as `ghcr.io/headla/headla`; the same image, with the same digest, is then copied
  to Docker Hub as `headla/headla`.
- **GitHub release.** Its notes are the version's section of `CHANGELOG.md` followed by the list of merged pull requests
  that GitHub generates. Its assets are the archives, `SHA256SUMS`, and two CycloneDX SBOMs made from `Cargo.lock`:
  `headla-<version>-sbom.cdx.json` (the server) and `headla-<version>-admin-sbom.cdx.json` (the web admin it embeds).
  The SBOMs carry the time of the release commit and no random serial number.
  The release is made as a draft, gets every asset, and is published only then.
  The same rule marks GitHub's latest release, and a pre-release is marked as one. Re-running the workflow (or pushing the
  tag again) after a failure finishes the draft that run left: it reuses it, uploads every asset again over the old ones and
  publishes it.

The toolchain is the one `rust-toolchain.toml` names; no workflow types another.
Every action and image the workflow uses is pinned to a commit SHA or a digest, and `.github/scripts/check-pins.sh`
checks `deploy/Dockerfile`, the BuildKit image and the scanner that makes the image's SBOM (`--attest type=sbom,generator=`)
too. Each job asks only for what it needs: `packages: write` for the job
that pushes the image, `contents: write` for the job that makes the release.

## Checking a download

    sha256sum --check --ignore-missing SHA256SUMS

## Running the image

The server listens on port 8800. Listening beyond the container needs HTTPS or a reverse proxy, as on any other machine
(see [connections.md](connections.md)): set `HEADLA_TLS_CERT` and `HEADLA_TLS_KEY`, or `HEADLA_TRUSTED_PROXIES` when a proxy
in front of it ends TLS. Without one of them the server refuses to start rather than serve passwords in plain text.

    docker run -p 8800:8800 \
      -e 'DATABASE_URL=postgres://headla@db:5432/headla?sslmode=verify-full' \
      -e HEADLA_TRUSTED_PROXIES=10.0.0.0/8 \
      -v headla-files:/var/lib/headla/files \
      headla/headla:1.2.0

Uploaded files are kept in `/var/lib/headla/files` (`HEADLA_FILES_DIR`); mount a volume there so they outlive the
container. `headla worker` runs only the background jobs: `docker run … headla/headla:1.2.0 worker`.

`docker stop` (SIGTERM) stops Headla in order, as Ctrl+C does. It takes no new connection, and the requests that are open get up to 10
seconds to finish ([connections.md](connections.md#stopping-the-server)). Then the jobs that are running get up to 30 seconds
([jobs.md](jobs.md)), and the log export up to 5 for its last pass. Docker kills a container after 10, so give it more time:
`docker stop --time 50 <container>`, or `stop_grace_period: 50s` in a Compose file. A container that is still starting stops too: a
migration that is cut is rolled back and runs again at the next start, and demo content is completed and its logins shown first.
