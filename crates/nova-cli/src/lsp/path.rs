use std::path::{Path, PathBuf};

/// Only local file documents participate in filesystem module discovery.
pub(super) fn decode(uri: &str) -> Option<PathBuf> {
    let suffix = uri.strip_prefix("file://")?;
    let path = if suffix.starts_with('/') {
        suffix
    } else {
        suffix.strip_prefix("localhost")?.strip_prefix('/')?;
        &suffix["localhost".len()..]
    };
    if path.starts_with("//") || path.contains(['?', '#', '\\']) {
        return None;
    }
    let mut decoded = Vec::new();
    let mut bytes = path.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            decoded.push((high * 16 + low) as u8);
        } else {
            decoded.push(byte);
        }
    }
    let text = String::from_utf8(decoded).ok()?;
    if text.contains(['\0', '\\']) || text.starts_with("//") {
        return None;
    }
    #[cfg(windows)]
    let text = text.strip_prefix('/')?;
    let path = PathBuf::from(text);
    path.is_absolute().then_some(path)
}

pub(super) fn encode(path: &Path) -> Option<String> {
    use std::fmt::Write;
    let text = path.to_str()?;
    #[cfg(windows)]
    let text = text
        .strip_prefix(r"\\?\")
        .unwrap_or(text)
        .replace('\\', "/");
    let mut uri = if text.starts_with('/') {
        "file://".to_owned()
    } else {
        "file:///".to_owned()
    };
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"/:-_.~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            write!(uri, "%{byte:02X}").unwrap();
        }
    }
    Some(uri)
}
