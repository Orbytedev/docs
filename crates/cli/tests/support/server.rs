use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::Checkout;

pub struct Reaped(pub Child);

impl Drop for Reaped {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub struct Server {
    child: Reaped,
    stdout: BufReader<ChildStdout>,
    printed: String,
    pub address: String,
}

pub struct Stopped {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

pub fn command(root: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_docs"));
    command.arg("serve").args(args).current_dir(root);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

pub fn interrupt(child: &Child) {
    let status = Command::new("kill").args(["-INT", &child.id().to_string()]).status().unwrap();
    assert!(status.success());
}

pub fn finish(mut process: Reaped, mut stdout: impl Read, mut printed: String) -> Stopped {
    let child = &mut process.0;
    let deadline = Instant::now() + Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            panic!("docs serve did not stop: {printed}");
        }
        thread::sleep(Duration::from_millis(20));
    }
    stdout.read_to_string(&mut printed).unwrap();
    let mut stderr = String::new();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    Stopped { code: child.wait().unwrap().code(), stdout: printed, stderr }
}

pub fn run(mut command: Command) -> Stopped {
    let mut child = Reaped(command.spawn().unwrap());
    let stdout = child.0.stdout.take().unwrap();
    finish(child, stdout, String::new())
}

impl Server {
    pub fn start(mut command: Command) -> Self {
        let mut child = Reaped(command.spawn().unwrap());
        let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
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

    pub fn in_checkout(files: &[(&str, &str)]) -> (Checkout, Self) {
        let checkout = Checkout::without_git(files);
        let server = Self::start(command(&checkout.path(), &["--port", "0"]));
        (checkout, server)
    }

    pub fn get(&self, path: &str) -> (u16, String) {
        self.get_as(path, Some(&self.address))
    }

    pub fn get_as(&self, path: &str, host: Option<&str>) -> (u16, String) {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        let host = host.map_or_else(String::new, |host| format!("Host: {host}\r\n"));
        let request = format!("GET {path} HTTP/1.0\r\n{host}\r\n");
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let status = response.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, response)
    }

    pub fn page(&self, path: &str) -> String {
        let (status, response) = self.get(path);
        assert_eq!(status, 200, "{path}: {response}");
        response
    }

    pub fn stop(self) -> Stopped {
        interrupt(&self.child.0);
        finish(self.child, self.stdout, self.printed)
    }
}
