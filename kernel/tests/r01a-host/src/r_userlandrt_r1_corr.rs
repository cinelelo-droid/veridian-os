//! r_userlandrt_r1_corr — userland-rt-r1 (corr/userland-rt-r1)
//! pins: the AUDIT-USERLAND-RT corrective — discharges
//! `docs/audits/AUDIT-USERLAND-RT.md`'s four minors plus the cheap
//! nits on the `hoplite/parion-f1e092d0` tip.
//!
//! What the pins prove without booting:
//!
//!   * F-AURT-1 FIXED — `register_service_scoped` expresses the
//!     post-Wave-C scope/member extension: `words[5]` carries the
//!     scope class and `words[6..8]` carry `member_words()` when a
//!     member binds; `register_service_boot_class` wraps it at
//!     `REGISTER_SCOPE_BOOT_CLASS`. Both hand-rolled scoped
//!     claimants migrated — llm_agent's membered claim rides
//!     `Some("vision_agent")`, vision_agent's self-claim `None`.
//!   * F-AURT-2 FIXED — the packed `state | code<<32` row word is
//!     decoded, never compared whole: `pm_row_line` masks
//!     `row[1] & 0xFFFF_FFFF` for the class and surfaces a real
//!     ` code=N` suffix off the high half; `exec_sysinfo`'s census
//!     masks the same and counts `fault=` beside live/exit/kill —
//!     `SPAWN_STATE_FAULTED` is armored in both consumers (the
//!     `run bye 5` path renders and tallies).
//!   * F-AURT-3 FIXED — `DoorHello::Rebound` exposes the
//!     reap-and-rebind distinction `gate` named `Reap`: the
//!     `DoorGate::Reap` arm inside `admit_hello` returns `Rebound`,
//!     not folded `Bound`.
//!   * F-AURT-4 FIXED — every `domain_entry_asm!` trampoline enters
//!     the SysV callee via `call {entry}` (the call pushes the
//!     kernel-forced rsp≡0 into the required ≡8 mod-16); no
//!     `jmp {entry}` survives in userland_rt, vfs_server,
//!     tcg_driver, e1000-claim-stub, or virtio-blk-driver.
//!   * nits: A-AURT-5 (spawn_wait row buffer sized to the row
//!     words), A-AURT-6 (lookup_service's deposit arm keys on the
//!     kernel-declared `extra_caps_count`, not the caller's
//!     words[0] echo), A-AURT-11 (call_deadline_us's cap_slots[0]
//!     write gated on a non-lapse reply), A-AURT-12 (assistant's
//!     door loop rides `door_revoke_deposits`/`door_request`)
//!     closed; A-AURT-7/8/9/10/13/14 deferred with reasons in the
//!     lane doc.
//!   * the lane's artifacts — docs/corr/USERLAND-RT-R1.md names
//!     every finding id, `| userland-rt-r1 |` is the tracker
//!     ledger's LAST row, the sidecar carries the convention
//!     fields, `pub mod r_userlandrt_r1_corr;` is lib.rs's LAST
//!     `pub mod`, MODS/ROWS admit the lane sorted, and the census
//!     table keys the moved files at live counts.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const URT_LIB: &str = "userland_rt/src/lib.rs";
    const TC: &str = "userland_rt/src/toolcall.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const LLM: &str = "llm_agent/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const TCG: &str = "tcg_driver/src/main.rs";
    const E1000: &str = "crates/e1000-claim-stub/src/main.rs";
    const VBLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT_MD: &str = "docs/corr/USERLAND-RT-R1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/userland-rt-r1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    /// Every `.rs` under `dir` concatenated — the census walk.
    fn walk(dir: &str) -> String {
        let root = repo_root().join(dir);
        let mut out = String::new();
        let mut stack = vec![root];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push_str(&String::from_utf8_lossy(
                        &std::fs::read(&p).expect("rs unreadable"),
                    ));
                }
            }
        }
        out
    }

    fn u_ledger() -> String {
        read_anchor(TRACKER)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    // ── F-AURT-4 FIXED: SysV entry alignment via `call {entry}` ──

    /// The kernel forces rsp≡0 mod-16 at `_start`; a `jmp {entry}`
    /// would land the callee on ≡0 — one aligned-SSE spill from a
    /// ring-3 #GP. `call {entry}` pushes the 8-byte return slot,
    /// delivering the SysV-required ≡8. Every trampoline instance
    /// rides the shape; no `jmp {entry}` survives.
    #[test]
    fn f_aurt_4_sysv_entry_alignment() {
        for (f, name) in [
            (URT_LIB, "userland_rt"),
            (VFS, "vfs_server"),
            (TCG, "tcg_driver"),
            (E1000, "e1000-claim-stub"),
            (VBLK, "virtio-blk-driver"),
        ] {
            let src = read_anchor(f);
            assert!(
                src.contains("call {entry}"),
                "{name}: domain_entry_asm! lost the call-trampoline"
            );
            assert!(
                !src.contains("jmp {entry}"),
                "{name}: jmp-entry re-entered the trampoline — SysV misalignment"
            );
        }
        // The tree-wide census: no trampoline anywhere still jumps.
        for (dir, tag) in [
            ("userland_rt/src", "userland_rt"),
            ("vfs_server/src", "vfs_server"),
            ("tcg_driver/src", "tcg_driver"),
            ("crates", "crates"),
        ] {
            let tree = flat(&walk(dir));
            assert!(
                !tree.contains("jmp{entry}"),
                "{tag}: a domain-entry trampoline still jumps (rsp≡0 entry)"
            );
        }
        // The doc comment narrates the ≡0→≡8 handoff, not the old
        // "jumps rust_entry" wording.
        let lib = read_anchor(URT_LIB);
        assert!(
            lib.contains("calls `rust_entry`"),
            "domain_entry_asm! doc lost the call wording"
        );
        assert!(
            !lib.contains("jumps `rust_entry`"),
            "stale 'jumps rust_entry' doc back"
        );
    }

    // ── F-AURT-2 FIXED: packed state|code<<32 decode ─────────────

    /// ADR-0013 packs the pm row's second word `state | code<<32`.
    /// Comparing the packed word against bare `SPAWN_STATE_*`
    /// misclassed every coded terminal row — `?` render + dropped
    /// from census, FAULTED unarmored. Both consumers mask the low
    /// half for the class and read the code off the high half.
    #[test]
    fn f_aurt_2_packed_row_word_decoded() {
        let tc = flat(&read_anchor(TC));
        // pm_row_line: masked class + code suffix.
        for needle in [
            "letstate=row[1]&0xFFFF_FFFF;",
            "letcode=row[1]>>32;",
            "}elseifstate==sc::SPAWN_STATE_FAULTED{",
            "b\"fault\"",
            "b\"code=\"",
        ] {
            assert!(tc.contains(needle), "pm_row_line lost `{needle}`");
        }
        // The FAULTED arm arms the census too: exec_sysinfo counts
        // and prints fault= beside live/exit/kill.
        for needle in ["b\"fault=\"", "fault+=1;"] {
            assert!(tc.contains(needle), "exec_sysinfo lost `{needle}`");
        }
        // No whole-word comparison against a bare state constant
        // survives in either consumer.
        assert!(
            !tc.contains("row[1]==sc::SPAWN_STATE_"),
            "a packed-word whole compare survived — coded terminal rows misclass again"
        );
    }

    // ── F-AURT-3 FIXED: reap-vs-bind distinction exposed ─────────

    /// `gate` names `Reap`; HELLO admission that ran the reap leg
    /// must not fold into `Bound`. `DoorHello::Rebound` carries the
    /// distinction out of `admit_hello`.
    #[test]
    fn f_aurt_3_reap_rebind_exposed() {
        let lib = flat(&read_anchor(URT_LIB));
        assert!(
            lib.contains("Rebound,"),
            "DoorHello lost the Rebound variant"
        );
        assert!(
            lib.contains("DoorGate::Reap") && lib.contains("returnDoorHello::Rebound;"),
            "admit_hello's reap arm no longer returns Rebound"
        );
    }

    // ── F-AURT-1 FIXED: scoped-claim helper + migration ──────────

    /// The post-Wave-C REGISTER wire: words[5] scope class,
    /// words[6..8] member pair, length 5/6/8. The shared helper
    /// expresses all three shapes; both scoped claimants migrated.
    #[test]
    fn f_aurt_1_scoped_claim_helper() {
        let lib = flat(&read_anchor(URT_LIB));
        for needle in [
            "pubfnregister_service_scoped(",
            "reg_msg.words[5]=scope;",
            "reg_msg.words[6]=member_words[0];",
            "reg_msg.words[7]=member_words[1];",
            "pubfnregister_service_boot_class(",
            "REGISTER_SCOPE_BOOT_CLASS",
        ] {
            assert!(lib.contains(needle), "userland_rt lost `{needle}`");
        }
        // The unscoped convenience still delegates (one marshal).
        assert!(
            lib.contains("register_service_scoped(registry,name,service_ep,0,None,retries)"),
            "register_service no longer delegates to the scoped helper"
        );
        // llm's membered claim: member "vision_agent" on the
        // boot-class helper; vision's self-claim: same helper, no
        // member.
        let llm = read_anchor(LLM);
        assert!(
            llm.contains("userland_rt::register_service_boot_class(")
                && llm.contains("Some(\"vision_agent\")"),
            "llm_agent's membered claim not on the shared helper"
        );
        assert!(
            !llm.contains("reg_msg.words[0] = OP_REGISTER"),
            "llm_agent still hand-rolls the scoped REGISTER"
        );
        let vis = read_anchor(VISION);
        assert!(
            vis.contains("userland_rt::register_service_boot_class(") && !vis.contains("Some(\""),
            "vision_agent's self-claim not on the shared helper"
        );
        assert!(
            !vis.contains("reg_msg.words[0] = OP_REGISTER"),
            "vision_agent still hand-rolls the scoped REGISTER"
        );
    }

    // ── A-AURT-12 closed: assistant's door loop on the helpers ───

    /// The byte-identical hand-roll (`w.copy_from_slice(&out[4..12])
    /// + w[0]=w0` and the `out[12]`-keyed cnode_revoke loop) moved
    /// onto `door_request`/`door_revoke_deposits` — same contract
    /// legs, owned centrally.
    #[test]
    fn n_aurt_12_assistant_door_helpers() {
        let a = read_anchor(ASSISTANT);
        assert!(
            a.contains("userland_rt::door_revoke_deposits(&out)")
                && a.contains("userland_rt::door_request(w0, &out)"),
            "assistant's serve loop off the shared door legs"
        );
        assert!(
            !a.contains("cnode_revoke(out[13"),
            "assistant still hand-rolls the deposit revoke"
        );
    }

    // ── nits closed in place ─────────────────────────────────────

    /// A-AURT-5: spawn_wait's row buffer is the row words, not a
    /// bare 16; A-AURT-6: lookup_service's deposit arm keys on the
    /// kernel-declared count; A-AURT-11: the cap_slots[0] write is
    /// gated on a non-lapse reply.
    #[test]
    fn nits_closed() {
        let lib = flat(&read_anchor(URT_LIB));
        assert!(
            lib.contains("letmutrow=[0u64;spawn_contract::SPAWN_ROW_WORDS];"),
            "spawn_wait row buffer drifted off the row contract"
        );
        assert!(
            lib.contains("ifout.extra_caps_count>0{returnout.cap_slots[0];}"),
            "lookup_service's deposit arm drifted off the declared count"
        );
        assert!(
            lib.contains("!is_lapse_word(ret)"),
            "call_deadline_us lost the lapse gate on the cap write"
        );
    }

    // ── lane artifacts ────────────────────────────────────────────

    /// The corrective doc names every finding id and records the
    /// nit dispositions.
    #[test]
    fn report_exists_and_names_findings() {
        let doc = read_anchor(REPORT_MD);
        for needle in [
            "F-AURT-1",
            "F-AURT-2",
            "F-AURT-3",
            "F-AURT-4",
            "register_service_scoped",
            "row[1] & 0xFFFF_FFFF",
            "DoorHello::Rebound",
            "call {entry}",
            "A-AURT-7",
            "A-AURT-8",
            "A-AURT-9",
            "A-AURT-10",
            "A-AURT-13",
            "A-AURT-14",
        ] {
            assert!(doc.contains(needle), "corrective doc missing `{needle}`");
        }
    }

    /// `| userland-rt-r1 |` is the ledger's END row — Re-aim
    /// (rev-userland-rt-r1): a successor lane's `| `-row is a legal
    /// successor, admitted through successor_admits.
    #[test]
    fn ledger_row_is_last() {
        let led = u_ledger();
        // Re-aim (merge): successor lanes append after this row —
        // assert the row survives verbatim among the successors.
        let pos = led
            .find("| userland-rt-r1 |")
            .expect("userland-rt-r1 row missing");
        let row_end = led[pos..].find('\n').map(|i| pos + i).unwrap_or(led.len());
        let successors = led[row_end..]
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .count();
        assert!(successors >= 1, "userland-rt-r1 row lost its successors");
        // Re-aim (user-elf-args): END-row hatch — a successor lane's
        // row may close the ledger after this one.
        let last_row = led
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("last ledger row missing");
        assert!(
            last_row.starts_with("| userland-rt-r1 |") || crate::successor_admits(last_row.trim()),
            "ledger last row is `{last_row}`, expected `| userland-rt-r1 |` or a successor"
        );
        let tail = &led[led.rfind(last_row).unwrap() + last_row.len()..];
        assert!(
            !tail.lines().any(|l| l.trim_start().starts_with("| ")),
            "no |-rows after the lane row"
        );
    }

    /// The sidecar carries the convention fields.
    #[test]
    fn sidecar_fields() {
        let side = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: corr/userland-rt-r1",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(side.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// `pub mod r_userlandrt_r1_corr;` is lib.rs's LAST `pub mod`
    /// and the census table keys the moved files at live counts.
    /// This pin itself reads the central table — every re-derived
    /// cell carries a `Re-aim (userland-rt-r1)` marker.
    #[test]
    fn lib_rs_mod_last_and_census() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        // Re-aim (rev-userland-rt-r1/rev-shell-surface-r1): own-END or an admitted successor.
        assert!(
            last == Some("pub mod r_userlandrt_r1_corr;")
                || last.map_or(false, |l| crate::successor_admits(l)),
            "lane mod not at END or admitted successor: {last:?}"
        );
        // Re-aim (user-elf-args): END-decl hatch — a successor lane's
        // mod may close lib.rs after this one.
        // Live-count keys for every file this lane moved.
        for (path, want) in [
            (
                "userland_rt/src/lib.rs",
                1_319usize, /* Re-aim (ipc-fase5): +2 — call_deadline_us r15-leg comment pair */
            ),
            ("userland_rt/src/toolcall.rs", 3_966usize),
            ("llm_agent/src/main.rs", 978usize), /* Re-aim (merge-w13-guest-oom union): llm_agent/main 976 -> 978 at fused tip */
        ] {
            assert_eq!(
                crate::expected_count(path),
                want,
                "{path} census cell not re-derived"
            );
        }
    }
}
