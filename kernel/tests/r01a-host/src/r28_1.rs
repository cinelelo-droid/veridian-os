//! Phase 28.1 (P28-R5 / DQ-28-1): the claims-free service-domain spec
//! shape — `vfs_server.elf` becomes a `DRIVER_DOMAINS` entry with
//! `requests = &[]` + `service = Some(DomainServiceSpec { name: "vfs" })`,
//! and `spawn_driver_domain` accepts the empty request list: the
//! inventory door is skipped outright (an absent inventory cannot deny
//! a spec that has nothing to resolve), the resolve + claim loops
//! no-op over `spec.requests`, no claim window and no `Authority` cap
//! is minted — while the DDENV is still authored (zero-entry:
//! `device_count == 0`, magic/version intact) and mapped read-only at
//! `DDENV_MAP_VADDR` under the uniform initial-RDI door, and the
//! DOMAIN_SERVICE_* mint set fires on `service = Some` exactly like a
//! claim-bearing spec.
//!
//! The vfs domain's init-root band is the skipped idx-4 stride
//! (240..249: pair 240/241, service staging tail 242..247 — the
//! 272..277 pattern — anchor base 248 declared but never minted) plus
//! the fresh staging window 600..639 — real demand reaches 641 (38
//! ELF pages + 4 stack, found by G4 when the assistant band took
//! 640+); the audit below is complete (the
//! r27_6 lesson: the table covers every occupied init-root band, not a
//! sample). The domain arm port of vfs_server is 28.2 — this step pins
//! only the spec, the loader acceptance, and the bands.

#[cfg(test)]
mod tests {
    use crate::ddenv::{Ddenv, DDENV_MAGIC, DDENV_MAX_DEVICES, DDENV_VERSION};
    use crate::slot_layout;
    use crate::source_pins::read_anchor;

    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";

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

    /// The `pub static DRIVER_DOMAINS:` table text (r27_3 idiom).
    fn driver_domains_table() -> String {
        flat(&between(
            &read_anchor(INIT_LOADER),
            "pub static DRIVER_DOMAINS:",
            "P26-R8: does a `DRIVER_DOMAINS` spec claim",
        ))
    }

    /// The spec block text — the `DriverDomainSpec { .. }` literal that
    /// declares `elf_name: "vfs_server.elf"` (r26_2 idiom).
    fn vfs_spec_block() -> String {
        let src = read_anchor(INIT_LOADER);
        let elf_idx = src
            .find("elf_name: \"vfs_server.elf\"")
            .expect("vfs_server.elf spec entry exists");
        let start = src[..elf_idx]
            .rfind("DriverDomainSpec {")
            .expect("spec literal opens before its elf_name");
        // Byte-sliced — non-ASCII spec comments shift the byte count,
        // keep slack well past the service block's last field.
        src[start..elf_idx + 2200].to_string()
    }

    /// `spawn_driver_domain` body text, flattened.
    fn spawn_body() -> String {
        flat(&between(
            &read_anchor(INIT_LOADER),
            "pub fn spawn_driver_domain",
            "driver domain spawned successfully",
        ))
    }

    // ── Spec entry ────────────────────────────────────────────────

    /// The vfs spec is the claims-free service-domain shape: an empty
    /// request list, no sync choreography, and the `vfs` service block
    /// staged through the audited slots — the same `DomainServiceSpec`
    /// shape 27.3 wired on the blk domain.
    #[test]
    fn vfs_spec_block_source_pin() {
        let block = flat(&vfs_spec_block());
        for token in [
            "elf_name:\"vfs_server.elf\"",
            "cnode_slot:240",
            "tcb_slot:241",
            "anchor_base:248",
            "stage_span:SlotSpan{base:600,limit:643,}",
            "grant_untyped:true",
            "requests:&[]",
            "sync:None",
            "service:Some(DomainServiceSpec{",
            "name:\"vfs\"",
            "endpoint_slot:242",
            "provider_tcb_slot:243",
            "client_endpoint_slot:244",
            "req_notif_slot:245",
            "rsp_notif_slot:246",
            "irq_notif_slot:247",
        ] {
            assert!(block.contains(token), "vfs spec block missing {token}");
        }
    }

    /// The table is now ten specs: six service carriers (blk +
    /// vfs + the G3 `assistant` pillar domain + the U.3 `console`
    /// domain + the U.6 `tmpfs` domain + the U.4 `shell` domain) and
    /// four explicit `service: None` opt-outs. The shell entry is
    /// last of the service carriers in spawn order — it is a pure
    /// client of console/vfs/assistant/tmpfs, which all spawn ahead
    /// of it — while vfs still runs after blk's claim legs so its
    /// `blk` lookup can resolve under the bounded-try contract.
    /// Re-aim (wave-a-c1): the bootcheck spec now sits last — the
    /// bootcheck semantic is "verify the result of boot", which is
    /// only true after the whole table ran; it is a `service: None`
    /// claims-free opt-out.
    #[test]
    fn driver_domains_table_shape_pin() {
        let table = driver_domains_table();
        // Re-aim (wave-a-c1): the bootcheck spec makes ten.
        assert_eq!(table.matches("elf_name:").count(), 10, "spec table size");
        assert_eq!(
            table.matches("requests:&[").count(),
            10,
            "every spec declares requests"
        );
        assert_eq!(
            table.matches("requests:&[]").count(),
            6,
            "six specs are claims-free (vfs + assistant + console + tmpfs + shell + bootcheck)" /* Re-aim (wave-a-c1) */
        );
        assert_eq!(
            table.matches("service:Some(").count(),
            6,
            "blk + vfs + assistant + console + tmpfs + shell carry service blocks"
        );
        assert_eq!(
            table.matches("service:None").count(),
            4,
            "vmm/tcg/e1000/bootcheck opt out explicitly" /* Re-aim (wave-a-c1) */
        );
        // Re-aim (wave-a-c1): bootcheck is the last table entry
        // (spawn-last — it verifies the result of boot); the shell
        // entry stays last among the service carriers, immediately
        // ahead of bootcheck.
        let bootcheck_idx = table
            .rfind("elf_name:\"bootcheck.elf\"")
            .expect("bootcheck entry in table");
        assert_eq!(
            bootcheck_idx,
            table.rfind("elf_name:").expect("an elf_name exists"),
            "bootcheck spec is the last table entry"
        );
        let shell_idx = table
            .rfind("elf_name:\"shell.elf\"")
            .expect("shell entry in table");
        assert!(
            shell_idx < bootcheck_idx,
            "shell spec still precedes bootcheck"
        );
        assert!(
            table.contains("requests:&[],sync:None,service:Some"),
            "the claims-free spec is the service carrier"
        );
    }

    // ── Zero-request acceptance ───────────────────────────────────

    /// The loader accepts `requests = &[]`: the inventory magic/version
    /// door is gated on non-empty requests so a claims-free spec carries
    /// no inventory dependency; both loops iterate `spec.requests` and
    /// therefore no-op; `device_count` derives from `spec.requests.len()`
    /// (→ 0). No claim window and no `Authority` cap can be minted.
    #[test]
    fn zero_request_acceptance_source_pin() {
        let spawn = spawn_body();
        // The inventory door is the only pre-object check gated on
        // requests — claims-free specs skip it entirely.
        assert!(spawn.contains(
            "if!spec.requests.is_empty()&&(inventory.magic!=INVENTORY_MAGIC||inventory.version!=INVENTORY_VERSION)"
        ), "inventory door must skip claims-free specs");
        // Both request consumers iterate the spec list — empty ⇒ no-op.
        assert_eq!(
            spawn
                .matches("for(i,req)inspec.requests.iter().enumerate()")
                .count(),
            2,
            "resolve loop + claim loop both iterate spec.requests"
        );
        // The bound-check still applies and admits empty.
        assert!(spawn.contains("spec.requests.len()>DDENV_MAX_DEVICES"));
        // device_count is the authored zero — not a literal override.
        assert!(spawn.contains("env.device_count=spec.requests.len()asu32"));
        // The claim loop is the only `device_claim(` call site.
        assert_eq!(
            spawn.matches("device_claim(").count(),
            1,
            "claims exist only inside the requests loop"
        );
    }

    /// The uniform RDI door: DDENV staging + child mapping run AFTER
    /// the claim loop and are NOT gated on `service`/`requests`/`sync` —
    /// a claims-free domain still reads its env page at
    /// `DDENV_MAP_VADDR` with `device_count == 0`. Behavioral half:
    /// `Ddenv::new()` already produces exactly that block.
    #[test]
    fn zero_entry_ddenv_uniform_door_pin() {
        let env = Ddenv::new();
        assert_eq!(env.magic, DDENV_MAGIC);
        assert_eq!(env.version, DDENV_VERSION);
        assert_eq!(env.device_count, 0, "zero-entry block for empty requests");
        assert_eq!(DDENV_MAX_DEVICES, 8, "entry capacity unchanged");
        // Source: the DDENV staging/mapping block is unconditional —
        // no spec-field gate between the claim loop's close and the
        // sync install.
        let ddenv_block = flat(&between(
            &read_anchor(INIT_LOADER),
            "// 7. DDENV page:",
            "// 7.5. Sync channel",
        ));
        assert!(
            !ddenv_block.contains("ifspec."),
            "DDENV door must be unconditional (no spec gate)"
        );
        assert_eq!(
            ddenv_block.matches("ifletSome").count(),
            1, /* Re-aim (spawn-runv): the one gate is the RUNV args
               stamp `ifletSome(a)=args{env.args=*a;}` — the
               write + map stay outside it */
            "DDENV door must not sit inside an Option gate"
        );
        assert!(
            ddenv_block.contains("ifletSome(a)=args{env.args=*a;}"),
            "RUNV args stamp shape drifted"
        );
        for token in [
            "core::ptr::write(SCRATCHas*mutDdenv,env)",
            "vspace_map_frame(stage,vspace_phys,DDENV_MAP_VADDR,0)",
        ] {
            assert!(ddenv_block.contains(token), "DDENV door missing {token}");
        }
        // Ordering: claim loop → DDENV → sync → service → start.
        let spawn = spawn_body();
        let claim_idx = spawn.find("//6.Claims").expect("claim loop marker");
        let ddenv_idx = spawn.find("//7.DDENV").expect("DDENV marker");
        let svc_idx = spawn
            .find("ifletSome(service)=&spec.service{")
            .expect("service mint gate");
        let start_idx = spawn.find("tcb_start(spec.tcb_slot)").expect("start");
        assert!(
            claim_idx < ddenv_idx && ddenv_idx < svc_idx && svc_idx < start_idx,
            "order: claims → DDENV → service mints → start"
        );
    }

    /// Claims-free ⇒ nothing else minted into the child: the only
    /// bootstrap mints into `spec.cnode_slot` are the Minimal-root pair
    /// (self CNode at child 0 unconditionally, bootstrap Untyped at
    /// child 1 under `grant_untyped`); every other mint site sits
    /// inside a `Some(_)` gate or the requests loop — the vfs child
    /// gets exactly {0, 1, DOMAIN_SERVICE_* 96..102}.
    #[test]
    fn vfs_child_footprint_pin() {
        // The DOMAIN_SERVICE_* band values — vfs lands in the same
        // contract slots as blk (96..102).
        assert_eq!(slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT, 96);
        assert_eq!(slot_layout::DOMAIN_SERVICE_SELF_ENDPOINT_SLOT, 97);
        assert_eq!(slot_layout::DOMAIN_SERVICE_PROVIDER_TCB_SLOT, 98);
        assert_eq!(slot_layout::DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT, 99);
        assert_eq!(slot_layout::DOMAIN_SERVICE_REQ_NOTIF_SLOT, 100);
        assert_eq!(slot_layout::DOMAIN_SERVICE_RSP_NOTIF_SLOT, 101);
        assert_eq!(slot_layout::DOMAIN_SERVICE_IRQ_NOTIF_SLOT, 102);
        let spawn = spawn_body();
        // The Minimal-root mints (self@0; untyped@1 under grant_untyped).
        assert!(spawn.contains("spec.cnode_slot,0,"));
        assert!(spawn.contains("spec.cnode_slot,1,"));
        // Claims mint only inside `device_claim`/corroborate (empty for
        // vfs). Sync mints only inside `ifletSome(sync)=spec.sync{`
        // (None for vfs). Service mints only inside the `Some(service)`
        // gate — and every child-dest there is a DOMAIN_SERVICE_* const.
        let svc_block = flat(&between(
            &read_anchor(INIT_LOADER),
            "if let Some(service) = &spec.service {",
            "// 8. Start.",
        ));
        assert_eq!(svc_block.matches("cnode_mint(").count(), 7);
        assert!(
            !svc_block.contains("spec.cnode_slot,0,") && !svc_block.contains("spec.cnode_slot,1,"),
            "service mints never write the bootstrap pair"
        );
    }

    /// A sync-less spec launches no choreography thread — the vfs
    /// domain spawns no `start_domain_choreo` side effects.
    #[test]
    fn sync_less_spec_spawns_no_choreo_pin() {
        let src = flat(&read_anchor(INIT_LOADER));
        let idx = src
            .find("pubfnstart_domain_choreo")
            .expect("choreo launcher exists");
        let head = &src[idx..idx + 400];
        assert!(
            head.contains("letSome(_sync)=spec.syncelse{return;}"),
            "choreo must early-return on a sync-less spec"
        );
    }

    /// The agent-profile path survives intact (DQ-28-3a): main gates
    /// the `spawn_agent` fallback on `spec_claims_elf("vfs_server.elf")`
    /// — a profile whose spec table drops the vfs entry keeps the
    /// mailbox transport. 28.5 removed the choreo's staged-ELF leg
    /// (the domain path carries no `VFS_STAGE` at all): an unclaimed
    /// ELF is spawned directly at boot.
    #[test]
    fn agent_profile_path_retained_source_pin() {
        let main = flat(&read_anchor(INIT_MAIN));
        assert!(main.contains("ifcrate::loader::spec_claims_elf(\"vfs_server.elf\")"));
        assert!(main.contains("AgentKind::VfsServer"));
        assert!(main.contains("spawn_agent("));
        let loader = flat(&read_anchor(INIT_LOADER));
        assert!(
            !loader.contains("VFS_STAGE"),
            "the choreo's staged-ELF leg is deleted (28.5)"
        );
        assert!(loader.contains("fnstart_domain_choreo"));
    }

    // ── Slot audit (init root) — complete, not sampled ────────────

    /// The vfs domain's init-root footprint — the 240-stride
    /// (240..250: pair + service tail + declared-unused anchor base)
    /// and the 600..641 real staging span — proven disjoint from every
    /// occupied init-root band (the r27_6 lesson: the table names ALL
    /// of them, not a sample).
    #[test]
    fn vfs_domain_init_root_band_audit() {
        // [lo, hi) ranges this spec owns in the init root CNode.
        let vfs_ranges: [(u64, u64); 2] = [(240, 250), (600, 643)];
        // Every occupied init-root band — the r26_8 + r27_3 audit
        // lists extended with the contract bands they sampled and the
        // ranges 27.x steps added since (complete table).
        // Re-aim (wave-a-c5): the REG_DOOMED_TCB 141 band left the
        // init root — the doomed-probe mints inside the bootcheck
        // domain's own cspace now.
        let occupied: [(u64, u64, &str); 49] = [
            (0, 51, "bootstrap/aux/echo/test contract band (0..50)"),
            (51, 55, "registry cptrs 51..54"),
            (60, 64, "P8 test band 60..63"),
            (68, 69, "shmem vspace 68"),
            (70, 71, "registry reply endpoint 70"),
            (80, 94, "P7 + keyboard band 80..93"),
            (95, 99, "shmem band 95..98"),
            (115 /* Re-aim (merge-corr-w8-dma-bind-widen): +1 SYS_* name — linux-init chain */, 116, "shmem notif pair 114/115"),
            (120, 133, "test-registry band 120..132"),
            (170, 174, "pager + P5 band 170..173"),
            (200, 233, "agent cnode/tcb pairs 200..231 + legacy provider 232"),
            (250, 252, "vmm_smoke domain pair"),
            (252, 260, "provision_zeroed_region store band 252..259"),
            (260, 262, "tcg_driver domain pair"),
            (270, 272, "virtio_blk domain pair"),
            (272, 278, "vblk domain-service staging 272..277"),
            (280, 282, "e1000 domain pair"),
            (282, 300, "e1000 staging band 282..299"),
            (300, 342, "agent endpoint/scratch band 300..341"),
            (342, 400, "virtio_blk staging band 342..399"),
            (400, 408, "vmm_smoke anchor window 400..407"),
            (408, 416, "tcg_driver anchor window 408..415"),
            (416, 420, "virtio_blk anchor window 416..419"),
            (445, 450, "e1000 anchor window 445..449"),
            (450, 460, "choreo slots 450..457 + VFS_READY_NOTIF 459 (458 pacer retired 28.5)"),
            (460, 465, "validate-time claim windows 460..464"),
            (465, 490, "tcg_driver staging band 465..489"),
            (490, 491, "AGENT_MEM_GRANT_SLOT 490"),
            (491, 496, "vfs mailbox 491..493 agent-profile transport (494/495 retired 28.5)"),
            (500, 600, "agent frame-staging floor (FRAME_ALLOC_START=500 + idx*1000 strides)"),
            (643, 652, "assistant domain stride 643..651 (G4: above vfs's real 600..642 stage span)"),
            (704, 832, "assistant staging band 704..831"),
            (3888, 3983 /* Re-aim (merge-w13-guest-oom union 2): 3972 -> 3970 -- fused-tip re-measure demand 82 */  /* Re-aim (w13-guest-oom /* Re-aim (merge-w13-guest-oom union): 3967 -> 3972 — union demand 84 (base 76 + 3 guest-oom + 5 self-ipi) */): 3954 -> 3967 — carrier demand 79 (prior: w9-native-halt-console +2) */, "vmm_smoke staging band 3888..3954 (41-ev relocation — demand 59 outgrew wedged 832..889; w4-bzimage-consumer +5 -> 64; w9-native-halt-console +2 -> 66)"), /* Re-aim (w14-vmm-stack): 3971 -> 3983 -- vmm stack 4->16 pages, demand 95 */
            (892, 897, "G7 grant-store CNode band 892..896 (96 MiB grant's overflow stores)"),
            (1000, 1040, "console objects CPTR_CON_* 1000..1039"),
            (1040, 1059, "G7 agent-mem pool extension 1040..1058"),
            (1065, 1113, "w13-guest-oom agent-mem pool extension 1065..1112 (U5-vintage pool territory, surveyed vacant since U11)"),
            (1200, 1240, "test-registry rodata staging 1200..1239"),
            (1300, 1340, "test-echo rodata staging 1300..1339"),
            (1340, 1425, "shell staging window 1340..1427 (U.20 relocation grown +10 at U.30, +3 at U.33, +1 at U.34 — demand's own edge 79, below the llm floor)"), // Re-aim (u34): demand 87 — supersedes the Re-aim (u33) 1418 cell
            (1500, 1600, "llm frame staging (idx-1 stride floor 1500)"),
            (2000, 2040, "shell objects CPTR_SHELL_* 2000..2039"),
            (2500, 2600, "vision frame staging (idx-2 stride floor 2500)"),
            (2820, 2900, "legacy virtio driver frames 2820.."),
            (3100, 3200, "P8 init-image frames 3100.."),
            (3500, 3536, "vfs-agent frames + llm worker TCB band 3500..3535"),
            (3600, 3640, "llm worker notif band 3600..3639"),
            (3700, 3800, "vm-pager init-image frames 3700.. (U.22 REVIVED transient leg: Phase-5 mints 3700..3768 via map_init_image_into_vspace, drives the exception-IPC roundtrip, revokes via revoke_init_image_frames pre-spawn; shell staging vacated U.20 → 1340..1405, grown to 1340..1427 at U.30, 1340..1427 at U.33)"),
            (3760, 3888, "spawn pool band territory 3760..3887 — 4×32 bands (U.11 relocation from the freed 1065..1129)"),
        ];
        for (lo, hi) in vfs_ranges {
            for (o_lo, o_hi, name) in occupied {
                assert!(
                    hi <= o_lo || lo >= o_hi,
                    "vfs range [{lo},{hi}) collides with {name} [{o_lo},{o_hi})"
                );
            }
        }
        // And every audited value appears exactly once in the spec
        // table (the numbers the audit ran on are the numbers declared).
        let table = driver_domains_table();
        for token in [
            "cnode_slot:240",
            "tcb_slot:241",
            "anchor_base:248",
            "stage_span:SlotSpan{base:600,limit:643,}",
            "endpoint_slot:242",
            "provider_tcb_slot:243",
            "client_endpoint_slot:244",
            "req_notif_slot:245",
            "rsp_notif_slot:246",
            "irq_notif_slot:247",
        ] {
            assert_eq!(
                table.matches(token).count(),
                1,
                "audited value must appear exactly once in the table: {token}"
            );
        }
    }

    /// The vfs child CNode footprint stays disjoint from every other
    /// occupied child-side band: the DOMAIN_SERVICE_* set it receives
    /// (96..102) clears the claim windows, sync pair, DMA-evidence
    /// slot, agent contract band, LLM windows, and broker slot that
    /// other consumers own (the shared-contract audit, per r27_3). And
    /// the spec itself declares no `base_slot` — no claim window lands
    /// in the vfs child at all.
    #[test]
    fn vfs_domain_child_band_audit() {
        let band: [u64; 7] = [96, 97, 98, 99, 100, 101, 102];
        let occupied: [(u64, u64, &str); 8] = [
            (0, 2, "domain bootstrap self CNode/Untyped"),
            (2, 11, "agent contract band (registry/scratch/EPs/provider)"),
            (
                32,
                43,
                "claim windows 32.. (vmm auth / tcg / e1000) + tcg extras 40..42",
            ),
            (
                64,
                71,
                "virtio_blk claim window 64..70 (P33 per-page IoMem)",
            ),
            (
                71,
                73,
                "virtio_blk sync pair 71/72 (relocated off the grown window)",
            ),
            (73, 74, "DOMAIN_DMA_EVIDENCE_SLOT 73"),
            (256, 289, "LLM windows 256..258 + 272..274 + 288"),
            (320, 321, "broker VirtioDevice slot"),
        ];
        for s in band {
            for (lo, hi, name) in occupied {
                assert!(
                    s < lo || s >= hi,
                    "DOMAIN_SERVICE slot {s} collides with {name} [{lo},{hi})"
                );
            }
        }
        let block = flat(&vfs_spec_block());
        assert!(
            !block.contains("base_slot:"),
            "claims-free spec declares no base_slot"
        );
    }
}
// Re-aim (u38): the sed lane's wave re-aimed this pin (stage-span/consume/ledger cells re-derived to merged truth).
