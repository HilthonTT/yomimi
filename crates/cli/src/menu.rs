//! The menu shown when no command is given.

use crate::app::{App, ask};
use crate::args::{Check, Command, FailedAction, Search, Start};
use crate::{Outcome, run};

const MENU: &str = "
  1  My titles
  2  Find a title to follow
  3  Check for new chapters
  4  Stop following a title
  5  Retry failed downloads
  6  Sources
  q  Quit";

pub async fn menu(app: &App) -> anyhow::Result<Outcome> {
    loop {
        println!("{MENU}");
        let Some(choice) = ask("Choose:")? else {
            return Ok(Outcome::Done);
        };
        let command = match choice.as_str() {
            "1" => Command::List { json: false },
            "2" => match ask("Title:")? {
                Some(query) if !query.is_empty() => Command::Search(Search {
                    query,
                    source: None,
                    limit: 5,
                    add: None,
                    start: Start::default(),
                    json: false,
                }),
                _ => continue,
            },
            "3" => Command::Check(Check::default()),
            "4" => match ask("Title, or its number like #2:")? {
                Some(target) if !target.is_empty() => Command::Remove { target },
                _ => continue,
            },
            "5" => Command::Failed {
                action: Some(FailedAction::Retry),
            },
            "6" => Command::Sources { action: None },
            "q" | "Q" => return Ok(Outcome::Done),
            _ => continue,
        };
        // A mistake or a source that's down shouldn't close the menu.
        match Box::pin(run(app, command)).await {
            Ok(Outcome::Stopped) => return Ok(Outcome::Stopped),
            Ok(_) => {}
            Err(e) => eprintln!("error: {e:#}"),
        }
    }
}
