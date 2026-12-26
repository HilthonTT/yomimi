use std::path::PathBuf;
use std::time::Duration;

use clap::{Args, Parser, Subcommand, ValueEnum};
use yomimi_core::{Grouping, OutputFormat};

/// Follow and download manga from the command line.
///
/// Uses the library, settings and extensions of the yomimi desktop app on this computer. Without
/// a command it opens a menu.
#[derive(Parser)]
#[command(name = "yomimi-cli", version)]
pub struct Cli {
    /// Keep the library, settings and downloads in this folder instead of the desktop app's
    #[arg(long, global = true, env = "YOMIMI_DATA_DIR", value_name = "DIR")]
    pub data_dir: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Search every source for a title
    Search(Search),
    /// Follow a title from the link to its page
    Add(Add),
    /// List the titles you follow
    List {
        #[arg(long)]
        json: bool,
    },
    /// List the chapters of a title
    Chapters {
        /// A title, its number in `list` like "#2", or a link
        target: String,
        #[arg(long)]
        json: bool,
    },
    /// Change how a title is followed
    Edit(Edit),
    /// Stop following a title. Downloaded files are kept
    Remove {
        /// A title, or its number in `list` like "#2"
        target: String,
    },
    /// Look for new chapters of the titles you follow, and download them
    Check(Check),
    /// Download chosen chapters of a title
    Download(Download),
    /// Show downloads that failed, retry them or clear them
    Failed {
        #[command(subcommand)]
        action: Option<FailedAction>,
    },
    /// List sources, or install and remove extensions
    Sources {
        #[command(subcommand)]
        action: Option<SourcesAction>,
    },
    /// Show or change settings
    Config {
        #[command(subcommand)]
        action: Option<ConfigAction>,
    },
    /// Send books to a Kindle by email
    Kindle {
        #[command(subcommand)]
        action: KindleAction,
    },
    /// Show where everything is and what's waiting
    Status,
    /// Keep running, and download new chapters every few hours
    Watch {
        /// Time between checks, like 6h or 1h30m. At least 15m
        #[arg(long, default_value = "6h", value_parser = every)]
        every: Duration,
        /// Wait up to this much longer, at random
        #[arg(long, default_value = "0m", value_parser = duration)]
        jitter: Duration,
    },
    /// Print a script that completes commands in your shell
    Completion { shell: clap_complete::Shell },
}

#[derive(Args)]
pub struct Search {
    pub query: String,
    /// Search only this source
    #[arg(long, value_name = "ID")]
    pub source: Option<String>,
    /// Results to show per source
    #[arg(long, default_value_t = 5)]
    pub limit: usize,
    /// Follow this result without asking
    #[arg(long, value_name = "N", conflicts_with = "json")]
    pub add: Option<usize>,
    #[command(flatten)]
    pub start: Start,
    #[arg(long)]
    pub json: bool,
}

/// Where following a title starts. Without one of these, only chapters that come out from now on
/// count as new.
#[derive(Args, Default, Clone, Copy)]
#[group(multiple = false)]
pub struct Start {
    /// Chapters from this one on count as new
    #[arg(long, value_name = "CHAPTER")]
    pub from: Option<f64>,
    /// Every chapter counts as new
    #[arg(long)]
    pub all: bool,
}

#[derive(Args)]
pub struct Add {
    /// The address of the title's page
    pub link: String,
    /// Use this name for the title and its folder
    #[arg(long)]
    pub title: Option<String>,
    #[command(flatten)]
    pub start: Start,
    /// The same title on another source, for chapters that are late or fail
    #[arg(long, value_name = "LINK")]
    pub backup: Option<String>,
    /// Days to wait for the main source before using the backup
    #[arg(long, default_value_t = 2, value_name = "DAYS")]
    pub backup_days: u32,
    /// Only download new chapters when the title is named in `check`
    #[arg(long)]
    pub manual: bool,
}

#[derive(Args)]
pub struct Edit {
    /// A title, or its number in `list` like "#2"
    pub target: String,
    #[command(flatten)]
    pub start: Start,
    /// The same title on another source, for chapters that are late or fail
    #[arg(long, value_name = "LINK", conflicts_with = "no_backup")]
    pub backup: Option<String>,
    #[arg(long)]
    pub no_backup: bool,
    /// Days to wait for the main source before using the backup
    #[arg(long, value_name = "DAYS")]
    pub backup_days: Option<u32>,
    /// Download new chapters when everything is checked
    #[arg(long, conflicts_with = "manual")]
    pub auto: bool,
    /// Only download new chapters when the title is named in `check`
    #[arg(long)]
    pub manual: bool,
}

#[derive(Args, Default)]
pub struct Check {
    /// Only this title: its name, or its number in `list` like "#2"
    pub target: Option<String>,
    /// Download without asking
    #[arg(long, conflicts_with = "dry_run")]
    pub download: bool,
    /// Only list new chapters, and remember nothing
    #[arg(long)]
    pub dry_run: bool,
    /// Count chapters from this one on as new, this time
    #[arg(long, value_name = "CHAPTER", requires = "target")]
    pub from: Option<f64>,
}

#[derive(Args)]
pub struct Download {
    /// A title you follow, its number in `list` like "#2", or a link to a title or chapter
    pub target: String,
    /// Which chapters, like 1-10 or 1,3,5-8 or 100- or all
    #[arg(long, short)]
    pub chapters: Option<String>,
    #[arg(long, value_enum)]
    pub format: Option<Format>,
    /// How chapters are put into files
    #[arg(long, value_enum)]
    pub group_by: Option<GroupBy>,
    /// Only chapters in this language, like en
    #[arg(long)]
    pub language: Option<String>,
    /// Prefer this scanlation group
    #[arg(long)]
    pub group: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Format {
    Cbz,
    Epub,
    Pdf,
    /// A folder of images
    Raw,
}

impl From<Format> for OutputFormat {
    fn from(f: Format) -> Self {
        match f {
            Format::Cbz => OutputFormat::Cbz,
            Format::Epub => OutputFormat::Epub,
            Format::Pdf => OutputFormat::Pdf,
            Format::Raw => OutputFormat::Raw,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum GroupBy {
    Chapter,
    Volume,
    /// Everything in one file
    Bundle,
}

impl From<GroupBy> for Grouping {
    fn from(g: GroupBy) -> Self {
        match g {
            GroupBy::Chapter => Grouping::Chapter,
            GroupBy::Volume => Grouping::Volume,
            GroupBy::Bundle => Grouping::Bundle,
        }
    }
}

#[derive(Subcommand)]
pub enum FailedAction {
    /// Download them again
    Retry,
    /// Forget them
    Clear,
}

#[derive(Subcommand)]
pub enum SourcesAction {
    /// List the sources
    List {
        #[arg(long)]
        json: bool,
    },
    /// List the extensions of a repository
    Repo {
        /// The address of its index.json. Without it, the one in your settings
        url: Option<String>,
    },
    /// Install an extension from a link, a .lua file, or its id in your repository
    Install { extension: String },
    /// Uninstall an extension
    Remove { id: String },
    /// Turn a source on
    On { id: String },
    /// Turn a source off
    Off { id: String },
}

#[derive(Subcommand)]
pub enum ConfigAction {
    /// List the settings the command line uses
    List,
    /// Show one setting, like downloads.format
    Get { key: String },
    /// Change one setting, like `downloads.format epub`
    Set { key: String, value: String },
}

#[derive(Subcommand)]
pub enum KindleAction {
    /// Save the password of the email account that sends the books
    Password,
    /// Sign in to the mail server without sending anything
    Test,
    /// Send a PDF or EPUB file
    Send { file: PathBuf },
}

/// Reads times like 90m, 6h or 1h30m.
fn duration(s: &str) -> Result<Duration, String> {
    let bad = || format!("{s:?} isn't a time. Write it like 90m, 6h or 1h30m");
    let mut seconds = 0u64;
    let mut number = String::new();
    for c in s.trim().chars() {
        if c.is_ascii_digit() {
            number.push(c);
            continue;
        }
        let unit = match c {
            'd' => 86_400,
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => return Err(bad()),
        };
        let n: u64 = std::mem::take(&mut number).parse().map_err(|_| bad())?;
        seconds = n
            .checked_mul(unit)
            .and_then(|n| seconds.checked_add(n))
            .filter(|n| *n <= 365 * 86_400)
            .ok_or_else(bad)?;
    }
    if !number.is_empty() || s.trim().is_empty() {
        return Err(bad());
    }
    Ok(Duration::from_secs(seconds))
}

fn every(s: &str) -> Result<Duration, String> {
    let d = duration(s)?;
    if d < Duration::from_secs(15 * 60) {
        return Err("sources shouldn't be asked more often than every 15m".into());
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn arguments_are_consistent() {
        Cli::command().debug_assert();
        assert!(Cli::try_parse_from(["yomimi-cli", "check", "--from", "3"]).is_err());
        assert!(Cli::try_parse_from(["yomimi-cli", "add", "x", "--from", "3", "--all"]).is_err());
    }

    #[test]
    fn reads_times() {
        assert_eq!(duration("1h30m"), Ok(Duration::from_secs(5400)));
        assert_eq!(duration("0m"), Ok(Duration::ZERO));
        for bad in ["", "6", "h", "6x", "-1h", "99999999999999999999h", "9999d"] {
            assert!(duration(bad).is_err(), "{bad}");
        }
        assert!(every("5m").is_err() && every("15m").is_ok());
    }
}
