//! Lane 3 Wave-45 (proc44): F1 step S3 mint-landing pins.
//! Wave-43 proved S2 capacity, wave-44 proved S4 order. This
//! wave pins the remaining S3 landing shape the bundled
//! implementation must use, from the bodies at base 40a59427e:
//! server-root cap slot, server-local endpoint slots, and
//! per-mint rights masks. Spec only: no production change.
//! QEMU absent: TESTED only, never BOOTED.
//!
//! LANDING SHAPE (bundled F1 mint step):
//!   retype_cnode_into(CPTR_VFS_SERVER_CSPACE_ROOT, radix)
//!     -- new init-root slot 2103, parents stay 2101/2102 --
//!   cnode_mint(CPTR_VFS_ENDPOINT,        -- 2101 parent
//!              CPTR_VFS_SERVER_CSPACE_ROOT, 1, READ, 0)
//!   cnode_mint(CPTR_VFS_REPLY_ENDPOINT,  -- 2102 parent
//!              CPTR_VFS_SERVER_CSPACE_ROOT, 2, WRITE, 0)
//!   serve renumber: recv_word(1), send_words(2)
//!
//! CHAIN (file + symbol):
//! - Root slot class: `init/src/vfs_boot.rs` VFS block is the
//!   contiguous run 2100 TCB / 2101 endpoint / 2102 reply,
//!   sited "clear of the shell block (2000..=2093...)". The
//!   next integer, 2103, is free in every init source (census
//!   pin 1) and fits the radix-12 init root (wave43). That is
//!   the same next-free class the same file already uses for
//!   shell slots: "12 is the first free slot", then "13 is
//!   the next free shell slot after 12". So the server root
//!   cap takes 2103 by next-free-after-block, exactly as
//!   `SHELL_VFS_REPLY_SLOT` 13 took the slot after 12; the
//!   implementing wave lands it as
//!   `CPTR_VFS_SERVER_CSPACE_ROOT` (name per wave41 spec),
//!   absent today (must-flip census, pin 1).
//! - Local slots: today serve touches init slots 2101 (recv,
//!   x2 sites) and 2102 (send, x2 sites) in
//!   `init/src/main.rs::vfs_server_serve_one`. The dedicated-
//!   root precedent renumbers to bare locals:
//!   `init/src/runtime.rs` aux slots are 1 (endpoint) and 2
//!   (cross endpoint), and the cross-root worker receives on
//!   the bare local directly. Serve order is recv first,
//!   send second, so recv local = 1, send local = 2 (wave43:
//!   largest local slot 2, radix-4 capacity). Parents do not
//!   move: the grant step already mints init parents into a
//!   foreign root by (source parent, dest root, dest slot)
//!   shape -- the server-local mints mirror it with the
//!   server root as dest and slots 1/2 as dest_slot. Only
//!   dest_slot and the serve cptrs renumber; mint sources
//!   stay 2101/2102.
//! - Rights masks: kernel legs fix them. `SYS_CNODE_MINT`
//!   consumers: `SYS_RECV` resolves its endpoint with
//!   `CapRights::READ`, `SYS_SEND` with `CapRights::WRITE`
//!   (`kernel/src/syscall/mod.rs`). The guest grant precedents
//!   in `boot_vfs_server` GrantShellCap mint the request
//!   endpoint WRITE-only into the shell (`VFS_SHELL_GRANT_
//!   RIGHTS = 1 << 1`, shell sends requests) and the reply
//!   endpoint READ-only (`VFS_SHELL_REPLY_RIGHTS = 1 << 0`,
//!   shell receives replies), badge 0 both. Server locals
//!   are the mirror image: request parent minted READ-only
//!   (recv local 1, mask `CAP_RIGHT_READ` = 1 << 0), reply
//!   parent minted WRITE-only (send local 2, mask
//!   `CAP_RIGHT_WRITE` = 1 << 1), badge 0. Parents are retyped
//!   ALL-rights (`kernel/src/cap/space.rs` endpoint branch),
//!   so the GRANT mint leg passes and the child is
//!   parent-intersect-requested (`capability::mint` mask):
//!   exactly READ / exactly WRITE, no GRANT, no WRITE on the
//!   recv local, no READ on the send local.
//!
//! VERDICT: S3 PROVEN as the landing shape above. Current
//! tree pins the pre-landing census (2103 free, no server
//! root const, serve on 2101/2102); the implementing wave
//! flips pin 1 and the serve-half of pin 2 deliberately.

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

fn flat(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

// ---------------------------------------------------------------------
// (1) Server root slot choice class: 2103-next-free after the
// contiguous 2100/2101/2102 block, same class as shell slot 13
// after 12; free today, no server-root const yet (must-flip).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_f1_server_root_slot_2103_next_free_pin() {
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    for needle in [
        "pub const CPTR_VFS_TCB: u64 = 2100;",
        "pub const CPTR_VFS_ENDPOINT: u64 = 2101;",
        "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;",
    ] {
        assert!(boot.contains(needle), "VFS block const: {needle} (wave45 root slot)");
    }
    assert!(
        boot.contains("2100 sits clear of the shell block") && boot.contains("2000..=2093"),
        "VFS block siting wording: clear of shell block 2000..=2093 (wave45 root slot)"
    );
    // Precedent wording for the choice class, same file.
    assert!(
        boot.contains("12 is the first free slot")
            && boot.contains("13 is the next free shell slot after 12"),
        "next-free precedent wording (12 first-free, 13 next-free) (wave45 root slot)"
    );
    assert!(
        boot.contains("pub const SHELL_VFS_ENDPOINT_SLOT: u64 = 12;")
            && boot.contains("pub const SHELL_VFS_REPLY_SLOT: u64 = 13;"),
        "shell precedent slots 12 then 13 (wave45 root slot)"
    );

    // Census: 2103 free, server-root const absent today.
    assert!(
        !boot.contains("2103") && !main.contains("2103") && !runtime.contains("2103"),
        "slot 2103 free in init sources pre-landing (wave45 root slot)"
    );
    assert!(
        !boot.contains("CPTR_VFS_SERVER_CSPACE_ROOT") && !main.contains("CPTR_VFS_SERVER_CSPACE_ROOT"),
        "no server root const yet; implementing wave lands it at 2103 (wave45 root slot)"
    );

    // Derivation arithmetic: next-free after the block end,
    // inside the radix-12 init root, clear of the shell block.
    assert_eq!(2102 + 1, 2103, "2103 is next-free after block end 2102 (wave45 root slot)");
    assert!(2103 < (1u64 << 12), "2103 fits radix-12 init root 4096 slots (wave45 root slot)");
    assert!(2103 > 2093, "2103 clear of shell block end 2093 (wave45 root slot)");
    assert!(2103 > 2100 && 2103 > 2101 && 2103 > 2102, "2103 distinct past whole VFS block (wave45 root slot)");
}

// ---------------------------------------------------------------------
// (2) Local slot renumber targets: recv local 1, send local 2
// (aux convention, serve recv-first order) vs current serve
// cptrs 2101/2102; parents stay as mint sources.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_f1_local_slot_renumber_targets_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    // Current census: serve on init slots, recv before send.
    let serve = window(
        &main,
        "fn vfs_server_serve_one() {",
        "extern \"C\" fn vfs_server_thread_entry",
    );
    assert_eq!(
        count(&serve, "recv_word(vfs_boot::CPTR_VFS_ENDPOINT"),
        2,
        "serve receives on 2101 at two sites today (wave45 locals)"
    );
    assert_eq!(
        count(&serve, "send_words(vfs_boot::CPTR_VFS_REPLY_ENDPOINT"),
        2,
        "serve sends on 2102 at two sites today (wave45 locals)"
    );
    assert!(
        idx(&serve, "recv_word(vfs_boot::CPTR_VFS_ENDPOINT")
            < idx(&serve, "send_words(vfs_boot::CPTR_VFS_REPLY_ENDPOINT"),
        "serve order recv first, send second: recv local gets slot 1 (wave45 locals)"
    );

    // Aux convention: bare locals 1 and 2 in a dedicated root,
    // used bare by the cross-root worker.
    for needle in [
        "pub(crate) const AUX_CNODE_ENDPOINT_SLOT: u64 = 1;",
        "pub(crate) const AUX_CNODE_CROSS_ENDPOINT_SLOT: u64 = 2;",
    ] {
        assert!(runtime.contains(needle), "aux local convention: {needle} (wave45 locals)");
    }
    let worker = window(&main, "fn cross_root_frame_worker() -> ! {", "fn cross_worker_call(");
    assert!(
        worker.contains("recv_word(AUX_CNODE_CROSS_ENDPOINT_SLOT"),
        "dedicated-root worker uses bare local slot directly (wave45 locals)"
    );

    // No VFS server-local consts exist today (must-flip census).
    assert!(
        !boot.contains("SERVER_LOCAL") && !runtime.contains("SERVER_LOCAL"),
        "no VFS server-local slot consts yet (wave45 locals)"
    );

    // Parents stay mint sources: grant precedent mints init
    // parents into a foreign root by (source, dest root,
    // dest slot); server-local mints mirror that shape.
    let grant = window(&main, "fn boot_vfs_server() {", "fn sender_loop(");
    let flat_grant = flat(&grant);
    assert!(
        flat_grant.contains("cnode_mint(vfs_boot::CPTR_VFS_ENDPOINT,CPTR_SHELL_CSPACE_ROOT,vfs_boot::SHELL_VFS_ENDPOINT_SLOT"),
        "grant precedent: source=2101 parent, dest=foreign root+local slot (wave45 locals)"
    );
    assert!(
        flat_grant.contains("cnode_mint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT,CPTR_SHELL_CSPACE_ROOT,vfs_boot::SHELL_VFS_REPLY_SLOT"),
        "grant precedent: source=2102 parent, dest=foreign root+local slot (wave45 locals)"
    );

    // Derivation: targets 1 (recv) and 2 (send), distinct,
    // neither the slot-0 self slot, largest local 2 (wave43
    // radix-4 capacity: 16 slots > 2).
    assert!(1u64 < 2u64, "recv local 1 precedes send local 2 (wave45 locals)");
    assert!(1u64 != 0 && 2u64 != 0, "locals avoid slot 0 self slot (wave45 locals)");
    assert!((1u64 << 4) > 2, "largest local 2 bare-addressable at radix 4 (wave45 locals)");
}

// ---------------------------------------------------------------------
// (3) Rights masks per mint: READ-only recv local (2101->1),
// WRITE-only send local (2102->2), badge 0; kernel RECV/SEND
// legs fix the bits, grant precedents fix the mint shape.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_f1_mint_rights_masks_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let capability = source_pins::read_anchor("kernel/src/cap/capability.rs");
    let shared = source_pins::read_anchor("shared/src/syscall_abi.rs");
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    // Kernel legs fix which bit each local must carry.
    let send_at = idx(&sys, "SYS_SEND => {");
    let send_win = &sys[send_at..(send_at + 900).min(sys.len())];
    assert!(
        send_win.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::WRITE)"),
        "SYS_SEND WRITE leg fixes send-local mask (wave45 rights)"
    );
    let recv_at = idx(&sys, "SYS_RECV => {");
    let recv_win = &sys[recv_at..(recv_at + 900).min(sys.len())];
    assert!(
        recv_win.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)"),
        "SYS_RECV READ leg fixes recv-local mask (wave45 rights)"
    );

    // Bit values, guest-shared and kernel spellings agree.
    assert!(
        shared.contains("pub const CAP_RIGHT_READ: u32 = 1 << 0;")
            && shared.contains("pub const CAP_RIGHT_WRITE: u32 = 1 << 1;"),
        "shared CAP_RIGHT_READ=1<<0, CAP_RIGHT_WRITE=1<<1 (wave45 rights)"
    );
    assert!(
        capability.contains("pub const READ: Self = Self(1 << 0);")
            && capability.contains("pub const WRITE: Self = Self(1 << 1);"),
        "kernel CapRights READ=1<<0, WRITE=1<<1 (wave45 rights)"
    );

    // Grant precedents (mirror image): shell request cap is
    // WRITE-only, shell reply cap is READ-only, badge 0.
    assert!(
        boot.contains("pub const VFS_SHELL_GRANT_RIGHTS: u32 = 1 << 1;")
            && boot.contains("pub const VFS_SHELL_REPLY_RIGHTS: u32 = 1 << 0;"),
        "grant masks: WRITE request into shell, READ reply into shell (wave45 rights)"
    );
    let grant = window(&main, "Step::GrantShellCap => {", "Step::MarkReady =>");
    let flat_grant = flat(&grant);
    assert!(
        flat_grant.contains("vfs_boot::VFS_SHELL_GRANT_RIGHTS,0,)!=u64::MAX")
            && flat_grant.contains("vfs_boot::VFS_SHELL_REPLY_RIGHTS,0,)!=u64::MAX"),
        "grant mints badge 0 with reduced rights (wave45 rights)"
    );
    assert!(
        idx(&grant, "VFS_SHELL_GRANT_RIGHTS") < idx(&grant, "VFS_SHELL_REPLY_RIGHTS"),
        "grant order: request mint before reply mint (wave45 rights)"
    );

    // Mint door: parents ALL (GRANT leg passes), child is
    // parent-intersect-requested, so READ-only / WRITE-only
    // land exactly; cnode_copy would clone full rights.
    assert!(
        space.contains("Capability::new(CapType::Endpoint, CapRights::ALL, endpoint_id)"),
        "retyped endpoint parents grant ALL incl. GRANT (wave45 rights)"
    );
    assert!(
        capability.contains("rights: self.rights.mask(new_rights),"),
        "mint child rights = parent intersect requested (wave45 rights)"
    );
    let mint_helper = window(&runtime, "pub(crate) fn cnode_mint(", "pub(crate) fn cnode_move(");
    assert!(
        mint_helper.contains("SYS_CNODE_MINT") && mint_helper.contains("new_rights as u64"),
        "cnode_mint helper passes new_rights to SYS_CNODE_MINT (wave45 rights)"
    );

    // Derivation arithmetic: landing masks are the two
    // single-bit values, distinct, neither carries the other.
    let read: u32 = 1 << 0;
    let write: u32 = 1 << 1;
    assert_eq!(read, 1, "recv-local mask READ = 1<<0 (wave45 rights)");
    assert_eq!(write, 2, "send-local mask WRITE = 1<<1 (wave45 rights)");
    assert!(read != write && (read & write) == 0, "masks disjoint single bits (wave45 rights)");
    assert!((read & !(read | write)) == 0 && (write & !(read | write)) == 0, "no third bit in either mask (wave45 rights)");
}
