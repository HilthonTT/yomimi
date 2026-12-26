//! Checks for new chapters again and again.

use std::path::PathBuf;
use std::time::Duration;

use tokio::time::Instant;

use crate::app::App;
use crate::args::Check;
use crate::queue::stop_signal;
use crate::{Outcome, check};

fn random_part(max: Duration) -> Duration {
    let share = uuid::Uuid::new_v4().as_u128() as u32;
    max.mul_f64(f64::from(share) / f64::from(u32::MAX))
}

async fn round(data_dir: Option<PathBuf>) -> anyhow::Result<Outcome> {
    let app = App::open(data_dir).await?;
    let args = Check {
        download: true,
        ..Default::default()
    };
    check::check(&app, args).await
}

pub async fn watch(
    data_dir: Option<PathBuf>,
    every: Duration,
    jitter: Duration,
) -> anyhow::Result<Outcome> {
    loop {
        let next = Instant::now() + every + random_part(jitter);
        println!("Checking for new chapters.");
        // A download that's stopped puts itself back in the queue. Anything else can just end.
        let result = tokio::select! {
            r = round(data_dir.clone()) => r,
            () = async { stop_signal().await; tokio::time::sleep(Duration::from_secs(5)).await } => {
                return Ok(Outcome::Stopped);
            }
        };
        match result {
            Ok(Outcome::Stopped) => return Ok(Outcome::Stopped),
            Ok(_) => {}
            // The next check may work, for example when the internet is back.
            Err(e) => eprintln!("error: {e:#}"),
        }
        let minutes = next.saturating_duration_since(Instant::now()).as_secs() / 60;
        println!("Next check in {} h {} min.", minutes / 60, minutes % 60);
        tokio::select! {
            () = tokio::time::sleep_until(next) => {}
            () = stop_signal() => return Ok(Outcome::Stopped),
        }
    }
}
