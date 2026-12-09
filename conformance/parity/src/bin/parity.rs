//! `parity <first> <second> [--strict-reason] [--exclude <prefix>]…`
//!
//! Compares two `*-CONF` verdict tables (ARCH-DECISION-3 R-LDD-7 step 2).
//! Exit codes: `0` identical, `1` divergent, `2` refused/unusable input.

use std::process::ExitCode;

use inv_sym_parity::{Parity, Policy, compare, parse};

fn usage() -> ExitCode {
    eprintln!(
        "usage: parity <first-table> <second-table> [--strict-reason] [--exclude <prefix>]…\n\
         Compares two F-CONF verdict tables for provider symmetry (INV-SYM).\n\
         Exits 0 identical, 1 divergent, 2 refused."
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut paths: Vec<String> = Vec::new();
    let mut policy = Policy::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--strict-reason" => policy.strict_reason = true,
            "--exclude" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    eprintln!("parity: --exclude needs a prefix");
                    return usage();
                };
                policy.exclude_prefixes.push(p.clone());
            }
            "-h" | "--help" => return usage(),
            other if other.starts_with("--") => {
                eprintln!("parity: unknown flag {other}");
                return usage();
            }
            other => paths.push(other.to_string()),
        }
        i += 1;
    }
    if paths.len() != 2 {
        return usage();
    }

    let mut tables = Vec::new();
    for path in &paths {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                println!("REFUSED cause=cannot-read {path}: {e}");
                return ExitCode::from(2);
            }
        };
        match parse(&text) {
            Ok(t) => tables.push(t),
            Err(r) => {
                println!("REFUSED source={path} cause={r}");
                return ExitCode::from(2);
            }
        }
    }

    let parity = compare(&tables[0], &tables[1], &policy);
    println!("{}", parity.headline());
    match parity {
        Parity::Identical { .. } => ExitCode::SUCCESS,
        Parity::Divergent { findings, .. } => {
            for finding in findings {
                println!("{finding}");
            }
            ExitCode::from(1)
        }
        Parity::Refused(_) => ExitCode::from(2),
    }
}
