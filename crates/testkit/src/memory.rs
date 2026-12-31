//! The most memory a test program held (issue #1072), read from Linux; another system does not say it. It counts every byte of the process,
//! so a test that uses it is the only one of its program.

/// A line of what Linux says about this process, in MB; None on another system.
fn megabytes(name: &str) -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with(name))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib / 1024)
}

/// The memory held when the watch started.
#[derive(Debug)]
pub struct Watch(Option<u64>);

impl Watch {
    /// Start to watch: Linux forgets the most the process held so far when it is asked to.
    pub fn start() -> Watch {
        let _ = std::fs::write("/proc/self/clear_refs", "5");
        Watch(megabytes("VmRSS:"))
    }

    /// The most the process held since the start, above what it held then, in MB; None on another system than Linux.
    pub fn took(&self) -> Option<u64> {
        Some(megabytes("VmHWM:")?.saturating_sub(self.0?))
    }
}
