//! Automatisation du projet, lancée par `cargo xtask <tâche>`.
//!
//! - `check` passe tous les contrôles de la CI et n'affiche que les échecs : un agent reçoit une
//!   réponse courte et exploitable au lieu de milliers de lignes de compilation.
//! - `release <patch|minor|major>` replie `changelog/unreleased/` dans `changelog/releases.toml` et
//!   monte la version du workspace.
//! - `api-diff <v1> <v2>` compare les réponses GET du site v1 et du site v2 (forme, ou valeurs).

mod api_diff;
mod release;

use std::{
    env,
    path::Path,
    process::{Command, ExitCode},
};

/// Lignes affichées pour une étape en échec (la fin contient l'essentiel).
const SHOWN_LINES: usize = 80;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["check"] => check(),
        ["release", level] => match release::run(level) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("release: {error}");
                ExitCode::FAILURE
            }
        },
        ["api-diff", rest @ ..] => match api_diff::run(rest) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(error) => {
                eprintln!("api-diff: {error}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: cargo xtask check | cargo xtask release <patch|minor|major>");
            eprintln!("       {}", api_diff::USAGE);
            ExitCode::FAILURE
        }
    }
}

fn check() -> ExitCode {
    let mut steps: Vec<(&str, Command)> = vec![
        // `-l` liste seulement les fichiers mal formatés ; `cargo fmt --all` les corrige.
        ("fmt", cargo(&["fmt", "--all", "--", "--check", "-l"])),
        (
            "clippy",
            cargo(&[
                "clippy",
                "--workspace",
                "--all-targets",
                "--quiet",
                "--",
                "-D",
                "warnings",
            ]),
        ),
        ("test", cargo(&["test", "--workspace", "--quiet"])),
    ];
    if Path::new("web/package.json").exists() {
        let mut typecheck = Command::new("npm");
        typecheck.args(["--prefix", "web", "run", "--silent", "check"]);
        steps.push(("web", typecheck));
    }

    let mut failed = false;
    for (name, mut command) in steps {
        match command.output() {
            Ok(output) if output.status.success() => eprintln!("ok   {name}"),
            Ok(output) => {
                failed = true;
                eprintln!("FAIL {name}");
                let text = [output.stdout, output.stderr].concat();
                let text = String::from_utf8_lossy(&text);
                let lines: Vec<&str> = text.lines().collect();
                for line in &lines[lines.len().saturating_sub(SHOWN_LINES)..] {
                    eprintln!("     {line}");
                }
            }
            Err(error) => {
                failed = true;
                eprintln!("FAIL {name}: {error}");
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn cargo(args: &[&str]) -> Command {
    let mut command = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    command.args(args).env("CARGO_TERM_COLOR", "never");
    command
}
