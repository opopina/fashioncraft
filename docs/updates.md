# Release Manifest and In-Place Updater

FashionCraft checks for new releases against a JSON manifest (`update.json`) and, on supported desktop installations, downloads, SHA-256 verifies, and replaces the application in place while keeping a rollback copy.

See [`src/update.rs`](../src/update.rs), [`src/atelier/update_ui.rs`](../src/atelier/update_ui.rs), [`src/bin/fashioncraft-cli.rs`](../src/bin/fashioncraft-cli.rs), and [`.github/workflows/fashioncraft-release.yml`](../.github/workflows/fashioncraft-release.yml).

## Release manifest (`update.json`)

Every release workflow run publishes `update.json` alongside `SHA256SUMS.txt` and the five release installers/archives (`macos-universal.dmg`, `windows-x64.msi`, `windows-x64-portable.zip`, `linux-x86_64.AppImage`, and `linux-x86_64.tar.gz`):

```json
{
  "version": "0.2.7",
  "tag": "v0.2.7",
  "notes_url": "https://github.com/opopina/fashioncraft/releases/tag/v0.2.7",
  "assets": [
    {
      "name": "fashioncraft-0.2.7-linux-x86_64.AppImage",
      "url": "https://github.com/opopina/fashioncraft/releases/download/v0.2.7/fashioncraft-0.2.7-linux-x86_64.AppImage",
      "sha256": "<64 lowercase hex chars>",
      "size": 12345678,
      "os": "linux",
      "arch": "x86_64",
      "kind": "appimage"
    }
  ]
}
```

- `version` must parse as Semantic Versioning 2.0 (`major.minor.patch[-pre][+build]`); pre-releases sort below the corresponding release, and build metadata is ignored when comparing versions.
- Each asset `name` must be a plain file name (no `/`, `\`, `:`, `\0`, `.`, `..`, or leading `.`), `size > 0`, and `sha256` must be 64 lowercase hexadecimal digits.
- Each asset `url` must use `https://`, except `file://` and loopback `http://localhost`, `http://127.0.0.1`, or `http://[::1]` for local/CI testing.

The CI `update-roundtrip` job builds a local `update.json` over the built Linux `.AppImage` inside an isolated loopback network namespace (`unshare --net`), verifies `--check --json`, confirms a tampered hash is rejected without touching the installed AppImage or leaving `.part`/`.prev` files, and verifies atomic AppImage replacement and startup.

## Trust model and limitations

- **Streaming size and hash verification:** `download_verified` writes into `<session>/updates/<name>.part` through a counting SHA-256 writer (`FIPS 180-4`, NIST-vector tested). Downloads exceeding `asset.size`, ending early, or failing SHA-256 delete `<name>.part` before touching the installed app.
- **Transport vs cryptographic signature:** HTTPS requests use `ureq` (`rustls` roots) with `https_only` enabled and per-hop redirect validation (`max_redirects(0)` in `ureq`, followed in `update.rs`) so redirects cannot reach non-loopback `http://` destinations or downgrade an `https://` request to `http://`. **SHA-256 in `update.json` over HTTPS is a transport and integrity check, not an asymmetric detached signature**: trust rests on TLS and the origin serving `update.json`.
- **macOS bundle verification:** Before swapping `<Name>.app`, `install_macos_bundle` verifies `CFBundleShortVersionString == manifest.version` and runs `codesign --verify --strict` on the candidate bundle. If the running bundle has a `TeamIdentifier`, `codesign -dv` must succeed on both bundles (failing closed if inspecting a signed running copy fails) and the candidate must carry and validate against the same Apple Developer `TeamIdentifier`.
- **Portable `.zip` extraction:** Archive entries are rejected if they contain `..`, `:`, drive-relative paths (`C:x`), leading `/` (including UNC paths normalized from `\\server\share\x`), ZIP64 headers, unsupported compression methods, or mismatched decompressed size; symlink attributes are not honored as filesystem links.
- **Unsaved project guard:** `Update and restart` is blocked while the open project has unsaved edits, and `UpdateUi` re-checks `document.dirty` back on the UI thread after download finishes before launching the install step.

## Installation kinds and notify-only cases

`update::detect` inspects the environment and executable path so FashionCraft never overwrites an externally managed copy:

| `install_kind` | Condition | Behavior |
|---|---|---|
| `macos_app_bundle` | `<Name>.app/Contents/MacOS/…` in a writable folder, not translocated and not on read-only `/Volumes/…` | Replaces `.app` from `.dmg` in UI |
| `windows_msi` | `%LOCALAPPDATA%\Programs\FashionCraft\fashioncraft.exe` (per-user MSI) | Downloads `.msi` and runs `msiexec.exe` after exit |
| `windows_portable_zip` | Writable folder with `fashioncraft.exe` and sibling `assets/` (outside `target/{debug,release}`) | Extracts `.zip` and swaps files after exit |
| `linux_appimage` | Writable `$APPIMAGE` file and parent directory, `APPIMAGE_EXTRACT_AND_RUN` unset | Atomically replaces AppImage (UI & CLI `--install`) |
| `artcraft_launcher` | `ARTCRAFT_LAUNCHER` / `CRAFT_LAUNCHER` set (`!= "0"` / non-empty) or executable/$APPIMAGE under a `craft-launcher` / `craft_launcher` / `artcraft*` folder | **Notify only**: directs user to update from the ArtCraft launcher |
| `manual` | `FASHIONCRAFT_UX_PREVIEW` / `UX Preview`, `APPIMAGE_EXTRACT_AND_RUN`, App Translocation, read-only install directory, `.tar.gz`/system package, or `target/{debug,release}` source build | **Notify only**: opens or prints the release notes URL |

## Environment variables, settings, and session files

- **`FASHIONCRAFT_UPDATE_URL`**: Overrides the default manifest URL (`https://github.com/opopina/fashioncraft/releases/latest/download/update.json`). `http://` (loopback), `https://`, `file://`, and plain paths are accepted for manifests (`--url URL` on the CLI sets the same override for one run).
- **`FASHIONCRAFT_DATA_DIR`**: Moves the data root so the session folder is `$FASHIONCRAFT_DATA_DIR/session`.
- **Automatic startup checks**: Controlled by `Preferences › Updates` (`updates.check_automatically`, default `true`) and `updates.skipped_version` in `<session>/preferences.json`. Automatic checks run once after the first rendered frame and are suppressed in `FASHIONCRAFT_DEMO`, `FASHIONCRAFT_ASSISTANT_EVAL`, `FASHIONCRAFT_UX_PREVIEW`, and automated smoke/demo/perf runs. Offline startup failures log to `stderr` and show nothing in the window.
- **`<session>/update-cache.json`**: Stores the last manifest URL, `ETag`, `checked_at` timestamp, and validated manifest. Startup (`CheckMode::Automatic`) reuses a cache younger than 24 hours without network I/O; manual **Help › Check for updates…** and `fashioncraft-cli update` use `CheckMode::Revalidate` with `If-None-Match`.
- **`<session>/updates/`**: Holds partial downloads (`<name>.part`), verified downloads (`<name>`), and Windows helper scripts/logs (`fashioncraft-update.ps1`, `msi-install.log`).

## Atomic replacement and `.prev` rollback

- **Linux AppImage:** Copies the running AppImage to `<AppImage>.prev`, copies the verified download to `<AppImage>.new` (`chmod 0755`, `sync_all`), and renames `<AppImage>.new` over `<AppImage>`. In UI mode (`relaunch = true`), launches the new AppImage and watches it for 3 seconds; if it exits with a non-zero status, renames `<AppImage>.prev` back over `<AppImage>`.
- **macOS `.app` bundle:** Stages `<App>.new` via `ditto`, moves `<App>` to `<App>.prev` and `<App>.new` to `<App>`, launches the new executable, and watches for 3 seconds; on early non-zero exit, restores `<App>.prev`.
- **Windows per-user MSI:** Writes a UTF-8-with-BOM PowerShell helper (`ps_quote` escaping ASCII `'` and Unicode U+2018/2019/201A/201B single quotes) that waits for the editor process to exit (aborting if it is still alive after waiting), runs `msiexec.exe /i "<msi>" /qb /l*v "<updates>\msi-install.log"`, and relaunches `fashioncraft.exe`. MSI itself handles install rollback if setup fails.
- **Windows portable `.zip`:** Extracts to `<dir>\update-staging`, resolves the root folder containing `fashioncraft.exe`, and runs a UTF-8-with-BOM PowerShell helper after exit (aborting before modifying files if the process is still alive) that backs up replaced entries to `<dir>\.prev`, tracks newly created top-level entries for removal on failure, cleans `staging` and `update-staging` in `finally`, and relaunches `fashioncraft.exe`.

## CLI usage

```text
fashioncraft-cli update --check [--json] [--url URL]
fashioncraft-cli update --install [--json] [--url URL]
```

Exit status is `0` when the check (and optional install) succeeds (`fetched`, `not_modified`, or `cached`), `1` when offline/invalid or install fails, and `2` for invalid flags. CLI `--install` replaces writable Linux AppImages in place (`relaunch = false`); macOS `.app` and Windows installs notify and point to `Help › Check for updates…` or the release page.
