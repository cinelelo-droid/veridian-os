//! r_audit_door1 — lane audit-door-1 (audit/door-1): read-only
//! adversarial audit of every userland IPC door/server message
//! handler, groundwork for Track U Wave B (argv/spawn extensions).
//!
//!   * Verdict: 0 critical / 0 major / 0 minor / 10 latent-or-note —
//!     every production door bounds-checks untrusted fields before
//!     use, runs reply-bound SYS_REPLY_RECV (no wrong-caller path),
//!     revokes deposited caps on all paths, refuses unknown op codes
//!     typed, and derives authority from the kernel `sender_tid`
//!     (the registry's `badge != 0` REGISTER gate is the single
//!     deliberate exception).
//!   * Latents recorded: registry cap-type confusion relay
//!     (F-DOOR-1), bootstrap registry_srv silent-drop + never-revoked
//!     deposits + no default arm (F-DOOR-2/-3), tmpfs generation
//!     saturation horizon (F-DOOR-4), llm_agent one-shot handshake
//!     (F-DOOR-5), init harness deposit leaks + checksum-cptr quirk
//!     (F-DOOR-6/-7), choreo notification-bit sender-blindness
//!     (F-DOOR-8), spawn HELLO reserved-word laxity (F-DOOR-9),
//!     proc_table optimistic-live window (F-DOOR-10).
//!   * Merge parity: `634a8ac4` preserved both sides — all three
//!     F-SV1 hunks survive vs base `11f7f9ac`; vs corr `3c397cf5`
//!     only the class2 SHELL_VARS_MAX comment (+5) is added;
//!     assist_toolcall.rs zero-diff.
//!   * `| audit-door-1 |` is the END ledger row and
//!     `kernel/logs/solo-integration/audit-door-1.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-door-1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/AUDIT-DOOR-1.md";

    fn count_in(dirs: &[&str], needle: &str) -> usize {
        let mut n = 0usize;
        let mut stack: Vec<_> = dirs.iter().map(|d| repo_root().join(d)).collect();
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                if p.file_name().is_some_and(|x| x == "target") {
                    continue;
                }
                for e in std::fs::read_dir(&p).expect("scope dir unreadable") {
                    stack.push(e.unwrap().path());
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                n += t.matches(needle).count();
            }
        }
        n
    }

    /// Exact serve-loop census for the in-scope door files: the
    /// reply-bound `w0 = reply_one(door` / `w0 = recv_out(door)`
    /// pair, the deposit-window `out[12]` leg, and the per-op
    /// `out[2] <` arg-length gates. Any handler added, removed, or
    /// restructured trips this census — Wave B edits must re-aim it.
    #[test]
    fn door_census_exact() {
        // reply-bound serve loops: one recv + one reply_recv per door.
        for f in ["vfs_server", "tmpfs", "console", "assistant"] {
            let src = read_anchor(&format!("{f}/src/main.rs"));
            assert_eq!(
                src.matches("w0 = reply_one(door").count(),
                1,
                "{f}: reply-bound loop count drifted"
            );
            assert_eq!(
                src.matches("w0 = recv_out(door").count(),
                1,
                "{f}: recv-bound loop count drifted"
            );
            // Per-message deposit-window leg `out[12]` (check +
            // revoke). Re-aim (userland-rt-r1): assistant's revoke
            // leg moved into the shared `door_revoke_deposits`
            // helper — its `out[12]` census is 0-by-helper (A-AURT-12).
            if f == "assistant" {
                assert_eq!(
                    src.matches("userland_rt::door_revoke_deposits(&out)")
                        .count(),
                    1,
                    "assistant: shared deposit revoke leg drifted"
                );
            } else {
                assert_eq!(
                    src.matches("out[12]").count(),
                    2,
                    "{f}: deposit revoke leg drifted"
                );
            }
        }
        // spawn door + registry crate run ipc_reply_recv directly.
        assert_eq!(
            read_anchor("pm/src/spawn_door.rs") /* Re-aim (pm-domain): init->pm move */
                .matches("ipc_reply_recv")
                .count(),
            3,
            "spawn_door reply-recv census drifted"
        );
        assert_eq!(
            read_anchor("registry/src/main.rs")
                .matches("ipc_reply_recv")
                .count(),
            2,
            "registry reply-recv census drifted"
        );
        // Per-op declared-length gates (the a-vfs-corr F-VFS-1-1 shape).
        for (f, want) in [("vfs_server", 13usize), ("tmpfs", 14usize)] {
            // Re-aim (tmpfs-exec): +1 — the D3_VFS_ATTR short-args guard
            // row joins the declared-length ladder.
            assert_eq!(
                read_anchor(&format!("{f}/src/main.rs"))
                    .matches("out[2] <")
                    .count(),
                want,
                "{f}: per-op length-gate census drifted"
            );
        }
        // Scratch-TCB dead-tid reclaim probes per door.
        for (f, want) in [
            (
                "registry/src/main.rs",
                8usize, /* Re-aim (registry-lease): +1 NOTIFY_EXIT verify probe */
            ),
            (
                "pm/src/spawn_door.rs",
                2, /* Re-aim (corr-probe-death-siblings): -2 — F-AVS-1 sibling sweep/KILL/reclaim probes retired; the 2 survivors are comment mentions */ /* Re-aim (registry-lease): +1 sweep_dead_domains domain probe */
            ),
            (
                "vfs_server/src/main.rs",
                0, /* Re-aim (corr-vfs-reap): F-AVS-1 — bind-as-liveness-oracle retired; no probe calls remain */
            ),
            (
                "tmpfs/src/main.rs",
                0, /* Re-aim (corr-probe-death-siblings): F-AVS-1 sibling — the HELLO dead-holder sweep retired; no probe calls remain */
            ),
        ] {
            assert_eq!(
                read_anchor(f).matches("tcb_bind_thread").count(),
                want,
                "{f}: liveness-probe census drifted"
            );
        }
        // Wire-safety helpers on the two D3 providers.
        for (f, names, lens) in [
            ("vfs_server/src/main.rs", 4usize, 3usize),
            (
                "tmpfs/src/main.rs",
                6, /* Re-aim (tmpfs-exec): +1 ATTR name bound */
                3,
            ),
        ] {
            let s = read_anchor(f);
            assert_eq!(
                s.matches("d3_wire_name_ok").count(),
                names,
                "{f} name bound"
            );
            assert_eq!(s.matches("d3_wire_len_ok").count(), lens, "{f} len bound");
        }
    }

    /// The two latents pinned at mechanism level, exact: bootstrap
    /// registry_srv's deposit discipline and tmpfs file generations
    /// saturating rather than refusing.
    ///
    /// Re-aim (door1-corr): F-DOOR-2/-3 closed — registry_srv now
    /// carries a `registry_srv_cnode_revoke`/`registry_srv_revoke_deposits`
    /// pair (2 `cnode_revok` occurrences) plus a revoke-only default
    /// arm; `UNKNOWN` stays 0 because the wire remains send-only (no
    /// typed refusal exists to send). The closure shape is pinned by
    /// `r_door1_corr`; this cell asserts the corrective landed.
    ///
    /// Re-aim (door2-corr): F-DOOR-4/-5 closed — tmpfs dead-slot reuse
    /// is tombstone-gated at `u32::MAX` (the bump still saturates —
    /// the `saturating_add` census is unchanged) and llm_agent bounds
    /// the accepted sender by the vision contract's exact delivered
    /// shape (no `tcb_bind_thread` — the agent CSpace holds no probe
    /// cap — so the zero census below is preserved, not weakened). The
    /// closure shapes are pinned by `r_door2_corr`.
    #[test]
    fn latent_mechanism_pins() {
        // Re-aim (wave-a-c5): the registry twin moved to
        // bootcheck/src/payload_registry.rs wholesale.
        let legacy = read_anchor("bootcheck/src/payload_registry.rs");
        assert_eq!(
            legacy.matches("cnode_revok").count(),
            2, // Re-aim (door1-corr): revoke helper def + revoke_deposits call
            "F-DOOR-2/-3: registry_srv lost its revoke — re-audit the corrective"
        );
        // The default arm is revoke-only: still no reply alphabet.
        assert_eq!(
            legacy.matches("UNKNOWN").count(),
            0,
            "registry_srv gained a typed reply — the send-only wire contract changed"
        );
        assert_eq!(
            read_anchor("tmpfs/src/main.rs")
                .matches("saturating_add")
                .count(),
            2,
            "F-DOOR-4: tmpfs generation arithmetic changed — re-audit the horizon"
        );
        // llm_agent's one-shot surface: exactly one ipc_receive-driven
        // handshake consumer, no authority probe.
        let llm = read_anchor("llm_agent/src/main.rs");
        assert_eq!(
            llm.matches("ipc_receive").count(),
            2,
            "llm recv surface changed"
        );
        assert_eq!(
            llm.matches("tcb_bind_thread").count(),
            0,
            "F-DOOR-5: llm_agent gained a sender probe — re-audit the latent"
        );
    }

    /// Typed error-alphabet census per door — the refusal lattice the
    /// audit classified. A door that silently drops or starts
    /// replying untyped drifts these counts.
    #[test]
    fn err_alphabet_census() {
        for (f, needle, want) in [
            (
                "pm/src/spawn_door.rs",
                "SPAWN_ERR_",
                33usize, /* Re-aim (corr-probe-death-siblings): -1 — the retired stale-binding leg no longer emits; the code stays reserved in the contract alphabet */ /* Re-aim (spawn-runv): +7 — RUNV/ARG arms' typed refusals */ /* Re-aim (merge registry-lease): +1 */ /* Re-aim (merge fix): -1 stray op_run duplicate removed */
            ), /* Re-aim (merge registry-lease): +1 notify/deadline refusal */
            /* Re-aim (door9-corr): 34 -> 33 — the mangled registry-lease merge resolution had duplicated one op_run arm's refusals; each refusal site is counted once at the repaired shape */ /* Re-aim (pm-internals-r1-corr): +1 — F-PMINT-2 provenance gate adds a SPAWN_ERR_NOT_SPAWNED arm in op_kill */
            (
                "vfs_server/src/main.rs",
                "D3_VFS_ERR_",
                33, /* Re-aim (corr-vfs-reap): +2 — F-AVS-2 TOO_MANY_FDS import + refuse site */
            ),
            ("tmpfs/src/main.rs", "D3_VFS_ERR_", 40), /* Re-aim (tmpfs-exec): +5 — ATTR arm arms + PERMISSION import */
            ("assistant/src/main.rs", "ASSIST_ERR_", 70),
            ("console/src/main.rs", "CONSOLE_ERR_", 10),
        ] {
            assert_eq!(
                read_anchor(f).matches(needle).count(),
                want,
                "{f}: {needle} alphabet census drifted"
            );
        }
    }

    /// Scoped-file line census — the 22 files the audit enumerates,
    /// exact line counts at 634a8ac4.
    ///
    /// Re-aim (merge audit-door-1): three cells re-derived on the merged
    /// tree — the class-3 corrective landed in between: vfs_server
    /// +5 (F-C3C-2 checked_mul stream bound), tmpfs +7 (F-C3B-2 DELETE
    /// arena erase), llm_agent +6 (F-C3C-3 Option-refusing int4 parts +
    /// checked ELF arithmetic). Mechanism counts above unchanged.
    #[test]
    fn scope_line_census_exact() {
        for (f, want) in [
            (
                "pm/src/spawn_door.rs",
                1307usize  /* Re-aim (sweep-w16-census): pm/src/spawn_door.rs recount -> 1_307 at sweep tip */, /* Re-aim (corr-probe-death-siblings): -32 — sweep_dead_domains + probe arming + HELLO reclaim + KILL stale-binding retired */ /* Re-aim (pm-internals-r1-corr): +19 — F-PMINT-2 provenance gate + F-PMINT-8 checked rollback delete + lease notify */ /* Re-aim (door-3-l2): -13 — arm_budget stages via the shared budget_*_words enumerators */ /* Re-aim (door-3): +15 — F-DOOR2-3 sentinel-name mint refusal in decode_name + doc */ /* Re-aim (pm-domain-r1-corr): +2 — N-PM-2 stale door-header/initramfs comment rewrites */ /* Re-aim (pm-wait): +18 — ADR-0013 stale-claim fix + Wave-B3 wait-readback doc paragraph */ /* Re-aim (wave-a-c6): +2 — the door-doc stale `sender_loop` claim re-derived (rides the init→pm rename) */ /* Re-aim (merge pm-domain): wave-a-c6 doc fix rides the rename */ /* Re-aim (pm-domain): -17 — arm_spawn_door/door-thread machinery out; entry thread serves */ /* Re-aim (merge door-9): +28 HELLO reserved-word + owner-scoped lapse legs over the 1288 merge-fix tip */ /* Re-aim (merge fix): stray op_run block removed */ /* Re-aim (merge spawn-runv-r1-corr): +25 bound-sender scoping */ /* Re-aim (merge exit-status-r1): +65 — band_dead_status probe + read-before-delete arms */ /* Re-aim (spawn-runv): +237 — ArgStage, RUNV/ARG arms, spawn_named split */
            ), /* Re-aim (registry-lease): +79 — notify_registry_exit + sweep_dead_domains + reap/kill reports */
            /* Re-aim (spawn-runv-r1-corr): +25 — owned_epoch snapshot, sender-scoped non-ARG lapse, epoch-end stage lapses, decode_name tail check */
            ("bootcheck/src/payload_registry.rs", 384), /* Re-aim (door1-corr): +40 — revoke helpers + refusal/default arms */
                                                        /* Re-aim (wave-a-c5): moved out of init/src */ /* Re-aim (door9-corr): 1275 -> 1293 — merge-mangle repair (program_preflight body restored, duplicate op_run dropped) + F-DOOR-9 reserved-word check + owner-scoped stage lapse */
            (
                "pm/src/proc_table.rs",
                310, /* Re-aim (pm-internals-r1-corr): +31 — F-PMINT-2 spawned provenance field + mark_* gates + F-PMINT-7 empty-name refusal */ /* Re-aim (merge exit-status-r1): +52 — proc liveness probe + status plumbing */ /* Re-aim (door-3-l1): +28 — name_field_pull_safe funnel guard (L-D3R-1) */
            ),
            ("pm/src/spawn_pool.rs", 400), /* Re-aim (w13-guest-oom): +3 — 1065..1112 extension census comments */
                                           /* Re-aim (pm-internals-r1-corr): -2 — F-PMINT-9 dead door constants out, F-PMINT-5 pm-root doc relabels + F-PMINT-6 used[index] guard in */ /* Re-aim (pm-domain): init->pm move */ /* Re-aim (door-3-l1): +57 — BUDGET pull-word sentinel-free const proof */ /* Re-aim (door-3-l2): +25 — shared budget_*_words enumerators consumed by both arm_budget and the proof */
            (
                "registry/src/main.rs",
                794, /* Re-aim (corr-registry-2-r1): +114 — member_tid + janitor gate + F-ARG2-1 arm doc */ /* Re-aim (registry-tidpin): +119 — member field, member decode + tombstone member rule + pin gate */
            ), /* Re-aim (registry-lease): +135 — tombstone machinery + NOTIFY_EXIT arm + doc header */
            /* Re-aim (door2-r1-corr): +33 scope field + badge gate */ /* Re-aim (registry-lease-r1-corr): +29 — R-RL-2 consult-before-drain reorder + R-RL-4 probe precision */ /* Re-aim (registry-lease-r2-corr): +1 — R-RL2-R2 interleaved-pass doc-header wording */ /* Re-aim (merge pm-domain): r1/r2 corr doc rows ride the move */
            ("vfs_server/src/main.rs", 1238), /* Re-aim (merge-w13-guest-oom union): 1215 -> 1223 at fused tip */ /* Re-aim (merge audit-door-1): +5 class-3 F-C3C-2 */
                                              /* Re-aim (corr-vfs-reap): -26 — F-AVS-1 sweep retired + F-AVS-2/3 */
                                              /* Re-aim (corr-e2e-plt6): +15 — F-E2E-PLT-6 reply_one torn-wake consume */
            (
                "tmpfs/src/main.rs",
                763, /* Re-aim (corr-probe-death-siblings): -43 — F-AVS-1 sibling HELLO sweep + probe arming retired */
            ), /* Re-aim (tmpfs-exec): +63 — attrs field + ATTR arm */
            /* Re-aim (class3-r1-corr): +7 R-CLASS3-2 truncate scrub */ /* Re-aim (merge audit-door-1): +7 class-3 F-C3B-2 */ /* Re-aim (door2-corr): +15 F-DOOR-4 tombstone gate */
            ("console/src/main.rs", 650), /* Re-aim (corr-e2e-plt6): upstream drift at a653081bc */ /* Re-aim (merge-w13-guest-oom union): console 543 -> 545 at fused tip */
            ("assistant/src/main.rs", 3519), /* Re-aim (userland-rt-r1): -8 — the door loop's revoke/request legs ride the shared helpers (A-AURT-12) */
            (
                "userland_rt/src/lib.rs",
                1319  /* Re-aim (sweep-w16-census): userland_rt lib.rs recount -> 1_319 */, /* Re-aim (userland-rt-r1): +75 — scoped register helper + DoorHello::Rebound + call-trampoline + nits */ /* Re-aim (door-3): +5 — spawn_pull_word exact-word classifier + doc */ /* Re-aim (door-contract): +244 door server helpers (door_request/door_revoke_deposits/probe legs/DoorEpoch/DoorPull) */
            ), /* Re-aim (spawn-runv): +20 ddenv_args */
            /* Re-aim (pm-wait): +104 — SpawnWait + SPAWN_WAIT_POLLS + spawn_wait bounded STATUS readback */
            ("userland_rt/src/toolcall.rs", 3966), /* Re-aim (userland-rt-r1): +18 — F-AURT-2 masked decode + FAULTED census */
            ("shared/src/assist_toolcall.rs", 3660),
            (
                "shared/src/spawn_contract.rs",
                600, /* Re-aim (corr-probe-death-siblings): -4 — M-U2-1 reclaim + stale-binding paragraphs rewritten retired */ /* Re-aim (merge exit-status-1): +12 §8 amendment */ /* Re-aim (spawn-runv): +166 — RUNV/ARG + caps + codec + v3 */ /* Re-aim (pm-internals-r1-corr): +6 — F-PMINT-4 inverted-window refusal */
            ), /* Re-aim (door9-corr): +6 — HELLO reserved-word + owner-scoped stage-lapse wire comments */
            ("shared/src/d3_session.rs", 259), /* Re-aim (corr-e2e-plt6): upstream drift at a653081bc */
            (
                "shared/src/d3_contract.rs",
                507, /* Re-aim (corr-probe-death-siblings): -5 — the U-corr2 sweep paragraph rewritten retired */ /* Re-aim (tmpfs-exec): +35 — D3_VFS_ATTR + ATTR_* consts + ERR_PERMISSION */
            ),
            ("shared/src/console_contract.rs", 340), /* Re-aim (corr-e2e-plt6): upstream drift at a653081bc */
            (
                "llm_agent/src/main.rs",
                978  /* Re-aim (merge-w13-guest-oom union): llm 976 -> 978 at fused tip */, /* Re-aim (userland-rt-r1): -21 — membered claim onto register_service_boot_class */ /* Re-aim (registry-tidpin): +11 — member pair on the scoped REGISTER */
            ), /* Re-aim (door2-r1-corr): +35 scope word + recv-class split + unmap */
            /* Re-aim (merge audit-door-1): +6 class-3 F-C3C-3 */ /* Re-aim (door2-corr): +58 F-DOOR-5 sender-shape gate */
            (
                "vision_agent/src/main.rs",
                150, /* Re-aim (userland-rt-r1): -18 — self-REGISTER onto the shared scoped helper */ /* Re-aim (registry-tidpin): +41 — the member-binding self-REGISTER */
            ),
            (
                "libveridian/src/ipc.rs",
                190, /* Re-aim (registry-tidpin): +32 — REGISTER_MEMBER_NAME_BYTES + member_words */
            ), /* Re-aim (registry-lease): +8 OP_NOTIFY_EXIT const + doc */
            /* Re-aim (door2-r1-corr): +13 REGISTER_SCOPE_BOOT_CLASS */
            ("libveridian/src/types.rs", 194), /* Re-aim (merge-w13-guest-oom union): types 193 -> 194 at fused tip */
            (
                "init/src/main.rs",
                crate::expected_count("init/src/main.rs"),
            ), /* Re-aim (wave-a-c2): 6156 -> 4514 — the payload twins moved into bootcheck/src/payload_*.rs */
            /* Re-aim (wave-a-c3): -> ~1035 — the validate gauntlet + role twins moved to bootcheck/src/gauntlet.rs */
            (
                "shell/src/main.rs",
                17319, /* Re-aim (corr-e2e-plt6): upstream drift at a653081bc */ /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */ /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (tmpfs-exec): +128 — chmod verb + fs_attr + ATTR run gate */
            ), /*  Re-aim (spawn-runv): +18 run→RUNV  */ /* Re-aim (pm-wait): +71 — run waits + verdict line + row code split */ /* Re-aim (shell-envp): +45 — run stages the envp table */
        ] {
            let n = read_anchor(f).lines().count();
            assert_eq!(n, want, "{f}: line census drifted ({n} != {want})");
        }
    }

    /// Report pins: verdict, findings table, parity + Wave B sections.
    #[test]
    fn report_sections() {
        let r = read_anchor(REPORT);
        for needle in [
            "0 critical / 0 major / 0 minor / 10 latent-or-note",
            "F-DOOR-1",
            "F-DOOR-2",
            "F-DOOR-3",
            "F-DOOR-4",
            "F-DOOR-5",
            "F-DOOR-6",
            "F-DOOR-7",
            "F-DOOR-8",
            "F-DOOR-9",
            "F-DOOR-10",
            "634a8ac4",
            "Both sides preserved",
            "Wave B readiness",
            "SPAWN_OP_RUNV",
            "pm.elf",
            "reply-bound",
            "sender_tid",
        ] {
            assert!(r.contains(needle), "AUDIT-DOOR-1.md missing {needle}");
        }
        // Findings table: exactly 10 F-DOOR rows.
        let rows = r.lines().filter(|l| l.starts_with("| F-DOOR-")).count();
        assert_eq!(rows, 10, "findings row count drifted");
        // Door census table: 16 enumerated handlers.
        let census = r
            .lines()
            .filter(|l| {
                l.starts_with("| ")
                    && l.split('|')
                        .nth(1)
                        .is_some_and(|c| c.trim().parse::<u32>().is_ok())
            })
            .count();
        assert_eq!(census, 16, "door census row count drifted");
    }

    /// Merge-634a8ac4 parity pinned in source: the F-SV1 corrective
    /// hunks live in shell (mktemp bound, split div_ceil,
    /// script_head_class RO projection) and the class2
    /// SHELL_VARS_MAX const-assert block survived.
    #[test]
    fn merge_parity_pins() {
        let shell = read_anchor("shell/src/main.rs");
        assert_eq!(
            shell.matches("MKTEMP_X_MAX").count(),
            2,
            "mktemp bound drifted"
        );
        assert_eq!(
            shell.matches("div_ceil").count(),
            5,
            "split chunk arith drifted"
        );
        assert_eq!(
            shell.matches("script_head_class").count(),
            4, // Re-aim (shell-surface-r1-corr): the getopts Class comment names the classifier — F-SS-12
            "consent classifier drifted"
        );
        assert!(
            shell.contains("SHELL_VARS_MAX == 16"),
            "class2 const-assert comment lost"
        );
        let astool = read_anchor("shared/src/assist_toolcall.rs");
        assert_eq!(
            astool.matches("SCRIPT_RO_VERBS").count(),
            6,
            "single RO table drifted"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_door1;" || crate::successor_admits(last_mod.trim()),
            "r_audit_door1 must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_door1\"", "\"| audit-door-1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-door-1 |") || crate::successor_admits(last),
            "audit-door-1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-door-1)` marker census — every hand edit this
    /// lane made outside its own pin file is marked: 3 in lib.rs
    /// (MODS insert, ROWS insert, END decl block) + 2 in
    /// `r_shellverbs_r1_corr.rs` (successor_admits hatches on its
    /// END-decl and ledger-END-row pins).
    ///
    /// Re-aim (merge audit-door-1): the r_shellverbs_r1_corr pair was
    /// superseded by audit-merge-3's stronger own-row re-aims on the
    /// base side — the lib.rs count (3) is what survives.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-door-1)").count(),
            3,
            "Re-aim (audit-door-1) marker census drifted"
        );
    }
}
