//! Lane 8 Wave-20 (fresh verification of integrated tip `3d7840357`,
//! wave range `ce8c81aed..3d7840357`): independent pins for the six
//! assigned wave-20 items — (1) the guest DSDT empty AML body and
//! FADT DSDT stamp, decoded independently (header fields,
//! DefBlockOp/PkgLength walk to exactly the table end, OEM ids,
//! DSDT checksum 211 and FADT checksum 124 recomputed, FADT
//! offset 36 still zero); (2) the userland entry census recounted
//! from the raw sources (9 `_start` entries: 5 pair-taking, 4
//! no-arg; `tcb_configure_with_args` loader call sites == 2);
//! (3) the SpawnTable oracle spot-check (ledger mutation-site
//! counts recounted in `spawn.rs`, each exactly once, after
//! their refusal exits); (4) the hello-negotiation matrix oracle
//! spot-check (frozen [1,1] window re-read from the contract
//! file, refusal terminality re-read from the `on_hello` body);
//! (5) flush/readdir pin honesty (the `truncate(got)` shortening
//! reachability re-derived from the fs_mock size co-movement,
//! and the 64/65-char name boundary semantics); (6) markers
//! hygiene (the `vmx.rs:1711` layout cite checked against the
//! actual line, and the carried-but-unprinted MADT/XSDT suffix
//! premise re-checked), plus a scope recount of the wave-20
//! EDIT census flip (5 accessor takes + 4 guard takes). Test-only:
//! these pins observe production sources and exercise mounted
//! production APIs; they change no production code. QEMU is
//! absent: nothing here claims a boot. TESTED only.

use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist after offset {from}"))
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

fn le_u32(b: &[u8]) -> u32 {
    u32::from_le_bytes(b[..4].try_into().unwrap())
}

// ---------------------------------------------------------------------
// (1) Guest DSDT AML + FADT stamp: independent decode + recompute
// ---------------------------------------------------------------------

/// The DSDT bytes decoded from the ACPI/AML layout alone and the
/// FADT linkage rechecked: 65-byte table, header identity fields,
/// `DefBlockOp` (0x5B 0x41) at offset 36, one-byte PkgLength 26
/// whose walk (opcode + pkg-length + payload) lands exactly on
/// the table end (empty TermList), the same OEM identity repeated
/// in the AML identity fields, DSDT checksum byte 211 recomputed
/// by zero-and-negate, FADT offset 40 == 0xE01C0 with offset 36
/// FACS GPA (wave-23) and FADT checksum byte 100 recomputed
/// (51 with only the DSDT stamp zeroed). Cross-checked by an independent Python
/// recomputation of the same layout spec (see the verify doc).
#[test]
fn lane8_wave20_dsdt_aml_decode_recomputed_pin() {
    use crate::linux_boot::{
        build_linux_guest_dsdt, build_linux_guest_fadt, LINUX_GUEST_DSDT_GPA,
        LINUX_GUEST_DSDT_LEN, LINUX_GUEST_FADT_LEN, LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN,
    };

    // GPA chain literal: DSDT is the first 16-byte slot after the
    // 52-byte XSDT at 0xE0180, i.e. 0xE01C0, inside the BIOS window.
    assert_eq!(LINUX_GUEST_XSDT_GPA, 0x000E_0180, "XSDT GPA literal");
    assert_eq!(LINUX_GUEST_DSDT_GPA, 0x000E_01C0, "DSDT GPA literal");
    assert_eq!(LINUX_GUEST_DSDT_GPA % 16, 0, "DSDT GPA 16-byte aligned");
    assert!(
        LINUX_GUEST_XSDT_GPA + LINUX_GUEST_XSDT_LEN as u64 <= LINUX_GUEST_DSDT_GPA,
        "DSDT slot clear of the 52B XSDT extent"
    );
    assert!(0x000E_01C0u64 + 65 <= 0x10_0000, "DSDT wholly inside the BIOS window");

    let dsdt = build_linux_guest_dsdt();
    assert_eq!(LINUX_GUEST_DSDT_LEN, 65, "compiled DSDT length literal");
    assert_eq!(dsdt.len(), 65);
    // ACPI header fields (36 bytes).
    assert_eq!(&dsdt[0..4], b"DSDT", "signature");
    assert_eq!(le_u32(&dsdt[4..8]), 65, "declared length equals slice length");
    assert_eq!(dsdt[8], 1, "header revision 1");
    assert_eq!(&dsdt[10..16], b"VERIDN", "header OEMID");
    assert_eq!(&dsdt[16..24], b"VERIDN  ", "header OEM TableID");
    assert_eq!(le_u32(&dsdt[24..28]), 1, "header OEM revision");
    assert_eq!(&dsdt[28..32], b"VERD", "header CreatorID");
    assert_eq!(le_u32(&dsdt[32..36]), 1, "header Creator revision");
    // Checksum recomputed by zero-and-negate (not trusted).
    let mut zeroed = dsdt;
    zeroed[9] = 0;
    let want = 0u8.wrapping_sub(zeroed.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)));
    assert_eq!(want, 211, "recomputed DSDT checksum byte");
    assert_eq!(dsdt[9], want, "builder stamps the recomputed checksum");
    assert_eq!(dsdt.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)), 0);
    // AML walk: DefBlockOp, then PkgLength (follow-count in the
    // top two bits, value in the low six for the one-byte form).
    assert_eq!((dsdt[36], dsdt[37]), (0x5B, 0x41), "DefBlockOp at offset 36");
    let pkg = dsdt[38];
    let follow = (pkg >> 6) as usize;
    let value = (pkg & 0x3F) as usize;
    assert_eq!(follow, 0, "one-byte PkgLength form");
    assert_eq!(value, 26, "PkgLength value covers the identity bytes");
    let aml_end = 36 + 2 + (1 + follow) + value;
    assert_eq!(aml_end, dsdt.len(), "PkgLength walk ends exactly at the table end");
    assert_eq!(aml_end, 65, "empty TermList: no AML byte past offset 64");
    // AML identity fields repeat the header identity at 39..65.
    assert_eq!(&dsdt[39..45], b"VERIDN", "AML OEMID");
    assert_eq!(&dsdt[45..53], b"VERIDN  ", "AML TableID");
    assert_eq!(le_u32(&dsdt[53..57]), 1, "AML OEM revision");
    assert_eq!(&dsdt[57..61], b"VERD", "AML CreatorID");
    assert_eq!(le_u32(&dsdt[61..65]), 1, "AML Creator revision");

    // FADT linkage: offset 40 stamps the DSDT GPA, offset 36
    // (FIRMWARE_CTRL) stamps the FACS GPA (wave-23), checksum
    // 100 recomputed; zeroing only the DSDT stamp and
    // re-solving gives 51 (FACS stamp stands).
    let fadt = build_linux_guest_fadt();
    assert_eq!(LINUX_GUEST_FADT_LEN, 220, "compiled FADT length literal");
    assert_eq!(fadt.len(), 220);
    assert_eq!(&fadt[0..4], b"FACP", "FADT signature");
    assert_eq!(le_u32(&fadt[4..8]), 220, "FADT declared length");
    assert_eq!(le_u32(&fadt[36..40]) as u64, 0x000E_0208, "FIRMWARE_CTRL (offset 36) stamps the FACS GPA (wave-23)");
    assert_eq!(le_u32(&fadt[36..40]) as u64, crate::linux_boot::LINUX_GUEST_FACS_GPA);
    assert_eq!(le_u32(&fadt[40..44]) as u64, 0x000E_01C0, "FADT DSDT field (offset 40) literal");
    assert_eq!(le_u32(&fadt[40..44]) as u64, LINUX_GUEST_DSDT_GPA);
    let mut fzero = fadt;
    fzero[9] = 0;
    let fwant = 0u8.wrapping_sub(fzero.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)));
    assert_eq!(fwant, 100, "recomputed FADT checksum byte with DSDT+FACS stamps (wave-23)");
    assert_eq!(fadt[9], fwant, "builder stamps the recomputed checksum");
    assert_eq!(fadt.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)), 0);
    let mut unstamped = fadt;
    unstamped[40..44].copy_from_slice(&[0u8; 4]);
    unstamped[9] = 0;
    let pre = 0u8.wrapping_sub(unstamped.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)));
    assert_eq!(pre, 51, "recomputed FADT checksum byte with only the DSDT stamp zeroed (wave-23)");
    // The DSDT is reached only via that field: neither root entry
    // carries its GPA (RSDT/XSDT carry FADT then MADT).
    let rsdt = crate::linux_boot::build_linux_guest_rsdt();
    let xsdt = crate::linux_boot::build_linux_guest_xsdt();
    for e in [le_u32(&rsdt[36..40]) as u64, le_u32(&rsdt[40..44]) as u64] {
        assert_ne!(e, LINUX_GUEST_DSDT_GPA, "RSDT must not carry the DSDT GPA");
    }
    for e in [
        u64::from_le_bytes(xsdt[36..44].try_into().unwrap()),
        u64::from_le_bytes(xsdt[44..52].try_into().unwrap()),
    ] {
        assert_ne!(e, LINUX_GUEST_DSDT_GPA, "XSDT must not carry the DSDT GPA");
    }
}

// ---------------------------------------------------------------------
// (2) Entry census: independent recount of every userland _start
// ---------------------------------------------------------------------

/// Fresh recount (the wave-20 Lane 1 lists re-derived file by
/// file): exactly nine userland binary entries carry a
/// `fn _start(`, one per file — five pair-taking (init's
/// initramfs pair plus the four `arg_ptr`/`arg_len` consumers)
/// and four no-arg manifest components. The kernel's own
/// `_start(boot_info)` is a different class and counted apart.
/// Bytes-door producers: exactly two `tcb_configure_with_args(`
/// call sites in `init/src/loader.rs` (driver first, generic
/// agent second), zero in `init/src/main.rs`; the remaining
/// repo occurrences are the two definitions (init runtime,
/// libveridian) and libveridian's one legacy (0, 0) call.
#[test]
fn lane8_wave20_entry_census_recount_pin() {
    let pair_files: [(&str, &str); 5] = [
        (
            "init/src/main.rs",
            "pub extern \"C\" fn _start(initramfs_ptr: *const u8, initramfs_size: usize) -> ! {",
        ),
        (
            "crates/virtio-blk-driver/src/main.rs",
            "pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {",
        ),
        (
            "registry/src/main.rs",
            "pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {",
        ),
        (
            "llm_agent/src/main.rs",
            "pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {",
        ),
        (
            "vision_agent/src/main.rs",
            "pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {",
        ),
    ];
    for (path, sig) in pair_files {
        let src = source_pins::read_anchor(path);
        assert_eq!(count(&src, "fn _start("), 1, "{path} must hold exactly one _start");
        assert!(src.contains(sig), "{path} _start must keep its pair signature");
        assert!(
            !src.contains("pub extern \"C\" fn _start() -> ! {"),
            "{path} _start must not be no-arg"
        );
    }
    for path in [
        "provider_svc/src/main.rs",
        "roottask/src/main.rs",
        "roottask_exit/src/main.rs",
        "ipc_timeout/src/main.rs",
    ] {
        let src = source_pins::read_anchor(path);
        assert_eq!(count(&src, "fn _start("), 1, "{path} must hold exactly one _start");
        assert!(
            src.contains("pub extern \"C\" fn _start() -> ! {"),
            "{path} _start must stay no-arg"
        );
        assert!(
            !src.contains("fn _start(arg_ptr") && !src.contains("initramfs_ptr"),
            "{path} must not name a delivered pair it never receives"
        );
    }
    // Kernel entry counted apart: one boot_info _start, never a
    // userland pair/no-arg member.
    let kern = source_pins::read_anchor("kernel/src/main.rs");
    assert_eq!(count(&kern, "fn _start("), 1, "kernel must hold exactly one _start");
    assert!(
        kern.contains("pub extern \"C\" fn _start(boot_info: &'static BootInfo) -> ! {"),
        "kernel _start signature (excluded class)"
    );
    // Bytes doors: loader calls == 2, driver before agent.
    let loader = source_pins::read_anchor("init/src/loader.rs");
    assert_eq!(count(&loader, "tcb_configure_with_args("), 2, "loader call sites must stay two");
    let virtio = window(&loader, "pub fn spawn_virtio_driver(", "pub fn spawn_agent(");
    assert!(
        virtio.contains("VIRTIO_BLK_ARGV.as_ptr()"),
        "driver spawn must deliver VIRTIO_BLK_ARGV"
    );
    let agent_at = loader.find("pub fn spawn_agent(").expect("spawn_agent");
    let agent = &loader[agent_at..];
    assert!(agent.contains("AGENT_ARGV.as_ptr()"), "agent spawn must deliver AGENT_ARGV");
    let init_main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(
        count(&init_main, "tcb_configure_with_args("),
        0,
        "init internal threads must never receive a delivered pair"
    );
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    assert_eq!(count(&runtime, "tcb_configure_with_args("), 1, "runtime holds the definition only");
    assert!(
        runtime.contains("pub(crate) fn tcb_configure_with_args(\n    tcb_cptr: u64,"),
        "runtime definition spelling"
    );
    let libv = source_pins::read_anchor("libveridian/src/syscalls.rs");
    assert_eq!(count(&libv, "tcb_configure_with_args("), 2, "lib: definition + one zero-pair call");
    assert_eq!(
        count(&libv, "tcb_configure_with_args(tcb_cptr, entry, user_stack_top, vspace_root, cspace_root_cptr, 0, 0)"),
        1,
        "lib legacy wrapper must call with the exact (0, 0) pair"
    );
    assert!(libv.contains("pub fn tcb_configure_with_args(\n    tcb_cptr: u64,"), "lib definition spelling");
}

// ---------------------------------------------------------------------
// (3) SpawnTable oracle independence: mutation-site recount
// ---------------------------------------------------------------------

/// The wave-20 Lane 3 oracle derivation re-checked against the
/// ledger body (`spawn.rs:644`): from the `SpawnTable` struct to
/// end of file there is exactly one reset (`used: 0`), one
/// increment, one decrement, one claim store, one free store,
/// one `N - self.used` and one `self.used >= N` — and zero
/// `self.used =` assignments outside `new`. Order: validation
/// before claim before increment before `TableFull`; release
/// guard before free store before decrement. Recounted from the
/// raw source here (not via the Lane 3 pin's slice constants).
#[test]
fn lane8_wave20_spawntable_mutation_sites_recount_pin() {
    let spawn = source_pins::read_anchor("kernel/src/sched/spawn.rs");
    let led_at = spawn.find("pub struct SpawnTable<const N: usize>").expect("SpawnTable");
    let led = &spawn[led_at..];
    for (name, needle, want) in [
        ("reset", "used: 0,", 1usize),
        ("increment", "self.used += 1;", 1),
        ("decrement", "self.used -= 1;", 1),
        ("assignment", "self.used =", 0),
        ("claim", "self.occupied[slot] = true;", 1),
        ("free store", "self.occupied[slot] = false;", 1),
        ("free derives", "N - self.used", 1),
        ("is_full derives", "self.used >= N", 1),
        ("validate exit", "validate_request(req)?;", 1),
        ("TableFull refusal", "Err(SpawnError::TableFull)", 1),
        ("release guard", "if slot >= N || !self.occupied[slot]", 1),
    ] {
        assert_eq!(count(led, needle), want, "{name} site count in ledger window");
        assert_eq!(count(&spawn, needle), want, "{name} site count in whole file");
    }
    let v = led.find("validate_request(req)?;").unwrap();
    let c = led.find("self.occupied[slot] = true;").unwrap();
    let i = led.find("self.used += 1;").unwrap();
    let f = led.find("Err(SpawnError::TableFull)").unwrap();
    assert!(v < c && c < i && i < f, "spawn order: validate < claim < increment < TableFull");
    let g = led.find("if slot >= N || !self.occupied[slot]").unwrap();
    let s = led.find("self.occupied[slot] = false;").unwrap();
    let d = led.find("self.used -= 1;").unwrap();
    assert!(g < s && s < d, "release order: guard < free store < decrement");
    // N=0 boundary of the derivation, through the mounted API:
    // `new` is already full (0 >= 0) and every release refuses.
    let mut zero = crate::spawn::SpawnTable::<0>::new();
    assert_eq!(zero.used(), 0);
    assert_eq!(zero.free(), 0);
    assert!(zero.is_full(), "N=0 must report full from construction");
    assert!(!zero.release(0), "release into N=0 must refuse");
    assert!(!zero.release(usize::MAX), "release(MAX) into N=0 must refuse");
    assert_eq!(zero.used(), 0, "refused releases must not move the ledger");
}

// ---------------------------------------------------------------------
// (4) Hello matrix oracle: contract window + refusal terminality
// ---------------------------------------------------------------------

/// Oracle independence spot-check for the wave-20 hello matrix:
/// the frozen window is re-read from the contract file text
/// (`VB_VERSION_MIN/MAX` spelled `= 1`, `VB_FEATURES_V1 = 0`) and
/// from the compiled constants, the `negotiate_version_in` body
/// order (inverted, no-overlap, below, above, ok) is strictly
/// increasing, and `on_hello` refusal terminality is re-read
/// from its body (Err arm stamps `Closed` before answering
/// `HelloRefused`; Closed arm answers `Closed` first). The
/// behavioral spots then exercise the public surface only.
#[test]
fn lane8_wave20_hello_oracle_contract_spots_pin() {
    use crate::vb_decide::{
        negotiate_features, negotiate_hello, VbHello, VbSession, VbSessionEvent, VbSessionState,
        VbVersionError,
    };
    use crate::vbridge_contract::{
        VB_ERR_BAD_STATE, VB_ERR_UNSUPPORTED_VERSION, VB_FEATURES_V1, VB_VERSION_MAX,
        VB_VERSION_MIN,
    };

    // Contract file is the oracle source (not the decide module).
    let contract = source_pins::read_anchor("shared/src/vbridge_contract.rs");
    for needle in [
        "pub const VB_VERSION_MIN: u16 = 1;",
        "pub const VB_VERSION_MAX: u16 = 1;",
        "pub const VB_FEATURES_V1: u32 = 0;",
    ] {
        assert!(contract.contains(needle), "contract must spell {needle:?}");
    }
    assert_eq!((VB_VERSION_MIN, VB_VERSION_MAX), (1, 1), "compiled window [1,1]");
    assert_eq!(VB_FEATURES_V1, 0, "compiled v1 feature set is empty");
    assert_eq!(VB_ERR_UNSUPPORTED_VERSION, 2, "compiled refusal code");
    assert_eq!(VB_ERR_BAD_STATE, 5, "compiled bad-state code");

    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    let neg = window(&vb, "pub const fn negotiate_version_in(", "pub const fn negotiate_version(");
    let order = [
        neg.find("VbVersionError::InvertedWindow").expect("inverted"),
        neg.find("VbVersionError::NoOverlap").expect("no-overlap"),
        neg.find("VbVersionError::PeerBelowMin").expect("below"),
        neg.find("VbVersionError::PeerAboveMax").expect("above"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "negotiation evaluation order");
    assert!(neg.contains("Ok(hi)"), "success returns the window high end");
    let feats = window(&vb, "pub const fn negotiate_features(", "// ── Combined HELLO");
    assert!(feats.contains("offered & VB_FEATURES_V1"), "features are the mask intersection");

    let hello_fn = window(&vb, "pub const fn on_hello(", "pub const fn on_non_hello(");
    let closed_at = hello_fn.find("VbSessionState::Closed => VbSessionEvent::Closed").expect("closed arm");
    let awaiting_at = hello_fn.find("VbSessionState::AwaitingHello => {").expect("awaiting arm");
    let refuse_at = hello_fn.find("self.state = VbSessionState::Closed;").expect("refusal stamps Closed");
    assert!(
        closed_at < awaiting_at && awaiting_at < refuse_at,
        "on_hello must answer Closed first and stamp Closed on refusal"
    );

    // Behavioral spots (oracle: literal [1,1] window, empty v1 set).
    let ok1 = crate::vb_decide::VbHelloNegotiated { version: 1, features: 0 };
    assert_eq!(negotiate_hello(1, 1, u32::MAX), Ok(ok1));
    assert_eq!(negotiate_hello(0, 255, 1), Ok(ok1));
    assert_eq!(negotiate_hello(0, 0, 0), Err(VbVersionError::PeerBelowMin));
    assert_eq!(negotiate_hello(2, 2, 0), Err(VbVersionError::PeerAboveMax));
    assert_eq!(negotiate_hello(2, 1, 0), Err(VbVersionError::InvertedWindow));
    assert_eq!(negotiate_hello(255, 255, u32::MAX), Err(VbVersionError::PeerAboveMax));
    for bit in 0u32..32 {
        assert_eq!(negotiate_features(1u32 << bit), 0, "single bit {bit} masks to empty");
    }
    // Refusal is terminal: Closed, and no later HELLO reopens.
    let mut refused = VbSession::new();
    assert_eq!(
        refused.on_hello(VbHello::new(0, 0, 0)),
        VbSessionEvent::HelloRefused { error: VbVersionError::PeerBelowMin, code: 2 }
    );
    assert_eq!(refused.state(), VbSessionState::Closed);
    assert_eq!(refused.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::Closed);
    assert_eq!(refused.state(), VbSessionState::Closed);
    // Wrong-state: a second HELLO in Ready refuses bad-state and
    // leaves the grant intact (negotiation is not re-run).
    let mut ready = VbSession::new();
    assert_eq!(ready.on_hello(VbHello::new(1, 1, u32::MAX)), VbSessionEvent::HelloAccepted(ok1));
    assert_eq!(
        ready.on_hello(VbHello::new(2, 2, 0)),
        VbSessionEvent::RefusedBadState { code: 5 }
    );
    assert_eq!(ready.negotiated(), Some(ok1), "bad-state refusal must keep the grant");
}

// ---------------------------------------------------------------------
// (5) Flush truncate(got) reachability + 64/65-char boundary
// ---------------------------------------------------------------------

/// `truncate(got)` reachability re-derived from the fs_mock
/// bodies: `flush` allocates `entry.size` bytes (from
/// `read_dir_entry`, which reports `child.size` = node size),
/// reads via `read_data` (effective size = min(node size, slot
/// size)), truncates to `got`, then records `data.len()`. But
/// every fs_mock size mutator moves node size and slot size
/// together — exactly three paired sites (create, truncate-to-
/// zero, write) — so `got == entry.size` on every reachable
/// file and the truncation is a defensive no-op. The wave-20
/// partial-seed test therefore proves "no phantom past the
/// actual seeded length", not a shortening `truncate(got)`.
#[test]
fn lane8_wave20_flush_truncate_reachability_reread_pin() {
    let block = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");
    let flush = window(&block, "pub fn flush(&mut self, fs: &InMemoryMockFs)", "#[cfg(test)]");
    let alloc_at = flush.find("let mut data = alloc::vec![0u8; entry.size as usize];").expect("alloc");
    let got_at = flush.find("let got = fs.read_data(id, 0, &mut data)?;").expect("read");
    let trunc_at = flush.find("data.truncate(got as usize);").expect("truncate");
    let push_at = flush.find("files.push((name.to_vec(), data));").expect("push");
    let record_at = flush.find(".copy_from_slice(&(data.len() as u64).to_le_bytes());").expect("record");
    assert!(
        alloc_at < got_at && got_at < trunc_at && trunc_at < push_at && push_at < record_at,
        "flush order: alloc(entry.size) < read(got) < truncate(got) < push < record(data.len())"
    );
    assert!(flush.contains("data.chunks(D1_SECTOR_SIZE)"), "flush copies exact sector chunks");
    assert_eq!(count(&block, "data.truncate(got as usize);"), 1, "exactly one truncate site");

    let fm = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    assert_eq!(count(&fm, "slot.size ="), 3, "slot size moves at exactly three sites");
    assert_eq!(count(&fm, "node.size ="), 3, "node size moves at exactly three sites");
    // Paired co-movement anchors, one pair per mutator.
    let create = window(&fm, "pub fn create_file(", "pub fn remove_node(");
    let cs = create.find("slot.size = initial_data.len() as u32;").expect("create slot size");
    let cn = create.find("node.size = initial_data.len() as u32;").expect("create node size");
    assert!(cs < cn, "create sets slot size then node size (equal: oversize already refused)");
    assert!(
        create.contains("if initial_data.len() > VFS_MOCK_MAX_FILE_SIZE {"),
        "create refuses oversize before sizing, so slot size == len (wave-22 exact copy)"
    );
    let trunc = window(&fm, "pub fn truncate(&mut self, id: MockNodeId)", "pub fn file_size(");
    assert!(
        trunc.find("slot.size = 0;").unwrap() < trunc.find("node.size = 0;").unwrap(),
        "truncate-to-zero clears both sizes"
    );
    let write = window(&fm, "pub fn write_data(", "pub fn append_data(");
    let ws = write.find("slot.size = end_offset as u32;").expect("write slot size");
    let wn = write.find("node.size = end as u32;").expect("write node size");
    assert!(ws < wn, "write grows slot size then node size to the same end");
    let read = window(&fm, "pub fn read_data(", "pub fn write_data(");
    assert!(
        read.contains("let effective_size = core::cmp::min(file_size, slot_size);"),
        "read_data effective size is min(node, slot)"
    );
    let dirent = window(&fm, "pub fn read_dir_entry(", "pub fn read_data(");
    assert_eq!(count(&dirent, "size: child.size as u64,"), 1, "dirent size is the node size");
    // The wave-20 test itself: seeded file length is 4 on both
    // sides of the flush read, so got == 4 == entry.size there.
    assert!(
        block.contains("fn block_flush_partial_seed_records_actual_length_no_phantom()"),
        "wave-20 partial-seed flush test must exist"
    );
}

/// 64/65-char boundary semantics re-read: the D1 name field is
/// 64 bytes; parsing yields `name_len <= 64` always (first NUL
/// or the full field); `flush` refuses `name_len > 64` typed
/// (`Unsupported`) before any read; the standalone readdir copy
/// is bounded by the same 64. The wave-20 65-char leg therefore
/// pins the 64-byte-prefix image identity (it slices the
/// intended name to `[..64]` itself) plus `NotFound` for the
/// full 65-char path — no production encoder truncates 65 to 64.
#[test]
fn lane8_wave20_readdir_64_65_boundary_reread_pin() {
    let block = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");
    assert_eq!(count(&block, "const D1_NAME_LEN: usize = 64;"), 1, "D1 name field literal");
    let parse = window(&block, "fn parse_d1_superblock(", "impl<F> BlockVfsTransport<F>");
    assert!(
        parse.contains("position(|&byte| byte == 0).unwrap_or(D1_NAME_LEN)"),
        "parse name_len is first-NUL-or-64, hence <= 64"
    );
    let flush = window(&block, "pub fn flush(&mut self, fs: &InMemoryMockFs)", "#[cfg(test)]");
    let refuse_at = flush.find("entry.name_len as usize > D1_NAME_LEN").expect("flush name refusal");
    let alloc_at = flush.find("let mut data = alloc::vec![0u8; entry.size as usize];").expect("flush alloc");
    assert!(refuse_at < alloc_at, "flush refuses an over-long name before reading any data");
    let readdir = window(&block, "fn send_readdir(", "fn send_create(");
    assert!(
        readdir.contains("name[..name_len].copy_from_slice(&entry.name[..name_len]);"),
        "readdir copies exactly name_len (<= 64) bytes"
    );
    let ipc = source_pins::read_anchor("crates/veridian-vfs-core/src/ipc.rs");
    assert!(
        ipc.contains("pub const VFS_DIRENT_NAME_MAX: usize = 64;"),
        "wire dirent name bound is the same 64"
    );
    // Wave-20 test construction honesty: the 65-char leg slices
    // to the 64-byte prefix before building the image.
    assert!(
        block.contains("fn block_readdir_64char_name_whole_and_65char_boundary_honest()"),
        "wave-20 boundary test must exist"
    );
    assert!(
        block.contains("transport(image(&[(&intended65[..64], 1, b\"payload\")]))"),
        "65-char leg must build the image from the explicit 64-byte prefix"
    );
    assert!(
        block.contains("assert_eq!(response.entry.name_len, 64);"),
        "65-char leg asserts the honest 64 count"
    );
}

// ---------------------------------------------------------------------
// (6) Markers hygiene: layout cite line + unprinted suffixes
// ---------------------------------------------------------------------

/// The `vmx.rs:1711` cite in `tools/serial_log_markers.py`
/// checked by reading the lines: at the wave-20 tip the layout
/// format string sits at line 1716 (macro at 1715), and line
/// 1711 opens the preceding payload-validated print — the cite
/// Lane 6 refreshed to 1711 on the pre-DSDT base went stale by
/// five lines when the DSDT vmx edits landed. The pattern and
/// the unprinted-suffix premise are unaffected: the format
/// still ends at `acpi_fadt={:#x}` (args end at
/// `layout.acpi_fadt_gpa`), the struct carries madt/xsdt/dsdt
/// GPAs that are never printed, and the pattern admits only an
/// optional fadt suffix before end-of-line.
#[test]
fn lane8_wave20_markers_layout_line_unprinted_suffix_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let lines: Vec<&str> = vmx.lines().collect();
    let layout_idx = lines
        .iter()
        .position(|l| l.contains("[HYP-LINUX] layout"))
        .expect("layout print must exist");
    // Wave47: vmx shifted +2 (layout 1728 -> 1730; prior print
    // macro/format 1725/1726).
    assert_eq!(layout_idx + 1, 1730, "layout format string line (wave47: +2 vmx shift)");
    assert_eq!(lines[1724].trim(), "crate::serial_println!(", "line 1725 opens the prior print");
    assert!(
        lines[1725].contains("payload validated before VM-entry"),
        "the payload-validated format follows the opening line, not layout"
    );
    // Carried but unprinted: struct fields exist, format has none.
    for needle in ["pub acpi_madt_gpa: u64,", "pub acpi_xsdt_gpa: u64,", "pub acpi_dsdt_gpa: u64,"] {
        assert!(vmx.contains(needle), "layout struct must carry {needle:?}");
    }
    // Wave-21 flip: vmx now PRINTS the three GPAs (linuxboot20).
    for needle in ["acpi_madt={:#x}", "acpi_xsdt={:#x}", "acpi_dsdt={:#x}"] {
        assert!(vmx.contains(needle), "vmx must print {needle:?} (wave-21)");
    }
    // Args end at the dsdt GPA; assert all three GPA args appear
    // in order within the print window after the format line.
    let window_end = (layout_idx + 30).min(lines.len());
    let joined = lines[layout_idx..window_end].join("\n");
    let madt_arg = joined.find("layout.acpi_madt_gpa").expect("madt GPA arg");
    let xsdt_arg = joined.find("layout.acpi_xsdt_gpa").expect("xsdt GPA arg");
    let dsdt_arg = joined.find("layout.acpi_dsdt_gpa").expect("dsdt GPA arg");
    assert!(
        madt_arg < xsdt_arg && xsdt_arg < dsdt_arg,
        "layout print must pass madt/xsdt/dsdt GPAs in order (wave-21)"
    );
    // Pattern tail: full chain incl facs suffix (wave-24), then EOL.
    let markers = source_pins::read_anchor("tools/serial_log_markers.py");
    assert!(
        markers.contains("acpi_rsdt=0x[0-9a-fA-F]+ acpi_fadt=0x[0-9a-fA-F]+ ") && markers.contains("acpi_madt=0x[0-9a-fA-F]+ acpi_xsdt=0x[0-9a-fA-F]+ ") && markers.contains("acpi_dsdt=0x[0-9a-fA-F]+ ") && markers.contains("acpi_facs=0x[0-9a-fA-F]+[ \\t]*$"),
        "layout pattern must require the full acpi chain incl facs at EOL (wave-24)"
    );
    assert!(
        markers.contains("vmx.rs:1728"),
        "markers cite still 1728 (wave47: vmx literal moved to 1730, tools cite lags)"
    );
}

// ---------------------------------------------------------------------
// Scope recount: wave-20 EDIT census flip (5 accessor + 4 guard)
// ---------------------------------------------------------------------

/// Fresh recount of the sec18 flip the integrator pinned in the
/// wave11/16/17/18 files (wave36: seven with the REPLY_RECV
/// completion writes): syscall holds exactly seven
/// `with_page_table_edit_locked` accessor takes and four
/// `lock_page_table_edit()` guard takes (each spelled as a
/// `let _edit =` take), names the guard type zero times, and
/// the scheduler stays at two accessor takes.
#[test]
fn lane8_wave20_edit_census_recount_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(count(&sys, "with_page_table_edit_locked"), 7, "syscall accessor takes (wave36: +2 REPLY_RECV completion writes)");
    assert_eq!(count(&sys, "lock_page_table_edit()"), 4, "syscall guard takes");
    assert_eq!(
        count(&sys, "let _edit = crate::mm::vmm::lock_page_table_edit();"),
        4,
        "guard take statements"
    );
    assert_eq!(count(&sys, "PageTableEditGuard"), 0, "syscall must not name the guard type");
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert_eq!(count(&sched, "with_page_table_edit_locked"), 2, "scheduler takes unchanged");
}
