//! Lane-09 r6 per-row spawn quota — source pins for the guest-facing
//! wiring that cannot run on host (the arithmetic itself is covered
//! live by `init/tests/exec-loader-host`'s `quota_tests`, which mount
//! `frameut.rs`/`dynrows.rs` verbatim):
//!
//!   * `frameut::ROW_QUOTA_PAGES` — the pool-fair-share cap and the
//!     `quota_allows` predicate the loader consults;
//!   * `loader::spawn_component` — the quota gate runs BEFORE the
//!     pool preflight and before `vspace_create`, so an over-cap
//!     image refuses typed `SpawnFail::QuotaExceeded` with nothing
//!     carved (fail-closed, never a truncated admit);
//!   * `spawn_op_run` — reply 20 (`SPAWN_REPLY_QUOTA_EXCEEDED`),
//!     distinct from the pool-edge reply 14, plus the `[MM] quota`
//!     serial marker and the `note_quota_refused` row epitaph;
//!   * shell decode — reply 20 renders a refusal verdict, not the
//!     generic failure line;
//!   * `gcp_agent` — the exec spawn path carries the same typed edge
//!     to `ERRNO_ENOMEM` (12) instead of collapsing to EIO;
//!   * `memhog` — the evidence payload is a workspace member, built
//!     and staged into the initramfs by create-disk.ps1;
//!   * the audit: no post-spawn growth path is reachable by `run`
//!     children — `vspace-map-anon` is a dev-only kernel feature,
//!     default OFF, so the at-spawn bound is the honest one;
//!   * the r7 seam: `dynrows::charged_pages` + `try_charge`/`uncharge`
//!     keep the per-row ledger `mem` now renders, and the dev-gated
//!     MAP_ANON arm already carries its map-site gate
//!     (`count_user_leaf_pages` vs `MAP_ANON_VSPACE_BUDGET`) so the
//!     feature flip cannot silently bypass the per-row cap.

fn init_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../../init/src/{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
    .replace("\r\n", "\n")
}

fn tool_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../../{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
    .replace("\r\n", "\n")
}

/// The cap exists, is documented as the 4 MiB pool's fair share, and
/// is consulted through a dedicated predicate — no open-coded `<=`
/// scattered across the loader.
#[test]
fn row_quota_pages_constant_and_gate() {
    let f = init_src("frameut.rs");
    assert!(
        f.contains("pub const ROW_QUOTA_PAGES"),
        "frameut must define ROW_QUOTA_PAGES"
    );
    assert!(
        f.contains("pub fn quota_allows("),
        "frameut must expose quota_allows"
    );
    // The formula must be pool-capacity ÷ table-size — a fixed
    // constant not derived from the pool would silently drift.
    assert!(
        f.contains("POOL_BYTES / 4096) / crate::dynrows::DYN_SPAWN_MAX"),
        "ROW_QUOTA_PAGES must be (POOL_BYTES/4096)/DYN_SPAWN_MAX"
    );
}

/// Loader order is the security property: quota BEFORE pool
/// preflight BEFORE `vspace_create` — a refusal with zero doomed
/// carves, and "over-quota" is never mistaken for "pool exhausted".
#[test]
fn loader_quota_gate_precedes_pool_preflight_and_carves() {
    let l = init_src("loader.rs");
    assert!(
        l.contains("QuotaExceeded(u64)"),
        "SpawnFail must carry a typed QuotaExceeded(need)"
    );
    let spawn = l.find("pub fn spawn_component(").expect("spawn_component");
    let quota = l.find("quota_allows(need_pages)").expect("quota gate");
    let pool = l
        .find("frameut::spawn_preflight(need_pages)")
        .expect("pool preflight");
    // First vspace_create AFTER spawn_component's signature — the file
    // mentions it in earlier comments and the SpawnGuard struct.
    let vspace = spawn
        + l[spawn..]
            .find("vspace_create")
            .expect("vspace_create");
    assert!(spawn < quota, "gate must live inside spawn_component");
    assert!(
        quota < pool,
        "quota check must precede the pool preflight so a hog image \
         reports 'quota', not 'pool exhausted'"
    );
    assert!(
        quota < vspace,
        "quota check must precede vspace_create — nothing carved on refusal"
    );
    // need_pages is the WHOLE mapped footprint, argv page included.
    let seg = &l[spawn..quota];
    assert!(
        seg.contains("image_pages") && seg.contains("heap_pages") && seg.contains("argv_pages"),
        "need_pages must be image + stack + heap + argv"
    );
    assert!(
        seg.contains("frameut::STACK_PAGES"),
        "stack pages must enter the quota arithmetic"
    );
}

/// The spawn service maps the typed edge to reply 20, records the
/// refusal on the row, and prints the [MM] quota marker. Reply 20
/// must not collide with the existing reply space (0..=15 + DATA tag).
#[test]
fn spawn_op_run_quota_reply_and_marker() {
    let m = init_src("main.rs");
    assert!(
        m.contains("const SPAWN_REPLY_QUOTA_EXCEEDED: u64 = 20"),
        "reply 20 = quota exceeded"
    );
    // Non-collision: no other reply constant may claim 20, and the
    // reply space must not overlap the DATA tag bit.
    for decl in [
        "SPAWN_REPLY_OK",
        "SPAWN_REPLY_NOT_FOUND",
        "SPAWN_REPLY_SPAWN_FAILED",
        "SPAWN_REPLY_TABLE_FULL",
        "SPAWN_REPLY_BAD_NAME",
        "SPAWN_REPLY_BAD_OP",
        "SPAWN_REPLY_NOT_ELF",
        "SPAWN_REPLY_BAD_INDEX",
        "SPAWN_REPLY_NOT_RUNNING",
        "SPAWN_REPLY_KILL_FAILED",
        "SPAWN_REPLY_TOO_BIG",
        "SPAWN_REPLY_BINARY",
        "SPAWN_REPLY_DRAINING",
        "SPAWN_REPLY_ARGS_TOO_BIG",
        "SPAWN_REPLY_UNTYPED_EXHAUSTED",
        "SPAWN_REPLY_VFS_UNAVAILABLE",
        "SPAWN_REPLY_VFS_EXISTS",
        "SPAWN_REPLY_VFS_BUSY",
    ] {
        let pat = format!("const {decl}: u64 = 20;");
        assert!(!m.contains(&pat), "reply space collision: {decl} = 20");
    }
    let quota_arm = m
        .find("Err(crate::loader::SpawnFail::QuotaExceeded(need))")
        .expect("quota arm in spawn_op_run");
    let body = &m[quota_arm..quota_arm + 1600];
    for needle in [
        "[MM] quota row ",
        "note_quota_refused",
        "SPAWN_REPLY_QUOTA_EXCEEDED",
        "ROW_QUOTA_PAGES",
    ] {
        assert!(body.contains(needle), "quota arm must {needle}");
    }
}

/// The shell's run-reply decoder names the refusal — a distinct
/// verdict, never collapsed into the generic spawn-failed line.
#[test]
fn shell_decodes_quota_reply() {
    let m = init_src("main.rs");
    let arm = m
        .find("reply == SPAWN_REPLY_QUOTA_EXCEEDED")
        .expect("shell decode arm");
    let body = &m[arm..arm + 900];
    assert!(
        body.contains("run: quota refused"),
        "shell must print a quota-refused verdict"
    );
}

/// `tasks`/`mem` surface the refusal: the dyn-rows model carries the
/// cause, the `need=` figure, and the render — and `mem`'s row loop
/// must display a quota-refused row, not silently skip non-LIVE rows.
#[test]
fn tasks_and_mem_surface_quota_state() {
    let d = init_src("dynrows.rs");
    for needle in [
        "pub const DYN_CAUSE_QUOTA",
        "\"quota-refused\"",
        "pub fn note_quota_refused",
        "pub fn quota_need",
    ] {
        assert!(d.contains(needle), "dynrows must carry {needle}");
    }
    let m = init_src("main.rs");
    let mem = m.find("fn spawn_op_mem()").expect("spawn_op_mem");
    let body = &m[mem..(mem + 6000).min(m.len())];
    for needle in [
        "DYN_CAUSE_QUOTA",
        "quota-refused",
        "ROW_QUOTA_PAGES",
        "quota_need",
    ] {
        assert!(body.contains(needle), "spawn_op_mem must render {needle}");
    }
}

/// The GCP exec child draws on the same spawn pool and must map the
/// typed edge to ENOMEM — never collapse it to EIO (which would
/// invite retries against a policy bound no retry can lift).
#[test]
fn gcp_agent_maps_quota_to_enomem() {
    let g = init_src("gcp_agent.rs");
    assert!(
        g.contains("Err(crate::loader::SpawnFail::QuotaExceeded(need))"),
        "gcp_agent must match the quota edge"
    );
    assert!(g.contains("ERRNO_ENOMEM"), "gcp_agent must report ENOMEM");
    let s = std::fs::read_to_string(format!(
        "{}/../../../shared/src/gcp_exec.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
    .replace("\r\n", "\n");
    assert!(
        s.contains("pub const ERRNO_ENOMEM: u32 = 12"),
        "shared gcp_exec must define ENOMEM = Linux 12"
    );
}

/// `run memhog` is the live evidence path: the crate is a workspace
/// member, create-disk builds and stages `memhog.elf`, and the tar
/// member list names it — a missing link fails QEMU with 'not found'
/// instead of the quota verdict this round exists to show.
#[test]
fn memhog_is_staged_into_initramfs() {
    let ws = tool_src("Cargo.toml");
    assert!(
        ws.contains("\"memhog\""),
        "memhog must be a workspace member"
    );
    let disk = tool_src("tools/create-disk.ps1");
    assert!(
        disk.contains("memhog\\Cargo.toml"),
        "create-disk must build the memhog crate"
    );
    assert!(
        disk.contains("memhog.elf"),
        "memhog.elf must be copied and tarred into the initramfs"
    );
    // The payload's own contract: a no_std probe whose 2 MiB .bss
    // data segment is the over-cap footprint itself.
    let probe = tool_src("memhog/src/main.rs");
    for needle in ["#![no_std]", "#![no_main]", "HOG", "_start"] {
        assert!(probe.contains(needle), "memhog must define {needle}");
    }
    assert!(
        probe.contains("2 * 1024 * 1024"),
        "HOG must be a 2 MiB .bss arena"
    );
}

/// THE AUDIT, pinned: the quota is an at-spawn bound because no
/// post-spawn growth path reaches `run` children — the only frame-
/// granting syscall a child could call is `SYS_VSPACE_MAP_ANON`,
/// gated behind a dev-only kernel feature the production profile
/// never enables. If that changes, this pin fails and the quota must
/// move to the mapping site, not silently stay at spawn.
#[test]
fn audit_no_post_spawn_growth_path_for_run_children() {
    let kc = tool_src("kernel/Cargo.toml");
    let default = kc.find("default =").expect("features.default");
    let seg = &kc[default..default + 40];
    assert_eq!(
        seg.lines().next().unwrap(),
        "default = []",
        "kernel default feature set must stay empty (vspace-map-anon OFF)"
    );
    let sa = std::fs::read_to_string(format!(
        "{}/../../src/syscall/mod.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
    .replace("\r\n", "\n");
    // The dispatch arm `SYS_VSPACE_MAP_ANON =>` must be immediately
    // followed by the dev-only cfg gate — the body itself is cfg'd
    // out, so the arm can only ever return the not-implemented word.
    let arm = sa
        .find("SYS_VSPACE_MAP_ANON =>")
        .expect("anon dispatch arm");
    let window = &sa[arm..arm + 400];
    assert!(
        window.contains("cfg(feature = \"vspace-map-anon\")"),
        "SYS_VSPACE_MAP_ANON must stay feature-gated — it is the only          post-spawn frame-growth path a child could reach"
    );
}


/// r7 SEAM, pinned: the "move the quota gate to the mapping site"
/// requirement is implemented at the map site even while the feature
/// stays OFF — the arm refuses `num_pages > MAP_ANON_VSPACE_BUDGET -
/// count_user_leaf_pages(root)` BEFORE the first PMM allocation, so
/// enabling the feature cannot create an unaccounted growth path.
/// The leaf count is DERIVED from the live page tables: spawn-
/// installed pages, cap-mapped frames, and earlier anon growth all
/// count against the same 256-page per-row mirror.
#[test]
fn audit_map_site_gate_exists_inside_the_gated_arm() {
    let sa = std::fs::read_to_string(format!(
        "{}/../../src/syscall/mod.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
    .replace("
", "
");
    let arm = sa
        .find("SYS_VSPACE_MAP_ANON =>")
        .expect("SYS_VSPACE_MAP_ANON arm");
    let body = &sa[arm..arm + 6000];
    for needle in [
        "count_user_leaf_pages(caller_root)",
        "MAP_ANON_VSPACE_BUDGET",
        "[MM] map-anon quota refused",
    ] {
        assert!(body.contains(needle), "the gated arm must {needle}");
    }
    let abi = std::fs::read_to_string(format!(
        "{}/../../src/syscall/abi.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
    .replace("
", "
");
    assert!(
        abi.contains("MAP_ANON_VSPACE_BUDGET: u64 = 256"),
        "the kernel mirror must be the literal 256-page budget"
    );
    let v = std::fs::read_to_string(format!(
        "{}/../../src/mm/vmm.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
    .replace("
", "
");
    let walker = v
        .find("pub fn count_user_leaf_pages")
        .expect("the leaf-count walker exists in mm/vmm.rs");
    let cfg = v[..walker]
        .rfind("#[cfg(feature = \"vspace-map-anon\")]")
        .expect("the walker is feature-gated with its only caller");
    assert!(
        walker - cfg < 400,
        "the cfg attribute must sit directly on the walker"
    );
}

/// r7 SEAM, init side: `mem` renders the charge ledger, not a
/// spawn-snapshot — `charged_pages` is seeded by `note_mapped` (the
/// spawn commit IS the first charge) and grown by `try_charge`, so a
/// future admitted map is reflected in `mapped=N/256` without the
/// operator-visible format changing.
#[test]
fn mem_renders_the_charge_ledger_not_a_spawn_snapshot() {
    let d = init_src("dynrows.rs");
    for needle in [
        "pub charged_pages: u64",
        "pub fn try_charge(",
        "pub fn uncharge(",
        "pub fn charged_pages(",
    ] {
        assert!(d.contains(needle), "dynrows must carry {needle}");
    }
    // note_mapped seeds the ledger: the spawn footprint is the first
    // charge, so a generation never holds uncharged mapped pages.
    let note = d.find("pub fn note_mapped").expect("note_mapped");
    let seg = &d[note..note + 900];
    assert!(
        seg.contains("charged_pages"),
        "note_mapped must seed charged_pages with the spawn footprint"
    );
    let m = init_src("main.rs");
    let mem = m.find("fn spawn_op_mem()").expect("spawn_op_mem");
    let body = &m[mem..(mem + 6000).min(m.len())];
    assert!(
        body.contains("charged_pages"),
        "spawn_op_mem must render the charge ledger"
    );
    assert!(
        body.contains("mapped="),
        "the operator-visible mapped=N/256 format is preserved"
    );
}
