mod dump;
mod engine;
mod tags;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

/// PDF to structured Markdown for LLM agents.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Debug: print what the PDF engine sees (text objects, fonts, images, paths, links, tags).
    Dump {
        /// PDF file to inspect.
        file: PathBuf,
        /// Pages to dump, 1-based (e.g. "1", "2-4"). Default: all.
        #[arg(long)]
        pages: Option<String>,
        /// List every vector path object instead of a per-page summary.
        #[arg(long)]
        paths: bool,
        /// Skip the structure tree (tagged PDF) section.
        #[arg(long)]
        no_tags: bool,
        /// Also print every character (bounds, origin, font, generated flag, gap to previous).
        #[arg(long)]
        chars: bool,
        /// Restrict --chars to a region "x,y,w,h" in points, y measured from the top.
        #[arg(long, requires = "chars", allow_hyphen_values = true)]
        region: Option<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Dump {
            file,
            pages,
            paths,
            no_tags,
            chars,
            region,
        } => {
            let opts = dump::Options {
                pages: dump::parse_pages(pages.as_deref())?,
                paths,
                tags: !no_tags,
                chars,
                region: dump::parse_region(region.as_deref())?,
            };
            dump::run(&file, &opts)
        }
    }
}
