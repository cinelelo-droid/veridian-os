//! r_audit_door2 — lane audit-door-2 (audit/door-2): second-pass
//! read-only adversarial audit of the userland IPC door surface added
//! or changed since audit-door-1 — pm's RUNV/ARG push decode +
//! WAIT/STATUS/LIST pull consumers, registry REGISTER scope/member
//! words + LOOKUP resolve gate + lease NOTIFY_EXIT, the tmpfs exec-bit
//! arm, shell's RUNV transport, and `door_contract`/`userland_rt`
//! door-side helper adoption.
//!
//!   * Verdict: 0 critical / 0 major / 1 minor / 6 latent-or-note.
//!   * Minor: F-DOOR2-3 — `spawn_pull_word` class-band sentinel match
//!     vs the contract's documented exact-word rule; a proc-row name
//!     word carrying bare `0x77`/`0x78` (program named `w`/`x`, or
//!     `w`/`x` final at name offset 8/16/24) collides with DONE/ERR
//!     mid-pull — `spawn_wait` lapses such a program's exit forever.
//!   * Latents: F-DOOR2-1 (pm v1/v2 ops carry no declared-length gate
//!     — kernel zero-fill closes them), F-DOOR2-2 (registry
//!     NOTIFY_EXIT reads `words[1]` ungated — same class), F-DOOR2-4
//!     (registry_srv twin: verbatim-rights Send-leg LOOKUP relay, no
//!     scope/member words, no name validation — bootcheck-confined).
//!   * Notes: F-DOOR2-5 (zero door-side adoption of the shipped
//!     helpers), F-DOOR2-6 (final-ARG `ACK|pid` vs `ACK|next_seq`
//!     shape ambiguity), F-DOOR2-7 (`pm_err_tag` lacks codes 14-16).
//!   * `| audit-door-2 |` is the END ledger row and
//!     `kernel/logs/solo-integration/audit-door-2.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-door-2.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/AUDIT-DOOR-2.md";

    /// Census over the post-audit-door-1 handler surface: the push/pull
    /// staging machinery, the lease/scope/member arms, and the deposit
    /// hygiene legs — pinned at the audited shape.
    #[test]
    fn new_surface_census() {
        let sd = read_anchor("pm/src/spawn_door.rs");
        // Exactly three declared-length gates — HELLO, RUNV, ARG. The
        // v1/v2 ops (RUN/STATUS/KILL/NEXT/LIST/BUDGET) carry none
        // (F-DOOR2-1: latent — kernel zero-fill closes them).
        assert_eq!(
            sd.matches("out.length").count(),
            3,
            "pm length-gate census drifted"
        );
        assert_eq!(
            sd.matches("ipc_reply_recv").count(),
            3,
            "pm reply-recv census drifted"
        );
        assert_eq!(
            sd.matches("SPAWN_ERR_").count(),
            33,
            "pm err alphabet drifted"
        ); // Re-aim (corr-probe-death-siblings): -1 — the retired stale-binding leg no longer emits (code stays reserved in the closed alphabet) // Re-aim (pm-internals-r1-corr): +1 — SPAWN_ERR_NOT_SPAWNED (F-PMINT-2)
        assert_eq!(
            sd.matches("tcb_bind_thread").count(),
            2,
            "pm probe census drifted"
        ); // Re-aim (corr-probe-death-siblings): -2 — all call sites retired; survivors are comment mentions
        assert_eq!(
            sd.matches("revoke_deposits").count(),
            4,
            "pm deposit leg drifted"
        );
        assert_eq!(
            sd.matches("notify_registry_exit").count(),
            4,
            "pm lease call-out drifted"
        ); // Re-aim (pm-internals-r1-corr): +1 — rollback lease notify (F-PMINT-8) // Re-aim (corr-probe-death-siblings): -2 — stale-binding report + sweep's map report retired with the authority-blind probe
        for needle in [
            "struct ArgStage",
            "fn op_runv",
            "fn op_arg",
            "stage.lapse()",
            "pool.tid_is_spawned(sender)",
            "!is_pm_spawn_client(bound_name)",
            // Re-aim (corr-probe-death-siblings): the stale-binding
            // emission is retired; the code stays reserved in the
            // contract alphabet (the door no longer names it).
            "SPAWN_ERR_PROC_TABLE_FULL",
        ] {
            assert!(sd.contains(needle), "spawn_door missing {needle}");
        }
        let reg = read_anchor("registry/src/main.rs");
        assert_eq!(
            reg.matches("ipc_reply_recv").count(),
            2,
            "registry reply-recv drifted"
        );
        assert_eq!(
            reg.matches("tcb_bind_thread").count(),
            8,
            "registry probe census drifted"
        );
        assert_eq!(
            reg.matches("msg.info.length").count(),
            5,
            "registry length consults drifted"
        );
        assert_eq!(
            reg.matches("member_owner").count(),
            5,
            "registry member resolve drifted"
        ); // Re-aim (corr-registry-2-r1): +3 — janitor_tid consult + lazy bind + eager bind
        assert_eq!(
            reg.matches("claim_tombstone").count(),
            2,
            "registry tombstone claim drifted"
        );
        for needle in [
            "OP_NOTIFY_EXIT",
            "REGISTER_SCOPE_BOOT_CLASS",
            "boot_class_only",
            "TOMBSTONE_SCOPE",
            "LEASE_OWNER_LIVE",
            "NOTIFY_DENIED",
            "let kept = msg.words[0] == OP_REGISTER && status == 0",
        ] {
            assert!(reg.contains(needle), "registry missing {needle}");
        }
        // tmpfs exec-bit arm: badge-gated write leg, fail-closed attr
        // alphabet, query class-neutral.
        let t = read_anchor("tmpfs/src/main.rs");
        for needle in [
            "D3_VFS_ATTR if out[2] < 7",
            "(out[9] | out[10]) & !D3_VFS_ATTR_KNOWN",
            "out[9] != 0 && out[3] != 0",
        ] {
            assert!(t.contains(needle), "tmpfs ATTR arm missing {needle}");
        }
        assert_eq!(
            t.matches("saturating_add").count(),
            2,
            "tmpfs generation arith drifted"
        );
    }

    /// Defect pins — the current-truth shapes each finding records.
    #[test]
    fn defect_pins() {
        // F-DOOR2-1: pm's v1/v2 ops read wire words with no declared-
        // length gate — the only `out.length` sites are HELLO/RUNV/
        // ARG; RUN decodes `words[1..5]` unconditionally (zero-fill
        // lands every under-declared send on MALFORMED/NO_SUCH_PID).
        let sd = read_anchor("pm/src/spawn_door.rs");
        assert!(
            sd.contains("fn op_run(words: &[u64; 8], pool: &mut SpawnPool) -> u64 {"),
            "op_run signature changed — re-audit F-DOOR2-1 (the arm takes the raw words, no length param)"
        );
        // F-DOOR2-2: NOTIFY_EXIT reads msg.words[1] with no info.length
        // consult — pinned by the arm's verbatim shape.
        let reg = read_anchor("registry/src/main.rs");
        assert!(
            reg.contains("let dead_tid = msg.words[1];"),
            "NOTIFY_EXIT tid read moved — re-audit F-DOOR2-2"
        );
        assert!(
            reg.contains("dead_tid == 0 || dead_tid == TOMBSTONE_TID"),
            "NOTIFY_EXIT zero/sentinel refusal lost"
        );
        // Re-aim (door-3): F-DOOR2-3 closed — `spawn_pull_word`
        // classifies under the contract's exact-word rule (the
        // class-band `spawn_reply_split` pre-filter is gone) and
        // `decode_name` refuses sentinel-shaped field words at the
        // mint gate.
        let urt = read_anchor("userland_rt/src/lib.rs");
        assert!(
            urt.contains(
                "pub fn spawn_pull_word(w: u64) -> PullWord {\n    if is_lapse_word(w) {\n        PullWord::Lapsed\n    } else if w == spawn_contract::SPAWN_OP_DONE || w == spawn_contract::SPAWN_OP_ERR {"
            ),
            "spawn_pull_word exact-word classifier moved — re-audit F-DOOR2-3"
        );
        assert!(
            !urt.contains("let (class, _) = spawn_contract::spawn_reply_split(w);\n        if class == spawn_contract::SPAWN_OP_DONE"),
            "class-band sentinel match back — F-DOOR2-3 regressed"
        );
        // The documented exact-word rule it deviates from.
        let dc = read_anchor("shared/src/door_contract.rs");
        assert!(
            dc.contains("exact-word"),
            "door_contract lost the exact-word ruling"
        );
        // F-DOOR2-4: registry_srv's LOOKUP relays via SYS_SEND
        // (Send-leg verbatim rights) — no reply-leg narrowing, no
        // scope/member word consult on REGISTER.
        let srv = read_anchor("bootcheck/src/payload_registry.rs");
        assert_eq!(
            srv.matches("registry_srv_send_raw").count(),
            3,
            "srv relay census drifted"
        );
        assert!(
            !srv.contains("boot_class_only"),
            "registry_srv gained scope awareness — re-audit F-DOOR2-4"
        );
        assert!(
            !srv.contains("member"),
            "registry_srv gained member awareness — re-audit F-DOOR2-4"
        );
        assert_eq!(
            srv.matches("cnode_revok").count(),
            2,
            "registry_srv revoke pair drifted"
        );
        // F-DOOR2-6: the client's final-ARG payload is shape-blind —
        // `payload != seq` is only checked on non-final pushes.
        let sysc = read_anchor("libveridian/src/syscalls.rs");
        assert!(sysc.contains("fn spawn_runv"), "spawn_runv moved");
        // F-DOOR2-7: pm_err_tag lacks the three newest ERR codes.
        let sh = read_anchor("shell/src/main.rs");
        assert!(sh.contains("fn pm_err_tag"), "pm_err_tag moved");
        for absent in [
            "SPAWN_ERR_FORBIDDEN",
            "SPAWN_ERR_PROC_TABLE_FULL",
            "SPAWN_ERR_STALE_BINDING",
        ] {
            assert!(
                !sh.contains(absent),
                "{absent} reached shell — re-audit F-DOOR2-7 (tag table may have grown)"
            );
        }
    }

    /// F-DOOR2-5: zero door-side adoption of the `door_contract` /
    /// `userland_rt` server helpers — every door hand-rolls. The pin
    /// counts helper identifiers across every door source dir; any
    /// adoption lane re-aims this census.
    #[test]
    fn door_helper_adoption_census() {
        for d in [
            "pm/src",
            "registry/src",
            "tmpfs/src",
            "vfs_server/src",
            "console/src",
            // Re-aim (userland-rt-r1): assistant adopted
            // `door_revoke_deposits`/`door_request` — out of the
            // zero-adoption census (A-AURT-12 closed).
            "bootcheck/src",
            "shell/src",
            "init/src",
            "libveridian/src",
        ] {
            let dir = repo_root().join(d);
            for e in std::fs::read_dir(&dir).unwrap_or_else(|_| panic!("{d} unreadable")) {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    for needle in [
                        "door_request(",
                        "DoorEpoch",
                        "DoorPull",
                        "door_revoke_deposits",
                        "door_probe_armed",
                        "door_tid_dead",
                        "DoorGate",
                        "DoorHello",
                        "DoorClose",
                        "door_negotiate_version",
                    ] {
                        assert_eq!(
                            t.matches(needle).count(),
                            0,
                            "{p:?}: door-side helper {needle} adopted — re-aim F-DOOR2-5 census"
                        );
                    }
                }
            }
        }
    }

    /// Scoped-file line census — exact line counts at the audited tip
    /// (`06d74a97` on `hoplite/parion-f1e092d0`).
    #[test]
    fn scope_line_census_exact() {
        for (f, want) in [
            (
                "pm/src/spawn_door.rs",
                1307usize, /* Re-aim (sweep-w16-census): pm/src/spawn_door.rs recount -> 1_307 at sweep tip */ /* Re-aim (corr-probe-death-siblings): -32 — sweep/probe/reclaim/stale-binding retired */
            ), // Re-aim (pm-internals-r1-corr): +19 — F-PMINT-2 provenance gate + F-PMINT-8 checked rollback delete + lease notify // Re-aim (door-3): +15 — F-DOOR2-3 sentinel-name mint refusal in decode_name + doc // Re-aim (door-3-l2): -13 — arm_budget stages via the shared budget_*_words enumerators
            (
                "pm/src/spawn_pool.rs",
                400, /* Re-aim (w13-guest-oom): 397 -> 400 -- pool-extension census comments */ /* Re-aim (corr-probe-death-siblings): -1 — retired-probe doc rewrites */
            ), // Re-aim (pm-internals-r1-corr): -2 — F-PMINT-9 dead constants out, F-PMINT-5 doc relabels + F-PMINT-6 guard in // Re-aim (door-3-l1): +57 — BUDGET pull-word sentinel-free const proof // Re-aim (door-3-l2): +25 — shared budget_*_words enumerators
            ("pm/src/proc_table.rs", 310), // Re-aim (pm-internals-r1-corr): +31 — F-PMINT-2 spawned field + mark_* gates + F-PMINT-7 empty-name refusal // Re-aim (door-3-l1): +28 — name_field_pull_safe funnel guard (L-D3R-1)
            ("pm/src/pm_loader.rs", 634), /* Re-aim (pm-internals-r1-corr): +19 — F-PMINT-1 vaddr_here guard + checked_add copy offsets restored to parent idiom */
            /* Re-aim (pm-register-r1): +9 — twin bootstrap-untyped mint re-derived to R|W|G + provenance comment (R-PMREG-1) */
            ("registry/src/main.rs", 794), // Re-aim (corr-registry-2-r1): +114 — member_tid + janitor gate + F-ARG2-1 arm doc
            ("bootcheck/src/payload_registry.rs", 384),
            ("tmpfs/src/main.rs", 763), // Re-aim (corr-probe-death-siblings): -43 — F-AVS-1 sibling sweep + probe arming retired
            ("shared/src/door_contract.rs", 327), /* Re-aim (corr-e2e-plt6): upstream drift at a653081bc */
            ("shared/src/spawn_contract.rs", 600), // Re-aim (corr-probe-death-siblings): -4 — M-U2-1 + A-I1-1 paragraphs rewritten as RETIRED // Re-aim (pm-internals-r1-corr): +6 — F-PMINT-4 inverted-window refusal
            ("libveridian/src/ipc.rs", 190),
            (
                "libveridian/src/syscalls.rs",
                2331, /* Re-aim (corr-e2e-plt6): re-aimed through rebases -- upstream heals landed the 0-sentinel (F-E2E-VFS-3 then the identical F-E2E-SVC-1 at a653081bc, expression form); live recount at merged tip */ /* Re-aim (sweep-w16-census): libveridian syscalls recount -> 2_261 */ /* Re-aim (merge-w13-guest-oom union): 2212 -> 2241 at fused tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): +38 libveridian — linux-init chain */ /* Re-aim (merge-w7-sf-dma-unbind): +39 — unbind binding + reserved_in doc rows */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (w6-dma-bind-perms): +8 libveridian — bind_perms arg */ /* Re-aim (w5-sharedframe-nested): +3 libveridian — A-D1-6 src_cptr param + derive doc */ /* Re-aim (w4-sharedframe-1gib): +6 — A-D1-5 wrapper doc */ /* Re-aim (w3-sharedframe-2mib): +4 — A-D1-2 wrapper doc */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +59 lines — sregs const+wrapper, sharedframe doors+wrappers */
            ), /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */
            /* Re-aim (w2-sharedframe-d1): +106 — A-D1-1 wrappers + PageFlags-aisle docs */
            /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            (
                "libveridian/src/syscalls.rs",
                2331, /* Re-aim (corr-e2e-plt6): re-aimed through rebases -- upstream heals landed the 0-sentinel (F-E2E-VFS-3 then the identical F-E2E-SVC-1 at a653081bc, expression form); live recount at merged tip */ /* Re-aim (sweep-w16-census): libveridian syscalls recount -> 2_261 */ /* Re-aim (merge-w13-guest-oom union): 2212 -> 2241 at fused tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): +38 libveridian — linux-init chain */ /* Re-aim (merge-w7-sf-dma-unbind): +39 — unbind binding + reserved_in doc rows */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (w6-dma-bind-perms): +8 libveridian — bind_perms arg */ /* Re-aim (w5-sharedframe-nested): +3 libveridian — A-D1-6 src_cptr param + derive doc */ /* Re-aim (w4-sharedframe-1gib): +6 — A-D1-5 wrapper doc */ /* Re-aim (w3-sharedframe-2mib): +4 — A-D1-2 wrapper doc */
            ), /* Re-aim (merge-w2-sharedframe-d1+sregs): 1838 + 59 sregs/sharedframe wrappers */
            /* Re-aim (merge-w2-vcpu-sregs-72): +59 SYS_VCPU_SREGS wrappers */ /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */
            /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            ("userland_rt/src/lib.rs", 1329), /* Re-aim (u46): three native stream/app module exports. */ // Re-aim (u48): native removal module export.
            // Re-aim (userland-rt-r1): +75 — F-AURT-1/3/4 + nits // Re-aim (door-3): +5 — spawn_pull_word exact-word classifier + doc
            (
                "shell/src/main.rs",
                17359, /* Re-aim (u49): measured bounded launch */ /* Re-aim (corr-e2e-plt6): upstream drift at a653081bc */ /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */ /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */
            ), // Re-aim (shell-envp): +45 — run stages the envp table
        ] {
            let n = read_anchor(f).lines().count();
            assert_eq!(n, want, "{f}: line census drifted ({n} != {want})");
        }
    }

    /// Report pins: verdict, findings table, census + section markers.
    #[test]
    fn report_sections() {
        let r = read_anchor(REPORT);
        for needle in [
            "0 critical / 0 major / 1 minor / 6 latent-or-note",
            "F-DOOR2-1",
            "F-DOOR2-2",
            "F-DOOR2-3",
            "F-DOOR2-4",
            "F-DOOR2-5",
            "F-DOOR2-6",
            "F-DOOR2-7",
            "06d74a97",
            "audit-door-1",
            "reply-bound",
            "sender_tid",
            "spawn_pull_word",
            "registry_srv",
            "NOTIFY_EXIT",
        ] {
            assert!(r.contains(needle), "AUDIT-DOOR-2.md missing {needle}");
        }
        let rows = r.lines().filter(|l| l.starts_with("| F-DOOR2-")).count();
        assert_eq!(rows, 7, "findings row count drifted");
        let census = r
            .lines()
            .filter(|l| {
                l.starts_with("| ")
                    && l.split('|')
                        .nth(1)
                        .is_some_and(|c| c.trim().parse::<u32>().is_ok())
            })
            .count();
        assert_eq!(census, 14, "handler census row count drifted");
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
            last_mod.trim() == "pub mod r_audit_door2;" || crate::successor_admits(last_mod.trim()),
            "r_audit_door2 must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_door2\"", "\"| audit-door-2 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-door-2 |") || crate::successor_admits(last),
            "audit-door-2 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-door-2)` marker census — 3 in lib.rs (MODS
    /// insert, ROWS insert, END decl block); zero production bytes.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-door-2)").count(),
            3,
            "Re-aim (audit-door-2) marker census drifted"
        );
    }
}
