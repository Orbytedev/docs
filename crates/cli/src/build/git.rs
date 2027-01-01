use std::collections::BTreeSet;
use std::io;
use std::path::Path;
use std::process::{Command, Output};

use docbinder_model::Git;

use super::package;
use crate::problem::Problem;

pub(super) struct Checkout {
    pub(super) git: Git,
    pub(super) has_changes: bool,
}

pub(super) fn read(root: &Path, out: &Path) -> Result<Checkout, Problem> {
    let inside = git(root, &["rev-parse", "--is-inside-work-tree"])?;
    if !inside.status.success() {
        let message = format!("the docleaf is not in a git repository: {}", first_error(&inside));
        return Err(Problem::error(message)
            .help("the package records the commit it is built from, run git init and commit"));
    }
    let commit = git(root, &["rev-parse", "--verify", "--quiet", "HEAD"])?;
    if !commit.status.success() {
        return Err(Problem::error("the git repository has no commits")
            .help("the package records the commit it is built from"));
    }
    let repository = origin(root)?;
    let git = Git { repository, commit: text(&commit.stdout) };
    Ok(Checkout { git, has_changes: has_changes(root, out)? })
}

fn origin(root: &Path) -> Result<String, Problem> {
    let written = git(root, &["config", "--get-all", "remote.origin.url"])?;
    if !written.status.success() {
        return Err(Problem::error("the git repository has no remote \"origin\"")
            .help("the package records where its source is, run git remote add origin <url>"));
    }
    let written = text(&written.stdout).lines().next().and_then(repository_url);
    if let Some(repository) = written.as_ref().filter(|url| has_full_host(url)) {
        return Ok(repository.clone());
    }
    let expanded = git(root, &["remote", "get-url", "origin"])?;
    repository_url(&text(&expanded.stdout)).or(written).ok_or_else(|| {
        Problem::error("the git remote \"origin\" is not the address of a server")
            .help("the package records where its source is, use an https:// or ssh address, and write / in a password as %2F and @ as %40")
    })
}

fn has_changes(root: &Path, out: &Path) -> Result<bool, Problem> {
    let excluded: Vec<_> = package::all_in(out)
        .iter()
        .filter_map(|package| path_inside(root, package))
        .map(|path| format!(":(exclude,literal){path}"))
        .collect();
    let mut args = vec!["status", "--porcelain", "--untracked-files=all", "--", "."];
    args.extend(excluded.iter().map(String::as_str));
    let status = git(root, &args)?;
    if !status.status.success() {
        let message = format!("cannot read the git status: {}", first_error(&status));
        return Err(Problem::error(message));
    }
    Ok(!status.stdout.is_empty())
}

pub(super) fn ignored_files(root: &Path) -> Result<BTreeSet<String>, Problem> {
    let args = ["ls-files", "--others", "--ignored", "--exclude-standard", "-z", "--", "."];
    let ignored = git(root, &args)?;
    if !ignored.status.success() {
        let message = format!("cannot list the files git ignores: {}", first_error(&ignored));
        return Err(Problem::error(message));
    }
    let names = String::from_utf8_lossy(&ignored.stdout);
    Ok(names.split_terminator('\0').map(str::to_owned).collect())
}

pub(super) fn path_inside(root: &Path, path: &Path) -> Option<String> {
    let path = path.canonicalize().ok()?;
    let inside = path.strip_prefix(root.canonicalize().ok()?).ok()?;
    let parts: Option<Vec<_>> = inside.iter().map(|part| part.to_str()).collect();
    parts.map(|parts| parts.join("/")).filter(|path| !path.is_empty())
}

fn git(root: &Path, args: &[&str]) -> Result<Output, Problem> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("LC_ALL", "C")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .map_err(|error| {
            let problem = Problem::error(format!("cannot run git: {error}"));
            if error.kind() == io::ErrorKind::NotFound {
                problem.help("install git and make sure it is on PATH")
            } else {
                problem
            }
        })
}

fn text(output: &[u8]) -> String {
    String::from_utf8_lossy(output).trim().to_owned()
}

fn first_error(output: &Output) -> String {
    let error = text(&output.stderr);
    let line = error.lines().next().unwrap_or("git failed without a message");
    line.strip_prefix("fatal: ").unwrap_or(line).to_owned()
}

fn repository_url(remote: &str) -> Option<String> {
    let (scheme, authority, path) = match remote.split_once("://") {
        Some((scheme, rest)) => {
            let (authority, path) = rest.split_once('/')?;
            (scheme.to_ascii_lowercase(), authority, path)
        }
        None => {
            let (authority, path) = remote.split_once(':')?;
            let is_server = authority.contains('@') || authority.contains('.');
            if !is_server || authority.contains(['/', '\\']) {
                return None;
            }
            ("ssh".to_owned(), authority, path)
        }
    };
    let host = authority.rsplit('@').next()?.to_ascii_lowercase();
    let (scheme, host) = match scheme.as_str() {
        "http" | "https" if !without_port(&host).contains(':') => (scheme.as_str(), host.as_str()),
        "ssh" | "git+ssh" | "ssh+git" => ("https", without_port(&host)),
        _ => return None,
    };
    let may_hold_a_password = path.contains('@');
    let path = path.split(['?', '#']).next()?.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    (!may_hold_a_password && !host.is_empty() && !path.is_empty())
        .then(|| format!("{scheme}://{host}/{path}"))
}

fn has_full_host(url: &str) -> bool {
    url.split('/').nth(2).is_some_and(|host| host.contains('.'))
}

fn without_port(host: &str) -> &str {
    match host.rsplit_once(':') {
        Some((name, port)) if port.chars().all(|c| c.is_ascii_digit()) => name,
        _ => host,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_write_a_remote_gives_one_address_without_credentials() {
        for remote in [
            "https://example.com/org/docs",
            "https://example.com/org/docs.git",
            "https://Example.com/org/docs/",
            "https://token@example.com/org/docs.git",
            "https://me:p@ss@example.com/org/docs.git",
            "https://example.com/org/docs.git?private_token=x",
            "ssh://git@example.com/org/docs.git",
            "ssh://git@example.com:2222/org/docs.git",
            "git@example.com:org/docs.git",
            "example.com:/org/docs",
        ] {
            assert_eq!(
                repository_url(remote).as_deref(),
                Some("https://example.com/org/docs"),
                "{remote}"
            );
        }
        assert_eq!(
            repository_url("http://me@localhost:3000/docs").as_deref(),
            Some("http://localhost:3000/docs")
        );
    }

    #[test]
    fn remotes_that_are_not_on_a_server_are_refused() {
        for remote in [
            "",
            "/home/me/docs",
            "../docs",
            "./a.b:c",
            "C:\\docs",
            "C:/docs",
            "file:///home/me/docs",
            "gh:org/docs",
            "https://example.com",
            "https:///docs",
            "https://me:s3/cret@example.com/docs",
            "https://me:12/34@example.com/docs",
            "https://tok/en@example.com/docs",
            "https://me:12/ab?cd@example.com/docs",
            "https://me:12/ab#cd@example.com/docs",
            "https://me:a@b/c@example.com/docs",
        ] {
            assert_eq!(repository_url(remote), None, "{remote}");
        }
    }
}
