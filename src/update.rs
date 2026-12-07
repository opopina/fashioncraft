//! Updates: the release manifest (`update.json`), the check against it and the in-place
//! install of a verified download.
//!
//! A release publishes `update.json` beside its files (`.github/workflows/fashioncraft-release.yml`):
//! the version, its tag, the release page and, for every file, its URL, byte size and SHA-256.
//! The check reads it from [`DEFAULT_URL`] (or `FASHIONCRAFT_UPDATE_URL`), with an `ETag` and a
//! 24-hour cache in `<session>/update-cache.json`; an automatic check that cannot reach the
//! network fails silently.
//!
//! How FashionCraft was installed decides what an update may do ([`detect`]):
//!
//! - started by the ArtCraft launcher, or from its install folder: the launcher owns the files,
//!   so FashionCraft only says that a new version exists;
//! - a macOS `.app` bundle, a Windows `.msi` (per user) or portable `.zip` folder, a Linux
//!   AppImage: replaced in place, keeping the previous version for a rollback;
//! - anything else (a tarball under a prefix, a system package, a build from source): notify
//!   only, with a link to the release.
//!
//! Nothing installed is touched before the download is complete and its size and SHA-256 match
//! `update.json` ([`download_verified`]). The SHA-256 here is FIPS 180-4, written out so the
//! check adds no dependency. A matching hash proves the file is the one the manifest names; it
//! is not a signature, and the manifest is trusted as far as the HTTPS connection that brought
//! it. On macOS the new bundle must also carry the running bundle's Team ID when it has one.
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The version of this program.
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where releases publish their manifest.
pub const DEFAULT_URL: &str =
    "https://github.com/opopina/fashioncraft/releases/latest/download/update.json";
/// The latest release's page, for installs FashionCraft does not update itself.
pub const RELEASES_URL: &str = "https://github.com/opopina/fashioncraft/releases/latest";
/// The variable that points the check at another manifest (a mirror, a test server).
pub const URL_VARIABLE: &str = "FASHIONCRAFT_UPDATE_URL";
/// The check's cache, in the session folder.
pub const CACHE_FILE: &str = "update-cache.json";
/// Downloads, in the session folder.
pub const UPDATES_DIR: &str = "updates";
/// How long an automatic check trusts its cache before asking the network again.
pub const CACHE_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
/// The largest manifest read, in bytes.
const MANIFEST_LIMIT: u64 = 1 << 20;

// ---------------------------------------------------------------------------------------------
// SHA-256 (FIPS 180-4)

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// A SHA-256 computed a piece at a time.
#[derive(Clone, Debug)]
pub struct Sha256 {
    state: [u32; 8],
    block: [u8; 64],
    filled: usize,
    length: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            block: [0; 64],
            filled: 0,
            length: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.length = self.length.wrapping_add(data.len() as u64);
        if self.filled > 0 {
            let take = (64 - self.filled).min(data.len());
            self.block[self.filled..self.filled + take].copy_from_slice(&data[..take]);
            self.filled += take;
            data = &data[take..];
            if self.filled < 64 {
                return;
            }
            let block = self.block;
            compress(&mut self.state, &block);
            self.filled = 0;
        }
        let (blocks, rest) = data.as_chunks::<64>();
        for block in blocks {
            compress(&mut self.state, block);
        }
        self.block[..rest.len()].copy_from_slice(rest);
        self.filled = rest.len();
    }

    pub fn finish(mut self) -> [u8; 32] {
        let bits = self.length.wrapping_mul(8);
        // A 1 bit, zeros up to 56 bytes into a block, then the message length in bits.
        let padding = if self.filled < 56 {
            56 - self.filled
        } else {
            120 - self.filled
        };
        let mut pad = [0u8; 64];
        pad[0] = 0x80;
        self.update(&pad[..padding]);
        self.update(&bits.to_be_bytes());
        let mut out = [0; 32];
        for (bytes, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(self.state) {
            *bytes = word.to_be_bytes();
        }
        out
    }
}

fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for (word, bytes) in w.iter_mut().zip(block.as_chunks::<4>().0) {
        *word = u32::from_be_bytes(*bytes);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (k, wi) in K.iter().zip(w) {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(*k)
            .wrapping_add(wi);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *s = s.wrapping_add(v);
    }
}

/// The SHA-256 of `data`.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(data);
    hash.finish()
}

/// Bytes as lower-case hexadecimal.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The SHA-256 of a file, in hexadecimal, read a piece at a time.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(hex(&hash.finish()))
}

// ---------------------------------------------------------------------------------------------
// Versions (semantic versioning 2.0 precedence)

/// A pre-release identifier: numbers compare as numbers and sort before words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Identifier {
    Numeric(u64),
    Alpha(String),
}

impl Ord for Identifier {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Numeric(a), Self::Numeric(b)) => a.cmp(b),
            (Self::Numeric(_), Self::Alpha(_)) => Ordering::Less,
            (Self::Alpha(_), Self::Numeric(_)) => Ordering::Greater,
            (Self::Alpha(a), Self::Alpha(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for Identifier {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// `major.minor.patch[-pre.release][+build]`, with an optional leading `v`. Build metadata
/// is read and ignored, as precedence ignores it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Vec<Identifier>,
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
        let text = text.split_once('+').map_or(text, |(core, _build)| core);
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (text, None),
        };
        let number = |part: &str| -> Option<u64> {
            (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
                .then(|| part.parse().ok())
                .flatten()
        };
        let mut parts = core.split('.');
        let (major, minor, patch) = (
            number(parts.next()?)?,
            number(parts.next()?)?,
            number(parts.next()?)?,
        );
        if parts.next().is_some() {
            return None;
        }
        let pre = match pre {
            None => Vec::new(),
            Some(pre) => pre
                .split('.')
                .map(|id| {
                    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    {
                        None
                    } else if let Some(n) = number(id) {
                        Some(Identifier::Numeric(n))
                    } else {
                        Some(Identifier::Alpha(id.to_owned()))
                    }
                })
                .collect::<Option<Vec<_>>>()?,
        };
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                // A release is newer than its pre-releases.
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Whether `candidate` is a newer version than `current`; false when either does not read.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (Version::parse(candidate), Version::parse(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

// ---------------------------------------------------------------------------------------------
// The manifest

/// `update.json`: a release and its files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub notes_url: String,
    pub assets: Vec<ReleaseAsset>,
}

/// One file of a release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    /// Lower-case hexadecimal.
    pub sha256: String,
    /// Bytes.
    pub size: u64,
    /// `macos`, `windows` or `linux`.
    pub os: String,
    /// `universal`, `x64`, `x86_64`…
    pub arch: String,
    /// `dmg`, `msi`, `zip`, `appimage` or `tar_gz`.
    pub kind: String,
}

/// Whether `name` is a plain file name, safe to join to the downloads folder.
fn plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '\0'])
        && !name.starts_with('.')
}

fn valid_port(port: &str) -> bool {
    !port.is_empty()
        && port.bytes().all(|b| b.is_ascii_digit())
        && matches!(port.parse::<u16>(), Ok(1..=u16::MAX))
}

fn split_http_scheme(url: &str) -> Option<(bool, &str)> {
    if url
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
    {
        Some((true, &url[8..]))
    } else if url
        .get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("http://"))
    {
        Some((false, &url[7..]))
    } else {
        None
    }
}

fn strip_file_scheme(url: &str) -> Option<&str> {
    url.get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("file://"))
        .then(|| &url[7..])
}

fn url_origin(url: &str) -> Option<&str> {
    let (_, rest) = split_http_scheme(url)?;
    let scheme_len = url.len() - rest.len();
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    Some(&url[..scheme_len + end])
}

/// Removes `.` and `..` path segments per RFC 3986 section 5.2.4 while preserving empty
/// (`//`) segments and trailing slashes verbatim.
fn remove_dot_segments(path: &str) -> String {
    let mut input = path;
    let mut output = String::with_capacity(path.len());
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") {
            input = rest;
        } else if let Some(rest) = input.strip_prefix("./") {
            input = rest;
        } else if input.starts_with("/./") {
            input = &input[2..];
        } else if input == "/." {
            input = "/";
        } else if input.starts_with("/../") || input == "/.." {
            input = if input.len() > 3 { &input[3..] } else { "/" };
            if let Some(pos) = output.rfind('/') {
                output.truncate(pos);
            } else {
                output.clear();
            }
        } else if input == "." || input == ".." {
            input = "";
        } else {
            let seg_end = if let Some(after_slash) = input.strip_prefix('/') {
                1 + after_slash.find('/').unwrap_or(after_slash.len())
            } else {
                input.find('/').unwrap_or(input.len())
            };
            output.push_str(&input[..seg_end]);
            input = &input[seg_end..];
        }
    }
    output
}

/// Canonicalizes an HTTP(S) URL by lowercasing scheme and authority, normalizing RFC 3986 dot
/// segments while keeping empty segments intact, defaulting an empty path to `/`, and stripping
/// any `#fragment`.
pub fn canonicalize_http_url(url: &str) -> Option<String> {
    if url.is_empty()
        || url != url.trim()
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let (is_https, rest) = split_http_scheme(url)?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    if authority_end == 0 {
        return None;
    }
    let scheme = if is_https { "https" } else { "http" };
    let authority = rest[..authority_end].to_ascii_lowercase();
    let tail = &rest[authority_end..];
    let without_fragment = tail.split('#').next().unwrap_or(tail);
    let query_at = without_fragment.find('?').unwrap_or(without_fragment.len());
    let (path, query) = (&without_fragment[..query_at], &without_fragment[query_at..]);
    let norm_path = if path.is_empty() {
        "/".to_owned()
    } else {
        let normalized = remove_dot_segments(path);
        if normalized.is_empty() {
            "/".to_owned()
        } else {
            normalized
        }
    };
    Some(format!("{scheme}://{authority}{norm_path}{query}"))
}

/// Validates an HTTP(S) URL with an explicit parsed authority: `Some(true)` for `https://`,
/// `Some(false)` for loopback `http://` (`localhost`, `127.0.0.1`, `[::1]`), and `None`
/// for remote `http://`, userinfo (`@`), invalid ports, unbracketed IPv6, or other schemes.
pub fn allowed_http_url(url: &str) -> Option<bool> {
    if url.is_empty()
        || url != url.trim()
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let (is_https, rest) = split_http_scheme(url)?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    if let Some(after_open) = authority.strip_prefix('[') {
        let (ip_str, after_close) = after_open.split_once(']')?;
        let ip: std::net::Ipv6Addr = ip_str.parse().ok()?;
        if !is_https && ip != std::net::Ipv6Addr::LOCALHOST {
            return None;
        }
        if !after_close.is_empty() {
            let port = after_close.strip_prefix(':')?;
            if !valid_port(port) {
                return None;
            }
        }
        return Some(is_https);
    }
    if authority.contains('[') || authority.contains(']') {
        return None;
    }
    let (host, port_ok) = match authority.split_once(':') {
        None => (authority, true),
        Some((host, port)) => (host, valid_port(port)),
    };
    if host.is_empty() || !port_ok {
        return None;
    }
    if !is_https {
        let is_loopback = host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1";
        return is_loopback.then_some(false);
    }
    let valid_host = !host.starts_with('.')
        && !host.ends_with('.')
        && !host.contains("..")
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'));
    valid_host.then_some(true)
}

/// Resolves, dot-normalizes, and validates a redirect target `location` from `current_url`,
/// enforcing allowed destinations and blocking HTTPS-to-HTTP downgrades across redirect hops.
pub fn resolve_redirect_url(current_url: &str, location: &str) -> Result<String, String> {
    let current = canonicalize_http_url(current_url)
        .ok_or_else(|| format!("redirect from disallowed URL {current_url:?}"))?;
    let current_https = allowed_http_url(&current)
        .ok_or_else(|| format!("redirect from disallowed URL {current_url:?}"))?;
    let location = location.trim();
    if location.is_empty()
        || location
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!("redirect Location {location:?} is invalid"));
    }
    if let Some((scheme, rest)) = location.split_once(':')
        && !location.starts_with('/')
        && !location.starts_with('?')
        && !location.starts_with('#')
        && !scheme.is_empty()
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        let is_http = scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http");
        if !is_http || !rest.starts_with("//") {
            return Err(format!("redirect to unsupported scheme {location:?}"));
        }
    }
    let scheme = if current_https { "https" } else { "http" };
    let origin = url_origin(&current).ok_or_else(|| format!("invalid URL {current_url:?}"))?;
    let raw_next = if split_http_scheme(location).is_some() {
        location.to_owned()
    } else if let Some(rest) = location.strip_prefix("//") {
        format!("{scheme}://{rest}")
    } else if location.starts_with('/') {
        format!("{origin}{location}")
    } else if location.starts_with('?') {
        let base = current.split(['?', '#']).next().unwrap_or(&current);
        format!("{base}{location}")
    } else if location.starts_with('#') {
        let base = current.split('#').next().unwrap_or(&current);
        format!("{base}{location}")
    } else {
        let path_part = current[origin.len()..]
            .split(['?', '#'])
            .next()
            .unwrap_or("");
        let dir = match path_part.rfind('/') {
            Some(pos) => &path_part[..=pos],
            None => "/",
        };
        format!("{origin}{dir}{location}")
    };
    let next = canonicalize_http_url(&raw_next)
        .ok_or_else(|| format!("redirect to disallowed URL {raw_next:?}"))?;
    let next_https =
        allowed_http_url(&next).ok_or_else(|| format!("redirect to disallowed URL {next:?}"))?;
    if current_https && !next_https {
        return Err(format!("redirect from HTTPS to HTTP is refused: {next:?}"));
    }
    Ok(next)
}

/// Whether `url` uses an allowed scheme for an asset in `update.json`: `https://`,
/// `file://`, or loopback `http://` (`localhost`, `127.0.0.1`, `[::1]`) for local tests.
pub fn allowed_asset_url(url: &str) -> bool {
    if url.is_empty()
        || url != url.trim()
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    if let Some(rest) = strip_file_scheme(url) {
        return !rest.is_empty();
    }
    allowed_http_url(url).is_some()
}

impl UpdateManifest {
    /// Reads and checks a manifest.
    pub fn parse(text: &str) -> Result<Self, String> {
        let manifest: Self =
            serde_json::from_str(text).map_err(|e| format!("update.json does not read: {e}"))?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Every value the updater relies on is there and well formed.
    pub fn validate(&self) -> Result<(), String> {
        if Version::parse(&self.version).is_none() {
            return Err(format!(
                "update.json: version {:?} is not x.y.z",
                self.version
            ));
        }
        for asset in &self.assets {
            if !plain_file_name(&asset.name) {
                return Err(format!(
                    "update.json: {:?} is not a plain file name",
                    asset.name
                ));
            }
            if asset.sha256.len() != 64
                || !asset
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(format!(
                    "update.json: {} has no lower-case hexadecimal SHA-256",
                    asset.name
                ));
            }
            if asset.size == 0 {
                return Err(format!("update.json: {} has no size", asset.name));
            }
            if asset.url.trim().is_empty() {
                return Err(format!("update.json: {} has no URL", asset.name));
            }
            if !allowed_asset_url(&asset.url) {
                return Err(format!(
                    "update.json: {} URL {:?} must use https:// (or loopback/file:// for local tests)",
                    asset.name, asset.url
                ));
            }
        }
        Ok(())
    }

    /// The file an install of `kind` on `os` takes.
    pub fn asset_for(&self, kind: InstallKind, os: Os) -> Option<&ReleaseAsset> {
        let wanted = kind.asset_kind(os);
        self.assets
            .iter()
            .find(|a| a.kind == wanted && a.os == os.as_str())
    }
}

// ---------------------------------------------------------------------------------------------
// How FashionCraft was installed

/// The operating systems releases are built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Os {
    #[serde(rename = "macos")]
    MacOs,
    Windows,
    Linux,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// The name `update.json` gives the system.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MacOs => "macos",
            Self::Windows => "windows",
            Self::Linux => "linux",
        }
    }
}

/// How this copy of FashionCraft was installed, which decides what an update may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallKind {
    /// Installed and started by the ArtCraft launcher: notify only, never touch its files.
    #[serde(rename = "artcraft_launcher")]
    ArtCraftLauncher,
    /// `FashionCraft.app` in a writable folder: replaced from the `.dmg`.
    #[serde(rename = "macos_app_bundle")]
    MacOsAppBundle,
    /// The per-user `.msi` in `%LOCALAPPDATA%\Programs\FashionCraft`: msiexec after exit.
    #[serde(rename = "windows_msi")]
    WindowsMsi,
    /// A folder from the portable `.zip`: its files swapped after exit.
    #[serde(rename = "windows_portable_zip")]
    WindowsPortableZip,
    /// A writable `$APPIMAGE`: replaced atomically.
    #[serde(rename = "linux_appimage")]
    LinuxAppImage,
    /// A tarball, a system package or a build from source: notify only.
    #[serde(rename = "manual")]
    Manual,
}

impl InstallKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ArtCraftLauncher => "artcraft_launcher",
            Self::MacOsAppBundle => "macos_app_bundle",
            Self::WindowsMsi => "windows_msi",
            Self::WindowsPortableZip => "windows_portable_zip",
            Self::LinuxAppImage => "linux_appimage",
            Self::Manual => "manual",
        }
    }

    /// Whether FashionCraft replaces this install itself.
    pub fn can_install_in_place(self) -> bool {
        matches!(
            self,
            Self::MacOsAppBundle
                | Self::WindowsMsi
                | Self::WindowsPortableZip
                | Self::LinuxAppImage
        )
    }

    /// The `kind` of the release file this install takes; for one FashionCraft does not
    /// replace, the file a person would download by hand.
    pub fn asset_kind(self, os: Os) -> &'static str {
        match self {
            Self::MacOsAppBundle => "dmg",
            Self::WindowsMsi => "msi",
            Self::WindowsPortableZip => "zip",
            Self::LinuxAppImage => "appimage",
            Self::ArtCraftLauncher | Self::Manual => match os {
                Os::MacOs => "dmg",
                Os::Windows => "msi",
                Os::Linux => "tar_gz",
            },
        }
    }
}

/// What [`detect`] found: the kind, what an update replaces, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Installation {
    pub kind: InstallKind,
    /// The `.app`, the program folder or the AppImage an update replaces.
    pub target: Option<PathBuf>,
    /// The running program.
    pub exe: Option<PathBuf>,
    pub os: Os,
    /// Why this kind, in a sentence.
    pub reason: String,
}

impl Installation {
    fn new(kind: InstallKind, target: Option<PathBuf>, exe: Option<&Path>, os: Os) -> Self {
        let reason = match kind {
            InstallKind::ArtCraftLauncher => {
                "started by the ArtCraft launcher, which installs its updates"
            }
            InstallKind::MacOsAppBundle => "a FashionCraft.app bundle in a writable folder",
            InstallKind::WindowsMsi => "the per-user Windows installer's folder",
            InstallKind::WindowsPortableZip => "a writable folder from the portable .zip",
            InstallKind::LinuxAppImage => "a writable AppImage",
            InstallKind::Manual => "installed in a way FashionCraft does not update itself",
        };
        Self {
            kind,
            target,
            exe: exe.map(Path::to_path_buf),
            os,
            reason: reason.into(),
        }
    }

    fn manual(exe: Option<&Path>, os: Os, reason: &str) -> Self {
        Self {
            reason: reason.into(),
            ..Self::new(InstallKind::Manual, None, exe, os)
        }
    }
}

/// A variable that is set to something other than empty or `0`.
fn flag(env: &dyn Fn(&str) -> Option<OsString>, key: &str) -> bool {
    env(key).is_some_and(|v| !v.is_empty() && v != "0")
}

/// Whether this program is a side-by-side preview build: `FASHIONCRAFT_UX_PREVIEW` is set,
/// the program's path names `ux preview`, or it lives inside a `*Preview*.app` bundle.
pub fn is_ux_preview(env: &dyn Fn(&str) -> Option<OsString>, exe: Option<&Path>) -> bool {
    env("FASHIONCRAFT_UX_PREVIEW").is_some()
        || exe.is_some_and(|exe| {
            exe.to_string_lossy().to_lowercase().contains("ux preview")
                || bundle_of(exe)
                    .and_then(|app| app.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
                    .is_some_and(|stem| stem.contains("preview"))
        })
}

/// Whether FashionCraft may check for updates by itself at start: not in a scripted demo, an
/// Assistant evaluation or the UX preview (a person can still check from the Help menu).
pub fn automatic_check_allowed(env: &dyn Fn(&str) -> Option<OsString>, exe: Option<&Path>) -> bool {
    env("FASHIONCRAFT_DEMO").is_none()
        && env("FASHIONCRAFT_ASSISTANT_EVAL").is_none()
        && !is_ux_preview(env, exe)
}

/// Whether a path lies in the ArtCraft launcher's install folders.
fn under_launcher(path: &Path) -> bool {
    path.components().any(|c| {
        let name = c.as_os_str().to_string_lossy().to_lowercase();
        name.contains("craft-launcher")
            || name.contains("craft_launcher")
            || name.starts_with("artcraft")
    })
}

/// A build from the source tree: `target/debug` or `target/release` (a target triple between
/// them included).
fn dev_build(path: &Path) -> bool {
    let names: Vec<String> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect();
    names.windows(2).any(|pair| pair[0] == "target")
        && names.iter().any(|n| n == "debug" || n == "release")
}

/// Whether a file can be created in `dir` (renames into it need as much).
pub fn dir_writable(dir: &Path) -> bool {
    tempfile::Builder::new()
        .prefix(".fashioncraft-write-test")
        .tempfile_in(dir)
        .is_ok()
}

/// A path's text for comparison: forward slashes, lower case, without Windows' `\\?\`.
fn normalized(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/").to_lowercase();
    text.strip_prefix("//?/").map(str::to_owned).unwrap_or(text)
}

/// How the program at `exe` was installed, from the environment `env` and the files on disk.
pub fn detect(env: &dyn Fn(&str) -> Option<OsString>, exe: Option<&Path>, os: Os) -> Installation {
    if flag(env, "ARTCRAFT_LAUNCHER")
        || flag(env, "CRAFT_LAUNCHER")
        || exe.is_some_and(under_launcher)
        || (os == Os::Linux && env("APPIMAGE").is_some_and(|path| under_launcher(Path::new(&path))))
    {
        return Installation::new(InstallKind::ArtCraftLauncher, None, exe, os);
    }
    if is_ux_preview(env, exe) {
        return Installation::manual(exe, os, "the UX preview build is never replaced");
    }
    match os {
        Os::Linux => {
            if flag(env, "APPIMAGE_EXTRACT_AND_RUN") {
                return Installation::manual(
                    exe,
                    os,
                    "the AppImage runs extracted (APPIMAGE_EXTRACT_AND_RUN)",
                );
            }
            if let Some(appimage) = env("APPIMAGE").filter(|p| !p.is_empty()) {
                let path = PathBuf::from(appimage);
                let writable = std::fs::metadata(&path)
                    .is_ok_and(|m| m.is_file() && !m.permissions().readonly())
                    && path.parent().is_some_and(dir_writable);
                return if writable {
                    Installation::new(InstallKind::LinuxAppImage, Some(path), exe, os)
                } else {
                    Installation::manual(exe, os, "the AppImage or its folder is not writable")
                };
            }
        }
        Os::MacOs => {
            if let Some(app) = exe.and_then(bundle_of) {
                let text = app.to_string_lossy();
                if text.contains("/AppTranslocation/") {
                    return Installation::manual(
                        exe,
                        os,
                        "macOS runs this copy translocated; move FashionCraft to Applications",
                    );
                }
                if text.starts_with("/Volumes/") && !app.parent().is_some_and(dir_writable) {
                    return Installation::manual(exe, os, "running from the disk image");
                }
                if !app.parent().is_some_and(dir_writable) {
                    return Installation::manual(exe, os, "the app's folder is not writable");
                }
                return Installation::new(InstallKind::MacOsAppBundle, Some(app), exe, os);
            }
        }
        Os::Windows => {
            if let Some(exe_path) = exe {
                let is_program = exe_path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("fashioncraft.exe"));
                let msi_exe = env("LOCALAPPDATA")
                    .map(|dir| PathBuf::from(dir).join("Programs/FashionCraft/fashioncraft.exe"));
                if is_program && msi_exe.is_some_and(|msi| normalized(&msi) == normalized(exe_path))
                {
                    let dir = exe_path.parent().map(Path::to_path_buf);
                    return Installation::new(InstallKind::WindowsMsi, dir, exe, os);
                }
                if is_program
                    && !dev_build(exe_path)
                    && let Some(dir) = exe_path.parent()
                    && dir.join("assets").is_dir()
                    && dir_writable(dir)
                {
                    return Installation::new(
                        InstallKind::WindowsPortableZip,
                        Some(dir.to_path_buf()),
                        exe,
                        os,
                    );
                }
            }
        }
    }
    if exe.is_some_and(dev_build) {
        return Installation::manual(exe, os, "a build from the source tree");
    }
    Installation::new(InstallKind::Manual, None, exe, os)
}

/// The `.app` bundle whose program `exe` is: `<X>.app/Contents/MacOS/<program>`.
pub(crate) fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && app.extension()?.eq_ignore_ascii_case("app"))
    .then(|| app.to_path_buf())
}

/// How the running program was installed.
pub fn detect_current() -> Installation {
    let exe = std::env::current_exe().ok().map(|exe| {
        // Windows' canonical paths carry `\\?\`; elsewhere symbolic links are resolved.
        if cfg!(windows) {
            exe
        } else {
            exe.canonicalize().unwrap_or(exe)
        }
    });
    detect(&|key| std::env::var_os(key), exe.as_deref(), Os::current())
}

/// The manifest URL: `FASHIONCRAFT_UPDATE_URL` when set, the release's otherwise.
pub fn manifest_url(env: &dyn Fn(&str) -> Option<OsString>) -> String {
    env(URL_VARIABLE)
        .map(|v| v.to_string_lossy().trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_URL.to_owned())
}

/// The session folder of the installed app (honoring `FASHIONCRAFT_DATA_DIR`, bundle
/// `Info.plist`, and preview bundle naming).
pub fn session_dir() -> PathBuf {
    crate::agent::session_dir()
}

/// Seconds since 1970.
pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

// ---------------------------------------------------------------------------------------------
// Fetching

/// Pairs a cached `ETag` with the exact final URL that supplied it so validators never cross
/// origins or redirect targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Validator<'a> {
    pub url: &'a str,
    pub etag: &'a str,
}

/// What a manifest request brought.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetched {
    Modified {
        body: Vec<u8>,
        etag: Option<String>,
        /// Exact final URL that supplied `etag` (may differ from the requested URL after redirects).
        etag_url: Option<String>,
    },
    /// The cached validator URL answered 304 Not Modified.
    NotModified,
}

/// Where manifests and files come from: the network, local files, or a test's stand-in.
pub trait Fetch {
    /// The manifest at `url`, sending `If-None-Match` only to `validator.url` when present.
    fn manifest(&mut self, url: &str, validator: Option<Validator<'_>>) -> Result<Fetched, String>;
    /// The file at `url` into `sink`, at most `limit` bytes.
    fn download(&mut self, url: &str, limit: u64, sink: &mut dyn Write) -> Result<(), String>;
}

/// `file://` URLs and plain paths in every build; `http://` and `https://` in the desktop
/// build, with short timeouts for the manifest.
#[derive(Default)]
pub struct Fetcher;

/// The local path a `file://` URL or a plain path names; none for other schemes.
fn local_path(url: &str) -> Option<PathBuf> {
    if let Some(rest) = strip_file_scheme(url) {
        // file:///C:/x on Windows.
        let rest = match rest.as_bytes() {
            [b'/', drive, b':', ..] if drive.is_ascii_alphabetic() => &rest[1..],
            _ => rest,
        };
        return Some(PathBuf::from(rest));
    }
    (!url.contains("://")).then(|| PathBuf::from(url))
}

impl Fetch for Fetcher {
    fn manifest(&mut self, url: &str, validator: Option<Validator<'_>>) -> Result<Fetched, String> {
        if let Some(path) = local_path(url) {
            let body = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if body.len() as u64 > MANIFEST_LIMIT {
                return Err(format!("{}: larger than a manifest", path.display()));
            }
            return Ok(Fetched::Modified {
                body,
                etag: None,
                etag_url: None,
            });
        }
        if allowed_http_url(url).is_none() {
            return Err(format!(
                "URL {url:?} must use https:// (or loopback http://, file://, or a local path)"
            ));
        }
        http_manifest(url, validator)
    }

    fn download(&mut self, url: &str, limit: u64, sink: &mut dyn Write) -> Result<(), String> {
        if strip_file_scheme(url).is_some()
            && let Some(path) = local_path(url)
        {
            let file =
                std::fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            std::io::copy(&mut file.take(limit.saturating_add(1)), sink)
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
        if allowed_http_url(url).is_none() {
            return Err(format!(
                "URL {url:?} must use https:// (or loopback/file:// for local tests)"
            ));
        }
        http_download(url, limit, sink)
    }
}

#[cfg(feature = "desktop")]
fn http_agent(download: bool, https_only: bool) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .https_only(https_only)
        .user_agent(format!("FashionCraft/{CURRENT_VERSION} updater"))
        .timeout_connect(Some(Duration::from_secs(5)))
        .max_redirects(0);
    let config = if download {
        // A stalled transfer ends; a slow one does not.
        config
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(30)))
    } else {
        config
            .timeout_recv_response(Some(Duration::from_secs(5)))
            .timeout_per_read(Some(Duration::from_secs(5)))
            .timeout_global(Some(Duration::from_secs(15)))
    };
    config.build().into()
}

#[cfg(feature = "desktop")]
fn get_following_redirects(
    download: bool,
    url: &str,
    validator: Option<Validator<'_>>,
) -> Result<(String, ureq::http::Response<ureq::Body>), String> {
    let mut current = canonicalize_http_url(url).ok_or_else(|| {
        format!("URL {url:?} must use https:// (or loopback http:// for local tests)")
    })?;
    for hop in 0..=10 {
        let is_https = allowed_http_url(&current).ok_or_else(|| {
            format!("URL {current:?} must use https:// (or loopback http:// for local tests)")
        })?;
        let mut request = http_agent(download, is_https).get(&current);
        if let Some(v) = validator
            && v.url == current
        {
            request = request.header("If-None-Match", v.etag);
        }
        let response = request
            .call()
            .map_err(|e| format!("Could not reach {current}: {e}"))?;
        let status = response.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if hop == 10 {
                return Err(format!("{url}: too many redirects"));
            }
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| format!("{current}: redirect without a Location header"))?;
            current = resolve_redirect_url(&current, location)?;
            continue;
        }
        return Ok((current, response));
    }
    Err(format!("{url}: too many redirects"))
}

/// When `.../releases/latest/download/update.json` returns 404 because the latest GitHub release
/// predates `update.json`, probe `.../releases/latest` without following redirects to read the
/// latest tag from its `Location: .../releases/tag/<tag>` header on the same origin.
#[cfg(feature = "desktop")]
fn fallback_latest_release_manifest(requested_url: &str) -> Option<Result<Fetched, String>> {
    let canon = canonicalize_http_url(requested_url)?;
    let is_https = allowed_http_url(&canon)?;
    let latest_url = canon.strip_suffix("/download/update.json")?;
    if !latest_url.ends_with("/releases/latest") {
        return None;
    }
    let response = http_agent(false, is_https).get(latest_url).call().ok()?;
    let status = response.status().as_u16();
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let location = response.headers().get("location")?.to_str().ok()?;
    let tag_url = resolve_redirect_url(latest_url, location).ok()?;
    if url_origin(&tag_url) != url_origin(latest_url) {
        return None;
    }
    let (_, after_tag) = tag_url.split_once("/releases/tag/")?;
    let tag = after_tag.split(['/', '?', '#']).next()?;
    if tag.is_empty() {
        return None;
    }
    Version::parse(tag)?;
    let version = tag
        .strip_prefix('v')
        .or_else(|| tag.strip_prefix('V'))
        .unwrap_or(tag);
    let manifest = UpdateManifest {
        version: version.to_owned(),
        tag: tag.to_owned(),
        notes_url: tag_url,
        assets: Vec::new(),
    };
    serde_json::to_vec(&manifest).ok().map(|body| {
        Ok(Fetched::Modified {
            body,
            etag: None,
            etag_url: None,
        })
    })
}

#[cfg(feature = "desktop")]
fn http_manifest(url: &str, validator: Option<Validator<'_>>) -> Result<Fetched, String> {
    let (final_url, response) = get_following_redirects(false, url, validator)?;
    let status = response.status().as_u16();
    if status == 304 {
        if validator.is_some_and(|v| v.url == final_url) {
            return Ok(Fetched::NotModified);
        }
        return Err(format!(
            "{final_url}: unexpected HTTP 304 Not Modified without matching If-None-Match"
        ));
    }
    if status == 404
        && let Some(fallback) = fallback_latest_release_manifest(url)
    {
        return fallback;
    }
    if !(200..300).contains(&status) {
        return Err(format!("{final_url}: HTTP {status}"));
    }
    let etag = response
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let mut body = Vec::new();
    response
        .into_body()
        .into_with_config()
        .limit(MANIFEST_LIMIT)
        .reader()
        .read_to_end(&mut body)
        .map_err(|e| format!("{final_url}: {e}"))?;
    let etag_url = etag.as_ref().map(|_| final_url);
    Ok(Fetched::Modified {
        body,
        etag,
        etag_url,
    })
}

#[cfg(feature = "desktop")]
fn http_download(url: &str, limit: u64, sink: &mut dyn Write) -> Result<(), String> {
    let (final_url, response) = get_following_redirects(true, url, None)?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("{final_url}: HTTP {status}"));
    }
    let mut reader = response
        .into_body()
        .into_with_config()
        .limit(limit.saturating_add(1))
        .reader();
    std::io::copy(&mut reader, sink).map_err(|e| format!("{final_url}: {e}"))?;
    Ok(())
}

#[cfg(not(feature = "desktop"))]
fn http_manifest(url: &str, _validator: Option<Validator<'_>>) -> Result<Fetched, String> {
    Err(format!(
        "{url}: this build has no network support (built without the desktop feature)"
    ))
}

#[cfg(not(feature = "desktop"))]
fn http_download(url: &str, _limit: u64, _sink: &mut dyn Write) -> Result<(), String> {
    Err(format!(
        "{url}: this build has no network support (built without the desktop feature)"
    ))
}

// ---------------------------------------------------------------------------------------------
// The check and its cache

/// The last manifest read, kept in `<session>/update-cache.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateCache {
    pub url: String,
    pub etag: Option<String>,
    /// Final URL that returned `etag`, scoped so `If-None-Match` and `304` never cross origins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag_url: Option<String>,
    /// Seconds since 1970 of the last answer from the server.
    pub checked_at: u64,
    pub manifest: Option<UpdateManifest>,
}

impl UpdateCache {
    /// The cache at `path`; empty when missing or unreadable. Canonicalizes HTTP(S) URLs so
    /// legacy caches with mixed-case origins or `#fragment` suffixes remain usable on upgrade.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Self>(&text).ok())
            .filter(|cache| cache.manifest.as_ref().is_none_or(|m| m.validate().is_ok()))
            .map(|mut cache| {
                if let Some(canon) = canonicalize_http_url(&cache.url) {
                    cache.url = canon;
                }
                if let Some(canon) = cache.etag_url.as_deref().and_then(canonicalize_http_url) {
                    cache.etag_url = Some(canon);
                }
                cache
            })
            .unwrap_or_default()
    }

    /// Writes the cache through a temporary file, so a crash never leaves half of it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
        if let Some(dir) = dir {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let mut file = tempfile::NamedTempFile::new_in(dir.unwrap_or(Path::new(".")))?;
        file.write_all(text.as_bytes())?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }

    /// Whether the cache answers for `url` at `now` without asking the network.
    pub fn fresh(&self, url: &str, now: u64) -> bool {
        let same_url = match (
            canonicalize_http_url(&self.url).as_deref(),
            canonicalize_http_url(url).as_deref(),
        ) {
            (Some(a), Some(b)) => a == b,
            _ => self.url == url,
        };
        same_url
            && self.manifest.is_some()
            && now >= self.checked_at
            && now - self.checked_at < CACHE_MAX_AGE.as_secs()
    }
}

/// How a check uses the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckMode {
    /// At start: a cache younger than a day answers without the network.
    Automatic,
    /// A person or a script asked: the server is asked, with the cached `ETag`.
    Revalidate,
}

/// Where a check's answer came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    /// A new manifest from the server.
    Fetched,
    /// The server said the cached manifest is current.
    NotModified,
    /// The cache, without the network.
    Cached,
    /// The server could not be reached; the cached manifest, if any, answers.
    Offline,
    /// The server answered with something that is not a manifest.
    Invalid,
}

/// A check's result, as `fashioncraft-cli update --check --json` prints it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UpdateCheck {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub install_kind: InstallKind,
    pub can_install_in_place: bool,
    pub install_reason: String,
    pub install_target: Option<PathBuf>,
    /// The release file this install takes.
    pub asset: Option<ReleaseAsset>,
    pub notes_url: Option<String>,
    pub url: String,
    pub check_status: CheckStatus,
    /// Seconds since 1970 of the server's last answer.
    pub checked_at: u64,
    pub error: Option<String>,
    #[serde(skip)]
    pub manifest: Option<UpdateManifest>,
    #[serde(skip)]
    pub installation: Option<Installation>,
}

impl UpdateCheck {
    /// The check's result for `manifest` (none when there is no answer at all).
    pub fn from_manifest(
        manifest: Option<UpdateManifest>,
        installation: &Installation,
        url: &str,
        status: CheckStatus,
        checked_at: u64,
        error: Option<String>,
    ) -> Self {
        let asset = manifest
            .as_ref()
            .and_then(|m| m.asset_for(installation.kind, installation.os))
            .cloned();
        let latest = manifest.as_ref().map(|m| m.version.clone());
        let update_available = latest
            .as_deref()
            .is_some_and(|v| is_newer(v, CURRENT_VERSION));
        let notes_url = manifest
            .as_ref()
            .map(|m| m.notes_url.clone())
            .filter(|u| !u.is_empty());
        Self {
            current_version: CURRENT_VERSION.into(),
            latest_version: latest,
            update_available,
            install_kind: installation.kind,
            can_install_in_place: installation.kind.can_install_in_place()
                && (manifest.is_none() || asset.is_some()),
            install_reason: installation.reason.clone(),
            install_target: installation.target.clone(),
            asset,
            notes_url,
            url: url.into(),
            check_status: status,
            checked_at,
            error,
            manifest,
            installation: Some(installation.clone()),
        }
    }

    /// The page a person reads about the release, or downloads it from.
    pub fn release_page(&self) -> &str {
        self.notes_url.as_deref().unwrap_or(RELEASES_URL)
    }
}

/// Checks `url` for a release, through the cache at `cache_path`. Never fails: a check that
/// cannot reach the server says so in its status and error, with the cached manifest if any.
pub fn check(
    url: &str,
    cache_path: &Path,
    now: u64,
    mode: CheckMode,
    installation: &Installation,
    fetch: &mut dyn Fetch,
) -> UpdateCheck {
    let cache_key = canonicalize_http_url(url).unwrap_or_else(|| url.to_owned());
    let mut cache = UpdateCache::load(cache_path);
    if cache.url != cache_key {
        cache = UpdateCache {
            url: cache_key.clone(),
            ..Default::default()
        };
    }
    if mode == CheckMode::Automatic && cache.fresh(&cache_key, now) {
        return UpdateCheck::from_manifest(
            cache.manifest,
            installation,
            url,
            CheckStatus::Cached,
            cache.checked_at,
            None,
        );
    }
    let validator = cache
        .manifest
        .as_ref()
        .zip(cache.etag_url.as_deref())
        .zip(cache.etag.as_deref())
        .map(|((_, url), etag)| Validator { url, etag });
    let (status, error) = match fetch.manifest(url, validator) {
        Ok(Fetched::Modified {
            body,
            etag,
            etag_url,
        }) => {
            match std::str::from_utf8(&body)
                .map_err(|_| "update.json is not UTF-8".to_owned())
                .and_then(UpdateManifest::parse)
            {
                Ok(manifest) => {
                    cache.manifest = Some(manifest);
                    cache.etag_url = etag.as_ref().and(etag_url);
                    cache.etag = etag;
                    cache.checked_at = now;
                    (CheckStatus::Fetched, None)
                }
                Err(error) => (CheckStatus::Invalid, Some(error)),
            }
        }
        Ok(Fetched::NotModified) if cache.manifest.is_some() => {
            cache.checked_at = now;
            (CheckStatus::NotModified, None)
        }
        Ok(Fetched::NotModified) => (
            CheckStatus::Invalid,
            Some("the server answered 304 Not Modified, but no manifest is cached".into()),
        ),
        Err(error) => (CheckStatus::Offline, Some(error)),
    };
    // A cache that cannot be written only costs the next check a download.
    if matches!(status, CheckStatus::Fetched | CheckStatus::NotModified) {
        let _ = cache.save(cache_path);
    }
    UpdateCheck::from_manifest(
        cache.manifest,
        installation,
        url,
        status,
        cache.checked_at,
        error,
    )
}

// ---------------------------------------------------------------------------------------------
// The verified download

/// Writes to a file while counting and hashing, refusing more bytes than expected.
struct Verifying<'a> {
    file: &'a mut std::fs::File,
    hash: Sha256,
    written: u64,
    limit: u64,
}

impl Write for Verifying<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.written + buf.len() as u64 > self.limit {
            return Err(std::io::Error::other(format!(
                "larger than the {} bytes update.json gives",
                self.limit
            )));
        }
        let n = self.file.write(buf)?;
        self.hash.update(&buf[..n]);
        self.written += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

/// Whether the file at `path` has the asset's size and SHA-256.
pub fn verify_file(path: &Path, asset: &ReleaseAsset) -> Result<(), String> {
    let name = &asset.name;
    let size = std::fs::metadata(path)
        .map_err(|e| format!("{name}: {e}"))?
        .len();
    if size != asset.size {
        return Err(format!(
            "{name}: {size} bytes where update.json gives {}",
            asset.size
        ));
    }
    let actual = sha256_file(path).map_err(|e| format!("{name}: {e}"))?;
    if actual != asset.sha256 {
        return Err(format!(
            "{name}: SHA-256 mismatch: update.json gives {}, the file is {actual}",
            asset.sha256
        ));
    }
    Ok(())
}

/// Downloads `asset` into a private temporary file in `dir`, then atomically persists it as
/// `<name>` only when its size and SHA-256 match the manifest. On any mismatch or error the
/// temporary file is deleted and the error names the file. Nothing outside `dir` is touched.
pub fn download_verified(
    asset: &ReleaseAsset,
    dir: &Path,
    fetch: &mut dyn Fetch,
) -> Result<PathBuf, String> {
    let name = &asset.name;
    if !plain_file_name(name) {
        return Err(format!("{name:?} is not a plain file name"));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let done = dir.join(name);
    // A file verified on an earlier try is not downloaded again.
    if verify_file(&done, asset).is_ok() {
        return Ok(done);
    }
    let mut temp = tempfile::Builder::new()
        .prefix(&format!(".{name}."))
        .suffix(".part")
        .tempfile_in(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    let fail = |message: String| {
        Err(format!(
            "{message}; the temporary download for {name} was deleted"
        ))
    };
    let mut sink = Verifying {
        file: temp.as_file_mut(),
        hash: Sha256::new(),
        written: 0,
        limit: asset.size,
    };
    let fetched = fetch.download(&asset.url, asset.size, &mut sink);
    let (written, hash) = (sink.written, sink.hash.clone().finish());
    if let Err(error) = fetched {
        return fail(format!("{name}: {error}"));
    }
    if let Err(error) = temp
        .as_file_mut()
        .flush()
        .and_then(|()| temp.as_file_mut().sync_all())
    {
        return fail(format!("{name}: {error}"));
    }
    if written != asset.size {
        return fail(format!(
            "{name}: received {written} bytes where update.json gives {}",
            asset.size
        ));
    }
    let actual = hex(&hash);
    if actual != asset.sha256 {
        return fail(format!(
            "{name}: SHA-256 mismatch: update.json gives {}, the download is {actual}",
            asset.sha256
        ));
    }
    if let Err(error) = temp.persist(&done) {
        return fail(format!("{name}: {}", error.error));
    }
    Ok(done)
}

/// Copies `source` into an isolated temporary file inside `updates_dir` while checking its exact
/// size and SHA-256 against `asset`, keeping the verified bytes isolated from concurrent writes.
fn stage_verified_for_install(
    source: &Path,
    asset: &ReleaseAsset,
    updates_dir: &Path,
) -> Result<tempfile::NamedTempFile, String> {
    let name = &asset.name;
    if !plain_file_name(name) {
        return Err(format!("{name:?} is not a plain file name"));
    }
    std::fs::create_dir_all(updates_dir).map_err(|e| format!("{}: {e}", updates_dir.display()))?;
    let mut input =
        std::fs::File::open(source).map_err(|e| format!("{}: {e}", source.display()))?;
    let mut temp = tempfile::Builder::new()
        .prefix(".install-")
        .suffix(&format!("-{name}"))
        .tempfile_in(updates_dir)
        .map_err(|e| format!("{}: {e}", updates_dir.display()))?;
    let mut sink = Verifying {
        file: temp.as_file_mut(),
        hash: Sha256::new(),
        written: 0,
        limit: asset.size,
    };
    let mut limited = (&mut input).take(asset.size.saturating_add(1));
    if let Err(error) = std::io::copy(&mut limited, &mut sink) {
        return Err(format!("{name}: {error}"));
    }
    let (written, hash) = (sink.written, sink.hash.clone().finish());
    temp.as_file_mut()
        .flush()
        .and_then(|()| temp.as_file_mut().sync_all())
        .map_err(|e| format!("{name}: {e}"))?;
    if written != asset.size {
        return Err(format!(
            "{name}: {written} bytes where update.json gives {}",
            asset.size
        ));
    }
    let actual = hex(&hash);
    if actual != asset.sha256 {
        return Err(format!(
            "{name}: SHA-256 mismatch: update.json gives {}, the file is {actual}",
            asset.sha256
        ));
    }
    Ok(temp)
}

// ---------------------------------------------------------------------------------------------
// Installing

/// `path` with `suffix` added to its file name: `FashionCraft.app` → `FashionCraft.app.prev`.
pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().map(OsString::from).unwrap_or_default();
    name.push(suffix);
    path.with_file_name(name)
}

/// Acquires a non-blocking exclusive OS file lock on `lock_path` so overlapping updates or
/// atomic swaps cannot corrupt `.prev` backups or staged artifacts. The lock file itself is
/// never unlinked so concurrent processes contend on the same inode.
pub fn try_lock_path(lock_path: &Path) -> Result<std::fs::File, String> {
    if let Some(parent) = lock_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(lock_path)
        .map_err(|e| format!("{}: {e}", lock_path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err(format!(
            "Another FashionCraft update is already in progress ({})",
            lock_path.display()
        )),
        Err(std::fs::TryLockError::Error(e)) => Err(format!("{}: {e}", lock_path.display())),
    }
}

/// Replaces the file `target` with a copy of `new_file`: the old one is copied to
/// `<target>.prev`, the new one is staged privately beside the target, made executable and
/// atomically renamed over it, so the target is always either the old or the new file.
/// Serialized per target so overlapping updates cannot clobber `.prev`.
pub fn replace_file_atomically(target: &Path, new_file: &Path) -> Result<PathBuf, String> {
    let _lock = try_lock_path(&with_suffix(target, ".update.lock"))?;
    replace_file_atomically_unlocked(target, new_file)
}

fn replace_file_atomically_unlocked(target: &Path, new_file: &Path) -> Result<PathBuf, String> {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let backup = with_suffix(target, ".prev");
    std::fs::copy(target, &backup)
        .map_err(|e| format!("Could not back up {}: {e}", target.display()))?;
    let result = (|| -> std::io::Result<()> {
        let mut staged = tempfile::Builder::new()
            .prefix(".stage-")
            .suffix(".new")
            .tempfile_in(parent)?;
        let mut src = std::fs::File::open(new_file)?;
        std::io::copy(&mut src, staged.as_file_mut())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(staged.path(), std::fs::Permissions::from_mode(0o755))?;
        }
        staged.as_file().sync_all()?;
        staged.persist(target).map(|_| ()).map_err(|e| e.error)
    })();
    if let Err(error) = result {
        return Err(format!("Could not replace {}: {error}", target.display()));
    }
    Ok(backup)
}

/// Puts the backup [`replace_file_atomically`] made back in place.
pub fn rollback_file(target: &Path, backup: &Path) -> Result<(), String> {
    std::fs::rename(backup, target)
        .map_err(|e| format!("Could not restore {}: {e}", target.display()))
}

/// Moves the bundle `app` to `<app>.prev` (replacing an older one) and `staged` into its
/// place; on failure the bundle is put back. Returns the previous bundle.
/// Serialized per bundle so overlapping swaps cannot delete an active `.prev` backup.
pub fn swap_bundle(app: &Path, staged: &Path) -> Result<PathBuf, String> {
    let _lock = try_lock_path(&with_suffix(app, ".update.lock"))?;
    swap_bundle_unlocked(app, staged)
}

fn swap_bundle_unlocked(app: &Path, staged: &Path) -> Result<PathBuf, String> {
    let previous = with_suffix(app, ".prev");
    if previous.exists() {
        std::fs::remove_dir_all(&previous)
            .map_err(|e| format!("Could not remove {}: {e}", previous.display()))?;
    }
    std::fs::rename(app, &previous)
        .map_err(|e| format!("Could not move {} aside: {e}", app.display()))?;
    if let Err(error) = std::fs::rename(staged, app) {
        let _ = std::fs::rename(&previous, app);
        return Err(format!(
            "Could not move the new {} in: {error}",
            app.display()
        ));
    }
    Ok(previous)
}

/// Puts the previous bundle back after a failed start of the new one.
pub fn restore_bundle(app: &Path, previous: &Path) -> Result<(), String> {
    if app.exists() {
        std::fs::remove_dir_all(app).map_err(|e| format!("{}: {e}", app.display()))?;
    }
    std::fs::rename(previous, app).map_err(|e| format!("Could not restore {}: {e}", app.display()))
}

/// The `<string>` values that follow `<key>key</key>` in an XML property list.
pub fn plist_strings(xml: &str, key: &str) -> Vec<String> {
    let marker = format!("<key>{key}</key>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find(&marker) {
        rest = &rest[at + marker.len()..];
        let trimmed = rest.trim_start();
        if let Some(value) = trimmed.strip_prefix("<string>")
            && let Some(end) = value.find("</string>")
        {
            out.push(
                value[..end]
                    .replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&quot;", "\"")
                    .replace("&apos;", "'")
                    .replace("&amp;", "&"),
            );
        }
    }
    out
}

/// The Team ID in `codesign -dv` output; none for ad hoc or unsigned code.
pub fn team_identifier(codesign_output: &str) -> Option<String> {
    codesign_output.lines().find_map(|line| {
        let id = line.trim().strip_prefix("TeamIdentifier=")?.trim();
        (!id.is_empty() && id != "not set").then(|| id.to_owned())
    })
}

/// Reads the running bundle's Team ID from `codesign -dv` status and stderr: unsigned and
/// ad-hoc apps return `Ok(None)`, while ambiguous diagnostics, malformed Team IDs, and errors
/// return `Err` to fail closed.
pub fn running_team_identifier(
    codesign_ok: bool,
    app: &Path,
    stderr: &str,
) -> Result<Option<String>, String> {
    if codesign_ok {
        if let Some(team) = team_identifier(stderr) {
            if !team.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err(format!(
                    "The running app has a malformed Team ID ({team:?})"
                ));
            }
            return Ok(Some(team));
        }
        if stderr
            .lines()
            .any(|line| matches!(line.trim(), "TeamIdentifier=not set" | "Signature=adhoc"))
        {
            return Ok(None);
        }
        return Err(format!(
            "codesign returned unexpected output for {}: {}",
            app.display(),
            stderr.trim()
        ));
    }
    let expected_unsigned = format!("{}: code object is not signed at all", app.display());
    if stderr.trim() == expected_unsigned {
        return Ok(None);
    }
    Err(format!(
        "codesign could not inspect {}: {}",
        app.display(),
        stderr.trim()
    ))
}

/// Text for a single-quoted PowerShell string (doubling ASCII and typographic single quotes).
fn ps_quote(path: &Path) -> String {
    let text = path.to_string_lossy();
    let mut out = String::with_capacity(text.len() + 2);
    out.push('\'');
    for ch in text.chars() {
        out.push(ch);
        if matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

/// The helper that installs a downloaded `.msi` once FashionCraft (`pid`) has exited, then
/// starts it again. Written with a UTF-8 BOM for Windows PowerShell 5.1; aborts if `pid` is
/// still alive after waiting. msiexec keeps the previous version when the install fails.
pub fn msi_helper_script(pid: u32, msi: &Path, exe: &Path, log: &Path) -> String {
    format!(
        "\u{feff}# FashionCraft update: install the new version once FashionCraft has closed.\r\n\
         $ErrorActionPreference = 'Continue'\r\n\
         $msi = {msi}\r\n\
         $log = {log}\r\n\
         try {{ Wait-Process -Id {pid} -Timeout 600 -ErrorAction SilentlyContinue }} catch {{}}\r\n\
         if (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{\r\n\
         \x20 if ([System.IO.Path]::GetFileName($msi).StartsWith('.install-')) {{\r\n\
         \x20   Remove-Item -LiteralPath $msi -Force -ErrorAction SilentlyContinue\r\n\
         \x20 }}\r\n\
         \x20 if ($PSCommandPath -and [System.IO.Path]::GetFileName($PSCommandPath).StartsWith('fashioncraft-update-')) {{\r\n\
         \x20   Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue\r\n\
         \x20 }}\r\n\
         \x20 exit 1\r\n\
         }}\r\n\
         $msiLockPath = Join-Path (Split-Path -Parent $log) 'msi-helper.lock'\r\n\
         $msiLock = try {{ [System.IO.File]::Open($msiLockPath, [System.IO.FileMode]::OpenOrCreate, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None) }} catch {{ $null }}\r\n\
         if ($null -eq $msiLock) {{\r\n\
         \x20 if ([System.IO.Path]::GetFileName($msi).StartsWith('.install-')) {{\r\n\
         \x20   Remove-Item -LiteralPath $msi -Force -ErrorAction SilentlyContinue\r\n\
         \x20 }}\r\n\
         \x20 if ($PSCommandPath -and [System.IO.Path]::GetFileName($PSCommandPath).StartsWith('fashioncraft-update-')) {{\r\n\
         \x20   Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue\r\n\
         \x20 }}\r\n\
         \x20 exit 1\r\n\
         }}\r\n\
         try {{\r\n\
         \x20 Start-Process -FilePath 'msiexec.exe' -ArgumentList @('/i', ('\"' + $msi + '\"'), '/qb', '/l*v', ('\"' + $log + '\"')) -Wait\r\n\
         }} finally {{\r\n\
         \x20 if ($msiLock) {{ $msiLock.Dispose() }}\r\n\
         \x20 if ([System.IO.Path]::GetFileName($msi).StartsWith('.install-')) {{\r\n\
         \x20   Remove-Item -LiteralPath $msi -Force -ErrorAction SilentlyContinue\r\n\
         \x20 }}\r\n\
         \x20 if ($PSCommandPath -and [System.IO.Path]::GetFileName($PSCommandPath).StartsWith('fashioncraft-update-')) {{\r\n\
         \x20   Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue\r\n\
         \x20 }}\r\n\
         }}\r\n\
         Start-Process -FilePath {exe}\r\n",
        msi = ps_quote(msi),
        log = ps_quote(log),
        exe = ps_quote(exe),
    )
}

/// The helper that swaps a portable folder's files for the staged ones once FashionCraft
/// (`pid`) has exited: written with a UTF-8 BOM for Windows PowerShell 5.1; aborts before
/// modifying files if `pid` is still alive or another helper holds `.fashioncraft-update.lock`.
/// Each replaced entry moves to `backup` first, and on failure newly added entries are removed
/// and moved ones restored, while `staging`, its outer staging folder, and the temporary `.ps1`
/// helper are cleaned in `finally`.
pub fn portable_helper_script(pid: u32, dir: &Path, staging: &Path, backup: &Path) -> String {
    let outer_staging = match staging.parent() {
        Some(parent) if parent != dir => parent,
        _ => staging,
    };
    format!(
        "\u{feff}# FashionCraft update: swap in the new files once FashionCraft has closed.\r\n\
         $ErrorActionPreference = 'Stop'\r\n\
         $dir = {dir}\r\n\
         $staging = {staging}\r\n\
         $backup = {backup}\r\n\
         $outerStaging = {outer_staging}\r\n\
         try {{ Wait-Process -Id {pid} -Timeout 600 -ErrorAction SilentlyContinue }} catch {{}}\r\n\
         if (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{\r\n\
         \x20 Remove-Item -LiteralPath $staging -Recurse -Force -ErrorAction SilentlyContinue\r\n\
         \x20 Remove-Item -LiteralPath $outerStaging -Recurse -Force -ErrorAction SilentlyContinue\r\n\
         \x20 if ($PSCommandPath -and [System.IO.Path]::GetFileName($PSCommandPath).StartsWith('fashioncraft-update-')) {{\r\n\
         \x20   Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue\r\n\
         \x20 }}\r\n\
         \x20 exit 1\r\n\
         }}\r\n\
         $lockPath = Join-Path $dir '.fashioncraft-update.lock'\r\n\
         $lock = try {{ [System.IO.File]::Open($lockPath, [System.IO.FileMode]::OpenOrCreate, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None) }} catch {{ $null }}\r\n\
         if ($null -eq $lock) {{\r\n\
         \x20 Remove-Item -LiteralPath $staging -Recurse -Force -ErrorAction SilentlyContinue\r\n\
         \x20 Remove-Item -LiteralPath $outerStaging -Recurse -Force -ErrorAction SilentlyContinue\r\n\
         \x20 if ($PSCommandPath -and [System.IO.Path]::GetFileName($PSCommandPath).StartsWith('fashioncraft-update-')) {{\r\n\
         \x20   Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue\r\n\
         \x20 }}\r\n\
         \x20 exit 1\r\n\
         }}\r\n\
         Start-Sleep -Milliseconds 500\r\n\
         if (Test-Path -LiteralPath $backup) {{ Remove-Item -LiteralPath $backup -Recurse -Force }}\r\n\
         New-Item -ItemType Directory -Path $backup | Out-Null\r\n\
         $moved = @()\r\n\
         $added = @()\r\n\
         try {{\r\n\
         \x20 foreach ($item in Get-ChildItem -LiteralPath $staging -Force) {{\r\n\
         \x20   $dest = Join-Path $dir $item.Name\r\n\
         \x20   if (Test-Path -LiteralPath $dest) {{\r\n\
         \x20     Move-Item -LiteralPath $dest -Destination (Join-Path $backup $item.Name) -Force\r\n\
         \x20     $moved += $item.Name\r\n\
         \x20   }} else {{\r\n\
         \x20     $added += $item.Name\r\n\
         \x20   }}\r\n\
         \x20   Move-Item -LiteralPath $item.FullName -Destination $dest -Force\r\n\
         \x20 }}\r\n\
         }} catch {{\r\n\
         \x20 foreach ($name in $added) {{\r\n\
         \x20   $dest = Join-Path $dir $name\r\n\
         \x20   if (Test-Path -LiteralPath $dest) {{ Remove-Item -LiteralPath $dest -Recurse -Force -ErrorAction SilentlyContinue }}\r\n\
         \x20 }}\r\n\
         \x20 foreach ($name in $moved) {{\r\n\
         \x20   $dest = Join-Path $dir $name\r\n\
         \x20   $saved = Join-Path $backup $name\r\n\
         \x20   if (Test-Path -LiteralPath $saved) {{\r\n\
         \x20     if (Test-Path -LiteralPath $dest) {{ Remove-Item -LiteralPath $dest -Recurse -Force -ErrorAction SilentlyContinue }}\r\n\
         \x20     Move-Item -LiteralPath $saved -Destination $dest -Force -ErrorAction SilentlyContinue\r\n\
         \x20   }}\r\n\
         \x20 }}\r\n\
         }} finally {{\r\n\
         \x20 if ($lock) {{ $lock.Dispose() }}\r\n\
         \x20 Remove-Item -LiteralPath $staging -Recurse -Force -ErrorAction SilentlyContinue\r\n\
         \x20 Remove-Item -LiteralPath $outerStaging -Recurse -Force -ErrorAction SilentlyContinue\r\n\
         \x20 if ($PSCommandPath -and [System.IO.Path]::GetFileName($PSCommandPath).StartsWith('fashioncraft-update-')) {{\r\n\
         \x20   Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue\r\n\
         \x20 }}\r\n\
         }}\r\n\
         Start-Process -FilePath (Join-Path $dir 'fashioncraft.exe')\r\n",
        dir = ps_quote(dir),
        staging = ps_quote(staging),
        backup = ps_quote(backup),
        outer_staging = ps_quote(outer_staging),
    )
}

/// Extracts the `.zip` at `archive` into `into` (stored and deflated entries; no ZIP64).
/// Entries that would land outside `into` are refused. Returns the number of files.
pub fn extract_zip(archive: &Path, into: &Path) -> Result<usize, String> {
    let data = std::fs::read(archive).map_err(|e| format!("{}: {e}", archive.display()))?;
    let bad = |what: &str| format!("{}: {what}", archive.display());
    let u16_at = |at: usize| -> Option<u16> {
        Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
    };
    let u32_at = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
    };
    // The end of the central directory: the last signature within 64 KiB of the end.
    let from = data.len().saturating_sub(22 + 65_535);
    let end = (from..data.len().saturating_sub(21))
        .rev()
        .find(|&at| u32_at(at) == Some(0x0605_4b50))
        .ok_or_else(|| bad("not a zip archive"))?;
    let entries = u16_at(end + 10).ok_or_else(|| bad("truncated"))? as usize;
    let directory = u32_at(end + 16).ok_or_else(|| bad("truncated"))?;
    if directory == u32::MAX || entries == u16::MAX as usize {
        return Err(bad("ZIP64 archives are not supported"));
    }
    std::fs::create_dir_all(into).map_err(|e| format!("{}: {e}", into.display()))?;
    let mut at = directory as usize;
    let mut files = 0;
    for _ in 0..entries {
        if u32_at(at) != Some(0x0201_4b50) {
            return Err(bad("damaged central directory"));
        }
        let field = |offset: usize| u16_at(at + offset).ok_or_else(|| bad("truncated"));
        let method = field(10)?;
        let packed = u32_at(at + 20).ok_or_else(|| bad("truncated"))? as usize;
        let size = u32_at(at + 24).ok_or_else(|| bad("truncated"))? as usize;
        let (name_len, extra_len, comment_len) = (
            field(28)? as usize,
            field(30)? as usize,
            field(32)? as usize,
        );
        let local = u32_at(at + 42).ok_or_else(|| bad("truncated"))? as usize;
        let name = data
            .get(at + 46..at + 46 + name_len)
            .ok_or_else(|| bad("truncated"))?;
        let name = String::from_utf8_lossy(name).replace('\\', "/");
        at += 46 + name_len + extra_len + comment_len;
        let mut path = into.to_path_buf();
        for part in name.split('/').filter(|p| !p.is_empty() && *p != ".") {
            if part == ".." || part.contains(':') {
                return Err(bad(&format!("entry {name} would land outside the folder")));
            }
            path.push(part);
        }
        if name.starts_with('/') {
            return Err(bad(&format!("entry {name} is an absolute path")));
        }
        if name.ends_with('/') {
            std::fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            continue;
        }
        if u32_at(local) != Some(0x0403_4b50) {
            return Err(bad(&format!("entry {name} has no local header")));
        }
        let start = local
            + 30
            + u16_at(local + 26).ok_or_else(|| bad("truncated"))? as usize
            + u16_at(local + 28).ok_or_else(|| bad("truncated"))? as usize;
        let raw = data
            .get(start..start + packed)
            .ok_or_else(|| bad(&format!("entry {name} is truncated")))?;
        let bytes = match method {
            0 => raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, size)
                .map_err(|e| bad(&format!("entry {name}: {e:?}")))?,
            other => return Err(bad(&format!("entry {name}: compression method {other}"))),
        };
        if bytes.len() != size {
            return Err(bad(&format!("entry {name} has the wrong size")));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        files += 1;
    }
    Ok(files)
}

/// The folder in `staging` that holds `fashioncraft.exe`: `staging` itself, or its one
/// subfolder when the archive wraps the files in one.
pub fn portable_root(staging: &Path) -> Option<PathBuf> {
    if staging.join("fashioncraft.exe").is_file() {
        return Some(staging.to_path_buf());
    }
    let dirs: Vec<PathBuf> = std::fs::read_dir(staging)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    match dirs.as_slice() {
        [only] if only.join("fashioncraft.exe").is_file() => Some(only.clone()),
        _ => None,
    }
}

/// Starts `program` and watches it for a few seconds: an error, or an exit with a failure
/// status in that time, is a failed start.
pub fn launch_and_watch(
    program: &Path,
    args: &[OsString],
    remove_env: &[&str],
) -> Result<(), String> {
    let mut command = std::process::Command::new(program);
    command.args(args);
    for key in remove_env {
        command.env_remove(key);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("{} did not start: {e}", program.display()))?;
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(3) {
        match child.try_wait() {
            Ok(Some(status)) if !status.success() => {
                return Err(format!("{} exited at start ({status})", program.display()));
            }
            Ok(Some(_)) => return Ok(()),
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

/// What an install did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallOutcome {
    pub message: String,
    /// Whether this process should quit now (the new version is starting, or a helper waits
    /// for this process to exit).
    pub quit: bool,
}

/// Installs the verified download `file` of `manifest` over `installation`. A new program is
/// started when the install is complete (`relaunch`); the caller then quits.
pub fn install(
    installation: &Installation,
    manifest: &UpdateManifest,
    file: &Path,
    updates_dir: &Path,
    relaunch: bool,
) -> Result<InstallOutcome, String> {
    let target = installation.target.as_deref();
    if !matches!(
        (installation.kind, target),
        (
            InstallKind::LinuxAppImage
                | InstallKind::MacOsAppBundle
                | InstallKind::WindowsMsi
                | InstallKind::WindowsPortableZip,
            Some(_)
        )
    ) {
        return Err(format!(
            "FashionCraft does not update this install itself ({}): download it from {}",
            installation.kind.as_str(),
            if manifest.notes_url.is_empty() {
                RELEASES_URL
            } else {
                &manifest.notes_url
            }
        ));
    }
    let asset = manifest
        .asset_for(installation.kind, installation.os)
        .ok_or_else(|| {
            format!(
                "update.json has no asset for {} on {}",
                installation.kind.as_str(),
                installation.os.as_str()
            )
        })?;
    std::fs::create_dir_all(updates_dir).map_err(|e| format!("{}: {e}", updates_dir.display()))?;
    let _updates_lock = try_lock_path(&updates_dir.join("install.lock"))?;
    let _target_lock = match (installation.kind, target) {
        (InstallKind::LinuxAppImage, Some(appimage)) => {
            Some(try_lock_path(&with_suffix(appimage, ".update.lock"))?)
        }
        (InstallKind::MacOsAppBundle, Some(app)) => {
            Some(try_lock_path(&with_suffix(app, ".update.lock"))?)
        }
        (InstallKind::WindowsPortableZip, Some(dir)) => {
            Some(try_lock_path(&dir.join(".fashioncraft-update.lock"))?)
        }
        _ => None,
    };
    let staged_download = stage_verified_for_install(file, asset, updates_dir)?;
    match (installation.kind, target) {
        (InstallKind::LinuxAppImage, Some(appimage)) => {
            let backup = replace_file_atomically_unlocked(appimage, staged_download.path())?;
            if relaunch
                && let Err(error) =
                    launch_and_watch(appimage, &[], &["APPDIR", "APPIMAGE", "ARGV0", "OWD"])
            {
                rollback_file(appimage, &backup)?;
                return Err(format!(
                    "The new version did not start ({error}); the previous version was restored"
                ));
            }
            Ok(InstallOutcome {
                message: format!(
                    "FashionCraft {} installed; the previous version is kept as {}",
                    manifest.version,
                    backup.display()
                ),
                quit: relaunch,
            })
        }
        (InstallKind::MacOsAppBundle, Some(app)) => {
            install_macos_bundle(app, staged_download.path(), &manifest.version, relaunch)
        }
        (InstallKind::WindowsMsi, Some(_)) => {
            let exe = installation
                .exe
                .clone()
                .ok_or("The running program is unknown")?;
            let (_, private_msi) = staged_download
                .keep()
                .map_err(|e| format!("{}: {}", e.file.path().display(), e.error))?;
            let script = msi_helper_script(
                std::process::id(),
                &private_msi,
                &exe,
                &updates_dir.join(format!("msi-install-{}.log", std::process::id())),
            );
            if let Err(error) = spawn_helper(updates_dir, &script) {
                let _ = std::fs::remove_file(&private_msi);
                return Err(error);
            }
            Ok(InstallOutcome {
                message: format!(
                    "FashionCraft {} installs once this window closes",
                    manifest.version
                ),
                quit: true,
            })
        }
        (InstallKind::WindowsPortableZip, Some(dir)) => {
            let staging_dir = tempfile::Builder::new()
                .prefix(".update-staging-")
                .tempdir_in(dir)
                .map_err(|e| format!("{}: {e}", dir.display()))?;
            let staging = staging_dir.keep();
            if let Err(error) = extract_zip(staged_download.path(), &staging) {
                let _ = std::fs::remove_dir_all(&staging);
                return Err(error);
            }
            let Some(root) = portable_root(&staging) else {
                let _ = std::fs::remove_dir_all(&staging);
                return Err(format!(
                    "{}: no fashioncraft.exe in the archive",
                    manifest.version
                ));
            };
            let script = portable_helper_script(std::process::id(), dir, &root, &dir.join(".prev"));
            if let Err(error) = spawn_helper(updates_dir, &script) {
                let _ = std::fs::remove_dir_all(&staging);
                return Err(error);
            }
            Ok(InstallOutcome {
                message: format!(
                    "FashionCraft {} installs once this window closes",
                    manifest.version
                ),
                quit: true,
            })
        }
        _ => unreachable!(),
    }
}

/// Writes `script` into a private `.ps1` file in `dir` and starts it with PowerShell,
/// detached from this process.
#[cfg(windows)]
fn spawn_helper(dir: &Path, script: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut temp = tempfile::Builder::new()
        .prefix("fashioncraft-update-")
        .suffix(".ps1")
        .tempfile_in(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    temp.as_file_mut()
        .write_all(script.as_bytes())
        .and_then(|()| temp.as_file_mut().flush())
        .map_err(|e| format!("{}: {e}", temp.path().display()))?;
    let (_, path) = temp
        .keep()
        .map_err(|e| format!("{}: {}", e.file.path().display(), e.error))?;
    match std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ])
        .arg(&path)
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
    {
        Ok(_) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            Err(format!("The update helper did not start: {e}"))
        }
    }
}

#[cfg(not(windows))]
fn spawn_helper(_dir: &Path, _script: &str) -> Result<(), String> {
    Err("The Windows update helper runs on Windows only".into())
}

/// Runs a tool and returns its standard output and error, or why it failed.
fn run_tool(program: &str, args: &[&std::ffi::OsStr]) -> Result<(String, String), String> {
    let output = std::process::Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if !output.status.success() {
        return Err(format!(
            "{program} failed ({}): {}",
            output.status,
            stderr.trim()
        ));
    }
    Ok((stdout, stderr))
}

/// Detaches a mounted disk image when dropped.
struct Mounted(PathBuf);

impl Drop for Mounted {
    fn drop(&mut self) {
        let quiet = run_tool(
            "hdiutil",
            &["detach".as_ref(), self.0.as_os_str(), "-quiet".as_ref()],
        );
        if quiet.is_err() {
            let _ = run_tool(
                "hdiutil",
                &["detach".as_ref(), self.0.as_os_str(), "-force".as_ref()],
            );
        }
    }
}

/// Replaces the bundle `app` with the one in the disk image `dmg`, after checking its version
/// and its Team ID, keeping the current bundle as `<app>.prev` until the new one has started.
fn install_macos_bundle(
    app: &Path,
    dmg: &Path,
    version: &str,
    relaunch: bool,
) -> Result<InstallOutcome, String> {
    let (plist, _) = run_tool(
        "hdiutil",
        &[
            "attach".as_ref(),
            "-nobrowse".as_ref(),
            "-readonly".as_ref(),
            "-noautoopen".as_ref(),
            "-plist".as_ref(),
            dmg.as_os_str(),
        ],
    )?;
    let mount = plist_strings(&plist, "mount-point")
        .into_iter()
        .next()
        .ok_or("The disk image mounted nowhere")?;
    let mounted = Mounted(PathBuf::from(&mount));
    let wanted = app.file_name().map(OsString::from).unwrap_or_default();
    let candidates: Vec<PathBuf> = std::fs::read_dir(&mounted.0)
        .map_err(|e| format!("{mount}: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "app"))
        .collect();
    let new_app = candidates
        .iter()
        .find(|p| p.file_name() == Some(wanted.as_os_str()))
        .or(candidates.first())
        .ok_or("The disk image holds no app")?
        .clone();
    let info = std::fs::read_to_string(new_app.join("Contents/Info.plist"))
        .map_err(|e| format!("{}: {e}", new_app.display()))?;
    let found = plist_strings(&info, "CFBundleShortVersionString")
        .into_iter()
        .next()
        .unwrap_or_default();
    if found != version {
        return Err(format!(
            "The disk image holds FashionCraft {found}, not {version}"
        ));
    }
    // A signed install takes only an update signed by the same team; fail closed on codesign errors.
    let inspect = std::process::Command::new("codesign")
        .args(["-dv", "--verbose=2"])
        .arg(app)
        .output()
        .map_err(|e| format!("codesign: {e}"))?;
    let running = String::from_utf8_lossy(&inspect.stderr);
    if let Some(team) = running_team_identifier(inspect.status.success(), app, &running)? {
        let (_, new) = run_tool(
            "codesign",
            &["-dv".as_ref(), "--verbose=2".as_ref(), new_app.as_os_str()],
        )?;
        if team_identifier(&new).as_deref() != Some(team.as_str()) {
            return Err(format!(
                "The new FashionCraft is not signed by the same team ({team})"
            ));
        }
        let requirement =
            format!("=anchor apple generic and certificate leaf[subject.OU] = \"{team}\"");
        run_tool(
            "codesign",
            &[
                "--verify".as_ref(),
                "--strict".as_ref(),
                "-R".as_ref(),
                requirement.as_ref(),
                new_app.as_os_str(),
            ],
        )?;
    }
    run_tool(
        "codesign",
        &[
            "--verify".as_ref(),
            "--strict".as_ref(),
            new_app.as_os_str(),
        ],
    )?;
    let app_parent = app
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let staged_dir = tempfile::Builder::new()
        .prefix(".stage-")
        .suffix(".app.new")
        .tempdir_in(app_parent)
        .map_err(|e| format!("{}: {e}", app_parent.display()))?;
    let staged = staged_dir.path().join("FashionCraft.app");
    run_tool("ditto", &[new_app.as_os_str(), staged.as_os_str()])?;
    let executable = plist_strings(&info, "CFBundleExecutable")
        .into_iter()
        .next()
        .unwrap_or_else(|| "FashionCraft".into());
    drop(mounted);
    let previous = swap_bundle_unlocked(app, &staged)?;
    if relaunch
        && let Err(error) =
            launch_and_watch(&app.join("Contents/MacOS").join(&executable), &[], &[])
    {
        restore_bundle(app, &previous)?;
        return Err(format!(
            "The new version did not start ({error}); the previous version was restored"
        ));
    }
    Ok(InstallOutcome {
        message: format!(
            "FashionCraft {version} installed; the previous version is kept as {}",
            previous.display()
        ),
        quit: relaunch,
    })
}
