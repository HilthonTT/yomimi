//! Runs the download queue.

use std::sync::atomic::AtomicBool;

use futures::StreamExt;
use futures::stream::FuturesUnordered;
use yomimi_core::{DownloadSettings, Grouping};
use yomimi_engine::download::{self, Engine};
use yomimi_store::DownloadJob;

use crate::Outcome;
use crate::app::{App, count};
use crate::args::FailedAction;

#[derive(Default)]
pub struct Finished {
    pub done: usize,
    pub failed: Vec<DownloadJob>,
    pub stopped: bool,
    /// Another yomimi runs the queue, so it does the downloading.
    pub elsewhere: bool,
}

impl Finished {
    pub fn outcome(&self) -> Outcome {
        if self.stopped {
            Outcome::Stopped
        } else if self.failed.is_empty() {
            Outcome::Done
        } else {
            Outcome::Partly
        }
    }

    pub fn print(&self) {
        if self.elsewhere {
            println!("yomimi is already running here, so it will do the downloading.");
        } else if self.stopped {
            println!("Stopped. The rest stays in the queue for next time.");
        } else if !self.failed.is_empty() {
            println!(
                "{} downloaded, {} failed. Try again with `yomimi-cli failed retry`.",
                count(self.done, "file"),
                self.failed.len()
            );
        } else if self.done > 0 {
            println!("{} downloaded.", count(self.done, "file"));
        }
    }
}

/// Resolves when the program is asked to stop.
pub async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

fn label(job: &DownloadJob) -> String {
    let d = &job.download;
    format!("{} {}", d.series.as_deref().unwrap_or(&d.title), d.label)
}

enum Work {
    Saved,
    /// It was there already, or removed from the queue meanwhile.
    Skipped,
    Failed(String),
}

async fn work(app: &App, job: &DownloadJob) -> anyhow::Result<Work> {
    let engine = Engine {
        store: &app.store,
        pages: &app.pages,
        downloads: &app.downloads,
        progress: &|| {},
    };
    let cancel = AtomicBool::new(false);
    let wrote = download::run(&engine, app.source(&job.source_id), job, &cancel).await;
    if wrote {
        println!("  saved {}", job.download.path);
        if let Some(problem) = download::run_post_command(&app.store, job).await {
            eprintln!("  {}: {problem}", label(job));
        }
        match yomimi_engine::kindle::after_download(&app.data, &app.settings.kindle, job).await {
            Ok(true) => println!("  sent {} to your Kindle", label(job)),
            Ok(false) => {}
            Err(e) => eprintln!("  {}: couldn't send to Kindle: {e:#}", label(job)),
        }
        return Ok(Work::Saved);
    }
    Ok(match app.store.download(&job.download.id).await? {
        Some(d) if d.state == "failed" => Work::Failed(d.error.unwrap_or_default()),
        Some(d) if d.state == "done" => {
            println!("  already have {}", d.path);
            Work::Skipped
        }
        _ => Work::Skipped,
    })
}

/// Downloads everything that's queued. Being stopped puts unfinished downloads back.
pub async fn drain(app: &App) -> anyhow::Result<Finished> {
    app.check_online()?;
    let Some(_lock) = yomimi_engine::lock_queue(&app.data)? else {
        return Ok(Finished {
            elsewhere: true,
            ..Default::default()
        });
    };
    app.store.requeue_interrupted().await?;
    let mut finished = Finished::default();
    let limit = app.settings.downloads.clone().clamped().chapter_concurrency as usize;
    {
        let mut running = FuturesUnordered::new();
        let stop = stop_signal();
        tokio::pin!(stop);
        loop {
            while running.len() < limit {
                let Some(job) = app.store.next_queued().await? else {
                    break;
                };
                running.push(async move {
                    let res = work(app, &job).await;
                    (job, res)
                });
            }
            let next = tokio::select! {
                next = running.next() => next,
                () = &mut stop => {
                    finished.stopped = true;
                    break;
                }
            };
            let Some((job, res)) = next else { break };
            match res? {
                Work::Saved => finished.done += 1,
                Work::Skipped => {}
                Work::Failed(error) => {
                    eprintln!("  failed {}: {error}", label(&job));
                    finished.failed.push(job);
                }
            }
        }
    }
    if finished.stopped {
        app.store.requeue_interrupted().await?;
    }
    if let Err(e) = app.pages.evict() {
        eprintln!("couldn't tidy the page cache: {e:#}");
    }
    Ok(finished)
}

pub fn options(app: &App) -> DownloadSettings {
    app.settings.downloads.clone()
}

pub async fn failed(app: &App, action: Option<FailedAction>) -> anyhow::Result<Outcome> {
    let mut jobs = app.store.jobs().await?;
    jobs.retain(|j| j.download.state == "failed");
    if jobs.is_empty() {
        println!("No failed downloads.");
        return Ok(Outcome::Done);
    }
    match action {
        None => {
            for j in &jobs {
                println!(
                    "{}: {}",
                    label(j),
                    j.download.error.as_deref().unwrap_or("unknown problem")
                );
            }
            Ok(Outcome::Done)
        }
        Some(FailedAction::Retry) => {
            app.check_online()?;
            for j in &jobs {
                app.store.requeue_download(&j.download.id).await?;
            }
            let finished = drain(app).await?;
            finished.print();
            Ok(finished.outcome())
        }
        Some(FailedAction::Clear) => {
            for j in &jobs {
                forget(app, j).await?;
            }
            println!("Cleared {}.", count(jobs.len(), "failed download"));
            Ok(Outcome::Done)
        }
    }
}

/// Removes a download and the pages it had so far.
pub async fn forget(app: &App, job: &DownloadJob) -> anyhow::Result<()> {
    app.store.delete_download(&job.download.id).await?;
    yomimi_engine::spool::Spool::new(&app.downloads, &job.download.id).clear();
    Ok(())
}

/// Whether a failed download can be replaced by the same chapter from another source.
pub fn replaceable(job: &DownloadJob) -> bool {
    job.download.kind == Grouping::Chapter && job.items.iter().all(|i| i.number != 0.0)
}
