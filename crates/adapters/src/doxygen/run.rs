use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

use super::config::Settings;
use super::inclusion;
use super::tag::TagFile;
use super::warnings;

pub(super) const PROGRAM: &str = "doxygen";

const OLDEST_VERSION: [u32; 3] = [1, 9, 8];

const XML_DIRECTORY: &str = "xml";

const TAG_EXTENSION: &str = "tag";

const OVERRIDES: &str = r#"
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
WARNINGS = YES
WARN_IF_DOC_ERROR = YES
WARN_IF_UNDOCUMENTED = NO
WARN_IF_INCOMPLETE_DOC = NO
WARN_NO_PARAMDOC = NO
WARN_IF_UNDOC_ENUM_VAL = NO
WARN_LAYOUT_FILE = NO
INPUT_FILTER =
FILTER_PATTERNS =
FILTER_SOURCE_FILES = NO
FILTER_SOURCE_PATTERNS =
FILE_VERSION_FILTER =
CITE_BIB_FILES =
LAYOUT_FILE =
CLANG_ASSISTED_PARSING = NO
USE_HTAGS = NO
DOT_PATH =
DIA_PATH =
MSCGEN_TOOL =
MERMAID_PATH =
PLANTUML_JAR_PATH =
EXTERNAL_TOOL_PATH =
ALIASES += "leaf{2}=<a href=\"leaf://\1\">\2</a>"
ALIASES += "space{2}=<a href=\"space://\1\">\2</a>"
"#;

pub(super) struct Failure {
    pub(super) message: String,
    pub(super) suggestion: Option<&'static str>,
}

impl Failure {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), suggestion: None }
    }
}

pub(super) struct Run {
    pub(super) log: String,
    pub(super) warnings: String,
    directory: TempDir,
}

impl Run {
    pub(super) fn xml(&self) -> PathBuf {
        self.directory.path().join(XML_DIRECTORY)
    }
}

pub(super) fn version() -> Result<String, Failure> {
    let output = Command::new(PROGRAM).arg("--version").output().map_err(cannot_run)?;
    let text = String::from_utf8_lossy(&output.stdout);
    match text.split_whitespace().next() {
        Some(version) if output.status.success() => {
            let numbers: Vec<u32> =
                version.split('.').map_while(|number| number.parse().ok()).collect();
            if numbers.as_slice() < OLDEST_VERSION.as_slice() {
                return Err(Failure {
                    message: format!("Doxygen {version} is too old"),
                    suggestion: Some(
                        "install Doxygen 1.9.8 or newer from https://www.doxygen.nl/download.html",
                    ),
                });
            }
            Ok(version.to_owned())
        }
        _ => Err(failed(&output)),
    }
}

pub(super) fn settings(directory: &Path, config: &[u8]) -> Result<Settings, Failure> {
    let output = doxygen(&["-x", "-"], directory, config)?;
    Ok(Settings::parse(&String::from_utf8_lossy(&output.stdout)))
}

pub(super) fn tag_index(external: &str) -> Option<usize> {
    Path::new(external).file_stem()?.to_str()?.parse().ok()
}

pub(super) fn run(
    root: &Path,
    directory: &Path,
    config: &[u8],
    tags: &[TagFile],
) -> Result<Run, Failure> {
    let temporary = tempfile::tempdir().map_err(cannot_run)?;
    let mut tag_files = Vec::new();
    for (index, tag) in tags.iter().enumerate() {
        let path = temporary.path().join(index.to_string()).with_extension(TAG_EXTENSION);
        fs::write(&path, &tag.contents).map_err(cannot_run)?;
        tag_files.push(quoted(&path)?);
    }
    let mut config = config.to_vec();
    config.extend_from_slice(b"\n");
    config.extend_from_slice(OVERRIDES.as_bytes());
    config.extend_from_slice(format!("TAGFILES = {}\n", tag_files.join(" ")).as_bytes());
    config.extend_from_slice(format!("WARN_FORMAT = \"{}\"\n", warnings::FORMAT).as_bytes());
    for (name, path) in [("OUTPUT_DIRECTORY", temporary.path()), ("STRIP_FROM_PATH", root)] {
        config.extend_from_slice(format!("{name} = {}\n", quoted(path)?).as_bytes());
    }
    let output = doxygen(&["-d", "commentcnv", "-d", "preprocessor", "-"], directory, &config)?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    Ok(Run { log: text(&output.stdout), warnings: text(&output.stderr), directory: temporary })
}

pub(super) fn shows_included_files() -> Result<bool, Failure> {
    let directory = tempfile::tempdir().map_err(cannot_run)?;
    for (name, text) in [("a.h", "#include \"b.h\"\n"), ("b.h", "\n")] {
        fs::write(directory.path().join(name), text).map_err(cannot_run)?;
    }
    let config = format!("INPUT = a.h\n{OVERRIDES}\nGENERATE_XML = NO\n");
    let output = doxygen(&["-d", "preprocessor", "-"], directory.path(), config.as_bytes())?;
    Ok(inclusion::shows_included_file(&String::from_utf8_lossy(&output.stdout), "b.h"))
}

fn doxygen(arguments: &[&str], directory: &Path, config: &[u8]) -> Result<Output, Failure> {
    let mut process = Command::new(PROGRAM)
        .args(arguments)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(cannot_run)?;
    let written = process.stdin.take().map_or(Ok(()), |mut stdin| stdin.write_all(config));
    let output = process.wait_with_output().map_err(cannot_run)?;
    if !output.status.success() {
        return Err(failed(&output));
    }
    written.map_err(cannot_run)?;
    Ok(output)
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
