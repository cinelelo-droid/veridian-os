//! `r_corr_e2e_plt6` -- lane `corr/e2e-plt6` (corr-e2e-plt6):
//! corrective leg on the functional track closing F-E2E-PLT-6 (M) --
//! the late-boot IPC livelock the e2e-platform lane documented:
//! `IPC_TIMEOUT_LAPSED deadline==now` + `SYS_REPLY_RECV: reply target 9
//! not waiting` + `[D3] ERR op=0xffffffffffffffff` retry storm
//! starving the single vCPU inside the domain spawn sweep (wanders:
//! pre-console in `manual-boot-livelock.log`, post-claim in
//! `post-claim-stall.log`; zero such prints in reference-era logs).
//!
//! Root cause: `libveridian::syscalls::ipc_deadline_after(0)` derived
//! `sched_now_us() + 0 == now` -- a nonzero BORN-EXPIRED deadline for
//! every caller that meant "block on reply" (`PULL_TIMEOUT_US = 0` in
//! vfs_server and assistant; every serve loop's `recv_out(door, out,
//! 0)`). SYS_CALL's send leg commits the request, the arm gate lapses
//! instantly, and the caller retries while the server still holds (and
//! answers) the torn request; each refused answer returns `u64::MAX`
//! to the server's reply-bound door loop, which dispatched MAX as an
//! op -> `unknown-op` ERR -> another torn request. Per-call storm
//! generator, not a timing race.
//!
//! Heals:
//!   (a) `ipc_deadline_after` derives the `0` forever sentinel when
//!       `budget_us == 0` -- landed upstream as F-E2E-VFS-3
//!       (e2e-vfs-storage, PR #894) and adopted verbatim at this
//!       lane's rebase to `34fbad1e8`; matches the ABI row and
//!       `arm_ipc_timeout_from_frame`'s `frame.r15 == 0` short-circuit;
//!       every frozen `inout("r15") ipc_deadline_after(timeout_us)`
//!       asm literal stands verbatim;
//!   (b) THIS lane's residual hardening: BOTH reply-bound door loops
//!       consume lapse-band returns and empty landings on the plain
//!       recv leg -- blk's `reply_recv_word` (recv_msg's own
//!       non-delivery filter) and vfs_server's `reply_one` (idx=9,
//!       the storm's `reply target`). A refused/torn wake can no
//!       longer reach either op dispatch, so `op=-1 unknown-op` ERR
//!       traffic is impossible. Upstream did not touch the reply-bound
//!       loops; without (b) a lapse-band wake still mints `op=-1`
//!       dispatch ERRs.
//!
//! Residual wedge (NOT this finding): at a653081bc every boot --
//! including a pristine upstream-only image -- dies inside init's
//! Phase 7 Part 4 (guest idle, 0% CPU) after `[D3] vfs registered`;
//! zero signature lines. Same class as F-E2E-SVC-3 (post-claim IRQ4
//! never delivers), owned by the sibling corr lane. Receipt:
//! `upstream-a653081bc.r1.log`.
//!
//! Doc `docs/tracku/CORR_E2E_PLT6.md`; sidecar
//! `kernel/logs/solo-integration/corr-e2e-plt6.cmd.txt`; evidence
//! `kernel/logs/corr-e2e-plt6/` (pre-heal boot, three post-heal
//! scripted boots crossing the sweep signature-free, upstream-wedge
//! receipt). `| corr-e2e-plt6 |` is the TRACK-U END row;
//! F-E2E-PLT-6 flipped `| corr-e2e-plt6 | MERGED |` in AUDIT_FINDINGS.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const VBLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const DOC: &str = "docs/tracku/CORR_E2E_PLT6.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-e2e-plt6.cmd.txt";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const EVIDENCE: &str = "kernel/logs/corr-e2e-plt6";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice the FLATTENED source from `start_marker` to `end_marker`.
    /// Panics when either is absent -- a moved anchor is a pin failure,
    /// never a silent pass.
    fn flat_between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let f = flat(src);
        let start = f
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &f[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    // ---------------------------------------------------------------
    // Heal (a): the derivation point honors the ABI sentinel.
    // ---------------------------------------------------------------

    /// `ipc_deadline_after(0)` must derive the `0` forever sentinel,
    /// never `sched_now_us() + 0` -- a born-expired absolute instant
    /// that lapses at the arm gate on every call. The healed body
    /// (upstream F-E2E-VFS-3, adopted at this lane's rebase) returns
    /// `0` for a zero budget before the clock read.
    #[test]
    fn healed_deadline_sentinel() {
        let body = flat_between(
            &read_anchor(LIBVERIDIAN),
            "pubfnipc_deadline_after(",
            "///SendanIPCmessage",
        );
        for needle in [
            "budget_us==0",
            "ifbudget_us==0{0}else{sched_now_us().saturating_add(budget_us)}",
        ] {
            assert!(
                body.contains(needle),
                "ipc_deadline_after lost `{needle}` -- the upstream 0 = forever sentinel form must stand"
            );
        }
        // the born-expired encoding must not survive: no path derives a
        // deadline from a zero budget.
        assert!(
            !body.contains("sched_now_us()+0"),
            "ipc_deadline_after still mints now for budget 0"
        );
    }

    /// The kernel-side forever bypass the sentinel feeds: r15 == 0
    /// skips arming entirely. If the short-circuit moved, the healed
    /// userland encoding would silently re-arm.
    #[test]
    fn frozen_arm_gate_stands() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        assert!(
            m.contains("frame.r15==0||scheduler::arm_ipc_timeout(frame.r15,"),
            "arm_ipc_timeout_from_frame lost its r15==0 short-circuit -- the healed sentinel depends on it"
        );
    }

    // ---------------------------------------------------------------
    // Heal (b): the storm's amplifier consumes, never dispatches.
    // ---------------------------------------------------------------

    /// The blk provider's reply-bound loop: a lapse-band return or an
    /// empty landing is consumed on the plain recv leg -- `op=-1
    /// unknown-op` can no longer be minted from a torn wake. The
    /// `w0 = reply_recv_word(door, reply, &mut out);` call-site literal
    /// stays verbatim (r27_4). The vfs server's `reply_one` gets the
    /// same consume via `userland_rt::recv_out` -- idx=9 was the
    /// storm's reply target.
    #[test]
    fn healed_reply_recv_consume() {
        let v = flat(&read_anchor(VBLK));
        for needle in [
            "w0=reply_recv_word(door,reply,&mutout);",
            "whileveridian_shared::syscall_abi::is_lapse_word(ret)||out[2]==0{out[2]=0;ret=recv_words(ep,out);yield_now();}",
        ] {
            assert!(
                v.contains(needle),
                "virtio-blk-driver lost `{needle}` -- the torn-wake consume must stand"
            );
        }
        let s = flat(&read_anchor(VFS));
        assert!(
            s.contains("whileis_lapse_word(ret)||out[2]==0{out[2]=0;ret=userland_rt::recv_out(ep,out,0);yield_now();}"),
            "vfs_server reply_one lost the torn-wake consume -- idx=9's door must filter non-deliveries"
        );
    }

    // ---------------------------------------------------------------
    // Census -- the touched files' line cells are LIVE at the heal.
    // ---------------------------------------------------------------

    /// Exact LoC of the healed files at lane tip; the r_audit_door2
    /// scope cell carries the same re-aimed syscalls count.
    #[test]
    fn census_cells_live() {
        let syscalls = read_anchor(LIBVERIDIAN);
        assert_eq!(
            syscalls.lines().count(),
            crate::pins::LIBVERIDIAN_SYSCALLS_RS_LOC,
            "libveridian/src/syscalls.rs line census drifted"
        );
        let vblk = read_anchor(VBLK);
        assert_eq!(
            vblk.lines().count(),
            2674 /* Re-aim (lane8): 2650 -> 2674 */,
            "crates/virtio-blk-driver/src/main.rs line census drifted"
        );
        let vfs = read_anchor(VFS);
        assert_eq!(
            vfs.lines().count(),
            886 /* Re-aim (lane8): 1289 -> 886 */,
            "vfs_server/src/main.rs line census drifted"
        ); /* Re-aim (merge-corr-e2e-plt6 integrator): 1238 -> 1289 live recount at merged tip (+51 successor-merge drift -- e2e-shell-lifecycle's SH-1 OP_PROBE_DEATH oracle + session-reap sweep landed in vfs_server) */
        let audit = read_anchor("kernel/tests/r01a-host/src/r_audit_door2.rs");
        assert!(
            audit.contains("\"libveridian/src/syscalls.rs\",\n                2331")
                || audit.contains("\"libveridian/src/syscalls.rs\", 2331"),
            "r_audit_door2 scope cell was not re-aimed to 2331"
        );
    }

    // ---------------------------------------------------------------
    // Boot receipts -- pre-heal signature, post-heal absence.
    // ---------------------------------------------------------------

    /// Pre-heal: the defect's storm signature stands on this tip in at
    /// least one captured boot (reference-era evidence already pinned
    /// by r_e2e_platform).
    #[test]
    fn scenario_receipts() {
        let pre = read_anchor(&format!("{EVIDENCE}/pre-heal-boot.log"));
        assert!(
            !pre.trim().is_empty(),
            "pre-heal boot log missing -- the reproduction evidence is the lane's baseline"
        );
        // The pre-heal boot reached the claim sweep (the post-claim
        // stall class is silent -- the storm's prints divert to the
        // held ring, per post-claim-stall.log) and wedged before the
        // scripted session could complete.
        assert!(
            pre.contains("U3WIRE") || pre.contains("[uart]"),
            "pre-heal boot never reached the claim sweep"
        );
        assert!(
            !pre.contains("[SHELL] parked") && !pre.contains("cmd=quit"),
            "pre-heal boot completed the scripted session -- no stall captured"
        );
        // Post-heal: the signature is dead -- every scripted boot
        // crosses the domain spawn sweep (the storm's kill zone; the
        // vfs registration proves the sweep ran to its D3 leg) with
        // ZERO livelock signature lines. The `veridian> ` prompt is
        // blocked at this tip by a DIFFERENT, deterministic upstream
        // wedge inside init's Phase 7 Part 4 -- the guest halts idle
        // exactly between the last RETYPE test and the phase's
        // closing prints, reproduced byte-for-byte on unmodified
        // a653081bc below. That wedge carries none of the finding's
        // signature lines and matches the post-claim IRQ4-never-
        // delivers class filed as F-E2E-SVC-3 (sibling corr lane).
        for n in 1..=3 {
            let post = read_anchor(&format!("{EVIDENCE}/post-heal-boot.r{n}.log"));
            assert!(
                post.contains("[D3] vfs registered"),
                "post-heal boot r{n} never crossed the spawn sweep"
            );
            for banned in [
                "IPC_TIMEOUT_LAPSED",
                "op=0xffffffffffffffff",
                "op=-1",
                "FAIL reason=mount",
            ] {
                assert!(
                    !post.contains(banned),
                    "post-heal boot r{n} still prints `{banned}` -- the storm is not healed"
                );
            }
            // `not waiting for server` is the one signature line the
            // scripted `reg-doomed` leg may print EXACTLY once per
            // boot -- it is the designed bounded typed refusal
            // (`IPC_TIMEOUT_FIRED idx=20` -> `reply-failure tolerated:
            // PASS`), not the storm. The storm is the unbounded retry
            // print: >1 occurrence is the livelock residue.
            let nowait = post.matches("not waiting for server").count();
            assert!(
                nowait <= 1,
                "post-heal boot r{n} prints `not waiting for server` {nowait}x -- the storm is not healed"
            );
        }
        // The residual wedge is NOT this lane's residual: a pristine
        // a653081bc image (no lane commits) wedges at the same exact
        // init position, guest idle (0% CPU), also with zero signature
        // lines -- the upstream-wedge receipt pins the hand-off.
        let up = read_anchor(&format!("{EVIDENCE}/upstream-a653081bc.r1.log"));
        assert!(
            !up.trim().is_empty(),
            "upstream a653081bc wedge receipt missing"
        );
        assert!(
            up.contains("[D3] vfs registered") && !up.contains("veridian> "),
            "upstream a653081bc boot did not reproduce the residual wedge"
        );
        for banned in ["IPC_TIMEOUT_LAPSED", "not waiting for server", "op=-1"] {
            assert!(
                !up.contains(banned),
                "upstream wedge still prints `{banned}` -- the storm is not healed"
            );
        }
    }

    // ---------------------------------------------------------------
    // Findings ledger -- the OPEN row flips to this lane, MERGED.
    // ---------------------------------------------------------------

    #[test]
    fn findings_row_flip() {
        let src = read_anchor(FINDINGS);
        assert!(
            src.contains("F-E2E-PLT-6"),
            "findings lost the F-E2E-PLT-6 row"
        );
        assert!(
            src.contains("| corr-e2e-plt6 | MERGED |"),
            "F-E2E-PLT-6 was not flipped to `| corr-e2e-plt6 | MERGED |`"
        );
    }

    // ---------------------------------------------------------------
    // Bookkeeping: doc, sidecar, ledger END row, lib admits, gitignore.
    // ---------------------------------------------------------------

    #[test]
    fn bookkeeping_and_ledger() {
        let doc = read_anchor(DOC);
        for needle in [
            "corr-e2e-plt6",
            "F-E2E-PLT-6",
            "ipc_deadline_after",
            "born-expired",
            "reply_recv_word",
            "IPC_TIMEOUT_LAPSED",
            "is_lapse_word",
        ] {
            assert!(doc.contains(needle), "CORR_E2E_PLT6.md missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        assert!(!sidecar.trim().is_empty(), "sidecar empty");
        let tracker = read_anchor(TRACKER);
        let last = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger has no rows");
        assert!(
            last.contains("| corr-e2e-plt6 |") || successor_admits(last),
            "ledger END row is not corr-e2e-plt6"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_corr_e2e_plt6;" || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_corr_e2e_plt6"
        );
        assert!(
            successor_admits("pub mod r_corr_e2e_plt6;"),
            "MODS missing self"
        );
        assert!(successor_admits("| corr-e2e-plt6 |"), "ROWS missing self");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-e2e-plt6/**/*.{log,txt}",
            "!kernel/logs/corr-e2e-plt6/**/*.log",
            "!kernel/logs/corr-e2e-plt6/**/*.txt",
            "!kernel/logs/solo-integration/corr-e2e-plt6.cmd.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing `{needle}`");
        }
    }

    /// The lane's re-aim markers -- lib.rs x4 (MODS + ROWS + END decl
    /// comment + the vfs_server census cell), r_audit_door2's syscalls
    /// cells x2, r_audit_door1's vfs_server cell x1.
    #[test]
    fn reaim_census() {
        let expected: &[(&str, usize)] = &[
            ("kernel/tests/r01a-host/src/lib.rs", 12),
            ("kernel/tests/r01a-host/src/r_audit_door2.rs", 4),
            ("kernel/tests/r01a-host/src/r_audit_door1.rs", 5),
            ("kernel/tests/r01a-host/src/r_audit_merge8.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge9.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge12.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge13.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge14.rs", 1),
        ];
        for (path, n) in expected {
            let text = read_anchor(path);
            assert_eq!(
                text.matches("Re-aim (corr-e2e-plt6)").count(),
                *n,
                "{path} Re-aim (corr-e2e-plt6) count drifted"
            );
        }
    }

    /// The repo root exists (sanity).
    #[test]
    fn repo_root_alive() {
        assert!(repo_root().exists());
    }
}
