//! Takes the place of the wissetty binary in the tests: records how it was
//! called and prints the prepared answer. The tests compile this file with
//! `rustc`, so it only uses the standard library.

use std::io::Write;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    // As an editor: replaces the content of the file
    if arguments[0] == "--editor" {
        let file = arguments.last().unwrap();
        let old = std::fs::read_to_string(file).unwrap();
        std::fs::write(file, format!("{old}{}\r\n", arguments[1])).unwrap();
        return;
    }

    let folder = std::path::PathBuf::from(std::env::var("WISSETTY_TEST_FOLDER").unwrap());
    let status = arguments.starts_with(&["powershell".to_string(), "rprompt".to_string()]);
    let mut record = arguments.join("\x1f");
    for name in [
        "WISSETTY_SESSION__MODEL_ID",
        "WISSETTY_SESSION__PROVIDER_ID",
        "WISSETTY_REASONING__EFFORT",
        "_WISSETTY_TERM_COMMANDS",
        "_WISSETTY_TERM_EXIT_CODES",
        "_WISSETTY_SUGGEST_SHELL",
    ] {
        if let Ok(value) = std::env::var(name) {
            record.push_str(&format!("\x1d{name}={value}"));
        }
    }
    let file = if status { "status" } else { "calls" };
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join(file))
        .unwrap()
        .write_all(format!("{record}\x1e").as_bytes())
        .unwrap();

    let start = if arguments[0] == "--agent" { 2 } else { 0 };
    let line = arguments[start..].join(" ");
    let answers = std::fs::read_to_string(folder.join("answers")).unwrap();
    for answer in answers.split_terminator('\x1e') {
        let (command, text) = answer.split_once('\x1f').unwrap();
        if !line.starts_with(command) {
            continue;
        }
        if text == "ASK" {
            print!("Question? ");
            std::io::stdout().flush().unwrap();
            let mut reply = String::new();
            std::io::stdin().read_line(&mut reply).unwrap();
            println!("Reply: {}", reply.trim());
        } else if text == "FAIL" {
            std::process::exit(3);
        } else {
            println!("{text}");
        }
        return;
    }
}
