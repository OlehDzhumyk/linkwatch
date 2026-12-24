//! Counts the payload bytes of an HTTP body, plain or chunked.

use crate::head::{BodyKind, PageSniff};

const MAX_CHUNK_LINE: usize = 1024;

#[derive(Debug, PartialEq)]
enum ChunkState {
    /// Reading the hex size line (accumulated bytes).
    Size(Vec<u8>),
    Data(u64),
    /// CRLF after chunk data; number of bytes still expected.
    DataEnd(u8),
    Done,
}

/// Counts payload bytes of a body as it streams in.
#[derive(Debug)]
pub(crate) struct BodyCounter {
    kind: BodyKind,
    chunk: ChunkState,
    pub(crate) sniff: PageSniff,
    pub(crate) bytes: u64,
}

impl BodyCounter {
    pub(crate) fn new(kind: BodyKind) -> Self {
        Self { kind, chunk: ChunkState::Size(Vec::new()), sniff: PageSniff::default(), bytes: 0 }
    }

    pub(crate) fn done(&self) -> bool {
        match self.kind {
            BodyKind::Length(l) => self.bytes >= l,
            BodyKind::Chunked => self.chunk == ChunkState::Done,
            BodyKind::UntilClose => false,
        }
    }

    /// Called at EOF; true if the body is complete.
    pub(crate) fn finish_on_eof(&self) -> bool {
        self.kind == BodyKind::UntilClose || self.done()
    }

    pub(crate) fn feed(&mut self, data: &[u8]) -> Result<(), String> {
        let left = match self.kind {
            BodyKind::Length(l) => l.saturating_sub(self.bytes),
            BodyKind::UntilClose => u64::MAX,
            BodyKind::Chunked => return self.feed_chunked(data),
        };
        self.count(&data[..(data.len() as u64).min(left) as usize])
    }

    fn count(&mut self, payload: &[u8]) -> Result<(), String> {
        self.bytes += payload.len() as u64;
        self.sniff.feed(payload)
    }

    fn feed_chunked(&mut self, mut data: &[u8]) -> Result<(), String> {
        while !data.is_empty() {
            match &mut self.chunk {
                ChunkState::Done => return Ok(()),
                ChunkState::Size(line) => {
                    let nl = data.iter().position(|&b| b == b'\n');
                    let end = nl.map(|i| i + 1).unwrap_or(data.len());
                    line.extend_from_slice(&data[..end]);
                    data = &data[end..];
                    if line.len() > MAX_CHUNK_LINE {
                        return Err("bad_chunk".into());
                    }
                    if nl.is_some() {
                        let size = parse_chunk_size(line)?;
                        self.chunk = if size == 0 { ChunkState::Done } else { ChunkState::Data(size) };
                    }
                }
                ChunkState::Data(left) => {
                    let take = (data.len() as u64).min(*left);
                    *left -= take;
                    if *left == 0 {
                        self.chunk = ChunkState::DataEnd(2);
                    }
                    self.count(&data[..take as usize])?;
                    data = &data[take as usize..];
                }
                ChunkState::DataEnd(left) => {
                    let expect: &[u8] = if *left == 2 { b"\r\n" } else { b"\n" };
                    if data[0] != expect[0] {
                        return Err("bad_chunk".into());
                    }
                    data = &data[1..];
                    *left -= 1;
                    if *left == 0 {
                        self.chunk = ChunkState::Size(Vec::new());
                    }
                }
            }
        }
        Ok(())
    }
}

/// "1a2b;ext=1\r\n" -> 0x1a2b.
fn parse_chunk_size(line: &[u8]) -> Result<u64, String> {
    let s = std::str::from_utf8(line).map_err(|_| "bad_chunk".to_string())?;
    let hex = s.split(';').next().unwrap_or_default().trim();
    if hex.is_empty() || hex.len() > 16 {
        return Err("bad_chunk".into());
    }
    u64::from_str_radix(hex, 16).map_err(|_| "bad_chunk".to_string())
}
