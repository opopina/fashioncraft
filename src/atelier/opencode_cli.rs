//! OpenCode V2 CLI (`opencode`) supplies decisions in headless read-only mode. The existing
//! conversation loop validates and executes every garment tool in the open window, retaining
//! history and handling screenshots as usual.
use super::cli_process;
use fashioncraft::assistant::Transport;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Seek, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
};

pub(super) struct Cli<'a>(pub &'a AtomicBool);

fn executable() -> PathBuf {
    let names: &[&str] = if cfg!(windows) {
        &["opencode.cmd", "opencode.exe", "opencode"]
    } else {
        &["opencode"]
    };
    let home_relatives: &[&str] = if cfg!(windows) {
        &[
            "AppData/Roaming/npm/opencode.cmd",
            ".opencode/bin/opencode.exe",
            ".local/bin/opencode.exe",
        ]
    } else {
        &[".opencode/bin/opencode", ".local/bin/opencode"]
    };
    cli_process::find_executable(
        "FASHIONCRAFT_OPENCODE",
        names,
        home_relatives,
        &["/opt/homebrew/bin/opencode", "/usr/local/bin/opencode"],
    )
}

/// The models OpenCode offers, as `provider/model`, in the order it lists them.
pub(super) fn models() -> io::Result<Vec<String>> {
    let output = Command::new(executable()).arg("models").output().map_err(|e| {
        io::Error::other(format!(
            "Could not start OpenCode CLI: {e}. Install OpenCode or set FASHIONCRAFT_OPENCODE to its executable."
        ))
    })?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        return Err(io::Error::other(if detail.is_empty() {
            "OpenCode CLI could not list its models.".to_owned()
        } else {
            detail.lines().last().unwrap_or(detail).trim().to_owned()
        }));
    }
    Ok(parse_models(&String::from_utf8_lossy(&output.stdout)))
}

fn parse_models(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Builds the plain-text prompt and writes any screenshots into `dir`, returning the prompt and
/// the screenshot files to attach with `--file`.
fn input(dir: &Path, body: &Value) -> io::Result<(String, Vec<PathBuf>)> {
    let mut history = super::cli_process::history(body);
    let mut screenshots = Vec::new();
    for msg in history["messages"].as_array_mut().into_iter().flatten() {
        for part in msg["content"].as_array_mut().into_iter().flatten() {
            if part["type"] != "image_url" {
                continue;
            }
            let bytes = part["image_url"]["url"]
                .as_str()
                .and_then(|url| url.split_once(','))
                .and_then(|(_, data)| fashioncraft::agent::unbase64(data))
                .ok_or_else(|| io::Error::other("Invalid FashionCraft screenshot"))?;
            let index = screenshots.len() + 1;
            let filename = format!("view-{index}.png");
            let path = dir.join(&filename);
            fs::write(&path, bytes)?;
            screenshots.push(path);
            *part = json!({
                "type": "text",
                "text": format!("Attached screenshot {index} is view-{index}.png in the current working directory.")
            });
        }
    }
    let prompt = format!(
        "You are the FashionCraft assistant. Follow the system message, conversation and tool catalogue below. Return ONLY one raw JSON object with no markdown fences and no surrounding commentary, matching this exact schema: {{\"text\": string, \"tool\": string, \"arguments\": string}}. For a final answer set \"tool\" to \"\" and \"arguments\" to \"{{}}\". To call one FashionCraft tool set \"tool\" to the tool name and \"arguments\" to a JSON object encoded as a string. The application executes the tool and returns its result. Do not run shell commands, edit files, or search the web; do not use your own tools.\n\n{}",
        super::cli_process::transcript(&history)
    );
    Ok((prompt, screenshots))
}

/// Reads OpenCode's newline-delimited JSON events and turns the final text into the
/// `{text, tool, arguments}` envelope the Assistant expects.
fn result(output: &mut File) -> io::Result<Value> {
    output.rewind()?;
    let mut text = String::new();
    let mut error: Option<String> = None;
    for line in BufReader::new(output).lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(event) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        match event["type"].as_str() {
            Some("text") => {
                if let Some(part) = event["part"]["text"].as_str() {
                    text.push_str(part);
                }
            }
            Some("error") => {
                let detail = event["error"]["data"]["message"]
                    .as_str()
                    .or_else(|| event["error"]["message"].as_str())
                    .or_else(|| event["message"].as_str())
                    .or_else(|| event["error"].as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(
                        "OpenCode CLI could not finish. Check your OpenCode login and model.",
                    );
                error = Some(detail.to_owned());
            }
            _ => {}
        }
    }
    if let Some(detail) = error {
        return Err(io::Error::other(detail));
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(io::Error::other("OpenCode CLI returned no answer."));
    }
    if let Some(parsed) = cli_process::extract_json_object(trimmed) {
        return cli_process::normalize_reply(&parsed);
    }
    if trimmed.contains('{') {
        return Err(io::Error::other(
            "OpenCode CLI returned an unreadable reply instead of the expected JSON object.",
        ));
    }
    Ok(json!({"text": trimmed, "tool": "", "arguments": "{}"}))
}

impl Transport for Cli<'_> {
    fn post(&mut self, _: &str, _: &[(&str, String)], body: &Value) -> Result<Value, String> {
        self.run(&executable(), body).map_err(|e| e.to_string())
    }
}

impl Cli<'_> {
    fn run(&self, executable: &Path, body: &Value) -> io::Result<Value> {
        let dir = cli_process::tempdir()?;
        let (prompt, screenshots) = input(dir.path(), body)?;
        let mut stdin = cli_process::tempfile()?;
        write!(stdin, "{prompt}")?;
        stdin.rewind()?;
        let mut output = cli_process::tempfile()?;
        let mut errors = cli_process::tempfile()?;
        let mut cmd = Command::new(executable);
        cli_process::isolate_temp(&mut cmd, dir.path());
        cmd.args(["run", "--format", "json"]);
        if let Some(model) = body["model"].as_str().filter(|s| !s.is_empty()) {
            cmd.arg("--model").arg(model);
        }
        for screenshot in &screenshots {
            cmd.arg("--file").arg(screenshot);
        }
        let mut child = cmd
            .stdin(stdin)
            .stdout(output.try_clone()?)
            .stderr(errors.try_clone()?)
            .spawn()
            .map_err(|e| {
                io::Error::other(format!(
                    "Could not start OpenCode CLI: {e}. Install OpenCode or set FASHIONCRAFT_OPENCODE to its executable."
                ))
            })?;
        if let Err(error) = cli_process::wait(&mut child, &mut errors, self.0, "OpenCode CLI") {
            if child.try_wait()?.is_some()
                && !self.0.load(std::sync::atomic::Ordering::Relaxed)
                && output.metadata()?.len() > 0
                && let Err(detail) = result(&mut output)
            {
                return Err(io::Error::other(format!("{detail} ({error})")));
            }
            return Err(error);
        }
        let mut answer = cli_process::response(&result(&mut output)?, body)?;
        cli_process::attach_usage(&mut answer, &mut output);
        Ok(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_read_from_one_id_per_line() {
        assert_eq!(
            parse_models(
                "opencode-go/claude-haiku-5-5\n\n  omniroute/ds-web/deepseek-v4-flash  \n"
            ),
            vec![
                "opencode-go/claude-haiku-5-5".to_owned(),
                "omniroute/ds-web/deepseek-v4-flash".to_owned(),
            ]
        );
    }

    #[test]
    fn provider_round_trips_and_needs_no_api_key() {
        use fashioncraft::assistant::Provider;
        assert_eq!(
            Provider::from_id("opencode-cli"),
            Some(Provider::OpenCodeCli)
        );
        assert!(Provider::OpenCodeCli.is_cli());
        assert!(!Provider::OpenCodeCli.needs_key());
    }

    #[test]
    fn screenshots_are_written_and_attached() {
        let dir = tempfile::tempdir().unwrap();
        let body = json!({"messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":"data:image/png;base64,QUJD"}}]}]});
        let (prompt, files) = input(dir.path(), &body).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].file_name().unwrap(), "view-1.png");
        assert!(!prompt.contains("QUJD"));
        assert!(prompt.contains("view-1.png"));
        assert_eq!(fs::read(&files[0]).unwrap(), b"ABC");
    }

    #[test]
    fn json_inside_text_events_is_normalized() {
        let mut file = tempfile::tempfile().unwrap();
        writeln!(
            file,
            "{}",
            json!({"type":"text","part":{"text":"```json\n{\"text\":\"\",\"tool\":\"set_fabric\",\"arguments\":{\"fabric\":\"denim\"}}\n```"}})
        )
        .unwrap();
        let parsed = result(&mut file).unwrap();
        assert_eq!(parsed["tool"], "set_fabric");
        assert_eq!(parsed["arguments"], "{\"fabric\":\"denim\"}");
    }

    #[test]
    fn plain_text_events_become_a_final_answer() {
        let mut file = tempfile::tempfile().unwrap();
        writeln!(
            file,
            "{}",
            json!({"type":"text","part":{"text":"Pronto, a saia foi modelada."}})
        )
        .unwrap();
        let parsed = result(&mut file).unwrap();
        assert_eq!(parsed["text"], "Pronto, a saia foi modelada.");
        assert_eq!(parsed["tool"], "");
    }

    #[test]
    fn error_events_reach_the_panel() {
        let mut file = tempfile::tempfile().unwrap();
        writeln!(
            file,
            "{}",
            json!({"type":"error","error":{"data":{"message":"Not signed in to OpenCode"}}})
        )
        .unwrap();
        assert!(
            result(&mut file)
                .unwrap_err()
                .to_string()
                .contains("Not signed in to OpenCode")
        );
    }
}
