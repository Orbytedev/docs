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
    Build,
    /// Check the content and links of a docleaf or docspace
    Check,
    /// Preview docs on this machine
    Serve,
}

fn main() -> ExitCode {
    let name = match Cli::parse().command {
        Command::Build => "build",
        Command::Check => "check",
        Command::Serve => "serve",
    };
    eprintln!("docs {name} is not implemented yet");
    ExitCode::FAILURE
}
