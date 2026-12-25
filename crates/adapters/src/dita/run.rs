use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

use super::Failure;

pub(super) const NAME: &str = "dita-ot";

const PROGRAM: &str = "dita";

const OLDEST_VERSION: [u32; 2] = [4, 4];

const RESULT_DIRECTORY: &str = "temp";

const CHARACTERS_THAT_THE_SHELL_READS: &[char] = &['"', '$', '`', '\\'];

pub(super) struct Run {
    pub(super) log: String,
    pub(super) succeeded: bool,
    pub(super) directory: PathBuf,
    _temporary: TempDir,
}

pub(super) fn version() -> Result<String, Failure> {
    let output = Command::new(PROGRAM).arg("--version").output().map_err(cannot_run)?;
    let text = String::from_utf8_lossy(&output.stdout);
    let version = text.split_whitespace().next_back().filter(|_| text.starts_with("DITA-OT"));
    match version {
        Some(version) if output.status.success() => {
            let numbers: Vec<u32> =
                version.split('.').map_while(|number| number.parse().ok()).collect();
            if numbers.as_slice() < OLDEST_VERSION.as_slice() {
                return Err(Failure::new(format!("DITA-OT {version} is too old")).suggest(
                    "install DITA-OT 4.4 or newer from https://www.dita-ot.org/download",
                ));
            }
            Ok(version.to_owned())
        }
        _ => Err(failed(&output)),
    }
}

pub(super) fn run(map: &Path) -> Result<Run, Failure> {
    if cfg!(unix) && map.to_string_lossy().contains(CHARACTERS_THAT_THE_SHELL_READS) {
        return Err(Failure::new(
            "the path of the map has a character that the dita command cannot read: \", $, ` or \\",
        ));
    }
    let temporary = tempfile::tempdir().map_err(cannot_run)?;
    let directory = fs::canonicalize(temporary.path()).map_err(cannot_run)?;
    let output = Command::new(PROGRAM)
        .arg("--input")
        .arg(map)
        .args(["--format=dita", "--output=out", "--clean.temp=no", "--no-color", "--verbose"])
        .arg(format!("--temp={RESULT_DIRECTORY}"))
        .current_dir(&directory)
        .output()
        .map_err(cannot_run)?;
    let mut log = String::from_utf8_lossy(&output.stdout).into_owned();
    log.push('\n');
    log.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok(Run {
        log,
        succeeded: output.status.success(),
        directory: directory.join(RESULT_DIRECTORY),
        _temporary: temporary,
    })
}

fn cannot_run(error: io::Error) -> Failure {
    if error.kind() == io::ErrorKind::NotFound {
        Failure::new("DITA-OT is not installed").suggest(
            "install it from https://www.dita-ot.org/download and make sure dita is on PATH",
        )
    } else {
        Failure::new(format!("cannot run DITA-OT: {error}"))
    }
}

fn failed(output: &Output) -> Failure {
    let text = [&output.stdout[..], &output.stderr[..]].concat();
    let text = String::from_utf8_lossy(&text);
    if text.contains("JAVA_HOME") || text.contains("java: not found") {
        return Failure::new("DITA-OT cannot find Java")
            .suggest("install Java 17 or newer, and make sure java is on PATH or set JAVA_HOME");
    }
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let reason = lines.next_back().map_or_else(|| output.status.to_string(), str::to_owned);
    Failure::new(format!("DITA-OT failed: {reason}"))
}
