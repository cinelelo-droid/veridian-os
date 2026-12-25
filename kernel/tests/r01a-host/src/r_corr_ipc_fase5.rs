//! CORRECTIVE leg -- lane `corr-ipc-fase5` closing all four findings
//! of the hostile review `rev-ipc-fase5` (verdict REVISE -- 1c/1M/0m/2n,
//! `docs/reviews/REVIEW_IPC_FASE5.md`, review PR #164 of impl lane PR
//! #161 @`2769cf23d`). Branched off the review head `c4d6aa792` fused
//! with `origin/wave1/integration` (merge `a0363eefe`).
//!
//!   * F-IPC5-REV-1 (c): the published-clock read literal
//!     `0x7FFF_FF00_0056` read byte 86 -- past the 80-byte
//!     `TelemetryData`. Fixed: every live carrier (the three userland
//!     readers, the ADR, the decision memo, the lane doc, the impl
//!     pin, the lib.rs decl comment, the TRACK-U impl row) now reads
//!     `0x7FFF_FF00_0048` -- byte offset 72, `offset_of!`-verified on
//!     the mounted struct (fields are all AtomicU64: ctx@0/syscall@8/
//!     pf@16/ticks@24/cores[4]@32..64/online@64/now@72) -- and the
//!     contract now NAMES the numeric address in sec.3.6 item 2 + the
//!     Fase-5 dispositions (the propagation channel the review
//!     named). The committed sec.13 `ipc-fase5` amendment row keeps its
//!     `offset 56` claim verbatim -- committed amendment rows are
//!     immutable under the gate; the `corr-ipc-fase5` sec.13 record-class
//!     errata row carries the corrected byte-72 surface (the defect
//!     pin's manifest leg stays expected-red by errata convention).
//!   * F-IPC5-REV-2 (M): the LAPSED arm bail never reverted the
//!     `BlockedOn{Send,Receive}` stamp the door op wrote before the
//!     arm gate. Fixed: `take_ipc_timeout`'s timed-out consume
//!     reverts the parked-state stamp to `Running` and releases the
//!     donation edge (`pi_release_donation`, pi-inheritance feature)
//!     before the queue purge -- same order as the mark-side purge;
//!     the arm's "no wait is ever linked" comment corrected (a wait
//!     IS linked by then -- the consume unlinks it).
//!   * F-IPC5-REV-3 (n): the three sibling review pins shelled
//!     `git diff <sha>` (SHA-dependent -- absent from CI's depth-1
//!     checkouts). Fixed: each re-pins on committed bytes -- the
//!     lane's recorded range file set verbatim (12/34/17 files,
//!     `anchor_path` existence + path-class asserts) plus a
//!     production-tree sweep proving no lane-identifying marker ever
//!     reached kernel/src, shared/src, init/src, or bootloader/src.
//!   * F-IPC5-REV-4 (n): lane doc said "11 testes", the TRACK-U impl
//!     row "11 tests" -- the pin carries 13 `#[test]`s. Re-aimed to
//!     13 in both carriers.
//!
//! `defect_*_ipc5_rev*` pins flip green via the artifact fixes (the
//! c pin's MANIFEST leg stays expected-red by errata convention --
//! ledger bytes immutable, live surface corrected) -- zero edits to
//! `r_rev_ipc_fase5.rs` and zero edits to the review doc's findings
//! (a corrective addendum marks each CLOSED). Lane doc
//! `docs/tracku/IPC_FASE5_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-ipc-fase5.cmd.txt`.
//!
//! ipc-model mirror leg: NOT REQUIRED -- the model never stamps a
//! Blocked wait before the arm gate (`th.run = if lapsed { Ready }
//! else { Blocked }` at bind; a lapsed bind links no Wait at all,
//! matching production's post-fix shape). Documented in the corr doc.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::syscall_abi::TelemetryData;
    use core::mem::{offset_of, size_of};

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const IPC_COPYOUT: &str = "ipc_copyout/src/main.rs";
    const IPC_TIMEOUT: &str = "ipc_timeout/src/main.rs";
    const ADR: &str = "docs/adr/IPC-FASE5.md";
    const DECISION: &str = "docs/ring0/decisions/A-IPC5-1-ABSOLUTE-DEADLINE.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE5.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const REV_DMA: &str = "kernel/tests/r01a-host/src/r_rev_w1_dma_unmap_tcg.rs";
    const REV_KVM: &str = "kernel/tests/r01a-host/src/r_rev_w1_linux_guest_kvm.rs";
    const REV_R2: &str = "kernel/tests/r01a-host/src/r_rev_w3_linux_guest_r2.rs";
    const LANEPIN: &str = "kernel/tests/r01a-host/src/r_ipc_fase5.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE5.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_ipc_fase5.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CORR_DOC: &str = "docs/tracku/IPC_FASE5_CORR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-ipc-fase5.cmd.txt";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    /// Slice `src` (already flattened) from `start_marker` to
    /// `end_marker` (or the next `fn ` when `end_marker` is empty) --
    /// the defect pins' verbatim slicing discipline.
    fn hunk<'a>(src: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("anchor lost: {start_marker}"));
        let rest = &src[start..];
        let end = if end_marker.is_empty() {
            rest[1..].find("fn ").map(|i| i + 1).unwrap_or(rest.len())
        } else {
            rest.find(end_marker).unwrap_or(rest.len())
        };
        &rest[..end]
    }

    // ---------------------------------------------------------------
    // F-IPC5-REV-1 (c): the published-clock read is byte 72 (0x48).
    // ---------------------------------------------------------------

    /// The defect pin's assertions verbatim on the fixed tree: every
    /// live carrier reads `0x7FFF_FF00_0048`, none carries
    /// `0x7FFF_FF00_0056` or "offset 56", and the contract now names
    /// the numeric address. The MANIFEST leg is doctrine-shaped: the
    /// committed `ipc-fase5` amendment row keeps its `offset 56` claim
    /// verbatim (committed amendment rows are immutable under the
    /// gate), while the `corr-ipc-fase5` errata row carries the
    /// corrected byte-72 surface -- the defect pin's manifest leg
    /// stays expected-red BY ERRATA CONVENTION (the pin conflates the
    /// append-only ledger with the live surface; w4-corr precedent).
    #[test]
    fn corr_rev1_published_clock_reads_byte_72() {
        // defect_c_ipc5_rev1 verbatim on the fixed tree:
        for path in [LIBVERIDIAN, IPC_COPYOUT, IPC_TIMEOUT] {
            let src = read_anchor(path);
            assert!(
                src.contains("0x7FFF_FF00_0048"),
                "F-IPC5-REV-1: {path} lost the correct address"
            );
            assert!(
                !src.contains("0x7FFF_FF00_0056"),
                "F-IPC5-REV-1: {path} still reads byte 86"
            );
        }
        for (name, path) in [("ADR", ADR), ("DECISION", DECISION), ("LANEDOC", LANEDOC)] {
            let d = flat(&read_anchor(path));
            assert!(
                !d.contains("0x7FFF_FF00_0056"),
                "F-IPC5-REV-1: {name} still names the wrong address"
            );
            assert!(
                !d.contains("offset56") && !d.contains("byte56"),
                "F-IPC5-REV-1: {name} still says byte 56"
            );
        }
        // Manifest leg, errata-convention shape: the ledger keeps the
        // stale record verbatim AND carries the correction errata.
        // The wrong literal may appear ONLY on a sec.13
        // amendment-record row (the stale `ipc-fase5` record's
        // verbatim claim + the `corr-ipc-fase5` errata naming the
        // literal it corrected) -- never on a live-surface line.
        let raw = read_anchor(MANIFEST);
        for line in raw.lines().filter(|l| l.contains("0x7FFF_FF00_0056")) {
            assert!(
                line.starts_with("ipc-fase5 (") || line.starts_with("corr-ipc-fase5 ("),
                "F-IPC5-REV-1: live manifest surface carries the wrong \
                 address: {line}"
            );
        }
        let manifest = flat(&raw);
        assert!(
            manifest.contains("offset56"),
            "the ipc-fase5 amendment record's verbatim `offset 56` claim \
             was rewritten -- committed amendment rows are immutable"
        );
        assert!(
            manifest.contains("corr-ipc-fase5") && manifest.contains("0x7FFF_FF00_0048"),
            "the corr-ipc-fase5 errata row's corrected byte-72 surface \
             was not baked into the manifest"
        );
        let contract = read_anchor(CONTRACT);
        assert!(
            contract.contains("0x7FFF_FF00_0048"),
            "F-IPC5-REV-1: the contract still names no numeric address"
        );
        // Behavioral re-derivation, not trust: the offset_of! arithmetic
        // on the mounted repr(C) struct proves the literal -- every
        // AtomicU64 field is 8 bytes, so sched_now_us lands at 72 and
        // the struct is 80.
        assert_eq!(
            offset_of!(TelemetryData, sched_now_us),
            72,
            "sched_now_us moved off byte 72 -- fix the readers"
        );
        // Re-aim (orch5-time): 80 -> 104 -- three additive wall-clock
        // fields (wall_status@80, wall_unix_s_at_ref@88,
        // wall_mono_ref_us@96) after sched_now_us; byte 72 is unchanged.
        assert_eq!(
            size_of::<TelemetryData>(),
            104,
            "TelemetryData is no longer 104 bytes"
        );
        // The field sits inside the struct tail (not past it): the
        // review's byte-86 read was unaligned AND out of bounds.
        let abi = flat(&read_anchor(SHARED_ABI));
        assert!(
            abi.contains("pubsched_now_us:AtomicU64"),
            "TelemetryData lost the sched_now_us field"
        );
    }

    /// The lane's own pin file + lib.rs decl comment no longer pin the
    /// wrong literal, and the TRACK-U impl row names the real address.
    #[test]
    fn corr_rev1_pin_and_ledger_carriers_reaimed() {
        let pin = read_anchor(LANEPIN);
        assert!(
            !pin.contains("0x7FFF_FF00_0056"),
            "the lane pin still asserts the wrong address"
        );
        assert!(pin.contains("0x7FFF_FF00_0048"), "lane pin not re-aimed");
        let lib = read_anchor(LIB);
        assert!(
            !lib.contains("0x7FFF_FF00_0056"),
            "lib.rs decl comment still names the wrong address"
        );
        let t = read_anchor(TRACKER);
        let row = t
            .lines()
            .find(|l| l.starts_with("| ipc-fase5-absolute-deadline |"))
            .expect("the ipc-fase5 impl row");
        assert!(
            row.contains("0x7FFF_FF00_0048"),
            "impl row lost the corrected address"
        );
        assert!(
            !row.contains("0x7FFF_FF00_0056"),
            "impl row still names the wrong address"
        );
    }

    // ---------------------------------------------------------------
    // F-IPC5-REV-2 (M): the lapsed-bail consume reverts the parked state.
    // ---------------------------------------------------------------

    /// The defect pin's assertion verbatim on the fixed tree: the
    /// `take_ipc_timeout` consume hunk reverts the stamped parked
    /// state to `Running` -- plus the revert's ordering (inside the
    /// timed-out block, gated to the BlockedOn* residue) and the
    /// donation-edge release before the queue purge (the mark-side
    /// purge's order).
    #[test]
    fn corr_rev2_lapsed_bail_reverts_parked_state() {
        let sched = flat(&read_anchor(SCHED));
        let bail = hunk(
            &sched,
            "pubfntake_ipc_timeout(",
            "pubfntake_ipc_object_destroyed(",
        );
        // defect_m_ipc5_rev2 verbatim on the fixed tree:
        assert!(
            bail.contains("state=ThreadState::Running") || bail.contains("tcb.state=Running"),
            "F-IPC5-REV-2: the timed-out consume still does not revert \
             the stamped parked state"
        );
        // The revert is the gated residue shape -- BlockedOnSend or
        // BlockedOnReceive only, inside the `if timed_out` block.
        assert!(
            bail.contains("ThreadState::BlockedOnSend|ThreadState::BlockedOnReceive"),
            "the revert must be gated to the parked-state residue"
        );
        // Order: the state revert inside the locked consume, then the
        // donation-edge release, then the queue purge -- the mark-side
        // purge's own release-before-purge order.
        let mut pos = 0usize;
        for token in [
            "entry.tcb.notification_bits=0;",
            "entry.tcb.state=ThreadState::Running;",
            "pi_release_donation(idx);",
            "crate::cap::space::remove_thread_from_ipc_queues(idx);",
        ] {
            let at = bail[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("missing {token} after offset {pos}"));
            pos += at + token.len();
        }
        // The arm's self-false comment is gone -- a wait IS linked by
        // the time the LAPSED/refused bail runs.
        assert!(
            !sched.contains("nowaitiseverlinked"),
            "the false 'no wait is ever linked' claim survives"
        );
    }

    /// The model-side conditional holds: the ipc-model never stamps a
    /// Blocked wait before the arm gate (a lapsed bind keeps `Ready`
    /// and links no Wait), so no mirror leg is owed -- pinned so the
    /// claim stays checkable.
    #[test]
    fn corr_rev2_model_never_stamps_blocked_before_gate() {
        let m = flat(&read_anchor(MODEL));
        assert!(
            m.contains("iflapsed{RunState::Ready}else{RunState::Blocked}"),
            "the model's bind leg changed -- re-evaluate the mirror leg"
        );
        assert!(
            m.contains("Event::BindLapsed{"),
            "the model lost its lapsed-at-bind leg"
        );
    }

    // ---------------------------------------------------------------
    // F-IPC5-REV-3 (n): sibling pins no longer shell `git diff <sha>`.
    // ---------------------------------------------------------------

    /// The defect pin's assertion verbatim on the fixed tree, plus the
    /// re-encoded shape: each sibling pins its lane's recorded range
    /// file set (`LANE_RANGE_FILES`) on committed bytes via
    /// `anchor_path` -- no git objects needed.
    #[test]
    fn corr_rev3_sibling_pins_tree_pinned() {
        for (path, count) in [(REV_DMA, 12usize), (REV_KVM, 34), (REV_R2, 17)] {
            let src = flat(&read_anchor(path));
            // defect_n_ipc5_rev3 verbatim on the fixed tree:
            assert!(
                !src.contains("Command::new(\"git\")"),
                "F-IPC5-REV-3: {path} still shells `git diff <sha>..<sha>` \
                 -- red in object-less CI checkouts"
            );
            assert!(
                src.contains("LANE_RANGE_FILES"),
                "{path} lost the pinned committed file set"
            );
            assert!(
                src.contains("anchor_path("),
                "{path} lost the tree-byte anchoring"
            );
            // The pinned set is the recorded range truth, non-vacuous.
            assert!(
                src.contains(&format!("LANE_RANGE_FILES.len(),{count}")),
                "{path} does not pin the recorded {count}-file set"
            );
        }
    }

    // ---------------------------------------------------------------
    // F-IPC5-REV-4 (n): the lane doc + TRACK-U name the real count.
    // ---------------------------------------------------------------

    /// The defect pin's assertions verbatim on the fixed tree: the
    /// lane doc says "13 testes", the impl row "13 tests", and the pin
    /// file itself carries 13 `#[test]`s.
    #[test]
    fn corr_rev4_lane_test_count_aim() {
        let pin = read_anchor(LANEPIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            13,
            "r_ipc_fase5 test-count drifted"
        );
        // defect_n_ipc5_rev4 verbatim on the fixed tree:
        let doc = flat(&read_anchor(LANEDOC));
        assert!(
            doc.contains("13testes") && !doc.contains("11testes"),
            "F-IPC5-REV-4: the lane doc must name 13 tests"
        );
        let t = read_anchor(TRACKER);
        let row = t
            .lines()
            .find(|l| l.starts_with("| ipc-fase5-absolute-deadline |"))
            .expect("the impl row");
        assert!(
            row.contains("13 tests") && !row.contains("11 tests"),
            "F-IPC5-REV-4: the TRACK-U impl row must name 13 tests"
        );
    }

    // ---------------------------------------------------------------
    // Defect pins verbatim + review-doc closure.
    // ---------------------------------------------------------------

    /// Every `defect_*_ipc5_rev*` pin survives byte-identical in the
    /// review file (zero edits), and the review doc's findings stand
    /// untouched with the append-only corrective addendum marking each
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_c_ipc5_rev1_published_clock_address_must_be_0x48",
            "defect_m_ipc5_rev2_lapsed_bail_must_revert_parked_state",
            "defect_n_ipc5_rev3_sibling_pins_must_not_shell_git_diff",
            "defect_n_ipc5_rev4_lane_test_count_drift",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-IPC5-REV-1",
            "F-IPC5-REV-2",
            "F-IPC5-REV-3",
            "F-IPC5-REV-4",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 4);
    }

    // ---------------------------------------------------------------
    // Bookkeeping.
    // ---------------------------------------------------------------

    /// TRACK-U `| ipc-fase5-corr |` END row (or a successor's), the
    /// lib.rs END decl (or a successor's), the sorted MODS/ROWS
    /// admits, the corr lane doc and the sidecar all present.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| ipc-fase5-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| ipc-fase5-corr |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_ipc_fase5;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_ipc_fase5;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_ipc_fase5\""),
            "MODS missing the corr admit"
        );
        assert!(
            lib.contains("\"| ipc-fase5-corr |\""),
            "ROWS missing the corr admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-IPC5-REV-1",
            "F-IPC5-REV-2",
            "F-IPC5-REV-3",
            "F-IPC5-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
    }
}
