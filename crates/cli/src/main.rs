mod browser_login;
mod connections;
mod dashboard;
mod doctor;
mod paths;
mod uninstall;
mod verification;
mod workspace;
use doctor::{run_doctor, tool_plan};
use std::{env, process::ExitCode};

const HELP: &str = "Jarforge 0.1.1 — local-first developer workspace\n\nUsage:\n  jarforge doctor [--json] [--strict]   Inspect installed tools (read-only)\n  jarforge plan [--json]                Show the required and optional tools\n  jarforge setup [--port PORT]        Secure local setup dashboard\n  jarforge connect <provider>        Official interactive CLI sign-in\n  jarforge verify <provider>         Read-only provider check\n  jarforge connections               Show last verified connection states\n  jarforge workspace add NAME PATH   Register an existing GitHub repository\n  jarforge workspace list            List registered workspaces\n  jarforge uninstall [--yes]          Plan or remove Jarforge-owned installation\n  jarforge --version                   Print the version\n  jarforge --help                      Show this help\n\nDoctor does not authenticate, install tools or modify project files.\n";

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
        Some("connections") if args.len() == 1 => {
            connections::print_status();
            ExitCode::SUCCESS
        }
        Some("connect" | "verify") if args.len() == 2 => {
            let Some(p) = connections::Provider::parse(&args[1]) else {
                eprintln!("Provider must be github, supabase or vercel.");
                return ExitCode::from(64);
            };
            let result = if args[0] == "connect" {
                connections::connect(p)
            } else {
                connections::verify(p)
            };
            match result {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::from(1),
                Err(e) => {
                    eprintln!("Connection operation failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        Some("workspace") => {
            let result = match args.as_slice() {
                [_, cmd] if cmd == "list" => workspace::list(),
                [_, cmd, name, path] if cmd == "add" => {
                    workspace::add(name, std::path::Path::new(path))
                }
                _ => return ExitCode::from(64),
            };
            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("Workspace operation failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        Some("uninstall") if args.len() == 1 || (args.len() == 2 && args[1] == "--yes") => {
            match uninstall::run(args.len() == 2) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("Uninstall failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        Some("setup") => {
            let port = match args.as_slice() {
                [_] => 0,
                [_, flag, value] if flag == "--port" => match value.parse::<u16>() {
                    Ok(n) => n,
                    Err(_) => return ExitCode::from(64),
                },
                _ => return ExitCode::from(64),
            };
            match dashboard::run(port, 900) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("Setup failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("Unknown command or option. Run jarforge --help.");
            ExitCode::from(64)
        }
    }
}
