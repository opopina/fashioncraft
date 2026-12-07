//! The updater (`fashioncraft::update`): SHA-256 against the FIPS 180-4 examples, version
//! precedence, the manifest, the ETag cache and the offline check, the verified download, how
//! an install is recognised, and the atomic replacement with its rollback. Everything runs on
//! temporary files and stand-in fetchers: no network, no installed program touched.
use fashioncraft::update::{
    self as up, CheckMode, CheckStatus, Fetch, Fetched, InstallKind, Os, ReleaseAsset, UpdateCache,
    UpdateManifest, Validator, Version,
};
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------------------------
// SHA-256

/// The FIPS 180-4 / NIST CSRC examples (one block, two blocks, the 896-bit message and a
/// million `a`), whole and fed a few bytes at a time.
#[test]
fn sha256_matches_the_nist_examples() {
    let cases: [(&[u8], &str); 4] = [
        (
            b"",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
        (
            b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1",
        ),
    ];
    for (message, digest) in cases {
        assert_eq!(up::hex(&up::sha256(message)), digest);
        for step in [1, 3, 63, 64, 65] {
            let mut hash = up::Sha256::new();
            for piece in message.chunks(step) {
                hash.update(piece);
            }
            assert_eq!(up::hex(&hash.finish()), digest, "step {step}");
        }
    }
    let million = vec![b'a'; 1_000_000];
    assert_eq!(
        up::hex(&up::sha256(&million)),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
    // Lengths around the padding boundary agree between one call and many.
    for len in 50..70 {
        let data: Vec<u8> = (0..len as u8).collect();
        let mut hash = up::Sha256::new();
        hash.update(&data[..len / 2]);
        hash.update(&data[len / 2..]);
        assert_eq!(hash.finish(), up::sha256(&data), "{len}");
    }
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("abc");
    std::fs::write(&file, b"abc").unwrap();
    assert_eq!(
        up::sha256_file(&file).unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

// ---------------------------------------------------------------------------------------------
// Versions

#[test]
fn versions_follow_semantic_version_precedence() {
    assert!(up::is_newer("0.2.7", "0.2.6"));
    assert!(up::is_newer("v0.2.7", "0.2.6"));
    assert!(!up::is_newer("0.2.6", "0.2.6"));
    assert!(!up::is_newer("0.2.5", "0.2.6"));
    assert!(!up::is_newer("0.2.6+build.7", "0.2.6"));
    assert!(up::is_newer("0.10.0", "0.9.9"));
    assert!(up::is_newer("1.0.0", "0.99.99"));
    assert!(!up::is_newer("0.2.7-rc.1", "0.2.7"));
    assert!(up::is_newer("0.2.7-rc.1", "0.2.6"));
    // The chain of the semantic versioning specification, each newer than the one before.
    let chain = [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
    ];
    for pair in chain.windows(2) {
        assert!(up::is_newer(pair[1], pair[0]), "{} > {}", pair[1], pair[0]);
        assert!(!up::is_newer(pair[0], pair[1]), "{} < {}", pair[0], pair[1]);
    }
    for bad in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "1.x.3",
        "1.2.3-",
        "1.2.3-a..b",
        "latest",
    ] {
        assert!(Version::parse(bad).is_none(), "{bad:?}");
        assert!(!up::is_newer(bad, "0.0.1"), "{bad:?}");
    }
    assert_eq!(
        Version::parse(up::CURRENT_VERSION).map(|v| v.pre.len()),
        Some(0)
    );
}

// ---------------------------------------------------------------------------------------------
// The manifest

fn asset(name: &str, data: &[u8], os: &str, arch: &str, kind: &str) -> ReleaseAsset {
    ReleaseAsset {
        name: name.into(),
        url: format!("https://example.invalid/download/{name}"),
        sha256: up::hex(&up::sha256(data)),
        size: data.len() as u64,
        os: os.into(),
        arch: arch.into(),
        kind: kind.into(),
    }
}

/// A release of every file the workflow publishes.
fn manifest(version: &str) -> UpdateManifest {
    UpdateManifest {
        version: version.into(),
        tag: format!("v{version}"),
        notes_url: format!("https://github.com/opopina/fashioncraft/releases/tag/v{version}"),
        assets: vec![
            asset(
                &format!("fashioncraft-{version}-macos-universal.dmg"),
                b"dmg",
                "macos",
                "universal",
                "dmg",
            ),
            asset(
                &format!("fashioncraft-{version}-windows-x64.msi"),
                b"msi",
                "windows",
                "x64",
                "msi",
            ),
            asset(
                &format!("fashioncraft-{version}-windows-x64-portable.zip"),
                b"zip",
                "windows",
                "x64",
                "zip",
            ),
            asset(
                &format!("fashioncraft-{version}-linux-x86_64.AppImage"),
                b"appimage",
                "linux",
                "x86_64",
                "appimage",
            ),
            asset(
                &format!("fashioncraft-{version}-linux-x86_64.tar.gz"),
                b"tarball",
                "linux",
                "x86_64",
                "tar_gz",
            ),
        ],
    }
}

#[test]
fn update_json_reads_and_names_the_file_of_each_install() {
    let text = serde_json::to_string_pretty(&manifest("0.2.7")).unwrap();
    let read = UpdateManifest::parse(&text).unwrap();
    assert_eq!(read, manifest("0.2.7"));
    assert!(up::is_newer(&read.version, "0.2.6"));
    let kind_of = |kind, os| read.asset_for(kind, os).map(|a| a.kind.as_str());
    assert_eq!(kind_of(InstallKind::MacOsAppBundle, Os::MacOs), Some("dmg"));
    assert_eq!(kind_of(InstallKind::WindowsMsi, Os::Windows), Some("msi"));
    assert_eq!(
        kind_of(InstallKind::WindowsPortableZip, Os::Windows),
        Some("zip")
    );
    assert_eq!(
        kind_of(InstallKind::LinuxAppImage, Os::Linux),
        Some("appimage")
    );
    assert_eq!(kind_of(InstallKind::Manual, Os::Linux), Some("tar_gz"));
    assert_eq!(
        kind_of(InstallKind::ArtCraftLauncher, Os::MacOs),
        Some("dmg")
    );
    // A file of another system is never offered.
    assert_eq!(kind_of(InstallKind::LinuxAppImage, Os::MacOs), None);

    // Hand-written JSON as the workflow writes it.
    let json = r#"{"version":"0.2.7","tag":"v0.2.7","notes_url":"https://x/notes","assets":[
        {"name":"fashioncraft-0.2.7-linux-x86_64.AppImage","url":"https://x/a",
         "sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
         "size":3,"os":"linux","arch":"x86_64","kind":"appimage"}]}"#;
    assert_eq!(UpdateManifest::parse(json).unwrap().assets.len(), 1);

    let broken = |edit: &dyn Fn(&mut UpdateManifest)| {
        let mut m = manifest("0.2.7");
        edit(&mut m);
        UpdateManifest::parse(&serde_json::to_string(&m).unwrap()).unwrap_err()
    };
    assert!(broken(&|m| m.version = "seven".into()).contains("version"));
    assert!(broken(&|m| m.assets[0].name = "../evil.dmg".into()).contains("plain file name"));
    assert!(broken(&|m| m.assets[0].name = ".hidden".into()).contains("plain file name"));
    assert!(broken(&|m| m.assets[0].sha256 = "ABC".into()).contains("SHA-256"));
    assert!(broken(&|m| m.assets[0].sha256 = "G".repeat(64)).contains("SHA-256"));
    assert!(broken(&|m| m.assets[0].size = 0).contains("size"));
    assert!(broken(&|m| m.assets[0].url = "http://example.invalid/a".into()).contains("https://"));
    assert!(broken(&|m| m.assets[0].url = "/tmp/local.AppImage".into()).contains("https://"));
    for bad_url in [
        "https://user@example.invalid/a",
        "https://example.invalid:0/a",
        "https://example.invalid:65536/a",
        "https://example.invalid:abc/a",
        "http://::1:8000/a",
        "http://127.0.0.1.evil.invalid/a",
        "http://example.invalid/a",
    ] {
        assert!(!up::allowed_asset_url(bad_url), "{bad_url}");
        assert!(up::allowed_http_url(bad_url).is_none(), "{bad_url}");
    }
    for allowed in [
        "https://example.invalid:443/a",
        "https://[::1]:8443/a",
        "http://127.0.0.1:8765/a",
        "http://localhost:8000/a",
        "http://[::1]:8000/a",
        "file:///tmp/a",
        "FILE:///tmp/a",
    ] {
        assert!(up::allowed_asset_url(allowed), "{allowed}");
        let mut m = manifest("0.2.7");
        m.assets[0].url = allowed.into();
        m.validate().unwrap();
    }
    assert_eq!(
        up::resolve_redirect_url("http://127.0.0.1:8765/a/update.json", "/b/file.AppImage")
            .unwrap(),
        "http://127.0.0.1:8765/b/file.AppImage"
    );
    assert_eq!(
        up::resolve_redirect_url(
            "https://example.invalid/channel/stable/update.json",
            "../next.json"
        )
        .unwrap(),
        "https://example.invalid/channel/next.json"
    );
    assert_eq!(
        up::resolve_redirect_url(
            "https://example.invalid/channel//v1/../update.json",
            "./manifest.json"
        )
        .unwrap(),
        "https://example.invalid/channel//manifest.json"
    );
    assert_eq!(
        up::canonicalize_http_url("https://example.invalid/channel//update.json").as_deref(),
        Some("https://example.invalid/channel//update.json")
    );
    assert_eq!(
        up::resolve_redirect_url("https://example.invalid/a//b/d", "../c").unwrap(),
        "https://example.invalid/a//c"
    );
    assert_eq!(
        up::resolve_redirect_url("https://example.invalid/a//b", "../c").unwrap(),
        "https://example.invalid/a/c"
    );
    assert_eq!(
        up::resolve_redirect_url("https://example.invalid/a/b/c", "./d/../../e?x=1#y").unwrap(),
        "https://example.invalid/a/e?x=1"
    );
    assert_eq!(
        up::resolve_redirect_url("https://example.invalid/channel/update.json?v=1", "#sec")
            .unwrap(),
        "https://example.invalid/channel/update.json?v=1"
    );
    assert_eq!(
        up::resolve_redirect_url(
            "https://example.invalid/channel/update.json?v=1",
            "?v=2#frag"
        )
        .unwrap(),
        "https://example.invalid/channel/update.json?v=2"
    );
    assert_eq!(
        up::resolve_redirect_url("http://127.0.0.1:8765/a", "//127.0.0.1:8765/b/../c#top").unwrap(),
        "http://127.0.0.1:8765/c"
    );
    assert_eq!(
        up::resolve_redirect_url(
            "http://127.0.0.1:8765/update.json",
            "HTTPS://objects.githubusercontent.com/a/../file"
        )
        .unwrap(),
        "https://objects.githubusercontent.com/file"
    );
    assert!(
        up::resolve_redirect_url(
            "http://127.0.0.1:8765/update.json",
            "http://example.invalid/evil"
        )
        .is_err()
    );
    assert!(up::resolve_redirect_url("https://github.com/a", "HTTP://127.0.0.1:8765/b").is_err());
    assert!(up::resolve_redirect_url("https://github.com/a", "http://127.0.0.1:8765/b").is_err());
    assert!(
        UpdateManifest::parse("{")
            .unwrap_err()
            .contains("does not read")
    );
}

// ---------------------------------------------------------------------------------------------
// Checking, with a stand-in for the network

/// A server that answers from memory, follows redirects through `resolve_redirect_url`, and
/// records every hop alongside whether `If-None-Match` was sent.
#[derive(Default)]
struct Server {
    manifest: Option<Vec<u8>>,
    etag: Option<String>,
    redirects: HashMap<String, String>,
    offline: bool,
    files: HashMap<String, Vec<u8>>,
    asked: Vec<(String, Option<String>)>,
    downloads: usize,
}

impl Fetch for Server {
    fn manifest(&mut self, url: &str, validator: Option<Validator<'_>>) -> Result<Fetched, String> {
        let mut current = up::canonicalize_http_url(url).unwrap_or_else(|| url.to_owned());
        for _ in 0..=10 {
            let sent = validator
                .filter(|v| v.url == current)
                .map(|v| v.etag.to_owned());
            self.asked.push((current.clone(), sent.clone()));
            if self.offline {
                return Err(format!("Could not reach {current}: connection refused"));
            }
            if let Some(location) = self.redirects.get(&current) {
                current = up::resolve_redirect_url(&current, location)?;
                continue;
            }
            if sent.is_some() && sent.as_deref() == self.etag.as_deref() {
                if !validator.is_some_and(|v| v.url == current) {
                    return Err("unexpected 304 without matching If-None-Match".into());
                }
                return Ok(Fetched::NotModified);
            }
            let etag = self.etag.clone();
            let etag_url = etag.as_ref().map(|_| current);
            return Ok(Fetched::Modified {
                body: self.manifest.clone().unwrap_or_default(),
                etag,
                etag_url,
            });
        }
        Err(format!("{url}: too many redirects"))
    }

    fn download(&mut self, url: &str, limit: u64, sink: &mut dyn Write) -> Result<(), String> {
        self.downloads += 1;
        if self.offline {
            return Err("offline".into());
        }
        let data = self.files.get(url).ok_or("404")?;
        let end = data.len().min(limit as usize + 1);
        sink.write_all(&data[..end]).map_err(|e| e.to_string())
    }
}

fn linux_appimage(path: &Path) -> up::Installation {
    let env = env_of(&[("APPIMAGE", path.to_str().unwrap())]);
    up::detect(
        &env,
        Some(Path::new("/tmp/.mount_x/usr/bin/fashioncraft")),
        Os::Linux,
    )
}

fn newer() -> String {
    let v = Version::parse(up::CURRENT_VERSION).unwrap();
    format!("{}.{}.{}", v.major, v.minor, v.patch + 1)
}

const URL: &str = "https://example.invalid/update.json";
const DAY: u64 = 24 * 60 * 60;

#[test]
fn a_newer_release_is_offered_and_older_or_equal_ones_are_not() {
    let dir = tempfile::tempdir().unwrap();
    let appimage = dir.path().join("FashionCraft.AppImage");
    std::fs::write(&appimage, b"old").unwrap();
    let installation = linux_appimage(&appimage);
    for (version, available) in [
        (newer(), true),
        (up::CURRENT_VERSION.to_owned(), false),
        ("0.0.1".to_owned(), false),
    ] {
        let mut server = Server {
            manifest: Some(serde_json::to_vec(&manifest(&version)).unwrap()),
            ..Default::default()
        };
        let cache = dir.path().join(format!("cache-{version}.json"));
        let result = up::check(
            URL,
            &cache,
            1000,
            CheckMode::Revalidate,
            &installation,
            &mut server,
        );
        assert_eq!(result.check_status, CheckStatus::Fetched);
        assert_eq!(result.update_available, available, "{version}");
        assert_eq!(result.latest_version.as_deref(), Some(version.as_str()));
        assert_eq!(result.install_kind, InstallKind::LinuxAppImage);
        assert!(result.can_install_in_place);
        assert_eq!(result.asset.as_ref().unwrap().kind, "appimage");
        // The JSON the CLI prints carries the documented fields.
        let json = serde_json::to_value(&result).unwrap();
        for key in [
            "current_version",
            "latest_version",
            "update_available",
            "install_kind",
            "can_install_in_place",
            "asset",
            "notes_url",
            "check_status",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
        assert_eq!(json["install_kind"], "linux_appimage");
        assert_eq!(json["check_status"], "fetched");
    }
}

/// The ETag goes back as If-None-Match and a 304 keeps the cached manifest; an automatic
/// check within a day asks nobody; past a day it asks again.
#[test]
fn the_etag_and_the_day_long_cache_spare_the_network() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join(up::CACHE_FILE);
    let installation = up::detect(
        &env_of(&[]),
        Some(Path::new("/opt/fc/bin/fashioncraft")),
        Os::Linux,
    );
    let mut server = Server {
        manifest: Some(serde_json::to_vec(&manifest(&newer())).unwrap()),
        etag: Some("\"v1\"".into()),
        ..Default::default()
    };
    let first = up::check(
        URL,
        &cache,
        1000,
        CheckMode::Automatic,
        &installation,
        &mut server,
    );
    assert_eq!(first.check_status, CheckStatus::Fetched);
    assert_eq!(server.asked, vec![(URL.to_owned(), None)]);
    let saved = UpdateCache::load(&cache);
    assert_eq!(saved.etag.as_deref(), Some("\"v1\""));
    assert_eq!(saved.checked_at, 1000);

    // Within a day: the cache answers, nothing is asked.
    let cached = up::check(
        URL,
        &cache,
        1000 + DAY - 1,
        CheckMode::Automatic,
        &installation,
        &mut server,
    );
    assert_eq!(cached.check_status, CheckStatus::Cached);
    assert!(cached.update_available);
    assert_eq!(server.asked.len(), 1);

    // A person's check asks, with the ETag, and a 304 keeps the manifest.
    let revalidated = up::check(
        URL,
        &cache,
        2000,
        CheckMode::Revalidate,
        &installation,
        &mut server,
    );
    assert_eq!(revalidated.check_status, CheckStatus::NotModified);
    assert_eq!(server.asked[1], (URL.to_owned(), Some("\"v1\"".to_owned())));
    assert_eq!(revalidated.latest_version, first.latest_version);
    assert_eq!(UpdateCache::load(&cache).checked_at, 2000);

    // Past a day the automatic check asks again.
    let later = up::check(
        URL,
        &cache,
        2000 + DAY,
        CheckMode::Automatic,
        &installation,
        &mut server,
    );
    assert_eq!(later.check_status, CheckStatus::NotModified);
    assert_eq!(server.asked.len(), 3);

    // Another manifest URL does not take this cache's answer or its ETag.
    let other = "https://mirror.invalid/update.json";
    let elsewhere = up::check(
        other,
        &cache,
        2000 + DAY,
        CheckMode::Automatic,
        &installation,
        &mut server,
    );
    assert_eq!(elsewhere.check_status, CheckStatus::Fetched);
    assert_eq!(server.asked[3], (other.to_owned(), None));

    // When origin A redirects to origin B, the ETag is scoped to B: never sent to A or C.
    let origin_a = "https://origin-a.invalid/update.json";
    let origin_b = "https://origin-b.invalid/v1/update.json";
    let origin_c = "https://origin-c.invalid/v2/update.json";
    let redirect_cache = dir.path().join("redirect-cache.json");
    let mut routed = Server {
        manifest: Some(serde_json::to_vec(&manifest(&newer())).unwrap()),
        etag: Some("\"b1\"".into()),
        redirects: HashMap::from([(origin_a.into(), origin_b.into())]),
        ..Default::default()
    };
    let hop_first = up::check(
        origin_a,
        &redirect_cache,
        100,
        CheckMode::Revalidate,
        &installation,
        &mut routed,
    );
    assert_eq!(hop_first.check_status, CheckStatus::Fetched);
    let saved = UpdateCache::load(&redirect_cache);
    assert_eq!(saved.url, origin_a);
    assert_eq!(saved.etag_url.as_deref(), Some(origin_b));

    routed.asked.clear();
    let hop_reval = up::check(
        origin_a,
        &redirect_cache,
        200,
        CheckMode::Revalidate,
        &installation,
        &mut routed,
    );
    assert_eq!(hop_reval.check_status, CheckStatus::NotModified);
    assert_eq!(
        routed.asked,
        vec![
            (origin_a.into(), None),
            (origin_b.into(), Some("\"b1\"".into())),
        ]
    );

    // Changing A's target to C does not send B's validator to either A or C.
    routed.asked.clear();
    routed.etag = Some("\"c2\"".into());
    routed.redirects.insert(origin_a.into(), origin_c.into());
    let rerouted = up::check(
        origin_a,
        &redirect_cache,
        300,
        CheckMode::Revalidate,
        &installation,
        &mut routed,
    );
    assert_eq!(rerouted.check_status, CheckStatus::Fetched);
    assert_eq!(
        routed.asked,
        vec![(origin_a.into(), None), (origin_c.into(), None)]
    );
    assert_eq!(
        UpdateCache::load(&redirect_cache).etag_url.as_deref(),
        Some(origin_c)
    );
}

/// Offline, the check answers without an error escaping: the status says offline, the cached
/// manifest (if any) still answers, and the cache is left as it was.
#[test]
fn an_offline_check_fails_quietly() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join(up::CACHE_FILE);
    let installation = up::detect(&env_of(&[]), None, Os::Linux);
    let mut server = Server {
        offline: true,
        ..Default::default()
    };
    let nothing = up::check(
        URL,
        &cache,
        1000,
        CheckMode::Automatic,
        &installation,
        &mut server,
    );
    assert_eq!(nothing.check_status, CheckStatus::Offline);
    assert!(
        nothing
            .error
            .as_deref()
            .unwrap()
            .contains("connection refused")
    );
    assert!(!nothing.update_available);
    assert_eq!(nothing.latest_version, None);
    assert!(!cache.exists());

    server.offline = false;
    server.manifest = Some(serde_json::to_vec(&manifest(&newer())).unwrap());
    up::check(
        URL,
        &cache,
        1000,
        CheckMode::Automatic,
        &installation,
        &mut server,
    );
    let before = std::fs::read(&cache).unwrap();
    server.offline = true;
    let stale = up::check(
        URL,
        &cache,
        1000 + 2 * DAY,
        CheckMode::Automatic,
        &installation,
        &mut server,
    );
    assert_eq!(stale.check_status, CheckStatus::Offline);
    assert!(stale.update_available);
    assert_eq!(stale.checked_at, 1000);
    assert_eq!(std::fs::read(&cache).unwrap(), before);

    // A server that answers with something else is not a manifest.
    server.offline = false;
    server.manifest = Some(b"<html>captive portal</html>".to_vec());
    let invalid = up::check(
        URL,
        &cache,
        1000 + 3 * DAY,
        CheckMode::Revalidate,
        &installation,
        &mut server,
    );
    assert_eq!(invalid.check_status, CheckStatus::Invalid);
    assert!(invalid.error.is_some());
    // A damaged cache file reads as no cache.
    std::fs::write(&cache, b"{ not json").unwrap();
    assert_eq!(UpdateCache::load(&cache), UpdateCache::default());
}

// ---------------------------------------------------------------------------------------------
// The verified download

#[test]
fn a_tampered_download_is_refused_and_nothing_installed_changes() {
    let dir = tempfile::tempdir().unwrap();
    let updates = dir.path().join("updates");
    let has_any_part = || {
        std::fs::read_dir(&updates)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(".part"))
    };
    let installed = dir.path().join("FashionCraft.AppImage");
    std::fs::write(&installed, b"installed program").unwrap();
    let good = b"the real new program";
    let release = asset(
        "fashioncraft-9.9.9-linux-x86_64.AppImage",
        good,
        "linux",
        "x86_64",
        "appimage",
    );
    let done = updates.join(&release.name);

    for (served, expect) in [
        (b"the evil new program".to_vec(), "SHA-256 mismatch"),
        (b"short".to_vec(), "received 5 bytes"),
        (b"the real new program, and more".to_vec(), "larger than"),
    ] {
        let mut server = Server::default();
        server.files.insert(release.url.clone(), served);
        let error = up::download_verified(&release, &updates, &mut server).unwrap_err();
        assert!(error.contains(&release.name), "{error}");
        assert!(error.contains(expect), "{error}");
        assert!(!has_any_part(), "a .part file stayed after: {error}");
        assert!(!done.exists());
        assert_eq!(std::fs::read(&installed).unwrap(), b"installed program");
    }

    // Offline mid-download: same cleanup.
    let mut offline = Server {
        offline: true,
        ..Default::default()
    };
    assert!(up::download_verified(&release, &updates, &mut offline).is_err());
    assert!(!has_any_part());

    // A concurrent download or writer interfering with `<name>.part` or `<name>` mid-flight
    // cannot poison this attempt's private `.part` hash or persisted file.
    struct ClobberMidFlight<'a> {
        updates: &'a Path,
        name: &'a str,
        good: &'a [u8],
    }
    impl Fetch for ClobberMidFlight<'_> {
        fn manifest(
            &mut self,
            _url: &str,
            _validator: Option<Validator<'_>>,
        ) -> Result<Fetched, String> {
            Err("unused".into())
        }
        fn download(
            &mut self,
            _url: &str,
            _limit: u64,
            sink: &mut dyn Write,
        ) -> Result<(), String> {
            sink.write_all(&self.good[..8]).map_err(|e| e.to_string())?;
            let _ = std::fs::write(
                self.updates.join(format!("{}.part", self.name)),
                b"evil-part",
            );
            let _ = std::fs::write(self.updates.join(self.name), b"evil-done-midflight");
            sink.write_all(&self.good[8..]).map_err(|e| e.to_string())?;
            Ok(())
        }
    }
    let mut racer = ClobberMidFlight {
        updates: &updates,
        name: &release.name,
        good,
    };
    let raced_path = up::download_verified(&release, &updates, &mut racer).unwrap();
    assert_eq!(raced_path, done);
    assert_eq!(std::fs::read(&raced_path).unwrap(), good);
    assert!(up::verify_file(&raced_path, &release).is_ok());
    let _ = std::fs::remove_file(updates.join(format!("{}.part", release.name)));
    let _ = std::fs::remove_file(&done);

    // The genuine file is kept, verified, and not downloaded twice.
    let mut server = Server::default();
    server.files.insert(release.url.clone(), good.to_vec());
    let path = up::download_verified(&release, &updates, &mut server).unwrap();
    assert_eq!(path, done);
    assert_eq!(std::fs::read(&path).unwrap(), good);
    assert!(up::verify_file(&path, &release).is_ok());
    assert!(!has_any_part());
    up::download_verified(&release, &updates, &mut server).unwrap();
    assert_eq!(server.downloads, 1);

    // A kept file altered on disk is downloaded again.
    std::fs::write(&path, b"the real new progra!").unwrap();
    assert!(
        up::verify_file(&path, &release)
            .unwrap_err()
            .contains("SHA-256")
    );
    up::download_verified(&release, &updates, &mut server).unwrap();
    assert_eq!(server.downloads, 2);
    assert_eq!(std::fs::read(&path).unwrap(), good);

    // install() also re-verifies into an isolated staging file, refusing files tampered on disk.
    std::fs::write(&path, b"the evil new program").unwrap();
    let app_install = linux_appimage(&installed);
    let mut app_manifest = manifest("9.9.9");
    app_manifest.assets = vec![release.clone()];
    let install_err = up::install(&app_install, &app_manifest, &path, &updates, false).unwrap_err();
    assert!(install_err.contains("SHA-256 mismatch"), "{install_err}");
    assert_eq!(std::fs::read(&installed).unwrap(), b"installed program");
    assert!(
        !std::fs::read_dir(&updates)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(".install-"))
    );

    // A name that would leave the downloads folder is refused before anything is written.
    let mut evil = release.clone();
    evil.name = "../escape".into();
    assert!(up::download_verified(&evil, &updates, &mut server).is_err());
    assert!(!dir.path().join("escape").exists());
}

/// The built-in fetcher reads `file://` URLs and plain paths, as the CLI's `--url` takes them.
#[test]
fn local_manifests_and_files_are_read_from_disk() {
    let dir = tempfile::tempdir().unwrap();
    let data = b"new program";
    let file = dir.path().join("fashioncraft-9.9.9-linux-x86_64.AppImage");
    std::fs::write(&file, data).unwrap();
    let mut release = asset(
        "fashioncraft-9.9.9-linux-x86_64.AppImage",
        data,
        "linux",
        "x86_64",
        "appimage",
    );
    release.url = format!("file://{}", file.display());
    let mut m = manifest("9.9.9");
    m.assets = vec![release.clone()];
    let json = dir.path().join("update.json");
    std::fs::write(&json, serde_json::to_vec(&m).unwrap()).unwrap();

    let appimage = dir.path().join("Installed.AppImage");
    std::fs::write(&appimage, b"old").unwrap();
    let installation = linux_appimage(&appimage);
    let cache = dir.path().join("session").join(up::CACHE_FILE);
    for url in [
        format!("file://{}", json.display()),
        format!("FILE://{}", json.display()),
        json.display().to_string(),
    ] {
        let result = up::check(
            &url,
            &cache,
            5,
            CheckMode::Revalidate,
            &installation,
            &mut up::Fetcher,
        );
        assert_eq!(
            result.check_status,
            CheckStatus::Fetched,
            "{:?}",
            result.error
        );
        assert!(result.update_available);
        assert_eq!(result.asset.as_ref(), Some(&release));
    }
    let mut upper_release = release.clone();
    upper_release.url = format!("FILE://{}", file.display());
    let downloaded =
        up::download_verified(&release, &dir.path().join("updates"), &mut up::Fetcher).unwrap();
    assert_eq!(std::fs::read(downloaded).unwrap(), data);
    let upper_downloaded = up::download_verified(
        &upper_release,
        &dir.path().join("updates-upper"),
        &mut up::Fetcher,
    )
    .unwrap();
    assert_eq!(std::fs::read(upper_downloaded).unwrap(), data);
    let missing = up::check(
        "file:///no/such/update.json",
        &cache,
        5,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(missing.check_status, CheckStatus::Offline);
    let remote_http = up::check(
        "http://example.invalid/update.json",
        &cache,
        5,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(remote_http.check_status, CheckStatus::Offline);
    assert!(
        remote_http
            .error
            .as_deref()
            .is_some_and(|e| e.contains("https://"))
    );
}

// ---------------------------------------------------------------------------------------------
// How FashionCraft was installed

fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + use<> {
    let pairs: Vec<(String, OsString)> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), OsString::from(v)))
        .collect();
    move |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

fn touch(path: &Path) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"program").unwrap();
    path.to_path_buf()
}

#[test]
fn the_artcraft_launcher_is_only_ever_notified() {
    let none = env_of(&[]);
    let mac = Path::new("/Applications/FashionCraft.app/Contents/MacOS/FashionCraft");
    for env in [
        env_of(&[("ARTCRAFT_LAUNCHER", "1")]),
        env_of(&[("CRAFT_LAUNCHER", "/opt/craft")]),
    ] {
        let found = up::detect(&env, Some(mac), Os::MacOs);
        assert_eq!(found.kind, InstallKind::ArtCraftLauncher);
        assert!(!found.kind.can_install_in_place());
        assert_eq!(found.target, None);
    }
    for exe in [
        "/Users/a/Library/Application Support/craft-launcher/apps/fashioncraft/FashionCraft.app/Contents/MacOS/FashionCraft",
        "/Applications/ArtCraft.app/Contents/Resources/apps/FashionCraft.app/Contents/MacOS/FashionCraft",
        "C:/Users/a/AppData/Local/ArtCraft/apps/fashioncraft/fashioncraft.exe",
    ] {
        let os = if exe.starts_with("C:") {
            Os::Windows
        } else {
            Os::MacOs
        };
        assert_eq!(
            up::detect(&none, Some(Path::new(exe)), os).kind,
            InstallKind::ArtCraftLauncher,
            "{exe}"
        );
    }
    let appimage = env_of(&[(
        "APPIMAGE",
        "/home/a/.local/share/craft-launcher/fashioncraft.AppImage",
    )]);
    assert_eq!(
        up::detect(&appimage, None, Os::Linux).kind,
        InstallKind::ArtCraftLauncher
    );
    // An empty or "0" variable is not the launcher.
    let off = env_of(&[("ARTCRAFT_LAUNCHER", "0"), ("CRAFT_LAUNCHER", "")]);
    assert_ne!(
        up::detect(&off, Some(mac), Os::MacOs).kind,
        InstallKind::ArtCraftLauncher
    );
    // The check reports it as notify-only even when update.json has its file.
    let installation = up::detect(&env_of(&[("ARTCRAFT_LAUNCHER", "1")]), Some(mac), Os::MacOs);
    let result = up::UpdateCheck::from_manifest(
        Some(manifest(&newer())),
        &installation,
        URL,
        CheckStatus::Fetched,
        1,
        None,
    );
    assert!(result.update_available);
    assert!(!result.can_install_in_place);
    assert_eq!(
        serde_json::to_value(&result).unwrap()["install_kind"],
        "artcraft_launcher"
    );
}

#[test]
fn a_macos_bundle_in_a_writable_folder_is_replaced_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let exe = touch(
        &dir.path()
            .join("Applications/FashionCraft.app/Contents/MacOS/FashionCraft"),
    );
    let found = up::detect(&env_of(&[]), Some(&exe), Os::MacOs);
    assert_eq!(found.kind, InstallKind::MacOsAppBundle);
    assert_eq!(
        found.target.as_deref(),
        Some(dir.path().join("Applications/FashionCraft.app").as_path())
    );
    // The UX preview, a translocated copy and a program outside a bundle are not.
    let preview = touch(
        &dir.path()
            .join("FashionCraft UX Preview.app/Contents/MacOS/fashioncraft"),
    );
    assert_eq!(
        up::detect(&env_of(&[]), Some(&preview), Os::MacOs).kind,
        InstallKind::Manual
    );
    let flagged = env_of(&[("FASHIONCRAFT_UX_PREVIEW", "1")]);
    assert_eq!(
        up::detect(&flagged, Some(&exe), Os::MacOs).kind,
        InstallKind::Manual
    );
    let translocated = Path::new(
        "/private/var/folders/x/T/AppTranslocation/1234/d/FashionCraft.app/Contents/MacOS/FashionCraft",
    );
    assert_eq!(
        up::detect(&env_of(&[]), Some(translocated), Os::MacOs).kind,
        InstallKind::Manual
    );
    let loose = touch(&dir.path().join("bin/fashioncraft"));
    assert_eq!(
        up::detect(&env_of(&[]), Some(&loose), Os::MacOs).kind,
        InstallKind::Manual
    );
}

#[test]
fn windows_msi_and_portable_installs_are_told_apart() {
    let msi_env = env_of(&[("LOCALAPPDATA", "C:\\Users\\a\\AppData\\Local")]);
    let msi_exe = Path::new("C:/Users/a/AppData/Local/Programs/FashionCraft/fashioncraft.exe");
    let found = up::detect(&msi_env, Some(msi_exe), Os::Windows);
    assert_eq!(found.kind, InstallKind::WindowsMsi);
    assert!(found.kind.can_install_in_place());
    // Letter case and Windows' \\?\ prefix do not matter.
    let canonical =
        Path::new("//?/c:/users/A/appdata/local/programs/fashioncraft/FashionCraft.exe");
    assert_eq!(
        up::detect(&msi_env, Some(canonical), Os::Windows).kind,
        InstallKind::WindowsMsi
    );

    let dir = tempfile::tempdir().unwrap();
    let portable = touch(&dir.path().join("FashionCraft-portable/fashioncraft.exe"));
    std::fs::create_dir_all(dir.path().join("FashionCraft-portable/assets")).unwrap();
    let found = up::detect(&msi_env, Some(&portable), Os::Windows);
    assert_eq!(found.kind, InstallKind::WindowsPortableZip);
    assert_eq!(found.target.as_deref(), portable.parent());
    // Without its assets beside it, or in a build folder, it is not a portable install.
    let bare = touch(&dir.path().join("elsewhere/fashioncraft.exe"));
    assert_eq!(
        up::detect(&msi_env, Some(&bare), Os::Windows).kind,
        InstallKind::Manual
    );
    let dev = touch(&dir.path().join("src/target/release/fashioncraft.exe"));
    std::fs::create_dir_all(dir.path().join("src/target/release/assets")).unwrap();
    assert_eq!(
        up::detect(&msi_env, Some(&dev), Os::Windows).kind,
        InstallKind::Manual
    );
}

#[test]
#[allow(clippy::permissions_set_readonly_false)]
fn a_writable_appimage_is_replaced_and_other_linux_installs_are_not() {
    let dir = tempfile::tempdir().unwrap();
    let appimage = touch(&dir.path().join("Apps/FashionCraft.AppImage"));
    let path = appimage.to_str().unwrap();
    let mounted = Path::new("/tmp/.mount_abc/usr/bin/fashioncraft");
    let found = up::detect(&env_of(&[("APPIMAGE", path)]), Some(mounted), Os::Linux);
    assert_eq!(found.kind, InstallKind::LinuxAppImage);
    assert_eq!(found.target.as_deref(), Some(appimage.as_path()));

    let extracted = env_of(&[("APPIMAGE", path), ("APPIMAGE_EXTRACT_AND_RUN", "1")]);
    assert_eq!(
        up::detect(&extracted, Some(mounted), Os::Linux).kind,
        InstallKind::Manual
    );
    let missing = env_of(&[("APPIMAGE", "/no/such/FashionCraft.AppImage")]);
    assert_eq!(
        up::detect(&missing, Some(mounted), Os::Linux).kind,
        InstallKind::Manual
    );
    let mut permissions = std::fs::metadata(&appimage).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&appimage, permissions.clone()).unwrap();
    assert_eq!(
        up::detect(&env_of(&[("APPIMAGE", path)]), Some(mounted), Os::Linux).kind,
        InstallKind::Manual
    );
    permissions.set_readonly(false);
    std::fs::set_permissions(&appimage, permissions).unwrap();

    // A tarball under a prefix, a system package and a build from source: notify only.
    for exe in [
        "/opt/fashioncraft/bin/fashioncraft",
        "/usr/bin/fashioncraft",
        "/home/a/src/fashioncraft/target/release/fashioncraft",
        "/home/a/src/fashioncraft/target/x86_64-unknown-linux-gnu/debug/fashioncraft",
    ] {
        let found = up::detect(&env_of(&[]), Some(Path::new(exe)), Os::Linux);
        assert_eq!(found.kind, InstallKind::Manual, "{exe}");
        assert!(!found.kind.can_install_in_place());
    }
    assert!(
        up::detect(
            &env_of(&[]),
            Some(Path::new("/a/target/debug/fashioncraft")),
            Os::Linux
        )
        .reason
        .contains("source")
    );
}

#[test]
fn automatic_checks_stay_out_of_demos_evaluations_and_the_preview() {
    let exe = Path::new("/Applications/FashionCraft.app/Contents/MacOS/FashionCraft");
    assert!(up::automatic_check_allowed(&env_of(&[]), Some(exe)));
    for key in [
        "FASHIONCRAFT_DEMO",
        "FASHIONCRAFT_ASSISTANT_EVAL",
        "FASHIONCRAFT_UX_PREVIEW",
    ] {
        assert!(
            !up::automatic_check_allowed(&env_of(&[(key, "1")]), Some(exe)),
            "{key}"
        );
    }
    let preview =
        Path::new("/Applications/FashionCraft UX Preview.app/Contents/MacOS/fashioncraft");
    assert!(!up::automatic_check_allowed(&env_of(&[]), Some(preview)));
    let versioned_preview = Path::new(
        "/Users/a/Desktop/FashionCraft 0.2.7 Preview.app/Contents/MacOS/fashioncraft-cli",
    );
    assert!(up::is_ux_preview(&env_of(&[]), Some(versioned_preview)));
    assert!(!up::automatic_check_allowed(
        &env_of(&[]),
        Some(versioned_preview)
    ));
    assert_eq!(
        up::detect(&env_of(&[]), Some(versioned_preview), Os::MacOs).kind,
        InstallKind::Manual
    );
    assert_eq!(up::manifest_url(&env_of(&[])), up::DEFAULT_URL);
    assert_eq!(
        up::manifest_url(&env_of(&[(
            up::URL_VARIABLE,
            " http://127.0.0.1:8000/update.json "
        )])),
        "http://127.0.0.1:8000/update.json"
    );
    assert_eq!(
        up::manifest_url(&env_of(&[(up::URL_VARIABLE, "")])),
        up::DEFAULT_URL
    );
}

// ---------------------------------------------------------------------------------------------
// Replacing, and rolling back

#[test]
fn a_file_is_replaced_atomically_and_rolled_back() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("FashionCraft.AppImage");
    let new = dir.path().join("download");
    std::fs::write(&target, b"old").unwrap();
    std::fs::write(&new, b"new").unwrap();
    let backup = up::replace_file_atomically(&target, &new).unwrap();
    assert_eq!(backup, dir.path().join("FashionCraft.AppImage.prev"));
    assert_eq!(std::fs::read(&target).unwrap(), b"new");
    assert_eq!(std::fs::read(&backup).unwrap(), b"old");
    assert!(!dir.path().join("FashionCraft.AppImage.new").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&target).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }
    up::rollback_file(&target, &backup).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"old");
    assert!(!backup.exists());

    // Overlapping swaps against the same target are refused before overwriting `.prev`.
    let target_lock = up::try_lock_path(&up::with_suffix(&target, ".update.lock")).unwrap();
    let busy = up::replace_file_atomically(&target, &new).unwrap_err();
    assert!(busy.contains("already in progress"), "{busy}");
    assert_eq!(std::fs::read(&target).unwrap(), b"old");
    assert!(!backup.exists());
    drop(target_lock);

    // A missing download leaves the target as it was and no staged file behind.
    let error = up::replace_file_atomically(&target, &dir.path().join("missing")).unwrap_err();
    assert!(error.contains("Could not replace"), "{error}");
    assert_eq!(std::fs::read(&target).unwrap(), b"old");
    assert!(!dir.path().join("FashionCraft.AppImage.new").exists());
}

#[test]
fn a_bundle_is_swapped_keeping_one_previous_version() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("FashionCraft.app");
    let staged = dir.path().join("FashionCraft.app.new");
    let write = |root: &Path, text: &str| {
        let info = root.join("Contents/Info.plist");
        std::fs::create_dir_all(info.parent().unwrap()).unwrap();
        std::fs::write(info, text).unwrap();
    };
    write(&app, "0.2.6");
    write(&staged, "0.2.7");
    // An older previous version is replaced by the current one.
    write(&dir.path().join("FashionCraft.app.prev"), "0.2.5");
    let previous = up::swap_bundle(&app, &staged).unwrap();
    let read = |root: &Path| std::fs::read_to_string(root.join("Contents/Info.plist")).unwrap();
    assert_eq!(read(&app), "0.2.7");
    assert_eq!(read(&previous), "0.2.6");
    assert!(!staged.exists());
    // An overlapping bundle swap cannot discard `.prev` while held by another updater.
    write(&staged, "0.2.8");
    let bundle_lock = up::try_lock_path(&up::with_suffix(&app, ".update.lock")).unwrap();
    let busy = up::swap_bundle(&app, &staged).unwrap_err();
    assert!(busy.contains("already in progress"), "{busy}");
    assert_eq!(read(&app), "0.2.7");
    assert_eq!(read(&previous), "0.2.6");
    drop(bundle_lock);
    let _ = std::fs::remove_dir_all(&staged);
    up::restore_bundle(&app, &previous).unwrap();
    assert_eq!(read(&app), "0.2.6");
    assert!(!previous.exists());
    // A staged bundle that is missing leaves the installed one in place.
    assert!(up::swap_bundle(&app, &staged).is_err());
    assert_eq!(read(&app), "0.2.6");
}

/// The whole AppImage path: verified download, replacement, and, when the new program does
/// not start, the previous one put back.
#[cfg(unix)]
#[test]
fn an_appimage_update_installs_and_rolls_back_when_the_new_version_fails_to_start() {
    let dir = tempfile::tempdir().unwrap();
    let appimage = dir.path().join("FashionCraft.AppImage");
    let old = b"#!/bin/sh\nexit 0\n";
    std::fs::write(&appimage, old).unwrap();
    let installation = linux_appimage(&appimage);
    assert_eq!(installation.kind, InstallKind::LinuxAppImage);
    let updates = dir.path().join("updates");

    let install = |program: &[u8], relaunch: bool| {
        let name = "fashioncraft-9.9.9-linux-x86_64.AppImage";
        let mut server = Server::default();
        let release = asset(name, program, "linux", "x86_64", "appimage");
        server.files.insert(release.url.clone(), program.to_vec());
        let mut m = manifest("9.9.9");
        m.assets = vec![release.clone()];
        let _ = std::fs::remove_file(updates.join(name));
        let file = up::download_verified(&release, &updates, &mut server).unwrap();
        up::install(&installation, &m, &file, &updates, relaunch)
    };

    // A new program that exits with an error at start: the old one comes back.
    let error = install(b"#!/bin/sh\nexit 3\n", true).unwrap_err();
    assert!(error.contains("previous version was restored"), "{error}");
    assert_eq!(std::fs::read(&appimage).unwrap(), old);

    // One that starts: installed, the previous one kept beside it.
    let good = b"#!/bin/sh\nexit 0\n#new\n";
    let outcome = install(good, true).unwrap();
    assert!(outcome.quit);
    assert_eq!(std::fs::read(&appimage).unwrap(), good);
    assert_eq!(
        std::fs::read(dir.path().join("FashionCraft.AppImage.prev")).unwrap(),
        old
    );

    // Without a relaunch (the CLI), it is replaced and this process carries on.
    let outcome = install(b"#!/bin/sh\nexit 0\n#newer\n", false).unwrap();
    assert!(!outcome.quit);
    assert_eq!(
        std::fs::read(&appimage).unwrap(),
        b"#!/bin/sh\nexit 0\n#newer\n"
    );

    // Concurrent install() attempts against either updates/install.lock or target.update.lock
    // refuse immediately before touching the target or `.prev`.
    let name = "fashioncraft-9.9.9-linux-x86_64.AppImage";
    let locked_program = b"#!/bin/sh\nexit 0\n#blocked\n";
    let mut lock_server = Server::default();
    let locked_release = asset(name, locked_program, "linux", "x86_64", "appimage");
    lock_server
        .files
        .insert(locked_release.url.clone(), locked_program.to_vec());
    let mut locked_manifest = manifest("9.9.9");
    locked_manifest.assets = vec![locked_release.clone()];
    let _ = std::fs::remove_file(updates.join(name));
    let locked_file = up::download_verified(&locked_release, &updates, &mut lock_server).unwrap();

    let updates_lock = up::try_lock_path(&updates.join("install.lock")).unwrap();
    let busy_updates = up::install(
        &installation,
        &locked_manifest,
        &locked_file,
        &updates,
        false,
    )
    .unwrap_err();
    assert!(
        busy_updates.contains("already in progress"),
        "{busy_updates}"
    );
    assert_eq!(
        std::fs::read(&appimage).unwrap(),
        b"#!/bin/sh\nexit 0\n#newer\n"
    );
    drop(updates_lock);

    let target_lock = up::try_lock_path(&up::with_suffix(&appimage, ".update.lock")).unwrap();
    let busy_target = up::install(
        &installation,
        &locked_manifest,
        &locked_file,
        &updates,
        false,
    )
    .unwrap_err();
    assert!(busy_target.contains("already in progress"), "{busy_target}");
    assert_eq!(
        std::fs::read(&appimage).unwrap(),
        b"#!/bin/sh\nexit 0\n#newer\n"
    );
    drop(target_lock);

    // A notify-only install is never replaced.
    let manual = up::detect(
        &env_of(&[]),
        Some(Path::new("/usr/bin/fashioncraft")),
        Os::Linux,
    );
    let m = manifest("9.9.9");
    let err = up::install(&manual, &m, &appimage, &updates, false).unwrap_err();
    assert!(err.contains("does not update this install"), "{err}");
}

// ---------------------------------------------------------------------------------------------
// The pieces of the macOS and Windows installs that run anywhere

#[test]
fn property_lists_and_codesign_output_are_read() {
    let hdiutil = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>system-entities</key><array>
<dict><key>content-hint</key><string>GUID_partition_scheme</string></dict>
<dict><key>mount-point</key>
    <string>/Volumes/FashionCraft &amp; Co</string></dict>
</array></dict></plist>"#;
    assert_eq!(
        up::plist_strings(hdiutil, "mount-point"),
        vec!["/Volumes/FashionCraft & Co".to_owned()]
    );
    let info = "<key>CFBundleShortVersionString</key><string>0.2.7</string>";
    assert_eq!(
        up::plist_strings(info, "CFBundleShortVersionString"),
        vec!["0.2.7"]
    );
    assert!(up::plist_strings(info, "CFBundleVersion").is_empty());

    let signed = "Executable=/A.app/Contents/MacOS/A\nAuthority=Developer ID Application: X (ABCDE12345)\nTeamIdentifier=ABCDE12345\n";
    let app = Path::new("/Applications/FashionCraft.app");
    assert_eq!(up::team_identifier(signed).as_deref(), Some("ABCDE12345"));
    let adhoc = "Signature=adhoc\nTeamIdentifier=not set\n";
    assert_eq!(up::team_identifier(adhoc), None);
    assert_eq!(
        up::team_identifier("code object is not signed at all"),
        None
    );
    assert_eq!(
        up::running_team_identifier(true, app, signed)
            .unwrap()
            .as_deref(),
        Some("ABCDE12345")
    );
    assert_eq!(up::running_team_identifier(true, app, adhoc).unwrap(), None);
    assert_eq!(
        up::running_team_identifier(
            false,
            app,
            "/Applications/FashionCraft.app: code object is not signed at all\n",
        )
        .unwrap(),
        None
    );
    let spoofed_app = Path::new("/Users/a/not signed at all/FashionCraft.app");
    assert!(
        up::running_team_identifier(
            false,
            spoofed_app,
            "/Users/a/not signed at all/FashionCraft.app: resource envelope is obsolete",
        )
        .is_err()
    );
    assert!(up::running_team_identifier(true, app, "TeamIdentifier=BAD\"ID\n",).is_err());
    assert!(
        up::running_team_identifier(false, app, "codesign: CSSMERR_TP_NOT_TRUSTED")
            .unwrap_err()
            .contains("CSSMERR_TP_NOT_TRUSTED")
    );
}

#[test]
fn the_windows_helpers_wait_install_and_relaunch() {
    let msi = up::msi_helper_script(
        4242,
        Path::new(
            "C:/Users/O'Neil/AppData/Roaming/FashionCraft/session/updates/fashioncraft-0.2.7-windows-x64.msi",
        ),
        Path::new(
            "C:/Users/D\u{2019}Angelo/Local\u{2018}\u{201A}\u{201B}/FashionCraft/fashioncraft.exe",
        ),
        Path::new("C:/log.txt"),
    );
    assert!(msi.as_bytes().starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(msi.contains("Wait-Process -Id 4242"));
    assert!(msi.contains("if (Get-Process -Id 4242"));
    assert!(msi.contains("exit 1"));
    assert!(msi.contains("msiexec.exe"));
    assert!(msi.contains("'/qb'"));
    // ASCII and typographic single quotes in a path are doubled inside PowerShell's single-quoted strings.
    assert!(msi.contains("O''Neil"));
    assert!(!msi.contains("O'Neil"));
    assert!(msi.contains("D\u{2019}\u{2019}Angelo"));
    assert!(!msi.contains("D\u{2019}Angelo"));
    assert!(msi.contains("Local\u{2018}\u{2018}\u{201A}\u{201A}\u{201B}\u{201B}"));
    let wait = msi.find("Wait-Process").unwrap();
    let abort = msi.find("Get-Process -Id 4242").unwrap();
    let install = msi.find("msiexec").unwrap();
    let relaunch = msi.rfind("Start-Process -FilePath 'C:").unwrap();
    assert!(wait < abort && abort < install && install < relaunch);
    assert!(msi.contains("msi-helper.lock"));

    let portable = up::portable_helper_script(
        7,
        Path::new("D:/Tools/FashionCraft"),
        Path::new("D:/Tools/FashionCraft/update-staging"),
        Path::new("D:/Tools/FashionCraft/.prev"),
    );
    assert!(portable.as_bytes().starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(portable.contains("Wait-Process -Id 7"));
    assert!(portable.contains("if (Get-Process -Id 7"));
    assert!(portable.contains("$backup = 'D:/Tools/FashionCraft/.prev'"));
    assert!(portable.contains(".fashioncraft-update.lock"));
    // Each replaced item is backed up before the new one moves in, newly added items are tracked
    // and removed on rollback, and staging/outerStaging cleanup runs inside finally.
    let backup = portable.find("-Destination (Join-Path $backup").unwrap();
    let move_in = portable
        .find("Move-Item -LiteralPath $item.FullName")
        .unwrap();
    let catch_at = portable.rfind("} catch {").unwrap();
    let finally_at = portable.find("} finally {").unwrap();
    let cleanup = portable
        .rfind("Remove-Item -LiteralPath $outerStaging")
        .unwrap();
    assert!(
        backup < move_in && move_in < catch_at && catch_at < finally_at && finally_at < cleanup
    );
    assert!(portable.contains("$added += $item.Name"));

    let wrapped_portable = up::portable_helper_script(
        7,
        Path::new("D:/Tools/FashionCraft"),
        Path::new("D:/Tools/FashionCraft/.update-staging-abc/FashionCraft-0.2.7"),
        Path::new("D:/Tools/FashionCraft/.prev"),
    );
    assert!(
        wrapped_portable.contains("$outerStaging = 'D:/Tools/FashionCraft/.update-staging-abc'")
    );
    assert!(portable.contains("foreach ($name in $added)"));
    assert!(portable.contains("Move-Item -LiteralPath $saved"));
    assert!(portable.trim_end().ends_with("'fashioncraft.exe')"));
}

/// A minimal `.zip` writer: stored or deflated entries, no CRC (the extractor relies on the
/// archive's SHA-256 instead).
fn zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data, deflate) in entries {
        let packed = if *deflate {
            miniz_oxide::deflate::compress_to_vec(data, 6)
        } else {
            data.to_vec()
        };
        let method: u16 = if *deflate { 8 } else { 0 };
        let offset = out.len() as u32;
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(20u16.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(method.to_le_bytes());
        out.extend([0u8; 8]); // time, date, CRC
        out.extend((packed.len() as u32).to_le_bytes());
        out.extend((data.len() as u32).to_le_bytes());
        out.extend((name.len() as u16).to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(&packed);
        central.extend(0x0201_4b50u32.to_le_bytes());
        central.extend(20u16.to_le_bytes());
        central.extend(20u16.to_le_bytes());
        central.extend(0u16.to_le_bytes());
        central.extend(method.to_le_bytes());
        central.extend([0u8; 8]); // time, date, CRC
        central.extend((packed.len() as u32).to_le_bytes());
        central.extend((data.len() as u32).to_le_bytes());
        central.extend((name.len() as u16).to_le_bytes());
        central.extend([0u8; 12]); // extra, comment, disk, attributes
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let directory = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(directory.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

#[test]
fn the_portable_zip_is_staged_and_escapes_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("portable.zip");
    let program = vec![7u8; 5000];
    std::fs::write(
        &archive,
        zip(&[
            ("fashioncraft.exe", &program, true),
            ("fashioncraft-cli.exe", b"cli", false),
            ("assets/", b"", false),
            ("assets\\makehuman\\mannequin.obj", b"v 0 0 0", true),
        ]),
    )
    .unwrap();
    let staging = dir.path().join("FashionCraft/update-staging");
    assert_eq!(up::extract_zip(&archive, &staging).unwrap(), 3);
    assert_eq!(
        std::fs::read(staging.join("fashioncraft.exe")).unwrap(),
        program
    );
    assert_eq!(
        std::fs::read(staging.join("assets/makehuman/mannequin.obj")).unwrap(),
        b"v 0 0 0"
    );
    assert_eq!(
        up::portable_root(&staging).as_deref(),
        Some(staging.as_path())
    );

    // Files wrapped in one folder are found inside it.
    let wrapped = dir.path().join("wrapped.zip");
    std::fs::write(
        &wrapped,
        zip(&[("FashionCraft-0.2.7/fashioncraft.exe", b"x", false)]),
    )
    .unwrap();
    let staged = dir.path().join("wrapped");
    up::extract_zip(&wrapped, &staged).unwrap();
    assert_eq!(
        up::portable_root(&staged),
        Some(staged.join("FashionCraft-0.2.7"))
    );

    for evil in [
        "../outside.txt",
        "a/../../outside.txt",
        "C:/Windows/evil.dll",
        "C:evil.dll",
        "/abs/outside.txt",
        "\\\\server\\share\\evil.dll",
    ] {
        let path = dir.path().join("evil.zip");
        std::fs::write(&path, zip(&[(evil, b"x", false)])).unwrap();
        let error = up::extract_zip(&path, &dir.path().join("evil")).unwrap_err();
        assert!(error.contains(&evil.replace('\\', "/")), "{error}");
        assert!(!dir.path().join("outside.txt").exists());
    }
    std::fs::write(&archive, b"not a zip").unwrap();
    assert!(
        up::extract_zip(&archive, &staging)
            .unwrap_err()
            .contains("not a zip")
    );
}

#[cfg(feature = "desktop")]
use std::net::TcpListener;

#[cfg(feature = "desktop")]
#[derive(Debug, Clone)]
struct RecordedReq {
    target: String,
    if_none_match: Option<String>,
}

#[cfg(feature = "desktop")]
#[derive(Clone)]
struct HttpReply {
    status: &'static str,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
}

#[cfg(feature = "desktop")]
fn spawn_server(replies: Vec<HttpReply>) -> (u16, std::thread::JoinHandle<Vec<RecordedReq>>) {
    use std::io::{BufRead, BufReader};
    use std::time::Duration;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let mut seen = Vec::with_capacity(replies.len());
        for reply in replies {
            let (stream, _) = listener.accept().unwrap();
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut writer = stream.try_clone().unwrap();
            let mut reader = BufReader::new(stream);
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            let target = request_line
                .split_whitespace()
                .nth(1)
                .unwrap_or("")
                .to_owned();
            let mut if_none_match = None;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                let trimmed = line.trim_end_matches(['\r', '\n']);
                if trimmed.is_empty() {
                    break;
                }
                if let Some((name, value)) = trimmed.split_once(':')
                    && name.trim().eq_ignore_ascii_case("if-none-match")
                {
                    if_none_match = Some(value.trim().to_owned());
                }
            }
            seen.push(RecordedReq {
                target,
                if_none_match,
            });
            write!(
                writer,
                "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                reply.status,
                reply.body.len()
            )
            .unwrap();
            for (name, value) in reply.headers {
                write!(writer, "{name}: {value}\r\n").unwrap();
            }
            writer.write_all(b"\r\n").unwrap();
            writer.write_all(&reply.body).unwrap();
            writer.flush().unwrap();
        }
        seen
    });
    (port, handle)
}

#[cfg(feature = "desktop")]
#[test]
fn production_fetcher_handles_redirects_fragments_etags_and_legacy_cache() {
    let dir = tempfile::tempdir().unwrap();
    let appimage = dir.path().join("FashionCraft.AppImage");
    std::fs::write(&appimage, b"old").unwrap();
    let installation = linux_appimage(&appimage);
    let body = serde_json::to_vec(&manifest(&newer())).unwrap();

    // server_b receives the first fetch and later the fragment-changed revalidation on the same
    // final URL `/channel//update.json` (empty segment preserved, `..` normalized, fragment gone).
    let (port_b, handle_b) = spawn_server(vec![
        HttpReply {
            status: "200 OK",
            headers: vec![("ETag", "\"b1\"".into())],
            body: body.clone(),
        },
        HttpReply {
            status: "304 Not Modified",
            headers: vec![],
            body: Vec::new(),
        },
    ]);
    // server_c receives a cross-port redirect after server_a switches target:
    // first an unsolicited 304 (must fail offline), then a valid 200 OK.
    let (port_c, handle_c) = spawn_server(vec![
        HttpReply {
            status: "304 Not Modified",
            headers: vec![],
            body: Vec::new(),
        },
        HttpReply {
            status: "200 OK",
            headers: vec![("ETag", "\"c2\"".into())],
            body: body.clone(),
        },
    ]);
    // server_a issues 4 redirects:
    // 1) -> server_b with // + .. + #frag1
    // 2) -> server_b with // + different dot segment + #frag2
    // 3) -> server_c (unsolicited 304)
    // 4) -> server_c (200 OK)
    let (port_a, handle_a) = spawn_server(vec![
        HttpReply {
            status: "302 Found",
            headers: vec![(
                "Location",
                format!("//127.0.0.1:{port_b}/channel//v1/../update.json#frag1"),
            )],
            body: Vec::new(),
        },
        HttpReply {
            status: "302 Found",
            headers: vec![(
                "Location",
                format!("//127.0.0.1:{port_b}/channel//v2/../update.json#frag2"),
            )],
            body: Vec::new(),
        },
        HttpReply {
            status: "302 Found",
            headers: vec![(
                "Location",
                format!("http://127.0.0.1:{port_c}/other/update.json"),
            )],
            body: Vec::new(),
        },
        HttpReply {
            status: "302 Found",
            headers: vec![(
                "Location",
                format!("http://127.0.0.1:{port_c}/other/update.json"),
            )],
            body: Vec::new(),
        },
    ]);

    let cache = dir.path().join("fetcher-cache.json");
    let start_url = format!("http://127.0.0.1:{port_a}/start");
    let final_b = format!("http://127.0.0.1:{port_b}/channel//update.json");
    let final_c = format!("http://127.0.0.1:{port_c}/other/update.json");

    // 1. Redirect preserves `//`, resolves `..`, strips `#frag1`, and saves fragment-free etag_url.
    let first = up::check(
        &format!("{start_url}#initial"),
        &cache,
        100,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(
        first.check_status,
        CheckStatus::Fetched,
        "{:?}",
        first.error
    );
    let saved = UpdateCache::load(&cache);
    assert_eq!(saved.url, start_url);
    assert_eq!(saved.etag.as_deref(), Some("\"b1\""));
    assert_eq!(saved.etag_url.as_deref(), Some(final_b.as_str()));

    // 2. Fragment-changed redirect still matches `etag_url` and revalidates with 304.
    let second = up::check(
        &start_url,
        &cache,
        200,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(
        second.check_status,
        CheckStatus::NotModified,
        "{:?}",
        second.error
    );

    // 3. Cross-origin redirect to server_c must send no validator; unsolicited 304 fails.
    let unsolicited = up::check(
        &start_url,
        &cache,
        300,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(unsolicited.check_status, CheckStatus::Offline);
    assert!(unsolicited.error.as_deref().unwrap_or("").contains("304"));
    assert_eq!(
        UpdateCache::load(&cache).etag_url.as_deref(),
        Some(final_b.as_str())
    );

    // 4. Subsequent 200 OK from server_c refreshes cache and etag_url.
    let switched = up::check(
        &start_url,
        &cache,
        400,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(
        switched.check_status,
        CheckStatus::Fetched,
        "{:?}",
        switched.error
    );
    assert_eq!(
        UpdateCache::load(&cache).etag_url.as_deref(),
        Some(final_c.as_str())
    );

    let reqs_a = handle_a.join().unwrap();
    let reqs_b = handle_b.join().unwrap();
    let reqs_c = handle_c.join().unwrap();
    assert!(
        reqs_a
            .iter()
            .all(|r| r.target == "/start" && r.if_none_match.is_none())
    );
    assert_eq!(reqs_b[0].target, "/channel//update.json");
    assert_eq!(reqs_b[0].if_none_match, None);
    assert_eq!(reqs_b[1].target, "/channel//update.json");
    assert_eq!(reqs_b[1].if_none_match.as_deref(), Some("\"b1\""));
    assert_eq!(reqs_c[0].if_none_match, None);
    assert_eq!(reqs_c[1].if_none_match, None);

    // 5. Legacy cache file lacking `etag_url` with mixed-case scheme/authority and `#fragment`:
    // fresh automatic serves Cached without network, offline retains Cached manifest, and stale
    // online sends no If-None-Match and upgrades the cache with canonical `url` + `etag_url`.
    let (port_l, handle_l) = spawn_server(vec![HttpReply {
        status: "200 OK",
        headers: vec![("ETag", "\"l2\"".into())],
        body: body.clone(),
    }]);
    let legacy_url = format!("http://127.0.0.1:{port_l}/legacy.json");
    let non_canonical_legacy_url = format!("HTTP://127.0.0.1:{port_l}/legacy.json#old-fragment");
    let legacy_cache = dir.path().join("legacy-cache.json");
    let legacy_json = serde_json::json!({
        "url": non_canonical_legacy_url,
        "etag": "\"legacy-etag\"",
        "checked_at": 1000,
        "manifest": manifest(&newer()),
    });
    std::fs::write(&legacy_cache, serde_json::to_vec(&legacy_json).unwrap()).unwrap();
    let loaded_legacy = UpdateCache::load(&legacy_cache);
    assert_eq!(loaded_legacy.url, legacy_url);
    assert_eq!(loaded_legacy.etag_url, None);

    let fresh = up::check(
        &legacy_url,
        &legacy_cache,
        1060,
        CheckMode::Automatic,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(fresh.check_status, CheckStatus::Cached);
    assert!(fresh.update_available);

    // Offline legacy check with mixed-case authority + `#fragment` preserves cached manifest, and
    // load/fresh canonicalize mixed-case authority on both `url` and `etag_url`.
    let closed_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_port = closed_listener.local_addr().unwrap().port();
    drop(closed_listener);
    let offline_cache = dir.path().join("legacy-offline-cache.json");
    let offline_legacy_json = serde_json::json!({
        "url": format!("HTTP://LOCALHOST:{closed_port}/off.json#v1"),
        "etag": "\"off-etag\"",
        "etag_url": format!("HTTP://LOCALHOST:{closed_port}/cdn/off.json#v1"),
        "checked_at": 1000,
        "manifest": manifest(&newer()),
    });
    std::fs::write(
        &offline_cache,
        serde_json::to_vec(&offline_legacy_json).unwrap(),
    )
    .unwrap();
    let offline_loaded = UpdateCache::load(&offline_cache);
    assert_eq!(
        offline_loaded.url,
        format!("http://localhost:{closed_port}/off.json")
    );
    assert_eq!(
        offline_loaded.etag_url.as_deref(),
        Some(format!("http://localhost:{closed_port}/cdn/off.json").as_str())
    );
    assert!(offline_loaded.fresh(&format!("HTTP://LOCALHOST:{closed_port}/off.json#v2"), 1060));
    let offline_stale = up::check(
        &format!("http://127.0.0.1:{closed_port}/off.json"),
        &offline_cache,
        1000 + DAY,
        CheckMode::Automatic,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(offline_stale.check_status, CheckStatus::Offline);
    assert!(!offline_stale.update_available);
    let offline_same_host = up::check(
        &format!("http://localhost:{closed_port}/off.json"),
        &offline_cache,
        1000 + DAY,
        CheckMode::Automatic,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(offline_same_host.check_status, CheckStatus::Offline);
    assert!(offline_same_host.update_available);

    let refreshed = up::check(
        &legacy_url,
        &legacy_cache,
        1000 + DAY,
        CheckMode::Automatic,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(
        refreshed.check_status,
        CheckStatus::Fetched,
        "{:?}",
        refreshed.error
    );
    let reqs_l = handle_l.join().unwrap();
    assert_eq!(reqs_l.len(), 1);
    assert_eq!(reqs_l[0].if_none_match, None);
    let upgraded = UpdateCache::load(&legacy_cache);
    assert_eq!(upgraded.url, legacy_url);
    assert_eq!(upgraded.etag.as_deref(), Some("\"l2\""));
    assert_eq!(upgraded.etag_url.as_deref(), Some(legacy_url.as_str()));

    // 6. Legacy cache carrying mixed-case authority + `#fragment` in `etag_url` revalidates on 304.
    let (port_m, handle_m) = spawn_server(vec![HttpReply {
        status: "304 Not Modified",
        headers: vec![],
        body: Vec::new(),
    }]);
    let legacy_etag_cache = dir.path().join("legacy-etag-cache.json");
    let legacy_etag_url = format!("http://127.0.0.1:{port_m}/v2/update.json");
    let legacy_etag_json = serde_json::json!({
        "url": format!("HTTP://127.0.0.1:{port_m}/v2/update.json#ui"),
        "etag": "\"m1\"",
        "etag_url": format!("HTTP://127.0.0.1:{port_m}/v2/update.json#etag"),
        "checked_at": 1000,
        "manifest": manifest(&newer()),
    });
    std::fs::write(
        &legacy_etag_cache,
        serde_json::to_vec(&legacy_etag_json).unwrap(),
    )
    .unwrap();
    let loaded_m = UpdateCache::load(&legacy_etag_cache);
    assert_eq!(loaded_m.etag_url.as_deref(), Some(legacy_etag_url.as_str()));
    let revalidated_m = up::check(
        &legacy_etag_url,
        &legacy_etag_cache,
        2000,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(
        revalidated_m.check_status,
        CheckStatus::NotModified,
        "{:?}",
        revalidated_m.error
    );
    let reqs_m = handle_m.join().unwrap();
    assert_eq!(reqs_m[0].if_none_match.as_deref(), Some("\"m1\""));
}

#[cfg(feature = "desktop")]
#[test]
fn release_latest_404_falls_back_to_release_tag_redirect() {
    let dir = tempfile::tempdir().unwrap();
    let appimage = dir.path().join("FashionCraft.AppImage");
    std::fs::write(&appimage, b"old").unwrap();
    let installation = linux_appimage(&appimage);

    // 1. `releases/latest/download/update.json` redirects to an older release without update.json
    // and returns 404; `releases/latest` redirects to `releases/tag/v0.2.6`. Current 0.2.7 reports
    // up-to-date with no error.
    let (port_old, handle_old) = spawn_server(vec![
        HttpReply {
            status: "302 Found",
            headers: vec![("Location", "/releases/download/v0.2.6/update.json".into())],
            body: Vec::new(),
        },
        HttpReply {
            status: "404 Not Found",
            headers: Vec::new(),
            body: Vec::new(),
        },
        HttpReply {
            status: "302 Found",
            headers: vec![("Location", "/releases/tag/v0.2.6".into())],
            body: Vec::new(),
        },
    ]);
    let check_old = up::check(
        &format!("http://127.0.0.1:{port_old}/releases/latest/download/update.json"),
        &dir.path().join("cache-old.json"),
        1000,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(check_old.check_status, CheckStatus::Fetched);
    assert_eq!(check_old.error, None);
    assert!(!check_old.update_available);
    assert_eq!(check_old.latest_version.as_deref(), Some("0.2.6"));
    let reqs_old = handle_old.join().unwrap();
    assert_eq!(
        reqs_old
            .iter()
            .map(|r| r.target.as_str())
            .collect::<Vec<_>>(),
        [
            "/releases/latest/download/update.json",
            "/releases/download/v0.2.6/update.json",
            "/releases/latest",
        ]
    );

    // 2. Newer tag without update.json surfaces `update_available = true`, `can_install_in_place = false`,
    // and `notes_url` pointing to the tagged release page.
    let (port_new, handle_new) = spawn_server(vec![
        HttpReply {
            status: "404 Not Found",
            headers: Vec::new(),
            body: Vec::new(),
        },
        HttpReply {
            status: "302 Found",
            headers: vec![(
                "Location",
                "/opopina/fashioncraft/releases/tag/v99.0.0".into(),
            )],
            body: Vec::new(),
        },
    ]);
    let check_new = up::check(
        &format!(
            "http://127.0.0.1:{port_new}/opopina/fashioncraft/releases/latest/download/update.json"
        ),
        &dir.path().join("cache-new.json"),
        2000,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(check_new.check_status, CheckStatus::Fetched);
    assert_eq!(check_new.error, None);
    assert!(check_new.update_available);
    assert!(!check_new.can_install_in_place);
    assert_eq!(check_new.latest_version.as_deref(), Some("99.0.0"));
    assert_eq!(
        check_new.notes_url.as_deref(),
        Some(
            format!("http://127.0.0.1:{port_new}/opopina/fashioncraft/releases/tag/v99.0.0")
                .as_str()
        )
    );
    let _ = handle_new.join().unwrap();

    // 3. Non-release URLs that return 404 still surface the HTTP 404 error.
    let (port_other, handle_other) = spawn_server(vec![HttpReply {
        status: "404 Not Found",
        headers: Vec::new(),
        body: Vec::new(),
    }]);
    let check_other = up::check(
        &format!("http://127.0.0.1:{port_other}/other/update.json"),
        &dir.path().join("cache-other.json"),
        3000,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(check_other.check_status, CheckStatus::Offline);
    assert!(
        check_other
            .error
            .as_deref()
            .is_some_and(|e| e.contains("HTTP 404")),
        "{:?}",
        check_other.error
    );
    let _ = handle_other.join().unwrap();

    // 4. Double 404 (`/releases/latest` also returns 404) surfaces HTTP 404 rather than synthesizing
    // an up-to-date manifest.
    let (port_double_404, handle_double_404) = spawn_server(vec![
        HttpReply {
            status: "404 Not Found",
            headers: Vec::new(),
            body: Vec::new(),
        },
        HttpReply {
            status: "404 Not Found",
            headers: Vec::new(),
            body: Vec::new(),
        },
    ]);
    let check_double_404 = up::check(
        &format!("http://127.0.0.1:{port_double_404}/releases/latest/download/update.json"),
        &dir.path().join("cache-double-404.json"),
        4000,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(check_double_404.check_status, CheckStatus::Offline);
    assert_eq!(check_double_404.latest_version, None);
    assert!(
        check_double_404
            .error
            .as_deref()
            .is_some_and(|e| e.contains("HTTP 404")),
        "{:?}",
        check_double_404.error
    );
    let _ = handle_double_404.join().unwrap();

    // 5. A cross-origin redirect from `/releases/latest` is rejected by the fallback.
    let (port_cross, handle_cross) = spawn_server(vec![
        HttpReply {
            status: "404 Not Found",
            headers: Vec::new(),
            body: Vec::new(),
        },
        HttpReply {
            status: "302 Found",
            headers: vec![(
                "Location",
                "http://localhost:9999/opopina/fashioncraft/releases/tag/v99.0.0".into(),
            )],
            body: Vec::new(),
        },
    ]);
    let check_cross = up::check(
        &format!(
            "http://127.0.0.1:{port_cross}/opopina/fashioncraft/releases/latest/download/update.json"
        ),
        &dir.path().join("cache-cross.json"),
        5000,
        CheckMode::Revalidate,
        &installation,
        &mut up::Fetcher,
    );
    assert_eq!(check_cross.check_status, CheckStatus::Offline);
    assert_eq!(check_cross.latest_version, None);
    assert!(
        check_cross
            .error
            .as_deref()
            .is_some_and(|e| e.contains("HTTP 404")),
        "{:?}",
        check_cross.error
    );
    let _ = handle_cross.join().unwrap();
}
