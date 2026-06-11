//! odd-profile — a keyboard-first launcher for Chromium browser profiles.
//!
//! M1 ships a debug CLI exercising the core engine (discovery, profile parsing,
//! launching). The libcosmic GUI is layered on top in M2.
//!
//! Usage:
//!   odd-profile                         list all browsers and profiles
//!   odd-profile launch <browser-id> <profile-dir>   launch a specific profile

mod app;
mod discovery;
mod launch;
mod profile;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    match args.first().map(String::as_str) {
        // No args → launch the GUI. Sub-commands keep the M1 debug CLI.
        None => match app::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("GUI error: {e}");
                ExitCode::FAILURE
            }
        },
        Some("list") => cmd_list(),
        Some("launch") => cmd_launch(&args[1..]),
        Some("-h") | Some("--help") | Some("help") => {
            print_help();
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("unknown command: {other}\n");
            print_help();
            ExitCode::FAILURE
        }
    }
}

fn print_help() {
    println!("odd-profile — Chromium profile launcher\n");
    println!("USAGE:");
    println!("  odd-profile                              open the GUI launcher");
    println!("  odd-profile list                         list browsers and profiles");
    println!("  odd-profile launch <browser-id> <dir>    launch a profile directory");
    println!("\nEXAMPLE:");
    println!("  odd-profile launch chromium \"Profile 2\"");
}

fn cmd_list() -> ExitCode {
    let browsers = discovery::discover();
    if browsers.is_empty() {
        println!("No chromium-based browsers found.");
        return ExitCode::SUCCESS;
    }

    for b in &browsers {
        println!("\n{}  [{}]", b.display_name, b.id);
        println!("  config: {}", b.config_dir.display());
        match profile::load_profiles(b) {
            Ok(profiles) if profiles.is_empty() => println!("  (no profiles)"),
            Ok(profiles) => {
                for p in profiles {
                    println!("  • {:<20} ({})", p.name, p.dir_key);
                }
            }
            Err(e) => println!("  ! could not read profiles: {e}"),
        }
    }
    ExitCode::SUCCESS
}

fn cmd_launch(args: &[String]) -> ExitCode {
    let (Some(browser_id), Some(dir_key)) = (args.first(), args.get(1)) else {
        eprintln!("usage: odd-profile launch <browser-id> <profile-dir>");
        return ExitCode::FAILURE;
    };

    let browsers = discovery::discover();
    let Some(browser) = browsers.iter().find(|b| &b.id == browser_id) else {
        eprintln!("no browser with id '{browser_id}'. Run `odd-profile list`.");
        return ExitCode::FAILURE;
    };

    let profiles = match profile::load_profiles(browser) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(prof) = profiles.iter().find(|p| &p.dir_key == dir_key) else {
        eprintln!("no profile dir '{dir_key}' in {browser_id}.");
        return ExitCode::FAILURE;
    };

    match launch::launch(browser, prof) {
        Ok(()) => {
            println!(
                "launched {} → {} ({})",
                browser.display_name, prof.name, prof.dir_key
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("failed to launch: {e}");
            ExitCode::FAILURE
        }
    }
}
