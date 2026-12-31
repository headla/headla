"""The server an attack scan attacks, and the person it is signed in as (issue #501): a release build on a free port of 127.0.0.1, with
a database of its own that is made again for each scan, and never another server."""
import json
import os
import re
import secrets
import signal
import socket
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from contextlib import contextmanager
from urllib.parse import urlsplit, urlunsplit

from attack_scan_rules import ScanError

DEFAULT_DATABASE_URL = "postgres://postgres@localhost:5432/headla"
# The access token lives 15 minutes.
RENEW_SECONDS = 300
START_SECONDS = 120
# What `headla serve` prints once it listens.
LISTENING = "Press Ctrl+C to stop."


def database_url(url):
    """The address `url` with the database of the scan in place of its own."""
    parts = urlsplit(url)
    return urlunsplit(parts._replace(path=f"{parts.path}_attack_scan"))


def environment(folder, port, password):
    """What the scanned server reads: only what the scan sets, so no setting of the shell it runs in reaches it. The limits on requests
    are off, or most of the scan would only meet `429`; email stays in the folder; the loopback address counts as a proxy, so
    each request can name the address it comes from: the limits of the sign-in routes count for an address and lock neither the scan nor
    the renewal of its session."""
    kept = {key: os.environ[key] for key in ("PATH", "HOME", "REDIS_URL", "DATABASE_CA_FILE") if key in os.environ}
    url = database_url(os.environ.get("DATABASE_URL", DEFAULT_DATABASE_URL))
    # The schema is also the prefix of the cache, so it is named after the database: two scans that share a Redis stay apart.
    schema = re.sub(r"\W", "_", urlsplit(url).path[1:]).lower()[-63:]
    return {**kept, "DATABASE_URL": url, "DB_SCHEMA": schema, "HEADLA_DEV": "1", "HEADLA_DEMO_PASSWORD": password, "HEADLA_MAIL": "log",
            "HEADLA_MAIL_DIR": str(folder / "mail"), "HEADLA_FILES_DIR": str(folder / "files"),
            "HEADLA_RATE_LIMIT": "0", "HEADLA_RATE_LIMIT_WRITES": "0", "HEADLA_TRUSTED_PROXIES": "127.0.0.1",
            "HEADLA_PUBLIC_URL": f"http://127.0.0.1:{port}"}


def own_errors(folder):
    """The causes of the answers with status 500 in the log of the server, each once with how often it came. A refusal is the right answer
    to an attack; an error of the server itself is a fault, also where ZAP does not see it."""
    causes = {}
    for line in (folder / "server.log").read_text(errors="replace").splitlines():
        if " server error " in line and "cause=" in line:
            cause = re.sub(r"\d+", "N", line.split("cause=", 1)[1])
            causes[cause] = causes.get(cause, 0) + 1
    return [f"{count} times: {cause}" for cause, count in sorted(causes.items())]


def stop(process):
    """Stop `process` and everything it started (it leads a session of its own)."""
    for number in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(process.pid, number)
        except ProcessLookupError:
            break
        try:
            process.wait(10)
        except subprocess.TimeoutExpired:
            continue
    process.wait()


def request(base, method, path, token=None, body=None, address=None, kind="application/json"):
    """(status, the JSON of the answer or None) of one request; a body of bytes is sent as it is, as `kind`."""
    headers = {"Content-Type": kind, "User-Agent": "headla-attack-scan"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    if address:
        headers["X-Forwarded-For"] = address
    data = body if body is None or isinstance(body, bytes) else json.dumps(body).encode()
    ask = urllib.request.Request(base + path, data=data, method=method, headers=headers)
    try:
        with urllib.request.build_opener(NoRedirect).open(ask, timeout=60) as answer:
            status, text = answer.status, answer.read()
    except urllib.error.HTTPError as refused:
        status, text = refused.code, refused.read()
    try:
        return status, json.loads(text)
    except ValueError:
        return status, None


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """An answer that sends the caller elsewhere is the answer."""

    def redirect_request(self, *_):
        return None


@contextmanager
def server(binary, folder):
    """A fresh demo project served by `binary`: (its address, the password of the demo logins)."""
    # On Linux the port stays bound (not listening, so the server can still take it: two sockets that both set SO_REUSEADDR can bind
    # one address there) until the server answers: a port that is chosen and released lets the server of another run take it, answer
    # the start check, and end. macOS refuses the second bind (EADDRINUSE) unless both set SO_REUSEPORT, so there the port is released
    # at once; `wait_for` then also waits for the line that only a server that holds its port prints.
    # The `with` closes the socket when any step of the start fails.
    with socket.socket() as held:
        held.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        held.bind(("127.0.0.1", 0))
        port = held.getsockname()[1]
        if not sys.platform.startswith("linux"):
            held.close()
        password = secrets.token_urlsafe(24)
        running = start(binary, folder, port, password)
        try:
            base = f"http://127.0.0.1:{port}"
            wait_for(running, base, folder / "server.log")
            held.close()
            yield base, password
            if running.poll() is not None:
                raise ScanError(f"the server ended during the scan (exit code {running.returncode}); see {folder / 'server.log'}")
        finally:
            stop(running)


def start(binary, folder, port, password):
    """Make the demo project and start its server; the process."""
    env = environment(folder, port, password)
    with open(folder / "server.log", "wb") as log:
        reset = subprocess.run([binary, "db", "reset", "--demo"], env=env, stdout=subprocess.DEVNULL, stderr=log, check=False)
        if reset.returncode != 0:
            raise ScanError(f"the database of the scan could not be made; see {folder / 'server.log'}")
        # Without workers: a webhook or an email the scan makes never leaves the machine.
        return subprocess.Popen([binary, "serve", "--port", str(port), "--no-workers"], env=env, stdout=log, stderr=log,
                                start_new_session=True)


def wait_for(running, base, log):
    """Return when the server that `running` started answers and says it listens: an answer alone may come from another server."""
    end = time.monotonic() + START_SECONDS
    while time.monotonic() < end and running.poll() is None:
        try:
            if request(base, "GET", "/server/ping")[0] == 200 and LISTENING in log.read_text(errors="replace"):
                return
            time.sleep(0.2)
        except OSError:
            time.sleep(0.2)
    raise ScanError("the server did not start")


class Person:
    """A signed-in demo person whose access token stays valid: `token` is the current one, `file` (when given) always holds it."""

    def __init__(self, base, role, password, file=None):
        self.base, self.file, self.renewals = base, file, 0
        self.login = {"email": f"{role}@example.com", "password": password}
        # An address for documentation (RFC 5737), and none that attack_scan_token.js gives to ZAP.
        self.address = f"203.0.113.{secrets.randbelow(250) + 1}"
        self.keep("/auth/login", self.login)
        self.ended = threading.Event()
        self.renewer = threading.Thread(target=self.renew, daemon=True)

    def keep(self, path, body):
        status, answer = request(self.base, "POST", path, body=body, address=self.address)
        if status != 200:
            raise ScanError(f"{path} answered {status} for {self.login['email']}")
        self.token, self.refresh = answer["data"]["access_token"], answer["data"]["refresh_token"]
        if self.file:
            fresh = self.file.with_suffix(".new")
            fresh.touch(mode=0o600)
            fresh.write_text(self.token)
            fresh.replace(self.file)

    def renew(self):
        while not self.ended.wait(RENEW_SECONDS):
            try:
                self.keep("/auth/refresh", {"refresh_token": self.refresh})
                self.renewals += 1
            except (ScanError, OSError) as fault:
                print(f"attack scan: the session was not renewed: {fault}", flush=True)

    def __enter__(self):
        self.renewer.start()
        return self

    def __exit__(self, *_):
        self.ended.set()

    def ask(self, method, path, body=None, kind="application/json"):
        return request(self.base, method, path, self.token, body, self.address, kind)

    def visit(self, method, path, body):
        """Ask as somebody who is not signed in, from the address of this person."""
        return request(self.base, method, path, None, body, self.address)

    def check(self):
        """Fail unless the person is still signed in: a scan that lost its session tested only what a visitor reaches."""
        try:
            status, _ = self.ask("GET", "/users/me")
        except OSError as gone:
            raise ScanError(f"the server no longer answers after the scan: {gone}") from gone
        if status != 200:
            raise ScanError(f"{self.login['email']} was signed out during the scan (/users/me answered {status})")
