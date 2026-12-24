use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

pub(super) const PROGRAM: &str = "doxygen";

const XML_DIRECTORY: &str = "xml";

const OVERRIDES: &str = "
GENERATE_XML = YES
XML_OUTPUT = xml
XML_PROGRAMLISTING = NO
GENERATE_HTML = NO
GENERATE_LATEX = NO
GENERATE_RTF = NO
GENERATE_MAN = NO
GENERATE_DOCBOOK = NO
GENERATE_PERLMOD = NO
GENERATE_AUTOGEN_DEF = NO
GENERATE_TAGFILE =
HAVE_DOT = YES
CREATE_SUBDIRS = NO
FULL_PATH_NAMES = YES
NUM_PROC_THREADS = 1
QUIET = YES
WARN_AS_ERROR = NO
WARN_LOGFILE =
";

pub(super) struct Failure {
    pub(super) message: String,
    pub(super) suggestion: Option<&'static str>,
}

impl Failure {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), suggestion: None }
    }
}

pub(super) struct Xml {
    directory: TempDir,
}

impl Xml {
    pub(super) fn path(&self) -> PathBuf {
        self.directory.path().join(XML_DIRECTORY)
    }
}

pub(super) fn version() -> Result<String, Failure> {
    let output = Command::new(PROGRAM).arg("--version").output().map_err(cannot_run)?;
    let text = String::from_utf8_lossy(&output.stdout);
    match text.split_whitespace().next() {
        Some(version) if output.status.success() => Ok(version.to_owned()),
        _ => Err(failed(&output)),
    }
}

pub(super) fn run(root: &Path, directory: &Path, doxyfile: &[u8]) -> Result<Xml, Failure> {
    let temporary = tempfile::tempdir().map_err(cannot_run)?;
    let mut config = doxyfile.to_vec();
    config.extend_from_slice(b"\n");
    config.extend_from_slice(OVERRIDES.as_bytes());
    for (name, path) in [("OUTPUT_DIRECTORY", temporary.path()), ("STRIP_FROM_PATH", root)] {
        config.extend_from_slice(format!("{name} = {}\n", quoted(path)?).as_bytes());
    }
    let mut process = Command::new(PROGRAM)
        .arg("-")
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(cannot_run)?;
    let written = process.stdin.take().map_or(Ok(()), |mut stdin| stdin.write_all(&config));
    let output = process.wait_with_output().map_err(cannot_run)?;
    if !output.status.success() {
        return Err(failed(&output));
    }
    written.map_err(cannot_run)?;
    Ok(Xml { directory: temporary })
}

fn quoted(path: &Path) -> Result<String, Failure> {
    let path = path
        .to_str()
        .ok_or_else(|| Failure::new(format!("the path {} is not UTF-8", path.display())))?;
    Ok(format!("\"{}\"", path.replace('"', "\\\"")))
}

fn cannot_run(error: io::Error) -> Failure {
    if error.kind() == io::ErrorKind::NotFound {
        Failure {
            message: "Doxygen is not installed".to_owned(),
            suggestion: Some(
                "install it from https://www.doxygen.nl/download.html and make sure doxygen is on PATH",
            ),
        }
    } else {
        Failure::new(format!("cannot run Doxygen: {error}"))
    }
}

fn failed(output: &Output) -> Failure {
    let text = String::from_utf8_lossy(&output.stderr);
    let lines = || text.lines().map(str::trim).filter(|line| !line.is_empty());
    let reason = lines()
        .find(|line| line.contains("error:"))
        .or_else(|| lines().next_back())
        .map_or_else(|| output.status.to_string(), str::to_owned);
    Failure::new(format!("Doxygen failed: {reason}"))
}
