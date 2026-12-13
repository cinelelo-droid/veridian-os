//! Lane 8 Wave-43 (Lane 3 proc42): F1 step S2 CAPACITY closure.
//! Wave-42 left S2 shape PROVEN but capacity UNPROVEN: the spec
//! never fixed the server-local slot numbers or the radix
//! covering them, so no kernel limit could be checked. This wave
//! derives both numbers from the kernel/guest bodies at base
//! c2a9dd337 and pins them. Spec only: no production change.
//! QEMU absent: TESTED only, never BOOTED.
//!
//! NEED (bundled implementation, wave42 S3+S8 renumber): the
//! serve path touches exactly two distinct endpoints --
//! `recv_word` on init slot 2101 (two sites) and `send_words` on
//! init slot 2102 (two sites) -- plus cap-free `yield_now`.
//! No slot 0 self cap (the kernel reads the stored
//! `tcb.cspace_root`, wave42 S6), no slot 1 bootstrap untyped
//! (serve performs no retype), no slot 2100 TCB cap. So the
//! dedicated server root must hold exactly 2 minted caps:
//! request endpoint READ-only and reply endpoint WRITE-only.
//! Renumbered to server-local bare slots following the aux
//! convention (endpoints at 1, 2 in `init/src/runtime.rs`), the
//! largest local slot is 2.
//!
//! KERNEL LIMITS (`kernel/src/cap/space.rs`, `cap/cnode.rs`):
//! - CNode retype radix bounded [4..12], count=1 only
//!   (`MIN_CNODE_RADIX_BITS`/`MAX_CNODE_RADIX_BITS`,
//!   `validate_retype_request` CNode arm). Slot count is
//!   `1 << radix_bits` (`CNode::num_slots`, `cnode.rs`), so the
//!   smallest creatable dedicated root has 2^4 = 16 slots and
//!   the largest 2^12 = 4096.
//! - Global slot pool `CNODE_POOL_SIZE` = 65536 slots
//!   (`cnode.rs`); registry cap `MAX_REGISTRY_CNODES` = 256.
//! - One retyped CNode consumes `1 << radix` bytes of the source
//!   untyped (`retype_into_slot` `object_size`). The init
//!   bootstrap untyped is order 10 on a 4 KiB base:
//!   `ut_size_bits = 12 + BOOTSTRAP_UNTYPED_ORDER = 22`, i.e.
//!   2^22 = 4 MiB total (`create_root_cspace`).
//! - Lookup is a radix walk (`lookup_slot_cap`): each level
//!   consumes `radix_bits` low bits (guard 0 for retyped
//!   cnodes) and descends only while bits remain. A bare local
//!   cptr therefore resolves exactly iff it is `< 2^radix`.
//!
//! DERIVATION:
//! - Renumbered shape: need 2 slots, max local slot 2. Minimum
//!   legal radix 4 gives 16 slots >= 2 (14 spare). Precedent
//!   radix 6 gives 64 slots (62 spare) at a cost of 64 pool
//!   slots and 64 untyped bytes. Either fits every kernel limit
//!   with orders of magnitude to spare: worst legal case
//!   radix 12 costs 4096/65536 pool slots (6.25%), 1/256
//!   registry entries, and 4096 B of the 4 MiB bootstrap
//!   untyped (0.1%).
//! - Unrenumbered shape (kept only as the counterfactual bound):
//!   local slots 2101/2102 need 2^radix > 2102, and
//!   2^11 = 2048 <= 2102 < 4096 = 2^12, so radix exactly 12 --
//!   the kernel MAX, zero radix headroom, 4096 pool slots for
//!   2 used. It fits, but the renumber is the spec'd shape.
//! - Init-side fit for the future root occupant slot 2103: the
//!   init root itself is radix 12 (`ROOT_CNODE_RADIX_BITS`,
//!   `create_root_cspace`), 4096 slots, and 2103 < 4096.
//!
//! VERDICT: S2 capacity PROVEN for the renumbered bundled
//! shape (2 slots needed; 16-slot minimum node; every creation
//! cap clears by a wide margin). The one leg that stays
//! runtime-only is unchanged from wave42: free bytes in the
//! bootstrap untyped and free pool/registry entries at the
//! boot instant are runtime state, not body-derivable. Their
//! worst-case consumption is now bounded above (4096 B /
//! 4096 slots at radix 12; 64 B / 64 slots at radix 6).
//!
//! FAIL-CLOSED REFUSAL MAPPING (existing bodies, no production
//! change this wave; the implementing wave must consume it):
//! every failure below surfaces from the guest
//! `retype_cnode_into` helper as `u64::MAX` via the SYS_RETYPE
//! arm (`Err` -> serial `[SYSCALL] SYS_RETYPE: {err}` ->
//! `u64::MAX`), and the implementer must refuse the
//! dedicated-root spawn path on `u64::MAX` (never configure or
//! start the server silently under the inherited init root):
//! - radix outside [4..12] or count != 1:
//!   "CNode retype expects size_bits in [4..12]" /
//!   "CNode retype supports count=1 only"
//!   (`validate_retype_request`).
//! - dest slot >= init-root slots: "destination slot out of
//!   range" (`retype_into_slot`); occupied: "destination slot
//!   already occupied".
//! - slots pool exhausted: "failed to create CNode (slots pool
//!   full)" (`CNode::new` None in `retype_into_slot`).
//! - registry exhausted: "capability space table full"
//!   (`alloc_object`).
//! - bootstrap untyped free space insufficient at the boot
//!   instant: `RetypeError::InsufficientMemory` in
//!   `UntypedMemory::retype`, logged with base/watermark/
//!   size/free by `retype_into_slot`, returned as "untyped
//!   retype failed".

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
// (1) Kernel creation caps: radix [4..12] count=1, slot count
// 1<<radix, pool 65536, registry 256, bootstrap untyped 4 MiB,
// init root radix 12. The arithmetic asserts are the derivation:
// 2 local slots fit the 16-slot minimum node; kept 2101/2102
// would need exactly radix 12 (2048 <= 2102 < 4096).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_f1_cspace_creation_caps_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let cnode = source_pins::read_anchor("kernel/src/cap/cnode.rs");

    for needle in [
        "const MIN_CNODE_RADIX_BITS: u8 = 4;",
        "const MAX_CNODE_RADIX_BITS: u8 = 12;",
        "const ROOT_CNODE_RADIX_BITS: u8 = 12;",
        "const BOOTSTRAP_UNTYPED_ORDER: usize = 10; // 4 MiB",
        "const MAX_REGISTRY_CNODES: usize = 256;",
        "let ut_size_bits = (12 + BOOTSTRAP_UNTYPED_ORDER) as u8;",
    ] {
        assert!(space.contains(needle), "space cap const: {needle} (wave43 caps)");
    }
    for needle in [
        "const CNODE_POOL_SIZE: usize = 65536;",
        "let num_slots = 1usize.checked_shl(radix_bits as u32)?;",
        "1 << self.radix_bits",
    ] {
        assert!(cnode.contains(needle), "cnode cap const: {needle} (wave43 caps)");
    }

    // Anchor at validate_retype_request: wave47 lane3 rollback
    // added an earlier CapType::CNode arm in
    // free_retyped_object, which would shadow the retype arm.
    let cnode_arm = window(
        &space,
        "fn validate_retype_request(",
        "CapType::Tcb => {",
    );
    assert!(
        cnode_arm.contains("\"CNode retype supports count=1 only\""),
        "cnode retype count=1 leg (wave43 caps)"
    );
    assert!(
        cnode_arm.contains("\"CNode retype expects size_bits in [4..12]\""),
        "cnode retype radix range refusal (wave43 caps)"
    );
    assert!(
        space.contains("\"failed to create CNode (slots pool full)\""),
        "pool-full refusal at retype (wave43 caps)"
    );
    assert!(
        space.contains("Err(\"capability space table full\")"),
        "registry-full refusal in alloc_object (wave43 caps)"
    );
    assert!(
        space.contains("Capability::new(CapType::CNode, CapRights::ALL, cnode_id)"),
        "retyped cnode cap grants ALL (wave43 caps)"
    );

    // Derivation arithmetic (executable form of the header):
    // renumbered need = 2 slots, largest local slot 2 (aux-style
    // numbering 1,2 pinned in test 3); minimum node 2^4 slots.
    assert!((1u64 << 4) >= 2, "radix4 minimum node holds the 2 needed slots (wave43 caps)");
    assert!((1u64 << 4) > 2, "largest local slot 2 is bare-addressable at radix4 (wave43 caps)");
    // Counterfactual unrenumbered bound: 2101/2102 need radix12.
    assert!((1u64 << 11) <= 2102 && (1u64 << 12) > 2102, "2102 needs exactly radix12 (wave43 caps)");
    assert!((1u64 << 12) > 2103, "future root slot 2103 fits the radix12 init root (wave43 caps)");
    // Creation-cap headroom at the worst legal radix (12) and at
    // the precedent radix (6).
    assert!((1u64 << 12) <= 65_536, "radix12 node within the 65536-slot pool (wave43 caps)");
    assert!((1u64 << 6) <= 65_536, "radix6 node within the pool (wave43 caps)");
    assert!(1u64 <= 256, "one extra cnode within the 256 registry (wave43 caps)");
    // Untyped byte cost vs the 2^22-byte bootstrap untyped.
    assert_eq!(1u64 << (12 + 10), 4_194_304, "bootstrap untyped is 4 MiB (wave43 caps)");
    assert!((1u64 << 12) < (1u64 << 22), "radix12 object 4096B within bootstrap untyped (wave43 caps)");
    assert!((1u64 << 6) < (1u64 << 22), "radix6 object 64B within bootstrap untyped (wave43 caps)");
}

// ---------------------------------------------------------------------
// (2) Need census: exactly two distinct endpoint caps serve
// (2101 recv x2 sites, 2102 send x2 sites), no cap management,
// no TCB/untyped/self slot; boot consts unchanged, 2103 free.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_f1_serve_need_two_slots_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");

    for needle in [
        "pub const CPTR_VFS_TCB: u64 = 2100;",
        "pub const CPTR_VFS_ENDPOINT: u64 = 2101;",
        "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;",
    ] {
        assert!(boot.contains(needle), "boot slot const: {needle} (wave43 need)");
    }
    assert!(
        boot.contains("pub const CPTR_VFS_SERVER_CSPACE_ROOT: u64 = 2103;")
            && main.contains("CPTR_VFS_SERVER_CSPACE_ROOT"),
        "slot 2103 taken by the dedicated server root (wave46 flip)"
    );

    let serve = window(
        &main,
        "fn vfs_server_serve_one() {",
        "extern \"C\" fn vfs_server_thread_entry",
    );
    assert_eq!(
        count(&serve, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"),
        2,
        "serve receives on server-local slot 1 at two sites = one READ cap needed (wave46 flip)"
    );
    assert_eq!(
        count(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"),
        2,
        "serve sends on server-local slot 2 at two sites = one WRITE cap needed (wave46 flip)"
    );
    assert!(
        serve.contains("yield_now()"),
        "serve refusal paths yield cap-free (wave43 need)"
    );
    assert!(
        !serve.contains("CPTR_VFS_TCB")
            && !serve.contains("CPTR_VFS_ENDPOINT")
            && !serve.contains("CPTR_VFS_REPLY_ENDPOINT")
            && !serve.contains("CPTR_BOOTSTRAP_UNTYPED")
            && !serve.contains("tcb_configure")
            && !serve.contains("tcb_create")
            && !serve.contains("cnode_copy")
            && !serve.contains("cnode_mint")
            && !serve.contains("retype_"),
        "serve needs no TCB, untyped, self-slot, or cap-management cap (wave43 need)"
    );
}

// ---------------------------------------------------------------------
// (3) Bare-local exactness, precedent radix, and the fail-closed
// refusal mapping: lookup consumes radix_bits per level and
// descends only on remaining bits; aux local slots are 1/2 at
// radix 6 like the other dedicated roots; SYS_RETYPE maps every
// Err to serial + u64::MAX, with the untyped-free-space leg in
// UntypedMemory::retype.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_f1_bare_local_and_refusal_mapping_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let untyped = source_pins::read_anchor("kernel/src/cap/untyped.rs");
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    let main = source_pins::read_anchor("init/src/main.rs");

    // Bare local cptr exactness: low radix_bits are the slot,
    // descent only while remaining bits are nonzero.
    let walk = window(
        &space,
        "pub(crate) fn lookup_slot_cap(",
        "/// Resolve sender CPtrs for IPC",
    );
    assert!(
        walk.contains("Self::cptr_extract(cptr, bit_offset, cnode.radix_bits())"),
        "walk extracts radix_bits slot field (wave43 bare)"
    );
    assert!(
        walk.contains("Self::cptr_has_remaining_bits(cptr, bit_offset)"),
        "walk descends only on remaining bits (wave43 bare)"
    );
    assert!(
        space.contains("let cnode = CNode::new(object_size_bits, 0, 0)"),
        "retyped root has guard 0, so bare slot = low radix bits (wave43 bare)"
    );

    // Precedent: aux endpoints occupy bare local slots 1 and 2
    // in a radix-6 dedicated root; echo/shell/shmem dedicated
    // roots are likewise retyped at radix 6.
    assert!(
        runtime.contains("pub(crate) const AUX_CNODE_ENDPOINT_SLOT: u64 = 1;"),
        "aux local slot 1 (wave43 bare)"
    );
    assert!(
        runtime.contains("pub(crate) const AUX_CNODE_CROSS_ENDPOINT_SLOT: u64 = 2;"),
        "aux local slot 2 (wave43 bare)"
    );
    assert!(
        runtime.contains("retype_cnode_into(CPTR_AUX_CNODE, 6)"),
        "aux root retyped at radix 6, 64 slots (wave43 bare)"
    );
    for needle in [
        "retype_cnode_into(CPTR_ECHO_CSPACE_ROOT, 6)",
        "retype_cnode_into(CPTR_SHELL_CSPACE_ROOT, 6)",
        "retype_cnode_into(CPTR_SHMEM_CSPACE_ROOT, 6)",
    ] {
        assert!(main.contains(needle), "dedicated-root radix6 precedent: {needle} (wave43 bare)");
    }
    let worker = window(&main, "fn cross_root_frame_worker() -> ! {", "fn cross_worker_call(");
    assert!(
        worker.contains("recv_word(AUX_CNODE_CROSS_ENDPOINT_SLOT"),
        "dedicated-root worker uses the bare local slot directly (wave43 bare)"
    );

    // Fail-closed mapping: every retype Err is serial + MAX.
    let arm = window(&sys, "SYS_RETYPE => {", "SYS_CNODE_COPY => {");
    assert!(
        arm.contains("\"[SYSCALL] SYS_RETYPE: {}\""),
        "retype arm serial refusal prefix (wave43 refuse)"
    );
    assert!(
        idx(&arm, "Err(err) => {") < idx(&arm, "u64::MAX"),
        "retype arm maps Err to u64::MAX (wave43 refuse)"
    );
    assert!(
        space.contains("\"destination slot out of range\""),
        "dest-slot range refusal feeds the MAX mapping (wave43 refuse)"
    );
    assert!(
        space.contains("\"untyped retype failed\""),
        "untyped failure refusal feeds the MAX mapping (wave43 refuse)"
    );
    let untyped_retype = window(&untyped, "pub fn retype(", "/// Reset the watermark");
    assert!(
        untyped_retype.contains("RetypeError::InsufficientMemory"),
        "free-space leg is InsufficientMemory, the runtime-only S2 remainder (wave43 refuse)"
    );
    assert!(
        untyped_retype.contains("self.watermark + object_size - 1") || untyped_retype.contains("aligned_watermark"),
        "free-space leg compares aligned watermark end to size (wave43 refuse)"
    );
}
