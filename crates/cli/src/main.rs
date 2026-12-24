mod build;
mod problem;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Builds, checks and previews docs.
#[derive(Parser)]
#[command(name = "docs", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Build the package of a docleaf
    Build {
        /// Directory that holds docleaf.yaml
        docleaf: PathBuf,
        /// Where to write the package, as <OUT>/<id>/<version>
        #[arg(long, default_value = "dist")]
        out: PathBuf,
    },
    /// Check the content and links of a docleaf or docspace
    Check,
    /// Preview docs on this machine
    Serve,
}

fn main() -> ExitCode {
    let name = match Cli::parse().command {
        Command::Build { docleaf, out } => return build::run(&docleaf, &out),
        Command::Check => "check",
        Command::Serve => "serve",
    };
    eprintln!("docs {name} is not implemented yet");
    ExitCode::FAILURE
}
