//! `fashioncraft-cli`: FashionCraft for scripts and AI agents.
//!
//! `fashioncraft-cli mcp` serves the Model Context Protocol over stdin and stdout, the way
//! desktop MCP clients start a local server (and the way ArtCraft's `craft-ai-mcp` gateway starts
//! every Craft app's `<app>-cli mcp`). Its tools work in the open FashionCraft window, while the
//! person allows it in Settings › AI agents; see `fashioncraft::agent`. With `--headless` they
//! work on a project held by the CLI itself, on the CPU, with no window
//! (`fashioncraft::agent_headless`).
//!
//! `fashioncraft-cli photo-bench` scores how `garment_spec` is read off the pictures of
//! `evals/photo-bench` (`fashioncraft::photo_bench`).
//!
//! `fashioncraft-cli update` checks the release manifest and installs a newer FashionCraft
//! (`fashioncraft::update`).
use fashioncraft::agent_headless::{self, HeadlessOptions, HeadlessSession};
use fashioncraft::photo_bench;
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
fashioncraft-cli: FashionCraft for scripts and AI agents

Usage:
  fashioncraft-cli mcp [--headless] [options]
      Serve MCP over stdin and stdout. The tools work in the open FashionCraft window, once
      Settings › AI agents lets them. With --headless they work without a window, on the CPU:
        --project <file.json>   open this project (else an empty one on the mannequin)
        --avatar <file.obj>     the avatar of a new project
        --documents <dir>       where save_project and export_garment write
                                (default Documents/FashionCraft)
        --attach <picture>      a picture open_attachment can open (repeatable)
        --sim-seconds <s>       most simulated seconds per drape (default 10)
  fashioncraft-cli tools      List the tools, as JSON.
  fashioncraft-cli update --check [--json] [--url URL]
                              Ask the release manifest whether a newer FashionCraft exists.
  fashioncraft-cli update --install [--json] [--url URL]
                              Download, verify and install it (a writable AppImage only).
  fashioncraft-cli photo-bench [options]
      Score garment_spec readings of the photo bench, per field.
        --cases <file.json>     the cases (default evals/photo-bench/cases.json)
        --case <id>             only this case (repeatable; a part of the id is enough)
        --verify-cases          build each case's expected spec here and score it (offline)
        --transcripts <dir>     score saved runs, <dir>/<case id>.json (offline)
        --provider <id>         run a model live: anthropic, openai, gemini or local
                                (also FASHIONCRAFT_ASSISTANT_EVAL=<id>)
        --model <name>          the model (default: the provider's)
        --base-url <url>        another endpoint for the provider
        --save-transcripts <dir>  keep each live run, to score it again offline
        --no-sim                build without draping (no simulation health)
        --sim-seconds <s>       most simulated seconds per drape (default 10)
        --avatar <file.obj>     the avatar (default the mannequin)
        --out <report.json>     write the report as JSON (and Markdown beside it)
  fashioncraft-cli --version

An MCP client entry, for example in Claude Desktop:
  {\"mcpServers\": {\"FashionCraft\": {\"command\": \"/path/to/fashioncraft-cli\", \"args\": [\"mcp\"]}}}
";

/// `mcp`'s options.
#[derive(Debug, Default, PartialEq)]
struct McpArgs {
    headless: bool,
    project: Option<PathBuf>,
    avatar: Option<PathBuf>,
    documents: Option<PathBuf>,
    attachments: Vec<PathBuf>,
    sim_seconds: Option<f64>,
}

/// `photo-bench`'s options.
#[derive(Debug, Default, PartialEq)]
struct BenchArgs {
    cases: Option<PathBuf>,
    only: Vec<String>,
    verify: bool,
    transcripts: Option<PathBuf>,
    provider: Option<String>,
    model: Option<String>,
    base_url: Option<String>,
    save_transcripts: Option<PathBuf>,
    no_sim: bool,
    sim_seconds: Option<f64>,
    avatar: Option<PathBuf>,
    out: Option<PathBuf>,
}

/// What the command line asks for.
#[derive(Debug, PartialEq)]
enum Cli {
    Mcp(McpArgs),
    Tools,
    PhotoBench(BenchArgs),
    /// `update`, with its own options (read by `update`).
    Update(Vec<String>),
    Version,
    Help,
}

/// The value after an option.
fn value(args: &mut std::slice::Iter<'_, String>, option: &str) -> Result<String, String> {
    args.next()
        .cloned()
        .ok_or_else(|| format!("{option} needs a value"))
}

fn seconds(text: &str) -> Result<f64, String> {
    text.parse::<f64>()
        .ok()
        .filter(|s| s.is_finite() && *s >= 0.)
        .ok_or_else(|| format!("'{text}' is not a number of seconds"))
}

fn parse(args: &[String]) -> Result<Cli, String> {
    let Some((command, rest)) = args.split_first() else {
        return Ok(Cli::Help);
    };
    let mut it = rest.iter();
    match command.as_str() {
        "mcp" => {
            let mut a = McpArgs::default();
            while let Some(arg) = it.next() {
                match arg.as_str() {
                    "--headless" => a.headless = true,
                    "--project" => a.project = Some(value(&mut it, arg)?.into()),
                    "--avatar" => a.avatar = Some(value(&mut it, arg)?.into()),
                    "--documents" => a.documents = Some(value(&mut it, arg)?.into()),
                    "--attach" => a.attachments.push(value(&mut it, arg)?.into()),
                    "--sim-seconds" => a.sim_seconds = Some(seconds(&value(&mut it, arg)?)?),
                    other => return Err(format!("mcp: unknown option '{other}'")),
                }
            }
            if !a.headless
                && (a.project.is_some()
                    || a.avatar.is_some()
                    || a.documents.is_some()
                    || !a.attachments.is_empty()
                    || a.sim_seconds.is_some())
            {
                return Err(
                    "mcp: --project, --avatar, --documents, --attach and --sim-seconds go with \
                     --headless (the window has its own project)"
                        .into(),
                );
            }
            Ok(Cli::Mcp(a))
        }
        "tools" => Ok(Cli::Tools),
        "photo-bench" => {
            let mut a = BenchArgs::default();
            while let Some(arg) = it.next() {
                match arg.as_str() {
                    "--cases" => a.cases = Some(value(&mut it, arg)?.into()),
                    "--case" => a.only.push(value(&mut it, arg)?),
                    "--verify-cases" => a.verify = true,
                    "--transcripts" => a.transcripts = Some(value(&mut it, arg)?.into()),
                    "--provider" => a.provider = Some(value(&mut it, arg)?),
                    "--model" => a.model = Some(value(&mut it, arg)?),
                    "--base-url" => a.base_url = Some(value(&mut it, arg)?),
                    "--save-transcripts" => {
                        a.save_transcripts = Some(value(&mut it, arg)?.into());
                    }
                    "--no-sim" => a.no_sim = true,
                    "--sim-seconds" => a.sim_seconds = Some(seconds(&value(&mut it, arg)?)?),
                    "--avatar" => a.avatar = Some(value(&mut it, arg)?.into()),
                    "--out" => a.out = Some(value(&mut it, arg)?.into()),
                    other => return Err(format!("photo-bench: unknown option '{other}'")),
                }
            }
            let modes = usize::from(a.verify)
                + usize::from(a.transcripts.is_some())
                + usize::from(a.provider.is_some());
            if modes > 1 {
                return Err(
                    "photo-bench: choose one of --verify-cases, --transcripts or --provider".into(),
                );
            }
            Ok(Cli::PhotoBench(a))
        }
        "update" => Ok(Cli::Update(rest.to_vec())),
        "--version" | "-V" => Ok(Cli::Version),
        "--help" | "-h" | "help" => Ok(Cli::Help),
        other => Err(format!("unknown command '{other}'")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse(&args) {
        Ok(cli) => cli,
        Err(e) => {
            eprintln!("fashioncraft-cli: {e}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    match cli {
        Cli::Mcp(a) => mcp(a),
        Cli::Tools => {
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
        Cli::PhotoBench(a) => match photo_bench_command(a) {
            Ok(code) => code,
            Err(e) => {
                eprintln!("fashioncraft-cli photo-bench: {e}");
                ExitCode::FAILURE
            }
        },
        Cli::Update(args) => update(&args),
        Cli::Version => {
            println!("fashioncraft-cli {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Cli::Help => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
    }
}

fn mcp(a: McpArgs) -> ExitCode {
    let stdin = std::io::stdin();
    if !a.headless {
        let mut link = fashioncraft::agent::WindowLink::new(fashioncraft::agent::session_dir());
        fashioncraft::agent::serve_mcp(stdin.lock(), std::io::stdout().lock(), &mut link);
        return ExitCode::SUCCESS;
    }
    let mut options = HeadlessOptions {
        attachments: a.attachments,
        ..Default::default()
    };
    if let Some(dir) = a.documents {
        options.documents_dir = dir;
    }
    if let Some(s) = a.sim_seconds {
        options.sim_seconds_cap = s;
    }
    let session = match a.project {
        Some(path) => HeadlessSession::open(&path, options),
        None => HeadlessSession::empty(
            a.avatar.unwrap_or_else(agent_headless::default_avatar_path),
            options,
        ),
    };
    let mut session = match session {
        Ok(s) => s,
        Err(e) => {
            eprintln!("fashioncraft-cli mcp --headless: {e}");
            return ExitCode::FAILURE;
        }
    };
    fashioncraft::agent::serve_mcp(stdin.lock(), std::io::stdout().lock(), &mut session);
    ExitCode::SUCCESS
}

/// The provider a live run uses when `FASHIONCRAFT_ASSISTANT_EVAL` asks for one without
/// `--provider`: `FASHIONCRAFT_ASSISTANT_PROVIDER`, else the variable's own value when it names a
/// provider (the window's runs set it to a cases file), else `anthropic`. None without it.
fn live_from_environment(var: impl Fn(&str) -> Option<String>) -> Option<String> {
    let eval = var("FASHIONCRAFT_ASSISTANT_EVAL")?;
    Some(
        var("FASHIONCRAFT_ASSISTANT_PROVIDER")
            .or_else(|| {
                fashioncraft::assistant::Provider::from_id(eval.trim()).map(|p| p.id().to_owned())
            })
            .unwrap_or_else(|| "anthropic".to_owned()),
    )
}

/// The bench's default cases file: in the working directory's checkout, else the source tree.
fn default_cases() -> PathBuf {
    let here = PathBuf::from("evals/photo-bench/cases.json");
    if here.is_file() {
        return here;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("evals/photo-bench/cases.json")
}

fn photo_bench_command(a: BenchArgs) -> Result<ExitCode, String> {
    let cases_path = a.cases.clone().unwrap_or_else(default_cases);
    let bench = photo_bench::load(&cases_path)?;
    let cases: Vec<photo_bench::BenchCase> = bench
        .cases
        .into_iter()
        .filter(|c| a.only.is_empty() || a.only.iter().any(|w| c.id.contains(w.as_str())))
        .collect();
    if cases.is_empty() {
        return Err("no case matches".into());
    }
    let avatar = a
        .avatar
        .clone()
        .unwrap_or_else(agent_headless::default_avatar_path);
    // Exports and saves of a bench run never land in the person's Documents.
    let mut options = HeadlessOptions {
        documents_dir: std::env::temp_dir()
            .join(format!("fashioncraft-photo-bench-{}", std::process::id())),
        ..Default::default()
    };
    if let Some(s) = a.sim_seconds {
        options.sim_seconds_cap = s;
    }
    if a.no_sim {
        options.sim_seconds_cap = 0.;
    }
    let provider = a
        .provider
        .clone()
        .or_else(|| live_from_environment(|k| std::env::var(k).ok()))
        .filter(|_| !a.verify && a.transcripts.is_none());
    let report = if a.verify {
        photo_bench::verify_cases(&cases, &avatar, &options)
    } else if let Some(dir) = &a.transcripts {
        let replay = (!a.no_sim).then_some((avatar.as_path(), &options));
        photo_bench::score_transcripts(&cases, dir, replay)
    } else if let Some(provider) = provider {
        live(&a, &provider, &cases, &avatar, &options)?
    } else {
        return Err(
            "choose --verify-cases, --transcripts <dir> or --provider <id> (a live run spends \
             the provider's usage)"
                .into(),
        );
    };
    print!("{}", photo_bench::markdown(&report));
    if let Some(out) = &a.out {
        if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(
            out,
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("{}: {e}", out.display()))?;
        std::fs::write(out.with_extension("md"), photo_bench::markdown(&report))
            .map_err(|e| e.to_string())?;
        eprintln!("photo-bench: report in {}", out.display());
    }
    // Verifying the cases fails unless every label is reachable and every case builds.
    let failed = a.verify
        && (report.fields.correct < report.fields.total
            || report.cases.iter().any(|c| c.failure.is_some()));
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

#[cfg(feature = "desktop")]
fn live(
    a: &BenchArgs,
    provider: &str,
    cases: &[photo_bench::BenchCase],
    avatar: &std::path::Path,
    options: &HeadlessOptions,
) -> Result<photo_bench::Report, String> {
    use fashioncraft::assistant::{Provider, Settings};
    let provider = Provider::from_id(provider.trim())
        .ok_or_else(|| format!("no provider '{provider}': anthropic, openai, gemini or local"))?;
    if provider.is_cli() {
        return Err(format!(
            "{} runs through its own CLI in the window; a headless run talks to HTTP APIs \
             (anthropic, openai, gemini, local)",
            provider.label()
        ));
    }
    let api_key = provider
        .key_variable()
        .and_then(|k| std::env::var(k).ok())
        .unwrap_or_default();
    let settings = Settings {
        provider,
        model: a.model.clone().unwrap_or_default(),
        base_url: a.base_url.clone().unwrap_or_default(),
        api_key,
        pause_every: 0,
    };
    if let Some(missing) = settings.missing() {
        return Err(missing);
    }
    let mut transport = photo_bench::Http::default();
    Ok(photo_bench::run_live(
        cases,
        &settings,
        &mut transport,
        avatar,
        options,
        a.save_transcripts.as_deref(),
    ))
}

#[cfg(not(feature = "desktop"))]
fn live(
    _: &BenchArgs,
    _: &str,
    _: &[photo_bench::BenchCase],
    _: &std::path::Path,
    _: &HeadlessOptions,
) -> Result<photo_bench::Report, String> {
    Err(
        "a live run needs the HTTP client of the desktop build: rebuild with --features desktop"
            .into(),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn the_command_line_reads_each_subcommand() {
        assert_eq!(parse(&[]), Ok(Cli::Help));
        assert_eq!(parse(&args(&["mcp"])), Ok(Cli::Mcp(McpArgs::default())));
        let Ok(Cli::Mcp(m)) = parse(&args(&[
            "mcp",
            "--headless",
            "--project",
            "p.json",
            "--attach",
            "a.png",
            "--attach",
            "b.jpg",
        ])) else {
            panic!("mcp --headless");
        };
        assert!(m.headless && m.project == Some("p.json".into()) && m.attachments.len() == 2);
        assert!(parse(&args(&["mcp", "--project", "p.json"])).is_err());
        let Ok(Cli::PhotoBench(b)) = parse(&args(&[
            "photo-bench",
            "--verify-cases",
            "--case",
            "pb11",
            "--out",
            "r.json",
        ])) else {
            panic!("photo-bench");
        };
        assert!(b.verify && b.only == ["pb11"] && b.out == Some("r.json".into()));
        assert!(
            parse(&args(&[
                "photo-bench",
                "--verify-cases",
                "--transcripts",
                "d"
            ]))
            .is_err()
        );
        assert!(parse(&args(&["photo-bench", "--sim-seconds", "x"])).is_err());
        assert_eq!(
            parse(&args(&["update", "--check", "--json"])),
            Ok(Cli::Update(args(&["--check", "--json"])))
        );
        assert!(parse(&args(&["nope"])).is_err());
    }

    #[test]
    fn the_environment_names_a_live_runs_provider() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        assert_eq!(live_from_environment(env(&[])), None);
        assert_eq!(
            live_from_environment(env(&[("FASHIONCRAFT_ASSISTANT_EVAL", "openai")])).as_deref(),
            Some("openai")
        );
        assert_eq!(
            live_from_environment(env(&[("FASHIONCRAFT_ASSISTANT_EVAL", "cases.json")])).as_deref(),
            Some("anthropic")
        );
        assert_eq!(
            live_from_environment(env(&[
                ("FASHIONCRAFT_ASSISTANT_EVAL", "1"),
                ("FASHIONCRAFT_ASSISTANT_PROVIDER", "local")
            ]))
            .as_deref(),
            Some("local")
        );
    }
}
