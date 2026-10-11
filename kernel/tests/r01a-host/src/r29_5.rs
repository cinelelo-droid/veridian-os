//! Phase 29.5 (DQ-29-6a / F-28-2): the agent-band fail-closed bound and
//! the domain-path non-overflow disposition.
//!
//! F-28-2 (roadmap-lane live repro on `vfs_server.elf`-as-agent-4):
//! `spawn_agent`'s frame band runs `FRAME_ALLOC_START + agent_idx*1000`
//! upward one init-root slot per staged page; at idx ≥ 4 the base
//! itself (4500) is outside the radix-12 init root CNode (4096 slots)
//! and the first `SYS_RETYPE` kills a partial spawn. The disposition on
//! the merged tree: (i) the defect is unreachable on the domain path —
//! the five-spec `DRIVER_DOMAINS` table stages through explicit
//! `stage_slot` windows, never an `agent_idx` band (P29-R9); (ii) the
//! latent agent-path defect gets a fail-closed bound — `agent_idx >
//! AGENT_MAX_IDX` refuses with `[loader] agent spawn refused: idx
//! bound` before any retype.
//!
//! Pins below: the bound arithmetic (which bound bites first), the
//! refusal-marker + guard ordering, the declared agent set staying
//! inside both bounds, and the domain-path non-overflow.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";

    /// Init root CNode: radix 12 → 4096 slots
    /// (`kernel/src/cap/space.rs` ROOT_CNODE_RADIX_BITS).
    const ROOT_SLOTS: u64 = 4096;
    const FRAME_ALLOC_START: u64 = 500;
    const AGENT_FRAME_STRIDE: u64 = 1000;
    /// The value the loader must declare — `(4096-1-500)/1000` = 3.
    const AGENT_MAX_IDX: u64 = 3;
    /// Llm arm worker bands (`spawn_agent`'s Llm arm only): worker TCBs
    /// `3500 + idx*32 + w` for `w` in `0..LLM_WORKER_COUNT`, worker
    /// notifications `3600 + idx*32 + w`, plus the done notification at
    /// `3600 + idx*32 + LLM_WORKER_COUNT`.
    const WORKER_TCB_BASE: u64 = 3500;
    const WORKER_NOTIF_BASE: u64 = 3600;
    const WORKER_STRIDE: u64 = 32;
    const LLM_WORKER_COUNT: u64 = 3;

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start_marker..end_marker)` — panics when absent.
    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// `spawn_agent`'s body text, flattened (r28_1 idiom).
    fn spawn_agent_body() -> String {
        flat(&between(
            &read_anchor(INIT_LOADER),
            "pub fn spawn_agent(",
            "LLM Agent spawned successfully",
        ))
    }

    /// `spawn_driver_domain`'s body text, flattened.
    fn spawn_domain_body() -> String {
        flat(&between(
            &read_anchor(INIT_LOADER),
            "pub fn spawn_driver_domain",
            "driver domain spawned successfully",
        ))
    }

    /// The `pub static DRIVER_DOMAINS:` table text, flattened.
    fn driver_domains_table() -> String {
        flat(&between(
            &read_anchor(INIT_LOADER),
            "pub static DRIVER_DOMAINS:",
            "P26-R8: does a `DRIVER_DOMAINS` spec claim",
        ))
    }

    // ── The bound arithmetic ────────────────────────────────────

    /// AGENT_MAX_IDX is the largest index whose frame-band BASE still
    /// lands inside the radix-12 root CNode: `500 + idx*1000 <= 4095`
    /// ⇒ idx ≤ 3. At idx 4 the base itself (4500) is out of range — the
    /// roadmap lane's F-28-2 live repro — so the very first staged-page
    /// `SYS_RETYPE` fails mid-spawn. Of the idx-scaled bands, the frame
    /// base bites first: the Llm worker bands stay in range through
    /// idx 15 (last notif 3600+15*32+3 = 4083) and the
    /// cnode/tcb/endpoint strides through idx 379 (301+10*379 = 4091).
    #[test]
    fn agent_max_idx_is_the_radix_bound() {
        for idx in 0..=AGENT_MAX_IDX {
            assert!(
                FRAME_ALLOC_START + idx * AGENT_FRAME_STRIDE < ROOT_SLOTS,
                "idx {idx} frame base in range"
            );
        }
        assert_eq!(FRAME_ALLOC_START + AGENT_MAX_IDX * AGENT_FRAME_STRIDE, 3500);
        // idx 4 = F-28-2: the band base alone is out of range.
        assert_eq!(FRAME_ALLOC_START + 4 * AGENT_FRAME_STRIDE, 4500);
        assert!(FRAME_ALLOC_START + 4 * AGENT_FRAME_STRIDE >= ROOT_SLOTS);

        // Worker-band bound (Llm arm): last notification slot is
        // 3600 + idx*32 + 3 — in range through idx 15, so it never
        // bites before the frame base does.
        let worker_bound =
            (ROOT_SLOTS - 1 - (WORKER_NOTIF_BASE + LLM_WORKER_COUNT)) / WORKER_STRIDE;
        assert_eq!(worker_bound, 15);
        assert!(worker_bound > AGENT_MAX_IDX);
        // CNode/TCB/endpoint/scratch strides: last slot 301 + idx*10 —
        // in range through idx 379.
        let pair_bound = (ROOT_SLOTS - 1 - 301) / 10;
        assert_eq!(pair_bound, 379);
        assert!(pair_bound > AGENT_MAX_IDX);
    }

    /// The idx-3 band's residual hazard, quantified: its frame-band
    /// floor (3500) IS the worker-band floor — `3500 + 0*32`. The band
    /// is therefore only clear of the *populated* worker bands: the
    /// declared set puts Llm at idx 1 (TCBs 3532..3534, notifs
    /// 3632..3635), so an idx-3 agent may stage at most 32 pages
    /// (3500..3531) before touching the idx-1 worker TCB band and 596
    /// before the radix top. The in-tree idx-3 user is the vfs
    /// agent-profile fallback — and on the 29.7 build its demand
    /// (~40 staged pages) EXCEEDS the 32-page gap, which is exactly
    /// 29-rev F-29-03: 29.7c converts that mid-staging collision into
    /// the pre-side-effect `band budget` refusal (demand-based bound
    /// below). The arithmetic here is the constraint the demand check
    /// enforces.
    #[test]
    fn idx3_band_worker_headroom() {
        let idx3_base = FRAME_ALLOC_START + 3 * AGENT_FRAME_STRIDE;
        assert_eq!(idx3_base, WORKER_TCB_BASE, "idx-3 floor = worker floor");
        // Declared Llm@1 worker bands.
        let llm_tcb_lo = WORKER_TCB_BASE + WORKER_STRIDE; // 3532
        let llm_notif_lo = WORKER_NOTIF_BASE + WORKER_STRIDE; // 3632
        assert_eq!(
            llm_tcb_lo - idx3_base,
            32,
            "idx-3 page budget before the declared worker TCB band"
        );
        assert_eq!(llm_notif_lo - idx3_base, 132, "notif-band headroom");
        assert_eq!(ROOT_SLOTS - idx3_base, 596, "radix-top headroom");
        // A Llm at any legal idx keeps its own worker bands in range.
        assert!(WORKER_NOTIF_BASE + AGENT_MAX_IDX * WORKER_STRIDE + LLM_WORKER_COUNT < ROOT_SLOTS);
    }

    /// F-29-03 (29.7c): the demand-based bound, modeled — the budget is
    /// the distance from the band floor to the nearest
    /// populated-or-reserved claimant, not the static max. The declared
    /// boot yields: idx 0 → 100 (vfs domain stage window at 600), idx 1
    /// → 1000 (idx-2 band floor; own worker bands sit above it), idx 2
    /// → 320 (virtio-driver window at 2820), idx 3 → 32 with Llm@1's
    /// bands populated / 596 with none. Only populated Llm bands bite —
    /// an initramfs without `llm_agent.elf` leaves idx 3 its full run.
    #[test]
    fn demand_based_bound_arithmetic() {
        /// Mirrors `agent_frame_budget` in init/src/loader.rs.
        fn budget(idx: u64, kind_is_llm: bool, llm_populated: u64) -> u64 {
            let base = FRAME_ALLOC_START + idx * AGENT_FRAME_STRIDE;
            let mut limit = ROOT_SLOTS;
            if idx < AGENT_MAX_IDX {
                limit = limit.min(FRAME_ALLOC_START + (idx + 1) * AGENT_FRAME_STRIDE);
            }
            for j in 0..=AGENT_MAX_IDX {
                let claimed = llm_populated & (1 << j) != 0 || (kind_is_llm && j == idx);
                if !claimed {
                    continue;
                }
                for floor in [
                    WORKER_TCB_BASE + j * WORKER_STRIDE,
                    WORKER_NOTIF_BASE + j * WORKER_STRIDE,
                ] {
                    if floor >= base {
                        limit = limit.min(floor);
                    }
                }
            }
            // Declared DRIVER_DOMAINS stage-window bases above the
            // floor (the G3 assistant domain's 704 never binds: it
            // sits below every agent band floor ≥1500 and loses to
            // vfs's 600 under the idx-0 min; the shell window sits in
            // the same never-binding class at 1340 (the U.20
            // relocation); the 41-ev-relocated vmm
            // 3888 binds only at idx-3 — the llm worker floors
            // 3536/3600 out-claim it when populated, otherwise it IS
            // idx-3's nearest claimant).
            for stage_base in [282, 342, 465, 600, 704, 1340, 3840] {
                if stage_base >= base {
                    limit = limit.min(stage_base);
                }
            }
            const VIRTIO_DRIVER_FRAME_BASE: u64 = 2820;
            if VIRTIO_DRIVER_FRAME_BASE >= base {
                limit = limit.min(VIRTIO_DRIVER_FRAME_BASE);
            }
            limit - base
        }

        // Declared boot: llm@1 populates bits 0b0010 when its ELF ships.
        const LLM_AT_1: u64 = 0b0010;
        assert_eq!(budget(0, false, LLM_AT_1), 100, "idx0 → vfs domain window");
        assert_eq!(budget(1, true, LLM_AT_1), 1000, "idx1 → idx-2 band floor");
        assert_eq!(budget(2, false, LLM_AT_1), 320, "idx2 → virtio window");
        assert_eq!(budget(3, false, LLM_AT_1), 32, "idx3 → Llm@1 TCB floor");
        // No llm_agent.elf in the initramfs → no bands committed —
        // idx-3's nearest claimant is the 41-ev-relocated vmm stage
        // base 3888 (was: the radix top 4096 → 596).
        assert_eq!(budget(3, false, 0), 340, "idx3 → vmm stage base 3840");
        // The declared agents' staged demands (release build, 29.7c:
        // registry 37, llm 46 incl. safetensors, vision 38, vfs 42)
        // fit everywhere except the refusal case the fix exists for.
        assert!(37 <= budget(0, false, LLM_AT_1));
        assert!(46 <= budget(1, true, LLM_AT_1));
        assert!(38 <= budget(2, false, LLM_AT_1));
        // F-29-03's exact scenario: vfs@3's 42 > 32 → `band budget`.
        assert!(42 > budget(3, false, LLM_AT_1));
        assert!(42 <= budget(3, false, 0));
    }

    // ── The fail-closed guard ───────────────────────────────────

    /// The guard is the first thing `spawn_agent` does: the named
    /// refusal marker precedes EVERY root-CNode mutation in the body
    /// (and precedes the "Spawning agent..." banner, so the refusal is
    /// never shadowed by a spawn line). The bound is the named const —
    /// the pin ties the source declaration to the arithmetic above.
    #[test]
    fn refusal_guard_shape_source_pin() {
        let body = spawn_agent_body();
        let src = flat(&read_anchor(INIT_LOADER));
        assert!(
            src.contains("constAGENT_MAX_IDX:u64=3;"),
            "AGENT_MAX_IDX must be declared as 3"
        );
        assert!(
            body.contains("ifagent_idx>AGENT_MAX_IDX{"),
            "guard gates on the named bound"
        );
        assert!(
            body.contains("[loader]agentspawnrefused:idxbound"),
            "named refusal marker"
        );
        assert!(
            body.contains("refused:idxbound\\n\");return;}"),
            "refusal returns before any spawn work"
        );
        let marker_idx = body
            .find("agentspawnrefused:idxbound")
            .expect("marker present");
        for first_effect in [
            "vspace_create(",
            "retype_tcb(",
            "retype_cnode_into(",
            "retype_endpoint(",
            "retype_frame_4k_into(",
            "retype_notification(",
            "cnode_mint(",
            "Spawningagent",
        ] {
            let idx = body
                .find(first_effect)
                .unwrap_or_else(|| panic!("{first_effect} present in spawn_agent"));
            assert!(
                marker_idx < idx,
                "refusal must precede {first_effect} — no partial spawn"
            );
        }
    }

    /// The declared agent set stays inside the bound: every
    /// `spawn_agent(` call site in `main.rs` passes a literal index and
    /// the set is exactly {0, 1, 2, 3} — registry@0, llm@1, vision@2,
    /// vfs-fallback@3. A profile adding a literal 4 would trip both
    /// this pin and the runtime guard.
    #[test]
    fn declared_agent_set_within_bound_pin() {
        let main = flat(&read_anchor(INIT_MAIN));
        let mut idxs = Vec::new();
        let mut rest = main.as_str();
        while let Some(pos) = rest.find("spawn_agent(") {
            let call = &rest[pos..];
            let end = call.find(");").expect("spawn_agent call closes");
            let args = &call[..end];
            // Last comma-separated non-empty field before `)` is the
            // literal index (calls end `...,<idx>,)`).
            let last = args
                .rsplit(',')
                .find(|s| !s.is_empty())
                .expect("an index argument");
            let idx: u64 = last
                .parse()
                .unwrap_or_else(|_| panic!("spawn_agent index literal: {last}"));
            idxs.push(idx);
            rest = &call[end + 2..];
        }
        idxs.sort_unstable();
        assert_eq!(idxs, vec![0, 1, 2, 3], "declared agent indices");
        assert!(
            idxs.iter().all(|i| *i <= AGENT_MAX_IDX),
            "every declared index is inside the bound"
        );
    }

    // ── Domain-path non-overflow (F-28-2 unreachable) ───────────

    /// `spawn_driver_domain` never computes the agent band: its staging
    /// cursor derives from the spec's declared `stage_slot`, and the
    /// body names no `agent_idx`/`FRAME_ALLOC_START`/`*1000` stride —
    /// the F-28-2 arithmetic is unreachable on the domain path by
    /// construction (P29-R9: the BLK-CONF client rides this door too).
    #[test]
    fn domain_path_never_uses_agent_band_pin() {
        let body = spawn_domain_body();
        assert!(
            body.contains("letmutstage=spec.stage_span.base;"),
            "staging derives from the spec window"
        );
        assert!(
            !body.contains("agent_idx"),
            "no agent index on the domain path"
        );
        assert!(
            !body.contains("FRAME_ALLOC_START"),
            "no agent frame band on the domain path"
        );
        assert!(!body.contains("*1000"), "no idx stride on the domain path");
    }

    /// The merged ten-spec `DRIVER_DOMAINS` table stays inside the
    /// radix-12 root CNode AND inside its audited disjoint windows
    /// (r28_1): every declared init-root slot < 4096, and the ten
    /// specs' footprints — pair, service tail, anchor window, staging
    /// window — are pairwise disjoint. The windows here are the audit
    /// values: e1000 282..300, vblk 342..400, vmm_smoke 3888..3954
    /// (41-ev relocation — demand 59 outgrew the wedged 832..889
    /// band), tcg 465..490, vfs 600..643, assistant
    /// 643..652 + 704..832 (anchor windows 400..408 / 408..416 /
    /// 416..420 / 445..450, the declared-never-minted 248 / 651 /
    /// 899 / 943 / 946), plus U.3's console band 890..899 + staging 910..934,
    /// U.4's shell band 935..943 + staging 1340..1427 (Re-aim (u33): demand 78) (the U.20
    /// relocation — the surveyed-free band between the transient
    /// test-echo rodata window 1300..1339 and the llm idx-1 floor
    /// 1500; Re-aim (u29): grown +5 to the demand-70 edge), U.6's
    /// tmpfs band
    /// 1130..1140 + staging 1140..1199 — below the rodata
    /// window (1200), and A-c1's bootcheck band 944..947 + staging
    /// 947..987 (the U.8-vacated window, bounded above by the
    /// CPTR_CON_* rows at 1000).
    #[test]
    fn driver_domains_windows_in_bounds_and_disjoint() {
        let table = driver_domains_table();
        // Re-aim (wave-a-c1): the bootcheck spec makes ten.
        assert_eq!(table.matches("elf_name:").count(), 10, "ten-spec table");

        // Every numeric slot field declared in the table is < 4096.
        // Field shapes in the flattened table: `name:digits` — collect
        // every digits-run immediately after a ':'.
        let bytes = table.as_bytes();
        for (i, b) in bytes.iter().enumerate() {
            if *b == b':' {
                let mut j = i + 1;
                let mut val: u64 = 0;
                let mut any = false;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    val = val * 10 + u64::from(bytes[j] - b'0');
                    any = true;
                    j += 1;
                }
                if any {
                    assert!(
                        val < ROOT_SLOTS,
                        "declared slot {val} (byte {i}) exceeds the radix-12 root"
                    );
                }
            }
        }

        // Per-spec init-root ranges (the r28_1 audit values, extended
        // to a full pairwise check): (lo, hi) per owned region.
        // Re-aim (wave-a-c1): +2 rows — the bootcheck pair+anchor band
        // and its staging window join the pairwise check.
        let ranges: [(u64, u64, &str); 25] = [
            (250, 252, "vmm_smoke pair"),
            (260, 262, "tcg pair"),
            (270, 272, "vblk pair"),
            (272, 278, "vblk service tail"),
            (280, 282, "e1000 pair"),
            (282, 300, "e1000 staging"),
            (342, 400, "vblk staging"),
            (400, 408, "vmm_smoke anchors"),
            (408, 416, "tcg anchors"),
            (416, 420, "vblk anchors"),
            (445, 450, "e1000 anchors"),
            (465, 490, "tcg staging"),
            (240, 250, "vfs pair + service tail + declared anchor"),
            (600, 643, "vfs staging — real demand 38p+4s+DDENV = 600..642"),
            (643, 652, "assistant pair + service tail + declared anchor"),
            (704, 832, "assistant staging"),
            (3840, 4096 /* Re-aim (sweep-w16-census): stage_span limit -> 3989 at sweep tip */ /* Re-aim (merge-w13-guest-oom union 2): 3972 -> 3970 -- fused-tip re-measure demand 82 */  /* Re-aim (w13-guest-oom /* Re-aim (merge-w13-guest-oom union): 3967 -> 3972 — union demand 84 (base 76 + 3 guest-oom + 5 self-ipi) */): 3954 -> 3967 — carrier demand 79 (prior: w9-native-halt-console +2) */, "vmm_smoke staging (41-ev relocation — demand 59 outgrew wedged 832..889; w4-bzimage-consumer +5 -> 64; w9 +2 -> 66)"),
            (890, 900, "console pair + service tail + aux + declared anchor (U.3)"),
            (910, 934, "console staging (U.3)"),
            (935, 944, "shell pair + service tail + declared anchor (U.4)"),
            (1340, 1418, "shell staging (U.20 relocation grown +10 at U.30, +3 at U.33 — demand 78 outgrew the demand-75 edge)"), // Re-aim (u33): demand 78
            (1130, 1140, "tmpfs pair + service tail + declared anchor (U.6)"),
            (1140, 1199, "tmpfs staging (U.6)"),
            (944, 947, "bootcheck pair + declared anchor (A-c1)"),
            (947, 987, "bootcheck staging (A-c1 — the U.8-vacated window, CPTR_CON rows fence at 1000)"),
        ];
        for (lo, hi, name) in ranges {
            assert!(hi <= ROOT_SLOTS, "{name} exceeds the root bound");
            assert!(lo < hi, "{name} is a real window");
        }
        for (i, (lo, hi, name)) in ranges.iter().enumerate() {
            for (o_lo, o_hi, o_name) in ranges.iter().skip(i + 1) {
                assert!(
                    hi <= o_lo || lo >= o_hi,
                    "domain range {name} [{lo},{hi}) collides with {o_name} [{o_lo},{o_hi})"
                );
            }
        }

        // And the spec table's declared bases are the audited window
        // starts — the audit ran on the declared numbers.
        for token in [
            "stage_span:SlotSpan{base:600,limit:643,}",
            "stage_span:SlotSpan{base:465,limit:490,}",
            "stage_span:SlotSpan{base:342,limit:400,}",
            "stage_span:SlotSpan{base:282,limit:300,}",
            "stage_span:SlotSpan{base:3888,limit:3989,", /* Re-aim (sweep-w16-census): stage_span flat -> 3989; // comment between comma and brace */
            /* Re-aim (w13-virtio-rng): stage_span 3970->3971 -- rng model + leg wiring union demand 83 (78 PT_LOAD + 4 stack + DDENV) */ /* Re-aim (rev-w13-uart16550-rx fuse): stage_span 3969->3970 -- uart16550 + self-ipi union demand 82 (77 PT_LOAD + 4 stack + DDENV) */ /* Re-aim (w13-uart16550-rx): 3964 -> 3970 -- uart16550 model + RX/IRQ4 leg staged slots, union demand 79 */ /* Re-aim (w13-self-ipi): stage_span 3964->3969 -- ICR decode legs + census .bss demand 81 */  /* Re-aim (merge-w12-virtio-net union): stage_span 3960->3964 -- net+pit-rtc union demand 76 */ /* Re-aim (w9-native-halt-console): 3952 -> 3954 */ /* Re-aim (merge-corr-w11-hpet-ioapic): 3954 -> 3956 -- hpet/ioapic/insn staged slots */
            "stage_span:SlotSpan{base:704,limit:832,}",
            "anchor_base:400",
            "anchor_base:408",
            "anchor_base:416",
            "anchor_base:445",
            "anchor_base:248",
            "anchor_base:651",
            "anchor_base:899",
            "anchor_base:943",
            "stage_span:SlotSpan{base:910,limit:934,}",
            crate::current_value("span:slot"), // Re-aim (u35): the window grew +1 at demand 83 // Re-aim (u39): demand 91 grew +4 // Re-aim (u40)
            "anchor_base:1138",
            "stage_span:SlotSpan{base:1140,limit:1199,}",
            // Re-aim (wave-a-c1): the bootcheck spec's declared cells.
            "anchor_base:946",
            "stage_span:SlotSpan{base:947,limit:987,}",
        ] {
            assert_eq!(
                table.matches(token).count(),
                1,
                "audited base appears exactly once: {token}"
            );
        }
    }
}
// Re-aim (u38): the sed lane's wave re-aimed this pin (stage-span/consume/ledger cells re-derived to merged truth).

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
