//! Finding out whether a newer version has been released.

pub const LATEST_API: &str = "https://api.github.com/repos/y0u553fcsx/Voidcalc/releases/latest";
/// The page to download from. Always this one, whatever the reply says.
pub const LATEST_PAGE: &str = "https://github.com/y0u553fcsx/Voidcalc/releases/latest";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Seconds between automatic checks.
pub const INTERVAL: u64 = 24 * 3600;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Update {
    Unknown,
    Checking,
    Current,
    Failed,
    /// A newer version, such as `1.2.0`.
    Ready(String),
    /// Percent downloaded.
    Downloading(u8),
    /// The setup file is about to run.
    Installing,
    DownloadFailed(String),
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let mut parts = v.split('.');
    let mut next = || {
        let p = parts.next()?;
        p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse().ok())?
    };
    let v = [next()?, next()?, next()?];
    parts.next().is_none().then_some(v)
}

pub fn newer(v: &str, than: &str) -> bool {
    matches!((numbers(v), numbers(than)), (Some(a), Some(b)) if a > b)
}

/// Where the files of a version are.
pub fn files(v: &str) -> String {
    format!("https://github.com/y0u553fcsx/Voidcalc/releases/download/v{v}/")
}
pub fn setup_name(v: &str) -> String {
    format!("voidcalc-{v}-setup.exe")
}
/// The SHA-256 that a release's `SHA256SUMS.txt` gives for a file.
pub fn checksum(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, name) = l.trim().split_once(char::is_whitespace)?;
        let whole = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        (whole && name.trim_start_matches([' ', '*']) == file).then(|| hash.to_ascii_lowercase())
    })
}

/// The version in GitHub's description of the latest release.
pub fn parse(json: &str) -> Option<String> {
    let rest = &json[json.find("\"tag_name\"")? + 10..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let tag = &rest[..rest.find('"')?];
    let v = tag.strip_prefix('v').unwrap_or(tag);
    numbers(v).map(|_| v.to_string())
}
