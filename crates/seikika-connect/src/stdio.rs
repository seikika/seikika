//! Bounded, cancellation-safe reader for v1 connector stdout.

use serde_json::Value;
use std::io::{self, ErrorKind};
use tokio::io::{AsyncBufRead, AsyncBufReadExt};

/// Maximum encoded frame size in bytes, including an optional CR and excluding LF.
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

/// Reads one LF-terminated JSON value at a time, retaining partial data across waits.
pub struct FrameReader<R> {
    input: R,
    partial: Vec<u8>,
}

impl<R: AsyncBufRead + Unpin> FrameReader<R> {
    /// Wrap a buffered connector pipe.
    pub fn new(input: R) -> Self {
        Self {
            input,
            partial: Vec::new(),
        }
    }

    /// Return the decoded value and its wire size before LF, or `None` at a clean EOF.
    ///
    /// # Errors
    ///
    /// Invalid, oversized and unterminated frames end the session. Discard the reader after an error.
    pub async fn next_frame(&mut self) -> io::Result<Option<(Value, usize)>> {
        self.read_bounded(MAX_FRAME_BYTES).await
    }

    async fn read_bounded(&mut self, limit: usize) -> io::Result<Option<(Value, usize)>> {
        loop {
            let chunk = self.input.fill_buf().await?;
            if chunk.is_empty() {
                return if self.partial.is_empty() {
                    Ok(None)
                } else {
                    Err(io::Error::new(
                        ErrorKind::UnexpectedEof,
                        "unterminated connector frame",
                    ))
                };
            }
            let newline = chunk.iter().position(|byte| *byte == b'\n');
            let count = newline.unwrap_or(chunk.len());
            if count > limit - self.partial.len() {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    "connector frame exceeds byte limit",
                ));
            }
            self.partial.extend_from_slice(&chunk[..count]);
            self.input.consume(count + usize::from(newline.is_some()));
            if newline.is_some() {
                let len = self.partial.len();
                let message = serde_json::from_slice(&self.partial).map_err(|_| {
                    io::Error::new(ErrorKind::InvalidData, "invalid JSON connector frame")
                })?;
                self.partial.clear();
                return Ok(Some((message, len)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncWriteExt, BufReader};

    #[tokio::test]
    async fn exact_limit_crlf_and_multiple_frames() {
        let mut frames = FrameReader::new(&b"123\r\n45\n"[..]);
        assert_eq!(frames.read_bounded(4).await.unwrap(), Some((123.into(), 4)));
        assert_eq!(frames.read_bounded(4).await.unwrap(), Some((45.into(), 2)));
        assert_eq!(frames.next_frame().await.unwrap(), None);
        for bytes in [&b"12345\n"[..], b"123", b"x\n", b"\"\xff\"\n"] {
            assert!(FrameReader::new(bytes).read_bounded(4).await.is_err());
        }
    }

    #[tokio::test]
    async fn cancelling_a_pending_read_preserves_partial_utf8() {
        let (mut writer, input) = tokio::io::duplex(16);
        let mut frames = FrameReader::new(BufReader::new(input));
        writer.write_all(b"\"\xc3").await.unwrap();
        tokio::select! {
            biased;
            _ = frames.next_frame() => panic!("incomplete frame"),
            () = std::future::ready(()) => {},
        }
        writer.write_all(b"\xa9\"\n").await.unwrap();
        assert_eq!(frames.next_frame().await.unwrap(), Some(("é".into(), 4)));
    }
}
