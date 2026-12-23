use serde::Serialize;
use serde_json::Value;
use std::io::{self, BufRead};

#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Harness {
    Claude,
    Codex,
    Omp,
}

#[derive(Serialize)]
pub struct Event<'a> {
    pub harness: Harness,
    pub line: usize,
    pub timestamp: &'a str,
    pub kind: &'a str,
    pub call_id: &'a str,
    pub text: String,
    pub raw: &'a Value,
}

#[derive(Default)]
pub struct Stats {
    pub harness: &'static str,
    pub records: usize,
    pub messages: usize,
    pub calls: usize,
    pub results: usize,
}

fn string(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn detect(row: &Value) -> Option<Harness> {
    match string(&row["type"]) {
        "session_meta" | "response_item" | "event_msg" | "turn_context" => Some(Harness::Codex),
        "session" | "message" if row.get("role").is_none() => Some(Harness::Omp),
        "user"
        | "assistant"
        | "file-history-snapshot"
        | "queue-operation"
        | "progress"
        | "system" => Some(Harness::Claude),
        "message" | "function_call" | "function_call_output" => Some(Harness::Codex),
        _ if row.get("sessionId").is_some() => Some(Harness::Claude),
        _ if row.get("git").is_some() && row.get("instructions").is_some() => Some(Harness::Codex),
        _ => None,
    }
}

fn render(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Array(items) => items
            .iter()
            .map(|item| render(item.get("text").unwrap_or(item)))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => v.to_string(),
    }
}

pub fn inspect(
    input: impl BufRead,
    mut harness: Option<Harness>,
    mut emit: impl FnMut(Event<'_>) -> io::Result<()>,
) -> io::Result<Stats> {
    let mut stats = Stats::default();
    for (index, line) in input.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let number = index + 1;
        let invalid = |reason: &str| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line {number}: {reason}"),
            )
        };
        let row: Value = serde_json::from_str(&line).map_err(|e| invalid(&e.to_string()))?;
        if !row.is_object() {
            return Err(invalid("expected a JSON object"));
        }
        let source = harness
            .or_else(|| detect(&row))
            .ok_or_else(|| invalid("unknown session format; specify --harness"))?;
        harness = Some(source);
        stats.harness = match source {
            Harness::Claude => "claude",
            Harness::Codex => "codex",
            Harness::Omp => "omp",
        };
        stats.records += 1;
        let record_type = string(&row["type"]);
        let item = match (source, record_type) {
            (Harness::Codex, "response_item") => &row["payload"],
            (Harness::Claude, "user" | "assistant") | (Harness::Omp, "message") => &row["message"],
            _ => &row,
        };
        let role = string(&item["role"]);
        let mut counted = false;
        let mut send = |kind: &str, id: &str, text: String| {
            match kind {
                "tool_call" => stats.calls += 1,
                "tool_result" => stats.results += 1,
                "user" | "assistant" | "developer" | "system" if !counted => {
                    stats.messages += 1;
                    counted = true;
                }
                _ => (),
            }
            emit(Event {
                harness: source,
                line: number,
                timestamp: string(&row["timestamp"]),
                kind,
                call_id: id,
                text,
                raw: &row,
            })
        };
        if role == "toolResult" {
            send(
                "tool_result",
                string(&item["toolCallId"]),
                render(&item["content"]),
            )?;
            continue;
        }
        let blocks = item["content"]
            .as_array()
            .filter(|a| !role.is_empty() && !a.is_empty());
        for block in blocks
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(item))
        {
            match string(&block["type"]) {
                "tool_use" | "toolCall" | "function_call" | "custom_tool_call" => {
                    let id = block.get("call_id").unwrap_or(&block["id"]);
                    let args = block.get("arguments").unwrap_or(&block["input"]);
                    send(
                        "tool_call",
                        string(id),
                        format!("{} {}", string(&block["name"]), render(args)),
                    )?;
                }
                "tool_result" => send(
                    "tool_result",
                    string(&block["tool_use_id"]),
                    render(&block["content"]),
                )?,
                "function_call_output" | "custom_tool_call_output" => send(
                    "tool_result",
                    string(&block["call_id"]),
                    render(&block["output"]),
                )?,
                "text" | "input_text" | "output_text" if !role.is_empty() => {
                    send(role, "", render(&block["text"]))?
                }
                _ if !role.is_empty() && blocks.is_none() => {
                    send(role, "", render(&item["content"]))?
                }
                _ => send("other", "", string(&block["type"]).to_owned())?,
            }
        }
    }
    if stats.records == 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "empty session"));
    }
    Ok(stats)
}
