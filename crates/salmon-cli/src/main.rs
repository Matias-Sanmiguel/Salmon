use std::env;
use std::ffi::OsString;
use std::io::{self, BufRead, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use salmon_lang::input;

// Reporting an error must not panic if the diagnostic stream is also closed.
macro_rules! report_error {
    ($($argument:tt)*) => {
        { let _ = writeln!(io::stderr().lock(), $($argument)*); }
    };
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [command, path]
            if matches!(
                command.to_str(),
                Some("complete" | "no-eps" | "determinize" | "minimize")
            ) =>
        {
            transform(command, path)
        }
        [cmd, flag]
            if flag == "--help"
                && matches!(
                    cmd.to_str(),
                    Some("run" | "check" | "trace" | "fmt" | "export" | "import")
                ) =>
        {
            output(HELP, 0)
        }
        [command, path] if command == "check" => check(path),
        [command, path] if command == "run" => run_interactive_command(path),
        [command, path, input] if command == "run" => run(path, input),
        [flag] if flag == "--version" || flag == "-V" => {
            output(concat!("salmon ", env!("CARGO_PKG_VERSION")), 0)
        }
        [flag] if flag == "--help" || flag == "-h" => output(HELP, 0),

        [cmd, path] if cmd == "fmt" || cmd == "export" || cmd == "import" => convert(cmd, path),
        [cmd, path, word] if cmd == "trace" => trace(path, word, 4096),
        [cmd, path, word, flag, n] if cmd == "trace" && flag == "--steps" => {
            match n.to_string_lossy().parse::<usize>() {
                Ok(limit) if limit <= 4096 => trace(path, word, limit),
                _ => usage(),
            }
        }
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    report_error!("{HELP}");
    ExitCode::from(2)
}

fn check(path: &OsString) -> ExitCode {
    match load_automaton(path, 1) {
        Ok(_) => ExitCode::SUCCESS,
        Err(status) => status,
    }
}

fn run(path: &OsString, input: &OsString) -> ExitCode {
    let automaton = match load_automaton(path, 2) {
        Ok(automaton) => automaton,
        Err(status) => return status,
    };

    let input = match input.to_str() {
        Some(input) => input,
        None => {
            report_error!("ERROR: input must be valid Unicode");
            return ExitCode::from(2);
        }
    };

    if input.len() > 65536 {
        return output("Limit", 3);
    }
    let input = match input::parse_input(input, &automaton.alphabet) {
        Ok(input) => input,
        Err(error) => {
            report_error!("ERROR: {error}");
            return ExitCode::from(2);
        }
    };

    let Some(accepted) = evaluate(&automaton, &input) else {
        return output("Limit", 3);
    };
    match write_one_shot_result(accepted, io::stdout().lock()) {
        Ok(status) => status,
        Err(error) => {
            let detail = match error.kind() {
                io::ErrorKind::BrokenPipe => "broken pipe".to_owned(),
                _ => error.to_string(),
            };
            let _ = writeln!(io::stderr().lock(), "error: one-shot I/O: {detail}");
            ExitCode::from(2)
        }
    }
}

fn write_one_shot_result<W: Write>(accepted: bool, mut writer: W) -> io::Result<ExitCode> {
    if accepted {
        writeln!(writer, "OK")?;
        Ok(ExitCode::SUCCESS)
    } else {
        writeln!(writer, "NOT")?;
        Ok(ExitCode::from(1))
    }
}

fn run_interactive_command(path: &OsString) -> ExitCode {
    let automaton = match load_automaton(path, 2) {
        Ok(automaton) => automaton,
        Err(status) => return status,
    };

    match run_interactive(&automaton, io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report_error!("error: interactive I/O: {error}");
            ExitCode::from(2)
        }
    }
}

fn run_interactive<R: BufRead, W: Write>(
    automaton: &salmon_lang::Automaton,
    mut reader: R,
    mut writer: W,
) -> io::Result<()> {
    writeln!(writer, "Salmon — {}", automaton.name)?;

    let mut line = String::new();
    loop {
        write!(writer, "> ")?;
        writer.flush()?;

        line.clear();
        if reader.by_ref().take(65538).read_line(&mut line)? == 0 {
            return Ok(());
        }

        let line = line.strip_suffix('\n').unwrap_or(&line);
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.len() > 65536 {
            return Err(io::Error::other("word exceeds 65536 bytes"));
        }
        if line == ":quit" {
            return Ok(());
        }

        match input::parse_input(line, &automaton.alphabet) {
            Ok(input) => writeln!(
                writer,
                "{}",
                match evaluate(automaton, &input) {
                    Some(true) => "OK",
                    Some(false) => "NOT",
                    None => "Limit",
                }
            )?,
            Err(error) => writeln!(writer, "ERROR: {error}")?,
        }
    }
}

fn load_automaton(
    path: &OsString,
    invalid_automaton_exit: u8,
) -> Result<salmon_lang::Automaton, ExitCode> {
    let source = match read(path, salmon_lang::MAX_SOURCE) {
        Ok(source) => source,
        Err(error) => {
            report_error!(
                "error: could not read {}: {error}",
                Path::new(path).display()
            );
            return Err(ExitCode::from(2));
        }
    };

    let source_name = Path::new(path)
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();

    match salmon_lang::parse(&source_name, &source) {
        Ok(automaton) => Ok(automaton),
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                report_error!(
                    "{}",
                    salmon_lang::render_diagnostic(&source_name, &source, &diagnostic)
                );
            }
            Err(ExitCode::from(invalid_automaton_exit))
        }
    }
}

const HELP: &str = "usage:
  salmon check FILE             validate a .salmon file
  salmon run FILE [WORD]        omit WORD for interactive input (:quit to exit)
  salmon trace FILE WORD [--steps N]   JSON steps, 0..4096
  salmon fmt FILE               canonical source to stdout (drops comments)
  salmon export FILE            validated model as JSON
  salmon import FILE.json       JSON to canonical source
  salmon complete|no-eps|determinize|minimize FILE   transform to stdout
  salmon --version
Example: salmon run examples/dfa.salmon 101";

fn read(path: &OsString, max: usize) -> io::Result<String> {
    let mut text = String::new();
    std::fs::File::open(path)?
        .take(max as u64 + 1)
        .read_to_string(&mut text)?;
    if text.len() > max {
        return Err(io::Error::other("file exceeds size limit"));
    }
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())
}
fn output(s: &str, status: u8) -> ExitCode {
    if let Err(e) = writeln!(io::stdout().lock(), "{}", s.trim_end()) {
        report_error!("error: {e}");
        return ExitCode::from(2);
    }
    ExitCode::from(status)
}
fn convert(cmd: &OsString, path: &OsString) -> ExitCode {
    let result = if cmd == "import" {
        read(path, 8 * 65536)
            .map_err(|e| e.to_string())
            .and_then(|s| salmon_lang::import_json(&s))
            .and_then(|m| salmon_lang::emit(&m))
    } else {
        let m = match load_automaton(path, 2) {
            Ok(m) => m,
            Err(e) => return e,
        };
        if cmd == "fmt" {
            salmon_lang::emit(&m)
        } else {
            salmon_lang::export_json(&m)
        }
    };
    match result {
        Ok(s) => output(&s, 0),
        Err(e) => {
            report_error!("error: {e}");
            ExitCode::from(2)
        }
    }
}
fn trace(path: &OsString, word: &OsString, steps: usize) -> ExitCode {
    let source = match read(path, 65536) {
        Ok(s) => s,
        Err(e) => {
            report_error!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let Some(w) = word.to_str() else {
        return usage();
    };
    let r = salmon_lang::report(&source, w, steps);
    let code = match r["outcome"].as_str() {
        Some("Accepted") => 0,
        Some("Rejected") => 1,
        Some("Limit") => 3,
        _ => 2,
    };
    output(&r.to_string(), code)
}

fn transform(cmd: &OsString, path: &OsString) -> ExitCode {
    use salmon_lang::operations::*;
    let m = match load_automaton(path, 2) {
        Ok(m) => m,
        Err(e) => return e,
    };
    let result = match cmd.to_str() {
        Some("complete") => complete(&m),
        Some("no-eps") => eliminate_epsilon(&m),
        Some("determinize") => determinize(&m, 128).map(|t| t.model),
        Some("minimize") => minimize(&m).map(|t| t.model),
        _ => return usage(),
    };
    match result.and_then(|m| salmon_lang::emit(&m)) {
        Ok(s) => output(&s, 0),
        Err(e) => {
            report_error!("error: {e}");
            ExitCode::from(if e.starts_with("limit:") { 3 } else { 2 })
        }
    }
}

fn evaluate(m: &salmon_lang::Automaton, word: &[salmon_lang::Symbol]) -> Option<bool> {
    use salmon_lang::{Limits, Outcome, Session};
    let mut session = Session::new(m, word, Limits::default()).ok()?;
    while session.current().outcome == Outcome::Running {
        session.step();
    }
    match session.current().outcome {
        Outcome::Accepted => Some(true),
        Outcome::Rejected => Some(false),
        _ => None,
    }
}
