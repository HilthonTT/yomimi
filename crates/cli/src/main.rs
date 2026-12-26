//! yomimi on the command line: search, follow and download manga without the desktop app. It uses
//! the same library, settings, extensions and download queue.

mod app;
mod args;
mod check;
mod config;
mod library;
mod menu;
mod queue;
mod sources;
mod watch;

use std::process::ExitCode;

use args::{Cli, Command};
use clap::{CommandFactory, Parser};

use app::App;

/// What a command came to, when it isn't an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// Some chapters or titles failed.
    Partly,
    /// Stopped with Ctrl-C or by the system.
    Stopped,
}

impl From<Outcome> for ExitCode {
    fn from(o: Outcome) -> Self {
        match o {
            Outcome::Done => ExitCode::SUCCESS,
            Outcome::Partly => ExitCode::from(3),
            Outcome::Stopped => ExitCode::from(130),
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "error".into()),
        )
        .with_writer(std::io::stderr)
        .without_time()
        .init();
    let cli = Cli::parse();
    match start(cli).await {
        Ok(outcome) => outcome.into(),
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

async fn start(cli: Cli) -> anyhow::Result<Outcome> {
    let command = match cli.command {
        Some(Command::Completion { shell }) => {
            let mut command = Cli::command();
            clap_complete::generate(shell, &mut command, "yomimi-cli", &mut std::io::stdout());
            return Ok(Outcome::Done);
        }
        // Opens the library anew for each check, so changes made meanwhile count.
        Some(Command::Watch { every, jitter }) => {
            return watch::watch(cli.data_dir, every, jitter).await;
        }
        c => c,
    };
    let app = App::open(cli.data_dir).await?;
    match command {
        Some(c) => run(&app, c).await,
        None if app::interactive() => menu::menu(&app).await,
        None => {
            Cli::command().print_help()?;
            Ok(Outcome::Done)
        }
    }
}

pub async fn run(app: &App, command: Command) -> anyhow::Result<Outcome> {
    match command {
        Command::Search(a) => library::search(app, a).await,
        Command::Add(a) => library::add(app, a).await,
        Command::List { json } => library::list(app, json).await,
        Command::Chapters { target, json } => library::chapters(app, &target, json).await,
        Command::Edit(a) => library::edit(app, a).await,
        Command::Remove { target } => library::remove(app, &target).await,
        Command::Check(a) => check::check(app, a).await,
        Command::Download(a) => library::download(app, a).await,
        Command::Failed { action } => queue::failed(app, action).await,
        Command::Sources { action } => sources::sources(app, action).await,
        Command::Config { action } => config::config(app, action).await,
        Command::Kindle { action } => config::kindle(app, action).await,
        Command::Status => library::status(app).await,
        Command::Watch { .. } | Command::Completion { .. } => unreachable!("handled in start"),
    }
}
