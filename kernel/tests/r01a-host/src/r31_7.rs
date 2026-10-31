//! Phase 31.7 (p31/7-blkfix): the F-30-05-1 provider corrective on
//! `crates/virtio-blk-driver`, judged against the RATIFIED A-31-BLK
//! v1.1 amendment — every published used entry is consumed on success
//! AND on every error exit (the PollTimeout / BadUsedGeometry /
//! BlockStatus early returns left `used_idx` behind the device and the
//! shared descriptor chain non-restored → the wedge TCG observed),
//! `D3_OP_CLOSE` teardown lands on the door, and the pull cursor
//! lapses on any non-NEXT op.
//!
//! Pins:
//!
//! * **Cursor reconcile is total** — `request_failed` funnels every
//!   request error exit through `reconcile_used` + chain restore, and
//!   `reconcile_used()` runs before each request's `expected_used`
//!   baseline so a late completion of a timed-out predecessor never
//!   aliases this request's entry.
//! * **CLOSE is a session-boundary op** — dispatched ahead of the
//!   deposit gate: bound teardown / dead-epoch resend ACK, foreign tid
//!   on an open epoch takes the typed `busy` ERR.
//! * **Lapse is unconditional** — the door loop zeroes `STREAM_LEN`/
//!   `STREAM_OFF` on every non-NEXT arrival before dispatch.
//! * **Conformance v3** — the seven appended legs, the loopback's
//!   `close_reply`/`StickyPull` model surface, the TCG client's
//!   persistent foreign-op sibling, and the re-pinned `native-tcg.txt`
//!   (device-err-recovery FAIL→PASS recorded, `verdict=PASS`).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const DRIVER: &str = "crates/virtio-blk-driver/src/main.rs";
    const LINK: &str = "conformance/blk/src/link.rs";
    const LOOPBACK: &str = "conformance/blk/src/loopback.rs";
    const CASES: &str = "conformance/blk/src/cases.rs";
    const TESTS: &str = "conformance/blk/src/tests.rs";
    const CLIENT: &str = "conformance/blk-tcg-client/src/main.rs";
    const RUNNER: &str = "tools/run-blk-conf-tcg.sh";
    const TCG_EXPECTED: &str = "conformance/blk/expected/native-tcg.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── F-30-05-1: the used-cursor wedge is closed ─────────────────

    /// Both request paths reconcile the consumed-cursor before the
    /// request can complete — the drain runs at function top (ahead of
    /// the descriptor writes and the avail publish), so a fast device
    /// can never complete into an unfixed baseline and a predecessor's
    /// late completion is never mistaken for this request's entry.
    #[test]
    fn cursor_reconciled_before_every_baseline() {
        let driver = flat(&read_anchor(DRIVER));
        assert_eq!(
            driver
                .matches("self.reconcile_used();letdata_desc=g3::OFF_DESC")
                .count(),
            2,
            "read_sectors + write_sectors both drain before submit"
        );
        // The baseline is fixed from the drained cursor — `used_idx` is
        // never re-read between reconcile and `expected_used`.
        assert_eq!(
            driver.matches("letexpected_used=self.used_idx.wrapping_add(1);").count(),
            2,
            "both request paths fix expected_used from the reconciled cursor"
        );
        assert!(
            driver.contains(
                "fnreconcile_used(&mutself){self.used_idx=self.observed_used_idx();}"
            ),
            "reconcile_used must snap the cursor to the device's published index"
        );
    }

    /// Every request error exit funnels through `request_failed` — the
    /// cursor reconcile AND the descriptor-chain restore on one path,
    /// so no outcome leaves a published-but-unconsumed used entry or a
    /// chain in request shape.
    #[test]
    fn every_error_exit_restores_and_reconciles() {
        let driver = flat(&read_anchor(DRIVER));
        assert!(
            driver.contains(
                "fnrequest_failed(&mutself,data_desc:u64,error:DriverError)->DriverError{"
            ),
            "request_failed helper missing"
        );
        for err in ["IrqWait", "Notify", "PollTimeout", "BadUsedGeometry", "BlockStatus"] {
            let needle = format!("returnErr(self.request_failed(data_desc,DriverError::{err}));");
            assert!(
                driver.contains(&needle),
                "missing request_failed exit for {err}"
            );
        }
        // Both request paths carry the full error set: read has the
        // irq-publish + wait legs, write has notify + poll/geometry/
        // status — ten request_failed exits in total.
        assert_eq!(
            driver.matches("returnErr(self.request_failed(data_desc,DriverError::").count(),
            10,
            "every request error exit must funnel through request_failed"
        );
        // The resting shape is restored through the one helper on every
        // exit — success path included.
        assert!(driver.contains("unsafe{self.restore_data_desc_write(data_desc)};"));
    }

    // ── A-31-BLK v1.1: CLOSE + lapse on the door ───────────────────

    /// CLOSE dispatches before the deposit gate (it is answered on a
    /// dead epoch too — idempotent teardown), clears the binding, and
    /// ACKs; a foreign tid on the open epoch takes `busy`.
    #[test]
    fn close_arm_shape() {
        let driver = flat(&read_anchor(DRIVER));
        let close_arm = "d3::D3_OP_CLOSE=>{";
        let busy_refusal = "ifsession_open&&out[0]!=session_tid{err_marker(w0,\"busy\");d3::D3_OP_ERR}";
        let teardown = "session_open=false;session_tid=0;d3::D3_OP_ACK";
        assert!(driver.contains(close_arm), "the CLOSE arm is missing");
        assert_eq!(
            driver.matches(busy_refusal).count(),
            2,
            "HELLO and CLOSE both carry the foreign-tid busy refusal"
        );
        assert!(driver.contains(teardown), "CLOSE must clear the epoch");
        // The arm sits ahead of the deposit gate — dead-epoch CLOSE is
        // still answered.
        let close_at = driver.find(close_arm).unwrap();
        let gate_at = driver
            .find("_if!session_open=>{err_marker(w0,\"no-hello\");d3::D3_OP_ERR}")
            .expect("the no-hello gate is the pinned shape");
        assert!(close_at < gate_at, "CLOSE must dispatch before the gate");
    }

    /// The pull lapses on the arrival of every non-NEXT op — the loop
    /// zeroes the stream statics before dispatch.
    #[test]
    fn pull_lapses_on_non_next_arrival() {
        let driver = flat(&read_anchor(DRIVER));
        assert!(
            driver.contains("ifw0!=d3::D3_OP_NEXT{unsafe{STREAM_LEN=0;STREAM_OFF=0;}}"),
            "the lapse-on-non-NEXT guard is missing at the door loop top"
        );
    }

    // ── conformance v3 surface ─────────────────────────────────────

    /// The seven v3 legs are appended after the 21 v1/v2 rows; the
    /// expected TCG table re-pins the recovery verdict and carries the
    /// full PASS block.
    #[test]
    fn v3_case_rows_appended() {
        let cases = read_anchor(CASES);
        for name in [
            "close-epoch-teardown",
            "close-idempotent",
            "close-lapses-armed-pull",
            "close-clears-tid-binding",
            "foreign-tid-close-busy",
            "non-next-op-lapses-pull",
            "err-reply-lapses-pull",
        ] {
            assert!(cases.contains(name), "v3 case {name} missing");
        }
        let expected = read_anchor(TCG_EXPECTED);
        assert_eq!(expected.matches("\tPASS").count(), 28);
        assert!(expected.contains("device-err-recovery\tPASS\tn/a-wire:term-payload,post-term"));
        assert!(expected.contains("summary\tpass=28 fail=0 skip=0"));
        assert!(expected.contains("verdict=PASS"));
    }

    /// The trait surface and every implementation carry the v3 ops —
    /// `close` (the bound sender's teardown) and `foreign_close` (the
    /// second-tid close on the door wire).
    #[test]
    fn link_surface_gains_close_ops() {
        let link = flat(&read_anchor(LINK));
        assert!(link.contains("fnclose(&mutself)->Result<u64,LinkError>;"));
        assert!(link.contains("fnforeign_close(&mutself)->Result<u64,LinkError>;"));
        let loopback = flat(&read_anchor(LOOPBACK));
        assert!(loopback.contains("fnclose(&mutself)->Result<u64,LinkError>{"));
        assert!(loopback.contains("fnforeign_close(&mutself)->Result<u64,LinkError>{"));
        let client = flat(&read_anchor(CLIENT));
        assert!(client.contains("fnclose(&mutself)->Result<u64,LinkError>{"));
        assert!(client.contains("fnforeign_close(&mutself)->Result<u64,LinkError>{"));
    }

    /// The loopback model carries the provable pieces: `close_reply`
    /// (open-epoch clear / dead-epoch idempotent ACK / foreign busy),
    /// the provider-side pull cursor, and the three mutations each v3
    /// leg is proven against.
    #[test]
    fn loopback_models_close_and_pull_lapse() {
        let lb = flat(&read_anchor(LOOPBACK));
        for needle in [
            "pubfnclose_reply(&mutself,sender_tid:u64)->u64{",
            "NoBusyOnForeignClose",
            "StrictClose",
            "StickyPull",
            "pull_off:usize",
            "pull_len:usize",
            "msg[0]!=d3::D3_OP_NEXT&&self.mutation!=Mutation::StickyPull",
        ] {
            assert!(lb.contains(needle), "loopback model missing {needle}");
        }
        // F-30-05-5: the image alphabet widened past period-256.
        assert!(
            lb.contains("^(index>>8))asu8"),
            "image_byte must fold index>>8 — the period-256 blindness fix"
        );
    }

    /// Each new mutation is proven by a host test asserting the
    /// matching v3 case fails (the P30-R7 doctrine).
    #[test]
    fn mutations_carry_proof_tests() {
        let tests = read_anchor(TESTS);
        for needle in [
            "foreign_close_ack_fails_busy_case",
            "strict_close_fails_idempotent_leg",
            "sticky_pull_fails_lapse_legs",
        ] {
            assert!(tests.contains(needle), "mutation proof test {needle} missing");
        }
    }

    /// The TCG client runs the foreign legs off ONE persistent sibling
    /// — the domain spec mints a single provider-TCB slot, so the
    /// parked thread serves HELLO and CLOSE both via the RSP/REQ
    /// notification pair.
    #[test]
    fn tcg_client_foreign_sibling_and_close() {
        let client = flat(&read_anchor(CLIENT));
        for needle in [
            "fnforeign_op_thread()->!",
            "DOMAIN_SERVICE_RSP_NOTIF_SLOT",
            "wait(DOMAIN_SERVICE_RSP_NOTIF_SLOT)",
            "signal(DOMAIN_SERVICE_REQ_NOTIF_SLOT)", /* Re-aim (merge-w13-guest-oom union): ipc-fase4 dropped the two-arg signal(slot,word) form -- client wakes the door with the one-arg badged-slot call */
            "FOREIGN_REQ",
            "call_words(self.provider_ep,&[d3::D3_OP_CLOSE",
            "self.foreign_spawned=true",
        ] {
            assert!(client.contains(needle), "client missing {needle}");
        }
        // The runner's typed-busy count gate moved to two: the 30.5
        // foreign-tid HELLO plus the 31.7 foreign-tid CLOSE.
        let runner = flat(&read_anchor(RUNNER));
        assert!(
            runner.contains("$busy_n\"-eq2]];then"),
            "the busy gate must expect the two typed-busy legs"
        );
    }
}
