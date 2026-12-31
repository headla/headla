//! A test run a second time in a process of its own, for what belongs to a whole process (its umask, its limits): changed in the test
//! itself it would change under every test that runs beside it.

use std::process::Command;

/// Run the test `name` (its whole path in the test program that is running) again, in a process that a shell prepared with `setup`
/// (`umask 000`). Fails the calling test when that run fails or knows no such test; answers what the run printed.
pub fn passes_again(name: &str, setup: &str) -> String {
    let program = std::env::current_exe().unwrap_or_else(|e| panic!("this test program: {e}"));
    let out = Command::new("sh")
        .arg("-c")
        .arg(format!("{setup} && exec \"$0\" --exact \"$1\" --nocapture"))
        .arg(program)
        .arg(name)
        .output()
        .unwrap_or_else(|e| panic!("sh: {e}"));
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success() && said.contains("1 passed"),
        "{name} after `{setup}`:\n{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_the_file_limit() {
        let limit = Command::new("sh").args(["-c", "ulimit -f"]).output();
        println!(
            "limit {}",
            String::from_utf8_lossy(&limit.unwrap().stdout).trim()
        );
    }

    #[test]
    fn the_second_run_has_what_the_shell_set() {
        let said = passes_again("again::tests::prints_the_file_limit", "ulimit -f 64");
        assert!(said.contains("limit 64"), "{said}");
    }

    #[test]
    #[should_panic(expected = "0 passed")]
    fn a_name_no_test_has_is_a_failure() {
        passes_again("again::tests::no_such_test", "true");
    }
}
