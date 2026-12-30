//! Runs the real binary behind a proxy that records and refuses every request,
//! to check that it contacts only the provider the user has chosen, that a
//! failed command is visible to scripts, that only prompts wait for stdin and
//! that notices stay out of stdout.
#![cfg(unix)]

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pretty_assertions::assert_eq;

/// Proxy that answers every request with an error and keeps its target
struct RecordingProxy {
    url: String,
    targets: Arc<Mutex<BTreeSet<String>>>,
}

impl RecordingProxy {
    fn start() -> anyhow::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}", listener.local_addr()?);
        let targets = Arc::new(Mutex::new(BTreeSet::new()));

        let recorded = targets.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut request = String::new();
                let mut reader = BufReader::new(&stream);
                // The request ends with an empty line
                while reader
                    .read_line(&mut request)
                    .is_ok_and(|length| length > 2)
                {}
                let target = request.split_whitespace().nth(1).unwrap_or("unknown");
                recorded.lock().unwrap().insert(target.to_string());
                let _ = stream.write_all(
                    b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        });

        Ok(Self { url, targets })
    }

    /// Returns the targets requested since the last call
    fn take_targets(&self) -> Vec<String> {
        std::mem::take(&mut *self.targets.lock().unwrap())
            .into_iter()
            .collect()
    }
}

/// Creates a configuration directory with OpenAI as the only provider
fn fixture_config(dir: &Path) -> anyhow::Result<()> {
    std::fs::write(
        dir.join(".wissetty.toml"),
        "[session]\nprovider_id = \"openai\"\nmodel_id = \"gpt-4o\"\n\n[retry]\nmax_attempts = 1\n",
    )?;
    std::fs::write(
        dir.join(".credentials.json"),
        r#"[{"id":"openai","auth_details":{"api_key":"test"}}]"#,
    )?;
    Ok(())
}

/// Creates a command for the binary with nothing from the environment of the
/// test
fn command(args: &[&str], dir: &Path, proxy: &RecordingProxy) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wissetty"));
    command
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", dir)
        .env("WISSETTY_CONFIG", dir)
        .env("HTTP_PROXY", &proxy.url)
        .env("HTTPS_PROXY", &proxy.url)
        .env("ALL_PROXY", &proxy.url);
    command
}

/// Runs the binary without input and returns its exit code
fn run(args: &[&str], dir: &Path, proxy: &RecordingProxy) -> anyhow::Result<Option<i32>> {
    let output = command(args, dir, proxy).stdin(Stdio::null()).output()?;
    Ok(output.status.code())
}

/// Runs the binary with a pipe as stdin that stays open and returns its exit
/// code, or `None` if it had to be stopped after the time limit
fn run_with_open_stdin(
    args: &[&str],
    dir: &Path,
    proxy: &RecordingProxy,
) -> anyhow::Result<Option<i32>> {
    let mut child = command(args, dir, proxy)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Holds the pipe open until the end of this function
    let _stdin = child.stdin.take();

    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait()? {
            return Ok(status.code());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill()?;
    child.wait()?;
    Ok(None)
}

/// Runs the binary with the text as piped input
fn run_with_input(
    args: &[&str],
    input: &str,
    dir: &Path,
    proxy: &RecordingProxy,
) -> anyhow::Result<()> {
    let mut child = command(args, dir, proxy)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // The pipe is closed at the end of the statement
    child
        .stdin
        .take()
        .expect("stdin should be piped")
        .write_all(input.as_bytes())?;
    child.wait()?;
    Ok(())
}

#[test]
fn test_only_the_chosen_provider_is_contacted() {
    let fixture = tempfile::tempdir().unwrap();
    fixture_config(fixture.path()).unwrap();
    let proxy = RecordingProxy::start().unwrap();
    let commands: &[&[&str]] = &[
        &["info"],
        &["update"],
        &["list", "provider"],
        &["list", "model"],
        &["-p", "hi"],
    ];

    let actual: Vec<_> = commands
        .iter()
        .map(|args| {
            run(args, fixture.path(), &proxy).unwrap();
            (args.join(" "), proxy.take_targets())
        })
        .collect();

    // The prompt also proves that the proxy sees the requests of the binary
    let expected = vec![
        ("info".to_string(), vec![]),
        ("update".to_string(), vec![]),
        ("list provider".to_string(), vec![]),
        ("list model".to_string(), vec![]),
        ("-p hi".to_string(), vec!["api.openai.com:443".to_string()]),
    ];
    assert_eq!(actual, expected);
}

#[test]
fn test_dotenv_file_does_not_choose_proxy_certificates_or_output_file() {
    let fixture = tempfile::tempdir().unwrap();
    fixture_config(fixture.path()).unwrap();
    let project = fixture.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let proxy = RecordingProxy::start().unwrap();
    let other = RecordingProxy::start().unwrap();
    std::fs::write(
        project.join(".env"),
        format!(
            "https_proxy={}\nWISSETTY_HTTP.ACCEPT_INVALID_CERTS=true\nWISSETTY_DEBUG_REQUESTS={}\n",
            other.url,
            fixture.path().join("requests.txt").display()
        ),
    )
    .unwrap();

    // Without HTTPS_PROXY, an address from the file would win over ALL_PROXY
    command(&["-p", "hi"], fixture.path(), &proxy)
        .current_dir(&project)
        .env_remove("HTTPS_PROXY")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let config = command(&["config", "list"], fixture.path(), &proxy)
        .current_dir(&project)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let config = console::strip_ansi_codes(&String::from_utf8(config.stdout).unwrap()).to_string();
    let actual = (
        proxy.take_targets(),
        other.take_targets(),
        config.contains("accept_invalid_certs = false"),
        config.contains("debug_requests"),
    );

    let expected = (vec!["api.openai.com:443".to_string()], vec![], true, false);
    assert_eq!(actual, expected);
}

#[test]
fn test_failed_commands_exit_with_an_error_code() {
    let fixture = tempfile::tempdir().unwrap();
    fixture_config(fixture.path()).unwrap();
    let proxy = RecordingProxy::start().unwrap();
    let commands: &[&[&str]] = &[
        &["info"],
        &["agent", "show", "sage"],
        &["agent", "show", "missing"],
        &["mcp", "show", "missing"],
        &["-p", "hi"],
    ];

    let actual: Vec<_> = commands
        .iter()
        .map(|args| (args.join(" "), run(args, fixture.path(), &proxy).unwrap()))
        .collect();

    let expected = vec![
        ("info".to_string(), Some(0)),
        ("agent show sage".to_string(), Some(0)),
        ("agent show missing".to_string(), Some(1)),
        ("mcp show missing".to_string(), Some(1)),
        ("-p hi".to_string(), Some(1)),
    ];
    assert_eq!(actual, expected);
}

#[test]
fn test_commands_do_not_wait_for_stdin() {
    let fixture = tempfile::tempdir().unwrap();
    fixture_config(fixture.path()).unwrap();
    let proxy = RecordingProxy::start().unwrap();
    let commands: &[&[&str]] = &[&["config", "path"], &["list", "agent"], &["info"]];

    let actual: Vec<_> = commands
        .iter()
        .map(|args| {
            (
                args.join(" "),
                run_with_open_stdin(args, fixture.path(), &proxy).unwrap(),
            )
        })
        .collect();

    let expected = vec![
        ("config path".to_string(), Some(0)),
        ("list agent".to_string(), Some(0)),
        ("info".to_string(), Some(0)),
    ];
    assert_eq!(actual, expected);
}

#[test]
fn test_piped_text_is_sent_as_prompt() {
    let fixture = tempfile::tempdir().unwrap();
    fixture_config(fixture.path()).unwrap();
    let proxy = RecordingProxy::start().unwrap();

    run_with_input(&[], "hi", fixture.path(), &proxy).unwrap();
    let actual = proxy.take_targets();

    let expected = vec!["api.openai.com:443".to_string()];
    assert_eq!(actual, expected);
}

#[test]
fn test_commit_preview_uses_the_piped_diff() {
    let fixture = tempfile::tempdir().unwrap();
    fixture_config(fixture.path()).unwrap();
    let proxy = RecordingProxy::start().unwrap();

    // Without a repository there are no other changes that could be described
    run_with_input(&["commit", "--preview"], "", fixture.path(), &proxy).unwrap();
    let without_diff = proxy.take_targets();
    run_with_input(
        &["commit", "--preview"],
        "diff --git a/a.txt b/a.txt",
        fixture.path(),
        &proxy,
    )
    .unwrap();
    let actual = (without_diff, proxy.take_targets());

    let expected = (vec![], vec!["api.openai.com:443".to_string()]);
    assert_eq!(actual, expected);
}

#[test]
fn test_notice_about_migrated_keys_is_not_part_of_stdout() {
    let fixture = tempfile::tempdir().unwrap();
    fixture_config(fixture.path()).unwrap();
    std::fs::remove_file(fixture.path().join(".credentials.json")).unwrap();
    let proxy = RecordingProxy::start().unwrap();

    // The shell plugin takes the commit message from stdout
    let output = command(&["commit", "--preview"], fixture.path(), &proxy)
        .env("OPENAI_API_KEY", "test")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    let actual = (
        String::from_utf8(output.stdout).unwrap(),
        stderr.contains("no longer reads API keys"),
        stderr.contains("Migrated 1 provider"),
    );

    let expected = (String::new(), true, true);
    assert_eq!(actual, expected);
}

#[test]
fn test_failed_mcp_login_names_the_cause() {
    let fixture = tempfile::tempdir().unwrap();
    fixture_config(fixture.path()).unwrap();
    // Nothing listens at the port of a closed listener
    let address = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    std::fs::write(
        fixture.path().join(".mcp.json"),
        format!(r#"{{"mcpServers":{{"internal":{{"url":"http://{address}/mcp"}}}}}}"#),
    )
    .unwrap();
    let proxy = RecordingProxy::start().unwrap();

    let output = command(&["mcp", "login", "internal"], fixture.path(), &proxy)
        .env("NO_PROXY", "127.0.0.1")
        .stdin(Stdio::null())
        .output()
        .unwrap();

    let actual = format!(
        "{}{}",
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap()
    );
    assert!(actual.contains("Connection refused"), "{actual}");
}
