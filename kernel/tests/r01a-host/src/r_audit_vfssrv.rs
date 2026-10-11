//! r_audit_vfssrv — lane audit/vfs-server (audit-vfs-srv):
//! hostile audit of the `vfs_server` crate as a unit — the
//! tmpfs-contract VFS service domain — covering the two boot arms,
//! the reply-bound `serve` loop (deposit-revoke, HELLO admission +
//! dead-holder sweep, CLOSE teardown), `serve_op`'s whole op
//! alphabet, the NEXT pull staging, the registry legs, the
//! provider transport closures, and the mailbox arm — with
//! `d3_session`/`d3_contract`, the in-process vfs-core client, the
//! kernel TCB-bind gates, and init's rights ceiling as the cited
//! cross-surfaces (doc: `docs/audits/AUDIT-VFS-SERVER.md`).
//!
//!   * Verdict: 0 critical / 1 Major / 2 minor / 11 nit.
//!   * F-AVS-1 (Major): the sessions-full sweep
//!     (vfs_server/src/main.rs:533-558) probes each bound tid with
//!     `tcb_bind_thread(PROBE_SLOT, tid).is_err()` — but the kernel's
//!     `ensure_tcb_target_isolation` (syscall/helpers.rs:252-262)
//!     refuses cross-root binds without REVOKE on the TCB cap, and
//!     the scratch TCB is minted from the domain bootstrap Untyped
//!     at exactly R|W|G (init/src/loader.rs:3199-3203) — every
//!     foreign-tid probe fails on AUTHORITY, not death, so a
//!     full-table HELLO releases all four live sessions and binds
//!     the newcomer. A second gate (mod.rs:1724, rebind needs
//!     REVOKE) caps "alive" answers at one even same-root.
//!   * F-AVS-2 (minor): OPEN records `fd.0 + 1` and replies raw
//!     `fd.0` (main.rs:679-690) where `fd.0` is the lowest-free slot
//!     of the GLOBAL `FileDescriptorTable` shared by all sessions
//!     (fd_table.rs:530-545, MAX_FD_COUNT=64; transport caps at
//!     D1_MAX_OPEN_HANDLES=16) — but every op gate refuses the wire
//!     word at `>= D3_VFS_MAX_FDS` = 8, so a transport fd ≥ 8 is a
//!     success-reply dead handle (unclosable until session
//!     teardown).
//!   * F-AVS-3 (minor, latent): both write legs
//!     (`domain_write_range` :1041, `provider_write_range` :1212)
//!     copy `data[base..base + 8]` under a `len % 512 == 0` gate
//!     while the chunk stride is 48 — any admitted length that isn't
//!     48-aligned panics OOB on its tail word (and the 48B chunks
//!     stride sector boundaries).
//!   * Nits: A-AVS-4 SEEK reply `off << 32` truncates ≥2³² offsets
//!     (byte_len image-declared, mount never bounds it to device
//!     capacity); A-AVS-5 post-seek stat/InvalidInput arms dead
//!     under the transport's own i128 clamp (A-V1-3); A-AVS-6
//!     VFS_CLOSE drops the token on `let _ =` close failure;
//!     A-AVS-7 no idle/lease expiry (four live holders starve the
//!     door); A-AVS-8 lookup leg leaves deposits unrevoked on
//!     non-success replies; A-AVS-9 reply_one failure re-dispatches
//!     on the previous `out`; A-AVS-10 probe_armed one-shot;
//!     A-AVS-11 provider_read_range `off > len` admits the
//!     zero-progress `off == len` tail; A-AVS-12 mbx_wait_rsp
//!     unbounded (documented); A-AVS-13 LS clips silently past 85
//!     rows; A-AVS-14 the bind-oracle idiom is shared verbatim with
//!     tmpfs/pm/registry.
//!   * Verified-good pinned at truth: per-message deposit-revoke
//!     ≤3 before dispatch; declared-length gates ahead of every arm
//!     (and ahead of read-only); fd word bounded before the +1
//!     token; interior-NUL + sentinel name/len refusal at request
//!     level; pull cursor can never underflow or overrun the stage;
//!     badge word never read (no privileged ops); write ops typed
//!     read-only; ATTR → typed unknown-op; tid-reuse impossible.
//!   * `| audit-vfs-server |` is the END ledger row and
//!     `kernel/logs/solo-integration/audit-vfs-srv.cmd.txt` holds
//!     the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-vfs-srv.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/AUDIT-VFS-SERVER.md";
    const VFSSRV: &str = "vfs_server/src/main.rs";
    const D3S: &str = "shared/src/d3_session.rs";
    const D3C: &str = "shared/src/d3_contract.rs";
    const FDT: &str = "crates/veridian-vfs-core/src/fd_table.rs";
    const BTP: &str = "crates/veridian-vfs-core/src/block_transport.rs";
    const KHELPERS: &str = "kernel/src/syscall/helpers.rs";
    const KMOD: &str = "kernel/src/syscall/mod.rs";
    const LOADER: &str = "init/src/loader.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";

    /// vfs_server file census: exactly main.rs at the audited LoC
    /// (central-table key).
    #[test]
    fn vfs_server_module_census() {
        let dir = repo_root().join("vfs_server/src");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("vfs_server/src not readable at {dir:?}: {e}"))
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".rs"))
            .collect();
        names.sort();
        assert_eq!(names, ["main.rs"], "vfs_server/src module census drifted");
        assert_eq!(
            read_anchor(VFSSRV).lines().count(),
            crate::expected_count(VFSSRV),
            "vfs_server/src/main.rs: LoC drifted from audited tip"
        );
        // Re-aim (corr-vfs-reap): 1241 -> 1215 — the F-AVS-1 sweep
        // retired and F-AVS-2/3 landed on the same file.
        assert_eq!(
            crate::expected_count(VFSSRV),
            1223 /* Re-aim (merge-w13-guest-oom union): 1215 -> 1223 at fused tip */
        );
    }

    /// Defect pins — each FAILS on the unfixed tree and passes once
    /// the mechanism-level fix lands (AUDIT-VFS-SERVER.md detail).
    #[test]
    fn defect_pins() {
        let vfssrv = read_anchor(VFSSRV);

        // F-AVS-1: the sessions-full sweep must not use a TCB bind as
        // its liveness oracle — a cross-root bind needs REVOKE the
        // R|W|G scratch can never carry, so `is_err()` answers
        // "dead" for every live foreign session. The fix shape is a
        // liveness oracle that isn't a bind (a tid-existence/snapshot
        // check, or no sweep at all). If the corrective instead lifts
        // the rights ceiling or splits the kernel error, re-derive
        // this pin at the repaired truth.
        assert!(
            !vfssrv.contains("tcb_bind_thread("),
            "F-AVS-1: sessions-full sweep still reaps live sessions — \
             tcb_bind_thread(...).is_err() conflates a cross-root \
             authority refusal (REVOKE required) with proven-death"
        );

        // F-AVS-2: OPEN must refuse (and close) when the transport
        // mints a handle the wire can't name — `fd.0` is a GLOBAL
        // fd_table slot, the wire bound is 8. Any refuse shape that
        // compares the transport fd to the wire bound before
        // `add_fd` closes the defect.
        assert!(
            vfssrv.contains("fd.0 >= D3_VFS_MAX_FDS")
                || vfssrv.contains("fd.0 as u64 >= D3_VFS_MAX_FDS")
                || vfssrv.contains("fd.0 as usize >= D3_VFS_MAX_FDS"),
            "F-AVS-2: OPEN still mints dead handles — a transport fd \
             >= D3_VFS_MAX_FDS replies success but every op gate \
             refuses it bad-handle"
        );

        // F-AVS-3: the write legs' tail word must not copy a full
        // 8 bytes from `data` unconditionally — either the slice is
        // bounded/padded, or the length gate tightens to the chunk
        // stride.
        assert!(
            !vfssrv.contains("data[base..base + 8]")
                || vfssrv.contains("data.len() % 48")
                || vfssrv.contains("data.len() % D3_CHUNK_BYTES"),
            "F-AVS-3: write legs still copy `data[base..base + 8]` — \
             a %512-clean length whose tail isn't 48-aligned panics \
             OOB"
        );
    }

    /// Presence pins — the verified-good invariants the audit relied
    /// on, frozen at the audited shapes.
    #[test]
    fn verified_good_invariants() {
        let vfssrv = read_anchor(VFSSRV);
        let d3s = read_anchor(D3S);
        let d3c = read_anchor(D3C);
        let fdt = read_anchor(FDT);
        let btp = read_anchor(BTP);
        let khelpers = read_anchor(KHELPERS);
        let kmod = read_anchor(KMOD);
        let loader = read_anchor(LOADER);

        // Per-message deposit-revoke ahead of dispatch, bounded at
        // the wire's 3 slots (m-U-1).
        for needle in [
            "if out[12] > 0",
            "cnode_revoke(out[13])",
            "1..out[12].min(3)",
        ] {
            assert!(vfssrv.contains(needle), "deposit-revoke drifted: {needle}");
        }

        // Declared-length gates on every armed arm (F-VFS-1-1),
        // ordered ahead of dispatch and the read-only refusal.
        for needle in [
            "D3_OP_NEXT if out[2] < 1 => short_args(op)",
            "D3_VFS_OPEN if out[2] < 5 => short_args(op)",
            "D3_VFS_READ if out[2] < 3 => short_args(op)",
            "D3_VFS_READ_BULK if out[2] < 3 => short_args(op)",
            "D3_VFS_CLOSE if out[2] < 2 => short_args(op)",
            "D3_VFS_LS if out[2] < 1 => short_args(op)",
            "D3_VFS_STAT if out[2] < 5 => short_args(op)",
            "D3_VFS_SEEK if out[2] < 4 => short_args(op)",
            "D3_VFS_CREATE if out[2] < 5 => short_args(op)",
            "D3_VFS_WRITE if out[2] < 8 => short_args(op)",
            "D3_VFS_DELETE if out[2] < 5 => short_args(op)",
        ] {
            assert!(vfssrv.contains(needle), "length gate drifted: {needle}");
        }

        // The fd word bounded before the +1 token arithmetic
        // (A-V1-2) — all four op sites share the one shape.
        assert_eq!(
            vfssrv
                .matches(">= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx,")
                .count(),
            4,
            "fd-bound gate census drifted (READ/READ_BULK/CLOSE/SEEK)"
        );

        // Interior-NUL name refusal + sentinel-shaped wire-name/len
        // refusals at request level (A-V1-6, F-VFS-REV-1-M2,
        // R-VFS2-REV-1-1).
        for needle in [
            "if !d3_wire_name_ok(&name)",
            "if !d3_wire_name_ok(&nw)",
            "if !d3_wire_len_ok(size)",
        ] {
            assert!(vfssrv.contains(needle), "wire refusal drifted: {needle}");
        }

        // Pull staging: clamped arm, zero-padded tail, stage cleared
        // on both teardown paths (m-U-6, F-D3-A-5).
        for needle in [
            "sess.arm_pull(idx",
            "((len - off).min(8)) as usize",
            "(&mut *(&raw mut SESS_STAGE))[idx].fill(0)",
            "static mut SESS: D3SessionTable",
            "[[u8; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS]",
        ] {
            assert!(
                vfssrv.contains(needle),
                "pull/stage surface drifted: {needle}"
            );
        }

        // Typed refusals: write ops read-only (R-U-4), unknown op,
        // no-session, sessions-full (via bind's Err).
        for needle in [
            "D3_VFS_CREATE | D3_VFS_WRITE | D3_VFS_DELETE",
            "d3_vfs_err(D3_VFS_ERR_READ_ONLY)",
            "d3_vfs_err(D3_VFS_ERR_UNKNOWN_OP)",
            "d3_vfs_err(D3_VFS_ERR_NO_SESSION)",
        ] {
            assert!(
                vfssrv.contains(needle),
                "refusal alphabet drifted: {needle}"
            );
        }
        // ATTR carries no arm on this provider — it must keep
        // falling to the typed unknown-op (contract-sanctioned).
        assert!(
            !vfssrv.contains("D3_VFS_ATTR"),
            "D3_VFS_ATTR gained an arm on the read-only blk provider — \
             the contract's unknown-op rule regressed"
        );
        // The badge word is never read: no privileged op exists on
        // this door, so no badge check is owed — keep it absent.
        assert!(
            !vfssrv.contains("out[3]"),
            "badge word read appeared — the door gained a privileged \
             arm without audit"
        );

        // Registry + provider legs: bounded retries, deadline-armed
        // calls, cap-deposit-verified lookup, Endpoint+ALL register.
        for needle in [
            "BLK_LOOKUP_RETRIES",
            "out.extra_caps_count > 0",
            "reg_msg.info.extra_caps = 1",
            "cap_type: CapType::Endpoint",
            "for _ in 0..PROVIDER_RETRIES",
            "checked_mul(512)",
            "mount_and_serve(rd, wr, tries_left - 1",
            "inlateout(\"rax\") 34u64 => ret",
        ] {
            assert!(vfssrv.contains(needle), "leg surface drifted: {needle}");
        }

        // d3_session table at the audited shape (the sweep's read
        // surface + the pull-cursor safety the audit relies on).
        for needle in [
            "pub fn bind(&mut self, tid: u64) -> Result<usize, u64>",
            "Err(D3_VFS_ERR_SESSIONS_FULL)",
            "pub fn bound_tid(&self, idx: usize) -> Option<u64>",
            "pub fn owns_fd(&self, idx: usize, fd: u64) -> bool",
            "s.pull_off < s.pull_len",
            "len.min(s.pull_stage)", /* Re-aim (corr-w25-shared): session pull_stage bound */
        ] {
            assert!(d3s.contains(needle), "d3_session drifted: {needle}");
        }

        // Wire constants at the audited values.
        for needle in [
            "D3_VFS_MAX_SESSIONS: usize = 4",
            "D3_VFS_MAX_FDS: usize = 8",
            "D3_BULK_MAX: usize = 4096",
            "D3_VFS_SESS_STAGE: usize = 512",
            "D3_CHUNK_DATA_WORDS: usize = 6",
            "D3_VFS_DIRENT_WORDS: usize = 6",
            "D3_VFS_ATTR: u64 = 0x4B",
            "D3_VFS_ATTR_EXEC: u64 = 1",
        ] {
            assert!(d3c.contains(needle), "d3_contract drifted: {needle}");
        }

        // The global fd_table the F-AVS-2 defect rides on: lowest-
        // free-slot allocate, 64 slots, 16-handle transport cap.
        for needle in [
            "MAX_FD_COUNT: usize = 64",
            "pub fn allocate(",
            "FileDescriptor::new(idx as i32)",
        ] {
            assert!(fdt.contains(needle), "fd_table drifted: {needle}");
        }
        assert!(
            btp.contains("D1_MAX_OPEN_HANDLES: usize = 16"),
            "transport handle cap drifted"
        );
        // The transport-side seek clamp that makes the post-seek
        // arms dead (A-AVS-5 cites it).
        assert!(
            btp.contains("clamp(0, entry.byte_len.min(i64::MAX as u64) as i128)"),
            "transport seek clamp drifted (A-V1-3)"
        );

        // Kernel anchors F-AVS-1 rides: the cross-root REVOKE gate
        // and the rebind REVOKE gate.
        for needle in [
            "fn ensure_tcb_target_isolation(",
            "REVOKE right required for cross-root control",
        ] {
            assert!(
                khelpers.contains(needle),
                "kernel isolation gate drifted: {needle}"
            );
        }
        assert!(
            kmod.contains("TCB object already bound; REVOKE right required to rebind"),
            "kernel rebind gate drifted"
        );
        // The rights ceiling: the domain bootstrap Untyped mints
        // R|W|G — X|V (incl. REVOKE) remain dropped.
        for needle in [
            "R|W|G is the least-privilege ceiling",
            "CapRights::RW.0",
            "CapRights::GRANT.0",
        ] {
            assert!(
                loader.contains(needle),
                "bootstrap rights ceiling drifted: {needle}"
            );
        }

        // A-AVS-14 sibling idiom — the shared bind-oracle shape the
        // corrective must audit as a class. Re-aim
        // (corr-probe-death-siblings): the tmpfs sibling sweep is
        // retired too — the idiom is gone from BOTH D3 providers; it
        // survives only in the REVOKE-carrying probes (registry's
        // init-minted scratch, init's PM probe).
        for needle in ["tcb_bind_thread", "PROBE_TCB_SLOT"] {
            assert!(
                !vfssrv.contains(needle) && !read_anchor(TMPFS).contains(needle),
                "bind-oracle idiom resurfaced in a D3 provider"
            );
        }
    }

    /// `let _ =` census — every drop-silently site at audited count;
    /// a new tolerated fallible op fails the suite.
    #[test]
    fn drop_silently_census() {
        let n = read_anchor(VFSSRV).matches("let _ =").count();
        assert_eq!(n, 6, "vfs_server: drop-silently census drifted ({n} != 6)");
    }

    /// Report pins: verdict, findings table census, section markers.
    #[test]
    fn report_sections() {
        let r = read_anchor(REPORT);
        for needle in [
            "0 critical / 1 Major / 2 minor / 11 nit",
            "F-AVS-1",
            "F-AVS-2",
            "F-AVS-3",
            "A-AVS-4",
            "A-AVS-5",
            "A-AVS-6",
            "A-AVS-7",
            "A-AVS-8",
            "A-AVS-9",
            "A-AVS-10",
            "A-AVS-11",
            "A-AVS-12",
            "A-AVS-13",
            "A-AVS-14",
            "tcb_bind_thread",
            "ensure_tcb_target_isolation",
            "D3_VFS_MAX_FDS",
            "D3_CHUNK_BYTES",
        ] {
            assert!(r.contains(needle), "AUDIT-VFS-SERVER.md missing {needle}");
        }
        let rows = r.lines().filter(|l| l.starts_with("| F-AVS-")).count();
        assert_eq!(rows, 3, "findings row count drifted");
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits
    /// MODS and ROWS members present, ledger row at END, sidecar
    /// tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_vfssrv;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_vfssrv must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_vfssrv\"", "\"| audit-vfs-server |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-vfs-server |") || crate::successor_admits(last),
            "audit-vfs-server must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-vfs-server)` marker census — 4 in lib.rs
    /// (MODS insert, ROWS insert, expected_count new-keys block, END
    /// decl block); zero production bytes changed by this lane.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-vfs-server)").count(),
            4,
            "Re-aim (audit-vfs-server) marker census drifted"
        );
    }
}
