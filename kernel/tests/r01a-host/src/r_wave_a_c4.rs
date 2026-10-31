//! `r_wave_a_c4` — lane `feat/wave-a-c4` (wave-a-c4): Wave A step 4 of
//! the init-slim map (`docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 step 4).
//! A-c4 moves the tcg/svc/pt choreography — `tcg_choreo_thread`,
//! `svc_revoke_choreo_thread`, `pt_choreo_thread`, the staging band
//! (450..457 + 494..497 + the variant claim windows), the spec-mirror
//! table, and `start_domain_choreo` — out of `init/src/loader.rs` into
//! `bootcheck/src/choreo.rs`, marker strings byte-identical. The map's
//! favored shape is the doorbell: init's `start_domain_choreo` hook
//! keeps its signature and call site and merely records the arm/variant
//! bits into `CHOREO_PENDING`; `deliver_bootcheck_choreo` runs at the
//! end of `provision_bootcheck_authority` (pre-READY) — it copies the
//! sync pairs + domain cnodes into bootcheck's root at the same slot
//! numbers, MOVEs the anchor band (CDT position preserved, so
//! bootcheck-side `cnode_revoke` cascades to the delivered claim
//! windows exactly like init's did), plants the doorbell at
//! `BOOTCHECK_CHOREO_DOORBELL_SLOT` (50) and signals the arm mask.
//! bootcheck's `rust_entry` calls `choreo::run_domain_choreo()` after
//! `wait_for_provisioning()`: probe slot 50, `sys_wait` the mask,
//! launch per-bit in table order (pt -> tcg -> svc).
//! `| wave-a-c4 |` is the `## U-ledger` END row and
//! `kernel/logs/solo-integration/wave-a-c4.cmd.txt` holds the
//! verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const INIT_MAIN: &str = "init/src/main.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const CHOREO: &str = "bootcheck/src/choreo.rs";
    const BOOTCHECK_MAIN: &str = "bootcheck/src/main.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/WAVE-A-C4.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/wave-a-c4.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// Slice from `sig`'s occurrence to the next item boundary.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\nunsafe fn ",
            "\npub unsafe fn ",
            "\npub extern ",
            "\nimpl ",
            "\nmod ",
            "\nstatic ",
            "\nconst ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// init/src/main.rs line census re-derived through the central
    /// table — no literal disjunct.
    #[test]
    fn init_main_census() {
        let n = read_anchor(INIT_MAIN).lines().count();
        assert_eq!(
            n,
            crate::expected_count(INIT_MAIN),
            "init/src/main.rs LoC drifted ({n})"
        );
    }

    /// The choreo surface left init: the three threads, the pulse and
    /// idle helpers, the dispatch arms, and the spec-mirror table all
    /// live in bootcheck — init keeps only the doorbell hook + sweep.
    #[test]
    fn choreo_left_init() {
        let loader = read_anchor(INIT_LOADER);
        for gone in [
            "fn tcg_choreo_thread(",
            "fn svc_revoke_choreo_thread(",
            "fn pt_choreo_thread(",
            "fn uart_irq5_pulse(",
            "fn choreo_idle(",
            "SVC_D2I_BLK_LIVE",
            "PT_I2D_RECLAIMED",
            "TCG_I2D_UART_PING",
        ] {
            assert!(
                !loader.contains(gone),
                "init/src/loader.rs still carries choreo `{gone}`"
            );
        }
        // The doorbell shape stays: hook, pending mask, the delivery
        // sweep, and the staging aliases the spec table names.
        for kept in [
            "pub fn start_domain_choreo(spec: &DriverDomainSpec)",
            "static CHOREO_PENDING",
            "fn choreo_arm(spec: &DriverDomainSpec) -> u64",
            "pub fn deliver_bootcheck_choreo(child_root_slot: u64, untyped_source: u64)" /* Re-aim (w2-choreo-pool-headroom): the sweep takes the choreo pool from the spec */,
            "const CHOREO_DOORBELL_SLOT: u64 = 499;", /* Re-aim (slot-498): M-498-1 fix — doorbell off the grant-store band */
            "BOOTCHECK_CHOREO_DOORBELL_SLOT",
            "CHOREO_PENDING.fetch_or(bits, Ordering::Relaxed)",
            "sys_signal(CHOREO_DOORBELL_SLOT, mask)",
            "[init-svc] svc choreo suppressed (blk-conf profile)\\n",
            "const TCG_I2D_SLOT: u64 = veridian_shared::slot_layout::BOOTCHECK_TCG_I2D_SLOT;",
            "const SVC_I2D_SLOT: u64 = veridian_shared::slot_layout::BOOTCHECK_SVC_I2D_SLOT;",
            "const PT_I2D_SLOT: u64 = veridian_shared::slot_layout::BOOTCHECK_PT_I2D_SLOT;",
        ] {
            assert!(loader.contains(kept), "init/src/loader.rs lost `{kept}`");
        }
    }

    /// init's hook keeps the verbatim head — sync-None early-out and
    /// the blk-conf suppression print — before folding the arm bits.
    #[test]
    fn init_hook_keeps_semantics() {
        let loader = read_anchor(INIT_LOADER);
        let hook = fn_body(&loader, "pub fn start_domain_choreo(");
        assert_in_order(
            hook,
            &[
                "let Some(_sync) = spec.sync else {",
                "print(\"[init-svc] svc choreo suppressed (blk-conf profile)\\n\")",
                "let mut bits = choreo_arm(spec);",
                "CHOREO_PENDING.fetch_or(bits, Ordering::Relaxed)",
            ],
        );
        // No thread launch survives in init.
        for gone in ["tcb_create(", "tcb_configure(", "tcb_start("] {
            assert!(
                !hook.contains(gone),
                "init's hook still launches threads: {gone}"
            );
        }
    }

    /// The delivery sweep runs pre-READY inside the provision leg:
    /// sync pairs + domain cnodes copied at the same slot numbers,
    /// anchors MOVED (CDT position preserved — revoke cascades to the
    /// delivered claim windows), doorbell planted at 50, mask signaled.
    #[test]
    fn deliver_sweep_shape() {
        let loader = read_anchor(INIT_LOADER);
        let d = fn_body(&loader, "pub fn deliver_bootcheck_choreo(");
        assert_in_order(
            &flat(d),
            &[
                "letmask=CHOREO_PENDING.load(Ordering::Relaxed);",
                "retype_notification_from(untyped_source,CHOREO_DOORBELL_SLOT)==u64::MAX" /* Re-aim (w2-choreo-pool-headroom): doorbell retype on the spec-declared reserve pool */,
                "cnode_copy(sync.init_i2d_slot,child_root_slot",
                "cnode_copy(spec.cnode_slot,child_root_slot",
                "retype_endpoint_from(untyped_source,CHOREO_RPC_SLOT)" /* Re-aim (w2-choreo-pool-headroom): §6/§2.4 — the anchor custody move became the RPC door + server; custody never crosses the boundary */,
                "cnode_mint(CHOREO_RPC_SLOT,child_root_slot,BOOTCHECK_CHOREO_RPC_SLOT",
                "choreo_rpc_threadas*const()asu64",
                "cnode_copy(CHOREO_DOORBELL_SLOT,child_root_slot,veridian_shared::slot_layout::BOOTCHECK_CHOREO_DOORBELL_SLOT,",
                "sys_signal(CHOREO_DOORBELL_SLOT,mask);",
            ],
        );
        // The sweep is invoked at the END of provision_bootcheck_authority.
        let main = read_anchor(INIT_MAIN);
        let prov = fn_body(&main, "fn provision_bootcheck_authority(");
        assert!(
            prov.contains("crate::loader::deliver_bootcheck_choreo(spec.cnode_slot, spec.untyped_source);"),
            "the provision leg lost the choreo delivery"
        );
        let r01b3 = prov.find("BOOTCHECK_R01B3_MODE_SLOT").expect("r01b3 mint gone");
        let deliver = prov
            .find("deliver_bootcheck_choreo(spec.cnode_slot, spec.untyped_source)")
            .expect("delivery call gone");
        assert!(r01b3 < deliver, "delivery must follow the r01b3 mint");
    }

    /// The threads landed in bootcheck verbatim: helper + thread
    /// signatures, the spec mirrors, and the byte-identical marker
    /// strings the host pins and TCG chains grep for.
    #[test]
    fn choreo_in_bootcheck_verbatim() {
        let c = read_anchor(CHOREO);
        for needle in [
            "fn uart_irq5_pulse()",
            "fn choreo_idle() -> !",
            "fn tcg_choreo_thread() -> !",
            "fn svc_revoke_choreo_thread() -> !",
            "fn pt_choreo_thread() -> !",
            "pub fn start_domain_choreo(spec: &'static ChoreoSpec)",
            "static TCG_SPEC",
            "static SVC_SPEC",
            "static VMM_SPEC_PT",
            "pub fn run_domain_choreo()",
        ] {
            assert!(c.contains(needle), "bootcheck/src/choreo.rs missing `{needle}`");
        }
        // Marker parity — every serial marker survives byte-identical
        // (prefixes kept per the map's marker-pin hold).
        for marker in [
            "[init-tcg] ",
            "[init-svc] ",
            "[init-pt] ",
        ] {
            assert!(c.contains(marker), "choreo lost marker `{marker}`");
        }
    }

    /// bootcheck drains the doorbell: `run_domain_choreo` probes slot
    /// 50, waits the mask once, then launches per-bit in the spec
    /// table's order (pt -> tcg -> svc).
    #[test]
    fn bootcheck_runs_the_choreo() {
        let m = read_anchor(BOOTCHECK_MAIN);
        let entry = fn_body(&m, "pub extern \"C\" fn rust_entry()");
        assert_in_order(
            entry,
            &[
                "wait_for_provisioning();",
                "choreo::run_domain_choreo();",
            ],
        );
        let c = read_anchor(CHOREO);
        let run = fn_body(&c, "pub fn run_domain_choreo()");
        assert_in_order(
            &flat(run),
            &[
                "cap_present(BOOTCHECK_CHOREO_DOORBELL_SLOT)",
                "sys_wait(BOOTCHECK_CHOREO_DOORBELL_SLOT)",
                "BOOTCHECK_CHOREO_PT_BIT",
                "BOOTCHECK_CHOREO_TCG_BIT",
                "BOOTCHECK_CHOREO_SVC_BIT",
            ],
        );
    }

    /// The band's canonical literals live in `slot_layout.rs` — one
    /// literal, two roots — plus the doorbell slot and the five
    /// arm/variant mask bits.
    #[test]
    fn choreo_slots_in_shared_layout() {
        let s = read_anchor(SLOT_LAYOUT);
        for c in [
            "BOOTCHECK_TCG_I2D_SLOT",
            "BOOTCHECK_TCG_D2I_SLOT",
            "BOOTCHECK_TCG_CHOREO_TCB_SLOT",
            "BOOTCHECK_TCG_UART_IOPORT_SLOT",
            "BOOTCHECK_SVC_I2D_SLOT",
            "BOOTCHECK_SVC_D2I_SLOT",
            "BOOTCHECK_SVC_CHOREO_TCB_SLOT",
            "BOOTCHECK_SVC_DRAIN_SLOT",
            "BOOTCHECK_PT_I2D_SLOT",
            "BOOTCHECK_PT_D2I_SLOT",
            "BOOTCHECK_PT_CHOREO_TCB_SLOT",
            "BOOTCHECK_PT_DRAIN_SLOT",
            "BOOTCHECK_CHOREO_DOORBELL_SLOT",
            "BOOTCHECK_CHOREO_TCG_BIT",
            "BOOTCHECK_CHOREO_SVC_BIT",
            "BOOTCHECK_CHOREO_PT_BIT",
            "BOOTCHECK_CHOREO_PTVBLK_BIT",
            "BOOTCHECK_CHOREO_PTGPU_BIT",
        ] {
            assert!(s.contains(c), "slot_layout missing `{c}`");
        }
        // The doorbell is bootcheck-root slot 50; the arm bits are
        // bits 0..4 of one signal word.
        for decl in [
            "pub const BOOTCHECK_CHOREO_DOORBELL_SLOT: u64 = 50;",
            "pub const BOOTCHECK_CHOREO_TCG_BIT: u64 = 1 << 0;",
            "pub const BOOTCHECK_CHOREO_SVC_BIT: u64 = 1 << 1;",
            "pub const BOOTCHECK_CHOREO_PT_BIT: u64 = 1 << 2;",
            "pub const BOOTCHECK_CHOREO_PTVBLK_BIT: u64 = 1 << 3;",
            "pub const BOOTCHECK_CHOREO_PTGPU_BIT: u64 = 1 << 4;",
        ] {
            assert!(s.contains(decl), "slot_layout missing `{decl}`");
        }
    }

    /// The spec-mirror table keys the doorbell mask: the variant arms
    /// slice the ptgpu/ptvblk request rows into the mirror band, and
    /// init's `choreo_arm` maps spec -> bit without re-deriving slots.
    #[test]
    fn spec_mirrors_and_arm_map() {
        let c = read_anchor(CHOREO);
        for needle in [
            "struct ChoreoSync",
            "struct ChoreoRequest",
            "struct ChoreoSpec",
            "fn vmm_spec_for(mask: u64)",
            "elf_name: \"vmm_smoke.elf\"",
            "elf_name: \"tcg_driver.elf\"",
            "elf_name: \"virtio_blk_driver.elf\"",
        ] {
            assert!(c.contains(needle), "choreo.rs missing `{needle}`");
        }
        let loader = read_anchor(INIT_LOADER);
        let arm = fn_body(&loader, "fn choreo_arm(");
        assert_in_order(
            &flat(arm),
            &[
                "spec.elf_name==\"vmm_smoke.elf\"",
                "BOOTCHECK_CHOREO_PT_BIT",
                "spec.service.is_some()",
                "BOOTCHECK_CHOREO_SVC_BIT",
                "BOOTCHECK_CHOREO_TCG_BIT",
            ],
        );
    }

    /// The lane's own bookkeeping: doc, sidecar, ledger END row,
    /// lib.rs END decl, successor_admits MODS/ROWS.
    #[test]
    fn bookkeeping_and_ledger() {
        let doc = read_anchor(DOC);
        for needle in [
            "wave-a-c4",
            "choreo",
            "bootcheck",
            "doorbell",
            "BOOTCHECK_CHOREO_DOORBELL_SLOT",
            "CHOREO_PENDING",
            "byte-identical",
        ] {
            assert!(doc.contains(needle), "WAVE-A-C4.md missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result: ok"),
            "sidecar missing the host-suite tail"
        );
        let tracker = read_anchor(TRACKER);
        let last = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger has no rows");
        // Re-aim (merge class3-r3-rev-1): later lanes append below;
        // presence is the invariant, last-ness belongs to the newest row.
        assert!(
            tracker.contains("| wave-a-c4 |"),
            "wave-a-c4 ledger row missing"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_wave_a_c4;"
                || crate::successor_admits(last_mod.trim()),
            "lib.rs END decl is neither r_wave_a_c4 nor a later admitted lane"
        );
        assert!(
            successor_admits("pub mod r_wave_a_c4;"),
            "MODS missing self"
        );
        assert!(successor_admits("| wave-a-c4 |"), "ROWS missing self");
    }

    /// The lane's re-aim census — every marker the lane planted in
    /// pre-existing pins, per file, exact.
    #[test]
    fn reaim_census() {
        let expected: &[(&str, usize)] = &[
            ("kernel/tests/r01a-host/src/lib.rs", 4),
            ("kernel/tests/r01a-host/src/r27_5.rs", 6),
            ("kernel/tests/r01a-host/src/r28_5.rs", 2),
            ("kernel/tests/r01a-host/src/r32_2.rs", 2),
            ("kernel/tests/r01a-host/src/r33_4.rs", 2),
            ("kernel/tests/r01a-host/src/r35_4.rs", 3),
            ("kernel/tests/r01a-host/src/r38_2.rs", 2),
            ("kernel/tests/r01a-host/src/r38_rev.rs", 2),
            ("kernel/tests/r01a-host/src/r_audit_merge4.rs", 1),
            ("kernel/tests/r01a-host/src/r_class_audit2.rs", 1),
            ("kernel/tests/r01a-host/src/r_mm_audit1.rs", 1),
            ("kernel/tests/r01a-host/src/r_wave_a_c1.rs", 2),
            ("kernel/tests/r01a-host/src/r_wave_a_c2.rs", 1),
            ("kernel/tests/r01a-host/src/r_wave_a_c3.rs", 1),
        ];
        for (path, n) in expected {
            let text = read_anchor(path);
            assert_eq!(
                text.matches("Re-aim (wave-a-c4)").count(),
                *n,
                "{path} Re-aim (wave-a-c4) count drifted"
            );
        }
    }
}
