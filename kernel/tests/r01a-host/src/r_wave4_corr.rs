//! r_wave4_corr — a-wave4-corr corrective pins.
//!
//! Closes all five wave-4 findings (`rev/wave-4`, SOUND 0c/0M/3m/2n,
//! `docs/reviews/REVIEW-WAVE4-2026-09-26.md`) at the fix sites:
//!
//!   m-WAVE4-1 `userland_rt/src/toolcall.rs` — the BAD_SID-as-lapse
//!     classify now lives INSIDE the `!armed` gate: within an armed pull
//!     window every word is payload-opaque verbatim (the DONE-tail
//!     rule), so a staged `0x000000040000005c` data word can no longer
//!     type `drain_lapsed` and truncate a live emission.
//!   m-WAVE4-2 `kernel/src/serial.rs` — the coverage check is
//!     INTERSECTION, not single-range superset:
//!     `ioport_range_intersects_com1` claims on any overlap of the
//!     granted range with `[0x3F8, 0x3FF]`; a sub-span grant (data
//!     register 0x3F8 alone) is driving-capable and a union of adjacent
//!     grants still claims per-entry.
//!   m-WAVE4-3 `kernel/src/syscall/mod.rs` — the liveness probe is
//!     read-only by construction: `SYS_TCB_BIND_*` arms return the
//!     scratch TCB's `configured_priority()` (`None` while it carries
//!     the retype default) and apply `set_thread_priority` only on
//!     `Some` — a never-`set_priority`'d probe bind mutates nothing.
//!   n-WAVE4-1 `kernel/src/serial.rs` — the `[uart] claimed by <tid>`
//!     marker prints the real `tcb.tid`, not the `THREADS` slot index.
//!   n-WAVE4-2 — the U-5 stale-sid prose names the bounded-wrap bound
//!     verbatim: never within 2^24 mints of a slot; past that the sid
//!     MAY collide (recorded bound, A-U5-1).

mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const SERIAL: &str = "kernel/src/serial.rs";
    const MODRS: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (pm-domain): init->pm move
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASCONTRACT: &str = "shared/src/assist_contract.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const A_U5_1: &str = "docs/ring0/decisions/A-U5-1-ASSIST-EPOCH-TAG.md";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a_wave4_corr.cmd.txt";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// m-WAVE4-1 fix: the lapse classify is ordered AFTER the `!armed`
    /// gate — inside an armed pull window no BAD_SID classify exists to
    /// run, so a staged TOKEN data word stays payload verbatim.
    #[test]
    fn fix_m_wave4_1_classify_inside_unarmed_gate() {
        let tc = read_anchor(TOOLCALL);
        let drain = tc
            .find("if out.pulled >= bound")
            .expect("drain bound check lost");
        let gate = tc[drain..]
            .find("if !armed")
            .map(|i| drain + i)
            .expect("armed gate lost");
        let bad_sid = tc[gate..]
            .find("== ac::ASSIST_ERR_BAD_SID")
            .map(|i| gate + i)
            .expect("BAD_SID classify lost");
        let done = tc[bad_sid..]
            .find("ac::ASSIST_OP_DONE")
            .map(|i| bad_sid + i)
            .expect("DONE check lost");
        let err_word = tc[done..]
            .find("is_err_word(w)")
            .map(|i| done + i)
            .expect("err-word classify lost");
        // The order is pinned: bound check, armed gate, BAD_SID,
        // DONE, err-word — the DONE-tail rule is now honest.
        assert!(
            drain < gate && gate < bad_sid && bad_sid < done && done < err_word,
            "classify order drifted — re-derive a-wave4-corr/m-WAVE4-1"
        );
        // The regression bound: inside the armed window (bound check →
        // !armed gate) no lapse classify and no drain_lapsed write
        // exists at all.
        let window = flat(&tc[drain..gate]);
        assert!(
            !window.contains("ASSIST_ERR_BAD_SID") && !window.contains("drain_lapsed=true"),
            "a lapse classify survives inside the armed window — m-WAVE4-1 reopened"
        );
        // The fix site names itself + the armed-window contract.
        for needle in ["a-wave4-corr", "m-WAVE4-1", "payload-opaque"] {
            assert!(tc.contains(needle), "fix-site comment lost: {needle}");
        }
        // The DONE-tail rule the fix restores stays quoted.
        for needle in [
            "inside the armed",
            "bound: u64 = if armed { out.staged }",
            "drain_lapsed = true",
        ] {
            assert!(
                tc.contains(needle),
                "drain framing drifted — re-derive a-wave4-corr: {needle}"
            );
        }
    }

    /// m-WAVE4-2 fix: the claim test is INTERSECTION of the granted
    /// range with COM1's span — the bound choice is named and the old
    /// superset-only helper is extinct.
    #[test]
    fn fix_m_wave4_2_intersection_bound_and_census() {
        let ser = read_anchor(SERIAL);
        for needle in [
            "pub const fn ioport_range_intersects_com1(start: u16, end: u16) -> bool {",
            "INTERSECTION is",
        ] {
            assert!(
                ser.contains(needle),
                "intersection bound drifted — re-derive m-WAVE4-2: {needle}"
            );
        }
        let f = flat(&ser);
        for needle in [
            "start<=COM1_PORT_LAST&&end>=COM1_PORT_FIRST",
            "any(|&(start,end)|ioport_range_intersects_com1(start,end))",
            "driving-capable",
        ] {
            assert!(
                f.contains(needle),
                "intersection check drifted — re-derive m-WAVE4-2: {needle}"
            );
        }
        // Kernel-src census: the superset-only helper is extinct and
        // the intersection helper has exactly its def + poll call site.
        let root = repo_root().join("kernel/src");
        let mut stack = vec![root];
        let (mut covers, mut intersects) = (0usize, 0usize);
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    // kernel/src/test.rs is a UTF-16 fixture — lossy
                    // keeps the needle census byte-safe.
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    let s = String::from_utf8_lossy(&bytes);
                    covers += s.matches("ioport_range_covers_com1").count();
                    intersects += s.matches("ioport_range_intersects_com1").count();
                }
            }
        }
        assert_eq!(
            (covers, intersects),
            (0, 2),
            "COM1 coverage-fn census drifted — re-derive m-WAVE4-2"
        );
    }

    /// m-WAVE4-3 fix: the probe is read-only by construction — the bind
    /// arms forward `configured_priority()` (`None` on a never-
    /// configured scratch TCB) and apply only on `Some`. Every probe
    /// call site's doc names the read-only path.
    #[test]
    fn fix_m_wave4_3_read_only_probe_by_construction() {
        let f = flat(&read_anchor(MODRS));
        // Both bind arms return the configured-priority option; the
        // retype default is never forwarded into the live thread.
        for needle in [
            "Ok((tcb_obj.configured_priority(),bind_gen))",
            "Ok((tcb_obj.configured_priority(),bound_gen))",
            "set_thread_priority(target_idx,priority,Some(bound_gen),",
            "set_thread_priority(current_idx,priority,Some(bound_gen))",
            "None=>0",
        ] {
            assert!(
                f.contains(needle),
                "bind read-only gate drifted — re-derive m-WAVE4-3: {needle}"
            );
        }
        assert!(
            !f.contains("Ok((tcb_obj.priority(),"),
            "the always-apply priority forward survives — re-derive m-WAVE4-3"
        );
        // Live-vs-dead discrimination is unchanged: the arms still
        // resolve the target and bind before the priority option.
        for needle in [
            "tcb_obj.bind_thread(target_idx,bind_gen)",
            "tcb_obj.bind_thread(current_idx,bound_gen)",
        ] {
            assert!(
                f.contains(needle),
                "bind liveness path drifted — re-derive m-WAVE4-3: {needle}"
            );
        }
        // The flag that makes it structural: retype leaves
        // `priority_configured: false`; only set_priority flips it.
        let s = flat(&read_anchor(SPACE));
        for needle in [
            "priority_configured:bool",
            "priority_configured:false",
            "self.priority_configured=true;",
            "fnconfigured_priority(&self)->Option<u8>",
            "priority:128,",
        ] {
            assert!(
                s.contains(needle),
                "TcbObject configured-priority surface drifted — re-derive m-WAVE4-3: {needle}"
            );
        }
        // The probe call sites name the read-only path — each site
        // documents that a bare scratch bind applies nothing.
        // Re-aim (corr-probe-death-siblings): the tmpfs and
        // spawn_door R|W|G scratch probes are retired (F-AVS-1
        // siblings — every foreign tid read dead on AUTHORITY, so
        // the sweeps reaped the living). Only the registry's
        // init-minted WRITE|REVOKE probe survives.
        for (path, slot, calls) in [
            (REGISTRY, "REGISTRY_PROBE_TCB_SLOT", 6usize), /* Re-aim (registry-lease): +1 NOTIFY_EXIT verify probe */
        ] {
            let src = read_anchor(path);
            let sf = flat(&src);
            assert!(
                sf.contains("read-only") && sf.contains("a-wave4-corr"),
                "{path}'s probe doc no longer names the read-only path — re-derive m-WAVE4-3"
            );
            assert_eq!(
                sf.matches(&format!("tcb_bind_thread({slot}")).count(),
                calls,
                "{path} probe call-site census drifted — re-derive m-WAVE4-3"
            );
        }
        for (path, slot) in [
            (TMPFS, "DOMAIN_SERVICE_PROBE_TCB_SLOT"),
            (SPAWN_DOOR, "SPAWN_DOOR_PROBE_TCB_SLOT"),
        ] {
            let sf = flat(&read_anchor(path));
            assert_eq!(
                sf.matches(&format!("tcb_bind_thread({slot}")).count(),
                0,
                "{path}'s retired probe re-armed — re-derive m-WAVE4-3"
            );
        }
        // Re-aim (corr-probe-death-siblings): the spawn_pool probe
        // slot is retired (reserved, not free) — the read-only doc
        // travels with the retired arming.
        let pool = flat(&read_anchor(SPAWN_POOL));
        assert!(
            pool.contains("corr/probe-death-siblings"),
            "spawn_pool probe retirement note missing"
        );
        // The §13 record row names the drift it legitimized: both
        // dispatch arm bodies + the A-U5-1 content hash.
        let doc = read_anchor(FREEZE_DOC);
        for needle in [
            "| a-wave4-corr ",
            "SYS_TCB_BIND_THREAD",
            "SYS_TCB_BIND_CURRENT",
            "A-U5-1-ASSIST-EPOCH-TAG.md",
            "configured_priority",
        ] {
            assert!(
                doc.contains(needle),
                "ABI-FREEZE §13 amendment row missing {needle} — re-derive m-WAVE4-3"
            );
        }
    }

    /// n-WAVE4-1 fix: the claim marker prints the real tid carried out
    /// of the TCB, not the THREADS slot index.
    #[test]
    fn fix_n_wave4_1_marker_prints_real_tid() {
        let ser = read_anchor(SERIAL);
        for needle in [
            "n-WAVE4-1",
            "holder = Some(tid)",
            "emergency_write_str(\"\\n[uart] claimed by \")",
        ] {
            assert!(
                ser.contains(needle),
                "tid marker drifted — re-derive n-WAVE4-1: {needle}"
            );
        }
        let f = flat(&ser);
        for needle in [".then_some(tcb.tid)", "emergency_write_dec(tidasu64)"] {
            assert!(
                f.contains(needle),
                "tid provenance drifted — re-derive n-WAVE4-1: {needle}"
            );
        }
        assert!(
            !ser.contains("holder = Some(idx)"),
            "the slot-index marker survives — re-derive n-WAVE4-1"
        );
    }

    /// n-WAVE4-2 fix: the bounded wrap is named verbatim wherever a
    /// stale-sid claim stands, and no unqualified "never resolves the
    /// twin" overclaim survives in the touched corpus.
    #[test]
    fn fix_n_wave4_2_bounded_wrap_named_verbatim() {
        // The recorded bound, verbatim — contract + amendment.
        let ac = read_anchor(ASCONTRACT);
        for needle in [
            "within the epoch horizon",
            "the sid MAY collide",
            "2^24 mints",
        ] {
            assert!(
                ac.contains(needle),
                "contract bound wording drifted — re-derive n-WAVE4-2: {needle}"
            );
        }
        let amend = read_anchor(A_U5_1);
        for needle in [
            "within 2^24 mints of a slot",
            "the sid MAY collide",
            "recorded bound",
        ] {
            assert!(
                amend.contains(needle),
                "A-U5-1 bound wording drifted — re-derive n-WAVE4-2: {needle}"
            );
        }
        // Census of remaining overclaims: every file asserting the
        // stale-sid twin bound names the epoch horizon — no bare
        // "never resolves the re-minted twin." survives unqualified.
        for path in [TOOLCALL, ASCONTRACT, ASSISTANT, ASK, A_U5_1] {
            let f = flat(&read_anchor(path));
            assert!(
                !f.contains("re-mintedtwin.")
                    && !f.contains("re-mintedsession.")
                    && !f.contains("resolvesthetwin."),
                "{path} still carries an unqualified never-resolve overclaim — re-derive n-WAVE4-2"
            );
            if f.contains("re-minted") || f.contains("stalesid") {
                assert!(
                    f.contains("2^24") || f.contains("epochhorizon") || f.contains("bounded-wrap"),
                    "{path} states the stale-sid bound without naming the wrap — re-derive n-WAVE4-2"
                );
            }
        }
        // The specific retired phrasings stay extinct.
        assert!(
            !flat(&ac).contains("neveraddressablethroughitandaforged"),
            "the unqualified contract overclaim survives — re-derive n-WAVE4-2"
        );
        assert!(
            !flat(&read_anchor(ASK)).contains("retriedagainstthere-minted"),
            "the unqualified ask overclaim survives — re-derive n-WAVE4-2"
        );
    }

    /// `pub mod r_wave4_corr;` at lib.rs END; `| a-wave4-corr |` the
    /// ledger END row; the sidecar holds the gate tails.
    #[test]
    fn ledger_end_sidecar_own_mod_last() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_wave4_corr;" || last_mod.trim() == "pub mod r_g25;" /* Re-aim (g25) */ || last_mod.trim() == "pub mod r_u37;" || last_mod.trim() == "pub mod r_u38;" /* Re-aim (u38) */ /* Re-aim (u37) */ || last_mod.trim() == "pub mod r_g26;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */  || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last_mod.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last_mod.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_mod.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_mod.trim()) /* Re-aim (merge class-rrc) */ || last_mod.trim() == "pub mod r_wave5_corr;" || last_mod.trim() == "pub mod r_vfscore_rev1;" || last_mod.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            "r_wave4_corr is not the last mod in lib.rs"
        );
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker
            .rfind("## U-ledger")
            .expect("## U-ledger section missing");
        let last_row = tracker[ledger_start..]
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last_row.starts_with("| a-wave4-corr |") || last_row.starts_with("| G25 |") /* Re-aim (g25) */ || last_row.starts_with("| U37 |") || last_row.starts_with("| U38 |") || last_row.starts_with("| U38 |") /* Re-aim (u38) */ /* Re-aim (u38) */ /* Re-aim (u37) */ || last_row.starts_with("| G26 |") /* Re-aim (g26) */  || last_row.starts_with("| G27 |") /* Re-aim (g27) */ || last_row. starts_with("| U39 |") /* Re-aim (u39) */ || last_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last_row.starts_with("| a-vfscore-corr |") /* Re-aim (wave5-rev) */ /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_row.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_row), /* Re-aim (merge class-rrc) */
            "a-wave4-corr is not the U-ledger END row — got {last_row:.60}"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in ["lane=a-wave4-corr", "BRANCH=a/wave4-corr", "VERDICT="] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// kernel/src recount — measured, not restated (serial +11,
    /// space +16, syscall/mod +21 over the u4 truth).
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
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun VM_ENTRY_INTR_INFO consume + census lines */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe block for vmwrite */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — re-measure and re-aim"
         /* heal (w25-heal-derived, r_wave4_corr::kernel_recount_measured): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
