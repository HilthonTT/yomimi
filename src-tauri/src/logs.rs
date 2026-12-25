//! The app log: printed to the terminal, and kept in daily files for bug reports.

use std::io::{self, Write};
use std::path::Path;

use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

const DAYS_KEPT: usize = 7;

pub fn init(dir: &Path) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "info,librqbit=warn,librqbit_dht=warn,tracker_comms=warn".into());
    // The appender looks for old files before it creates the folder. It reports a failure below.
    let _ = std::fs::create_dir_all(dir);
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("yomimi")
        .filename_suffix("log")
        .max_log_files(DAYS_KEPT)
        .build(dir);
    let (file, problem) = match file {
        Ok(f) => (Some(f), None),
        Err(e) => (None, Some(e)),
    };
    tracing_subscriber::registry()
        .with(filter)
        .with(file.map(|f| fmt::layer().with_ansi(false).with_writer(Redacting(f))))
        .with(fmt::layer())
        .init();
    if let Some(e) = problem {
        tracing::warn!("couldn't open a log file in {}: {e}", dir.display());
    }
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("{info}");
        default(info);
    }));
}

/// People attach log files to bug reports, and some services put the key in the address.
struct Redacting<M>(M);

impl<'a, M: MakeWriter<'a>> MakeWriter<'a> for Redacting<M> {
    type Writer = RedactingWriter<M::Writer>;

    fn make_writer(&'a self) -> Self::Writer {
        RedactingWriter(self.0.make_writer())
    }
}

struct RedactingWriter<W>(W);

impl<W: Write> Write for RedactingWriter<W> {
    /// The formatter hands over one whole event at a time.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0
            .write_all(redact(&String::from_utf8_lossy(buf)).as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

const SECRETS: &[&str] = &[
    "token=",
    "apikey=",
    "api_key=",
    "passkey=",
    "password=",
    "secret=",
    "code=",
    "key=",
];

fn redact(text: &str) -> String {
    // ASCII lowercase keeps every byte position the same.
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some((start, name)) = SECRETS
        .iter()
        .filter_map(|s| lower[at..].find(s).map(|i| (at + i, s)))
        .min_by_key(|(i, _)| *i)
    {
        let value = start + name.len();
        let end = text[value..]
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '&' | '"' | '\'' | ')' | '#' | ',' | '>')
            })
            .map_or(text.len(), |i| value + i);
        out.push_str(&text[at..value]);
        if end > value {
            out.push_str("***");
        }
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::redact;

    #[test]
    fn hides_keys_in_addresses() {
        assert_eq!(
            redact("error for url (https://api.torbox.app/v1/dl?token=abc-123&torrent_id=5) é"),
            "error for url (https://api.torbox.app/v1/dl?token=***&torrent_id=5) é"
        );
        assert_eq!(
            redact("yomimi://auth#access_token=a.b.c&x=1 ApiKey=Zz"),
            "yomimi://auth#access_token=***&x=1 ApiKey=***"
        );
        assert_eq!(redact("nothing to hide"), "nothing to hide");
        assert_eq!(redact("token=\n"), "token=\n");
    }
}
