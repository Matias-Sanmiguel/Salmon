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
    match load_machine(path, 1) {
        Ok(_) => ExitCode::SUCCESS,
        Err(status) => status,
    }
}

fn run(path: &OsString, input: &OsString) -> ExitCode {
    let machine = match load_machine(path, 2) {
        Ok(machine) => machine,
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
    let input = match input::parse_input(input, machine.alphabet()) {
        Ok(input) => input,
        Err(error) => {
            report_error!("ERROR: {error}");
            return ExitCode::from(2);
        }
    };

    match evaluate_machine(&machine, &input) {
        Eval::Accept => match write_one_shot_result(true, io::stdout().lock()) {
            Ok(status) => status,
            Err(error) => one_shot_io(error),
        },
        Eval::Reject => match write_one_shot_result(false, io::stdout().lock()) {
            Ok(status) => status,
            Err(error) => one_shot_io(error),
        },
        Eval::Produced(text) => output(&text, 0),
        Eval::Stuck => output("STUCK", 1),
        Eval::Limit => output("Limit", 3),
    }
}

fn one_shot_io(error: io::Error) -> ExitCode {
    let detail = match error.kind() {
        io::ErrorKind::BrokenPipe => "broken pipe".to_owned(),
        _ => error.to_string(),
    };
    let _ = writeln!(io::stderr().lock(), "error: one-shot I/O: {detail}");
    ExitCode::from(2)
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
    let machine = match load_machine(path, 2) {
        Ok(machine) => machine,
        Err(status) => return status,
    };

    match run_interactive(&machine, io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report_error!("error: interactive I/O: {error}");
            ExitCode::from(2)
        }
    }
}

#[derive(Clone, Copy)]
enum InteractiveEncoding {
    Utf8,
    Utf16Le,
    Utf16Be,
}

fn detect_interactive_encoding<R: BufRead>(reader: &mut R) -> io::Result<InteractiveEncoding> {
    let buf = reader.fill_buf()?;
    Ok(if buf.starts_with(&[0xff, 0xfe]) {
        InteractiveEncoding::Utf16Le
    } else if buf.starts_with(&[0xfe, 0xff]) {
        InteractiveEncoding::Utf16Be
    } else {
        InteractiveEncoding::Utf8
    })
}

fn read_interactive_line<R: BufRead>(
    reader: &mut R,
    encoding: InteractiveEncoding,
    max_bytes: usize,
) -> io::Result<Option<Result<String, &'static str>>> {
    match encoding {
        InteractiveEncoding::Utf8 => read_utf8_line(reader, max_bytes),
        InteractiveEncoding::Utf16Le => read_utf16_line(reader, true, max_bytes),
        InteractiveEncoding::Utf16Be => read_utf16_line(reader, false, max_bytes),
    }
}

fn read_utf8_line<R: BufRead>(
    reader: &mut R,
    max_bytes: usize,
) -> io::Result<Option<Result<String, &'static str>>> {
    let mut bytes = Vec::new();
    let mut overflow = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return if bytes.is_empty() && !overflow {
                Ok(None)
            } else if overflow {
                Ok(Some(Err("Limit")))
            } else {
                finish_utf8_line(bytes)
            };
        }
        if let Some(index) = available.iter().position(|&byte| byte == b'\n') {
            if !overflow {
                bytes.extend_from_slice(&available[..=index]);
            }
            reader.consume(index + 1);
            return if overflow {
                Ok(Some(Err("Limit")))
            } else {
                finish_utf8_line(bytes)
            };
        }
        if !overflow {
            bytes.extend_from_slice(available);
            if bytes.len() > max_bytes + 2 {
                overflow = true;
                bytes.clear();
            }
        }
        let consumed = available.len();
        reader.consume(consumed);
    }
}

fn finish_utf8_line(bytes: Vec<u8>) -> io::Result<Option<Result<String, &'static str>>> {
    match String::from_utf8(bytes) {
        Ok(line) => Ok(Some(Ok(line))),
        Err(_) => Ok(Some(Err("ERROR: input must be valid UTF-8"))),
    }
}

fn read_utf16_line<R: BufRead>(
    reader: &mut R,
    little_endian: bool,
    max_bytes: usize,
) -> io::Result<Option<Result<String, &'static str>>> {
    let mut units = Vec::new();
    let mut pending = None;
    let mut overflow = false;
    let mut saw_byte = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if !saw_byte && pending.is_none() {
                return Ok(None);
            }
            if pending.is_some() {
                return Ok(Some(Err("ERROR: input must be valid UTF-8")));
            }
            return finish_utf16_line(units, overflow, max_bytes);
        }
        let mut index = 0;
        while index < available.len() {
            saw_byte = true;
            let byte = available[index];
            index += 1;
            let unit = match pending.take() {
                None => {
                    pending = Some(byte);
                    continue;
                }
                Some(first) if little_endian => u16::from_le_bytes([first, byte]),
                Some(first) => u16::from_be_bytes([first, byte]),
            };
            if unit == u16::from(b'\n') {
                reader.consume(index);
                return finish_utf16_line(units, overflow, max_bytes);
            }
            if !overflow {
                units.push(unit);
                if units.len() * 2 > max_bytes + 2 {
                    overflow = true;
                    units.clear();
                }
            }
        }
        let consumed = available.len();
        reader.consume(consumed);
    }
}

fn finish_utf16_line(
    units: Vec<u16>,
    overflow: bool,
    max_bytes: usize,
) -> io::Result<Option<Result<String, &'static str>>> {
    if overflow {
        return Ok(Some(Err("Limit")));
    }
    match String::from_utf16(&units) {
        Ok(line) if line.len() > max_bytes => Ok(Some(Err("Limit"))),
        Ok(line) => Ok(Some(Ok(line))),
        Err(_) => Ok(Some(Err("ERROR: input must be valid UTF-8"))),
    }
}

fn run_interactive<R: BufRead, W: Write>(
    machine: &salmon_lang::Machine,
    mut reader: R,
    mut writer: W,
) -> io::Result<()> {
    writeln!(writer, "Salmon — {}", machine.name())?;

    let encoding = detect_interactive_encoding(&mut reader)?;
    if matches!(
        encoding,
        InteractiveEncoding::Utf16Le | InteractiveEncoding::Utf16Be
    ) {
        let mut bom = [0; 2];
        reader.read_exact(&mut bom)?;
    }

    let mut first_line = true;
    loop {
        write!(writer, "> ")?;
        writer.flush()?;

        let Some(line) = read_interactive_line(&mut reader, encoding, 65536)? else {
            return Ok(());
        };
        let line = match line {
            Ok(line) => line,
            Err("Limit") => {
                writeln!(writer, "Limit")?;
                continue;
            }
            Err(error) => {
                writeln!(writer, "{error}")?;
                continue;
            }
        };

        let line = line.strip_suffix('\n').unwrap_or(&line);
        let line = line.strip_suffix('\r').unwrap_or(line);
        // PowerShell 5.1 with `$OutputEncoding` UTF-8 can send two BOMs at the start of a pipe.
        let line = if first_line {
            first_line = false;
            line.trim_start_matches('\u{feff}')
        } else {
            line
        };
        if line.len() > 65536 {
            writeln!(writer, "Limit")?;
            continue;
        }
        if line == ":quit" {
            return Ok(());
        }

        match input::parse_input(line, machine.alphabet()) {
            Ok(input) => writeln!(
                writer,
                "{}",
                match evaluate_machine(machine, &input) {
                    Eval::Accept => "OK".into(),
                    Eval::Reject => "NOT".into(),
                    Eval::Produced(text) => text,
                    Eval::Stuck => "STUCK".into(),
                    Eval::Limit => "Limit".into(),
                }
            )?,
            Err(error) => writeln!(writer, "ERROR: {error}")?,
        }
    }
}

fn load_source(path: &OsString) -> Result<(String, String), ExitCode> {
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
        .to_string_lossy()
        .into_owned();
    Ok((source_name, source))
}

fn load_machine(
    path: &OsString,
    invalid_automaton_exit: u8,
) -> Result<salmon_lang::Machine, ExitCode> {
    let (source_name, source) = load_source(path)?;
    match salmon_lang::parse_machine(&source_name, &source) {
        Ok(machine) => Ok(machine),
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

fn load_automaton(
    path: &OsString,
    invalid_automaton_exit: u8,
) -> Result<salmon_lang::Automaton, ExitCode> {
    let machine = load_machine(path, invalid_automaton_exit)?;
    machine.finite().cloned().ok_or_else(|| {
        report_error!("error: this command accepts only dfa, nfa or enfa");
        ExitCode::from(2)
    })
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
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(io::Error::other("file exceeds size limit"));
    }
    // PowerShell 5.1 writes UTF-16 LE with a BOM when redirecting with `>`.
    if matches!(bytes.as_slice(), [0xff, 0xfe, ..] | [0xfe, 0xff, ..]) {
        return Err(io::Error::other(
            "the file is saved as UTF-16; save it as UTF-8 and try again",
        ));
    }
    let text = String::from_utf8(bytes).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "stream did not contain valid UTF-8",
        )
    })?;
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
            .and_then(|s| salmon_lang::import_machine_json(&s))
            .and_then(|m| salmon_lang::emit_machine(&m))
    } else {
        let m = match load_machine(path, 2) {
            Ok(m) => m,
            Err(e) => return e,
        };
        if cmd == "fmt" {
            salmon_lang::emit_machine(&m)
        } else {
            salmon_lang::export_machine_json(&m)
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
        Some("Accepted" | "Produced") => 0,
        Some("Rejected" | "Stuck") => 1,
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

enum Eval {
    Accept,
    Reject,
    Produced(String),
    Stuck,
    Limit,
}

fn evaluate_machine(machine: &salmon_lang::Machine, word: &[salmon_lang::Symbol]) -> Eval {
    use salmon_lang::{Limits, MachineSession, Outcome, Session};
    if let Some(automaton) = machine.finite() {
        let mut session = match Session::new(automaton, word, Limits::default()) {
            Ok(session) => session,
            Err(_) => return Eval::Reject,
        };
        while session.current().outcome == Outcome::Running {
            session.step();
        }
        return match session.current().outcome {
            Outcome::Accepted => Eval::Accept,
            Outcome::Rejected => Eval::Reject,
            _ => Eval::Limit,
        };
    }
    let mut session = match MachineSession::new(machine, word, Limits::default()) {
        Ok(session) => session,
        Err(_) => return Eval::Reject,
    };
    while session.current().outcome == Outcome::Running {
        session.step();
    }
    match session.current().outcome {
        Outcome::Accepted => Eval::Accept,
        Outcome::Rejected => Eval::Reject,
        Outcome::Produced => Eval::Produced(format_output(
            session.current().output.as_deref().unwrap_or(&[]),
        )),
        Outcome::Stuck => Eval::Stuck,
        _ => Eval::Limit,
    }
}

fn format_output(symbols: &[String]) -> String {
    if symbols.iter().all(|s| s.chars().count() == 1) {
        symbols.concat()
    } else {
        symbols.join(" ")
    }
}
