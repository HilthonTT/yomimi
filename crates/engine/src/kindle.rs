//! Emails books to a Kindle, through Amazon's Send to Kindle addresses.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, bail, ensure};
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use yomimi_core::Kindle;
use yomimi_store::DownloadJob;

/// The name the email password is stored under.
pub const SECRET: &str = "smtp";
const PASSWORD: &str = "YOMIMI_SMTP_PASSWORD";

type Transport = AsyncSmtpTransport<Tokio1Executor>;

/// The email password, from the environment or else from the saved secrets.
pub async fn password(data: &Path) -> Option<String> {
    match std::env::var(PASSWORD) {
        Ok(p) if !p.trim().is_empty() => Some(p.trim().to_string()),
        _ => crate::token::load_secret(data, SECRET).await,
    }
}

fn address(text: &str, what: &str) -> anyhow::Result<Mailbox> {
    ensure!(
        !text.trim().is_empty(),
        "Set {what} first, in the Kindle settings."
    );
    text.trim()
        .parse()
        .with_context(|| format!("{what} isn't a valid email address"))
}

async fn transport(data: &Path, k: &Kindle) -> anyhow::Result<Transport> {
    let from = address(&k.from, "the address to send from")?;
    let password = password(data)
        .await
        .context("Set the email password first, in the Kindle settings.")?;
    let host = k.host.trim();
    // Port 465 is encrypted from the start. Everything else has to switch to encryption before
    // the password is sent.
    let builder = if k.port == 465 {
        Transport::relay(host)?
    } else {
        Transport::starttls_relay(host)?
    };
    Ok(builder
        .port(k.port)
        .credentials(Credentials::new(from.email.to_string(), password))
        .timeout(Some(Duration::from_secs(60)))
        .build())
}

/// Signs in to the mail server without sending anything.
pub async fn test(data: &Path, k: &Kindle) -> anyhow::Result<()> {
    address(&k.to, "the Kindle address")?;
    let ok = transport(data, k)
        .await?
        .test_connection()
        .await
        .context("Couldn't sign in to the mail server")?;
    ensure!(ok, "The mail server didn't accept the connection.");
    Ok(())
}

fn message(k: &Kindle, name: &str, mime: &str, bytes: Vec<u8>) -> anyhow::Result<Message> {
    let title = name.rsplit_once('.').map_or(name, |(t, _)| t);
    Ok(Message::builder()
        .from(address(&k.from, "the address to send from")?)
        .to(address(&k.to, "the Kindle address")?)
        .subject(title)
        .multipart(
            MultiPart::mixed()
                .singlepart(SinglePart::plain("Sent by yomimi.".to_string()))
                .singlepart(
                    Attachment::new(name.to_string()).body(bytes, ContentType::parse(mime)?),
                ),
        )?)
}

pub async fn send(data: &Path, k: &Kindle, file: &Path) -> anyhow::Result<()> {
    let name = file
        .file_name()
        .context("that isn't a file")?
        .to_string_lossy()
        .into_owned();
    let ext = file
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mime = match ext.as_str() {
        "pdf" => "application/pdf",
        "epub" => "application/epub+zip",
        _ => bail!("Kindle only takes PDF and EPUB by email. Choose one of them as the format."),
    };
    let size = tokio::fs::metadata(file)
        .await
        .with_context(|| format!("couldn't read {}", file.display()))?
        .len();
    ensure!(
        size <= u64::from(k.max_mb) * 1024 * 1024,
        "{name} is {} MB, more than the {} MB that can be emailed.",
        size.div_ceil(1024 * 1024),
        k.max_mb
    );
    let message = message(k, &name, mime, tokio::fs::read(file).await?)?;
    transport(data, k)
        .await?
        .send(message)
        .await
        .context("The mail server didn't take the email")?;
    Ok(())
}

/// Sends a finished download when that's turned on. Returns whether it was sent.
pub async fn after_download(data: &Path, k: &Kindle, job: &DownloadJob) -> anyhow::Result<bool> {
    if !k.enabled {
        return Ok(false);
    }
    send(data, k, Path::new(&job.download.path)).await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Kindle {
        Kindle {
            to: "me@kindle.com".into(),
            from: "me@example.com".into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_book_is_attached() {
        let m = message(&settings(), "T - Ch 0001.pdf", "application/pdf", vec![1]).unwrap();
        let text = String::from_utf8(m.formatted()).unwrap();
        assert!(text.contains("Subject: T - Ch 0001\r\n"), "{text}");
        assert!(text.contains("filename=\"T - Ch 0001.pdf\""), "{text}");
        let empty = Kindle::default();
        assert!(message(&empty, "a.pdf", "application/pdf", vec![]).is_err());
    }

    #[tokio::test]
    async fn refuses_what_a_kindle_does_not_take() {
        let dir =
            std::env::temp_dir().join(format!("yomimi-kindle-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut k = settings();
        let e = send(&dir, &k, &dir.join("a.cbz")).await.unwrap_err();
        assert!(e.to_string().contains("PDF and EPUB"), "{e:#}");
        std::fs::write(dir.join("a.pdf"), [0; 10]).unwrap();
        k.max_mb = 0;
        let e = send(&dir, &k, &dir.join("a.pdf")).await.unwrap_err();
        assert!(e.to_string().contains("more than"), "{e:#}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
