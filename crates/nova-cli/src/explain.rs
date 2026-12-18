use super::Failure;
use std::ffi::OsString;

const CATALOG: &str = include_str!("explain.txt");

pub(super) fn execute(args: &[OsString], usage: &str) -> Result<u8, Failure> {
    let [arg] = args else {
        return Err((2, format!("usage: {usage}")));
    };
    let raw = arg.to_str().unwrap_or_default();
    let code = raw.strip_prefix(['n', 'N']).unwrap_or(raw);
    for row in CATALOG.lines() {
        let mut parts = row.splitn(4, '|');
        if parts.next() != Some(code) {
            continue;
        }
        let (Some(title), Some(advice), Some(example)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err((101, "invalid diagnostic catalog".into()));
        };
        let mut text = format!("N{code}  {title}\n\n{advice}\n");
        if !example.is_empty() {
            text.push_str(&format!("\nExample\n{example}\n"));
        }
        super::write_stdout(&text, "diagnostic explanation")?;
        return Ok(0);
    }
    Err((2, "unknown diagnostic code; try nova explain N2101".into()))
}
