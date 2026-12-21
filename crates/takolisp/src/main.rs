use std::{
    ffi::OsStr,
    io::{IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::Parser;
use rustyline::{DefaultEditor, error::ReadlineError};
use takolisp_vm::{Vm, val::Val};

const PROMPT: &str = "λ ";
const ERROR_PREFIX_COLOR: &str = "\x1b[1;31merror:\x1b[0m";

fn should_colorize(is_tty: bool, no_color: Option<&OsStr>) -> bool {
    is_tty && no_color.is_none_or(OsStr::is_empty)
}

fn error_prefix(color: bool) -> &'static str {
    if color { ERROR_PREFIX_COLOR } else { "error:" }
}

#[derive(Debug, PartialEq, Eq, Parser)]
#[command(
    name = "takolisp",
    version,
    about = "Run a Takolisp script or start an interactive REPL"
)]
struct Cli {
    /// Path to a Takolisp script to execute (starts the REPL if omitted).
    script: Option<PathBuf>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let color = should_colorize(
        std::io::stderr().is_terminal(),
        std::env::var_os("NO_COLOR").as_deref(),
    );
    match cli.script {
        Some(path) => run_file(&path, &mut std::io::stderr(), color),
        None => {
            if let Err(err) = run_repl(color) {
                eprintln!("{} {err}", error_prefix(color));
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
    }
}

fn run_file(path: &Path, err_out: &mut impl Write, color: bool) -> ExitCode {
    let mut vm = Vm::new();
    match vm.load_file(path) {
        Ok(_) => ExitCode::SUCCESS,
        Err(err) => {
            let _ = writeln!(
                err_out,
                "{} {}",
                error_prefix(color),
                err.formatted(&vm).with_color(color)
            );
            ExitCode::FAILURE
        }
    }
}

fn run_repl(color: bool) -> rustyline::Result<()> {
    let mut editor = DefaultEditor::new()?;
    let mut vm = Vm::new();
    loop {
        match editor.readline(PROMPT) {
            Ok(line) => {
                if line.trim().is_empty() {
                    continue;
                }
                editor.add_history_entry(line.as_str())?;
                match vm.eval_str(&line) {
                    Ok(Val::Undefined) => println!(),
                    Ok(val) => println!("{}", val.formatted(vm.heap())),
                    Err(err) => {
                        eprintln!(
                            "{} {}",
                            error_prefix(color),
                            err.formatted(&vm).with_color(color)
                        );
                    }
                }
            }
            Err(ReadlineError::Interrupted) => continue,
            Err(ReadlineError::Eof) => break,
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn run_file_resolves_relative_imports_from_script_directory() {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("takolisp_main_rel_{pid}"));
        std::fs::create_dir_all(&dir).unwrap();
        let helper_path = dir.join("helper.tl");
        let main_path = dir.join("main.tl");
        std::fs::write(&helper_path, "(define answer 42)").unwrap();
        std::fs::write(
            &main_path,
            r#"(import "helper.tl" as h) (if (= h.answer 42) 0 missing)"#,
        )
        .unwrap();

        let mut err_buf = Vec::new();
        let status = run_file(&main_path, &mut err_buf, false);

        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(status, ExitCode::SUCCESS);
        assert!(err_buf.is_empty());
    }

    #[test]
    fn should_colorize_respects_tty_and_no_color() {
        assert!(should_colorize(true, None));
        assert!(should_colorize(true, Some(OsStr::new(""))));
        assert!(!should_colorize(false, None));
        assert!(!should_colorize(true, Some(OsStr::new("1"))));
    }

    #[test]
    fn run_file_colorizes_error_output_only_when_enabled() {
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("takolisp_main_color_{pid}.tl"));
        std::fs::write(&path, "(define m.x 1)").unwrap();

        let mut plain_buf = Vec::new();
        let plain_status = run_file(&path, &mut plain_buf, false);
        let mut color_buf = Vec::new();
        let color_status = run_file(&path, &mut color_buf, true);

        let _ = std::fs::remove_file(&path);

        assert_eq!(plain_status, ExitCode::FAILURE);
        assert_eq!(color_status, ExitCode::FAILURE);

        let plain = String::from_utf8(plain_buf).unwrap();
        let colored = String::from_utf8(color_buf).unwrap();
        assert!(plain.starts_with("error: parse error:"));
        assert!(!plain.contains('\x1b'));
        assert!(colored.starts_with("\x1b[1;31merror:\x1b[0m "));
        assert!(colored.contains("parse error: invalid define target"));
        assert!(!colored.contains("error: error:"));
    }
}
