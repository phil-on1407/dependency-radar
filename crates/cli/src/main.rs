use std::io::{self, Write};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use philon_radar_core::app_info;

#[derive(Debug, Parser)]
#[command(
    name = "philon-radar",
    about = "Local-first dependency scanner CLI (Dependency Radar).",
    disable_version_flag = true
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Print application version, brand identity, and protocol version.
    Version {
        /// Emit version metadata as JSON on stdout.
        #[arg(long)]
        json: bool,
    },
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Commands::Version { json } => {
            let info = app_info();
            let mut out = io::stdout().lock();
            if json {
                let encoded = serde_json::to_string_pretty(&info)
                    .map_err(|err| format!("Failed to serialize version info: {err}"))?;
                writeln!(out, "{encoded}")
                    .map_err(|err| format!("Failed to write stdout: {err}"))?;
            } else {
                writeln!(
                    out,
                    "{} ({}) v{} — protocol v{} (major {})",
                    info.brand.display_name,
                    info.brand.namespace,
                    info.version,
                    info.protocol_schema_version,
                    info.protocol_major
                )
                .map_err(|err| format!("Failed to write stdout: {err}"))?;
            }
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(io::stderr(), "Error: {message}");
            ExitCode::from(1)
        }
    }
}
