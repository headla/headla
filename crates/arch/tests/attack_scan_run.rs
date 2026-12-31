//! A whole run of the attack scan (issue #501, `.github/scripts/attack_scan.py run`) with stand-ins for the server and for ZAP: both
//! scans run as both persons on a server of their own, a finding, a ZAP that fails and a server that dies each fail the run, and
//! nothing is left running after any of them.
//!
//! The closest test is `attack_scan.rs`, which judges reports already written; it cannot be extended, because it starts no
//! process, and this one needs stand-ins for the two programs.
use headla_arch::source_scan::root;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Stands in for the server: notes its process and its commands, and answers every request with one object that has all the
/// members the scan reads. `/quit` ends it, and `/broken` writes the log line of an answer with status 500. The person that `refused.txt`
/// names may not read the one route of its document.
const SERVER: &str = r#"#!/usr/bin/env python3
import json, os, socket, sys, threading, time
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
here = Path(__file__).parent
with open(here / "calls.txt", "a") as calls:
    print(" ".join(sys.argv[1:3]), os.environ["DATABASE_URL"], os.environ["DB_SCHEMA"], file=calls)
if sys.argv[1] == "db":
    sys.exit(0)
for name, text in (("pids", os.getpid()), ("ports", sys.argv[3])):
    with open(here / f"{name}.txt", "a") as out:
        print(text, file=out)
def can_bind(probe, port):
    try: return probe.bind(("127.0.0.1", port)) is None
    except OSError: return False
with open(here / "held.txt", "a") as held, socket.socket() as probe:  # only Linux lets the scan keep the port
    print("free" if sys.platform == "linux" and can_bind(probe, int(sys.argv[3])) else "held", file=held)
SPEC = {"openapi": "3.1.0", "paths": {"/users/{id}": {"get": {"parameters": [{"name": "id", "in": "path"}]}}}}
class Answer(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/quit":
            os._exit(3)
        if self.path == "/broken":
            print('ERROR headla_api: server error request=1 cause="row 17 is broken"', flush=True)
        sent = self.rfile.read(int(self.headers.get("Content-Length") or 0)).decode()
        role = "admin" if "admin@example.com" in sent else "author"
        data = {"id": 7, "name": "x", "access_token": role, "refresh_token": "r"}
        if self.command == "GET" and self.path.endswith(("/collections", "/sessions")):
            data = [{"id": 7, "collection": "x"}]
        text = json.dumps(SPEC if self.path == "/server/openapi" else {"data": data}).encode()
        refused = self.path == "/users/7" and self.headers["Authorization"] == "Bearer " + (here / "refused.txt").read_text()
        self.send_response(403 if refused else 200)
        self.send_header("Content-Length", str(len(text)))
        self.end_headers()
        self.wfile.write(text)
    do_POST = do_GET
    def log_message(self, *_):
        pass
web = HTTPServer(("127.0.0.1", int(sys.argv[3])), Answer)
if "lost" in (here / "zap.txt").read_text():  # answers, then ends: its port was taken
    threading.Thread(target=web.serve_forever, daemon=True).start(); time.sleep(1); sys.exit(1)
print("Press Ctrl+C to stop.", flush=True); web.serve_forever()
"#;

/// Stands in for ZAP: starts a process of its own, then does what `zap.txt` says and writes the planted report beside the plan.
const ZAP: &str = r#"#!/bin/sh
here=$(dirname "$0")
for plan in "$@"; do :; done
sleep 300 &
echo $! >> "$here/pids.txt"
echo "$plan" >> "$here/plans.txt"
. "$here/zap.txt"
cp "$here/planted.json" "$(dirname "$plan")/report.json"
"#;

/// A finished run: if it passed, what it said, its folder.
struct Ran {
    ok: bool,
    said: String,
    dir: PathBuf,
}

impl Ran {
    fn text(&self, file: &str) -> String {
        fs::read_to_string(self.dir.join(file)).unwrap_or_default()
    }

    /// The processes the stand-ins noted that still run.
    fn alive(&self) -> Vec<String> {
        let pids = self.text("pids.txt");
        assert!(!pids.is_empty(), "nothing was started: {}", self.said);
        let runs = |pid: &&str| {
            let out = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
            let stat = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
            stat.is_ok_and(|s| !s.is_empty() && !s.starts_with('Z'))
        };
        pids.lines().filter(runs).map(str::to_string).collect()
    }
}

fn executable(path: &Path, text: &str) {
    assert!(fs::write(path, text).is_ok());
    let made = Command::new("chmod").arg("+x").arg(path).status();
    assert!(made.is_ok_and(|s| s.success()), "chmod is needed");
}

/// Runs the scan with a ZAP that does `zap` (shell) and finds an alert of `risk` (0 to 3).
fn run(name: &str, zap: &str, risk: u8) -> Ran {
    run_refusing(name, zap, risk, "nobody")
}

/// [`run`] on a server that refuses the person `refused` the routes.
fn run_refusing(name: &str, zap: &str, risk: u8, refused: &str) -> Ran {
    let dir = std::env::temp_dir().join(format!("attack-run-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    assert!(fs::create_dir_all(&dir).is_ok());
    executable(&dir.join("server"), SERVER);
    executable(&dir.join("zap.sh"), ZAP);
    let report = format!(
        r#"{{"site": [{{"alerts": [{{"alertRef": "1", "riskcode": "{risk}", "name": "Planted",
            "instances": [{{"method": "GET", "uri": "http://127.0.0.1/x"}}]}}]}}]}}"#
    );
    assert!(fs::write(dir.join("planted.json"), report).is_ok());
    assert!(fs::write(dir.join("zap.txt"), zap).is_ok());
    assert!(fs::write(dir.join("refused.txt"), refused).is_ok());
    let out = Command::new("python3")
        .arg("-I")
        .arg(root().join(".github/scripts/attack_scan.py"))
        .arg("run")
        .args([&dir, &dir.join("server"), &dir.join("out")])
        .env("DATABASE_URL", "postgres://me@db:5432/mine")
        .output()
        .unwrap_or_else(|e| panic!("python3 is needed for the attack scan: {e}"));
    let said = [out.stdout, out.stderr].concat();
    Ran {
        ok: out.status.success(),
        said: String::from_utf8_lossy(&said).into_owned(),
        dir,
    }
}

/// The jobs of the plan ZAP got for `scan` (`admin/api`), after a check of what every plan needs: the server on `port` alone is in reach,
/// a step that fails ends the scan, and the first job signs the requests in as the person.
fn jobs(ran: &Ran, scan: &str, port: &str) -> Vec<Value> {
    let plan: Value = serde_json::from_str(&ran.text(&format!("out/{scan}/plan.yaml")))
        .unwrap_or_else(|e| panic!("{scan}: {e}"));
    let contexts = &plan["env"]["contexts"];
    assert_eq!(contexts.as_array().map(Vec::len), Some(1), "{scan}");
    let reach = [&contexts[0]["urls"], &contexts[0]["includePaths"]];
    let address = json!([format!("http://127.0.0.1:{port}")]);
    let below = json!([format!(r"http://127\.0\.0\.1:{port}/.*")]);
    assert_eq!(reach, [&address, &below], "{scan}");
    assert_eq!(plan["env"]["parameters"]["failOnError"], true, "{scan}");
    let jobs = plan["jobs"].as_array().cloned().unwrap_or_default();
    let script = &jobs[0]["parameters"];
    let kind = [&jobs[0]["type"], &script["action"], &script["type"]];
    assert_eq!(kind, ["script", "add", "httpsender"], "{scan}");
    let source = script["source"].as_str().unwrap_or_default();
    assert!(
        source.ends_with(&format!("/out/{scan}/token.js")),
        "{source}"
    );
    let person = scan.split('/').next().unwrap_or_default();
    let signs_in = ran.text(&format!("out/{scan}/token.js"));
    assert!(signs_in.contains(&format!("/{person}/token\"")), "{scan}");
    jobs
}

/// The parameters and the tests of the jobs of one `kind`, in order.
fn of_kind<'a>(jobs: &'a [Value], kind: &str) -> Vec<(&'a Value, &'a Value)> {
    let these = jobs.iter().filter(|j| j["type"] == kind);
    these.map(|j| (&j["parameters"], &j["tests"])).collect()
}

/// The test of a job that fails the scan when it found fewer than `least` addresses.
fn finds(statistic: &str, least: usize) -> Value {
    json!([{"type": "stats", "statistic": statistic, "operator": ">=", "value": least, "onFail": "error"}])
}

/// What each of the two scans of `person` does: the baseline follows the links from the admin, and the API scan reads every document and
/// then attacks. A scan without these jobs finds nothing, and would pass.
fn attacks(ran: &Ran, person: &str, port: &str) {
    let baseline = jobs(ran, &format!("{person}/baseline"), port);
    let start = json!({"url": format!("http://127.0.0.1:{port}/admin/")});
    let links = finds("automation.spider.urls.added", 5);
    assert_eq!(of_kind(&baseline, "spider"), [(&start, &links)], "{person}");

    let api = jobs(ran, &format!("{person}/api"), port);
    let read = of_kind(&api, "openapi");
    assert!(!read.is_empty(), "{person}: no document is read");
    for (number, (from, tests)) in read.iter().enumerate() {
        let file = format!("out/{person}/openapi-{}.json", number + 1);
        assert_eq!(
            from["apiFile"],
            json!(ran.dir.canonicalize().unwrap_or_default().join(&file))
        );
        let document: Value = serde_json::from_str(&ran.text(&file)).unwrap_or_default();
        let paths = document["paths"].as_object().into_iter().flatten();
        let routes = paths
            .filter_map(|(_, methods)| methods.as_object())
            .map(|m| m.len())
            .sum();
        assert_eq!(**tests, finds("openapi.urls.added", routes), "{file}");
    }
    let next = format!("out/{person}/openapi-{}.json", read.len() + 1);
    assert!(!ran.dir.join(&next).exists(), "{next} is not read");
    let place = |kind: &str| api.iter().rposition(|j| j["type"] == kind);
    assert!(place("activeScan") > place("openapi"), "{person}: {api:?}");
    let attack = api.iter().find(|j| j["type"] == "activeScan");
    let rules = attack.map(|j| &j["policyDefinition"]);
    let every_rule = json!({"defaultStrength": "medium", "defaultThreshold": "medium"});
    assert_eq!(rules, Some(&every_rule), "{person}");
}

#[test]
fn both_scans_run_as_both_persons_each_on_a_fresh_database_of_the_scan() {
    let ran = run("passes", "", 1);
    assert!(
        ran.ok && ran.said.contains("ATTACK_SCAN_OK"),
        "{}",
        ran.said
    );
    let plans = ran.text("plans.txt");
    let scans: Vec<&str> = plans
        .lines()
        .filter_map(|p| p.split("/out/").nth(1))
        .collect();
    assert_eq!(
        scans,
        [
            "admin/baseline/plan.yaml",
            "admin/api/plan.yaml",
            "author/baseline/plan.yaml",
            "author/api/plan.yaml"
        ]
    );
    let scanned = "postgres://me@db:5432/mine_attack_scan mine_attack_scan";
    let person = format!("db reset {scanned}\nserve --port {scanned}\n");
    assert_eq!(ran.text("calls.txt"), person.repeat(2));
    assert!(ran.text("out/summary.md").contains("Planted"));
    let ports = ran.text("ports.txt");
    let ports: Vec<&str> = ports.lines().collect();
    assert_eq!(ports.len(), 2, "{ports:?}");
    assert_eq!(ran.text("held.txt"), "held\nheld\n", "port not held");
    for (person, port) in ["admin", "author"].into_iter().zip(ports) {
        attacks(&ran, person, port);
    }
    assert!(ran.alive().is_empty(), "still running: {:?}", ran.alive());
}

#[test]
fn a_finding_fails_the_run_and_everything_is_stopped() {
    let ran = run("finding", "", 2);
    assert!(!ran.ok && ran.said.contains("NOT LISTED"), "{}", ran.said);
    assert!(ran.alive().is_empty(), "still running: {:?}", ran.alive());
}

#[test]
fn a_person_who_is_refused_the_routes_fails_the_run_before_the_scan_of_that_person() {
    for (who, scans) in [("admin", 0), ("author", 2)] {
        let ran = run_refusing(&format!("refuses-{who}"), "", 0, who);
        let why = format!("the {who} reaches only 0 of 1 GET routes");
        assert!(!ran.ok && ran.said.contains(&why), "{who}: {}", ran.said);
        assert!(ran.said.contains("ATTACK_SCAN_FAILED"), "{}", ran.said);
        assert_eq!(ran.text("plans.txt").lines().count(), scans, "{who}");
        assert!(ran.alive().is_empty(), "{who}: {:?}", ran.alive());
    }
}

/// Shell for ZAP's stand-in: ask the server the plan names for `path`.
fn ask(path: &str) -> String {
    let find =
        r#"port=$(tr -cd '0-9:\n' < "$plan" | grep -oE '127001:[0-9]+' | head -n 1 | cut -d: -f2)"#;
    format!("{find}\npython3 -c \"import urllib.request as u; u.urlopen('http://127.0.0.1:$port{path}')\" 2>/dev/null\n")
}

#[test]
fn an_answer_with_status_500_fails_the_run() {
    let ran = run("broken", &ask("/broken"), 0);
    let line =
        "The server answered the author with an error of its own, 2 times: \"row N is broken\"";
    assert!(!ran.ok && ran.said.contains(line), "{}", ran.said);
    assert!(ran.text("out/summary.md").contains(line), "in the summary");
    assert!(ran.alive().is_empty(), "still running: {:?}", ran.alive());
}

#[test]
fn a_scan_that_did_not_run_to_its_end_fails_and_everything_is_stopped() {
    let quit = ask("/quit");
    for (name, zap, why) in [
        ("fails", "exit 1", "ZAP ended with exit code 1"),
        ("silent", "exit 0", "ZAP wrote no report"),
        ("server-dies", &quit, "the server no longer answers"),
        ("port-lost", "# lost", "the server did not start"),
    ] {
        let ran = run(name, zap, 0);
        assert!(!ran.ok && ran.said.contains(why), "{name}: {}", ran.said);
        assert!(
            ran.said.contains("ATTACK_SCAN_FAILED"),
            "{name}: {}",
            ran.said
        );
        assert!(ran.alive().is_empty(), "{name}: {:?}", ran.alive());
    }
}
