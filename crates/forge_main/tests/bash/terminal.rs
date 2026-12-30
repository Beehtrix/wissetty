//! A Bash session in a pseudo-terminal.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use bstr::ByteSlice;
use derive_setters::Setters;
use nix::libc;
use nix::pty::{Winsize, openpty};

const BINARY: &str = env!("CARGO_BIN_EXE_wissetty");
const TIME_LIMIT: Duration = Duration::from_secs(20);

/// Returns the placeholder of a paste with 11 lines
pub fn placeholder(number: usize) -> String {
    format!("[Pasted\u{a0}text\u{a0}#{number},\u{a0}11\u{a0}lines]")
}

/// Returns 11 lines, just enough for a placeholder
pub fn long_text(name: &str) -> String {
    let lines: Vec<_> = (1..=11).map(|line| format!("{name} {line}")).collect();
    lines.join("\n")
}

/// Returns the keys that a terminal sends for a paste
pub fn paste(text: &str) -> String {
    format!("\x1b[200~{}\x1b[201~", text.replace('\n', "\r"))
}

/// Prompt of the test sessions
pub const PROMPT: &str = "READY> ";

/// Returns the last line of the prompt when the theme splits it. Root keeps the
/// usual sign.
pub fn split_prompt() -> &'static str {
    // SAFETY: geteuid has no preconditions
    if unsafe { libc::geteuid() } == 0 {
        "# "
    } else {
        "❯ "
    }
}

/// Readline prints this when it starts to read a line, before the prompt
const LINE_START: &str = "\x1b[?2004h";
const STATUS_REQUEST: &str = "\x1b[5n";
/// Answer of a terminal to the status request
pub const STATUS_ANSWER: &str = "\x1b[0n";

/// Returns the Bash binary under test and its version as major * 100 + minor.
pub fn bash() -> &'static (PathBuf, u32) {
    static BASH: OnceLock<(PathBuf, u32)> = OnceLock::new();
    BASH.get_or_init(|| {
        let path = std::env::var_os("WISSETTY_TEST_BASH").unwrap_or_else(|| "bash".into());
        let output = Command::new(&path)
            .args([
                "-c",
                "echo $((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1])) $BASH $BASH_VERSION",
            ])
            .output()
            .expect("Bash should start");
        let output = String::from_utf8(output.stdout).unwrap();
        let mut words = output.split_whitespace();
        let number = words.next().unwrap().parse().unwrap();
        let path = PathBuf::from(words.next().unwrap());
        let version = words.next().unwrap();

        println!("Bash {version} in {}", path.display());
        if let Ok(expected) = std::env::var("WISSETTY_TEST_BASH_VERSION") {
            assert!(
                version.starts_with(&expected),
                "Expected Bash {expected}, got {version}"
            );
        }
        (path, number)
    })
}

/// Tells whether the plugin supports the Bash under test. Tests of the plugin
/// have nothing to check in an older one.
pub fn is_supported() -> bool {
    bash().1 >= 404
}

/// Returns the output of the real binary, which is the same for every test
fn generated(script: &str) -> String {
    let output = Command::new(BINARY)
        .args(["bash", script])
        .stdin(Stdio::null())
        .output()
        .expect("The binary should start");
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

/// Everything a test can change before the session starts.
#[derive(Setters)]
#[setters(into)]
pub struct Session {
    /// Lines of `.bashrc` before the plugin is loaded
    before: String,
    /// Lines of `.bashrc` after the plugin was loaded
    after: String,
    /// Loads the theme too
    theme: bool,
    /// Last line of the prompt that the shell shows
    prompt: String,
    /// Answers the status request like a terminal
    answers: bool,
    /// Environment of the shell
    env: Vec<(&'static str, String)>,
    /// Files in the home directory
    files: Vec<(&'static str, String)>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            before: String::new(),
            after: String::new(),
            theme: false,
            prompt: PROMPT.to_string(),
            answers: true,
            env: Vec::new(),
            files: Vec::new(),
        }
    }
}

impl Session {
    /// Adds a file in the home directory. The stand-in binary prints the file
    /// `out-<subcommand>`.
    pub fn file(mut self, name: &'static str, content: &str) -> Self {
        self.files.push((name, content.to_string()));
        self
    }

    /// Starts the shell and waits for its first prompt.
    pub fn start(self) -> Result<Terminal> {
        let mut terminal = self.spawn()?;
        terminal.wait_for_prompt();
        Ok(terminal)
    }

    /// Starts the shell.
    pub fn spawn(self) -> Result<Terminal> {
        static PLUGIN: OnceLock<String> = OnceLock::new();
        static THEME: OnceLock<String> = OnceLock::new();

        let dir = tempfile::tempdir()?;
        let home = dir.path().canonicalize()?;
        std::fs::create_dir(home.join("bin"))?;
        let stand_in = home.join("bin/wissetty");
        std::fs::write(&stand_in, include_str!("wissetty.sh"))?;
        std::fs::set_permissions(&stand_in, PermissionsExt::from_mode(0o755))?;
        std::fs::write(
            home.join("plugin.bash"),
            PLUGIN.get_or_init(|| generated("plugin")),
        )?;
        std::fs::write(
            home.join("theme.bash"),
            THEME.get_or_init(|| generated("theme")),
        )?;
        std::fs::write(
            home.join(".inputrc"),
            "set enable-bracketed-paste on\nset bell-style none\n",
        )?;
        let theme = if self.theme {
            "eval \"$(wissetty bash theme)\"\n"
        } else {
            ""
        };
        std::fs::write(
            home.join(".bashrc"),
            format!(
                "PS1='{PROMPT}'\n{}\neval \"$(wissetty bash plugin)\"\n{theme}{}\n",
                self.before, self.after
            ),
        )?;
        for (name, content) in &self.files {
            std::fs::write(home.join(name), content)?;
        }

        let size = Winsize { ws_row: 40, ws_col: 200, ws_xpixel: 0, ws_ypixel: 0 };
        let pty = openpty(Some(&size), None)?;
        let mut command = Command::new(&bash().0);
        command
            .arg("-i")
            .env_clear()
            .env("HOME", &home)
            .env("PATH", format!("{}/bin:/usr/bin:/bin", home.display()))
            .env("TERM", "xterm")
            .env(
                "LC_ALL",
                if cfg!(target_os = "macos") {
                    "en_US.UTF-8"
                } else {
                    "C.UTF-8"
                },
            )
            .env("INPUTRC", home.join(".inputrc"))
            .env("WISSETTY_TEST_BINARY", BINARY)
            .envs(self.env.iter().map(|(name, value)| (name, value)))
            .current_dir(&home)
            .stdin(pty.slave.try_clone()?)
            .stdout(pty.slave.try_clone()?)
            .stderr(pty.slave);
        // SAFETY: These functions may be called between fork and exec
        unsafe {
            command.pre_exec(|| {
                // A test run in the background may have been started with
                // these signals ignored
                libc::signal(libc::SIGINT, libc::SIG_DFL);
                libc::signal(libc::SIGQUIT, libc::SIG_DFL);
                nix::unistd::setsid()?;
                if libc::ioctl(0, libc::TIOCSCTTY as _, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn().context("Bash should start")?;

        let output = Arc::new((Mutex::new(Vec::new()), Condvar::new()));
        read_output(pty.master.try_clone()?, output.clone(), self.answers)?;

        Ok(Terminal {
            input: File::from(pty.master),
            output,
            seen: 0,
            prompt: self.prompt,
            child,
            home,
            _dir: dir,
        })
    }
}

type Output = Arc<(Mutex<Vec<u8>>, Condvar)>;

/// Collects the output of the shell in a thread and answers status requests
fn read_output(master: OwnedFd, output: Output, answers: bool) -> Result<()> {
    let mut input = File::from(master.try_clone()?);
    let mut master = File::from(master);
    std::thread::spawn(move || {
        let mut answered = 0;
        let mut buffer = [0; 65536];
        // Linux reports an error when the shell has closed the terminal
        while let Ok(length @ 1..) = master.read(&mut buffer) {
            let mut text = output.0.lock().unwrap();
            text.extend_from_slice(&buffer[..length]);
            let requests = count(&text, STATUS_REQUEST.as_bytes());
            if answers {
                for _ in answered..requests {
                    let _ = input.write_all(STATUS_ANSWER.as_bytes());
                }
            }
            answered = requests;
            output.1.notify_all();
        }
    });
    Ok(())
}

fn count(text: &[u8], pattern: &[u8]) -> usize {
    text.windows(pattern.len())
        .filter(|window| *window == pattern)
        .count()
}

/// One call of the stand-in binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// Arguments
    pub args: Vec<String>,
    /// Session model, provider and reasoning effort
    pub session: Vec<String>,
    /// Commands and exit codes of the terminal context
    pub context: Vec<(String, String)>,
}

/// A running session.
pub struct Terminal {
    input: File,
    output: Output,
    /// Length of the output that earlier waits have consumed
    seen: usize,
    prompt: String,
    child: Child,
    home: PathBuf,
    _dir: tempfile::TempDir,
}

impl Terminal {
    /// Returns the home directory, which is also the working directory.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Types keys.
    pub fn send(&mut self, keys: &str) {
        self.input.write_all(keys.as_bytes()).unwrap();
    }

    /// Waits until a text appears after the last one that was waited for.
    /// Returns the output before it.
    pub fn wait_for(&mut self, text: &str) -> String {
        let deadline = Instant::now() + TIME_LIMIT;
        let mut output = self.output.0.lock().unwrap();
        loop {
            let new = &output[self.seen..];
            if let Some(position) = new
                .windows(text.len())
                .position(|window| window == text.as_bytes())
            {
                let before = new[..position].to_str_lossy().into_owned();
                self.seen += position + text.len();
                return before;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(
                !left.is_zero(),
                "{text:?} should appear in {:?}",
                new.to_str_lossy()
            );
            output = self.output.1.wait_timeout(output, left).unwrap().0;
        }
    }

    /// Waits until Readline reads the next line. Returns the output before it
    /// without what Readline prints at the end of a line.
    pub fn wait_for_prompt(&mut self) -> String {
        let output = self.wait_for(LINE_START);
        let prompt = self.prompt.clone();
        self.wait_for(&prompt);
        output
            .replace("\x1b[?2004l\r", "")
            .replace("\x1b[?2004l", "")
    }

    /// Returns how often the shell has asked for the status of the terminal.
    pub fn status_requests(&self) -> usize {
        count(&self.output.0.lock().unwrap(), STATUS_REQUEST.as_bytes())
    }

    /// Submits a line with Enter and waits for the next prompt. Returns the
    /// output in between.
    pub fn run(&mut self, line: &str) -> String {
        self.send(line);
        self.send("\r");
        self.wait_for_prompt()
    }

    /// Returns the value of a parameter or another expansion in the shell.
    pub fn value(&mut self, expansion: &str) -> String {
        let output = self.run(&format!(" printf '\\n<%s>\\n' \"{expansion}\""));
        let (_, value) = output.rsplit_once("\n<").expect("A value should appear");
        value.rsplit_once('>').unwrap().0.replace("\r\n", "\n")
    }

    /// Returns the calls of the stand-in binary in their order.
    pub fn calls(&self) -> Vec<Call> {
        let calls = std::fs::read_to_string(self.home.join("calls")).unwrap_or_default();
        calls
            .split_terminator('\x02')
            .map(|call| {
                let (args, environment) = call.split_once('\x01').unwrap();
                let args = args.split_terminator('\0').map(String::from).collect();
                let environment: Vec<_> = environment.split_terminator('\0').collect();
                let context = environment[3]
                    .split('\x1f')
                    .zip(environment[4].split('\x1f'))
                    .filter(|(_, code)| !code.is_empty())
                    .map(|(command, code)| (command.to_string(), code.to_string()))
                    .collect();
                Call {
                    args,
                    session: environment[..3].iter().map(|s| s.to_string()).collect(),
                    context,
                }
            })
            .collect()
    }

    /// Returns the prompts that were sent to an agent.
    pub fn prompts(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|call| call.args.get(2).is_some_and(|arg| arg == "-p"))
            .map(|call| call.args[3].clone())
            .collect()
    }

    /// Returns the terminal context of the last prompt.
    pub fn context(&self) -> Vec<(String, String)> {
        self.calls().pop().expect("A call is expected").context
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
