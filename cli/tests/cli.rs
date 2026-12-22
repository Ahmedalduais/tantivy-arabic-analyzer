use std::io::Write;
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_arabic-cli")
}

#[test]
fn one_shot_argument_mode() {
    let output = Command::new(bin())
        .args(["الكتابُ", "في", "المكتبةِ"])
        .output()
        .expect("run arabic-cli");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    assert!(stdout.contains("Tokens (3): الكتابُ | في | المكتبةِ"));
    assert!(stdout.contains("#0  position=0  bytes=0..14  text=\"الكتابُ\""));
    assert!(stdout.contains("#2  position=2  bytes=20..36  text=\"المكتبةِ\""));
}

#[test]
fn piped_stdin_mode() {
    let mut child = Command::new(bin())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn arabic-cli");

    {
        let stdin = child.stdin.as_mut().expect("child stdin");
        stdin
            .write_all("كَتَبَ،\n؟،؛\n".as_bytes())
            .expect("write stdin");
    }

    let output = child.wait_with_output().expect("wait for arabic-cli");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    assert!(stdout.contains("Tokens (1): كَتَبَ"));
    assert!(stdout.contains("#0  position=0  bytes=0..12  text=\"كَتَبَ\""));
    assert!(stdout.contains("Tokens (0): (none)"));
}

#[test]
fn help_and_version_flags() {
    for flag in ["--help", "-h"] {
        let output = Command::new(bin())
            .arg(flag)
            .output()
            .expect("run arabic-cli --help");
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
        assert!(stdout.contains("USAGE:"));
    }

    let output = Command::new(bin())
        .arg("--version")
        .output()
        .expect("run arabic-cli --version");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    assert!(stdout.contains("arabic-cli"));
}
