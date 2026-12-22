//! Interactive command-line tool for trying out `ArabicTokenizer`.
//!
//! Run with:
//!
//! ```text
//! cargo run -p tantivy-arabic-cli
//! cargo run -p tantivy-arabic-cli -- "الكتابُ في المكتبةِ"
//! ```

use std::env;
use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;

use tantivy_arabic_analyzer::ArabicTokenizer;
use tantivy_tokenizer_api::{Token, TokenStream, Tokenizer};

const HELP: &str = "\
arabic-cli - try out ArabicTokenizer from tantivy-arabic-analyzer

USAGE:
    arabic-cli [TEXT...]      tokenize TEXT and exit
    arabic-cli                interactive mode: type a sentence and press Enter
    arabic-cli --help         show this help
    arabic-cli --version      show the version

INTERACTIVE COMMANDS:
    :q, :quit                 exit
    :help                     show this help

EXAMPLES:
    cargo run -p tantivy-arabic-cli
    cargo run -p tantivy-arabic-cli -- \"الكتابُ في المكتبةِ\"
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("arabic-cli {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let result = if args.is_empty() {
        run_interactive()
    } else {
        let input = args.join(" ");
        let stdout = io::stdout();
        let mut out = stdout.lock();
        write_report(&input, &mut out)
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("arabic-cli: {err}");
            ExitCode::FAILURE
        }
    }
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut tokenizer = ArabicTokenizer::new();
    let mut stream = tokenizer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

fn write_report(input: &str, out: &mut impl Write) -> io::Result<()> {
    let tokens = tokenize(input);
    writeln!(out, "Input: {input}")?;

    if tokens.is_empty() {
        writeln!(out, "Tokens (0): (none)")?;
        return Ok(());
    }

    let joined = tokens
        .iter()
        .map(|token| token.text.as_str())
        .collect::<Vec<_>>()
        .join(" | ");
    writeln!(out, "Tokens ({}): {joined}", tokens.len())?;
    for (index, token) in tokens.iter().enumerate() {
        writeln!(
            out,
            "  #{index}  position={}  bytes={}..{}  text=\"{}\"",
            token.position, token.offset_from, token.offset_to, token.text
        )?;
    }
    Ok(())
}

fn run_interactive() -> io::Result<()> {
    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut input = stdin.lock();

    if interactive {
        writeln!(out, "arabic-cli - Arabic tokenizer test console")?;
        writeln!(
            out,
            "Type a sentence and press Enter to see its tokens. \
             اكتب جملة واضغط Enter. :help for commands, :q to quit."
        )?;
    }

    let mut line = String::new();
    let mut first_report = true;
    loop {
        line.clear();
        if interactive {
            write!(out, "\n> ")?;
            out.flush()?;
        }
        let bytes_read = input.read_line(&mut line)?;
        if bytes_read == 0 {
            break;
        }
        let text = line.trim_end_matches(['\r', '\n']);
        if interactive {
            match text.trim() {
                "" => continue,
                ":q" | ":quit" => break,
                ":help" => {
                    writeln!(out, "\n{HELP}")?;
                    continue;
                }
                _ => {}
            }
        }
        if !first_report && !interactive {
            writeln!(out)?;
        }
        write_report(text, &mut out)?;
        out.flush()?;
        first_report = false;
    }

    if interactive {
        writeln!(out, "\nBye.")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::write_report;

    fn report(input: &str) -> String {
        let mut buffer = Vec::new();
        write_report(input, &mut buffer).expect("write report to buffer");
        String::from_utf8(buffer).expect("report is UTF-8")
    }

    #[test]
    fn report_lists_tokens_and_byte_offsets() {
        let output = report("الكتابُ في المكتبةِ");
        assert_eq!(
            output,
            "Input: الكتابُ في المكتبةِ\n\
             Tokens (3): الكتابُ | في | المكتبةِ\n\
             \x20 #0  position=0  bytes=0..14  text=\"الكتابُ\"\n\
             \x20 #1  position=1  bytes=15..19  text=\"في\"\n\
             \x20 #2  position=2  bytes=20..36  text=\"المكتبةِ\"\n"
        );
    }

    #[test]
    fn report_handles_empty_and_punctuation_only_inputs() {
        assert_eq!(report("؟،؛"), "Input: ؟،؛\nTokens (0): (none)\n");
        assert_eq!(report(""), "Input: \nTokens (0): (none)\n");
    }
}
