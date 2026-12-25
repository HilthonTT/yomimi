use serde::{Serialize, Serializer};

/// Commands return this so `?` works on anything and the frontend gets a readable string.
#[derive(Debug)]
pub struct Error(pub String);

impl<E: Into<anyhow::Error>> From<E> for Error {
    fn from(e: E) -> Self {
        Self(describe(&e.into()))
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn err<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error(msg.into()))
}

pub fn describe(e: &anyhow::Error) -> String {
    let mut parts = Vec::new();
    for cause in e.chain() {
        if let Some(r) = cause.downcast_ref::<reqwest::Error>() {
            parts.push(network(r));
            return parts.join(": ");
        }
        if let Some(io) = cause.downcast_ref::<std::io::Error>()
            && let Some(text) = file_problem(io)
        {
            parts.push(text.to_string());
            return parts.join(": ");
        }
        parts.push(cause.to_string());
    }
    format!("{e:#}")
}

fn network(e: &reqwest::Error) -> String {
    let host = e
        .url()
        .and_then(|u| u.host_str())
        .map(|h| h.trim_start_matches("www.").to_string());
    let site = host.clone().unwrap_or_else(|| "The site".into());
    if let Some(status) = e.status() {
        let code = status.as_u16();
        return match code {
            401 | 403 => format!(
                "{site} refused the request (HTTP {code}). The site may be blocking yomimi, or you may need to log in again."
            ),
            404 | 410 => format!(
                "{site} doesn't have this any more (HTTP {code}). It may have been moved or removed."
            ),
            429 => format!(
                "{site} is getting too many requests (HTTP 429). Wait a minute, then try again."
            ),
            500..=599 => {
                format!("{site} is having problems right now (HTTP {code}). Try again later.")
            }
            _ => format!("{site} answered with an error (HTTP {code})."),
        };
    }
    if e.is_timeout() {
        return format!(
            "{site} took too long to answer. Check your internet connection and try again."
        );
    }
    if e.is_connect() {
        return format!(
            "Couldn't connect to {}. Check your internet connection. The site may also be down or blocked on your network.",
            host.as_deref().unwrap_or("the site")
        );
    }
    if e.is_decode() || e.is_body() {
        return format!(
            "{site} sent a response yomimi couldn't read. The site may have changed, or the connection dropped."
        );
    }
    if e.is_redirect() {
        return format!("{site} redirected too many times. The link may be broken.");
    }
    format!(
        "The request to {} failed. Check your internet connection and try again.",
        host.as_deref().unwrap_or("the site")
    )
}

fn file_problem(e: &std::io::Error) -> Option<&'static str> {
    use std::io::ErrorKind as K;
    Some(match e.kind() {
        K::PermissionDenied => {
            "yomimi isn't allowed to use this file or folder. Check its permissions, or pick another folder."
        }
        K::StorageFull => "The disk is full. Free up some space and try again.",
        K::ReadOnlyFilesystem => "This drive is read-only. Pick a folder on another drive.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::describe;
    use anyhow::Context;

    #[test]
    fn keeps_context_and_explains_file_problems() {
        let io = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "os error 13");
        let e = Err::<(), _>(io).context("saving chapter 3").unwrap_err();
        assert_eq!(
            describe(&e),
            "saving chapter 3: yomimi isn't allowed to use this file or folder. Check its permissions, or pick another folder."
        );
    }

    #[test]
    fn other_errors_are_unchanged() {
        let e = anyhow::anyhow!("inner").context("outer");
        assert_eq!(describe(&e), "outer: inner");
    }

    #[tokio::test]
    async fn network_errors_name_the_site() {
        let e = reqwest::Client::new()
            .get("http://127.0.0.1:9/x")
            .send()
            .await
            .unwrap_err();
        let text = describe(&anyhow::Error::from(e).context("searching"));
        assert!(
            text.starts_with("searching: Couldn't connect to 127.0.0.1."),
            "{text}"
        );
    }
}
