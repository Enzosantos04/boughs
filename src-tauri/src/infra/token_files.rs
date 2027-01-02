//! Reads how many tokens were used in the conversations that the agents save on
//! the computer. Nothing else of them is kept. Every function here blocks.

use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
};

use chrono::{DateTime, Utc};
use memchr::memmem;
use serde::Deserialize;

use crate::{
    domain::{
        agent::AgentKind,
        tokens::{Response, Tokens},
    },
    infra::claude,
};

/// Claude Code puts this in place of the model in the messages it writes by itself.
const NO_MODEL: &str = "<synthetic>";

pub struct TokenFile {
    pub agent: AgentKind,
    /// Stays the same if the agent moves the file.
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
}

/// How far a file was read, and what the next lines need to know.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    /// In bytes.
    pub position: u64,
    pub conversation: String,
    pub folder: String,
    pub model: String,
}

/// Every conversation of the agents that say how many tokens they used.
pub fn list() -> Vec<TokenFile> {
    let codex = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".codex")));
    let mut files = Vec::new();
    if let Some(config) = claude::config_dir() {
        files.extend(claude_files(&config));
    }
    if let Some(home) = codex {
        files.extend(codex_files(&home));
    }
    files
}

/// `projects/<project>/<conversation>.jsonl`, and the subagents in a folder with
/// the name of the conversation.
fn claude_files(config: &Path) -> Vec<TokenFile> {
    let projects = fs::read_dir(config.join("projects")).into_iter().flatten();
    let mut files = Vec::new();
    for project in projects.flatten() {
        let project = project.path();
        find(&project, &mut |path, size| {
            let name = path.strip_prefix(&project).unwrap_or(&path);
            files.push(TokenFile {
                agent: AgentKind::Claude,
                name: name.to_string_lossy().into_owned(),
                path,
                size,
            });
        });
    }
    files
}

/// In folders by date. An archived conversation goes to another one.
fn codex_files(home: &Path) -> Vec<TokenFile> {
    let mut files = Vec::new();
    for folder in ["sessions", "archived_sessions"] {
        find(&home.join(folder), &mut |path, size| {
            let name = path.file_name().unwrap_or_default();
            files.push(TokenFile {
                agent: AgentKind::Codex,
                name: name.to_string_lossy().into_owned(),
                path,
                size,
            });
        });
    }
    files
}

/// Does not follow links, which could go in circles.
fn find(folder: &Path, found: &mut impl FnMut(PathBuf, u64)) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            find(&path, found);
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension == "jsonl")
            && let Ok(metadata) = entry.metadata()
        {
            found(path, metadata.len());
        }
    }
}

/// Goes on from where it was, up to the last complete line: the agent may be
/// writing the next one.
pub fn read(file: &TokenFile, progress: &mut Progress) -> io::Result<Vec<Response>> {
    if progress.position > file.size {
        // Not the same file anymore. What it repeats does not count twice.
        *progress = Progress::default();
    }
    if progress.position == 0 && file.agent == AgentKind::Claude {
        progress.conversation = claude_conversation(&file.name);
    }
    let mut source = File::open(&file.path)?;
    source.seek(SeekFrom::Start(progress.position))?;
    let mut source = BufReader::with_capacity(256 * 1024, source);
    let mut responses = Vec::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        let length = source.read_until(b'\n', &mut line)?;
        if line.last() != Some(&b'\n') {
            return Ok(responses);
        }
        progress.position += length as u64;
        responses.extend(match file.agent {
            AgentKind::Codex => codex_response(&line, &file.name, progress),
            _ => claude_response(&line, progress),
        });
    }
}

fn claude_conversation(name: &str) -> String {
    let first = name.split(['/', '\\']).next().unwrap_or(name);
    first.trim_end_matches(".jsonl").to_owned()
}

#[derive(Deserialize)]
struct ClaudeLine {
    r#type: String,
    timestamp: String,
    cwd: Option<String>,
    message: ClaudeMessage,
}

#[derive(Deserialize)]
struct ClaudeMessage {
    id: String,
    model: String,
    usage: ClaudeUsage,
}

#[derive(Deserialize)]
struct ClaudeUsage {
    input_tokens: Option<i64>,
    cache_creation_input_tokens: Option<i64>,
    cache_read_input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    cache_creation: Option<ClaudeCacheWrites>,
    speed: Option<String>,
}

#[derive(Deserialize)]
struct ClaudeCacheWrites {
    ephemeral_1h_input_tokens: Option<i64>,
}

/// A response takes a line for each of its parts, all with the same ID and usage.
fn claude_response(line: &[u8], progress: &mut Progress) -> Option<Response> {
    memmem::find(line, b"\"usage\"")?;
    let line: ClaudeLine = serde_json::from_slice(line).ok()?;
    let ClaudeMessage { id, model, usage } = line.message;
    if line.r#type != "assistant" || model == NO_MODEL {
        return None;
    }
    if progress.folder.is_empty() {
        progress.folder = line.cwd.unwrap_or_default();
    }
    progress.model.clone_from(&model);
    let writes = usage.cache_creation_input_tokens.unwrap_or(0);
    let cache_write_long = usage
        .cache_creation
        .and_then(|writes| writes.ephemeral_1h_input_tokens)
        .unwrap_or(0);
    Some(Response {
        id,
        at: time(&line.timestamp)?,
        model,
        is_fast: usage.speed.as_deref() == Some("fast"),
        tokens: Tokens {
            input: usage.input_tokens.unwrap_or(0),
            cache_write: (writes - cache_write_long).max(0),
            cache_write_long,
            cache_read: usage.cache_read_input_tokens.unwrap_or(0),
            output: usage.output_tokens.unwrap_or(0),
        },
    })
}

#[derive(Deserialize)]
struct CodexLine<Payload> {
    r#type: String,
    timestamp: String,
    payload: Payload,
}

#[derive(Deserialize)]
struct CodexStart {
    id: String,
    /// Of the conversation that started a subagent.
    session_id: Option<String>,
    cwd: String,
}

#[derive(Deserialize)]
struct CodexTurn {
    model: String,
}

#[derive(Deserialize)]
struct CodexCount {
    r#type: String,
    /// Missing when it only tells the limits of the account.
    info: Option<CodexInfo>,
}

#[derive(Deserialize)]
struct CodexInfo {
    total_token_usage: CodexUsage,
    last_token_usage: CodexUsage,
}

#[derive(Deserialize)]
struct CodexUsage {
    /// Includes the cache.
    input_tokens: i64,
    cached_input_tokens: Option<i64>,
    cache_write_input_tokens: Option<i64>,
    /// Includes the reasoning.
    output_tokens: i64,
}

/// Codex says the model at the start of each turn, and then counts the tokens.
fn codex_response(line: &[u8], file: &str, progress: &mut Progress) -> Option<Response> {
    let has = |words: &str| memmem::find(line, words.as_bytes()).is_some();
    if has("\"token_count\"") {
        let line: CodexLine<CodexCount> = serde_json::from_slice(line).ok()?;
        let CodexInfo {
            total_token_usage: total,
            last_token_usage: last,
        } = line
            .payload
            .info
            .filter(|_| line.payload.r#type == "token_count")?;
        let cache_read = last.cached_input_tokens.unwrap_or(0);
        let cache_write = last.cache_write_input_tokens.unwrap_or(0);
        return Some(Response {
            // Codex may repeat the last count, and then the total is the same.
            id: format!("{file}:{}", total.input_tokens + total.output_tokens),
            at: time(&line.timestamp)?,
            model: progress.model.clone(),
            is_fast: false,
            tokens: Tokens {
                input: (last.input_tokens - cache_read - cache_write).max(0),
                cache_write,
                cache_write_long: 0,
                cache_read,
                output: last.output_tokens,
            },
        });
    }
    if has("\"turn_context\"") {
        let line: CodexLine<CodexTurn> = serde_json::from_slice(line).ok()?;
        if line.r#type == "turn_context" {
            progress.model = line.payload.model;
        }
    } else if progress.conversation.is_empty() && has("\"session_meta\"") {
        // A copy of another conversation also has the start of that one, later.
        let line: CodexLine<CodexStart> = serde_json::from_slice(line).ok()?;
        if line.r#type == "session_meta" {
            let CodexStart {
                id,
                session_id,
                cwd,
            } = line.payload;
            progress.conversation = session_id.unwrap_or(id);
            progress.folder = cwd;
        }
    }
    None
}

fn time(text: &str) -> Option<DateTime<Utc>> {
    Some(DateTime::parse_from_rfc3339(text).ok()?.to_utc())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use serde_json::{Value, json};

    use super::*;

    fn write(path: &Path, lines: &[Value]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = File::options()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        for line in lines {
            writeln!(file, "{line}").unwrap();
        }
    }

    fn answer(id: &str, model: &str, output: u32) -> Value {
        json!({
            "type": "assistant", "timestamp": "2027-01-01T12:00:00.000Z", "cwd": "/code/app",
            "message": { "id": id, "model": model, "usage": {
                "input_tokens": 3, "cache_creation_input_tokens": 50, "output_tokens": output,
                "cache_read_input_tokens": 900, "speed": "standard",
                "cache_creation": { "ephemeral_1h_input_tokens": 40, "ephemeral_5m_input_tokens": 10 },
            }},
        })
    }

    #[test]
    fn reads_what_claude_code_saves() {
        let config = tempfile::TempDir::new().unwrap();
        let project = config.path().join("projects").join("-code-app");
        let main = project.join("abc.jsonl");
        write(
            &main,
            &[
                json!({ "type": "user", "message": { "content": "where is the \"usage\"?" } }),
                answer("m1", "claude-opus-5-6", 20),
                answer("m2", "<synthetic>", 0),
            ],
        );
        let helper = project.join("abc").join("subagents").join("agent-1.jsonl");
        write(&helper, &[answer("m3", "claude-haiku-5-5", 5)]);

        let mut files = claude_files(config.path());
        files.sort_by(|a, b| b.path.cmp(&a.path));
        let [of_main, of_helper] = &files[..] else {
            panic!("there should be two files");
        };
        let mut progress = Progress::default();
        let responses = read(of_main, &mut progress).unwrap();
        let [response] = &responses[..] else {
            panic!("there should be one response");
        };
        assert_eq!(response.id, "m1");
        assert_eq!(
            response.tokens,
            Tokens {
                input: 3,
                cache_write: 10,
                cache_write_long: 40,
                cache_read: 900,
                output: 20,
            }
        );
        assert_eq!(progress.conversation, "abc");
        assert_eq!(progress.folder, "/code/app");
        let mut of_subagent = Progress::default();
        assert_eq!(read(of_helper, &mut of_subagent).unwrap().len(), 1);
        assert_eq!(of_subagent.conversation, "abc");

        // Only what is new, and not the line that is still being written.
        write(&main, &[answer("m4", "claude-opus-5-6", 1)]);
        let complete = fs::metadata(&main).unwrap().len();
        File::options()
            .append(true)
            .open(&main)
            .unwrap()
            .write_all(b"{\"type\": \"assis")
            .unwrap();
        let ids: Vec<_> = read(of_main, &mut progress)
            .unwrap()
            .into_iter()
            .map(|response| response.id)
            .collect();
        assert_eq!(ids, ["m4"]);
        assert_eq!(progress.position, complete);
    }

    #[test]
    fn reads_what_codex_saves() {
        let home = tempfile::TempDir::new().unwrap();
        let line = |kind: &str, payload: Value| json!({ "timestamp": "2027-01-01T12:00:00Z", "type": kind, "payload": payload });
        let count = |total: u32| {
            line(
                "event_msg",
                json!({ "type": "token_count", "info": {
                    "total_token_usage": { "input_tokens": total, "output_tokens": 10 },
                    "last_token_usage": {
                        "input_tokens": 100, "cached_input_tokens": 70, "output_tokens": 10,
                    },
                }}),
            )
        };
        write(
            &home.path().join("sessions/2027/01/01/rollout-1.jsonl"),
            &[
                line(
                    "session_meta",
                    json!({ "id": "child", "session_id": "main", "cwd": "/code/app" }),
                ),
                line(
                    "session_meta",
                    json!({ "id": "main", "session_id": "main", "cwd": "/other" }),
                ),
                line("event_msg", json!({ "type": "token_count", "info": null })),
                line("turn_context", json!({ "model": "gpt-6-astra" })),
                count(100),
                count(100),
                line("turn_context", json!({ "model": "gpt-6-luna" })),
                count(200),
            ],
        );
        let files = codex_files(home.path());
        let mut progress = Progress::default();
        let responses = read(&files[0], &mut progress).unwrap();
        let found: Vec<_> = responses
            .iter()
            .map(|response| (response.id.as_str(), response.model.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                ("rollout-1.jsonl:110", "gpt-6-astra"),
                ("rollout-1.jsonl:110", "gpt-6-astra"),
                ("rollout-1.jsonl:210", "gpt-6-luna"),
            ]
        );
        assert_eq!(
            responses[0].tokens,
            Tokens {
                input: 30,
                cache_read: 70,
                output: 10,
                ..Tokens::default()
            }
        );
        assert_eq!(progress.conversation, "main");
        assert_eq!(progress.folder, "/code/app");
    }
}
