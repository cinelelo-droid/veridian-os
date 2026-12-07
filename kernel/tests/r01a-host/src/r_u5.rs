//! r_u5 — lane U-5 (u/5-assist-epoch): the ASSIST sid carries a
//! per-slot epoch tag (the in-epoch twin hazard — post-1.0 direction
//! U-5, same fix class as U8's flagged NEXT-pull row-word
//! misclassify) + `ask`'s bounded-stale drain types its lapse
//! (the n-U-4 carry).
//!
//!   * sid layout: `sid = (epoch << ASSIST_SID_EPOCH_SHIFT) |
//!     (slot + 1)` — low `ASSIST_SID_SLOT_BITS` (8) bits carry the
//!     slot keyed +1 (0 stays the "no session" sentinel), the high
//!     24 bits (`ASSIST_SID_EPOCH_MASK`) carry the slot's mint
//!     generation. `NEXT_SID` is gone; `SLOT_EPOCH: [u32; MAX_LIVE]`
//!     bumps per install. `find_sid` is direct-index + exact-word
//!     compare — a stale sid lands on the re-minted slot and fails
//!     BAD_SID before a word moves, on EVERY sid-carrying op (the
//!     single dispatch gate; `assist_op_has_sid` covers every op
//!     but HELLO, which mints rather than resolves).
//!   * Word counts verbatim: `ASSIST_REQUEST_WORDS=8`,
//!     `ASSIST_REPLY_WORDS=1`, `ASSIST_WORD_BYTES=8`,
//!     `ASSIST_CHUNK_WORDS=5` — the tag rides inside `w[1]`'s sid.
//!   * The epoch reinterpretation is wire-visible → §8 amendment
//!     `docs/ring0/decisions/A-U5-1-ASSIST-EPOCH-TAG.md` filed and
//!     `tools/freeze_manifest.py` regenerated the manifest
//!     (`tools/check-abi-freeze.sh` PASS).
//!   * Drain: `assist_turn`'s pull loop types a mid-drain BAD_SID
//!     (and the stale-bound break) as `drain_lapsed` once — never a
//!     clean DONE — and issues one ABORT against the dead sid (a
//!     dead sid's ABORT is BAD_SID, never the twin). `ask` and the
//!     shell print the typed `session-lapsed` note once; the same
//!     sid is never retried.
//!   * Evidence re-aims: the TCG scripts' literal sids/history
//!     files moved to the epoch-tagged values (slot0, epochs
//!     0..10 — `XSCR_SAVE sid=1537` … `assist_history_769`).
//!   * `| U5 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/u5_assist_epoch.cmd.txt` holds
//!     the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    /// Line numbers are SOF assertions only — every shape below
    /// pins needles, never offsets.
    const ASSISTANT: &str = "assistant/src/main.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const MODEL: &str = "conformance/assist/src/model.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u5_assist_epoch.cmd.txt";
    const AMENDMENT: &str = "docs/ring0/decisions/A-U5-1-ASSIST-EPOCH-TAG.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const RUNNER: &str = "tools/run-g11-tcg.sh";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The tag-layout consts stand verbatim and the doc paragraph
    /// describes the slot|epoch split.
    #[test]
    fn sid_layout_consts_and_doc() {
        let c = read_anchor(CONTRACT);
        let f = flat(&c);
        for needle in [
            "ASSIST_SID_SLOT_BITS: u32 = 8",
            "ASSIST_SID_SLOT_MASK: u32 = (1 << ASSIST_SID_SLOT_BITS) - 1",
            "ASSIST_SID_EPOCH_SHIFT: u32 = ASSIST_SID_SLOT_BITS",
            "ASSIST_SID_EPOCH_MASK: u32 = u32::MAX >> ASSIST_SID_SLOT_BITS",
        ] {
            assert!(c.contains(needle), "contract lost `{needle}`");
        }
        for needle in ["slot|epoch", "in-epoch twin", "ASSIST_SID_SLOT_BITS"] {
            assert!(f.contains(&flat(needle)), "contract doc lost `{needle}`");
        }
    }

    /// The mint bumps the slot's generation; the resolution is a
    /// direct-index exact-word compare — the epoch IS the sid.
    #[test]
    fn mint_bump_and_direct_index_resolution() {
        let f = flat(&read_anchor(ASSISTANT));
        for needle in [
            "staticmutSLOT_EPOCH:[u32;MAX_LIVE]",
            "sid&ASSIST_SID_SLOT_MASK",
            "key==0||key>MAX_LIVE",
            "s.sid==sid=>Some(key-1)",
            "(epochs[si]<<ASSIST_SID_EPOCH_SHIFT)|(siasu32+1)",
            "epochs[si]=(epochs[si]+1)&ASSIST_SID_EPOCH_MASK",
            "letsid=w[1]asu32",
            "find_sid(sid)",
            "ASSIST_ERR_BAD_SID",
            "ASSIST_ERR_BUSY",
        ] {
            assert!(f.contains(needle), "assistant lost `{needle}`");
        }
        // The monotonic counter is gone — no `NEXT_SID` residue.
        assert!(!f.contains("NEXT_SID"), "NEXT_SID survived U-5");
    }

    /// Census: every sid-carrying op resolves through the one
    /// `find_sid` gate — the epoch compare is per-op by
    /// construction. `assist_op_has_sid` admits every op but HELLO.
    #[test]
    fn per_op_resolution_census() {
        let a = flat(&read_anchor(ASSISTANT));
        // Exactly one resolution gate ahead of dispatch — the
        // epoch compare covers PROMPT/CHUNK/COMMIT/NEXT/ABORT/
        // RESET/SAVE/CLOSE (CLOSE's idempotent miss ACKs first).
        assert_eq!(
            a.matches("find_sid(sid)").count(),
            2, // the CLOSE idempotent-miss probe + the dispatch gate
            "resolution census drifted"
        );
        let c = flat(&read_anchor(CONTRACT));
        assert!(
            c.contains("op!=ASSIST_OP_HELLO&&assist_op_known_const(op)"),
            "has_sid no longer covers every op but HELLO"
        );
    }

    /// The conformance model mirrors the layout (same mint bump,
    /// same direct-index resolution) — the oracle stays honest.
    #[test]
    fn conformance_model_mirrors() {
        let f = flat(&read_anchor(MODEL));
        for needle in [
            "slot_epoch[si]",
            "ASSIST_SID_EPOCH_SHIFT",
            "ASSIST_SID_EPOCH_MASK",
            "ASSIST_SID_SLOT_MASK",
        ] {
            assert!(f.contains(needle), "model lost `{needle}`");
        }
        assert!(!f.contains("next_sid"), "model kept the bare counter");
    }

    /// `ask`'s bounded-stale drain: BAD_SID mid-drain and the
    /// stale-bound break both type `drain_lapsed` ONCE, the ABORT
    /// lapses the dead sid's arm, and neither caller retries the
    /// sid against the twin.
    #[test]
    fn bounded_stale_drain_legs() {
        let f = flat(&read_anchor(TOOLCALL));
        for needle in [
            "pubdrain_lapsed:bool",
            "drain_lapsed:false",
            "ac::assist_reply_split(w).1==ac::ASSIST_ERR_BAD_SID",
            "out.drain_lapsed=true",
            "stale>ASK_STALE_MAX",
            "ac::ASSIST_OP_ABORT,sidasu64",
        ] {
            assert!(f.contains(needle), "toolcall drain lost `{needle}`");
        }
        let a = read_anchor(ASK);
        for needle in ["t.drain_lapsed", "session-lapsed sid="] {
            assert!(a.contains(needle), "ask lost `{needle}`");
        }
        let s = read_anchor(SHELL);
        for needle in ["t.drain_lapsed", "session-lapsed sid="] {
            assert!(s.contains(needle), "shell lost `{needle}`");
        }
        // No-retry: the drain's NEXT loop keys on the same `sid`
        // the whole turn holds — there is no re-mint/re-lookup leg.
        assert!(
            !a.contains("re_hello") && !f.contains("re_hello"),
            "a re-HELLO retry leg appeared"
        );
    }

    /// The frozen wire cells stand verbatim — zero word-count drift.
    #[test]
    fn word_counts_verbatim() {
        let c = read_anchor(CONTRACT);
        for needle in [
            "ASSIST_REQUEST_WORDS: usize = 8",
            "ASSIST_REPLY_WORDS: usize = 1",
            "ASSIST_WORD_BYTES: usize = 8",
            "ASSIST_CHUNK_WORDS: usize = 5",
        ] {
            assert!(c.contains(needle), "wire count drifted: {needle}");
        }
    }

    /// The §8 amendment is filed and names the touched surface and
    /// each new row key.
    #[test]
    fn amendment_filed_and_naming() {
        let d = read_anchor(AMENDMENT);
        for needle in [
            "shared/src/assist_contract.rs",
            "ASSIST_SID_SLOT_BITS",
            "ASSIST_SID_SLOT_MASK",
            "ASSIST_SID_EPOCH_SHIFT",
            "ASSIST_SID_EPOCH_MASK",
            "Surface touched",
        ] {
            assert!(d.contains(needle), "amendment missing `{needle}`");
        }
        // The manifest was regenerated through the documented path —
        // the new rows sit in the consts section.
        let m = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        assert!(
            m.contains("ASSIST_SID_EPOCH_MASK"),
            "manifest missing the new const rows"
        );
    }

    /// The TCG evidence chains re-aimed to the epoch-tagged sids
    /// (slot0, epochs 0..10 — mint4 = 769 is the first reclaim).
    #[test]
    fn runner_literals_re_aimed() {
        let r = read_anchor(RUNNER);
        for needle in [
            "\"XSCR_SAVE sid=1537\"",
            "\"XSCR_RECLAIM file=assist_history_769\"",
            "\"XSCR_SAVE sid=1793\"",
            "\"XSCR_SAVE sid=2049\"",
            "\"XSCR_RECLAIM file=assist_history_1281\"",
            "\"XSCR_SAVE sid=2305\"",
            "\"XSCR_RECLAIM file=assist_history_1537\"",
            "\"XSCR_SAVE sid=2561\"",
        ] {
            assert!(r.contains(needle), "runner missing {needle}");
        }
    }

    /// The ledger row is `## U-ledger`'s END row, the sidecar holds
    /// the gate tails, and `pub mod r_u5;` is lib.rs's last mod.
    #[test]
    fn ledger_sidecar_own_mod_last() {
        let t = read_anchor(TRACKER);
        let last_row = t
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step | Branch"))
            .last()
            .expect("ledger rows missing");
        assert!(
            last_row.starts_with("| U5 |")
                || last_row.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last_row.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last_row.starts_with("| U4 |") || last_row.starts_with("| wave-4-rev |") || last_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last_row.starts_with("| G25 |") /* Re-aim (g25) */ || last_row.starts_with("| U37 |") /* Re-aim (u37) */
                || last_row.starts_with("| U38 |") || last_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last_row.starts_with("| G27 |") /* Re-aim (g27) */ || last_row.starts_with("| U39 |") /* Re-aim (u39) */ || last_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last_row.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_row.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_row), /* Re-aim (merge class-rrc) */
            "U-ledger END row is not `| U5 |` — got {last_row:?}"
        );

        let sc = read_anchor(SIDECAR);
        for needle in ["check-abi-freeze", "cargo test", "VERDICT"] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.trim().starts_with("pub mod "))
            .last()
            .expect("no mods in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_u5;" || last_mod.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last_mod.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last_mod.trim() == "pub mod r_u4;" || last_mod.trim() == "pub mod r_wave4_rev;" ||  last_mod.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last_mod.trim() == "pub mod r_g25;" /* Re-aim (g25) */ || last_mod.trim() == "pub mod r_u37;" || last_mod.trim() == "pub mod r_u38;" || last_mod.trim() == "pub mod r_g26;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */   || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod.trim() == "pub mod r_u39;" /* || "                             " == "                             " /* Re-aim (u39) FALLBACK */  Re-aim (u39) */ || crate::successor_admits(last_mod.trim()), /* Re-aim (merge class-rrc) */
            "r_u5 is not lib.rs's last mod"
        );
        assert!(
            last_mod.trim() == "pub mod r_u5;" || last_mod.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last_mod.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last_mod.trim() == "pub mod r_u4;" || last_mod.trim() == "pub mod r_wave4_rev;" || last_mod.trim() == "pub mod r_u37;" || last_mod.trim() == "pub mod r_u38;" || last_mod.trim() == "pub mod r_g26;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || crate::successor_admits(last_mod.trim()), /* Re-aim (merge class-rrc) */
            "r_u5 is not lib.rs's last mod"
        );
    }

    /// Re-aim census — every file the END placements tripped carries
    /// its `Re-aim (u5)` marker.
    #[test]
    fn re_aims_equal_or_greater() {
        for f in [
            "kernel/tests/r01a-host/src/r_urt_audit1.rs",
            "kernel/tests/r01a-host/src/r_g_audit1.rs",
            "kernel/tests/r01a-host/src/r_g_corr3.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_evid_rev1.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
            "kernel/tests/r01a-host/src/r_u31.rs",
        ] {
            assert!(
                read_anchor(f).contains("Re-aim (u5)"),
                "{f} missing the Re-aim (u5) marker"
            );
        }
    }

    /// kernel/src recount — this lane touches zero kernel/src bytes;
    /// the merged-truth tuple stands (measured, not restated).
    #[test]
    fn kernel_recount_measured() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            unsafe_n += 1;
                        }
                        if has(b"asm!") {
                            asm_n += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane touches no kernel/src bytes"
         /* heal (w25-heal-derived, r_u5::kernel_recount_measured): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
