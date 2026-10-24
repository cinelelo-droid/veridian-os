//! Hark lane B5 (K-1) -- kernel->user register hygiene on every return to
//! ring 3.
//!
//! The IPC fastpath return (`syscall_entry` label `20:`) loaded RAX/RSI/
//! RDI/RDX from CPU_LOCAL and RBX/RBP/R12-R15 from the target frame but
//! never touched R8/R9/R10, so the woken thread received whatever
//! `try_fastpath_lookup`'s Rust code left there -- kernel scratch, possibly
//! kernel pointers (a KASLR/info leak), and garbage in R9, which userland
//! reads back as `RecvOutput::extra_caps_count`. The first ring-3 entry of a
//! new thread (`user_mode_trampoline`) likewise carried RCX/RDX/R8-R11 from
//! `execute_switch`'s caller.
//!
//! These source pins require, in each straight-line return window, that
//! every general-purpose register the user can observe is defined. The
//! generic window analysis for all sysretq/iretq sites lives in
//! tools/asm-syscall-clobber-check.py (KERNEL-SYSRET); here we pin the two
//! fixed sites directly at the production sources.

use std::fs;

const SYSCALL_RS: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/arch/x86_64/syscall.rs");
const CONTEXT_RS: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/arch/x86_64/context.rs");

fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
}

/// Asm template instructions (the quoted strings) of the text, in order.
fn instrs(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in body.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix('"') {
            if let Some(end) = rest.find('"') {
                out.push(rest[..end].trim().to_string());
            }
        }
    }
    out
}

fn defined_regs(window: &[String]) -> Vec<&'static str> {
    const GPRS: [(&str, &str); 16] = [
        ("rax", "eax"), ("rbx", "ebx"), ("rcx", "ecx"), ("rdx", "edx"),
        ("rsi", "esi"), ("rdi", "edi"), ("rbp", "ebp"), ("rsp", "esp"),
        ("r8", "r8d"), ("r9", "r9d"), ("r10", "r10d"), ("r11", "r11d"),
        ("r12", "r12d"), ("r13", "r13d"), ("r14", "r14d"), ("r15", "r15d"),
    ];
    let mut out = Vec::new();
    for (r64, r32) in GPRS {
        let hit = window.iter().any(|i| {
            let i = i.to_ascii_lowercase();
            let mov = i.starts_with(&format!("mov {r64},")) || i.starts_with(&format!("pop {r64}"));
            let zero = i == format!("xor {r32}, {r32}") || i == format!("xor {r64}, {r64}");
            mov || zero
        });
        if hit {
            out.push(r64);
        }
    }
    out
}

/// K-1: the fastpath `20:` window (label to sysretq) defines all 16 GPRs,
/// and R8/R9/R10 are zeroed -- the values the slowpath receive ABI gives a
/// fastpath-eligible message (no extra words, no caps).
#[test]
fn fastpath_sysret_defines_every_gpr() {
    let src = read(SYSCALL_RS);
    let all = instrs(&src);
    let start = all.iter().position(|i| i == "20:").expect("fastpath label 20: exists");
    let end = start + all[start..].iter().position(|i| i == "sysretq").expect("sysretq after 20:");
    let window = &all[start + 1..end];
    let defined = defined_regs(window);
    assert_eq!(
        defined.len(),
        16,
        "fastpath SYSRET leaves {:?} undefined (kernel scratch to ring 3)",
        ["rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15"]
            .iter()
            .filter(|r| !defined.contains(r))
            .collect::<Vec<_>>()
    );
    for z in ["xor r8d, r8d", "xor r9d, r9d", "xor r10d, r10d"] {
        assert!(window.iter().any(|i| i == z), "fastpath must `{z}` before sysretq");
    }
    // The scrub must not be dead: no branch out between it and sysretq.
    let first_xor = window.iter().position(|i| i == "xor r8d, r8d").unwrap();
    assert!(
        !window[first_xor..].iter().any(|i| i.starts_with('j') || i.starts_with("call")),
        "no jump/call may sit between the R8-R10 scrub and sysretq"
    );
}

/// K-1 (sibling): the first ring-3 entry defines every GPR except RSP
/// (loaded by iretq from its frame).
#[test]
fn first_user_entry_iretq_defines_every_gpr() {
    let src = read(CONTEXT_RS);
    let start = src
        .find("pub unsafe extern \"C\" fn user_mode_trampoline()")
        .expect("user_mode_trampoline exists");
    let body = &src[start..];
    let all = instrs(&body[..body.find("iretq").expect("iretq in trampoline") + 6]);
    let end = all.iter().position(|i| i == "iretq").unwrap();
    let defined = defined_regs(&all[..end]);
    for r in ["rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15"] {
        assert!(defined.contains(&r), "user_mode_trampoline leaves {r} undefined before iretq");
    }
}
