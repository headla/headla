# The container image of a release (issue #7), built by .github/workflows/release.yml for linux/amd64 and linux/arm64.
# Nothing is compiled here: the build context holds the release binary of each platform (linux-amd64/, linux-arm64/), the same
# binary as the release archive, with the web admin embedded. The base has the C library, CA certificates and time zones, no shell.
# The base is pinned by digest (.github/scripts/check-pins.sh); the binaries are built on Ubuntu 22.04 (glibc 2.35), which this
# Debian 12 base (glibc 2.36) runs.
FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f

ARG TARGETARCH
COPY linux-${TARGETARCH}/headla /headla
COPY linux-${TARGETARCH}/LICENSE.md linux-${TARGETARCH}/NOTICE /usr/share/doc/headla/

# An unprivileged user (uid 65532). Uploaded files go to a folder it owns, so a volume mounted there starts with that owner,
# and that no other account can open.
# The folder comes from the build context (an empty `headla-files/`), as the base has no shell to make it.
COPY --chown=nonroot:nonroot --chmod=700 headla-files /var/lib/headla/files
USER nonroot
WORKDIR /var/lib/headla
ENV HEADLA_FILES_DIR=/var/lib/headla/files

# Listening beyond the container needs HTTPS (HEADLA_TLS_CERT and HEADLA_TLS_KEY) or a reverse proxy in front
# (HEADLA_TRUSTED_PROXIES); the server refuses to start in plain text otherwise. See docs/releases.md.
EXPOSE 8800
ENTRYPOINT ["/headla"]
CMD ["serve", "--host", "0.0.0.0", "--port", "8800"]
