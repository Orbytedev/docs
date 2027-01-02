use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use docbinder_coverage::{Row, measure};

/// Fails when line coverage is below the limits of the repository.
#[derive(Parser)]
#[command(name = "docbinder-coverage")]
struct Cli {
    /// LCOV report of the tests
    #[arg(long)]
    lcov: PathBuf,
    /// Output of `git diff --unified=0`, to measure the added lines too
    #[arg(long)]
    diff: Option<PathBuf>,
    /// Root of the workspace
    #[arg(long, default_value = ".")]
    root: PathBuf,
}

fn main() -> ExitCode {
    match run(&Cli::parse()) {
        Ok(rows) => {
            for row in &rows {
                println!("{row}");
            }
            if rows.iter().all(Row::passes) { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: &Cli) -> Result<Vec<Row>, String> {
    let read = |path: &Path| {
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
    };
    let root =
        fs::canonicalize(&cli.root).map_err(|error| format!("{}: {error}", cli.root.display()))?;
    let diff = cli.diff.as_deref().map(read).transpose()?;
    measure(&read(&cli.lcov)?, diff.as_deref(), &root)
}
