//! fix/provision-zeroed — corrective lane for the `provision_zeroed_region`
//! first-touch defect flagged by Track G4.
//!
//! Root cause (one line): the per-page `cnode_revoke(frame_slot)` after
//! `vspace_map_frame` dropped the frame's last cap, so reclaim's
//! `unmap_frame_translations` unmapped the just-mapped child page and any
//! first touch faulted. The fix follows the domain-grant retention model —
//! each page's frame cap MOVES into a per-call store CNode (the
//! `PROVISION_STORE` band) so the cap outlives the mapping; the child
//! keeps mapped memory, not caps. Reclaim is untouched: genuine teardown
//! (last cap death, domain destroy) still unmaps the frame's
//! translations.
//!
//! Pins: the provision loop's map→park order, the absence of any
//! success-path revoke (the defect's signature), the store band's slot
//! discipline + disjointness audit, fail-closed bounds, and the kernel
//! reclaim path left intact.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const LOADER: &str = "init/src/loader.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";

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

    /// Each marker must appear at/after the previous one's end.
    fn assert_in_order(hay: &str, markers: &[&str]) {
        let mut prev = 0usize;
        for m in markers {
            let idx = hay[prev..]
                .find(m)
                .map(|i| prev + i)
                .unwrap_or_else(|| panic!("{m} not found"));
            assert!(idx >= prev, "{m} out of order");
            prev = idx + m.len();
        }
    }

    /// The provision loop's per-frame order is retype → scratch-map →
    /// zero → scratch-unmap → child-map → park (move into the store).
    /// G8: the hugepage leg (grant_mint_huge) is probed per aligned
    /// 2 MiB span BEFORE the 4 KiB retype leg; the park index counts
    /// minted objects (`n`), not pages. The cap never dies between the
    /// map and the park, so the child's first touch cannot fault on a
    /// torn-down PTE.
    #[test]
    fn provision_order_maps_then_parks() {
        let loader = read_anchor(LOADER);
        let prov = flat(&between(
            &loader,
            "fn provision_zeroed_region(",
            "fn provision_domain_grant(",
        ));
        assert_in_order(
            &prov,
            &[
                "retype_cnode_into(store_slot,store_radix)",
                "whilep<pages{",
                "page_vaddr%GRANT_HUGE_BYTES==0",
                "grant_mint_huge(frame_slot)",
                "retype_frame_4k_from_into(",
                "frame_map(",
                "write_bytes",
                "frame_unmap(",
                "vspace_map_frame(",
                "cnode_move(frame_slot,store_slot,n)",
            ],
        );
    }

    /// The defect's signature is gone: no checked revoke (`cnode_revoke`
    /// used as a success-path step) remains in the function, and every
    /// surviving `cnode_revoke` sits inside a `== u64::MAX` failure arm —
    /// i.e. a revoke is always followed by `return false` and never
    /// trails into the `true` tail.
    #[test]
    fn no_success_path_revoke_remains() {
        let loader = read_anchor(LOADER);
        let prov = flat(&between(
            &loader,
            "fn provision_zeroed_region(",
            "fn provision_domain_grant(",
        ));
        assert!(
            !prov.contains("cnode_revoke(frame_slot)==u64::MAX"),
            "the per-page recycle revoke — the defect — is deleted"
        );
        assert!(
            !prov.contains("libveridian::syscalls::cnode_revoke"),
            "no success-path revoke survives in any form"
        );
        // Strip the two sanctioned failure-arm revoke shapes; nothing
        // revoking may remain.
        let stripped = prov
            .replace(
                "cnode_revoke(frame_slot);cnode_revoke(store_slot);returnfalse;",
                "",
            )
            .replace("cnode_revoke(store_slot);returnfalse;", "");
        assert!(
            !stripped.contains("cnode_revoke("),
            "every revoke is a failure-arm teardown, never the success path"
        );
    }

    /// The store band is a bounded cursor over the pair-stride gap: base
    /// 252, limit 260, one slot consumed per call, exhaustion and
    /// >4096-page regions refused BEFORE any object exists.
    #[test]
    fn store_band_cursor_and_bounds() {
        let loader = flat(&read_anchor(LOADER));
        for token in [
            "PROVISION_STORE_BASE:u64=252",
            "PROVISION_STORE_LIMIT:u64=260",
            "PROVISION_STORE_NEXT:AtomicUsize",
            "PROVISION_STORE_NEXT.fetch_add(1,Ordering::Relaxed)",
        ] {
            assert!(loader.contains(token), "loader missing {token}");
        }
        let prov = flat(&between(
            &read_anchor(LOADER),
            "fn provision_zeroed_region(",
            "fn provision_domain_grant(",
        ));
        assert_in_order(
            &prov,
            &[
                "store_radix>12", // > 4096-page region refused
                "returnfalse;",
                "PROVISION_STORE_NEXT.fetch_add", // cursor consumed
                "provisionstoreslotsexhausted",   // band exhaustion refuse
                "returnfalse;",
                "retype_cnode_into(store_slot,store_radix)",
                "whilep<pages{",
            ],
        );
    }

    /// The store band (252..260) collides with nothing occupied — the
    /// same disjointness discipline the r26_x/r28_1 audits pin for the
    /// domain specs: every declared init-root band is either fully below
    /// 252 or fully above 259.
    #[test]
    fn store_band_disjoint_from_occupied() {
        let occupied: [(u64, u64, &str); 14] = [
            (200, 233, "agent cnode/tcb pairs + legacy provider"),
            (240, 250, "vfs domain stride (pair + service + anchor)"),
            (250, 252, "vmm_smoke domain pair"),
            (260, 262, "tcg_driver domain pair"),
            (270, 278, "virtio_blk pair + service staging"),
            (280, 300, "e1000 pair + staging band"),
            (300, 342, "agent endpoint/scratch band"),
            (342, 400, "virtio_blk staging band"),
            (400, 420, "vmm/tcg/blk anchor windows"),
            (445, 450, "e1000 anchor window"),
            (450, 460, "choreo slots + VFS_READY_NOTIF"),
            (460, 490, "validate windows + tcg staging band"),
            (490, 500, "AGENT_MEM_GRANT_SLOT + vfs mbx + pt + GRANT_STORE + choreo doorbell 499"), // Re-aim (slot-498): M-498-1 — doorbell moved into 499
            (3888, 3983 /* Re-aim (merge-w13-guest-oom union 2): 3972 -> 3970 -- fused-tip re-measure demand 82 */  /* Re-aim (w13-guest-oom /* Re-aim (merge-w13-guest-oom union): 3967 -> 3972 — union demand 84 (base 76 + 3 guest-oom + 5 self-ipi) */): 3954 -> 3967 — carrier demand 79 (prior: w9-native-halt-console +2) */, "vmm_smoke staging band (41-ev relocation — demand 59 outgrew wedged 832..889; w4-bzimage-consumer +3 ELF pages -> 62; w4-dbg +2 -> 64; w9 +2 -> 66)"), /* Re-aim (w14-vmm-stack): 3971 -> 3983 -- vmm stack 4->16 pages, demand 95 */
        ];
        for (lo, hi, name) in occupied {
            assert!(
                260 <= lo || 252 >= hi,
                "PROVISION_STORE band [252,260) collides with {name} [{lo},{hi})"
            );
        }
    }

    /// Reclaim is untouched: `free_frame_object` still runs
    /// `unmap_frame_translations` BEFORE clearing the frame registry slot
    /// — a cap death on genuine teardown still unmaps every live
    /// translation. The fix is cap retention, not a weaker teardown.
    #[test]
    fn reclaim_still_unmaps_on_teardown() {
        let space = read_anchor(SPACE);
        let body = flat(&between(
            &space,
            "fn free_frame_object(",
            "fn unmap_frame_translations(",
        ));
        assert_in_order(
            &body,
            &[
                "unmap_frame_translations(handle)",
                "returnfalse;",
                "self.frames[slot_idx].object=None",
            ],
        );
    }

    /// Callers unchanged: `spawn_agent` still provisions the agent heap
    /// and the Llm worker stacks through `provision_zeroed_region`,
    /// staging each page through `AGENT_MEM_GRANT_SLOT`.
    #[test]
    fn spawn_agent_callers_unchanged() {
        let loader = flat(&read_anchor(LOADER));
        assert_in_order(
            &loader,
            &[
                "provision_zeroed_region(vspace_phys,libveridian::types::AGENT_HEAP_BASE,heap_size,AGENT_MEM_GRANT_SLOT,)",
                "provision_zeroed_region(vspace_phys,libveridian::types::LLM_WORKER_STACK_BASE",
            ],
        );
    }
}
