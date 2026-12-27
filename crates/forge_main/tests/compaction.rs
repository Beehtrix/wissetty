//! Runs the real binary through long conversations with a scripted provider on
//! this machine, to check what the provider receives after an automatic and
//! after a manual compaction.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use tempfile::TempDir;
use tiny_http::{Header, Request, Response, Server};

/// Beginning of every summary message
const SUMMARY: &str = "Use the following summary frames";

/// Answer of the scripted provider to one request
#[derive(Clone)]
enum Reply {
    Text(&'static str),
    /// Names and arguments of parallel tool calls
    Calls(Vec<(&'static str, Value)>),
    /// The request fails, so the prompt stays without an answer
    Refuse,
}

/// Provider that answers from a script and keeps the messages of each request
struct Provider {
    url: String,
    script: Arc<Mutex<Vec<Reply>>>,
    requests: Arc<Mutex<Vec<Vec<Value>>>>,
}

impl Provider {
    fn start() -> anyhow::Result<Self> {
        let server = Server::http("127.0.0.1:0").map_err(|error| anyhow::anyhow!(error))?;
        let address = server.server_addr().to_ip().expect("The server uses TCP");
        let provider = Self {
            url: format!("http://{address}/v1/chat/completions"),
            script: Arc::default(),
            requests: Arc::default(),
        };

        let (script, requests) = (provider.script.clone(), provider.requests.clone());
        std::thread::spawn(move || {
            for mut request in server.incoming_requests() {
                let body: Value = serde_json::from_reader(request.as_reader()).unwrap();
                // Only the request for a title has no tools
                if body.get("tools").is_none() {
                    respond(request, &Reply::Text("Title"), 0);
                    continue;
                }
                let messages = body["messages"].as_array().unwrap().clone();
                let is_complete = has_complete_tool_calls(&messages);
                let mut requests = requests.lock().unwrap();
                requests.push(messages);
                let reply = script.lock().unwrap().remove(0);
                // Real providers refuse a tool call without its result
                let reply = if is_complete { reply } else { Reply::Refuse };
                respond(request, &reply, requests.len());
            }
        });
        Ok(provider)
    }

    /// Returns the requests since the last call
    fn take_requests(&self) -> Vec<Vec<Value>> {
        std::mem::take(&mut *self.requests.lock().unwrap())
    }
}

/// Sends a reply in the format of a streamed chat completion
fn respond(request: Request, reply: &Reply, number: usize) {
    let (delta, reason) = match reply {
        Reply::Text(text) => (json!({ "content": text }), "stop"),
        Reply::Calls(calls) => {
            let calls: Vec<_> = calls
                .iter()
                .enumerate()
                .map(|(index, (name, arguments))| {
                    json!({
                        "index": index,
                        "id": format!("call-{number}-{index}"),
                        "type": "function",
                        "function": { "name": name, "arguments": arguments.to_string() },
                    })
                })
                .collect();
            (json!({ "tool_calls": calls }), "tool_calls")
        }
        Reply::Refuse => {
            let _ = request.respond(Response::from_string("{}").with_status_code(400));
            return;
        }
    };
    let chunk = json!({
        "id": "completion",
        "model": "scripted",
        "choices": [{ "index": 0, "delta": delta, "finish_reason": reason }],
        // Much more than the messages, like the tool definitions in real usage
        "usage": { "prompt_tokens": 50_000, "completion_tokens": 10, "total_tokens": 50_010 },
    });
    let header = Header::from_bytes("Content-Type", "text/event-stream").unwrap();
    let body = format!("data: {chunk}\n\ndata: [DONE]\n\n");
    let _ = request.respond(Response::from_string(body).with_header(header));
}

/// Conversation of the real binary in its own directory
struct Session {
    dir: TempDir,
    root: PathBuf,
    provider: Provider,
    id: String,
}

impl Session {
    fn new() -> anyhow::Result<Self> {
        let provider = Provider::start()?;
        let dir = tempfile::tempdir()?;
        let root = dir.path().canonicalize()?;
        std::fs::create_dir(root.join("work"))?;
        for index in 0..60 {
            std::fs::write(root.join(format!("work/{index:02}.txt")), "x".repeat(1_500))?;
        }
        std::fs::write(
            root.join(".wissetty.toml"),
            format!(
                r#"
[session]
provider_id = "scripted"
model_id = "scripted"

[compact]
message_threshold = 40

[retry]
max_attempts = 1

[[providers]]
id = "scripted"
url = "{}"
models = [{{ id = "scripted", context_length = 200000, tools_supported = true }}]
response_type = "OpenAI"
"#,
                provider.url
            ),
        )?;
        std::fs::write(
            root.join(".credentials.json"),
            r#"[{"id":"scripted","auth_details":{"api_key":"test"}}]"#,
        )?;

        let mut session = Self { dir, root, provider, id: String::new() };
        session.id = session.run(&["conversation", "new"])?.trim().to_string();
        Ok(session)
    }

    fn work(&self) -> PathBuf {
        self.root.join("work")
    }

    /// Runs the binary with nothing from the environment of the test and
    /// returns its output
    fn run(&self, args: &[&str]) -> anyhow::Result<String> {
        let output = Command::new(env!("CARGO_BIN_EXE_wissetty"))
            .args(args)
            .current_dir(self.work())
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", self.dir.path())
            .env("WISSETTY_CONFIG", &self.root)
            .stdin(Stdio::null())
            .output()?;
        anyhow::ensure!(
            output.status.success(),
            "{args:?} failed: {}",
            String::from_utf8(output.stderr)?
        );
        Ok(String::from_utf8(output.stdout)?)
    }

    /// Sends a prompt that the provider answers with the given replies
    fn prompt(&self, text: &str, replies: Vec<Reply>) -> anyhow::Result<String> {
        *self.provider.script.lock().unwrap() = replies;
        self.run(&["--conversation-id", &self.id, "-p", text])
    }

    /// Messages of the stored conversation
    fn stored(&self) -> anyhow::Result<Vec<Value>> {
        self.run(&["conversation", "dump", &self.id])?;
        let path = std::fs::read_dir(self.work())?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .find(|path| path.to_string_lossy().ends_with("-dump.json"))
            .ok_or_else(|| anyhow::anyhow!("There is no dump"))?;
        let dump: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        std::fs::remove_file(path)?;
        let conversation = dump.get("conversation").unwrap_or(&dump);
        serde_json::from_value(conversation["context"]["messages"].clone()).map_err(Into::into)
    }
}

/// A reply that reads one of the files, with the given number of parallel
/// calls. Every reply needs another file, because the agent is warned about
/// loops.
fn read(dir: &Path, file: usize, calls: usize) -> Reply {
    let path = dir.join(format!("{file:02}.txt"));
    Reply::Calls(vec![("read", json!({ "file_path": path })); calls])
}

/// Checks that the results of all tool calls directly follow their calls
fn has_complete_tool_calls(messages: &[Value]) -> bool {
    let mut open: Vec<&Value> = vec![];
    for message in messages {
        if message["role"] == "tool" {
            let Some(index) = open.iter().position(|id| **id == message["tool_call_id"]) else {
                return false;
            };
            open.remove(index);
        } else if !open.is_empty() {
            return false;
        } else {
            open.extend(
                message["tool_calls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|call| &call["id"]),
            );
        }
    }
    open.is_empty()
}

fn text(message: &Value) -> &str {
    message["content"].as_str().unwrap_or_default()
}

/// One letter for each message: the first of its role, or `S` for a summary
fn layout(messages: &[Value]) -> String {
    messages
        .iter()
        .map(|message| match message["role"].as_str().unwrap() {
            "user" if text(message).starts_with(SUMMARY) => 'S',
            role => role.chars().next().unwrap(),
        })
        .collect()
}

#[test]
fn test_automatic_compactions_are_spaced_and_keep_the_recent_half() {
    let fixture = Session::new().unwrap();
    // Every third response has parallel calls
    let mut replies: Vec<_> = (0..60)
        .map(|index| read(&fixture.work(), index, if index % 3 == 0 { 2 } else { 1 }))
        .collect();
    replies.push(Reply::Text("Done"));

    // The provider refuses a request with an incomplete tool call
    fixture.prompt("Do the task", replies).unwrap();

    let requests = fixture.provider.take_requests();
    assert_eq!(requests.len(), 61);
    let mut compactions = vec![];
    for (index, pair) in requests.windows(2).enumerate() {
        let (before, after) = (&pair[0], &pair[1]);
        if after.len() >= before.len() {
            continue;
        }
        compactions.push(index);
        // The compaction runs before the last response is added, so the
        // messages of `before` are the ones it saw
        assert!(before.len() >= 40);
        let kept = before
            .iter()
            .filter(|message| message["role"] == "tool" && after.contains(message))
            .count();
        let results = |messages: &[Value]| layout(messages).matches('t').count();
        assert!(kept * 2 >= results(before), "{}", layout(after));
        assert!(kept < results(before), "{}", layout(after));
        // The prompt stays, and each compaction adds one summary behind it
        let start = format!("ssu{}a", "S".repeat(compactions.len()));
        assert!(layout(after).starts_with(&start), "{}", layout(after));
    }

    assert!(compactions.len() >= 3, "{compactions:?}");
    let shortest = compactions
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .min()
        .unwrap();
    assert!(shortest >= 4, "{compactions:?}");
}

#[test]
fn test_manual_compaction_summarizes_all_but_the_recent_messages() {
    let fixture = Session::new().unwrap();
    let work = fixture.work();
    fixture
        .prompt(
            "Start",
            vec![
                read(&work, 99, 1),
                Reply::Calls(vec![(
                    "shell",
                    json!({ "command": "exit 3", "description": "Fails" }),
                )]),
                Reply::Text("Two steps failed"),
            ],
        )
        .unwrap();
    // Two prompts without an answer, followed by a correction
    for _ in 0..2 {
        assert!(
            fixture
                .prompt("Read ten files", vec![Reply::Refuse])
                .is_err()
        );
    }
    let mut replies: Vec<_> = (0..8).map(|index| read(&work, index, 1)).collect();
    replies.push(Reply::Text("Done"));
    fixture.prompt("Correction: only eight", replies).unwrap();
    let before = fixture.stored().unwrap();
    fixture.provider.take_requests();

    let report = fixture
        .run(&["conversation", "compact", &fixture.id])
        .unwrap();

    // Of 28 messages 7 stay, because a call is kept with its result
    let after = fixture.stored().unwrap();
    assert_eq!((before.len(), after.len()), (28, 11));

    // The large results are most of the content, so the size of the stored
    // messages shows the real reduction
    let size = |messages: &[Value]| serde_json::to_string(messages).unwrap().len() as f64;
    let reduction = 100.0 * (1.0 - size(&after) / size(&before));
    let numbers: Vec<f64> = report
        .split_whitespace()
        .filter_map(|word| word.strip_suffix('%')?.parse().ok())
        .collect();
    assert_eq!(numbers[1], 60.7);
    assert!(
        (numbers[0] - reduction).abs() < 10.0,
        "{report} but measured {reduction}"
    );

    // The next prompt is sent with the summary and is answered
    fixture
        .prompt("Go on", vec![Reply::Text("Finished")])
        .unwrap();
    let requests = fixture.provider.take_requests();
    let request = requests.first().unwrap();
    assert_eq!(layout(request), "ssuSatatatau");

    let summary = text(request.get(3).unwrap());
    let actual: Vec<_> = summary
        .lines()
        .skip_while(|line| *line != "## Summary")
        .take_while(|line| *line != "---")
        .filter(|line| !line.trim().is_empty() && !line.starts_with("<system_date>"))
        .map(str::trim_end)
        .collect();
    let expected = vec![
        "## Summary",
        "### 1. Assistant",
        "**Read:** `99.txt` (failed)",
        "**Execute:** (exit code 3)",
        "```",
        "exit 3",
        "```",
        "````",
        "Two steps failed",
        "````",
        "### 2. User",
        "````",
        "<feedback>Read ten files</feedback>",
        "````",
        "````",
        "<feedback>Correction: only eight</feedback>",
        "````",
        "### 3. Assistant",
        "**Read:** `00.txt`",
        "**Read:** `01.txt`",
        "**Read:** `02.txt`",
        "**Read:** `03.txt`",
        "**Read:** `04.txt`",
    ];
    assert_eq!(actual, expected);
}
