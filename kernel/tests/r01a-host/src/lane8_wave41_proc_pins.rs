//! Lane 3 Wave-41 (proc40): partial-grant cleanup verdict.
//!
//! Question: when the wave39 grant mints the WRITE-only shell
//! slot 12 cap and the READ-only slot 13 mint is then refused,
//! is there a body-proven revoke/delete right usable from the
//! init context on that minted child?
//!
//! Verdict: PROVEN, by the local parent revoke cascade — not by
//! any direct foreign-slot revoke, which does not exist. The
//! chain, each link pinned below: init `cnode_revoke` passes a
//! single target slot (`SYS_CNODE_REVOKE`); the kernel handler
//! resolves that slot in the caller's own cspace root
//! (`current_cspace_root`, from the caller thread's TCB); the
//! space body revokes the looked-up cap's CDT node and sweeps
//! every cnode removing caps whose CDT node is no longer valid;
//! and the slot 12 child derives its CDT node from the request
//! parent cap at init slot 2101 (mint body derive). So init
//! revoking its own parent slot sweeps the foreign child.
//!
//! Honest negatives, also pinned: there is no delete syscall
//! and no second-argument foreign cnode addressing in the
//! revoke handler; a direct revoke of slot 12 from init would
//! resolve in the init root (whose slot 12 is the notification
//! cap), never in the shell cspace; revoking the shell root
//! cap does not sweep the child, because ancestry follows
//! derivation, not containment; and the revoke body evaluates
//! no rights bit (no REVOKE-right gate). Collateral, censused
//! behaviorally: the parent cap itself is swept too.
//!
//! Production change (minimal): the grant arm now holds the
//! slot 12 outcome in `endpoint_granted` and, in the refusal
//! branch only when that mint landed, revokes the request
//! parent. The plan is terminally in Fallback on refusal and
//! never retries the grant. No kernel change. QEMU absent:
//! TESTED only.

use crate::cap::capability::{CapRights, CapType, Capability, CDT_NODE_NONE};
use crate::cap::cdt::CDT;
use crate::source_pins;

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

// ---------------------------------------------------------------------
// (1) Behavioral cascade. Boot-shaped fixture (grant_fixture37):
// caller root mirrors init, foreign mirrors shell. Mint slot 12
// from the request parent, then show: caller-root slot 12 revoke
// refuses and leaves the child (no direct foreign addressing);
// shell-root-cap revoke leaves the child (derivation ancestry,
// not containment); request-parent revoke sweeps the child and
// the parent (collateral census), frees exactly two CDT nodes,
// and leaves the slot 13 occupant and reply parent intact.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_parent_revoke_cascades_to_foreign_slot12() {
    let _serial = crate::tests::TEST_LOCK.lock().expect("test lock");
    CDT.lock().init(2048);
    let (mut space, root, foreign) = crate::tests::grant_fixture37();

    // Pre-occupy slot 13 so its survival is observable.
    let occupant = Capability {
        cap_type: CapType::Notification,
        rights: CapRights::READ,
        badge: 0x40CC,
        object_ref: 0x4013,
        cdt_node: CDT_NODE_NONE,
    };
    space
        .test_insert_cap(foreign, 13, occupant)
        .expect("slot 13 occupant");
    let occupant_node = space
        .test_slot_cap(foreign, 13)
        .expect("slot 13 occupant")
        .cdt_node;

    // Grant shape: WRITE-only mint into foreign slot 12 from the
    // request parent at caller slot 2101.
    space
        .test_mint_cap(root, 2101, 2001, 12, CapRights::WRITE, 0)
        .expect("slot 12 mint");
    let child = space.test_slot_cap(foreign, 12).expect("slot 12 child");
    assert_eq!(child.cap_type, CapType::Endpoint);
    assert_eq!(child.object_ref, 77);
    assert_eq!(child.rights.bits(), CapRights::WRITE.bits());
    assert_eq!(child.badge, 0);
    let parent = space.test_slot_cap(root, 2101).expect("request parent");
    assert_ne!(child.cdt_node, CDT_NODE_NONE);
    assert_ne!(child.cdt_node, parent.cdt_node);

    // No direct foreign addressing: revoking slot 12 resolves in
    // the caller root, where this fixture slot is empty, so it
    // refuses and the foreign child is untouched. (In the guest
    // init root slot 12 holds the notification cap instead; the
    // source census below pins that.)
    assert!(
        space.test_revoke_cap(root, 12).is_err(),
        "caller-root slot 12 revoke refuses (empty)"
    );
    let child_after_direct = space
        .test_slot_cap(foreign, 12)
        .expect("foreign child untouched by caller-root slot 12 revoke");
    assert_eq!(child_after_direct.cdt_node, child.cdt_node);

    // Containment is not ancestry: revoking the shell root cap
    // in the caller root leaves the endpoint child live.
    space
        .test_revoke_cap(root, 2001)
        .expect("revoke shell root cap");
    let child_after_root = space
        .test_slot_cap(foreign, 12)
        .expect("child survives shell-root-cap revoke");
    assert_eq!(child_after_root.cdt_node, child.cdt_node);
    assert!(CDT.lock().is_valid(child.cdt_node), "child derivation live");

    // The proven cleanup: revoke the request parent in the
    // caller root. The CDT cascade plus global sweep removes
    // the foreign slot 12 child and the parent cap itself.
    let cdt_before = CDT.lock().count();
    space
        .test_revoke_cap(root, 2101)
        .expect("revoke request parent");
    assert!(
        space.test_slot_cap(foreign, 12).is_none(),
        "foreign slot 12 child swept by parent cascade"
    );
    assert!(
        space.test_slot_cap(root, 2101).is_none(),
        "parent cap swept with its subtree (collateral census)"
    );
    assert!(!CDT.lock().is_valid(child.cdt_node), "child node revoked");
    assert!(!CDT.lock().is_valid(parent.cdt_node), "parent node revoked");
    assert_eq!(
        CDT.lock().count(),
        cdt_before - 2,
        "exactly parent and child CDT nodes freed"
    );

    // Unrelated caps survive the cascade.
    let occupant_after = space
        .test_slot_cap(foreign, 13)
        .expect("slot 13 occupant survives parent cascade");
    assert_eq!(occupant_after.cdt_node, occupant_node);
    assert!(CDT.lock().is_valid(occupant_node), "occupant derivation live");
    assert!(
        space.test_slot_cap(root, 2102).is_some(),
        "reply parent survives request-parent revoke"
    );
    assert!(space.test_slot_cap(foreign, 10).is_some(), "wait notif survives");
    assert!(space.test_slot_cap(foreign, 11).is_some(), "signal notif survives");
}

// ---------------------------------------------------------------------
// (2) Revoke chain census. Init wrapper single-arg, syscall
// number in both ABI homes, no delete syscall, handler resolves
// caller root only (no second-arg foreign addressing), revoke
// body does CDT revoke plus global sweep with no rights gate,
// and the mint body derives the child node from the source —
// the ancestry link the cascade relies on.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_revoke_chain_census_pin() {
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    assert_eq!(count(&runtime, "pub(crate) fn cnode_revoke(target_cptr: u64) -> u64 {"), 1, "init cnode_revoke wrapper census");
    assert_eq!(count(&runtime, "syscall(SYS_CNODE_REVOKE, target_cptr, 0, 0, 0, 0)"), 1, "single-arg revoke syscall census");
    assert_eq!(count(&runtime, "pub(crate) const CPTR_NOTIFICATION: u64 = 12;"), 1, "init root slot 12 is the notification cap (direct revoke of 12 would hit it)");

    let shared = source_pins::read_anchor("shared/src/syscall_abi.rs");
    assert_eq!(count(&shared, "pub const SYS_CNODE_REVOKE: u64 = 23;"), 1, "shared revoke number census");
    assert_eq!(count(&shared, "SYS_CNODE_DELETE"), 0, "no delete syscall in shared ABI");
    let abi = source_pins::read_anchor("kernel/src/syscall/abi.rs");
    assert_eq!(count(&abi, "pub const SYS_CNODE_REVOKE: u64 = 23;"), 1, "kernel revoke number census");
    assert_eq!(count(&abi, "SYS_CNODE_DELETE"), 0, "no delete syscall in kernel ABI");

    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let handler = window(&sys, "SYS_CNODE_REVOKE => {", "SYS_SIGNAL => {");
    assert_eq!(count(&handler, "current_cspace_root()"), 1, "handler caller-root census");
    assert_eq!(count(&handler, "revoke_cap_in_slot(root.object_ref, frame.rdi)"), 1, "handler revoke call census");
    assert_eq!(count(&handler, "frame.rsi"), 0, "no second-arg foreign addressing in revoke handler");
    assert_eq!(count(&handler, "dest_cnode"), 0, "no dest cnode in revoke handler");

    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let rootfn = window(&helpers, "pub(super) fn current_cspace_root()", "pub(super) fn current_vspace_root()");
    assert_eq!(count(&rootfn, "current_thread_idx()"), 1, "caller thread census in root resolution");
    assert_eq!(count(&rootfn, "tcb.cspace_root"), 1, "caller thread cspace root census");

    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    assert_eq!(count(&space, "pub fn revoke_cap_in_slot(root_cnode_id: u64, target_cptr: u64) -> Result<bool, &'static str>"), 1, "public revoke wrapper census");
    let body = window(&space, "fn revoke_cap_in_slot(", "pub(crate) fn deposit_ipc_caps_transactional(");
    assert_eq!(count(&body, "self.cnode(root_cnode_id)"), 1, "revoke lookup in given root census");
    assert_eq!(count(&body, "cdt.revoke(cdt_node)"), 1, "CDT revoke census in body");
    assert_eq!(count(&body, "for cnode_opt in self.cnodes.iter_mut()"), 1, "global sweep census in body");
    assert_eq!(count(&body, "!cdt.is_valid(slot_cap.cdt_node)"), 1, "sweep validity census in body");
    assert_eq!(count(&body, "cnode.remove(slot_idx)"), 1, "sweep removal census in body");
    assert_eq!(count(&body, "CapRights::REVOKE"), 0, "no REVOKE-right gate in revoke body");
    assert_eq!(count(&body, "has_right"), 0, "no rights evaluation in revoke body");
    assert_eq!(count(&body, "dest_cnode"), 0, "no dest cnode parameter in revoke body");

    let mint = window(&space, "fn mint_cap_to_cnode_slot(", "fn bind_virtio_to_cnode_slot(");
    assert_eq!(count(&mint, "derive_cdt_node(source_cap.cdt_node)?"), 1, "mint child derivation ancestry census");
}

// ---------------------------------------------------------------------
// (3) Grant-arm cleanup census. Sequential lets keep the wave39
// shape (one granted flag, two short-circuit joins, three
// not-MAX checks, retype then mint 12 then mint 13); the refusal
// branch revokes the request parent exactly once, gated on the
// slot 12 mint having landed, after both mints in source order
// and before the single SeamBlocked outcome. No direct foreign
// slot addressing appears. The stale no-cleanup claim is gone
// from both guest files.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_grant_arm_cleanup_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let win = window(&main, "fn boot_vfs_server() {", "fn sender_loop(");
    let arm = window(&win, "Step::GrantShellCap => {", "Step::MarkReady => StepOutcome::Ok");
    assert_eq!(count(&arm, "let reply_ready ="), 0, "reply-ready flag census in arm (wave46: retype moved to SpawnTask)");
    assert_eq!(count(&arm, "let endpoint_granted ="), 1, "endpoint-granted flag census in arm");
    assert_eq!(count(&arm, "let granted ="), 1, "granted flag census in arm");
    assert_eq!(count(&arm, "&&"), 1, "short-circuit join census in arm (wave46)");
    assert_eq!(count(&arm, "!= u64::MAX"), 2, "not-MAX check census in arm (wave46)");
    assert_eq!(count(&arm, "cnode_mint("), 2, "mint census in arm");
    assert_eq!(count(&arm, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)"), 1, "parent-revoke cleanup census in arm");
    assert_eq!(count(&arm, "if endpoint_granted {"), 1, "cleanup gate census in arm");
    assert_eq!(count(&arm, "StepOutcome::SeamBlocked"), 1, "refused SeamBlocked census in arm");
    assert_eq!(count(&arm, "vfs_boot::SHELL_VFS_ENDPOINT_SLOT"), 1, "endpoint slot literal only in slot 12 mint");
    assert_eq!(count(&arm, "cnode_revoke(12"), 0, "no direct slot-12 revoke addressing in arm");

    let retype_at = idx(&win, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)");
    assert!(retype_at < idx(&win, "Step::GrantShellCap => {"), "order: reply retype in SpawnTask before the grant arm (wave46)");
    let mint12_at = idx(&arm, "cnode_mint(");
    let mint13_at = find_after(&arm, mint12_at + 1, "cnode_mint(");
    let revoke_at = idx(&arm, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)");
    assert!(mint12_at < mint13_at, "order: first mint before second mint");
    assert!(mint13_at < revoke_at, "order: cleanup revoke after both mints");
    assert!(idx(&arm, "if endpoint_granted {") < revoke_at, "order: cleanup gate before revoke");
    assert!(revoke_at < idx(&arm, "StepOutcome::SeamBlocked"), "order: revoke in refusal branch before SeamBlocked outcome");

    assert_eq!(count(&main, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)"), 1, "cleanup call census file-wide");
    assert_eq!(count(&main, "no body-proven foreign revoke exists for"), 0, "stale no-cleanup claim gone from main");
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    assert_eq!(count(&boot, "no body-proven foreign"), 0, "stale no-cleanup claim gone from vfs_boot");
}
