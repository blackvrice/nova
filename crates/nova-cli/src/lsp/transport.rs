use serde_json::Value;
use std::io::{self, BufRead, Read, Write};

const MAX_HEADER: u64 = 8192;
const MAX_MESSAGE: usize = 16 * 1024 * 1024;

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
