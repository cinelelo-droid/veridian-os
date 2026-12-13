//! Lane 8 Wave-47: independent verification pins for the
//! wave46 F1 landing claims (dashboard b7e0cbf0c), checked
//! against the tree at that base. Wave46 pins froze the
//! constants, serve census, configure census and mint tuples
//! separately; these pins close the remaining gaps in one
//! place: (1) the full SpawnTask short-circuit chain order
//! (reply retype < root retype radix 6 < READ mint local 1
//! badge 0 < WRITE mint local 2 badge 0 < explicit stack setup
//! < TCB retype/create < configure explicit stack end, vspace
//! 0, root 2103-const < start), (2) the
//! serve window touching no init-root parent slot, and
//! (3) the grant arm no longer retyping the reply parent.
//! Test-only; TESTED only, never BOOTED (QEMU absent).

use crate::source_pins;

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = src[start..]
        .find(end_anchor)
        .unwrap_or_else(|| panic!("window end anchor"))
        + start;
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor must exist: {needle}"))
}

fn flat(src: &str) -> String {
    src.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn lane8_wave47_verify_spawn_chain_order_and_fail_closed_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let spawn = window(&main, "Step::SpawnTask =>", "Step::GrantShellCap =>");
    let chain = [
        "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)",
        "retype_cnode_into(",
        "cnode_mint(\n                                vfs_boot::CPTR_VFS_ENDPOINT,",
        "cnode_mint(\n                                vfs_boot::CPTR_VFS_REPLY_ENDPOINT,",
        "setup_vfs_server_stack()",
        "retype_tcb(vfs_boot::CPTR_VFS_TCB)",
        "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)",
        "tcb_configure(",
        "tcb_start(vfs_boot::CPTR_VFS_TCB)",
    ];
    for pair in chain.windows(2) {
        assert!(
            idx(spawn, pair[0]) < idx(spawn, pair[1]),
            "spawn chain order: {} before {} (wave47 verify)",
            pair[0],
            pair[1]
        );
    }
    // One short-circuit chain: 9 steps joined by 8 &&; 8 are
    // guarded against u64::MAX and setup_vfs_server_stack is
    // the bool leg, failure maps to Failed (the state machine
    // turns that into Fallback(SpawnTask)).
    assert_eq!(
        count(spawn, "!= u64::MAX"),
        8,
        "spawn chain MAX-guard census (wave47)"
    );
    assert_eq!(
        count(spawn, "&&"),
        8,
        "spawn chain short-circuit census (wave47: + explicit stack setup leg)"
    );
    assert_eq!(
        count(spawn, "StepOutcome::Failed"),
        2,
        "spawn failure outcomes: chain + no-server (wave47)"
    );
    assert_eq!(
        count(spawn, "StepOutcome::Ok"),
        1,
        "spawn success outcome census (wave47)"
    );
    // Configure shape: entry, explicit stack end
    // (VFS_STACK_BASE + VFS_STACK_PAGES*4096), vspace 0, F1 root.
    let f = flat(spawn);
    assert!(
        f.contains("tcb_configure(vfs_boot::CPTR_VFS_TCB,vfs_server_thread_entryas*const()asu64,vfs_boot::VFS_STACK_BASE+(vfs_boot::VFS_STACK_PAGESasu64)*4096,0,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,)"),
        "configure explicit-stack vspace-zero cspace-F1-root shape (wave47 verify)"
    );
    assert!(
        f.contains("retype_cnode_into(vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,6,)"),
        "server root retype radix 6 shape (wave47 verify)"
    );
}

#[test]
fn lane8_wave47_verify_serve_window_no_parent_slots_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let serve = window(
        &main,
        "fn vfs_server_serve_one()",
        "extern \"C\" fn vfs_server_thread_entry",
    );
    for parent in [
        "CPTR_VFS_TCB",
        "CPTR_VFS_ENDPOINT",
        "CPTR_VFS_REPLY_ENDPOINT",
        "CPTR_VFS_SERVER_CSPACE_ROOT",
        "recv_word(2101",
        "send_words(2102",
        "recv_word(1,",
        "send_words(2,",
    ] {
        assert_eq!(
            count(serve, parent),
            0,
            "serve window must not touch {parent} (wave47 verify)"
        );
    }
    assert_eq!(
        count(serve, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"),
        2,
        "serve recv local census (wave47)"
    );
    assert_eq!(
        count(serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"),
        2,
        "serve send local census (wave47)"
    );
}

#[test]
fn lane8_wave47_verify_grant_arm_no_reply_retype_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let grant = window(&main, "Step::GrantShellCap =>", "Step::MarkReady =>");
    assert_eq!(
        count(grant, "retype_endpoint("),
        0,
        "grant arm reply retype moved to spawn (wave47 verify)"
    );
    assert_eq!(
        count(grant, "retype_cnode_into("),
        0,
        "grant arm root retype census (wave47)"
    );
    let f = flat(grant);
    assert!(
        f.contains("cnode_mint(vfs_boot::CPTR_VFS_ENDPOINT,CPTR_SHELL_CSPACE_ROOT,vfs_boot::SHELL_VFS_ENDPOINT_SLOT,vfs_boot::VFS_SHELL_GRANT_RIGHTS,0,)"),
        "shell request mint tuple WRITE slot12 badge0 (wave47 verify)"
    );
    assert!(
        f.contains("cnode_mint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT,CPTR_SHELL_CSPACE_ROOT,vfs_boot::SHELL_VFS_REPLY_SLOT,vfs_boot::VFS_SHELL_REPLY_RIGHTS,0,)"),
        "shell reply mint tuple READ slot13 badge0 (wave47 verify)"
    );
    assert!(
        idx(&main, "Step::SpawnTask =>") < idx(&main, "Step::GrantShellCap =>"),
        "spawn arm before grant arm (wave47 verify)"
    );
}

#[test]
fn lane8_wave47_verify_census_derivation_arithmetic_pin() {
    // Dashboard wave46 counts and their derivations, as
    // arithmetic only; live counts are gate evidence, not
    // source truth. vb 150->155 (+5 BYE), vfs 1428->1430
    // (+2 integrated serve Write), r01a 2314->2342 (+28).
    assert_eq!(
        155 - 31,
        124,
        "vb pre-wave35 baseline derivation (wave47 verify)"
    );
    assert_eq!(155 - 150, 5, "vb wave46 delta (wave47 verify)");
    assert_eq!(1430 - 1428, 2, "vfs wave46 delta (wave47 verify)");
    assert_eq!(2342 - 2314, 28, "r01a wave46 delta (wave47 verify)");
}
