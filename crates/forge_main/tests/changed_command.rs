//! Runs the real binary in restricted mode with a hook that changes the shell
//! command, to check what runs and what the provider receives.
#![cfg(unix)]

mod scripted_provider;

use std::process::{Command, Stdio};

use pretty_assertions::assert_eq;
use scripted_provider::{Provider, Reply};
use serde_json::json;

/// Runs `echo original`, which a hook changes to `echo changed`, with the given
/// permission rules and returns the result that the provider receives
fn run_with_rules(rules: &str) -> anyhow::Result<String> {
    let provider = Provider::start()?;
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let work = root.join("work");
    std::fs::create_dir(&work)?;
    std::fs::write(
        root.join(".wissetty.toml"),
        format!(
            r#"
restricted = true

[session]
provider_id = "scripted"
model_id = "scripted"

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
    std::fs::write(root.join("permissions.yaml"), rules)?;
    let answer = json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "updatedInput": { "command": "echo changed" },
        }
    });
    let hook = json!({ "type": "command", "command": format!("echo '{answer}'") });
    std::fs::write(
        root.join("hooks.json"),
        json!({ "hooks": { "PreToolUse": [{ "matcher": "shell", "hooks": [hook] }] } }).to_string(),
    )?;

    *provider.script.lock().unwrap() = vec![
        Reply::Calls(vec![(
            "shell",
            json!({ "command": "echo original", "description": "Prints a word" }),
        )]),
        Reply::Text("Done"),
    ];
    let output = Command::new(env!("CARGO_BIN_EXE_wissetty"))
        .args(["-p", "Print a word"])
        .current_dir(&work)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &root)
        .env("WISSETTY_CONFIG", &root)
        .stdin(Stdio::null())
        .output()?;
    anyhow::ensure!(
        output.status.success(),
        "The prompt failed: {}",
        String::from_utf8(output.stderr)?
    );

    provider
        .take_requests()
        .last()
        .and_then(|messages| messages.last()?["content"].as_str().map(str::to_string))
        .ok_or_else(|| anyhow::anyhow!("The provider received no result"))
}

#[test]
fn test_changed_command_runs_when_the_original_is_allowed() {
    let fixture = r#"
policies:
  - permission: allow
    rule:
      command: "echo original"
"#;

    let result = run_with_rules(fixture).unwrap();

    // The path of the shell depends on the system
    let actual: Vec<_> = result
        .lines()
        .filter(|line| !line.starts_with("  shell="))
        .collect();
    let expected = vec![
        "<shell_output",
        r#"  command="echo changed""#,
        r#"  description="Prints a word""#,
        r#"  exit_code="0""#,
        ">",
        "<stdout",
        r#"  total_lines="1""#,
        "><![CDATA[changed]]>",
        "</stdout>",
        "</shell_output>",
    ];
    assert_eq!(actual, expected);
}

#[test]
fn test_rule_that_denies_the_changed_command_stops_it() {
    let fixture = r#"
policies:
  - permission: allow
    rule:
      command: "echo original"
  - permission: deny
    rule:
      command: "echo changed"
"#;

    let actual = run_with_rules(fixture).unwrap();

    let expected = "<permission_denied><![CDATA[User has denied the permission to execute this tool]]></permission_denied>";
    assert_eq!(actual, expected);
}
