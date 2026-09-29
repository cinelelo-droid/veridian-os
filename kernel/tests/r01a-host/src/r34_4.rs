//! Phase 34.4 (p34/4-dispositions) — ratified dispositions + lane
//! hygiene. No new kernel semantics; every pin is source-structural —
//! if one breaks, the ledger the diagnosis enumerates has moved and
//! the disposition must be re-argued.
//!
//!   DQ-34-5 → (a): the e1000_claim_stub `Failed to allocate TCB`
//!       death under ptvblk is a budget overflow under a designed
//!       drain, not a leak. The single 4 MiB bootstrap untyped
//!       (source=1) is consumed by init's registry + init-tx battery
//!       + vmm_smoke spawn + PT choreo TCB + the denied
//!       virtio_blk_driver spawn structure — then vmm_smoke's r30-2
//!       window retypes 4 KiB frames until the grant exhausts (the
//!       DQ-30-6 ceiling probe, ~3.78 MiB on r34-3). The watermark is
//!       monotone, so revoked spawn structure never returns. Verdict:
//!       the profile's true demand — the pinned death stands because
//!       no unique evidence is lost (the stub's DEVICE_CLAIMED rides
//!       the `pt` runs; the ptvblk denial is carried by
//!       virtio_blk_driver).
//!   DQ-34-6(i): the serial-interleave flake is recorded as a
//!       retriable infrastructure artifact in the runner — one re-run
//!       on a signature-carrying chain break, the broken attempt's
//!       log + sidecar rows kept verbatim.
//!   Minor absorbed (34.3): the shared CARGO_TARGET_DIR
//!       last-writer-wins hazard is documented in the runner.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const LOADER: &str = "init/src/loader.rs";
    const RUNTIME: &str = "init/src/runtime.rs";
    const UNTYPED: &str = "kernel/src/cap/untyped.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const VMM: &str = "vmm_smoke/src/main.rs";
    const RUNNER: &str = "tools/run-r34-pt-tcg.sh";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// DQ-34-5 ledger, pool side: the bootstrap untyped is ONE 4 MiB
    /// buddy block in the init root's slot 1 — the buddy maximum, so
    /// the pool cannot grow (any larger order would fail allocate at
    /// boot, not stretch the pool).
    #[test]
    fn bootstrap_untyped_is_one_4mib_block_at_slot_1() {
        let space = read_anchor(SPACE);
        assert!(
            space.contains("const BOOTSTRAP_UNTYPED_ORDER: usize = 10"),
            "bootstrap untyped order pinned at 10 (4 MiB — the buddy max)"
        );
        assert!(
            space.contains(".allocate(BOOTSTRAP_UNTYPED_ORDER)"),
            "the bootstrap untyped is carved by a single buddy allocate"
        );
        let abi = read_anchor(SYSCALL_ABI);
        // Re-aim (a-shared-corr): F-SHARED-1-4 — the name is a
        // literal-equal alias to the canonical slot_layout const;
        // the value assert keeps slot 1 pinned, now structurally
        // drift-proof.
        assert!(
            abi.contains(
                "pub const CSPACE_BOOTSTRAP_UNTYPED_SLOT: u64 =\n    crate::slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT;"
            ),
            "init root slot 1 is the bootstrap untyped"
        );
        assert_eq!(
            crate::syscall_abi::CSPACE_BOOTSTRAP_UNTYPED_SLOT,
            crate::slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT,
        );
        assert_eq!(crate::syscall_abi::CSPACE_BOOTSTRAP_UNTYPED_SLOT, 1);
        let layout = read_anchor(SLOT_LAYOUT);
        assert!(
            layout.contains("pub const BOOTSTRAP_ROOT_UNTYPED_SLOT: u64 = 1"),
            "slot_layout agrees: root untyped at 1"
        );
    }

    /// DQ-34-5 ledger, draw side: every spawn-path retype helper is
    /// single-sourced at CPTR_BOOTSTRAP_UNTYPED — the ledger's whole
    /// domain-side draw lands on source=1. `retype_frame_4k_from_into`
    /// is the ONLY source-parameterized variant.
    #[test]
    fn spawn_retypes_draw_only_from_bootstrap_untyped() {
        let rt = read_anchor(RUNTIME);
        assert!(
            rt.contains(
                "pub(crate) const CPTR_BOOTSTRAP_UNTYPED: u64 = veridian_shared::slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT"
            ),
            "CPTR_BOOTSTRAP_UNTYPED names slot_layout slot 1"
        );
        for helper in [
            "retype_endpoint",
            "retype_cnode_into",
            "retype_notification",
            "retype_tcb",
        ] {
            let at = rt
                .find(&format!("pub(crate) fn {helper}("))
                .unwrap_or_else(|| panic!("{helper} present"));
            let tail = &rt[at..];
            // a-evid-corr (F-EVID-1-10): same over-slice class as the
            // counted slicers — terminate at items at/inside the
            // signature's own indent, not at a bare successor name.
            let line_start = rt[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
            let indent = rt[line_start..]
                .len()
                .saturating_sub(rt[line_start..].trim_start().len());
            let end = tail[1..]
                .match_indices('\n')
                .filter_map(|(i, _)| {
                    let line = tail[i + 2..].lines().next().unwrap_or("");
                    let s = line.trim_start();
                    let lead = line.len() - s.len();
                    (lead <= indent
                        && !s.is_empty()
                        && (s.starts_with('}')
                            || s.starts_with('#')
                            || s.starts_with('/')
                            || s.starts_with("fn ")
                            || s.starts_with("pub")
                            || s.starts_with("impl")
                            || s.starts_with("mod ")
                            || s.starts_with("struct")
                            || s.starts_with("enum")
                            || s.starts_with("union")
                            || s.starts_with("type ")
                            || s.starts_with("static")
                            || s.starts_with("trait")
                            || s.starts_with("use ")
                            || s.starts_with("const")
                            || s.starts_with("extern")
                            || s.starts_with("async")
                            || s.starts_with("unsafe")))
                    .then_some(i + 1)
                })
                .next()
                .unwrap_or(tail.len());
            let body = &tail[..end];
            assert!(
                body.contains("CPTR_BOOTSTRAP_UNTYPED"),
                "{helper} draws from the bootstrap untyped — the spawn ledger is single-source"
            );
        }
        // frame retype: the 4k_into helper delegates to the
        // source-parameterized from_into on the bootstrap source.
        assert!(
            rt.contains("retype_frame_4k_from_into(CPTR_BOOTSTRAP_UNTYPED, dest_cptr)"),
            "retype_frame_4k_into is bootstrap-sourced"
        );
        assert!(
            rt.contains("pub(crate) fn retype_frame_4k_from_into(source_cptr: u64"),
            "from_into is the only source-parameterized retype"
        );
    }

    /// DQ-34-5 ledger, disjoint pool: AGENT_MEM_UNTYPED_SLOTS is the
    /// disjoint 4 MiB untyped pool — the original five at 24..28 plus
    /// the G7 extension band 1040..1058 (the r28_1 free run above the
    /// console objects) — and every qualified use of it inside init
    /// lives in `provision_zeroed_region` (spawn_agent heaps) or
    /// `provision_domain_grant` (domain mem grants) — paths the
    /// ptvblk profile never walks (no agent ELF is staged).
    #[test]
    fn agent_mem_pools_are_disjoint_and_agent_only() {
        let abi = read_anchor(SYSCALL_ABI);
        for token in [
            "[u64; 24] = [",
            "24, 25, 26, 27, 28,",
            "1040, 1041",
            "1058,",
        ] {
            assert!(
                abi.contains(token),
                "agent-mem pool: 24 disjoint 4 MiB untypeds (24..28 + 1040..1058) — missing {token}"
            );
        }
        let loader = read_anchor(LOADER);
        // The pool's consumers are exactly the provisioning
        // paths plus the G8 huge-mint probe they share: the agent-heap
        // shape and the G4 domain grant (the assistant's declared
        // weight window — the pool is the AI pillar's budget source),
        // and `grant_mint_huge`, the 2 MiB-shape probe both loops call.
        let consumer_spans: Vec<(usize, usize)> = [
            "fn grant_mint_huge(",
            "fn provision_zeroed_region(",
            "fn provision_domain_grant(",
            // Re-aim (w4-bzimage-consumer): stage_domain_payload draws
            // staged frames through the declared grant pools — it is a
            // pool consumer.
            "fn stage_domain_payload(",
        ]
            .iter()
            .map(|sig| {
                let start = loader.find(sig).unwrap_or_else(|| panic!("{sig} present"));
                let tail = &loader[start..];
                    // a-evid-corr (F-EVID-1-10): indent-aware close —
                    // items at/inside the signature's own indent, not a
                    // bare `\nfn ` successor.
                    let line_start = loader[..start]
                        .rfind('\n')
                        .map(|i| i + 1)
                        .unwrap_or(0);
                    let indent = loader[line_start..]
                        .len()
                        .saturating_sub(loader[line_start..].trim_start().len());
                    let end = tail[1..]
                        .match_indices('\n')
                        .filter_map(|(i, _)| {
                            let line = tail[i + 2..].lines().next().unwrap_or("");
                            let s = line.trim_start();
                            let lead = line.len() - s.len();
                            (lead <= indent
                                && !s.is_empty()
                                && (s.starts_with('}')
                                    || s.starts_with('#')
                                    || s.starts_with('/')
                                    || s.starts_with("fn ")
                                    || s.starts_with("pub")
                                    || s.starts_with("impl")
                                    || s.starts_with("mod ")
                                    || s.starts_with("struct")
                                    || s.starts_with("enum")
                                    || s.starts_with("union")
                                    || s.starts_with("type ")
                                    || s.starts_with("static")
                                    || s.starts_with("trait")
                                    || s.starts_with("use ")
                                    || s.starts_with("const")
                                    || s.starts_with("extern")
                                    || s.starts_with("async")
                                    || s.starts_with("unsafe")))
                            .then_some(i + 1)
                        })
                        .next()
                        .unwrap_or(tail.len());
                (start, start + end)
            })
            .collect();
        for (n, (m, _)) in loader
            .match_indices("syscall_abi::AGENT_MEM_UNTYPED_SLOTS")
            .enumerate()
        {
            assert!(
                consumer_spans.iter().any(|(s, e)| (*s..*e).contains(&m)),
                "qualified AGENT_MEM use #{n} lives inside a pool consumer (offset {m})"
            );
        }
        // fix/provision-zeroed postscript: the agent-heap consumer no
        // longer carries the first-touch defect — its span parks each
        // minted frame's cap via `cnode_move` (G8: at the object index
        // `n`, not the page index) and the per-page success-path
        // revoke is deleted (failure-arm revokes remain by design).
        let (s, e) = consumer_spans[1]; // provision_zeroed_region
        let agent_body = &flat(&loader[s..e]);
        assert!(
            agent_body.contains("cnode_move(frame_slot,store_slot,n)"),
            "the provisioned frame's cap parks in the store — it outlives the mapping"
        );
        assert!(
            !agent_body.contains("cnode_revoke(frame_slot)==u64::MAX"),
            "the defect's signature (per-page success-path revoke) is gone"
        );
    }

    /// DQ-34-5 verdict basis: the watermark is monotone — it is
    /// assigned exactly twice (the forward advance in `retype` and the
    /// zeroing in `reset`, which runs only on a full-untyped revoke).
    /// A denied spawn's revoked objects therefore never return carve
    /// to the pool — consumption under a deny is permanent BY
    /// CONTRACT, not a leak.
    #[test]
    fn untyped_watermark_is_monotone_until_full_revoke() {
        let ut = read_anchor(UNTYPED);
        assert!(
            ut.contains("Monotonically increasing; never decreases until full revoke"),
            "the watermark contract is documented verbatim"
        );
        assert!(
            ut.contains("self.watermark = aligned_watermark + total_size"),
            "retype advances the watermark forward"
        );
        assert!(
            ut.contains("pub fn reset(&mut self)") && ut.contains("self.watermark = 0"),
            "reset() is the only rewind — full-untyped revoke only"
        );
        assert_eq!(
            ut.matches("self.watermark =").count(),
            2,
            "the watermark is assigned only forward (retype) and at reset — no decrement path exists"
        );
    }

    /// DQ-34-5 ledger, denied-spawn cost: inside `spawn_driver_domain`
    /// the source-1 draws precede the claim door — TCB, then the
    /// radix-12 CNode, then the staging frames — so a claim that
    /// resolves DEVICE_CLAIMED (virtio_blk_driver under ptvblk) has
    /// already permanently consumed its structure when the unwind
    /// runs.
    #[test]
    fn denied_spawn_consumes_structure_before_the_claim() {
        let loader = read_anchor(LOADER);
        let flat = flat(&loader);
        let tcb = flat
            .find("retype_tcb_from(spec.untyped_source,spec.tcb_slot)") // Re-aim (w2-choreo-pool-headroom): retype source is the spec pool
            .expect("domain TCB retype");
        let cnode = flat
            .find("retype_cnode_from_into(spec.untyped_source,spec.cnode_slot,12)") // Re-aim (w2-choreo-pool-headroom)
            .expect("domain radix-12 CNode retype");
        let stage_frames = flat[tcb..]
            .find("retype_frame_4k_from_into(spec.untyped_source,stage)") // Re-aim (w2-choreo-pool-headroom)
            .map(|p| p + tcb)
            .expect("staging frame retype inside spawn");
        let claim = flat
            .find("libveridian::syscalls::device_claim(")
            .expect("the claim door call");
        let denied_unwind = flat
            .find("spawn_unwind(spec,stage,claimed,true)")
            .expect("the claim-failure unwind");
        assert!(
            tcb < cnode && cnode < stage_frames && stage_frames < claim && claim < denied_unwind,
            "spawn order: TCB → CNode → staging frames → claim → denied-unwind — \
             the denied spawn's footprint is consumed before DEVICE_CLAIMED lands"
        );
    }

    /// DQ-34-5 ledger, drain side: the vmm's r30-2 window mints a
    /// radix-10 window CNode then retypes one 4 KiB Frame per window
    /// slot until the grant refuses — `break` on failure is the
    /// designed ceiling probe, not an accidental drain.
    #[test]
    fn r30_2_window_is_a_designed_drain() {
        let vmm = read_anchor(VMM);
        let flat = flat(&vmm);
        assert!(
            flat.contains("retype(UNTYPED_SLOT,WIN_CN_SLOT,CAP_TYPE_CNODE,WIN_RADIX_BITS,1)"),
            "the radix-10 window CNode comes off the domain's untyped (source=1 mint)"
        );
        assert!(
            flat.contains(
                "whilen<WIN_SLOTS{ifretype(UNTYPED_SLOT,TMP_FRAME_SLOT,CAP_TYPE_FRAME,12,1)!=0{break;"
            ),
            "the fill loop retypes until the grant exhausts — the ceiling is the point"
        );
        assert!(
            vmm.contains("the achieved count IS the DQ-30-6 ceiling evidence"),
            "the drain is documented as designed ceiling evidence"
        );
    }

    /// DQ-34-5 evidence-carrier shape: the ptvblk third request is
    /// vmm-side (`record_id: 0x1800, base_slot: 120` under
    /// `#[cfg(feature = "ptvblk")]`) and the table order puts the
    /// virtio_blk_driver spec (identical record, base 64) before
    /// e1000_claim_stub — the denial is delivered to the driver before
    /// the stub's spawn is attempted.
    #[test]
    fn ptvblk_claim_posture_is_vmm_first_driver_denied() {
        let loader = read_anchor(LOADER);
        let flat = flat(&loader);
        let third = flat
            .find("#[cfg(feature=\"ptvblk\")]DomainDeviceRequest{namespace:DEVICE_NS_PCI_BDFasu8,record_id:0x1800")
            .expect("the ptvblk third request is the vmm spec's");
        assert!(
            flat[third..].contains("base_slot:120"),
            "the vmm's ptvblk claim lands at base_slot 120"
        );
        let blk = flat
            .find("elf_name:\"virtio_blk_driver.elf\"")
            .expect("blk spec");
        let stub = flat
            .find("elf_name:\"e1000_claim_stub.elf\"")
            .expect("stub spec");
        assert!(
            blk < stub,
            "the denied virtio_blk_driver spawn precedes e1000_claim_stub in the table"
        );
        let stub_tail = &flat[stub..];
        assert!(
            stub_tail.contains("tcb_slot:281") && stub_tail.contains("base_slot:32"),
            "the stub's slot/claim constants are the observed failure site (retype_tcb(281), base 32)"
        );
    }

    /// DQ-34-6(i): the runner detects the mid-line foreign-tag splice
    /// (a domain writer's line carrying a kernel tag, or the reverse —
    /// adjacent compounds like `[IOMMU][VT-d]` excluded) and re-runs
    /// the iteration exactly once under `iter{i}r_*` keys, the broken
    /// attempt's log + sidecar rows kept verbatim.
    #[test]
    fn runner_records_serial_interleave_retry_convention() {
        let runner = read_anchor(RUNNER);
        assert!(
            runner.contains("serial_interleave_suspect()"),
            "the interleave detector exists"
        );
        assert!(
            runner.contains("DQ-34-6(i)"),
            "the convention is named in the runner"
        );
        assert!(
            runner.contains("for attempt in 0 1"),
            "the one-retry loop exists"
        );
        assert!(
            runner.contains("key=\"iter${i}r\""),
            "the retry lands under iter{{i}}r_* keys — the flake's rows stay verbatim"
        );
        assert!(
            runner.contains("${key}_serial_interleave_retry=1"),
            "the retry is recorded against the broken attempt"
        );
        assert!(
            runner.contains(".retry.log"),
            "the retry writes its own log — the flake log is never overwritten"
        );
        assert!(
            runner.contains("kernel/logs/r33-4b/pt-ir1-interleaved/"),
            "the precedent artifact is cited verbatim"
        );
    }

    /// DQ-34-6(i) signature shape: the detector's two directions —
    /// domain-tag-then-kernel-tag and kernel-tag-then-domain-tag —
    /// with the kernel writer class enumerated (CAP/SYSCALL/IOMMU/
    /// SVM/VMM/DMA/PCI/TEARDOWN/ACPI/PGROUP/MEM/BOOT).
    #[test]
    fn runner_interleave_signature_matches_the_flake_shape() {
        let runner = read_anchor(RUNNER);
        let flat = flat(&runner);
        assert!(
            flat.contains(r"^\[[a-z0-9_-]+\][^[]*\[(CAP|SYSCALL|IOMMU|SVM|VMM|DMA|PCI|TEARDOWN|ACPI|PGROUP|MEM|BOOT)\]"),
            "domain→kernel splice signature present"
        );
        assert!(
            flat.contains(r"^\[(CAP|SYSCALL|IOMMU|SVM|VMM|DMA|PCI|TEARDOWN|ACPI|PGROUP|MEM|BOOT)\][^[]*\[[a-z0-9_-]+\]"),
            "kernel→domain splice signature present"
        );
        // Retry only fires on a chain break AND the signature — a
        // break without it stands as evidence.
        assert!(
            flat.contains("\"$attempt\"-eq0&&\"$chain_ok\"-eq0"),
            "the retry is gated on attempt 0 AND a broken chain"
        );
    }

    /// Absorbed minor (34.3 run hygiene): the parallel-build hazard is
    /// recorded at the build site — shared CARGO_TARGET_DIR is
    /// last-writer-wins across feature variants.
    #[test]
    fn runner_documents_shared_target_dir_race() {
        let runner = read_anchor(RUNNER);
        assert!(
            runner.contains("last-writer-wins") && runner.contains("CARGO_TARGET_DIR"),
            "the shared-target-dir hazard is documented in build_disk"
        );
    }
}
