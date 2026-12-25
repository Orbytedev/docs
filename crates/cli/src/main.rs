mod build;
mod check;
mod content;
mod problem;
mod serve;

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
    /// Check the content and links of docleafs, without using the network
    Check {
        /// Docleaf, docspace or directory of them to check [default: everything in the root]
        path: Option<PathBuf>,
        /// Where to look for the docleafs and docspaces that links can open
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Preview docs on this machine, without using the network
    Serve {
        /// Directory to look in for docleafs and docspaces
        #[arg(default_value = ".")]
        root: PathBuf,
        /// Port to listen on, at 127.0.0.1
        #[arg(long, default_value_t = 4000)]
        port: u16,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Build { docleaf, out } => build::run(&docleaf, &out),
        Command::Check { path, root } => check::run(&root, path.as_deref()),
        Command::Serve { root, port } => serve::run(&root, port),
    }
}
