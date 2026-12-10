/// `println!` for the streaming debug commands (`dump`, `blocks`): a closed pipe
/// (`pdfsift dump x.pdf | head`) ends the process quietly instead of panicking.
/// Defined before the modules so they can use it (textual macro scope).
macro_rules! outln {
    () => {
        $crate::convert::print_line(format_args!(""))
    };
    ($($arg:tt)*) => {
        $crate::convert::print_line(format_args!($($arg)*))
    };
}

mod assets;
mod blocks;
mod captions;
#[cfg(test)]
mod catalogue;
mod convert;
mod decorative;
mod dump;
mod engine;
mod figures;
mod find;
mod folio;
mod footnotes;
#[cfg(test)]
mod fuzz;
mod images;
mod info;
mod inline;
mod json;
mod layout;
mod linebreaks;
mod links;
mod lists;
mod markdown;
mod mcp;
mod quotes;
mod scanned;
mod tags;
mod toc;
mod watchdog;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{ArgAction, Parser, Subcommand, ValueEnum};

use engine::PdfError;

/// First lines of `pdfsift --help`: what it is, then the workflow as examples. `--help` is
/// the main documentation for an agent (docs/adocao.md), so it stays short and complete.
const ABOUT: &str = "\
PDF to structured Markdown for LLM agents. Heuristics only: no AI model, no network.

Examples:
  pdfsift doc.pdf                  whole PDF as Markdown on stdout
  pdfsift info doc.pdf             run first: pages, scans, size in tokens, what to run next
  pdfsift toc doc.pdf              sections with page ranges, e.g. \"- 3 Methods (pp. 4-7)\"
  pdfsift find doc.pdf term ...    where a term is: page, section, the sentence or table row
  pdfsift doc.pdf --pages 4-7      only those pages (PDF page order from 1, not printed numbers)
  pdfsift doc.pdf -o doc.md        write doc.md; images go to doc_assets/ (relative links)
  pdfsift doc.pdf --json           the same content as JSON items, each with its page
  pdfsift mcp                      MCP server on stdio: claude mcp add pdfsift -- pdfsift mcp";

/// Last lines of `pdfsift --help`: how to read the output, and the exit codes (decision 0007).
const AFTER_HELP: &str = "\
Output: Markdown in reading order (# headings, lists, | tables |; an uncertain table is a
fenced block laid out by column). Running headers/footers, page numbers and line-end
hyphens are removed. Comments the agent can use:
  <!-- pdfsift: source=doc.pdf pages=1-9/9 images=/tmp/pdfsift/doc-1a2b3c4d/ -->   first line
  <!-- page: 4 -->                   page 4 starts here (cite it; --pages 4 gets it back)
  ![Figure 2: caption](/tmp/pdfsift/doc-1a2b3c4d/p004-01.png)   image file written to disk:
                                     absolute path on stdout, doc_assets/p004-01.png with -o
  <!-- pdfsift: page 5 has no text layer (scanned); ... -->   then the page as an image,
                                     ![page 5 (scanned)](/tmp/pdfsift/doc-1a2b3c4d/p005-page.png)
Warnings and errors go to stderr as `warning: ...` / `error: ...`, ending with what to do.

Exit codes:
  0  success (maybe with warnings)
  1  error: file missing or unreadable, not a PDF, damaged, PDFium library not found
  2  invalid arguments, e.g. --pages beyond the last page (the message gives the page count)
  3  encrypted: rerun with --password <password>
  4  no text in the selected pages (scans or blank): the Markdown and page images are still
     written; look at the images or run OCR (e.g. ocrmypdf in.pdf out.pdf)";

#[derive(Parser)]
#[command(
    version,
    about = ABOUT,
    after_help = AFTER_HELP,
    bin_name = "pdfsift",
    args_conflicts_with_subcommands = true,
    disable_help_flag = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Local PDF file to convert (download URLs first).
    file: Option<PathBuf>,
    /// Write to this file instead of stdout (images in <name>_assets/).
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
    /// Pages to convert: "3", "2-4", "1,5-7" (numbers as in toc). Default: all.
    #[arg(long)]
    pages: Option<String>,
    /// Omit the `<!-- page: N -->` comments.
    #[arg(long)]
    no_page_markers: bool,
    /// Write the images to DIR instead of the default.
    #[arg(long, value_name = "DIR", conflicts_with = "no_images")]
    assets: Option<PathBuf>,
    /// Write no image files; keep only their alt text.
    #[arg(long)]
    no_images: bool,
    /// Debug: print image counts (found, written, deduplicated, skipped) to stderr.
    #[arg(long, hide = true)]
    image_stats: bool,
    /// JSON instead of Markdown: {source, pages, warnings, items: [{type, page}]}.
    #[arg(long)]
    json: bool,
    /// No warnings on stderr (errors are still printed).
    #[arg(short, long)]
    quiet: bool,
    /// Password of an encrypted PDF.
    #[arg(long, value_name = "PASSWORD")]
    password: Option<String>,
    /// Lines inside paragraphs: joined (default) or one sentence per line (cheaper grep).
    #[arg(long, value_enum, value_name = "MODE", default_value_t = LineBreaks::Joined)]
    line_breaks: LineBreaks,
    /// Debug: force the heading source (validation of each source on the corpus).
    #[arg(long, value_enum, default_value_t = Headings::Auto, hide = true)]
    heading_source: Headings,
    /// Print help.
    // Own flag so `--help` is the compact one-line-per-option form, like `-h`; clap's
    // `--help` puts every description on its own line and doubles the length.
    // `global` because `disable_help_flag` also removes the subcommands' flag.
    #[arg(short, long, action = ArgAction::HelpShort, global = true)]
    help: Option<bool>,
}

#[derive(Clone, Copy, ValueEnum)]
enum LineBreaks {
    Joined,
    Sentence,
}

#[derive(Clone, Copy, ValueEnum)]
enum Headings {
    Auto,
    Outline,
    Tags,
    Typography,
}

#[derive(Subcommand)]
enum Command {
    /// Run first: pages, text layer, scans, outline, size in tokens, next command.
    Info {
        /// PDF file to inspect.
        file: PathBuf,
        /// Print the same data as a JSON object (one line).
        #[arg(long)]
        json: bool,
        /// Password of an encrypted PDF.
        #[arg(long, value_name = "PASSWORD")]
        password: Option<String>,
    },
    /// Table of contents with the page range of each section, for `--pages`.
    Toc {
        /// PDF file to read.
        file: PathBuf,
        /// Print JSON: {source, pages, entries: [{level, title, page, end_page}]}.
        #[arg(long)]
        json: bool,
        /// Password of an encrypted PDF.
        #[arg(long, value_name = "PASSWORD")]
        password: Option<String>,
    },
    /// Where a term appears: page, section and the sentence or table row (with its header).
    Find {
        /// PDF file to search.
        file: PathBuf,
        /// Words or phrases to look for (any of them); case, accents and spacing are ignored.
        #[arg(required = true, value_name = "TERM")]
        terms: Vec<String>,
        /// Pages to search: "3", "2-4", "1,5-7". Default: all.
        #[arg(long)]
        pages: Option<String>,
        /// Hits to show.
        #[arg(long, default_value_t = find::DEFAULT_MAX as u32, value_parser = clap::value_parser!(u32).range(1..=1000))]
        max: u32,
        /// Print JSON (one line): {schema, source, terms, total_hits, shown, hits: [...]}.
        #[arg(long)]
        json: bool,
        /// Password of an encrypted PDF.
        #[arg(long, value_name = "PASSWORD")]
        password: Option<String>,
    },
    /// Debug: what the PDF engine sees (text objects, fonts, images, paths, tags).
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
        /// Show marked-content marks (MCID, ActualText, Alt, E) per object; with --chars,
        /// also the object and ActualText of each char.
        #[arg(long)]
        marks: bool,
        /// List every image object (also inside forms): pixels, dpi, filters, data hash,
        /// mask, MCID and its structure element; then the images repeated in the document.
        #[arg(long)]
        images: bool,
        /// Password of an encrypted PDF.
        #[arg(long, value_name = "PASSWORD")]
        password: Option<String>,
    },
    /// Debug: the layout blocks (characters grouped into words, lines, blocks).
    Blocks {
        /// PDF file to inspect.
        file: PathBuf,
        /// Pages to show, 1-based (e.g. "1", "2-4"). Default: all.
        #[arg(long)]
        pages: Option<String>,
        /// Also print each line with its words, positions and style changes.
        #[arg(long)]
        words: bool,
        /// Print the raw characters (as PDFium reports them) instead of blocks.
        #[arg(long)]
        chars: bool,
        /// Password of an encrypted PDF.
        #[arg(long, value_name = "PASSWORD")]
        password: Option<String>,
    },
    /// MCP server on stdio (tools pdf_info, pdf_toc, pdf_search, pdf_to_markdown); logs go to stderr.
    Mcp,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            // Codes of decision 0007; anything else (PDFium missing, write errors) is 1.
            ExitCode::from(e.downcast_ref::<PdfError>().map_or(1, PdfError::exit_code))
        }
    }
}

/// `--pages` parsing, as a usage error (exit 2) that shows the accepted syntax.
fn pages(spec: Option<&str>) -> Result<Option<Vec<pdfium_render::prelude::PdfPageIndex>>> {
    dump::parse_pages(spec).map_err(|e| {
        PdfError::Usage(format!(
            "invalid --pages: {e}; use 1-based pages like \"3\", \"2-4\" or \"1,5-7\""
        ))
        .into()
    })
}

/// Usage error (exit 2) when neither a file nor a subcommand is given.
const NO_INPUT: &str = "no input file: run `pdfsift <file.pdf>` (see `pdfsift --help`)";

fn run(cli: Cli) -> Result<()> {
    // Every command that reads a PDF runs under the stall watchdog (achado 035).
    match &cli.command {
        None => {
            if let Some(f) = &cli.file {
                watchdog::arm(Some(&f.display().to_string()));
            }
        }
        Some(
            Command::Info { file, .. }
            | Command::Toc { file, .. }
            | Command::Find { file, .. }
            | Command::Dump { file, .. }
            | Command::Blocks { file, .. },
        ) => watchdog::arm(Some(&file.display().to_string())),
        Some(Command::Mcp) => {
            watchdog::arm(None);
            watchdog::idle();
        }
    }
    match cli.command {
        None => {
            let Some(file) = cli.file else {
                return Err(PdfError::Usage(NO_INPUT.into()).into());
            };
            let opts = convert::Options {
                pages: pages(cli.pages.as_deref())?,
                password: cli.password,
                output: cli.output,
                page_markers: !cli.no_page_markers,
                quiet: cli.quiet,
                images: (!cli.no_images).then_some(cli.assets),
                image_stats: cli.image_stats,
                json: cli.json,
                line_breaks: match cli.line_breaks {
                    LineBreaks::Joined => convert::LineBreaks::Joined,
                    LineBreaks::Sentence => convert::LineBreaks::Sentence,
                },
                heading_source: match cli.heading_source {
                    Headings::Auto => markdown::HeadingSource::Auto,
                    Headings::Outline => markdown::HeadingSource::Outline,
                    Headings::Tags => markdown::HeadingSource::Tags,
                    Headings::Typography => markdown::HeadingSource::Typography,
                },
            };
            convert::run(&file, &opts)
        }
        Some(Command::Info {
            file,
            json,
            password,
        }) => {
            let info = info::info(&file, password.as_deref())?;
            let text = if json {
                json::to_line(info::SCHEMA, &info)
            } else {
                info.to_text()
            };
            convert::write_stdout(text.as_bytes())
        }
        Some(Command::Toc {
            file,
            json,
            password,
        }) => {
            let t = toc::toc(&file, password.as_deref())?;
            let out = if json {
                json::to_line(toc::SCHEMA, &t)
            } else {
                toc::text(&t)
            };
            convert::write_stdout(out.as_bytes())
        }
        Some(Command::Find {
            file,
            terms,
            pages,
            max,
            json,
            password,
        }) => {
            let opts = find::Options {
                pages: self::pages(pages.as_deref())?,
                password,
            };
            find::run(&file, &terms, max as usize, json, &opts)
        }
        Some(Command::Dump {
            file,
            pages,
            paths,
            no_tags,
            chars,
            region,
            marks,
            images,
            password,
        }) => {
            let opts = dump::Options {
                pages: self::pages(pages.as_deref())?,
                paths,
                tags: !no_tags,
                chars,
                region: dump::parse_region(region.as_deref())?,
                marks,
                images,
                password,
            };
            dump::run(&file, &opts)
        }
        Some(Command::Blocks {
            file,
            pages,
            words,
            chars,
            password,
        }) => {
            let opts = blocks::Options {
                pages: self::pages(pages.as_deref())?,
                words,
                chars,
                password,
            };
            blocks::run(&file, &opts)
        }
        Some(Command::Mcp) => mcp::run(),
    }
}
