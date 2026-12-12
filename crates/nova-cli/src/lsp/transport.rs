use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{mpsc::SyncSender, Arc, Weak};

const MAX_HEADER: u64 = 8192;
const MAX_MESSAGE: usize = 16 * 1024 * 1024;
pub(super) const PENDING_MESSAGES: usize = 4;

const PENDING: u8 = 0;
const CANCELLED: u8 = 1;
const REPLIED: u8 = 2;

#[derive(Default)]
pub(super) struct Cancellation(AtomicU8);

impl Cancellation {
    fn cancel(&self) {
        let _ = self
            .0
            .compare_exchange(PENDING, CANCELLED, Ordering::AcqRel, Ordering::Acquire);
    }

    pub(super) fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire) == CANCELLED
    }

    /// Decide which response wins before writing any bytes to stdout.
    pub(super) fn finish(&self) -> bool {
        self.0.swap(REPLIED, Ordering::AcqRel) == CANCELLED
    }
}

#[derive(Ord, PartialOrd, Eq, PartialEq)]
enum RequestId {
    Number(i64),
    Text(String),
}

impl RequestId {
    fn read(value: &Value) -> Option<Self> {
        value
            .as_i64()
            .map(Self::Number)
            .or_else(|| value.as_str().map(|text| Self::Text(text.into())))
    }
}

pub(super) enum Message {
    Parsed {
        value: Value,
        cancellation: Option<Arc<Cancellation>>,
    },
    InvalidJson,
}

pub(super) fn receive(
    reader: &mut impl BufRead,
    output: &SyncSender<io::Result<Message>>,
) -> io::Result<()> {
    let mut pending = BTreeMap::<RequestId, Weak<Cancellation>>::new();
    while let Some(bytes) = read(reader)? {
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            if output.send(Ok(Message::InvalidJson)).is_err() {
                return Ok(());
            }
            continue;
        };
        pending.retain(|_, token| token.strong_count() != 0);
        let id = value.get("id");
        let method = value.get("method").and_then(Value::as_str);
        let version_ok = value.get("jsonrpc").and_then(Value::as_str) == Some("2.0");
        if version_ok && id.is_none() && method == Some("$/cancelRequest") {
            if let Some(token) = value
                .pointer("/params/id")
                .and_then(RequestId::read)
                .and_then(|id| pending.get(&id)?.upgrade())
            {
                token.cancel();
            }
            continue;
        }
        let exit = version_ok && id.is_none() && method == Some("exit");
        let cancellation = if version_ok && method.is_some() {
            id.and_then(RequestId::read).map(|id| {
                let token = Arc::new(Cancellation::default());
                pending.insert(id, Arc::downgrade(&token));
                token
            })
        } else {
            None
        };
        if output
            .send(Ok(Message::Parsed {
                value,
                cancellation,
            }))
            .is_err()
            || exit
        {
            return Ok(());
        }
    }
    Ok(())
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub(super) fn read(reader: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut length = None;
    let mut budget = MAX_HEADER;
    loop {
        let mut line = vec![];
        let size = reader.take(budget).read_until(b'\n', &mut line)?;
        if size == 0 && budget == MAX_HEADER {
            return Ok(None);
        }
        budget -= size as u64;
        if line == b"\r\n" {
            break;
        }
        if !line.ends_with(b"\r\n") || !line.is_ascii() || budget == 0 {
            return Err(invalid("invalid LSP header"));
        }
        let header = std::str::from_utf8(&line[..line.len() - 2]).expect("ASCII header");
        let (name, value) = header
            .split_once(':')
            .ok_or_else(|| invalid("invalid LSP header field"))?;
        if name.eq_ignore_ascii_case("content-length") {
            let size = value
                .trim()
                .parse::<usize>()
                .map_err(|_| invalid("invalid Content-Length"))?;
            if length.replace(size).is_some() || size == 0 || size > MAX_MESSAGE {
                return Err(invalid("duplicate or out-of-range Content-Length"));
            }
        }
    }
    let mut payload = vec![0; length.ok_or_else(|| invalid("missing Content-Length"))?];
    reader.read_exact(&mut payload)?;
    Ok(Some(payload))
}

pub(super) fn send(writer: &mut impl Write, message: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(message)?;
    write!(writer, "Content-Length: {}\r\n\r\n", bytes.len())?;
    writer.write_all(&bytes)?;
    writer.flush()
}
