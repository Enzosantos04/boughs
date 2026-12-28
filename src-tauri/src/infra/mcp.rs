//! The part of the Model Context Protocol that Claude Code needs to use the
//! tools of Boughs. Each message has its own HTTP request, without a session.

use serde_json::{Value, json};

use crate::domain::orchestration::{ToolAccess, ToolCall};

/// Claude Code puts it in the name of the tools.
pub const SERVER: &str = "boughs";
const PROTOCOL: &str = "2025-11-25";
const METHOD_NOT_FOUND: i32 = -32601;

/// For a session that can start others. Claude Code cuts it at 4096 characters.
const INSTRUCTIONS: &str = "\
Boughs runs Claude Code sessions side by side. With these tools you can start other sessions, \
follow them and join their work. Use them when you are asked to split work into sessions or to \
run agents or subagents in parallel, instead of subagents of your own, which the user cannot \
open. Do not use them on your own initiative.

- Each session you start has its own git worktree and branch, which start from the last commit of your \
branch. Commit first whatever they need. They do not see this conversation, so each prompt must \
have everything: the goal, the relevant files, the limits and how to check the result.
- Split the work so that two sessions do not change the same files. Start the independent ones \
together, up to about 4 at once unless the user gives a number, and the rest as those finish.
- Then end your turn. Never wait in a loop, sleep or check again and again: Boughs wakes you \
with a message when a session finishes, asks you something, fails, stops or waits for the user.
- When one reports that it succeeded, review its branch and call merge_session, which merges it \
into your branch. If there are conflicts, nothing is merged: ask the session to merge your branch \
into its own and resolve them.
- Sessions stay open after that, for the user to look at. Call close_session only when the user \
asks to close them. When all have finished, say that they can ask you that.
- Start a new session for each new piece of work, even if others have finished. send_message is \
only to go on with what that session was doing.
- Your folder may be the one of the user, with changes of theirs. If those hold up a merge, ask \
the user: never commit, stash or discard what is not yours.
- When one asks you something, answer with send_message if the answer follows from the task or \
from what the user said. Otherwise, ask the user first.
- Only the user can allow what a session asks permission for, and Boughs already told them. Go \
on with other work. If it holds up the task, deny_permission with what to do instead.
- One that stopped without a report may not have finished: read it, and send it a message or \
tell the user. If work of its own still runs in the background, it goes on by itself after that.
- When some work depends on other, plan it with create_task and depends_on. Merge a task before \
you start one that depends on it, because new sessions start from your branch.
- When all have finished, tell the user the result of each one and what is left. The user \
reviews your branch. Never merge it into another one for them.";

/// For a session that can only talk to the one that started it.
const CHILD_INSTRUCTIONS: &str = "\
Another session started this one and waits for its result. When your work ends, call report_done. \
If you need a decision, call ask_orchestrator.";

pub enum Message {
    Call {
        id: Value,
        call: ToolCall,
    },
    /// Already has its answer.
    Answered(Value),
    /// Takes no answer.
    Notification,
}

/// `None` if it is not a message of the protocol.
pub fn read(body: &[u8], access: &ToolAccess) -> Option<Message> {
    let mut message: Value = serde_json::from_slice(body).ok()?;
    let method = message.get("method")?.as_str()?.to_string();
    let Some(id) = message.get("id").cloned() else {
        return Some(Message::Notification);
    };
    let result = match method.as_str() {
        "initialize" => json!({
            "protocolVersion": PROTOCOL,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": SERVER, "version": env!("CARGO_PKG_VERSION") },
            "instructions": if access.starts_others { INSTRUCTIONS } else { CHILD_INSTRUCTIONS },
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools(access) }),
        "tools/call" => {
            let params = &mut message["params"];
            let arguments = match params["arguments"].take() {
                Value::Null => json!({}),
                arguments => arguments,
            };
            let name = params["name"].as_str().unwrap_or_default();
            if !access.includes(name) {
                let error = format!("This session does not have the tool `{name}`.");
                return Some(Message::Answered(answer(&id, Err(error))));
            }
            let call = json!({ "name": name, "arguments": arguments });
            return Some(match serde_json::from_value(call) {
                Ok(call) => Message::Call { id, call },
                Err(error) => Message::Answered(answer(&id, Err(error.to_string()))),
            });
        }
        _ => {
            let error = json!({ "code": METHOD_NOT_FOUND, "message": "Method not found" });
            return Some(Message::Answered(
                json!({ "jsonrpc": "2.0", "id": id, "error": error }),
            ));
        }
    };
    Some(Message::Answered(
        json!({ "jsonrpc": "2.0", "id": id, "result": result }),
    ))
}

/// The answer to a call. An error goes as text too, for the agent to read.
pub fn answer(id: &Value, result: Result<String, String>) -> Value {
    let is_error = result.is_err();
    let text = result.unwrap_or_else(|error| error);
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": { "content": [{ "type": "text", "text": text }], "isError": is_error },
    })
}

/// The ones that the session gets.
fn tools(access: &ToolAccess) -> Vec<Value> {
    let mut tools = every_tool();
    tools.retain(|tool| access.includes(tool["name"].as_str().unwrap_or_default()));
    tools
}

fn every_tool() -> Vec<Value> {
    let id =
        json!({ "type": "string", "description": "The session_id that create_session returned." });
    let task =
        json!({ "type": "integer", "description": "The task_id that create_task returned." });
    vec![
        json!({
            "name": "create_session",
            "description": "Start a Claude Code session in its own worktree and branch, from the \
                last commit of your branch. Returns at once, while the session works. Give it a \
                prompt or the task_id of a task that is Ready, Failed or Stopped, not both.",
            "inputSchema": schema(json!({
                "prompt": {
                    "type": "string",
                    "description": "Everything the session needs to know. Its first line names \
                        the session and the branch, so make it a short title.",
                },
                "task_id": task,
            }), &[]),
        }),
        json!({
            "name": "list_sessions",
            "description": "List the sessions you started. Status: Starting, Working, NeedsYou \
                (waiting for the user), Done (its turn is over), Failed (an API error), Stopped \
                (its process ended). The outcome is what it reported.",
            "inputSchema": schema(json!({}), &[]),
            "annotations": { "readOnlyHint": true },
        }),
        json!({
            "name": "read_session",
            "description": "Read the status, the report, the last message and the changed files \
                of a session you started. To see the changes, use git with its branch or folder.",
            "inputSchema": schema(json!({ "session_id": id }), &["session_id"]),
            "annotations": { "readOnlyHint": true },
        }),
        json!({
            "name": "send_message",
            "description": "Send a message to a session you started: an answer, a correction or \
                more work. If it is working, it gets the message when its turn ends. If it has \
                ended, it opens again with its conversation.",
            "inputSchema": schema(json!({
                "session_id": id,
                "message": { "type": "string" },
                "interrupt": {
                    "type": "boolean",
                    "description": "Stop what it is doing, so that it gets the message now.",
                },
            }), &["session_id", "message"]),
        }),
        json!({
            "name": "deny_permission",
            "description": "Deny what a session you started is asking the user, when it holds up \
                the task. The session goes on with your reason.",
            "inputSchema": schema(json!({
                "session_id": id,
                "reason": { "type": "string", "description": "Why, and what to do instead." },
            }), &["session_id", "reason"]),
        }),
        json!({
            "name": "merge_session",
            "description": "Merge a session you started into your branch. It stays open. It must not \
                be working, and your folder must not have uncommitted changes.",
            "inputSchema": schema(json!({
                "session_id": id,
                "commit_message": {
                    "type": "string",
                    "description": "Required if the session has changes that are not in a commit.",
                },
            }), &["session_id"]),
        }),
        json!({
            "name": "close_session",
            "description": "Close a session you started, when the user asks: it ends and leaves \
                the timeline, along with the ones it started. It merges nothing. Its branch and \
                folder stay.",
            "inputSchema": schema(json!({ "session_id": id }), &["session_id"]),
        }),
        json!({
            "name": "create_task",
            "description": "Plan work that depends on other work. It starts nothing: when the \
                task is ready, call create_session with its task_id.",
            "inputSchema": schema(json!({
                "prompt": {
                    "type": "string",
                    "description": "The prompt of the session that will do it.",
                },
                "depends_on": {
                    "type": "array",
                    "items": { "type": "integer" },
                    "description": "The task_id of each task that must succeed first.",
                },
            }), &["prompt"]),
        }),
        json!({
            "name": "list_tasks",
            "description": "List the tasks you planned. Status: Blocked (another one must succeed \
                first), Ready, Running, Succeeded, Failed, Stopped (its session ended without a \
                report).",
            "inputSchema": schema(json!({}), &[]),
            "annotations": { "readOnlyHint": true },
        }),
        json!({
            "name": "remove_task",
            "description": "Take a task off your plan. The ones that depend on it stop waiting \
                for it. Its session, if any, goes on.",
            "inputSchema": schema(json!({ "task_id": task }), &["task_id"]),
        }),
        json!({
            "name": "ask_orchestrator",
            "description": "Ask the session that started this one. Then end your turn: the answer \
                comes as a message.",
            "inputSchema": schema(json!({
                "question": {
                    "type": "string",
                    "description": "With the options you see and the one you recommend.",
                },
            }), &["question"]),
        }),
        json!({
            "name": "report_done",
            "description": "Tell the session that started this one that your work has ended. \
                Commit it first, and end your turn after.",
            "inputSchema": schema(json!({
                "outcome": {
                    "type": "string",
                    "enum": ["succeeded", "failed"],
                    "description": "failed only if you could not finish.",
                },
                "report": {
                    "type": "string",
                    "description": "What you did, how you checked it and what is left.",
                },
            }), &["outcome", "report"]),
        }),
    ]
}

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::orchestration::{FREE_TOOLS, permission_reason};

    fn ask(method: &str, params: Value, access: &ToolAccess) -> Message {
        let message = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        read(message.to_string().as_bytes(), access).unwrap()
    }

    #[test]
    fn every_tool_is_either_free_or_asks_the_user() {
        assert!(INSTRUCTIONS.len() < 4096);
        let all = ToolAccess {
            starts_others: true,
            is_child: true,
            ..ToolAccess::default()
        };
        assert_eq!(tools(&all).len(), 12);
        for tool in tools(&all) {
            let name = tool["name"].as_str().unwrap();
            assert_ne!(
                FREE_TOOLS.contains(&name),
                permission_reason(name).is_some(),
                "{name}"
            );
            // Boughs knows the tool: only the arguments may be wrong.
            let Message::Answered(answer) = ask("tools/call", json!({ "name": name }), &all) else {
                assert_eq!(tool["inputSchema"]["required"], json!([]), "{name}");
                continue;
            };
            let text = answer["result"]["content"][0]["text"].as_str().unwrap();
            assert!(text.contains("missing field"), "{name}: {text}");
        }
    }

    #[test]
    fn a_session_only_has_the_tools_it_was_given() {
        let child = ToolAccess {
            is_child: true,
            ..ToolAccess::default()
        };
        let names: Vec<_> = tools(&child)
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names, ["ask_orchestrator", "report_done"]);
        let call = json!({ "name": "list_sessions" });
        let Message::Answered(answer) = ask("tools/call", call, &child) else {
            panic!();
        };
        assert_eq!(answer["result"]["isError"], true);
    }

    #[test]
    fn answers_what_is_not_a_call() {
        let Message::Answered(unknown) = ask("server/discover", json!({}), &ToolAccess::default())
        else {
            panic!();
        };
        assert_eq!(unknown["error"]["code"], METHOD_NOT_FOUND);
        let notification = br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        let read = |body| read(body, &ToolAccess::default());
        assert!(matches!(read(notification), Some(Message::Notification)));
        assert!(read(b"{").is_none());
        assert!(read(b"[]").is_none());
    }
}
