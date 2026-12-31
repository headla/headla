//! The two files that the part "The container image" of `docs/install.md` makes, `.env` and `compose.yaml`, written by the commands of the
//! page itself. No container runs in these tests: each one starts the program of a service with what the file gives it.

pub mod machine;
pub mod sessions;

use headla_testroot::stand_in;
use std::fs;
use std::path::{Path, PathBuf};

/// The text of a page of the repository.
pub fn page(name: &str) -> String {
    let root = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::read_to_string(root.join(name)).unwrap()
}

/// The lines under the line `head` of `text` that are indented deeper than it, without that indent.
pub fn under(text: &str, head: &str) -> String {
    let indent = head.len() - head.trim_start().len();
    let mut lines = text.lines().skip_while(|line| *line != head);
    assert!(lines.next().is_some(), "no line {head:?} in {text}");
    let deeper = |line: &&str| line.is_empty() || line.len() - line.trim_start().len() > indent;
    let block: Vec<&str> = lines.take_while(deeper).collect();
    let step = |line: &&&str| !line.is_empty();
    let first = block.iter().find(step).copied().unwrap_or_default();
    let cut = first.len() - first.trim_start().len();
    let cut_lines = block.iter().map(|line| line.get(cut..).unwrap_or_default());
    cut_lines.collect::<Vec<_>>().join("\n")
}

/// The first shell example with `part` in it, in the text of `page` from the heading `heading` to the next heading.
pub fn example(page: &str, heading: &str, part: &str) -> String {
    let (_, text) = page
        .split_once(&format!("\n{heading}\n"))
        .unwrap_or_else(|| panic!("no heading {heading:?}"));
    let text = text.split("\n#").next().unwrap_or_default();
    let mut blocks = text.split("```sh\n").skip(1);
    let block = blocks.find_map(|b| b.split("```").next().filter(|b| b.contains(part)));
    let block = block.unwrap_or_else(|| panic!("no example with {part:?} under {heading:?}"));
    let indent = block.len() - block.trim_start().len();
    let lines = block.lines().map(|l| l.get(indent..).unwrap_or_default());
    lines.collect::<Vec<_>>().join("\n")
}

/// The folder with the two files. The caller removes it.
pub struct Files(PathBuf);

impl Files {
    /// Carry out the example of the page that writes the files, in the folder `headla` of `dir`. `sudo` is a stand-in.
    pub fn written_in(dir: &Path) -> Self {
        stand_in::program(dir, "sudo", "exec \"$@\"").unwrap();
        let folder = dir.join("headla");
        let install = page("docs/install.md");
        let commands = example(&install, "## The container image", "compose.yaml")
            .replace("/opt/headla", &folder.to_string_lossy());
        let commands = format!("set -e\nUSER=$(id -un)\n{commands}");
        assert!(stand_in::shell(dir, &commands).status().unwrap().success());
        Self(folder)
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap()
    }

    /// The lines of the service `name`, with the values of `.env` in them, as Compose reads them.
    pub fn service(&self, name: &str) -> String {
        let mut service = under(&self.read("compose.yaml"), &format!("  {name}:"));
        for (variable, value) in self.read(".env").lines().filter_map(|l| l.split_once('=')) {
            assert!(value.len() >= 48, "{variable} is not a long random value");
            service = service.replace(&format!("${{{variable}}}"), value);
        }
        assert!(!service.contains("${"), "a value `.env` lacks: {service}");
        service
    }

    /// The variables of the service `name`.
    pub fn variables(&self, name: &str) -> Vec<(String, String)> {
        let lines = under(&self.service(name), "environment:");
        let pairs = lines.lines().filter_map(|l| l.split_once(": "));
        pairs.map(|(n, v)| (n.to_string(), v.to_string())).collect()
    }

    /// The value of one variable of the service `name`.
    pub fn variable(&self, name: &str, variable: &str) -> String {
        let mut all = self.variables(name).into_iter();
        let found = all.find(|(n, _)| n == variable);
        found
            .unwrap_or_else(|| panic!("{name} has no {variable}"))
            .1
    }

    /// The content of the config `name`, which Compose puts into a container as a file.
    pub fn config(&self, name: &str) -> String {
        let configs = under(&self.read("compose.yaml"), "configs:");
        under(&under(&configs, &format!("{name}:")), "content: |")
    }
}
