//! The check of `docs/security/operating.md` for the database account of a running Headla, carried out while the account has a session.

use super::machine::Machine;

/// The one line that `check` prints while `user` has a session, which this function starts and ends. The error is all that was printed:
/// why the session never came, or the lines of the check and, after each `RETRY`, the sessions that were there.
///
/// The session may start late on a busy server: it gets 100 seconds, and less when its `psql` ends before that. The check is then
/// repeated until it prints one line. `psql` and Headla do not wait for the server process of their connection to end, so sessions from
/// before can still show for a moment: a probe is one of `postgres`, and a Headla that has stopped leaves some of `headla` with the
/// address 127.0.0.1. A worker of autovacuum has no user in `pg_stat_activity`, and the check leaves it out.
pub fn account_line(machine: &Machine, check: &str, user: &str) -> Result<String, String> {
    let said = machine.run(&format!(
        "probe() {{ docker exec db psql -U postgres -d headla -Atc \"$1\"; }}
docker exec db psql -U {user} -d headla -c 'SELECT pg_sleep(150)' > session.txt 2>&1 &
seen=no
for i in $(seq 500); do
  [ \"$(probe \"SELECT count(*) FROM pg_stat_activity WHERE usename = '{user}' AND query LIKE '%pg_sleep(150)%' AND datname = current_database() AND pid <> pg_backend_pid()\")\" = 1 ] && seen=yes && break
  kill -0 $! 2>/dev/null || break
  sleep 0.2
done
[ $seen = yes ] || {{ echo 'SESSION NEVER SEEN'; cat session.txt; kill $! 2>/dev/null || true; exit 0; }}
for i in $(seq 100); do
  found=$({check})
  [ \"$(echo \"$found\" | grep -c '| [tf] ')\" = 1 ] && break
  echo \"RETRY $(probe \"SELECT string_agg(concat_ws(' ', usename, backend_type, client_addr, state), ', ') FROM pg_stat_activity WHERE datname = current_database() AND pid <> pg_backend_pid()\")\"
  sleep 0.2
done
echo \"$found\"
kill $! 2>/dev/null || true"
    ));
    let mut lines = said
        .lines()
        .filter(|l| l.contains("| t ") || l.contains("| f "));
    match (lines.next(), lines.next()) {
        (Some(line), None) => Ok(line.to_string()),
        _ => Err(said),
    }
}
