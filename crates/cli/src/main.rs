mod doctor;
use doctor::{run_doctor, tool_plan};
use std::{env, process::ExitCode};

const HELP: &str = "Jarforge 0.1.0 — local-first developer workspace\n\nUsage:\n  jarforge doctor [--json] [--strict]   Inspect installed tools (read-only)\n  jarforge plan [--json]                Show the required and optional tools\n  jarforge --version                   Print the version\n  jarforge --help                      Show this help\n\nDoctor does not authenticate, install tools or modify project files.\n";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("--help" | "-h" | "help") if args.len() <= 1 => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Some("--version" | "-V") if args.len() == 1 => {
            println!("jarforge {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("doctor") if args[1..].iter().all(|a| a == "--json" || a == "--strict") => {
            let json = args.iter().any(|a| a == "--json");
            let strict = args.iter().any(|a| a == "--strict");
            let ready = run_doctor(json);
            if strict && !ready {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            }
        }
        Some("plan") if args[1..].iter().all(|a| a == "--json") => {
            tool_plan(args.iter().any(|a| a == "--json"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Unknown command or option. Run jarforge --help.");
            ExitCode::from(64)
        }
    }
}
