use std::{
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::Parser;
use rustyline::{DefaultEditor, error::ReadlineError};
use takolisp_vm::{Vm, val::Val};

const PROMPT: &str = "λ ";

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
    match cli.script {
        Some(path) => run_file(&path, &mut std::io::stderr()),
        None => {
            if let Err(err) = run_repl() {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
    }
}

fn run_file(path: &Path, err_out: &mut impl Write) -> ExitCode {
    let mut vm = Vm::new();
    match vm.load_file(path) {
        Ok(_) => ExitCode::SUCCESS,
        Err(err) => {
            let _ = writeln!(err_out, "error: {}", err.formatted(&vm));
            ExitCode::FAILURE
        }
    }
}

fn run_repl() -> rustyline::Result<()> {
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
                    Ok(Val::Undefined) => println!(""),
                    Ok(val) => println!("{}", val.formatted(vm.heap())),
                    Err(err) => eprintln!("error: {}", err.formatted(&vm)),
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
        let status = run_file(&main_path, &mut err_buf);

        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(status, ExitCode::SUCCESS);
        assert!(err_buf.is_empty());
    }
}
