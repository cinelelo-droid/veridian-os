//! Phase 37.1 (p37/1-journal): the delivered-verdict journal — host pins.
//!
//! (a) Marker presence on the software lattice's fault→quarantine path
//!   (P37-R2/R5 — the delivered arm of the drain was silent, `drain
//!   unresolved`/`drain mark` printed alone): `[P37-FAULT] delivered`
//!   in `drain_unit_faults`'s resolved arm carries the chain verbatim
//!   (record → DID → domain → class) ahead of the delivery call;
//!   `[P37-FAULT] quarantine` journals the containment verdict inside
//!   `dma_domain_attempt_quarantine` where the proof commits — both the
//!   `iommu-program` arm and the fail-closed default arm; `[P37-FAULT]
//!   domain=` reports the committed lifecycle transition +
//!   `containment_confirmed` state inside `dma_domain_process_fault`;
//!   and `IommuManager::drain_faults` prints the per-unit
//!   `delivered=/marked=/unresolved=` stats line at the door boundary
//!   before merging into the pass total.
//! (b) The lattice cells the milestone rides: `classify_reason`
//!   (Translation / InterruptRemap / ScalablePasid), `pack_fault_reason`
//!   wire shape, the drain-order + domain-budget bounds
//!   (`FAULT_DRAIN_PASS_BUDGET`=8 / `FAULT_DRAIN_DOMAIN_BUDGET`=4), and
//!   `DrainStats` accounting.
//!
//! Journal markers are observability-only — the pins also hold the
//! lattice's fault→quarantine behavior live (`process_fault` still
//! drives a delivered record into `Quarantined` at budget).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{DmaDomainLifecycle, MAX_DMA_FAULT_LOG};
    use crate::intel_encoding::{
        decode_frcd, FRCD_AT_SHIFT, FRCD_F, FRCD_FR_SHIFT, FRCD_PP, FRCD_PV_SHIFT, FRCD_T,
        VTD_FR_ADDR_BEYOND_MGAW, VTD_FR_IR_ENTRY_P, VTD_FR_PASID_ENTRY_P,
    };
    use crate::iommu_fault::{
        self as drain, DomainDrainBudget, DrainStats, VtdFaultClass,
        FAULT_DRAIN_DOMAIN_BUDGET, FAULT_DRAIN_PASS_BUDGET,
    };
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const INTEL_VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const IOMMU_MOD_RS: &str = "kernel/src/iommu/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── fixtures (r25_9 idiom) ────────────────────────────────────────

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        crate::cap::cdt::CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn create_dma_domain(space: &mut CapabilitySpace, root: u64, dma_slot: usize) -> u64 {
        space
            .test_install_authority_cap(
                crate::cnode_h(space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
            .dma_domain_create(crate::cnode_h(space, root), dest_cptr(4), 2, dma_slot)
            .expect("dma domain")
    }

    /// FRCD pair carrying a recorded fault (`hi` keeps F set like the
    /// hardware leaves it).
    const fn frcd(reason: u8, sid: u16, iova: u64, read_type: bool, at: u8) -> (u64, u64) {
        (
            iova & !0xFFF,
            FRCD_F
                | if read_type { FRCD_T } else { 0 }
                | ((at as u64) << FRCD_AT_SHIFT)
                | ((reason as u64) << FRCD_FR_SHIFT)
                | sid as u64,
        )
    }

    // ── (a) marker presence on the fault→quarantine path ─────────────

    /// The delivered arm was silent (P37-R2): the resolved record's
    /// record→DID→domain→class link journals verbatim BEFORE
    /// `process_fault` runs, so the chain reads in order (delivery line,
    /// then the lifecycle/verdict lines inside `space`).
    #[test]
    fn delivered_arm_journals_the_chain() {
        let src = read_anchor(INTEL_VTD_RS);
        let flat_src = flat(&src);

        let arm = pos(
            &flat_src,
            "Some(object)ifbudget.admit(object)=>{",
        );
        let tail = &flat_src[arm..];
        let marker = pos(
            tail,
            "\"[P37-FAULT]deliveredunit={}frcd={}sid={:#06x}did={:?}domain={}class={:?}reason={:#06x}iova={:#x}\"",
        );
        // The journal line's args carry every named chain field.
        let chain = pos(
            &tail[marker..],
            "record.source_id,did,object,super::fault::classify_reason(record.reason),fault.reason,fault.iova",
        ) + marker;
        let deliver = pos(&tail[chain..], "space.dma_domain_process_fault(") + chain;
        let counted = pos(&tail[deliver..], "stats.delivered+=1;") + deliver;
        assert!(
            marker < chain && chain < deliver && deliver < counted,
            "admitted arm: journal → process_fault → stats.delivered"
        );
    }

    /// The per-unit stats line prints delivered/marked/unresolved at the
    /// door boundary — inside `drain_faults`'s per-unit arm, gated on
    /// nonzero activity, merged into the pass total.
    #[test]
    fn per_unit_stats_line_at_the_door_boundary() {
        let src = read_anchor(IOMMU_MOD_RS);
        let flat_src = flat(&src);

        let f = pos(&flat_src, "pub(crate)fndrain_faults(");
        let tail = &flat_src[f..f + 2600.min(flat_src.len() - f)];
        let per_unit = pos(tail, "intel_vtd::drain_unit_faults(");
        let gate = pos(&tail[per_unit..], "ifstats.records!=0||stats.overflows!=0{") + per_unit;
        let line = pos(
            &tail[gate..],
            "\"[P37-FAULT]drainunit={}delivered={}marked={}unresolved={}\"",
        ) + gate;
        let merge = pos(&tail[line..], "total.merge(&stats);") + line;
        assert!(
            gate < line && line < merge,
            "per-unit stats gated on activity, then merged"
        );
    }

    /// `attempt_quarantine` journals the verdict where the proof
    /// commits — the `iommu-program` arm binds the `quarantine_domain`
    /// outcome first; the fail-closed default arm reports the same
    /// honest `containment_confirmed=false` shape.
    #[test]
    fn quarantine_verdict_journals_where_the_proof_commits() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        let f = pos(&flat_src, "fndma_domain_attempt_quarantine(");
        let tail = &flat_src[f..];
        let verdict = pos(tail, "letconfirmed=matchdomain.iommu_domain{");
        let journal = pos(
            tail,
            "\"[P37-FAULT]quarantinedomain={}did={:?}containment_confirmed={}\"",
        );
        assert!(
            verdict < journal,
            "the program arm binds the verdict before it journals"
        );
        let _closed = pos(
            tail,
            "\"[P37-FAULT]quarantinedomain={}did={:?}containment_confirmed=false\"",
        );
    }

    /// `process_fault` commits the lifecycle + containment flag, then
    /// journals the committed state — the chain's lifecycle→
    /// `Quarantined`+`containment_confirmed` link.
    #[test]
    fn lifecycle_commit_journals_the_committed_state() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        let f = pos(&flat_src, "pub(crate)fndma_domain_process_fault(");
        let tail = &flat_src[f..];
        let commit = pos(tail, "domain.lifecycle=next_lifecycle;");
        let flag = pos(
            tail,
            "domain.containment_confirmed|=containment_confirmed;",
        );
        let journal = pos(
            tail,
            "\"[P37-FAULT]domain={}lifecycle{:?}->{:?}fault_count={}containment_confirmed={}\"",
        );
        // The journal reads back `domain.containment_confirmed` — the
        // committed flag, not the arm's local.
        let committed = pos(&tail[journal..], "domain.containment_confirmed") + journal;
        assert!(
            commit < flag && flag < journal && journal < committed,
            "transition + flag commit precede the journal that reports them"
        );
    }

    // ── (b) the lattice cells ─────────────────────────────────────────

    /// `classify_reason` cells: Translation for the legacy family
    /// (<0x20 and the 0x30–0x3F TTM/RTADDR band plus the unmapped
    /// 0x5C–0x7F range), InterruptRemap on 0x20–0x2F, ScalablePasid on
    /// 0x40–0x5B and 0x80–0xFF.
    #[test]
    fn classify_reason_cells() {
        for reason in [0x01, 0x1f, 0x30, 0x3f, 0x5c, 0x60, 0x7f] {
            assert_eq!(
                drain::classify_reason(reason),
                VtdFaultClass::Translation,
                "reason {reason:#04x}"
            );
        }
        for reason in [0x20, 0x25, 0x2f] {
            assert_eq!(
                drain::classify_reason(reason),
                VtdFaultClass::InterruptRemap,
                "reason {reason:#04x}"
            );
        }
        for reason in [0x40, 0x5b, 0x80, 0xc0, 0xff] {
            assert_eq!(
                drain::classify_reason(reason),
                VtdFaultClass::ScalablePasid,
                "reason {reason:#04x}"
            );
        }
    }

    /// `pack_fault_reason` wire shape: FR verbatim at [7:0], T at [8],
    /// AT at [10:9], PP at [11], PV at [31:12], the `VtdFaultClass` at
    /// [34:32] — so `get_fault` and the §4.6 `word0` keep the spec
    /// reason in the low 32 bits.
    #[test]
    fn pack_fault_reason_shape() {
        // ScalablePasid cell carrying every populated field.
        let (lo, hi) = frcd(VTD_FR_PASID_ENTRY_P, 0xffff, 0x4000, true, 2);
        let hi = hi | FRCD_PP | ((0x1abcu64) << FRCD_PV_SHIFT);
        let rec = decode_frcd(lo, hi);
        let packed = drain::pack_fault_reason(&rec);
        assert_eq!(packed & 0xff, VTD_FR_PASID_ENTRY_P as u64);
        assert_eq!((packed >> 8) & 1, 1, "T (read/atomic)");
        assert_eq!((packed >> 9) & 0x3, 2, "AT");
        assert_eq!((packed >> 11) & 1, 1, "PP");
        assert_eq!((packed >> 12) & 0xF_FFFF, 0x1abc, "PV");
        assert_eq!((packed >> 32) & 0x7, 2, "class = ScalablePasid");

        // InterruptRemap cell: a write request carries T=0, class=1.
        let (lo, hi) = frcd(VTD_FR_IR_ENTRY_P, 0x1205, 0, false, 0);
        let rec = decode_frcd(lo, hi);
        let packed = drain::pack_fault_reason(&rec);
        assert_eq!(packed & 0xff, VTD_FR_IR_ENTRY_P as u64);
        assert_eq!((packed >> 8) & 1, 0, "T clear on a write request");
        assert_eq!((packed >> 32) & 0x7, 1, "class = InterruptRemap");

        // Translation cell: class=0.
        let (lo, hi) = frcd(VTD_FR_ADDR_BEYOND_MGAW, 0x0043, 0xdead_f000, true, 0);
        let rec = decode_frcd(lo, hi);
        let packed = drain::pack_fault_reason(&rec);
        assert_eq!(packed & 0xff, VTD_FR_ADDR_BEYOND_MGAW as u64);
        assert_eq!((packed >> 32) & 0x7, 0, "class = Translation");
    }

    /// Drain bounds verbatim: `FAULT_DRAIN_PASS_BUDGET`=8 records per
    /// unit per pass (residue keeps FSTS.PPF for the next), and
    /// `FAULT_DRAIN_DOMAIN_BUDGET`=4=`MAX_DMA_FAULT_LOG` deliveries per
    /// domain per pass — a storm marks instead of flooding.
    #[test]
    fn drain_order_and_domain_budget_bounds() {
        assert_eq!(FAULT_DRAIN_PASS_BUDGET, 8);
        assert_eq!(FAULT_DRAIN_DOMAIN_BUDGET, MAX_DMA_FAULT_LOG as u8);

        let pending: [u16; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        let order = drain::drain_order(0, 16, &pending);
        assert_eq!(order.len(), FAULT_DRAIN_PASS_BUDGET);
        assert_eq!(order.as_slice(), &pending[..FAULT_DRAIN_PASS_BUDGET]);

        let mut budget = DomainDrainBudget::new();
        for _ in 0..FAULT_DRAIN_DOMAIN_BUDGET {
            assert!(budget.admit(5));
        }
        assert!(!budget.admit(5), "past the bound the domain is marked");
        assert!(budget.admit(6), "a different domain is independently bounded");
    }

    /// `DrainStats` accounting: `merge` sums every counter, and a pass's
    /// consumed records partition exactly into delivered + marked +
    /// unresolved (source pin on each arm's increment).
    #[test]
    fn drain_stats_accounting() {
        let mut a = DrainStats {
            records: 3,
            delivered: 1,
            marked: 1,
            unresolved: 1,
            deferred: 2,
            overflows: 0,
        };
        a.merge(&DrainStats {
            records: 2,
            delivered: 2,
            marked: 0,
            unresolved: 0,
            deferred: 0,
            overflows: 1,
        });
        assert_eq!(
            a,
            DrainStats {
                records: 5,
                delivered: 3,
                marked: 1,
                unresolved: 1,
                deferred: 2,
                overflows: 1,
            }
        );
        // The accounting invariant: every consumed record lands in
        // exactly one arm.
        assert_eq!(a.records, a.delivered + a.marked + a.unresolved);

        let src = read_anchor(INTEL_VTD_RS);
        let flat_src = flat(&src);
        let drain_fn = pos(&flat_src, "pubfndrain_unit_faults(");
        let tail = &flat_src[drain_fn..drain_fn + 7000.min(flat_src.len() - drain_fn)];
        let delivered = pos(tail, "stats.delivered+=1;");
        let marked = pos(tail, "stats.marked+=1;");
        let unresolved = pos(tail, "stats.unresolved+=1;");
        let records = pos(tail, "stats.records+=1;");
        assert!(
            delivered < marked && marked < unresolved && unresolved < records,
            "delivered → marked → unresolved arms precede the record release"
        );
    }

    /// The lattice the markers sit on stays live: a delivered record on
    /// a DID-bound domain still drives `process_fault` → `Quarantined`
    /// at `DEFAULT_FAULT_BUDGET`=1 — fail-closed unconfirmed without a
    /// programmed backend (the DQ-35-5(a) software-lattice posture).
    #[test]
    fn delivered_fault_quarantines_on_the_lattice() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root) = fresh_space();
        let domain_id = create_dma_domain(&mut space, root, 5);
        space.dma_domain_object_mut(domain_id).unwrap().iommu_domain = Some(0x11);

        let sid: u16 = (0 << 8) | (17 << 3) | 1;
        let (lo, hi) = frcd(VTD_FR_ADDR_BEYOND_MGAW, sid, 0xbeef_0000, false, 0);
        let fault = drain::fault_record_to_dma(&decode_frcd(lo, hi), 0);
        space.dma_domain_process_fault(
            domain_id,
            fault.reason,
            fault.iova,
            fault.device_attachment_id,
        );

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert_eq!(domain.fault_count, 1);
        assert!(!domain.containment_confirmed);
    }
}
