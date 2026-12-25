//! The Cast message format: a four-byte length, then a protobuf message with six fields.
//! It's small and hasn't changed since 2013, so it's written out here.

use anyhow::{Context, bail, ensure};
use tokio::io::{AsyncRead, AsyncReadExt};

/// The longest message a device accepts.
const MAX: usize = 64 * 1024;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    pub source: String,
    pub destination: String,
    pub namespace: String,
    pub payload: String,
}

fn varint(out: &mut Vec<u8>, mut n: usize) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

fn read_varint(b: &mut &[u8]) -> anyhow::Result<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = b.split_first().context("the message is cut short")?;
        *b = rest;
        n |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(n);
        }
    }
    bail!("a number in the message is too long")
}

impl Message {
    /// The message with its length in front, ready to send.
    pub fn encode(&self) -> anyhow::Result<Vec<u8>> {
        // Fields 1 (version 2.1.0) and 5 (text payload) are both 0.
        let mut body = vec![0x08, 0];
        for (field, text) in [
            (2, &self.source),
            (3, &self.destination),
            (4, &self.namespace),
        ] {
            body.push(field << 3 | 2);
            varint(&mut body, text.len());
            body.extend(text.as_bytes());
        }
        body.extend([0x28, 0, 6 << 3 | 2]);
        varint(&mut body, self.payload.len());
        body.extend(self.payload.as_bytes());
        ensure!(body.len() <= MAX, "the message is too long");
        let mut out = (body.len() as u32).to_be_bytes().to_vec();
        out.extend(body);
        Ok(out)
    }

    fn decode(mut b: &[u8]) -> anyhow::Result<Self> {
        let mut m = Self::default();
        while !b.is_empty() {
            let key = read_varint(&mut b)?;
            match key & 7 {
                0 => {
                    read_varint(&mut b)?;
                }
                2 => {
                    let len = usize::try_from(read_varint(&mut b)?)?;
                    let (value, rest) = b
                        .split_at_checked(len)
                        .context("the message is cut short")?;
                    b = rest;
                    let text = || String::from_utf8_lossy(value).into_owned();
                    match key >> 3 {
                        2 => m.source = text(),
                        3 => m.destination = text(),
                        4 => m.namespace = text(),
                        6 => m.payload = text(),
                        _ => {}
                    }
                }
                other => bail!("unexpected wire type {other}"),
            }
        }
        Ok(m)
    }

    pub async fn read<R: AsyncRead + Unpin>(r: &mut R) -> anyhow::Result<Self> {
        let len = r.read_u32().await? as usize;
        ensure!(len <= MAX, "the message is too long");
        let mut body = vec![0; len];
        r.read_exact(&mut body).await?;
        Self::decode(&body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn messages_survive_the_trip() {
        let m = Message {
            source: "sender-0".into(),
            destination: "receiver-0".into(),
            namespace: "urn:x-cast:com.google.cast.media".into(),
            payload: "é".repeat(300),
        };
        let bytes = m.encode().unwrap();
        assert_eq!(Message::read(&mut bytes.as_slice()).await.unwrap(), m);
        assert!(Message::read(&mut &bytes[..40]).await.is_err());
        assert!(
            Message {
                payload: "x".repeat(MAX),
                ..m
            }
            .encode()
            .is_err()
        );
    }

    #[test]
    fn matches_the_known_encoding() {
        let m = Message {
            source: "a".into(),
            destination: "b".into(),
            namespace: "c".into(),
            payload: "{}".into(),
        };
        assert_eq!(
            m.encode().unwrap()[4..],
            [
                8, 0, 18, 1, b'a', 26, 1, b'b', 34, 1, b'c', 40, 0, 50, 2, b'{', b'}'
            ]
        );
    }

    #[test]
    fn broken_messages_are_errors() {
        for bad in [
            &[0x12, 5, b'a'][..],
            &[0x80],
            &[0x0d, 1, 2, 3, 4],
            &[0xff; 12],
        ] {
            assert!(Message::decode(bad).is_err(), "{bad:?}");
        }
    }
}
