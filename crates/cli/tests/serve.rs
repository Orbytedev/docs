#![cfg(unix)]

mod support;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use support::Checkout;

fn docleaf(id: &str, rest: &str) -> String {
    format!("schema: 1\nid: {id}\nversion: '1.0'\ntitle: The {id}\nowner: team-docs\n{rest}")
}

fn markdown(id: &str) -> String {
    docleaf(id, "sources: [{ type: markdown, path: docs }]\n")
}

fn docspace(docleafs: &[&str]) -> String {
    let nav: String =
        docleafs.iter().map(|id| format!("  - {{ leaf: {id}, version: '1.0' }}\n")).collect();
    format!("schema: 1\nid: space\nversion: '2.0'\nowner: team-docs\nnav:\n{nav}")
}

struct Server {
    child: Child,
    stdout: BufReader<ChildStdout>,
    printed: String,
    address: String,
}

struct Stopped {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn command(root: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_docs"));
    command.arg("serve").args(args).current_dir(root);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

fn interrupt(child: &Child) {
    let status = Command::new("kill").args(["-INT", &child.id().to_string()]).status().unwrap();
    assert!(status.success());
}

fn finish(mut child: Child, mut stdout: impl Read, mut printed: String) -> Stopped {
    let deadline = Instant::now() + Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("docs serve did not stop: {printed}");
        }
        thread::sleep(Duration::from_millis(20));
    }
    stdout.read_to_string(&mut printed).unwrap();
    let mut stderr = String::new();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    Stopped { code: child.wait().unwrap().code(), stdout: printed, stderr }
}

fn run(mut command: Command) -> Stopped {
    let mut child = command.spawn().unwrap();
    let stdout = child.stdout.take().unwrap();
    finish(child, stdout, String::new())
}

impl Server {
    fn start(mut command: Command) -> Self {
        let mut child = command.spawn().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let mut printed = String::new();
        let address = loop {
            let mut line = String::new();
            if stdout.read_line(&mut line).unwrap() == 0 {
                let stopped = finish(child, stdout, printed);
                panic!("docs serve stopped: {}{}", stopped.stdout, stopped.stderr);
            }
            printed += &line;
            if let Some(url) = line.trim().strip_prefix("Serving docs at http://") {
                break url.trim_end_matches('/').to_owned();
            }
        };
        Self { child, stdout, printed, address }
    }

    fn in_checkout(files: &[(&str, &str)]) -> (Checkout, Self) {
        let checkout = Checkout::without_git(files);
        let server = Self::start(command(&checkout.path(), &["--port", "0"]));
        (checkout, server)
    }

    fn get(&self, path: &str) -> (u16, String) {
        self.get_as(path, Some(&self.address))
    }

    fn get_as(&self, path: &str, host: Option<&str>) -> (u16, String) {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        let host = host.map_or_else(String::new, |host| format!("Host: {host}\r\n"));
        let request = format!("GET {path} HTTP/1.0\r\n{host}\r\n");
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let status = response.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, response)
    }

    fn page(&self, path: &str) -> String {
        let (status, response) = self.get(path);
        assert_eq!(status, 200, "{path}: {response}");
        response
    }

    fn stop(self) -> Stopped {
        interrupt(&self.child);
        finish(self.child, self.stdout, self.printed)
    }
}

#[test]
fn a_docspace_is_served_without_git_until_ctrl_c() {
    let (_checkout, server) = Server::in_checkout(&[
        ("guide/docleaf.yaml", &markdown("guide")),
        ("guide/docs/start.md", "# Start here\n\n![i](i.png)\n"),
        ("guide/docs/i.png", "not really a png"),
        ("space/docspace.yaml", &docspace(&["guide"])),
    ]);
    assert!(server.address.starts_with("127.0.0.1:"), "{}", server.address);
    assert!(server.page("/").contains("href=\"/space/latest/\""));
    assert!(server.page("/space/2.0/").contains("The guide"));
    let page = server.page("/space/latest/guide/start");
    assert!(page.contains("Start here"), "{page}");
    let image = page.split("<img src=\"").nth(1).unwrap().split('"').next().unwrap();
    assert!(server.page(image).ends_with("not really a png"));

    let stopped = server.stop();
    let url = format!("Serving docs at http://{}/\n", stopped_address(&stopped));
    assert!(stopped.stdout.ends_with(&format!("{url}  /space/latest/\n")), "{}", stopped.stdout);
    assert_eq!((stopped.code, stopped.stderr.as_str()), (Some(0), ""));
}

fn stopped_address(stopped: &Stopped) -> &str {
    let url = stopped.stdout.split("http://").nth(1).unwrap();
    url.split('/').next().unwrap()
}

#[test]
fn a_docleaf_without_a_docspace_opens_on_its_own() {
    let (_checkout, server) = Server::in_checkout(&[
        ("docleaf.yaml", &markdown("guide")),
        ("docs/start.md", "# Start here\n"),
    ]);
    assert!(server.page("/d/guide/1.0/start").contains("Start here"));
    let (status, home) = server.get("/");
    assert_eq!(status, 307, "{home}");
    assert!(home.contains("location: /d/guide/1.0/\r\n"), "{home}");
    let stopped = server.stop();
    assert!(stopped.stdout.ends_with("/\n  /d/guide/1.0/\n"), "{}", stopped.stdout);
}

#[test]
fn docleafs_without_a_docspace_are_listed_on_the_home_page() {
    let (_checkout, server) = Server::in_checkout(&[
        ("a/docleaf.yaml", &markdown("first")),
        ("a/docs/start.md", "# Start\n"),
        ("b/docleaf.yaml", &markdown("second")),
        ("b/docs/start.md", "# Start\n"),
    ]);
    let home = server.page("/");
    assert!(home.contains("<a href=\"/d/first/1.0/\">The first</a>"), "{home}");
    assert!(home.contains("<a href=\"/d/second/1.0/\">The second</a>"), "{home}");
    server.stop();
}

#[test]
fn a_wrong_source_path_does_not_hide_the_rest_of_the_docleaf() {
    let sources = "sources:\n  - { type: markdown, path: docs }\n  - { type: doxygen, path: Missing }\n  - { type: dita, path: missing.ditamap }\n";
    let (_checkout, server) = Server::in_checkout(&[
        ("docleaf.yaml", &docleaf("guide", sources)),
        ("docs/start.md", "# Start\n"),
    ]);
    server.page("/d/guide/1.0/start");
    let stopped = server.stop();
    assert!(stopped.stderr.contains("Missing"), "{}", stopped.stderr);
    assert!(!stopped.stderr.contains("not shown"), "{}", stopped.stderr);
    assert_eq!(stopped.code, Some(0));
}

#[test]
fn a_second_docleaf_with_the_same_id_is_not_shown() {
    let (_checkout, server) = Server::in_checkout(&[
        ("a/docleaf.yaml", &markdown("guide")),
        ("a/docs/start.md", "# Start\n"),
        ("b/docleaf.yaml", &markdown("guide")),
        ("b/docs/start.md", "# Start\n"),
    ]);
    let stopped = server.stop();
    let last = "not shown: docleaf \"guide\" in b/docleaf.yaml\n";
    assert!(stopped.stderr.ends_with(last), "{}", stopped.stderr);
    assert_eq!(stopped.code, Some(1));
}

#[test]
fn a_directory_that_cannot_be_read_is_not_shown() {
    let checkout = Checkout::without_git(&[
        ("docleaf.yaml", &markdown("guide")),
        ("docs/start.md", "# Start\n"),
        ("locked/docleaf.yaml", &markdown("locked")),
    ]);
    let locked = checkout.path().join("locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o0)).unwrap();
    if fs::read_dir(&locked).is_ok() {
        return;
    }
    let stopped = Server::start(command(&checkout.path(), &["--port", "0"])).stop();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    let last = "not shown: the directory locked\n";
    assert!(stopped.stderr.ends_with(last), "{}", stopped.stderr);
    assert_eq!(stopped.code, Some(1));
}

#[test]
fn only_requests_for_this_machine_are_answered() {
    let (_checkout, server) = Server::in_checkout(&[
        ("docleaf.yaml", &markdown("guide")),
        ("docs/start.md", "# Secret\n"),
    ]);
    let port = server.address.rsplit(':').next().unwrap().to_owned();
    for path in ["/", "/d/guide/1.0/start"] {
        for host in [Some(format!("evil.example:{port}")), Some("127.0.0.1:1".to_owned()), None] {
            let (status, response) = server.get_as(path, host.as_deref());
            assert_eq!(status, 403, "{path} {host:?}: {response}");
            assert!(!response.contains("Secret"), "{response}");
        }
    }
    let local = format!("LocalHost:{port}");
    assert_eq!(server.get_as("/d/guide/1.0/start", Some(&local)).0, 200);
    server.stop();
}

#[test]
fn a_broken_link_is_printed_and_marked_but_the_page_opens() {
    let (_checkout, server) = Server::in_checkout(&[
        ("docleaf.yaml", &markdown("guide")),
        ("docs/start.md", "# Start\n\n[lost](leaf://nowhere)\n"),
    ]);
    let page = server.page("/d/guide/1.0/start");
    assert!(page.contains("class=\"broken-link\""), "{page}");
    let stopped = server.stop();
    assert!(
        stopped.stderr.starts_with("broken link on /d/guide/1.0/start: "),
        "{}",
        stopped.stderr
    );
    assert_eq!(stopped.code, Some(0));
}

#[test]
fn problems_in_the_sources_are_printed_and_the_docleaf_is_still_served() {
    let (_checkout, server) = Server::in_checkout(&[
        ("docleaf.yaml", &markdown("guide")),
        ("docs/start.md", "# Start\n\nText\n\n[x](leaf:other)\n"),
    ]);
    assert!(server.page("/d/guide/1.0/start").contains("Text"));
    let stopped = server.stop();
    assert!(stopped.stderr.contains("write leaf:// with two slashes"), "{}", stopped.stderr);
    assert!(stopped.stderr.contains("--> docs/start.md:5"), "{}", stopped.stderr);
}

#[test]
fn a_docleaf_whose_tool_is_missing_is_named_and_the_others_are_served() {
    let checkout = Checkout::without_git(&[
        ("api/docleaf.yaml", &docleaf("api", "sources: [{ type: doxygen, path: Doxyfile }]\n")),
        ("api/Doxyfile", "INPUT = .\n"),
        ("guide/docleaf.yaml", &markdown("guide")),
        ("guide/docs/start.md", "# Start\n"),
        ("space/docspace.yaml", &docspace(&["guide", "api"])),
    ]);
    let mut command = command(&checkout.path(), &["--port", "0"]);
    command.env("PATH", "");
    let server = Server::start(command);
    let menu = server.page("/space/latest/guide/start");
    assert!(!menu.contains("The api"), "{menu}");
    let stopped = server.stop();
    assert!(stopped.stderr.contains("doxygen"), "{}", stopped.stderr);
    assert!(
        stopped.stderr.ends_with("not shown: docleaf \"api\" in api/docleaf.yaml\n"),
        "{}",
        stopped.stderr
    );
    assert_eq!(stopped.code, Some(1));
}

#[test]
fn nothing_is_served_when_no_docleaf_can_be_built() {
    let checkout = Checkout::without_git(&[("docleaf.yaml", "schema: 1\nid: guide\n")]);
    let stopped = run(command(&checkout.path(), &["--port", "0"]));
    assert_eq!((stopped.code, stopped.stdout.as_str()), (Some(1), ""));
    assert!(stopped.stderr.ends_with("error: no docleaf could be built\n"), "{}", stopped.stderr);
}

#[test]
fn a_directory_without_docs_is_a_wrong_argument() {
    let checkout = Checkout::without_git(&[("a.md", "# A\n")]);
    let stopped = run(command(&checkout.path(), &[]));
    assert_eq!(stopped.stderr, "error: . has no docleaf.yaml or docspace.yaml\n");
    assert_eq!(stopped.code, Some(2));
}

#[test]
fn a_busy_port_is_an_error_that_names_the_option() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let checkout = Checkout::without_git(&[
        ("docleaf.yaml", &markdown("guide")),
        ("docs/start.md", "# Start\n"),
    ]);
    let stopped = run(command(&checkout.path(), &["--port", &port]));
    let expected =
        format!("error: port {port} is already in use\n  help: choose another one with --port\n");
    assert_eq!(stopped.stderr, expected);
    assert_eq!(stopped.code, Some(1));
}

#[test]
fn ctrl_c_during_a_build_leaves_no_temporary_directory() {
    let checkout = Checkout::without_git(&[
        ("docs/docleaf.yaml", &docleaf("api", "sources: [{ type: doxygen, path: Doxyfile }]\n")),
        ("docs/Doxyfile", "INPUT = .\n"),
        ("tmp/.keep", ""),
        (
            "bin/doxygen",
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 1.17.0; exit; fi\n: > \"$STARTED\"\nexec sleep 2\n",
        ),
    ]);
    let root = checkout.path();
    fs::set_permissions(root.join("bin/doxygen"), fs::Permissions::from_mode(0o755)).unwrap();
    fs::remove_file(root.join("tmp/.keep")).unwrap();
    let started = root.join("started");
    let mut command = command(&root, &["docs", "--port", "0"]);
    let path = format!("{}:{}", root.join("bin").display(), std::env::var("PATH").unwrap());
    command.env("PATH", path).env("TMPDIR", root.join("tmp")).env("STARTED", &started);
    let mut child = command.spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while !started.exists() {
        assert!(Instant::now() < deadline, "doxygen never started");
        thread::sleep(Duration::from_millis(10));
    }
    interrupt(&child);
    let stdout = child.stdout.take().unwrap();
    let stopped = finish(child, stdout, String::new());
    assert_eq!((stopped.code, stopped.stdout.as_str()), (Some(130), ""), "{}", stopped.stderr);
    let left: Vec<_> = fs::read_dir(root.join("tmp")).unwrap().flatten().collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn both_example_docspaces_open() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let server = Server::start(command(&repository, &["examples", "--port", "0"]));
    for path in [
        "/zigbee/latest/bootloader-guide/",
        "/zigbee/latest/zigbee-api/",
        "/btmesh/latest/mesh-guide/",
        "/btmesh/latest/bootloader-guide/",
    ] {
        server.page(path);
    }
    let stopped = server.stop();
    assert_eq!(stopped.code, Some(0), "{}", stopped.stderr);
}
