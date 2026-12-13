//! Lane 8 Wave-46 (sec46): SYS_TCB_CONFIGURE census --
//! every configure call site in init/src, its task (TCB
//! argument), and whether the vspace-root (arg 4) and
//! cspace-root (arg 5) arguments are literal zero
//! (kernel: keep target current root) or explicit.
//! Asserts are POST-F1 (flipped by the wave46 integrator
//! when F1 landed): ten cspace-zero sites (eight
//! both-roots-zero) across seven distinct TCBs, and the
//! VFS server is no longer among them -- its SpawnTask
//! configure passes the dedicated cspace root
//! CPTR_VFS_SERVER_CSPACE_ROOT (2103, radix 6), and the
//! serve path runs on server-local slots
//! VFS_SERVER_RECV_SLOT (1) / VFS_SERVER_SEND_SLOT (2),
//! never the init-root parents 2101/2102. Verdict on the
//! single-zero-root claim remains DENIED as stated: ten
//! cspace-zero sites, not one.
//! Historical note: as first written at base e9891baf3
//! (pre-F1) this file pinned eleven cspace-zero sites
//! (nine both-roots-zero) across eight TCBs, with the VFS
//! server the only zero-root configure in the
//! boot_vfs_server SpawnTask arm and the serve path on
//! parents 2101/2102; those baselines flipped with F1.
//! Test-only; TESTED only, never BOOTED.

use crate::source_pins;
use std::collections::BTreeSet;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor must exist after offset"))
        + from
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor must exist"))
}

/// Parse every `tcb_configure(`/`tcb_configure_with_args(` call
/// in `src` (definitions excluded) into
/// (tcb_arg, vspace_arg_is_zero, cspace_arg_is_zero), in source
/// order. Args split at paren-depth-0 commas; a trailing
/// `// comment` is stripped per arg before judging zero.
/// Signature: (tcb, entry, stack, vspace_root, cspace_root, ..).
fn configure_calls(src: &str) -> Vec<(String, bool, bool)> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let rest = &src[i..];
        let hit = ["tcb_configure_with_args(", "tcb_configure("]
            .iter()
            .find_map(|n| rest.find(n).map(|p| (p, n.len())));
        let Some((off, nlen)) = hit else { break };
        let start = i + off;
        // Skip definitions: `fn tcb_configure(`.
        if src[..start].ends_with("fn ") {
            i = start + nlen;
            continue;
        }
        let args_start = start + nlen;
        let mut depth = 1usize;
        let mut j = args_start;
        while j < bytes.len() && depth > 0 {
            match bytes[j] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            if depth > 0 {
                j += 1;
            }
        }
        let inner = &src[args_start..j];
        let mut args: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut d = 0i32;
        for c in inner.chars() {
            match c {
                '(' => {
                    d += 1;
                    cur.push(c);
                }
                ')' => {
                    d -= 1;
                    cur.push(c);
                }
                ',' if d == 0 => {
                    args.push(cur.trim().to_string());
                    cur = String::new();
                }
                _ => cur.push(c),
            }
        }
        if !cur.trim().is_empty() {
            args.push(cur.trim().to_string());
        }
        let clean = |a: &str| -> String {
            // Drop `//` to end-of-line per line, keep later lines:
            // KB-site args look like `// inherits...\n0`.
            a.lines()
                .map(|ln| ln.split("//").next().unwrap_or(ln))
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert!(args.len() >= 5, "configure call needs >=5 args: {args:?}");
        let tcb = clean(&args[0]);
        let vs_zero = clean(&args[3]) == "0";
        let cs_zero = clean(&args[4]) == "0";
        out.push((tcb, vs_zero, cs_zero));
        i = j + 1;
    }
    out
}

// ---------------------------------------------------------------------
// (1) Full census: 20 call sites (18 main + 2 loader), arg4/arg5
// zero-vs-explicit per site, in source order. Only 2 direct
// SYS_TCB_CONFIGURE spellings exist in init/src, both helpers
// in runtime.rs.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_sec_tcb_configure_census_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let loader = source_pins::read_anchor("init/src/loader.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    assert_eq!(count(&main, "tcb_configure("), 18, "main configure census (wave46)");
    assert_eq!(count(&main, "tcb_configure_with_args("), 0, "main with_args census (wave46)");
    assert_eq!(count(&loader, "tcb_configure("), 0, "loader legacy census (wave46)");
    assert_eq!(count(&loader, "tcb_configure_with_args("), 2, "loader with_args census (wave46)");
    assert_eq!(count(&runtime, "SYS_TCB_CONFIGURE"), 2, "direct syscall spellings in runtime helpers (wave46)");
    assert_eq!(count(&main, "SYS_TCB_CONFIGURE"), 0, "no direct spelling in main (wave46)");
    assert_eq!(count(&loader, "SYS_TCB_CONFIGURE"), 0, "no direct spelling in loader (wave46)");

    let m = configure_calls(&main);
    let expected_main: Vec<(&str, bool, bool)> = vec![
        ("CPTR_AUX_TCB_CROSS", true, false),
        ("CPTR_AUX_TCB_MANAGED", true, true),
        ("CPTR_TEST_REGISTRY_TCB", false, false),
        ("CPTR_ECHO_TCB", false, false),
        ("CPTR_ECHO_TCB", false, false),
        ("vfs_boot::CPTR_VFS_TCB", true, false),
        ("CPTR_AUX_TCB_TEST", true, true),
        ("CPTR_AUX_TCB_MANAGED", true, true),
        ("CPTR_AUX_TCB_MANAGED", true, true),
        ("CPTR_AUX_TCB_MANAGED", true, true),
        ("CPTR_P7_FAST_TCB", true, true),
        ("CPTR_AI_TCB", true, true),
        ("CPTR_P8_TEST_TCB", false, true),
        ("CPTR_P5_TEST_TCB", false, true),
        ("CPTR_KB_TCB", true, true),
        ("CPTR_SHMEM_TCB", false, false),
        ("CPTR_CON_TCB", false, false),
        ("CPTR_SHELL_TCB", false, false),
    ];
    assert_eq!(m.len(), 18, "main parsed configure census (wave46)");
    for (got, want) in m.iter().zip(expected_main.iter()) {
        assert_eq!(
            (got.0.as_str(), got.1, got.2),
            *want,
            "main configure row (tcb, vs0, cs0) (wave46)"
        );
    }

    let l = configure_calls(&loader);
    assert_eq!(l.len(), 2, "loader parsed configure census (wave46)");
    for got in &l {
        assert_eq!(got, &("tcb_slot".to_string(), false, false), "loader configure row explicit roots (wave46)");
    }

    let all: Vec<&(String, bool, bool)> = m.iter().chain(l.iter()).collect();
    assert_eq!(all.len(), 20, "total configure census (wave46)");
    assert_eq!(all.iter().filter(|r| r.2).count(), 10, "cspace-zero census (wave46, post-F1: VFS explicit)");
    assert_eq!(all.iter().filter(|r| !r.2).count(), 10, "cspace-explicit census (wave46, post-F1)");
    assert_eq!(all.iter().filter(|r| r.1 && r.2).count(), 8, "both-roots-zero census (wave46, post-F1)");
    assert_eq!(all.iter().filter(|r| r.1 && !r.2).count(), 2, "vspace-zero/cspace-explicit census: cross worker + VFS server F1 root (wave46)");
    assert_eq!(all.iter().filter(|r| !r.1 && r.2).count(), 2, "vspace-explicit/cspace-zero census: P8+P5 test TCBs (wave46)");
}

// ---------------------------------------------------------------------
// (2) VFS site + DENY verdict: the boot_vfs_server SpawnTask
// configure is (vspace 0, cspace F1 server root) on
// CPTR_VFS_TCB, but ten cspace-zero sites span seven distinct
// TCBs, so "ONLY zero-root inheriting init cspace" stays
// false as a whole-tree claim.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_sec_vfs_zero_root_site_and_deny_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");

    let boot = window(&main, "fn boot_vfs_server() {", "fn sender_loop(");
    let boot_calls = configure_calls(boot);
    assert_eq!(boot_calls.len(), 1, "boot_vfs_server configure census (wave46)");
    assert_eq!(
        boot_calls[0],
        ("vfs_boot::CPTR_VFS_TCB".to_string(), true, false),
        "VFS SpawnTask configure vspace zero, cspace explicit F1 server root (wave46)"
    );
    let spawn = window(&boot, "Step::SpawnTask =>", "Step::GrantShellCap =>");
    assert_eq!(count(&spawn, "tcb_configure("), 1, "SpawnTask arm configure census (wave46)");
    assert!(
        spawn.contains("keyboard-driver pattern for the vspace")
            || boot.contains("keyboard-driver pattern for the vspace"),
        "VFS spawn keyboard-pattern vspace comment (wave46 F1)"
    );
    assert!(
        spawn.contains("CPTR_VFS_SERVER_CSPACE_ROOT"),
        "VFS spawn arm names the F1 server root (wave46)"
    );

    // DENY arithmetic: cspace-zero sites are 10, not 1 (post-F1).
    let all = configure_calls(&main);
    let zero_cs: Vec<&(String, bool, bool)> = all.iter().filter(|r| r.2).collect();
    assert_eq!(zero_cs.len(), 10, "cspace-zero sites deny single-zero-root claim (wave46, post-F1)");
    assert!(zero_cs.len() != 1, "single-zero-root claim denied by census (wave46)");
    let distinct: BTreeSet<&str> = zero_cs.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(distinct.len(), 7, "distinct cspace-zero TCB census (wave46, post-F1: VFS left the set)");
    for want in [
        "CPTR_AUX_TCB_MANAGED",
        "CPTR_AUX_TCB_TEST",
        "CPTR_P7_FAST_TCB",
        "CPTR_AI_TCB",
        "CPTR_P8_TEST_TCB",
        "CPTR_P5_TEST_TCB",
        "CPTR_KB_TCB",
    ] {
        assert!(distinct.contains(want), "cspace-zero TCB present: {want} (wave46)");
    }
    // Both-zero sites: 8 across 5 distinct TCBs post-F1 (P8/P5 excluded:
    // explicit vspace, zero cspace).
    let both0: Vec<&(String, bool, bool)> = all.iter().filter(|r| r.1 && r.2).collect();
    assert_eq!(both0.len(), 8, "both-roots-zero sites (wave46, post-F1)");
    let distinct_both0: BTreeSet<&str> = both0.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(distinct_both0.len(), 5, "distinct both-zero TCB census (wave46, post-F1)");
}

// ---------------------------------------------------------------------
// (3) Zero semantics: kernel CONFIGURE arm documents R10/R8
// zero as keep-target-current-root, which is what makes every
// arg-5 literal 0 above an inherit of the target's current
// (init-created) cspace root.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_sec_zero_root_keep_semantics_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(
        count(&sys, "R10 = vspace root phys (0 => keep target current vspace)"),
        1,
        "vspace zero-keep wording census (wave46)"
    );
    assert_eq!(
        count(&sys, "R8  = cspace root CPtr (0 => keep target current cspace root)"),
        1,
        "cspace zero-keep wording census (wave46)"
    );
}

// ---------------------------------------------------------------------
// (4) Serve-path post-F1 shape: vfs_server_serve_one receives
// on server-local VFS_SERVER_RECV_SLOT (1) x2 and sends on
// server-local VFS_SERVER_SEND_SLOT (2) x2, recv first; no
// literal slot spellings; 2103 / server-root const present.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_sec_serve_parent_slots_baseline_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    let loader = source_pins::read_anchor("init/src/loader.rs");

    let serve = window(
        &main,
        "fn vfs_server_serve_one() {",
        "extern \"C\" fn vfs_server_thread_entry",
    );
    assert_eq!(count(&serve, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"), 2, "serve recv on server-local 1 via slot const (wave46 F1)");
    assert_eq!(count(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "serve send on server-local 2 via slot const (wave46 F1)");
    assert!(
        idx(&serve, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT")
            < idx(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"),
        "serve order recv first, send second (wave46)"
    );
    assert_eq!(count(&main, "recv_word(2101"), 0, "no literal 2101 recv in main (wave46)");
    assert_eq!(count(&main, "send_words(2102"), 0, "no literal 2102 send in main (wave46)");

    for needle in [
        "pub const CPTR_VFS_TCB: u64 = 2100;",
        "pub const CPTR_VFS_ENDPOINT: u64 = 2101;",
        "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;",
    ] {
        assert!(boot.contains(needle), "VFS block const: {needle} (wave46)");
    }
    assert_eq!(count(&boot, "2103"), 1, "slot 2103 definition census in vfs_boot (wave46 F1)");
    assert_eq!(count(&main, "2103"), 0, "no literal 2103 in main (wave46 F1)");
    assert_eq!(count(&runtime, "2103"), 0, "no literal 2103 in runtime (wave46 F1)");
    assert_eq!(count(&loader, "2103"), 0, "no literal 2103 in loader (wave46 F1)");
    assert_eq!(count(&boot, "CPTR_VFS_SERVER_CSPACE_ROOT"), 3, "server-root const census in vfs_boot (wave46 F1)");
    assert_eq!(count(&main, "CPTR_VFS_SERVER_CSPACE_ROOT"), 4, "server-root const census in main (wave46 F1)");
    assert_eq!(2102 + 1, 2103, "2103 is next-free after 2102 block end (wave46)");
}
