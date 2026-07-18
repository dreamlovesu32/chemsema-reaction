use anyhow::{Context, Result};
use chemrecords_importer::parse_batch_path;
use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "chemrecords-import")]
#[command(about = "Parse ChemCore documents into a ChemRecords import bundle")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Parse {
        input: PathBuf,
        #[arg(long, short)]
        out: Option<PathBuf>,
        #[arg(long)]
        pretty: bool,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Parse { input, out, pretty } => {
            let bundle = parse_batch_path(&input)?;
            let json = if pretty {
                serde_json::to_string_pretty(&bundle)?
            } else {
                serde_json::to_string(&bundle)?
            };
            if let Some(path) = out {
                fs::write(&path, format!("{json}\n"))
                    .with_context(|| format!("failed to write {}", path.display()))?;
            } else {
                println!("{json}");
            }
        }
    }
    Ok(())
}
