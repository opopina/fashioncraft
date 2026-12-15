//! Shared output contract and cancellable child-process wait for assistant CLIs.
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Child,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// Creates a temporary directory in [`fashioncraft::document::temp_dir`].
pub(super) fn tempdir() -> io::Result<tempfile::TempDir> {
    fashioncraft::document::tempdir()
}

/// Creates an anonymous temporary file in [`fashioncraft::document::temp_dir`].
pub(super) fn tempfile() -> io::Result<File> {
    fashioncraft::document::tempfile()
}

/// Sets the child CLI working directory and temporary-folder environment (`TMPDIR` on Unix,
/// `TEMP`/`TMP` on Windows) to `dir` so child processes never inherit a removed parent `TMPDIR`.
pub(super) fn isolate_temp(cmd: &mut std::process::Command, dir: &Path) {
    cmd.current_dir(dir);
    #[cfg(unix)]
    cmd.env("TMPDIR", dir);
    #[cfg(windows)]
    cmd.env("TEMP", dir).env("TMP", dir);
}

/// The reasoning effort FashionCraft asks of a small request (`reasoning_effort` in the body),
/// for the CLIs that take one. Low, medium or high only: anything else is not passed on.
pub(super) fn effort(body: &Value) -> Option<&str> {
    body["reasoning_effort"]
        .as_str()
        .filter(|e| ["low", "medium", "high"].contains(e))
}

/// The conversation as a CLI's prompt carries it: the request without FashionCraft's hints to
/// the CLI itself, which go on its command line.
pub(super) fn history(body: &Value) -> Value {
    let mut history = body.clone();
    if let Some(fields) = history.as_object_mut() {
        fields.remove("reasoning_effort");
    }
    history
}

/// The conversation as plain text for a CLI that keeps nothing between requests and caches
/// nothing (Antigravity, Codex): the system message, each tool on one line with its arguments,
/// then who said what and each call with its result, with superseded verbose read-only tool
/// payloads (`scene_summary`, `piece_detail`, `more_tools`, full `check_garment` details) from
/// older turns compacted while keeping the newest state per piece/scene and recent turns intact.
pub(super) fn transcript(history: &Value) -> String {
    fashioncraft::assistant::stateless_transcript(history)
}

/// The conversation for a CLI that caches what it was sent before (Claude Code): the tool list
/// as one text, then each message as a text of its own, in order. Sent as one block each, the
/// blocks of the last request come again unchanged at the start of the next, so the CLI's
/// prompt cache keeps them: one block that grows would never match. The system message is
/// left out: it goes as the CLI's own system prompt.
pub(super) fn transcript_blocks(history: &Value) -> (String, Vec<(String, Vec<Value>)>) {
    let tools = fashioncraft::assistant::transcript_tools_text(history)
        .trim_end()
        .to_owned();
    let mut blocks = Vec::new();
    for m in history["messages"].as_array().into_iter().flatten() {
        if m["role"] == "system" {
            continue;
        }
        let text = fashioncraft::assistant::format_transcript_message(m);
        let images: Vec<Value> = m["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["type"] == "image_url")
            .cloned()
            .collect();
        blocks.push((text, images));
    }
    (tools, blocks)
}

pub(super) fn schema() -> Value {
    json!({"type":"object","properties":{
            "text":{"type":"string"},"tool":{"type":"string"},"arguments":{"type":"string"}
        },"required":["text","tool","arguments"],"additionalProperties":false})
}

/// The names of the tools a request declares, in its order.
pub(super) fn tool_names(history: &Value) -> Vec<String> {
    history["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["function"]["name"].as_str())
        .map(str::to_owned)
        .collect()
}

/// [`schema`] for a CLI whose structured output takes enums (Codex, through OpenAI's
/// structured outputs): `tool` is one of the declared tools' names, or "" for a final answer,
/// so the reply can only name a tool FashionCraft has.
pub(super) fn schema_with_tools(names: &[String]) -> Value {
    let mut tools = vec![json!("")];
    tools.extend(names.iter().map(|n| json!(n)));
    json!({"type": "object", "properties": {
            "text": {"type": "string", "description": "What the person reads: the final answer, or a short note with a tool request."},
            "tool": {"type": "string", "enum": tools, "description": "The FashionCraft tool to run now, or \"\" for a final answer."},
            "arguments": {"type": "string", "description": "The tool's arguments as a JSON object encoded as a string; \"{}\" for a final answer."}
        }, "required": ["text", "tool", "arguments"], "additionalProperties": false})
}

/// Whether a final answer says FashionCraft's tools are out of reach ("No puedo acceder a las
/// herramientas", "I can't simulate"): a CLI model that took them for tools it lacks. Its
/// own log is then kept for diagnosis.
pub(super) fn claims_no_tools(text: &str) -> bool {
    let t = text.to_lowercase();
    const ABOUT: [&str; 6] = [
        "tool",
        "herramienta",
        "simul",
        "function",
        "función",
        "acceso",
    ];
    const CANNOT: [&str; 16] = [
        "can't",
        "cannot",
        "can not",
        "unable",
        "don't have",
        "do not have",
        "not available",
        "no access",
        "no puedo",
        "no tengo",
        "no dispongo",
        "no están disponibles",
        "no está disponible",
        "sin acceso",
        "not able",
        "no es posible",
    ];
    ABOUT.iter().any(|w| t.contains(w)) && CANNOT.iter().any(|w| t.contains(w))
}

/// A CLI's own event log for the conversation's log: at most about 40,000 characters, its
/// start and its end.
pub(super) fn log_excerpt(output: &mut File) -> String {
    let mut text = String::new();
    if output.rewind().is_err() || output.read_to_string(&mut text).is_err() {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= 40_000 {
        return text;
    }
    format!(
        "{}\n… ({} characters left out) …\n{}",
        chars[..20_000].iter().collect::<String>(),
        chars.len() - 40_000,
        chars[chars.len() - 20_000..].iter().collect::<String>()
    )
}

pub(super) fn find_executable(
    env_var: &str,
    names: &[&str],
    home_relatives: &[&str],
    fallbacks: &[&str],
) -> PathBuf {
    if let Some(path) = std::env::var_os(env_var)
        && !path.is_empty()
    {
        return path.into();
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return candidate;
                }
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        for rel in home_relatives {
            let candidate = home.join(rel);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    for path in fallbacks {
        if Path::new(path).is_file() {
            return path.into();
        }
    }
    names.first().copied().unwrap_or_default().into()
}

/// Extracts a JSON object from model text that may contain markdown code fences or surrounding prose.
pub(super) fn extract_json_object(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed)
        && value.is_object()
    {
        return Some(value);
    }
    let bytes = trimmed.as_bytes();
    let mut best: Option<Value> = None;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{'
            && let Some(end) = find_object_end(bytes, i)
            && let Ok(value) = serde_json::from_str::<Value>(&trimmed[i..=end])
            && value.is_object()
        {
            if value.get("tool").is_some() || value.get("text").is_some() || best.is_none() {
                best = Some(value);
            }
            i = end + 1;
            continue;
        }
        i += 1;
    }
    best
}

fn find_object_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate().skip(start) {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

/// Normalizes a CLI JSON reply into the strict `{text, tool, arguments}` shape expected by [`response`].
pub(super) fn normalize_reply(reply: &Value) -> io::Result<Value> {
    let obj = reply
        .as_object()
        .ok_or_else(|| io::Error::other("CLI reply is not a JSON object"))?;
    let has_text = obj.get("text").is_some_and(|v| !v.is_null());
    let has_tool = obj.get("tool").is_some_and(|v| !v.is_null());
    if !has_text && !has_tool {
        return Err(io::Error::other(
            "CLI reply is missing both 'text' and 'tool' fields",
        ));
    }
    let text = match obj.get("text") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(_) => return Err(io::Error::other("Invalid CLI response text")),
    };
    let tool = match obj.get("tool") {
        Some(Value::String(s)) => s.trim().to_owned(),
        Some(Value::Null) | None => String::new(),
        Some(_) => return Err(io::Error::other("Invalid CLI tool field")),
    };
    let arguments = match obj.get("arguments") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(_)) => obj["arguments"].to_string(),
        Some(Value::Null) | None => "{}".to_owned(),
        Some(_) => return Err(io::Error::other("Invalid CLI tool arguments")),
    };
    Ok(json!({"text": text, "tool": tool, "arguments": arguments}))
}

pub(super) fn response(reply: &Value, body: &Value) -> io::Result<Value> {
    let text = reply["text"]
        .as_str()
        .ok_or_else(|| io::Error::other("Missing CLI response text"))?;
    let tool = reply["tool"]
        .as_str()
        .ok_or_else(|| io::Error::other("Missing CLI tool field"))?;
    let mut message = json!({"role":"assistant","content":text});
    if !tool.is_empty() {
        let messages = body["messages"].as_array().map_or(&[][..], Vec::as_slice);
        let id = fashioncraft::assistant::next_tool_call_id(messages);
        message["tool_calls"] = json!([{"id":id,"type":"function",
                "function":{"name":tool,"arguments":reply["arguments"]}}]);
    }
    Ok(json!({"choices":[{"message":message}]}))
}

pub(super) fn wait(
    child: &mut Child,
    errors: &mut File,
    stop: &AtomicBool,
    name: &str,
) -> io::Result<()> {
    let start = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(600) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other(if stop.load(Ordering::Relaxed) {
                "Stopped."
            } else {
                "The CLI timed out."
            }));
        }
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                let offset = errors.metadata()?.len().saturating_sub(6000);
                errors.seek(SeekFrom::Start(offset))?;
                let mut tail = Vec::new();
                errors.read_to_end(&mut tail)?;
                return Err(io::Error::other(failure(
                    name,
                    &status.to_string(),
                    &String::from_utf8_lossy(&tail),
                )));
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(80));
    }

    Ok(())
}

/// Puts what a CLI reported about its usage into `answer`, in the form
/// `fashioncraft::assistant::usage_of` reads: OpenAI-style `usage` (prompt, completion and
/// cached tokens), `x_cost_usd` when the CLI states a cost, and `x_rate_limit` when it states
/// how much of the plan's limit is used. It reads every JSON value the CLI printed (one per
/// line, or one document) and takes only what is there:
/// - Claude Code's `result`: `usage` (input, output, cache read and cache write tokens) and
///   `total_cost_usd`;
/// - Codex's `turn.completed`: `usage` (input with cached, output), and `rate_limits` with
///   `used_percent` and `window_minutes` when an event carries them;
/// - Gemini CLI's `stats.models.*.tokens` (prompt, candidates, cached);
/// - any other `used_percent` (Antigravity's binary knows the field).
///
/// It also puts the model the CLI says answered in `model`, as the APIs' answers have it:
/// the `model` of Claude Code's `system` event or of an assistant message, or the models
/// Gemini CLI's stats name. A CLI that names none leaves it out.
pub(super) fn attach_usage(answer: &mut Value, output: &mut File) {
    let mut text = String::new();
    if output.rewind().is_err() || output.read_to_string(&mut text).is_err() {
        return;
    }
    let mut values: Vec<Value> = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .collect();
    if values.is_empty()
        && let Ok(v) = serde_json::from_str::<Value>(text.trim())
    {
        values.push(v);
    }
    let (mut input, mut cached, mut output_tokens, mut found) = (0u64, 0u64, 0u64, false);
    let mut cost = None;
    let mut limit: Option<(f64, String)> = None;
    let mut model: Option<String> = None;
    fn walk(v: &Value, f: &mut dyn FnMut(&serde_json::Map<String, Value>)) {
        match v {
            Value::Object(m) => {
                f(m);
                m.values().for_each(|x| walk(x, f));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, f)),
            _ => {}
        }
    }
    for value in &values {
        walk(value, &mut |m| {
            let n = |k: &str| m.get(k).and_then(Value::as_u64);
            if let (Some(i), Some(o)) = (n("input_tokens"), n("output_tokens")) {
                // Anthropic counts cache reads and writes apart from input; OpenAI's cached
                // tokens are part of it.
                let read = n("cache_read_input_tokens").unwrap_or(0);
                let write = n("cache_creation_input_tokens").unwrap_or(0);
                input = i + read + write;
                cached = read + n("cached_input_tokens").unwrap_or(0);
                output_tokens = o;
                found = true;
            }
            if let Some(Value::Object(tokens)) = m.get("tokens")
                && let (Some(i), Some(o)) = (
                    tokens.get("input").and_then(Value::as_u64),
                    tokens.get("output").and_then(Value::as_u64),
                )
            {
                let read = tokens
                    .get("cache")
                    .and_then(|c| c.get("read"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                (input, cached, output_tokens, found) = (i + read, read, o, true);
            }
            if m.get("type").and_then(Value::as_str) == Some("step-finish")
                && let Some(c) = m.get("cost").and_then(Value::as_f64)
            {
                cost = Some(c);
            }
            if m.get("type").and_then(Value::as_str) == Some("step-finish")
                && let Some(name) = m.get("modelID").and_then(Value::as_str)
                && !name.trim().is_empty()
            {
                model = Some(name.trim().to_owned());
            }
            if let Some(Value::Object(models)) = m.get("models") {
                let (mut i, mut c, mut o) = (0, 0, 0);
                for model in models.values() {
                    let t = &model["tokens"];
                    i += t["prompt"].as_u64().unwrap_or(0);
                    c += t["cached"].as_u64().unwrap_or(0);
                    o += t["candidates"].as_u64().unwrap_or(0);
                }
                if i + o > 0 {
                    (input, cached, output_tokens, found) = (i, c, o, true);
                    let mut names: Vec<&str> = models.keys().map(String::as_str).collect();
                    names.sort_unstable();
                    model = Some(names.join(", "));
                }
            }
            let speaks = m.get("role").and_then(Value::as_str) == Some("assistant")
                || matches!(
                    m.get("type").and_then(Value::as_str),
                    Some("system" | "message")
                );
            if speaks
                && let Some(name) = m.get("model").and_then(Value::as_str)
                && !name.trim().is_empty()
            {
                model = Some(name.trim().to_owned());
            }
            if let Some(c) = m.get("total_cost_usd").and_then(Value::as_f64) {
                cost = Some(c);
            }
            if let Some(used) = m.get("used_percent").and_then(Value::as_f64) {
                let window = m
                    .get("window_minutes")
                    .and_then(Value::as_f64)
                    .map(|w| {
                        if w >= 1440. {
                            format!(", {:.0}-day window", w / 1440.)
                        } else {
                            format!(", {:.0} h window", w / 60.)
                        }
                    })
                    .unwrap_or_default();
                if limit.as_ref().is_none_or(|(u, _)| used > *u) {
                    limit = Some((used, format!("plan limit{window}")));
                }
            }
        });
    }
    if found {
        answer["usage"] = json!({
            "prompt_tokens": input,
            "completion_tokens": output_tokens,
            "prompt_tokens_details": {"cached_tokens": cached},
        });
    }
    if let Some(c) = cost {
        answer["x_cost_usd"] = json!(c);
    }
    if let Some((used, what)) = limit {
        answer["x_rate_limit"] = json!({"used_percent": used, "what": what});
    }
    if let Some(model) = model
        && answer.get("model").is_none()
    {
        answer["model"] = json!(model);
    }
}

/// What a CLI that failed said, without its own chatter ("Reading prompt from stdin…", empty
/// lines): its last lines, at most about 600 characters. The login hint only when nothing
/// better came out.
pub(super) fn failure(name: &str, status: &str, stderr: &str) -> String {
    let noise = |line: &str| {
        let l = line.trim();
        l.is_empty()
            || l.starts_with("Reading prompt from stdin")
            || l.starts_with("Reading additional input from stdin")
            || l == "--------"
    };
    let lines: Vec<&str> = stderr.lines().filter(|l| !noise(l)).collect();
    let mut said = String::new();
    for line in lines.iter().rev().take(8).rev() {
        said.push_str(line.trim());
        said.push('\n');
    }
    let said = said.trim();
    let said: String = if said.chars().count() > 600 {
        let all: Vec<char> = said.chars().collect();
        format!("…{}", all[all.len() - 600..].iter().collect::<String>())
    } else {
        said.to_owned()
    };
    if said.is_empty() {
        format!("{name} exited with {status} and said nothing. Check the CLI login and connection.")
    } else {
        format!("{name} exited with {status}: {said}")
    }
}

/// The error messages in a CLI's JSON event stream (one JSON object per line), such as
/// Codex's `{"type":"error","message":…}` or `{"type":"turn.failed","error":{…}}`.
pub(super) fn json_errors(output: &mut File) -> Option<String> {
    output.rewind().ok()?;
    let mut text = String::new();
    output.read_to_string(&mut text).ok()?;
    let mut found: Vec<String> = Vec::new();
    for line in text.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        let kind = event["type"].as_str().unwrap_or_default();
        if !(kind.contains("error") || kind.contains("failed")) {
            continue;
        }
        let message = event["message"]
            .as_str()
            .or_else(|| event["error"]["message"].as_str())
            .or_else(|| event["error"].as_str());
        if let Some(m) = message
            && !found.iter().any(|f| f == m)
        {
            found.push(m.to_owned());
        }
    }
    (!found.is_empty()).then(|| found.join(" · "))
}

/// Two turns through a CLI stand-in, the second must carry the first: a short first job (one
/// tool call) and a long one (more steps than are sent whole). The stand-in saves every prompt
/// it is given and asks for a colour change until `rounds` prompts have come, then replies.
/// `cli_output` prints (or writes) `$answer` in the CLI's own form; `transport` runs the
/// stand-in as the real CLI would be.
#[cfg(all(test, unix))]
pub(super) fn check_two_turns(
    provider: fashioncraft::assistant::Provider,
    effort_option: Option<&str>,
    cli_output: &str,
    transport: &mut dyn FnMut(PathBuf) -> Box<dyn fashioncraft::assistant::Transport>,
) {
    use fashioncraft::agent::ToolResult;
    use fashioncraft::assistant::{Conversation, Settings};
    use std::os::unix::fs::PermissionsExt;
    for rounds in [1, 45] {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("cli");
        let script = format!(
            r#"#!/bin/sh
d=$(dirname "$0")
n=$(ls "$d" | grep -c '^prompt-')
cat > "$d/prompt-$n.txt"
printf '%s\n' "$@" > "$d/args-$n.txt"
if [ "$n" -ge {rounds} ]; then
  answer='{{"text":"Done: the shirt is red.","tool":"","arguments":"{{}}"}}'
else
  answer='{{"text":"","tool":"set_color","arguments":"{{\"rgb\":[200,0,0]}}"}}'
fi
{cli_output}
"#
        );
        std::fs::write(&exe, script).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o700)).unwrap();
        let settings = Settings {
            provider,
            model: String::new(),
            base_url: String::new(),
            api_key: String::new(),
            pause_every: 0,
        };
        let mut conversation = Conversation::new(provider);
        for text in ["Make the shirt red", "Now make it blue"] {
            conversation
                .turn(
                    &settings,
                    text,
                    transport(exe.clone()).as_mut(),
                    &mut |_, _| ToolResult::text("Coloured it red: rgb(200, 0, 0)"),
                    &mut |_| {},
                    &|| false,
                )
                .unwrap();
        }
        // A small request: low effort for the first steps, on the command line, never in
        // the prompt.
        let args =
            |n: usize| std::fs::read_to_string(dir.path().join(format!("args-{n}.txt"))).unwrap();
        if let Some(option) = effort_option {
            assert!(args(0).contains(option), "{provider:?}: {}", args(0));
            if rounds > fashioncraft::assistant::LIGHT_ROUNDS {
                assert!(!args(rounds).contains(option));
            }
        }
        assert!(
            !std::fs::read_to_string(dir.path().join("prompt-0.txt"))
                .unwrap()
                .contains("reasoning_effort")
        );
        // Turn 1 took `rounds` tool calls and a reply; the last prompt is turn 2's.
        let prompts = std::fs::read_dir(dir.path())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .is_ok_and(|e| e.file_name().to_string_lossy().starts_with("prompt-"))
            })
            .count();
        assert_eq!(prompts, rounds + 2);
        let second =
            std::fs::read_to_string(dir.path().join(format!("prompt-{}.txt", rounds + 1))).unwrap();
        for carried in [
            "Make the shirt red",
            "Coloured it red",
            "Done: the shirt is red.",
            "Now make it blue",
        ] {
            assert!(
                second.contains(carried),
                "{provider:?}, {rounds} steps: turn 2 lacks {carried:?}"
            );
        }
    }
}

#[cfg(test)]
mod failure_tests {
    use super::*;

    #[test]
    fn a_transcript_says_the_same_in_fewer_words() {
        let body = json!({
            "model": "",
            "tools": [{"type": "function", "function": {"name": "draft_garment",
                "description": "Draft a garment.",
                "parameters": {"type": "object", "required": ["kind"], "properties": {
                    "kind": {"type": "string", "enum": ["shirt", "dress"]},
                    "from_avatar": {"type": "boolean", "description": "To the avatar's measurements"}}}}}],
            "messages": [
                {"role": "system", "content": "You are FashionCraft's assistant."},
                {"role": "user", "content": "make a dress"},
                {"role": "assistant", "content": "", "tool_calls": [{"id": "fc_1", "type": "function",
                    "function": {"name": "draft_garment", "arguments": "{\"kind\":\"dress\"}"}}]},
                {"role": "tool", "tool_call_id": "fc_1", "content": "Drafted a dress"},
                {"role": "assistant", "content": "Done."}
            ]
        });
        let text = transcript(&body);
        assert!(text.starts_with("SYSTEM\nYou are FashionCraft's assistant."));
        assert!(text.contains(
            "- draft_garment(from_avatar?: boolean (To the avatar's measurements), kind: shirt|dress): Draft a garment."
        ));
        assert!(text.contains(
            "PERSON: make a dress\nCALL draft_garment {\"kind\":\"dress\"}\nRESULT: Drafted a dress\nASSISTANT: Done.\n"
        ));
        assert!(text.len() < body.to_string().len());
    }

    #[test]
    fn nested_arguments_show_their_fields_and_codex_can_only_name_real_tools() {
        let body = json!({"tools": [{"type": "function", "function": {"name": "sew",
            "description": "Sew segments.",
            "parameters": {"type": "object", "required": ["a"], "properties": {
                "a": {"type": "array", "items": {"type": "object", "required": ["piece", "segment"],
                    "properties": {"piece": {"type": "string"}, "segment": {"type": "string"},
                        "from_cm": {"type": "number"}}}},
                "ease": {"type": "boolean"}}}}}],
            "messages": [{"role": "user", "content": "sew them"}]});
        let text = transcript(&body);
        assert!(
            text.contains(
                "- sew(a: array of {from_cm?: number, piece: string, segment: string}, ease?: boolean): Sew segments."
            ),
            "{text}"
        );
        let names = tool_names(&body);
        assert_eq!(names, ["sew"]);
        let schema = schema_with_tools(&names);
        assert_eq!(schema["properties"]["tool"]["enum"], json!(["", "sew"]));
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["required"], json!(["text", "tool", "arguments"]));
    }

    #[test]
    fn a_reply_that_says_the_tools_are_out_of_reach_is_recognised() {
        assert!(claims_no_tools(
            "No puedo acceder a las herramientas de FashionCraft en este turno."
        ));
        assert!(claims_no_tools("Lo siento, no puedo simular la prenda."));
        assert!(claims_no_tools(
            "I don't have access to FashionCraft's tools here."
        ));
        assert!(claims_no_tools("I cannot simulate the garment."));
        assert!(!claims_no_tools("Done: the shirt is red."));
        assert!(!claims_no_tools("Listo: simulé el vestido y cae bien."));
    }

    #[test]
    fn what_each_cli_reports_of_its_usage_is_read() {
        use std::io::Write;
        let read = |lines: &[&str]| {
            let mut f = tempfile::tempfile().unwrap();
            for l in lines {
                writeln!(f, "{l}").unwrap();
            }
            let mut answer = json!({"choices": []});
            attach_usage(&mut answer, &mut f);
            answer
        };
        // Claude Code's result.
        let a = read(&[
            r#"{"type":"system","subtype":"init","model":"claude-opus-5-5","tools":[]}"#,
            r#"{"type":"result","total_cost_usd":0.042,"usage":{"input_tokens":100,"cache_read_input_tokens":900,"output_tokens":50}}"#,
        ]);
        assert_eq!(a["model"], "claude-opus-5-5");
        assert_eq!(a["usage"]["prompt_tokens"], 1000);
        assert_eq!(a["usage"]["prompt_tokens_details"]["cached_tokens"], 900);
        assert_eq!(a["x_cost_usd"], 0.042);
        // Codex's turn and its plan limit.
        let a = read(&[
            r#"{"type":"turn.completed","usage":{"input_tokens":1200,"cached_input_tokens":1000,"output_tokens":80}}"#,
            r#"{"type":"token_count","rate_limits":{"primary":{"used_percent":37.5,"window_minutes":300},"secondary":{"used_percent":12.0,"window_minutes":10080}}}"#,
        ]);
        assert_eq!(a["usage"]["prompt_tokens"], 1200);
        assert_eq!(a["x_rate_limit"]["used_percent"], 37.5);
        assert_eq!(a["x_rate_limit"]["what"], "plan limit, 5 h window");
        // Codex's events name no model: none is made up.
        assert!(a.get("model").is_none());
        // Gemini CLI's stats.
        let a = read(&[
            r#"{"response":"…","stats":{"models":{"gemini-x":{"tokens":{"prompt":700,"candidates":30,"cached":200}}}}}"#,
        ]);
        assert_eq!(a["usage"]["completion_tokens"], 30);
        assert_eq!(a["model"], "gemini-x");
        assert!(a.get("x_rate_limit").is_none());
    }

    #[test]
    fn a_failed_cli_says_what_it_said_not_its_chatter() {
        let said = failure(
            "Codex",
            "exit status: 1",
            "Reading prompt from stdin...\n\nERROR: stream disconnected: request too large\n",
        );
        assert_eq!(
            said,
            "Codex exited with exit status: 1: ERROR: stream disconnected: request too large"
        );
        assert!(
            failure("Codex", "exit status: 1", "Reading prompt from stdin...\n").contains("login")
        );
        let mut out = tempfile::tempfile().unwrap();
        use std::io::Write;
        writeln!(out, r#"{{"type":"thread.started"}}"#).unwrap();
        writeln!(
            out,
            r#"{{"type":"error","message":"context window exceeded"}}"#
        )
        .unwrap();
        writeln!(
            out,
            r#"{{"type":"turn.failed","error":{{"message":"context window exceeded"}}}}"#
        )
        .unwrap();
        assert_eq!(
            json_errors(&mut out).as_deref(),
            Some("context window exceeded")
        );
    }

    #[test]
    fn stateless_transcript_compacts_superseded_reads_while_blocks_stay_stable() {
        let scene_v1 = json!({
            "rev": "v1-old",
            "pieces": (0..6).map(|i| json!({"id": format!("p{i}"), "size_cm": [40.0, 60.0], "segments": ["a","b","c","d","e","f"]})).collect::<Vec<_>>(),
            "seams": [{"id": "s1", "closed": true}]
        })
        .to_string();
        let scene_v2 = json!({
            "rev": "v2-latest",
            "pieces": (0..6).map(|i| json!({"id": format!("p{i}"), "size_cm": [40.0, 60.0], "segments": ["a","b","c","d","e","f"]})).collect::<Vec<_>>(),
            "seams": [{"id": "s1", "closed": true}]
        })
        .to_string();
        let detail_v1 = json!({
            "id": "front",
            "rev": "detail-v1-old",
            "points": (0..12).map(|i| json!({"index": i, "at_cm": [i, i]})).collect::<Vec<_>>(),
            "segments": (0..12).map(|i| json!({"id": format!("e{i}"), "length_cm": 10.0})).collect::<Vec<_>>(),
        })
        .to_string();
        let detail_v2 = json!({
            "id": "front",
            "rev": "detail-v2-latest",
            "points": (0..12).map(|i| json!({"index": i, "at_cm": [i, i]})).collect::<Vec<_>>(),
            "segments": (0..12).map(|i| json!({"id": format!("e{i}"), "length_cm": 10.0})).collect::<Vec<_>>(),
        })
        .to_string();
        let body = json!({
            "messages": [
                {"role": "user", "content": "Inspect and refine."},
                {"role": "assistant", "content": "", "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "scene_summary", "arguments": "{}"}}]},
                {"role": "tool", "tool_call_id": "c1", "content": scene_v1},
                {"role": "assistant", "content": "", "tool_calls": [{"id": "c2", "type": "function", "function": {"name": "piece_detail", "arguments": "{\"piece\":\"front\"}"}}]},
                {"role": "tool", "tool_call_id": "c2", "content": detail_v1},
                {"role": "assistant", "content": "", "tool_calls": [{"id": "c3", "type": "function", "function": {"name": "scene_summary", "arguments": "{}"}}]},
                {"role": "tool", "tool_call_id": "c3", "content": scene_v2},
                {"role": "assistant", "content": "", "tool_calls": [{"id": "c4", "type": "function", "function": {"name": "piece_detail", "arguments": "{\"piece\":\"front\"}"}}]},
                {"role": "tool", "tool_call_id": "c4", "content": detail_v2},
            ]
        });
        let text = transcript(&body);
        assert!(!text.contains("v1-old"), "{text}");
        assert!(!text.contains("detail-v1-old"), "{text}");
        assert!(text.contains("v2-latest"), "{text}");
        assert!(text.contains("detail-v2-latest"), "{text}");

        // Prompt-cached CLIs (`transcript_blocks`) keep earlier blocks byte-identical.
        let (_, blocks) = transcript_blocks(&body);
        assert!(blocks.iter().any(|(t, _)| t.contains("v1-old")));
        assert!(blocks.iter().any(|(t, _)| t.contains("detail-v1-old")));
    }
}
