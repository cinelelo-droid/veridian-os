//! corr-w25-syscall-boundary: production heal for the w25-audit-syscall-
//! boundary2 OPEN findings F-SB2-1 (M), F-SB2-4 (n) and F-SB2-3 (n), all
//! confined to `kernel/src/syscall/abi.rs`. F-SB2-2 stays OPEN for its own
//! corrective phase -- this lane never touched SYS_IRQ_ACK.
//!
//! Healed literals asserted here (comment-stripped production text):
//!   F-SB2-1: the reap's `same_entry` evict predicate now carries
//!     `entry.msi == bound.msi` (the class2-r3 drain comparator) AND a
//!     generational handler leg over the Option-mapped
//!     `(cdt_node, cdt_gen)` edge tuple -- `Capability` has no
//!     `PartialEq`, so a whole-capability `==` could never compile.
//!   F-SB2-4: both caller sites (`unbind_irq_lines_for_claim`,
//!     `reap_dead_bound_interrupts`) now gate `MSI_VECTORS.free` on the
//!     `release_msi_route` verdict -- `false` covers owner-mismatch AND
//!     unprogram/IEC-failure, and neither frees a vector that is not
//!     ours to recycle. Same gate as `drain_orphaned_msi_routes`.
//!   F-SB2-3: every `ORPHANED_MSI_ROUTES` doc site now names the real
//!     producer (the thread-side evict sweep); no ISR-producer claim,
//!     and the drain's verdict text names BOTH false cases.
//!

use crate::source_pins::{read_anchor, repo_root};

/// Frozen window head for `corr_scope_confined_to_abi_and_records`:
/// the literal SHA of the commit carrying this lane's production +
/// regression + docs delta. Set by the follow-up records commit --
/// never `HEAD`, so foreign integration rows merged on top stay
/// outside the asserted window.
const CONTENT_HEAD_PENDING: &str = "PENDING_CONTENT_HEAD";
const CONTENT_HEAD: &str = "1f887d4b918ff448a46f6d1f892352cdba078799";

/// `//` line comments stripped -- prose can never satisfy a needle.
fn strip_line_comments(body: &str) -> String {
    body.lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Body of one fn: name-anchored start, brace-matched end.
fn scope_of(src: &str, marker: &str) -> String {
    let start = src
        .find(marker)
        .unwrap_or_else(|| panic!("{marker} drifted"));
    let rest = &src[start..];
    let mut depth = 0i32;
    let mut end = rest.len();
    for (i, c) in rest.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = i + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    rest[..end].to_string()
}

/// Every `MSI_VECTORS.lock().free(...)` line inside a scope sits inside
/// a verdict-gated `if released {` block -- locate each free and check
/// its nearest enclosing `if`.
fn frees_verdict_gated(stripped_scope: &str) -> bool {
    let mut idx = 0usize;
    let mut found = false;
    while let Some(off) = stripped_scope[idx..].find("MSI_VECTORS.lock().free") {
        found = true;
        let pos = idx + off;
        // The gate is the nearest `if released {`/`if crate::iommu::
        // release_msi_route(&route) {` before the free with no `}`
        // closing it in between: walk backwards brace-counting.
        let before = &stripped_scope[..pos];
        let mut depth = 0i32;
        let mut gated = false;
        for line in before.lines().rev() {
            depth += line.matches('}').count() as i32;
            depth -= line.matches('{').count() as i32;
            let t = line.trim();
            if depth < 0 {
                if t.starts_with("if released")
                    || t.starts_with("if crate::iommu::release_msi_route")
                {
                    gated = true;
                }
                break;
            }
        }
        if !gated {
            return false;
        }
        idx = pos + 1;
    }
    found
}

#[test]
fn sb2_1_reap_predicate_carries_route_and_handler_edge() {
    let abi = read_anchor("kernel/src/syscall/abi.rs");
    let scope = scope_of(&abi, "pub fn reap_dead_bound_interrupts");
    let s = strip_line_comments(&scope);
    assert!(
        s.contains("entry.msi == bound.msi"),
        "reap same_entry lost the route comparator (F-SB2-1 regressed)"
    );
    assert!(
        s.contains("handler") && s.contains("(h.cdt_node, h.cdt_gen)"),
        "reap same_entry lost the generational handler edge tuple"
    );
    // The notification legs stay: irq + notification cdt pair are the
    // primary discriminator; msi + handler are the ABA closers.
    assert!(
        s.contains("entry.notification.cdt_node == bound.notification.cdt_node")
            && s.contains("entry.notification.cdt_gen == bound.notification.cdt_gen"),
        "reap same_entry lost the notification edge legs"
    );
}

#[test]
fn sb2_4_vector_frees_verdict_gated_both_sites() {
    let abi = read_anchor("kernel/src/syscall/abi.rs");
    for marker in [
        "fn unbind_irq_lines_for_claim",
        "pub fn reap_dead_bound_interrupts",
    ] {
        let scope = scope_of(&abi, marker);
        let s = strip_line_comments(&scope);
        assert!(
            !s.contains("let _released"),
            "{marker} still discards the release verdict (F-SB2-4 regressed)"
        );
        assert!(
            frees_verdict_gated(&s),
            "{marker} frees a vector without gating on the release verdict"
        );
    }
    // The drain's gate stays the sibling shape.
    let drain = scope_of(&abi, "pub fn drain_orphaned_msi_routes");
    let d = strip_line_comments(&drain);
    assert!(
        d.contains("if crate::iommu::release_msi_route(&route) {"),
        "drain's verdict-gated free shape drifted"
    );
}

#[test]
fn sb2_3_orphan_docs_name_real_producer_and_verdict() {
    let abi = read_anchor("kernel/src/syscall/abi.rs");
    let region = {
        let start = abi
            .find("class2-r2 (R-CLASS2-CORR-1-2): routes the thread-side evict sweep")
            .expect("orphan-queue doc header drifted");
        let end = abi
            .find("pub fn drain_orphaned_msi_routes")
            .expect("drain decl drifted");
        &abi[start..end]
    };
    for stale in [
        "ISR pushes to this queue bare",
        "the ISR sweep hands it here",
        "the ISR push stays leaf",
        "a same-CPU ISR can never spin against",
    ] {
        assert!(
            !region.contains(stale),
            "stale ISR-producer claim still in ORPHANED_MSI_ROUTES docs"
        );
    }
    assert!(
        region.contains("thread-side evict sweep"),
        "orphan-queue docs no longer name the real producer"
    );
    // The drain verdict text names BOTH false cases now.
    assert!(
        region.contains("owner tag no longer")
            && region.contains("matches")
            && region.contains("IEC-failure"),
        "drain verdict doc lost a false case"
    );
}

#[test]
fn corr_scope_confined_to_abi_and_records() {
    // The lane's own delta is measured over a FROZEN window:
    // bed02437b (the merged integration tip this branch sat on:
    // 4128429c8 + records-only #845) .. CONTENT_HEAD, the literal SHA
    // of the commit carrying this lane's production + regression +
    // docs. Pinning the head SHA (not `HEAD`) keeps the window stable
    // after the integrator merges foreign rows on top -- those land
    // past CONTENT_HEAD and cannot trip the allowlist.
    assert_ne!(
        CONTENT_HEAD, CONTENT_HEAD_PENDING,
        "CONTENT_HEAD still pending: the records commit must pin the \
         literal SHA of the content commit"
    );
    let range = format!("bed02437b5272121e0bd2ccb6c01b7ca654ed47a..{CONTENT_HEAD}");
    let out = std::process::Command::new("git")
        .args(["diff", "--name-only", &range])
        .current_dir(repo_root())
        .output()
        .expect("git diff failed");
    assert!(
        out.status.success(),
        "git diff {range} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    let allowed = [
        "kernel/src/syscall/abi.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_syscall_boundary.rs",
        "kernel/tests/r01a-host/src/lib.rs",
        "TRACK-U-NATIVE-USERLAND.md",
        ".gitignore",
        "docs/tracku/CORR_W25_SYSCALL_BOUNDARY.md",
    ];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let ok = allowed.contains(&line)
            || line.starts_with("kernel/logs/corr-w25-syscall-boundary/")
            || line.starts_with("kernel/logs/solo-integration/corr-syscall-boundary");
        assert!(ok, "scope escape: {line} not in the declared window");
    }
}

// -- F-SB2-4 behavioral regression -------------------------------
//
// The four lexical pins above pin the SHAPE of the heal; these four
// drive the real callers end-to-end on the host suite:
//   * `unbind_irq_lines_for_claim` -- release runs post-sweep, off the
//     registry hold;
//   * `reap_dead_bound_interrupts` -- release runs inside the
//     `BOUND_INTERRUPTS` hold.
// For each: a valid minted route (release `true`) must return the
// band vector to the global allocator; an owner-tag mismatch on the
// band slot (release `false` -- the contractual proxy for the false
// verdict; no dynamic-IEC claim is made on host) must leave the
// vector allocated. The allocator is the real `MSI_VECTORS`
// (`msi_vector_allocated_count`/`is_allocated` before and after),
// and the fixture resets the surfaces it touches (ownership, claim
// tree, registry, orphan queue, MSI vector pool, CDT, iommu manager,
// door MCFG) under `HARNESS_TEST_LOCK`; `BOOT_INFO` is re-seeded by
// the next fixture rather than restored (declared on `MsiFixture`).
// INTx bindings carry `msi == None` and take the
// IOAPIC leg -- untouched by this heal, asserted by the evicted-lines
// shape staying irq-valued.
#[cfg(test)]
mod behavior {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::iommu::{IommuBackendKind, IommuUnit};
    use crate::mm::address::PhysAddr;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, IommuIrState, PciMsiCapabilityEvidence, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::syscall::{
        msi_vector_allocated_count, msi_vector_is_allocated, BOUND_INTERRUPTS, MSI_VECTOR_BASE,
        MSI_VECTOR_TOP,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const MSI_BDF: (u8, u8, u8) = (0, 5, 0);
    const BASE_SLOT: u64 = 10;
    const NOTIF_SLOT: u64 = 40;
    const OUT_SLOT: u64 = 44;
    const ANCHOR_SLOT: u64 = 60;
    const TARGET_CPTR: u64 = 70;
    /// Any ECAM base: the host shadow answers `u32::MAX` for every
    /// unmapped dword, so the bind's declared-vector gate sees a wide
    /// `msi/msix` count and `table_index` passes.
    const ECAM_BASE: u64 = 0xE000_0000;

    fn pci_bdf((bus, device, function): (u8, u8, u8)) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("pci bdf")
    }

    fn kernel_bdf((bus, device, function): (u8, u8, u8)) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    fn dev(bdf: (u8, u8, u8)) -> DeviceId {
        DeviceId::Pci(pci_bdf(bdf))
    }

    fn claim_target(bdf: (u8, u8, u8)) -> u64 {
        ((bdf.0 as u64) << 16) | ((bdf.1 as u64) << 11) | ((bdf.2 as u64) << 8)
    }

    const MSI_EVIDENCE: PciMsiCapabilityEvidence = PciMsiCapabilityEvidence {
        msi_offset: Some(0x50),
        msix_offset: Some(0xB0),
        list_malformed: false,
    };

    fn msi_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                dev(MSI_BDF),
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsiX {
                    bdf: pci_bdf(MSI_BDF),
                    table_entry: 0,
                },
            )
            .try_with_msi_capability(MSI_EVIDENCE)
            .unwrap(),
        )
        .unwrap();
        Box::leak(Box::new(tree))
    }

    /// A covering Intel unit -- `irte_band` window `[base, entries)`.
    fn install_covering_unit(band_base: u32, band_entries: u32) {
        crate::iommu::test_reset_iommu_manager();
        let mut unit = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, false);
        unit.add_scope_device(kernel_bdf(MSI_BDF));
        unit.ir = IommuIrState::enabled(&[0x28, 0x30, 0x38, 0x40]).expect("ir state");
        unit.tables.intel_ir = Some(crate::iommu::tables::IntelIrTable {
            base: PhysAddr::new(0xDEAD_0000),
            size_sel: 7,
        });
        unit.irte_band = crate::iommu::intel_ir::IrteBand::new(band_base, band_entries);
        crate::iommu::test_install_iommu_unit(unit);
    }

    /// The bind's declared-vector-count gate reads the function's MSI/
    /// MSI-X caps through the door -- install a covering MCFG entry so
    /// the host shadow's `u32::MAX` dword yields a wide declared
    /// count (fixture-wide limit; the real gate is production code).
    fn install_door_mcfg() {
        let mut entries = heapless::Vec::new();
        entries
            .push(crate::acpi::mcfg::McfgEntry {
                base_address: ECAM_BASE,
                segment_group: 0,
                start_bus: 0,
                end_bus: 0xff,
            })
            .expect("one mcfg entry");
        crate::pci::ecam::install_door_mcfg(&crate::acpi::mcfg::McfgTable { entries });
    }

    /// Resets the surfaces this pin touches, on entry and exit:
    /// ownership, claim device tree, registry, orphan queue, the real
    /// MSI vector pool, CDT, iommu manager, and the door MCFG.
    /// Honest limit: `BOOT_INFO` is re-seeded per `claim_space` and
    /// left installed on drop (the sibling harness convention -- no
    /// pre-existing value exists to restore under this suite).
    struct MsiFixture;
    impl MsiFixture {
        fn setup() -> Self {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = Some(msi_tree());
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            crate::syscall::ORPHANED_MSI_ROUTES.lock().clear();
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            CDT.lock().init(2048);
            install_door_mcfg();
            MsiFixture
        }
    }
    impl Drop for MsiFixture {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            crate::syscall::ORPHANED_MSI_ROUTES.lock().clear();
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            crate::pci::ecam::reset_door_mcfg();
            CDT.lock().init(2048);
        }
    }

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    fn claim_space() -> (Box<CapabilitySpace>, u64, Capability, u64) {
        setup_usable_ram();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(8).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        let target = space.test_create_cnode(8).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile");
        space
            .test_insert_cap(
                root,
                TARGET_CPTR as usize,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target cap in caller root");
        (space, root, caller_cap, target)
    }
    /// Mint a live claim + notification + real MSI binding through
    /// `interrupt_msi_bind` against the already-installed covering
    /// unit; returns
    /// `(claim_gen, outcome)` with the binding registered in
    /// `BOUND_INTERRUPTS`. `notif_slot`/`out_slot` pick the target
    /// CNode slots so a second binding can coexist on the same claim.
    fn minted_binding(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        target: u64,
        claim_gen: Option<u32>,
        notif_slot: u64,
        out_slot: u64,
        table_index: u64,
    ) -> (u32, crate::cap::space::MsiBindOutcome) {
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        let claim_gen = match claim_gen {
            Some(generation) => generation,
            None => {
                let generation = space
                    .device_claim(
                        caller_cap,
                        claim_target(MSI_BDF),
                        TARGET_CPTR,
                        BASE_SLOT,
                        0,
                        ANCHOR_SLOT,
                    )
                    .expect("claim succeeds");
                assert_eq!(
                    ownership::claim_state(&dev(MSI_BDF)),
                    Some(ClaimRecordState::Live),
                    "claim must publish a live record"
                );
                generation
            }
        };
        space
            .test_create_notification(target, notif_slot as usize)
            .expect("notification install");
        let outcome = space
            .interrupt_msi_bind(
                target_handle,
                BASE_SLOT,
                table_index,
                notif_slot,
                0xABCD,
                out_slot,
            )
            .expect("bind mints");
        (claim_gen, outcome)
    }

    /// The `MsiRoute` a registered binding carries (irq == vector for
    /// MSI binds) -- read straight out of `BOUND_INTERRUPTS`.
    fn route_of(vector: u16) -> crate::syscall::MsiRoute {
        BOUND_INTERRUPTS
            .lock()
            .iter()
            .filter_map(|entry| entry.as_ref())
            .find(|bound| bound.irq == vector)
            .and_then(|bound| bound.msi)
            .expect("binding registered")
    }

    /// Forge a REAL owner-mismatch verdict (never a manager restart --
    /// `IrteBand::new` restarts `stamp_seq` and would only observe
    /// `owner == None` on an empty slot): release the minted route's
    /// band slot WITHOUT freeing its vector, then mint a second
    /// binding on the same claim -- `alloc_stamped` re-uses the freed
    /// index under a new owner tag. Asserts same index / different
    /// tag and observes the direct `release_msi_route == false`
    /// verdict on the stale route -- the contractual proxy for the
    /// false arm (early return, nothing freed), with no dynamic-IEC
    /// claim made on host. Returns the second binding's outcome.
    fn forge_owner_mismatch(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        target: u64,
        claim_gen: u32,
        first: &crate::cap::space::MsiBindOutcome,
    ) -> crate::cap::space::MsiBindOutcome {
        let stale = route_of(first.vector);
        // Live-path release on the minted route frees ONLY the band
        // slot; the caller contract leaves the vector reserved here.
        assert!(
            crate::iommu::release_msi_route(&stale),
            "live-path release must succeed before the forge"
        );
        let (_generation, second) = minted_binding(
            space,
            caller_cap,
            target,
            Some(claim_gen),
            NOTIF_SLOT + 1,
            OUT_SLOT + 1,
            1,
        );
        let reminted = route_of(second.vector);
        assert_eq!(
            reminted.irte_index, stale.irte_index,
            "the second bind must re-mint the SAME freed band index"
        );
        assert_ne!(
            reminted.irte_owner_tag, stale.irte_owner_tag,
            "the re-minted slot must carry a NEW owner tag"
        );
        // The stale route now observes the documented false verdict:
        // the slot's live owner is `Some(reminted tag)` -- a different
        // owner, not an empty slot.
        assert!(
            !crate::iommu::release_msi_route(&stale),
            "stale route must observe owner-mismatch false"
        );
        second
    }

    /// `release == true`: claim teardown frees the band vector.
    #[test]
    fn sb2_4_unbind_true_release_frees_vector() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target) = claim_space();
        install_covering_unit(0xC0, 0x100);
        let (claim_gen, outcome) = minted_binding(
            &mut space,
            &caller_cap,
            target,
            None,
            NOTIF_SLOT,
            OUT_SLOT,
            0,
        );
        assert_eq!(msi_vector_allocated_count(), 1);
        assert!(msi_vector_is_allocated(outcome.vector));

        let evicted = crate::syscall::unbind_irq_lines_for_claim(dev(MSI_BDF), claim_gen);
        assert!(
            evicted.iter().any(|irq| *irq == outcome.vector),
            "the minted binding must be evicted: {evicted:?}"
        );
        assert_eq!(
            msi_vector_allocated_count(),
            0,
            "release=true must return the band vector to the allocator"
        );
        assert!(!msi_vector_is_allocated(outcome.vector));
    }

    /// `release == false` (real stamped owner-mismatch): claim teardown
    /// still evicts BOTH bindings but must NOT free the stale vector --
    /// the re-minted one frees normally.
    #[test]
    fn sb2_4_unbind_false_release_retains_vector() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target) = claim_space();
        install_covering_unit(0xC0, 0x100);
        let (claim_gen, first) = minted_binding(
            &mut space,
            &caller_cap,
            target,
            None,
            NOTIF_SLOT,
            OUT_SLOT,
            0,
        );
        assert_eq!(msi_vector_allocated_count(), 1);

        let second = forge_owner_mismatch(&mut space, &caller_cap, target, claim_gen, &first);
        assert_eq!(msi_vector_allocated_count(), 2);

        let evicted = crate::syscall::unbind_irq_lines_for_claim(dev(MSI_BDF), claim_gen);
        assert!(
            evicted.iter().any(|irq| *irq == first.vector)
                && evicted.iter().any(|irq| *irq == second.vector),
            "both claim bindings must be evicted: {evicted:?}"
        );
        assert_eq!(
            msi_vector_allocated_count(),
            1,
            "release=false must retain the stale vector (fail-closed)"
        );
        assert!(msi_vector_is_allocated(first.vector));
        assert!(
            !msi_vector_is_allocated(second.vector),
            "the live re-minted route must still release true"
        );
    }

    /// `release == true`: the dead-notification reap frees the band
    /// vector under the registry hold.
    #[test]
    fn sb2_4_reap_true_release_frees_vector() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target) = claim_space();
        install_covering_unit(0xC0, 0x100);
        let (_claim_gen, outcome) = minted_binding(
            &mut space,
            &caller_cap,
            target,
            None,
            NOTIF_SLOT,
            OUT_SLOT,
            0,
        );
        assert_eq!(msi_vector_allocated_count(), 1);

        {
            let notif = space
                .test_slot_cap(target, NOTIF_SLOT as usize)
                .expect("notification cap");
            CDT.lock().revoke(notif.cdt_node);
        }
        let evicted = crate::syscall::reap_dead_bound_interrupts();
        assert!(
            evicted.iter().any(|irq| *irq == outcome.vector),
            "the dead binding must be reaped: {evicted:?}"
        );
        assert_eq!(
            msi_vector_allocated_count(),
            0,
            "release=true must return the band vector to the allocator"
        );
        assert!(!msi_vector_is_allocated(outcome.vector));
    }

    /// `release == false` (real stamped owner-mismatch): the reap
    /// still evicts BOTH dead bindings but must NOT free the stale
    /// vector -- the re-minted one frees normally.
    #[test]
    fn sb2_4_reap_false_release_retains_vector() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target) = claim_space();
        install_covering_unit(0xC0, 0x100);
        let (_claim_gen, first) = minted_binding(
            &mut space,
            &caller_cap,
            target,
            None,
            NOTIF_SLOT,
            OUT_SLOT,
            0,
        );
        assert_eq!(msi_vector_allocated_count(), 1);

        let second = forge_owner_mismatch(&mut space, &caller_cap, target, _claim_gen, &first);
        assert_eq!(msi_vector_allocated_count(), 2);

        for slot in [NOTIF_SLOT, NOTIF_SLOT + 1] {
            let notif = space
                .test_slot_cap(target, slot as usize)
                .expect("notification cap");
            CDT.lock().revoke(notif.cdt_node);
        }
        let evicted = crate::syscall::reap_dead_bound_interrupts();
        assert!(
            evicted.iter().any(|irq| *irq == first.vector)
                && evicted.iter().any(|irq| *irq == second.vector),
            "both dead bindings must be reaped: {evicted:?}"
        );
        assert_eq!(
            msi_vector_allocated_count(),
            1,
            "release=false must retain the stale vector (fail-closed)"
        );
        assert!(msi_vector_is_allocated(first.vector));
        assert!(
            !msi_vector_is_allocated(second.vector),
            "the live re-minted route must still release true"
        );
    }
}
