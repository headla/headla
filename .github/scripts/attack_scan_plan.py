"""How ZAP runs one scan (issue #501): a plan of its automation framework, and the run of it. The plan is JSON, which is YAML too."""
import json
import re
import subprocess
from pathlib import Path

from attack_scan_rules import ScanError
from attack_scan_server import stop

HERE = Path(__file__).resolve().parent
REPORT = "report.json"
# A scan takes minutes; one that is still running after this many seconds hangs.
LONGEST = 3 * 3600
THREADS = 8
# Headla keeps its data in PostgreSQL only: the rules for other databases find nothing and take a third of the time.
OTHER_DATABASES = ["CouchDB", "Firebird", "HypersonicSQL", "IBM DB2", "MariaDB", "Microsoft Access", "Microsoft SQL Server", "MongoDB",
                   "MySQL", "Oracle", "SAP MaxDB", "SQLite", "Sybase"]


def job(kind, tests=(), **parameters):
    return {"type": kind, "parameters": parameters, "tests": [
        {"type": "stats", "statistic": name, "operator": ">=", "value": least, "onFail": "error"} for name, least in tests]}


def baseline(base, login):
    """The baseline scan: follow every link from the start pages, and judge what comes back. A browser's sign-in is asked too, because
    it is the answer that sets the session cookie."""
    sign_in = job("requestor")
    del sign_in["tests"]
    sign_in["requests"] = [{"url": f"{base}/auth/login", "method": "POST", "data": json.dumps({**login, "session": "cookie"}),
                            "headers": ["Content-Type:application/json", "X-Headla-Csrf:1"], "responseCode": 200}]
    return [sign_in, job("spider", [("automation.spider.urls.added", 5)], url=f"{base}/admin/")]


def api(documents):
    """The API scan: every route of the OpenAPI `documents` (file, number of its routes), then every active rule on every value they
    take."""
    imports = [job("openapi", [("openapi.urls.added", routes)], apiFile=str(file)) for file, routes in documents]
    return [*imports, job("passiveScan-wait"),
            {"type": "activeScan", "parameters": {"threadPerHost": THREADS},
             "policyDefinition": {"defaultStrength": "medium", "defaultThreshold": "medium"}}]


def plan(base, folder, token, jobs):
    """The whole plan of one scan: only the server at `base` is in reach, and the person of the file `token` is signed in."""
    script = (HERE / "attack_scan_token.js").read_text().replace("TOKEN_FILE", str(token))
    (folder / "token.js").write_text(script)
    signed_in = {"type": "script", "parameters": {"action": "add", "type": "httpsender", "engine": "Graal.js",
                                                  "name": "token", "source": str(folder / "token.js")}}
    context = {"name": "headla", "urls": [base], "includePaths": [f"{re.escape(base)}/.*"],
               "technology": {"exclude": OTHER_DATABASES}}
    return {"env": {"contexts": [context], "parameters": {"failOnError": True, "progressToStdout": True}},
            "jobs": [signed_in, job("passiveScan-config", scanOnlyInScope=True), *jobs, job("passiveScan-wait"),
                     job("report", template="traditional-json", reportDir=str(folder), reportFile=REPORT),
                     job("report", template="traditional-html", reportDir=str(folder), reportFile="report.html")]}


def run(zap, folder, content):
    """Run the plan `content` with the ZAP in `zap`; the text of its report. ZAP keeps its files in `folder` and asks nobody else
    anything (`-silent`)."""
    (folder / "plan.yaml").write_text(json.dumps(content, indent=1))
    command = [str(Path(zap) / "zap.sh"), "-Xmx2g", "-cmd", "-silent", "-dir", str(folder / "zap"), "-autorun", str(folder / "plan.yaml")]
    with open(folder / "zap.log", "wb") as log:
        process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
        try:
            code = process.wait(LONGEST)
        except subprocess.TimeoutExpired as slow:
            raise ScanError(f"ZAP did not end within {LONGEST // 3600} hours; see {folder / 'zap.log'}") from slow
        finally:
            stop(process)
    if code != 0:
        raise ScanError(f"ZAP ended with exit code {code}; see {folder / 'zap.log'}")
    try:
        return (folder / REPORT).read_text()
    except OSError as missing:
        raise ScanError(f"ZAP wrote no report; see {folder / 'zap.log'}") from missing
