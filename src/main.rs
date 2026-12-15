#![forbid(unsafe_code)]
//! SigmaOS-network-manager2 CLI — live network state via system tools.
//!
//!   nm2 devices                  List network devices (nmcli)
//!   nm2 status                   General + active connection status
//!   nm2 scan                     WiFi scan (nmcli rescan + list)
//!   nm2 connect <ssid> [password PW]   Connect to a WiFi network
//!   nm2 disconnect [dev]         Disconnect device/active connection
//!   nm2 up <dev>                 Bring device up (ip link)
//!   nm2 down <dev>               Bring device down
//!   nm2 ip <dev>                 IPv4/IPv6 addresses for a device
//!   nm2 route                   Routing table
//!
//! Backends: nmcli (preferred), ip (link/address/route fallback).
//! Env overrides: SIGMAOS_NMCLI, SIGMAOS_IP.

use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-network-manager2: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: sigmaos-network-manager2 <command>\n\
         \n\
         commands:\n\
         \x20 devices\n\
         \x20 status\n\
         \x20 scan\n\
         \x20 connect <ssid> [password PW]\n\
         \x20 disconnect [dev]\n\
         \x20 up <dev>\n\
         \x20 down <dev>\n\
         \x20 ip <dev>\n\
         \x20 route";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn nmcli() -> PathBuf {
    std::env::var("SIGMAOS_NMCLI")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("nmcli"))
}

fn ip() -> PathBuf {
    std::env::var("SIGMAOS_IP")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("ip"))
}

/// Run a command, return stdout on success.
fn run(bin: &PathBuf, args: &[&str]) -> Result<String, String> {
    let out = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run {}: {e}", bin.display()))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Run a mutating command, surfacing stderr on failure.
fn run_mut(bin: &PathBuf, args: &[&str]) -> Result<(), String> {
    run(bin, args).map(|_| ())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        help();
    }
    let n = nmcli();
    let i = ip();
    match args[0].as_str() {
        "devices" => {
            // DEVICE TYPE STATE CONNECTION — tab-separated, stable columns.
            match run(&n, &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "dev"]) {
                Ok(out) => {
                    for line in out.lines() {
                        let f: Vec<&str> = line.split(':').collect();
                        if f.len() >= 4 {
                            println!("{:<12} {:<10} {:<12} {}", f[0], f[1], f[2], f[3]);
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(format!("nmcli dev: {e}")),
            }
        }
        "status" => {
            let mut ok = true;
            match run(&n, &["-t", "general", "status"]) {
                Ok(out) => {
                    for line in out.lines() {
                        let f: Vec<&str> = line.split(':').collect();
                        if f.len() >= 2 {
                            println!("{}: {}", f[0], f[1]);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("nmcli general status: {e}");
                    ok = false;
                }
            }
            match run(
                &n,
                &[
                    "-t",
                    "-f",
                    "NAME,UUID,TYPE,DEVICE",
                    "connection",
                    "show",
                    "--active",
                ],
            ) {
                Ok(out) => {
                    println!("\nactive connections:");
                    for line in out.lines() {
                        let f: Vec<&str> = line.split(':').collect();
                        if f.len() >= 4 {
                            println!("  {} ({}) on {}", f[0], f[2], f[3]);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("nmcli active connections: {e}");
                    ok = false;
                }
            }
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "scan" => {
            // Best-effort rescan (may need privileges), then list.
            let _ = run_mut(&n, &["dev", "wifi", "rescan"]);
            match run(
                &n,
                &[
                    "-t",
                    "-f",
                    "SSID,BSSID,SIGNAL,SECURITY,IN-USE",
                    "dev",
                    "wifi",
                    "list",
                ],
            ) {
                Ok(out) => {
                    let mut any = false;
                    for line in out.lines() {
                        let f: Vec<&str> = line.split(':').collect();
                        if f.len() >= 5 && !f[0].is_empty() {
                            any = true;
                            println!(
                                "{:<32} {:<18} {:>4}%  {:<20} {}",
                                f[0],
                                f[1],
                                f[2],
                                f[3],
                                if f[4] == "*" { "*" } else { "" }
                            );
                        }
                    }
                    if !any {
                        println!("(no networks found)");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(format!("nmcli wifi list: {e}")),
            }
        }
        "connect" => {
            let Some(ssid) = args.get(1) else {
                return fail("usage: connect <ssid> [password PW]");
            };
            let mut argv: Vec<String> =
                vec!["dev".into(), "wifi".into(), "connect".into(), ssid.clone()];
            if let Some(pos) = args.iter().position(|a| a == "password") {
                if let Some(pw) = args.get(pos + 1) {
                    argv.push("password".into());
                    argv.push(pw.clone());
                }
            }
            let argv_refs: Vec<&str> = argv.iter().map(String::as_str).collect();
            match run_mut(&n, &argv_refs) {
                Ok(()) => {
                    println!("connected to {ssid}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(format!("connect {ssid}: {e}")),
            }
        }
        "disconnect" => {
            let dev = args.get(1).map(String::as_str);
            let argv: Vec<&str> = match dev {
                Some(d) => vec!["dev", "disconnect", d],
                None => vec!["connection", "down", "--active"],
            };
            match run_mut(&n, &argv) {
                Ok(()) => {
                    println!("disconnected");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(format!("disconnect: {e}")),
            }
        }
        "up" | "down" => {
            let Some(dev) = args.get(1) else {
                return fail(format!("usage: {} <dev>", args[0]));
            };
            let state = if args[0] == "up" { "up" } else { "down" };
            match run_mut(&i, &["link", "set", "dev", dev, state]) {
                Ok(()) => {
                    println!("{dev} is {state}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(format!("ip link set {dev} {state}: {e}")),
            }
        }
        "ip" => {
            let Some(dev) = args.get(1) else {
                return fail("usage: ip <dev>");
            };
            match run(&i, &["-o", "addr", "show", "dev", dev]) {
                Ok(out) => {
                    for line in out.lines() {
                        println!("{line}");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(format!("ip addr show {dev}: {e}")),
            }
        }
        "route" => match run(&i, &["-o", "route", "show"]) {
            Ok(out) => {
                for line in out.lines() {
                    println!("{line}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(format!("ip route: {e}")),
        },
        _ => usage(),
    }
}
