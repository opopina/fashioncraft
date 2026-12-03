//! `fashioncraft-cli`: FashionCraft for scripts and AI agents.
//!
//! `fashioncraft-cli mcp` serves the Model Context Protocol over stdin and stdout, the way
//! desktop MCP clients start a local server (and the way ArtCraft's `craft-ai-mcp` gateway starts
//! every Craft app's `<app>-cli mcp`). Its tools work in the open FashionCraft window, while the
//! person allows it in Settings › AI agents; see `fashioncraft::agent`.
use std::process::ExitCode;

const HELP: &str = "\
fashioncraft-cli: FashionCraft for scripts and AI agents

Usage:
  fashioncraft-cli mcp        Serve MCP over stdin and stdout. The tools work in the open
                              FashionCraft window, once Settings › AI agents lets them.
  fashioncraft-cli tools      List the tools, as JSON.
  fashioncraft-cli update --check [--json] [--url URL]
                              Ask the release manifest whether a newer FashionCraft exists.
  fashioncraft-cli update --install [--json] [--url URL]
                              Download, verify and install it (a writable AppImage only).
  fashioncraft-cli --version

An MCP client entry, for example in Claude Desktop:
  {\"mcpServers\": {\"FashionCraft\": {\"command\": \"/path/to/fashioncraft-cli\", \"args\": [\"mcp\"]}}}
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("mcp") => {
            if args.iter().any(|a| a == "--headless") {
                // A session without a window is not there yet: every call says to open the app.
                eprintln!(
                    "fashioncraft-cli: --headless is not supported yet; tools need the open window"
                );
            }
            let mut link = fashioncraft::agent::WindowLink::new(fashioncraft::agent::session_dir());
            let stdin = std::io::stdin();
            fashioncraft::agent::serve_mcp(stdin.lock(), std::io::stdout().lock(), &mut link);
            ExitCode::SUCCESS
        }
        Some("tools") => {
            let tools: Vec<serde_json::Value> = fashioncraft::agent::tools()
                .iter()
                .map(|t| {
                    serde_json::json!({
                        "name": t.name, "description": t.description, "inputSchema": t.input_schema
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&tools).unwrap_or_default()
            );
            ExitCode::SUCCESS
        }
        Some("update") => update(&args[1..]),
        Some("--version" | "-V") => {
            println!("fashioncraft-cli {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        None | Some("--help" | "-h" | "help") => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("fashioncraft-cli: unknown command '{other}'\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}

const UPDATE_HELP: &str = "\
fashioncraft-cli update: check for and install a newer FashionCraft

Usage:
  fashioncraft-cli update --check [--json] [--url URL]
  fashioncraft-cli update --install [--json] [--url URL]

  --check     Read the release manifest (update.json) and say whether a newer version exists,
              how this copy was installed and whether FashionCraft can replace it in place.
              The server is asked every time, with the cached ETag (If-None-Match).
  --install   As --check, then download the new version, verify its size and SHA-256 against
              update.json and replace a writable AppImage ($APPIMAGE) atomically, keeping the
              previous one as <AppImage>.prev. Other installs update from the app
              (Help > Check for updates...) or, for the ArtCraft launcher, from the launcher.
  --json      Print the result as JSON: current_version, latest_version, update_available,
              install_kind, can_install_in_place, asset, notes_url, check_status, error...
  --url URL   The manifest to read (http, https, file:// or a path). FASHIONCRAFT_UPDATE_URL
              sets it too; the default is
              https://github.com/opopina/fashioncraft/releases/latest/download/update.json

The cache and downloads go to the session folder (update-cache.json, updates/); set
FASHIONCRAFT_DATA_DIR to move it. Exit status: 0 when the check (and install) succeeded,
1 when it failed, 2 for a wrong command line.
";

/// `fashioncraft-cli update …`.
fn update(args: &[String]) -> ExitCode {
    use fashioncraft::update as up;
    let mut check = false;
    let mut install = false;
    let mut json = false;
    let mut url = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--check" => check = true,
            "--install" => install = true,
            "--json" => json = true,
            "--url" => match rest.next() {
                Some(value) => url = Some(value.clone()),
                None => {
                    eprintln!("fashioncraft-cli update: --url needs a value\n\n{UPDATE_HELP}");
                    return ExitCode::from(2);
                }
            },
            "--help" | "-h" => {
                print!("{UPDATE_HELP}");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("fashioncraft-cli update: unknown option '{other}'\n\n{UPDATE_HELP}");
                return ExitCode::from(2);
            }
        }
    }
    if !check && !install {
        print!("{UPDATE_HELP}");
        return ExitCode::from(2);
    }
    let url = url.unwrap_or_else(|| up::manifest_url(&|key| std::env::var_os(key)));
    let session = up::session_dir();
    let installation = up::detect_current();
    let mut fetcher = up::Fetcher;
    let result = up::check(
        &url,
        &session.join(up::CACHE_FILE),
        up::now_unix(),
        up::CheckMode::Revalidate,
        &installation,
        &mut fetcher,
    );
    let checked = matches!(
        result.check_status,
        up::CheckStatus::Fetched | up::CheckStatus::NotModified | up::CheckStatus::Cached
    );
    let mut report = serde_json::to_value(&result).unwrap_or_default();
    let mut ok = checked;
    if install && checked {
        let outcome = install_update(&result, &installation, &session.join(up::UPDATES_DIR));
        ok = outcome.is_ok();
        report["installed"] = serde_json::json!(matches!(outcome, Ok(Some(_))));
        match outcome {
            Ok(Some(message)) | Err(message) => report["install_message"] = message.into(),
            Ok(None) => report["install_message"] = "FashionCraft is up to date".into(),
        }
    }
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else {
        print_check(&result);
        if let Some(message) = report["install_message"].as_str() {
            println!("{message}");
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Installs the update `result` found: `Ok(None)` when there is nothing newer.
fn install_update(
    result: &fashioncraft::update::UpdateCheck,
    installation: &fashioncraft::update::Installation,
    updates: &std::path::Path,
) -> Result<Option<String>, String> {
    use fashioncraft::update as up;
    if !result.update_available {
        return Ok(None);
    }
    if installation.kind != up::InstallKind::LinuxAppImage {
        return Err(format!(
            "fashioncraft-cli installs only over a writable AppImage; this copy is {} ({}). \
             Update it from FashionCraft (Help > Check for updates...) or from {}",
            installation.kind.as_str(),
            installation.reason,
            result.release_page()
        ));
    }
    let manifest = result.manifest.as_ref().ok_or("no manifest")?;
    let asset = result
        .asset
        .as_ref()
        .ok_or("update.json lists no AppImage for this system")?;
    let file = up::download_verified(asset, updates, &mut up::Fetcher)?;
    let outcome = up::install(installation, manifest, &file, updates, false)?;
    Ok(Some(outcome.message))
}

/// A check's result, for people.
fn print_check(result: &fashioncraft::update::UpdateCheck) {
    let latest = result.latest_version.as_deref().unwrap_or("unknown");
    let state = if result.update_available {
        "update available"
    } else if result.latest_version.is_some() {
        "up to date"
    } else {
        "not checked"
    };
    println!(
        "FashionCraft {} · latest {latest} · {state}",
        result.current_version
    );
    println!(
        "Install: {} ({}) · {}",
        result.install_kind.as_str(),
        result.install_reason,
        if result.can_install_in_place {
            "FashionCraft can replace it in place"
        } else {
            "notify only"
        }
    );
    if let Some(asset) = &result.asset {
        println!("File: {} ({} bytes) {}", asset.name, asset.size, asset.url);
    }
    println!("Release: {}", result.release_page());
    if let Some(error) = &result.error {
        println!("Check: {:?}: {error}", result.check_status);
    }
}
