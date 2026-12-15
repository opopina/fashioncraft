//! Saved Assistant conversations: one versioned JSON file per conversation in
//! `session/assistant-conversations/`, plus a small `index.json` with the summaries the History
//! list shows. The provider-native messages are kept exactly as the conversation holds them so
//! the next turn can continue with the same context.
use super::{Entry, Totals};
use fashioncraft::assistant::Limit;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub(super) const VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct StoredConversation {
    pub version: u32,
    pub id: String,
    pub title: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub provider: String,
    pub messages: Vec<Value>,
    pub entries: Vec<StoredEntry>,
    pub usage: StoredUsage,
    pub last_model: String,
    pub log_file: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct HistoryItem {
    pub id: String,
    pub title: String,
    pub updated_at: u64,
    pub provider: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct StoredUsage {
    input: u64,
    cached: u64,
    output: u64,
    cost: f64,
    priced: bool,
    limit: Option<StoredLimit>,
    context: Option<(u64, u64)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredLimit {
    used_percent: f64,
    what: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum StoredEntry {
    You {
        text: String,
    },
    Attached {
        names: Vec<String>,
    },
    About {
        names: Vec<String>,
    },
    Model {
        text: String,
    },
    Tool {
        name: String,
        detail: String,
        arguments: Value,
        outcome: Option<(bool, String)>,
        seconds: Option<f32>,
        names: Vec<(String, String)>,
    },
    Notice {
        text: String,
    },
    Problem {
        text: String,
    },
    Paused {
        steps: usize,
    },
    LongJob {
        steps: usize,
        minutes: f64,
        unsimulated: usize,
        answered: bool,
    },
}

impl StoredUsage {
    pub(super) fn from_totals(totals: &Totals) -> Self {
        Self {
            input: totals.input,
            cached: totals.cached,
            output: totals.output,
            cost: totals.cost,
            priced: totals.priced,
            limit: totals.limit.as_ref().map(|limit| StoredLimit {
                used_percent: limit.used_percent,
                what: limit.what.clone(),
            }),
            context: totals.context,
        }
    }

    pub(super) fn to_totals(&self) -> Totals {
        Totals {
            input: self.input,
            cached: self.cached,
            output: self.output,
            cost: self.cost,
            priced: self.priced,
            limit: self.limit.as_ref().map(|limit| Limit {
                used_percent: limit.used_percent,
                what: limit.what.clone(),
            }),
            context: self.context,
        }
    }
}

pub(super) fn from_entries(entries: &[Entry]) -> Vec<StoredEntry> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::You(text) => Some(StoredEntry::You { text: text.clone() }),
            Entry::Attached(names) => Some(StoredEntry::Attached {
                names: names.clone(),
            }),
            Entry::About(names) => Some(StoredEntry::About {
                names: names.clone(),
            }),
            Entry::Model(text) => Some(StoredEntry::Model { text: text.clone() }),
            Entry::Tool {
                name,
                detail,
                arguments,
                outcome,
                seconds,
                names,
                ..
            } => Some(StoredEntry::Tool {
                name: name.clone(),
                detail: detail.clone(),
                arguments: arguments.clone(),
                outcome: outcome.clone(),
                seconds: *seconds,
                names: names.clone(),
            }),
            Entry::Notice(text) => Some(StoredEntry::Notice { text: text.clone() }),
            Entry::Problem(text) => Some(StoredEntry::Problem { text: text.clone() }),
            Entry::Paused(steps) => Some(StoredEntry::Paused { steps: *steps }),
            Entry::LongJob {
                steps,
                minutes,
                unsimulated,
                answered,
            } => Some(StoredEntry::LongJob {
                steps: *steps,
                minutes: *minutes,
                unsimulated: *unsimulated,
                answered: *answered,
            }),
            // A prompt waiting for an answer only exists while a turn runs, which is never a
            // stable point to save at.
            Entry::Asked { .. } => None,
        })
        .collect()
}

pub(super) fn to_entries(entries: &[StoredEntry]) -> Vec<Entry> {
    entries
        .iter()
        .map(|entry| match entry {
            StoredEntry::You { text } => Entry::You(text.clone()),
            StoredEntry::Attached { names } => Entry::Attached(names.clone()),
            StoredEntry::About { names } => Entry::About(names.clone()),
            StoredEntry::Model { text } => Entry::Model(text.clone()),
            StoredEntry::Tool {
                name,
                detail,
                arguments,
                outcome,
                seconds,
                names,
            } => Entry::Tool {
                name: name.clone(),
                detail: detail.clone(),
                arguments: arguments.clone(),
                outcome: outcome.clone(),
                pictures: Vec::new(),
                started: Instant::now(),
                seconds: *seconds,
                names: names.clone(),
            },
            StoredEntry::Notice { text } => Entry::Notice(text.clone()),
            StoredEntry::Problem { text } => Entry::Problem(text.clone()),
            StoredEntry::Paused { steps } => Entry::Paused(*steps),
            StoredEntry::LongJob {
                steps,
                minutes,
                unsimulated,
                answered,
            } => Entry::LongJob {
                steps: *steps,
                minutes: *minutes,
                unsimulated: *unsimulated,
                answered: *answered,
            },
        })
        .collect()
}

/// The title shown in the History list: the first message the person sent, on one line, at
/// most 80 characters. Empty when the conversation has no message of the person's yet.
pub(super) fn title_from_entries(entries: &[Entry]) -> String {
    let Some(text) = entries.iter().find_map(|entry| match entry {
        Entry::You(text) => Some(text.as_str()),
        _ => None,
    }) else {
        return String::new();
    };
    let mut title = String::new();
    for word in text.split_whitespace() {
        if !title.is_empty() {
            title.push(' ');
        }
        title.push_str(word);
        if title.chars().count() >= 80 {
            break;
        }
    }
    if title.chars().count() > 80 {
        title = title.chars().take(79).collect::<String>() + "…";
    }
    title
}

pub(super) fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(super) fn new_id() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("conversation-{millis}")
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn dir(output: &Path) -> PathBuf {
    output.join("assistant-conversations")
}

fn file(output: &Path, id: &str) -> PathBuf {
    dir(output).join(format!("{id}.json"))
}

fn index_path(output: &Path) -> PathBuf {
    dir(output).join("index.json")
}

fn read_index(output: &Path) -> Option<Vec<HistoryItem>> {
    fs::read_to_string(index_path(output))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
}

fn write_index(output: &Path, items: &[HistoryItem]) -> Result<(), String> {
    let dir = dir(output);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string(items).map_err(|e| e.to_string())?;
    fs::write(index_path(output), text).map_err(|e| e.to_string())
}

/// Saved conversations, newest first. Reads the small index; if it is missing or corrupt, rebuilds
/// it from the conversation files so older saved chats are not lost.
pub(super) fn list(output: &Path) -> Vec<HistoryItem> {
    let mut items = read_index(output).unwrap_or_default();
    items.retain(|item| valid_id(&item.id) && file(output, &item.id).is_file());
    if items.is_empty()
        && let Ok(entries) = fs::read_dir(dir(output))
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json")
                || path.file_name().and_then(|n| n.to_str()) == Some("index.json")
            {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(stored) = serde_json::from_str::<StoredConversation>(&text) else {
                continue;
            };
            if stored.version != VERSION || !valid_id(&stored.id) {
                continue;
            }
            items.push(HistoryItem {
                id: stored.id,
                title: stored.title,
                updated_at: stored.updated_at,
                provider: stored.provider,
            });
        }
        let _ = write_index(output, &items);
    }
    items.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
    items
}

pub(super) fn save(output: &Path, stored: &StoredConversation) -> Result<(), String> {
    if !valid_id(&stored.id) {
        return Err("invalid conversation id".into());
    }
    fs::create_dir_all(dir(output)).map_err(|e| e.to_string())?;
    let text = serde_json::to_string(stored).map_err(|e| e.to_string())?;
    fs::write(file(output, &stored.id), text).map_err(|e| e.to_string())?;
    let mut items = list(output);
    items.retain(|item| item.id != stored.id);
    items.push(HistoryItem {
        id: stored.id.clone(),
        title: stored.title.clone(),
        updated_at: stored.updated_at,
        provider: stored.provider.clone(),
    });
    items.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
    write_index(output, &items)
}

pub(super) fn load(output: &Path, id: &str) -> Result<StoredConversation, String> {
    if !valid_id(id) {
        return Err("invalid conversation id".into());
    }
    let text = fs::read_to_string(file(output, id)).map_err(|e| e.to_string())?;
    let stored: StoredConversation = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if stored.version != VERSION {
        return Err(format!(
            "unsupported conversation version {}",
            stored.version
        ));
    }
    Ok(stored)
}

pub(super) fn delete(output: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("invalid conversation id".into());
    }
    let _ = fs::remove_file(file(output, id));
    let mut items = list(output);
    items.retain(|item| item.id != id);
    write_index(output, &items)
}

/// A saved time as `YYYY-MM-DD HH:MM` in UTC, for the History list.
pub(super) fn format_time(unix: u64) -> String {
    let secs = unix as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        rem / 3_600,
        (rem % 3_600) / 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str, title: &str, updated_at: u64) -> StoredConversation {
        StoredConversation {
            version: VERSION,
            id: id.to_owned(),
            title: title.to_owned(),
            created_at: updated_at,
            updated_at,
            provider: "anthropic".into(),
            messages: vec![serde_json::json!({"role":"user","content":"hi"})],
            entries: vec![StoredEntry::You { text: "hi".into() }],
            usage: StoredUsage::default(),
            last_model: "claude-opus-5-5".into(),
            log_file: None,
        }
    }

    #[test]
    fn saves_lists_loads_and_deletes_conversations() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), &sample("conversation-1", "first", 10)).unwrap();
        save(dir.path(), &sample("conversation-2", "second", 20)).unwrap();
        let items = list(dir.path());
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "conversation-2");
        let loaded = load(dir.path(), "conversation-1").unwrap();
        assert_eq!(loaded.messages.len(), 1);
        assert_eq!(loaded.title, "first");
        delete(dir.path(), "conversation-2").unwrap();
        let items = list(dir.path());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "conversation-1");
        assert!(load(dir.path(), "conversation-2").is_err());
    }

    #[test]
    fn a_corrupt_index_is_rebuilt_from_the_conversation_files() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), &sample("conversation-1", "first", 10)).unwrap();
        fs::write(
            dir.path().join("assistant-conversations/index.json"),
            "not json",
        )
        .unwrap();
        let items = list(dir.path());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "first");
    }

    #[test]
    fn entries_round_trip_without_screenshot_textures() {
        let entries = vec![
            Entry::You("make a skirt".into()),
            Entry::Tool {
                name: "simulate".into(),
                detail: "simulate".into(),
                arguments: serde_json::json!({"seconds": 2}),
                outcome: Some((false, "ok".into())),
                pictures: Vec::new(),
                started: Instant::now(),
                seconds: Some(1.5),
                names: Vec::new(),
            },
            Entry::Notice("restored".into()),
        ];
        let stored = from_entries(&entries);
        let back = to_entries(&stored);
        assert_eq!(back.len(), 3);
        assert!(
            matches!(&back[1], Entry::Tool { name, seconds: Some(1.5), outcome: Some((false, text)), .. } if name == "simulate" && text == "ok")
        );
        assert_eq!(title_from_entries(&entries), "make a skirt");
    }
}
