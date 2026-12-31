//! A start of the attack scan's server that fails leaves no socket open (`.github/scripts/attack_scan_server.py`).

use headla_arch::source_scan::root;
use std::process::Command;

/// Starts the server with a program that fails at each step, as on Linux, where the port stays held. `made` keeps every socket, so a
/// socket that only the garbage collector would close still counts as open.
const STARTS: &str = r#"
import socket, sys, tempfile
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import attack_scan_server
made = []
class Noted(socket.socket):
    def __init__(self, *args, **more):
        super().__init__(*args, **more)
        made.append(self)
socket.socket = Noted
sys.platform = "linux"
folder = Path(tempfile.mkdtemp())
for name, program, place in (
    ("the reset fails", "false", folder),
    ("the server ends", "true", folder),
    ("no such program", str(folder / "none"), folder),
    ("no such folder", "true", folder / "none"),
):
    made.clear()
    said = "it started"
    try:
        with attack_scan_server.server(program, place):
            pass
    except Exception as error:
        said = type(error).__name__
    print(f"{name}: {said}, {len(made) > 0 and made[0].fileno() == -1}")
"#;

#[test]
fn a_start_that_fails_closes_the_socket_that_holds_the_port() {
    let out = Command::new("python3")
        .args(["-I", "-B", "-c", STARTS])
        .arg(root().join(".github/scripts"))
        .output()
        .unwrap_or_else(|e| panic!("python3 is needed for the attack scan: {e}"));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "the reset fails: ScanError, True\n\
         the server ends: ScanError, True\n\
         no such program: FileNotFoundError, True\n\
         no such folder: FileNotFoundError, True\n",
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
