//! Blocking `Read + Seek` over an HTTP URL with range requests, so the MKV
//! subtitle reader can run against direct streams.

use std::collections::BTreeMap;
use std::io::{self, Read, Seek, SeekFrom};

use futures::TryStreamExt;
use reqwest::header::{CONTENT_RANGE, RANGE};
use tokio::runtime::Handle;
use tokio_util::io::{StreamReader, SyncIoBridge};

/// Forward jumps up to this size read through the open response instead of starting a new request.
const SKIP_BY_READING: u64 = 1 << 20;

pub struct HttpReader {
    client: reqwest::Client,
    url: String,
    headers: BTreeMap<String, String>,
    rt: Handle,
    pos: u64,
    len: Option<u64>,
    body: Option<Box<dyn Read + Send>>,
}

impl HttpReader {
    pub fn new(
        client: reqwest::Client,
        url: String,
        headers: BTreeMap<String, String>,
        rt: Handle,
    ) -> Self {
        Self {
            client,
            url,
            headers,
            rt,
            pos: 0,
            len: None,
            body: None,
        }
    }

    fn open(&mut self) -> io::Result<()> {
        let mut req = self
            .client
            .get(&self.url)
            .header(RANGE, format!("bytes={}-", self.pos));
        for (k, v) in &self.headers {
            req = req.header(k, v);
        }
        let res = self.rt.block_on(req.send()).map_err(io::Error::other)?;
        let status = res.status().as_u16();
        if status == 416 {
            self.body = Some(Box::new(io::empty()));
            return Ok(());
        }
        if status == 200 && self.pos > 0 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "server ignores range requests",
            ));
        }
        if !(200..300).contains(&status) {
            return Err(io::Error::other(format!("HTTP {status}")));
        }
        let total = res
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next())
            .and_then(|v| v.parse().ok());
        self.len = total
            .or(if status == 200 {
                res.content_length()
            } else {
                None
            })
            .or(self.len);
        let stream = Box::pin(res.bytes_stream().map_err(io::Error::other));
        self.body = Some(Box::new(SyncIoBridge::new_with_handle(
            StreamReader::new(stream),
            self.rt.clone(),
        )));
        Ok(())
    }
}

impl Read for HttpReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.body.is_none() {
            self.open()?;
        }
        let n = self.body.as_mut().unwrap().read(buf)?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for HttpReader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(n) => n as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
            SeekFrom::End(d) => {
                if self.len.is_none() {
                    self.open()?;
                }
                let len = self
                    .len
                    .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "unknown length"))?;
                len as i128 + d as i128
            }
        };
        let target = u64::try_from(target)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "seek before start"))?;
        if target == self.pos {
            return Ok(target);
        }
        if target > self.pos
            && target - self.pos <= SKIP_BY_READING
            && let Some(body) = self.body.as_mut()
        {
            let want = target - self.pos;
            let got = io::copy(&mut body.take(want), &mut io::sink())?;
            self.pos += got;
            if got == want {
                return Ok(target);
            }
        }
        self.body = None;
        self.pos = target;
        Ok(target)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// Minimal HTTP server that honours `Range: bytes=N-`.
    pub(crate) async fn serve(data: Arc<Vec<u8>>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let data = data.clone();
                tokio::spawn(async move {
                    let mut req = vec![];
                    let mut buf = [0u8; 1024];
                    while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                        let Ok(n) = sock.read(&mut buf).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        req.extend_from_slice(&buf[..n]);
                    }
                    let req = String::from_utf8_lossy(&req).to_ascii_lowercase();
                    let start: usize = req
                        .lines()
                        .find_map(|l| l.strip_prefix("range: bytes="))
                        .and_then(|r| r.trim_end_matches('-').parse().ok())
                        .unwrap_or(0);
                    let head = if start >= data.len() {
                        format!(
                            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\n\r\n",
                            data.len()
                        )
                    } else {
                        format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            data.len() - 1,
                            data.len(),
                            data.len() - start
                        )
                    };
                    let _ = sock.write_all(head.as_bytes()).await;
                    if start < data.len() {
                        let _ = sock.write_all(&data[start..]).await;
                    }
                });
            }
        });
        format!("http://{addr}/file.mkv")
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn reads_and_seeks_over_http() {
        let data: Arc<Vec<u8>> = Arc::new((0..5_000_000u32).map(|i| (i % 251) as u8).collect());
        let url = serve(data.clone()).await;
        let rt = Handle::current();
        tokio::task::spawn_blocking(move || {
            let mut r = HttpReader::new(reqwest::Client::new(), url, BTreeMap::new(), rt);
            let mut buf = [0u8; 100];
            let mut check = |r: &mut HttpReader, at: usize| {
                r.read_exact(&mut buf).unwrap();
                assert_eq!(&buf[..], &data[at..at + 100], "at {at}");
            };
            check(&mut r, 0);
            assert_eq!(r.seek(SeekFrom::Current(5_000)).unwrap(), 5_100);
            check(&mut r, 5_100);
            assert_eq!(r.seek(SeekFrom::Start(3_000_000)).unwrap(), 3_000_000);
            check(&mut r, 3_000_000);
            assert_eq!(r.seek(SeekFrom::Start(10)).unwrap(), 10);
            check(&mut r, 10);
            assert_eq!(r.seek(SeekFrom::End(-100)).unwrap(), 4_999_900);
            check(&mut r, 4_999_900);
            assert_eq!(r.read(&mut buf).unwrap(), 0);
        })
        .await
        .unwrap();
    }
}
