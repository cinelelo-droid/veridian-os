//! Track G4 (ai/g4-staging): the declared per-domain memory grant +
//! paged weight staging through the standard vfs fabric.
//!
//! R-AI-4 (charter binding): a `DRIVER_DOMAINS` spec may declare a
//! memory grant — `DriverDomainSpec.mem_grant: Option<DomainMemGrant>`
//! — which the loader validates fail-closed BEFORE any object exists
//! (`mem_grant_in_band`: page-aligned, non-zero, ≤ the ADR-0005 pool
//! AND ≤ the 4096-page store-CNode radix bound — the kernel caps
//! CNode retypes at 12 bits — inside the domain-VSpace grant band
//! below the DDENV page) and
//! then pre-provisions zeroed+RW per frame through
//! `provision_domain_grant` — the same 4 MiB-untyped pool fabric
//! `spawn_agent` draws from, but each frame cap is MOVED into a store
//! CNode init keeps (a revoked frame's mappings die with it — cap
//! retention is the ownership model; the agent path's `provision_`
//! `zeroed_region` now follows it too via the PROVISION_STORE band).
//! Exhaustion mid-provision revokes the store wholesale and refuses the
//! spawn through the normal `spawn_unwind` path.
//!
//! R-AI-5: the staging path is the standard fabric — the blob is an
//! ordinary file on the D1 image; the assistant reads it through the
//! vfs domain door (`D3_VFS_OPEN/READ/NEXT`, ≤2048-byte windows,
//! 8-byte pulls) into the grant, bound-checking every word before it
//! lands and refusing (`WGT_REFUSED`) any stream that would overrun —
//! and hands the contiguous staged range to `GgufFile::parse`
//! zero-copy. A bulk-map door would be a new ABI verb (rows 67–69 are
//! the reserved band) — an architect-seat amendment, deliberately not
//! taken.
//!
//! Pins below: the shared consts' values, the spec field shape +
//! validator, the provisioning order (validated pre-objects; mapped
//! after staging, before claims; unwound on failure), the assistant's
//! op order + bound check, the fabricated `model.gguf` on the D1 tool,
//! and the G4 TCG runner's composition.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::syscall_abi::{
        AGENT_MEM_POOL_BYTES, AGENT_MEM_SLOT_BYTES, ASSISTANT_WEIGHT_BASE, ASSISTANT_WEIGHT_BYTES,
    };

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_TYPES: &str = "libveridian/src/types.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const ASSISTANT_SRC: &str = "assistant/src/main.rs";
    const ASSISTANT_TOML: &str = "assistant/Cargo.toml";
    const D1_TOOL: &str = "tools/build_d1_disk.py";
    const G4_RUNNER: &str = "tools/run-g4-staging-tcg.sh";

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

    /// Each marker must appear at/after the previous one's end —
    /// panic names the missing one.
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

    // ── Shared contract ─────────────────────────────────────────────

    /// The grant contract consts exist in the shared ABI with the
    /// pinned values: the weight-payload band convention `0x6000…`, the
    /// G8 restored declared budget (96 MiB — the hugepage ruling
    /// landed: 1 CDT node per 2 MiB → 48 frame nodes + stores, where
    /// the 4 KiB-granularity grant died verbatim at page 1783 under a
    /// 2048-node CDT), and the pool arithmetic (72 untyped slots ×
    /// 4 MiB — Re-aim w13-guest-oom: 24 -> 72).
    #[test]
    fn shared_contract_consts() {
        assert_eq!(ASSISTANT_WEIGHT_BASE, 0x6000_0000_0000);
        assert_eq!(ASSISTANT_WEIGHT_BYTES, 96 * 1024 * 1024);
        assert_eq!(AGENT_MEM_SLOT_BYTES, 4 * 1024 * 1024);
        // Re-aim (w13-guest-oom): the pool grew to carry the vmm
        // carrier's guest-RAM floor — the declared grant is unchanged.
        assert_eq!(AGENT_MEM_POOL_BYTES, 288 * 1024 * 1024);
        // The declared budget fits inside the pool it draws from —
        // w13-guest-oom made it a proper subset (96 of 288 MiB).
        assert!(ASSISTANT_WEIGHT_BYTES <= AGENT_MEM_POOL_BYTES);
        assert_eq!(ASSISTANT_WEIGHT_BASE % 4096, 0);
        assert_eq!(ASSISTANT_WEIGHT_BYTES % 4096, 0);
        // The ruled grant is hugepage-aligned — every span inside it
        // can mint the 2 MiB shape.
        assert_eq!(ASSISTANT_WEIGHT_BASE % (2 * 1024 * 1024), 0);
        assert_eq!(ASSISTANT_WEIGHT_BYTES % (2 * 1024 * 1024), 0);

        let src = flat(&read_anchor(SHARED_ABI));
        for token in [
            "pubconstASSISTANT_WEIGHT_BASE:u64=0x6000_0000_0000",
            "pubconstASSISTANT_WEIGHT_BYTES:u64=96*1024*1024",
            "pubconstAGENT_MEM_SLOT_BYTES:u64=4*1024*1024",
            "AGENT_MEM_SLOT_BYTES*AGENT_MEM_UNTYPED_SLOTS.len()asu64",
            "pubconstFRAME_2M_SIZE_BITS:u8=21",
        ] {
            assert!(src.contains(token), "syscall_abi missing {token}");
        }
        // The domain reaches them through the libveridian::types
        // re-export — the same door AGENT_HEAP_BASE takes.
        let types = flat(&read_anchor(LIBVERIDIAN_TYPES));
        for token in ["ASSISTANT_WEIGHT_BASE", "ASSISTANT_WEIGHT_BYTES"] {
            assert!(types.contains(token), "types re-export missing {token}");
        }
    }

    // ── Loader: declaration + fail-closed validation + provisioning ──

    /// `DriverDomainSpec` carries the optional grant field; the
    /// validator is the fail-closed audit of the band.
    #[test]
    fn spec_field_and_validator_shape() {
        let src = flat(&read_anchor(INIT_LOADER));
        let spec = between(&src, "pubstructDriverDomainSpec{", "}");
        assert!(
            spec.contains("pubmem_grant:Option<DomainMemGrant>"),
            "DriverDomainSpec.mem_grant is the declared budget field"
        );
        let grant = between(&src, "pubstructDomainMemGrant{", "}");
        assert!(grant.contains("pubbase:u64"), "DomainMemGrant.base");
        assert!(grant.contains("pubbytes:u64"), "DomainMemGrant.bytes");
        // The validator's full guard set — alignment, nonzero, pool
        // bound, band bound with wraparound safety.
        let body = between(
            &src,
            "fnmem_grant_in_band(grant:&DomainMemGrant)->bool{",
            "}",
        );
        for token in [
            "grant.base%4096==0",
            "grant.base>=GRANT_WINDOW_BASE",
            "grant.bytes%4096==0",
            "grant.bytes!=0",
            "grant.bytes<=AGENT_MEM_POOL_BYTES",
            "grant.bytes/4096<=GRANT_MAX_PAGES",
            "checked_add(grant.bytes)",
            "end<=DDENV_MAP_VADDR",
        ] {
            assert!(body.contains(token), "mem_grant_in_band missing {token}");
        }
    }

    /// The budget lattice — mirrors `mem_grant_in_band` (r29_5 mirror
    /// idiom): under-budget ok, boundary-exact ok, over-budget and
    /// out-of-band refused.
    #[test]
    fn budget_lattice() {
        fn in_band(base: u64, bytes: u64) -> bool {
            base % 4096 == 0
                && base >= 0x6000_0000_0000
                && bytes % 4096 == 0
                && bytes != 0
                && bytes <= AGENT_MEM_POOL_BYTES
                // 24576 parked-cap slots (six radix-12 store CNodes) =
                // 96 MiB — the pool's whole capacity.
                && bytes / 4096 <= 24576
                && base
                    .checked_add(bytes)
                    .is_some_and(|end| end <= 0x0000_7FFF_FD00_0000)
        }
        // The declared grant is inside the band.
        assert!(in_band(ASSISTANT_WEIGHT_BASE, ASSISTANT_WEIGHT_BYTES));
        // Under-budget declarations stay legal; the old 16 MiB bound
        // is now well inside the lattice.
        assert!(in_band(ASSISTANT_WEIGHT_BASE, 4096));
        assert!(in_band(ASSISTANT_WEIGHT_BASE, 4096 * 4096));
        // G8: the declared-weight-boundary declaration IS legal — the
        // grant is exactly the assistant's 96 MiB profile weight, and the
        // hugepage ruling makes its CDT footprint affordable (48 frame
        // nodes + stores). Re-aim (w13-guest-oom): the 72-slot pool
        // (288 MiB) outgrew the 24576-page store bound, so the pool
        // total is no longer the legal edge -- GRANT_MAX_PAGES is.
        assert!(in_band(ASSISTANT_WEIGHT_BASE, ASSISTANT_WEIGHT_BYTES));
        assert!(in_band(ASSISTANT_WEIGHT_BASE, 24576 * 4096));
        // Over the store capacity (24577 pages), at the pool total
        // (288 MiB > 96 MiB store cap), or past the pool total refuses --
        // the store bound fails closed first.
        assert!(!in_band(ASSISTANT_WEIGHT_BASE, 24577 * 4096));
        assert!(!in_band(ASSISTANT_WEIGHT_BASE, AGENT_MEM_POOL_BYTES));
        assert!(!in_band(ASSISTANT_WEIGHT_BASE, AGENT_MEM_POOL_BYTES + 4096));
        // Misaligned, zero, out-of-band, and DDENV-colliding windows
        // refuse.
        assert!(!in_band(ASSISTANT_WEIGHT_BASE + 512, 4096));
        assert!(!in_band(ASSISTANT_WEIGHT_BASE, 0));
        assert!(!in_band(0x5000_0000_0000, 4096)); // agent heap band
        assert!(!in_band(0x0000_7FFF_FD00_0000, 4096)); // the DDENV page
        assert!(!in_band(u64::MAX - 4095, 8192)); // wraparound
    }

    /// Ordering: the band check runs BEFORE the first object exists
    /// (fail-fast, zero side effects) and the provision lands after
    /// ELF/stack staging and BEFORE the claim loop — with the normal
    /// `spawn_unwind` arm when the pool can't cover it.
    #[test]
    fn spawn_ordering_fail_closed() {
        let body = flat(&between(
            &read_anchor(INIT_LOADER),
            "pub fn spawn_driver_domain",
            "driver domain spawned successfully",
        ));
        let denied = body
            .find("domainmemorygrantoutofband;spawndenied")
            .expect("band refusal marker");
        let first_object = body
            .find("retype_tcb_from(spec.untyped_source,spec.tcb_slot)") // Re-aim (w2-choreo-pool-headroom): retype source is the spec pool
            .expect("TCB retype is the first object");
        assert!(
            denied < first_object,
            "grant validation precedes the first object — no partial spawn"
        );
        assert!(
            body.contains("provision_domain_grant(vspace_phys,grant.base,grant.bytes)"),
            "grant provisions through the dedicated domain path"
        );
        let grant_provision = body
            .find("provision_domain_grant(vspace_phys,grant.base")
            .expect("provision call");
        let stack_fail = body
            .rfind("failedstackmapping")
            .expect("stack staging precedes the grant");
        let claims = body
            .find("letmutenv=Ddenv::new()")
            .expect("claim loop start");
        assert!(
            stack_fail < grant_provision && grant_provision < claims,
            "grant provisions after staging, before claims"
        );
        assert!(
            body.contains("memorygrantprovisioningfailed;spawndenied"),
            "pool exhaustion refuses"
        );
        assert!(
            body.contains("memorygrantprovisionedbytes="),
            "the provisioned-grant serial marker the runner pins"
        );
        // Slot discipline: the assistant band sits at 643+ because
        // vfs's real staging demand (38 ELF pages + 4 stack) runs to
        // 641 — two past its declared 600..639 window; the assistant's
        // band moved above the real span rather than into it.
        let table = flat(&between(
            &read_anchor(INIT_LOADER),
            "elf_name: \"assistant.elf\"",
            "mem_grant: Some",
        ));
        for token in ["cnode_slot:643", "tcb_slot:644", "anchor_base:651"] {
            assert!(table.contains(token), "assistant band token {token}");
        }
        // The provision loop itself: caps parked into the OBJECT's
        // own store CNode (GRANT_STORE_CNODE_SLOTS[parked/4096] — never
        // revoked mid-stream), every store revoked wholesale on any leg
        // of the per-frame path failing. G8: the hugepage leg is probed
        // per aligned span BEFORE the 4 KiB fallback, and the journal
        // line records the CDT delta (grant_pages + nodes + split).
        // NB: 24576 parked-cap slots (six radix-12 stores) stays the
        // honest bound — the store index counts minted OBJECTS, and a
        // fully-huge grant parks 48 frames (the all-4 KiB worst case
        // covers the pool-fraction tail).
        let prov = flat(&between(
            &read_anchor(INIT_LOADER),
            "fn provision_domain_grant",
            "/// Revoke the first `upto` grant stores",
        ));
        assert_in_order(
            &prov,
            &[
                "whilep<pages{",
                "retype_cnode_into(store_slot,GRANT_STORE_RADIX_BITS)",
                "page_vaddr%GRANT_HUGE_BYTES==0",
                "grant_mint_huge(AGENT_MEM_GRANT_SLOT)",
                "retype_frame_4k_from_into(",
                "vspace_map_frame(",
                "cnode_move(AGENT_MEM_GRANT_SLOT,store_slot,in_store)",
                "print(\"[loader]grant_pages=\")",
                "print(\"nodes=\")",
            ],
        );
        // G-corr (M-G-3): every per-frame failure arm unwinds through
        // `revoke_grant` — the stores parked so far AND the in-flight
        // cap in AGENT_MEM_GRANT_SLOT (a parked cap left behind wedges
        // every later mint into the slot).
        assert_eq!(
            prov.matches("revoke_grant(store_idx").count(),
            6,
            "every per-frame failure arm unwinds the stores parked so far"
        );
        // The stores themselves are pinned: slot 498 (≤16 MiB legacy
        // role) + the overflow band 892..896 (the r28_1 free run).
        let src = flat(&read_anchor(INIT_LOADER));
        for token in [
            "constGRANT_STORE_CNODE_SLOTS:[u64;6]=[498,892,893,894,895,896];",
            "GRANT_STORE_CNODE_SLOTS.len()asu64*(1<<GRANT_STORE_RADIX_BITS)",
            "fnrevoke_grant_stores(upto:usize)",
            "cnode_revoke(slot)",
        ] {
            assert!(src.contains(token), "grant-store lattice missing {token}");
        }
        // The slot revoke lives only inside the `revoke_grant` helper
        // (below the between-range) — never inline on a per-page arm.
        assert!(
            !prov.contains("cnode_revoke(AGENT_MEM_GRANT_SLOT)"),
            "no inline per-page revoke — the shared unwind owns it"
        );
    }

    /// The table is now ten specs (U.3's console + U.4's shell +
    /// U.6's tmpfs joined); exactly one declares a grant (the
    /// assistant, valued by the shared consts — never a literal).
    #[test]
    fn table_grant_declarations() {
        let table = flat(&between(
            &read_anchor(INIT_LOADER),
            "pub static DRIVER_DOMAINS:",
            "P26-R8: does a `DRIVER_DOMAINS` spec claim",
        ));
        // Re-aim (wave-a-c1): the bootcheck spec makes ten.
        assert_eq!(table.matches("elf_name:").count(), 10, "ten-spec table");
        // Re-aim (wave-a-c1): bootcheck declares no grant either.
        assert_eq!(
            table.matches("mem_grant:None").count(),
            9,
            "nine specs carry no declared grant"
        );
        assert_eq!(
            table.matches("mem_grant:Some(").count(),
            1,
            "one spec declares a grant"
        );
        assert!(
            table.contains(
                "mem_grant:Some(DomainMemGrant{base:ASSISTANT_WEIGHT_BASE,bytes:ASSISTANT_WEIGHT_BYTES,})"
            ),
            "the assistant's grant is declared via the shared consts"
        );
    }

    // ── Domain leg: the vfs-fabric staging + bound check ────────────

    /// The assistant stages through the standard door: OP_LOOKUP →
    /// HELLO → OPEN → windowed READ + NEXT pulls → CLOSE → the
    /// zero-copy GgufFile::parse on the staged range. The bound check
    /// precedes every write and names the refusal.
    #[test]
    fn staging_leg_wire_shape() {
        let src = read_anchor(ASSISTANT_SRC);
        let leg = flat(&between(&src, "fn stage_weights()", "fn call_words("));
        // The leg runs before the provider thread starts — it needs no
        // engine machinery and its markers must land even if a later
        // leg is raced.
        let entry = flat(&between(
            &src,
            "extern \"C\" fn rust_entry()",
            "fn register_assistant()",
        ));
        assert_in_order(
            &entry,
            &[
                "stage_weights()",
                "tcb_create(DOMAIN_SERVICE_PROVIDER_TCB_SLOT",
            ],
        );
        assert_in_order(
            &leg,
            &[
                "OP_LOOKUP",
                "D3_VFS_HELLO",
                "D3_VFS_OPEN",
                "ServiceName::from_str(WGT_FILE)",
                // a-g1-corr: the over-budget verdict is the upfront
                // ceil8(stage_target) > cap — the same verdict the
                // per-word off+8>cap bound produced, now before the
                // pull; G16 re-scoped it to the staged span so a
                // weights-stream stage (header-only) still honors the
                // declared cap. The default profile's stage_target is
                // file_len verbatim.
                "(stage_targetasusize).div_ceil(8).saturating_mul(8)>cap",
                "WGT_REFUSEDreason=over-budget",
                "D3_VFS_READ",
                "D3_OP_NEXT",
                "D3_VFS_CLOSE",
                "GgufFile::parse",
            ],
        );
        // The refuse arm bound-checks BEFORE the store and abandons the
        // stream — close + report, never a partial parse.
        let chk = leg
            .find("saturating_mul(8)>cap")
            .expect("bound check present");
        let store = leg
            .find("(base+off+i*8)as*mutu64")
            .expect("the staged write");
        assert!(chk < store, "the bound check precedes the store");
        // Declared-budget and band consts come from the shared contract —
        // the domain never redeclares them.
        for marker in [
            "ASSISTANT_WEIGHT_BASE",
            "ASSISTANT_WEIGHT_BYTES",
            "WGT_GRANTbase=",
            "WGT_SKIPreason=vfs-absent",
            "WGT_STAGEDbytes=",
            "WGT_MODEL_OKbytes=",
        ] {
            assert!(leg.contains(marker), "staging leg missing {marker}");
        }
        // Both ends of the grant are probe-written before any traffic —
        // a short or absent grant fails visibly.
        assert!(
            leg.contains("base+cap-8"),
            "the grant's last page is probed, not just its first"
        );
    }

    /// The model reader surface is reached by dependency, not
    /// copy-paste — the assistant links `assistant-model` and parses
    /// the staged bytes directly.
    #[test]
    fn engine_surface_linkage() {
        let toml = flat(&read_anchor(ASSISTANT_TOML));
        assert!(
            toml.contains("assistant-model={path='../assist_engine/model'"),
            "assistant depends on assistant-model (linked, unmodified)"
        );
    }

    // ── Tooling: the fabricated blob + the TCG runner ────────────────

    /// `build_d1_disk.py` can emit `model.gguf` behind an opt-in flag —
    /// a real GGUF v3 stub (magic, version, one STRING metadata key)
    /// sized to span two vfs read windows; the default image is
    /// byte-identical to every other lane's.
    #[test]
    fn d1_tool_model_blob() {
        let src = flat(&read_anchor(D1_TOOL));
        for token in [
            "--with-model",
            "model.gguf",
            "0x46554747", // "GGUF"
            "general.name",
            "g4stub",
            "tensor_count", // declared 0 — stub parses, carries no data
        ] {
            assert!(src.contains(token), "build_d1_disk missing {token}");
        }
    }

    /// The G4 runner composes the leg: the real vfs_server (not the
    /// blk-conf client), the assistant ELF, the `--with-model` disk,
    /// choreo suppression (the driver parks at VFS_UP — the assistant
    /// is the sole requester on the single-requester door), the
    /// milestone triple, and the pinned WGT marker chain.
    #[test]
    fn g4_runner_composition() {
        let src = flat(&read_anchor(G4_RUNNER));
        for token in [
            "run-g4-staging-tcg.sh",
            "init_features=\"blk-conf-profile\"",
            "r02b-i1-logical-topology,pci-program,iommu-program-confirm",
            "-pvfs_server",
            "-passistant",
            "assistant.elf",
            "vfs_server.elf",
            "--with-model",
            "model.gguf",
            "WGT_GRANT",
            "WGT_STAGEDbytes=2560",
            "WGT_MODEL_OK",
            "svcchoreosuppressed",
        ] {
            assert!(src.contains(token), "G4 runner missing {token}");
        }
        // It must NOT stage the conformance client in vfs's place.
        assert!(
            !src.contains("blk-conf-tcg-client"),
            "the real vfs_server is staged, not the conf client"
        );
    }
}
