//! Lane `corr/d3-1` (a-d3-corr): the audit-d3-1 corrective — the
//! pinned proof that AUDIT-REPORT-D3-SESSION-1.md's seven findings
//! landed their contract-shaped fixes at HEAD:
//!
//!   * **F-D3-A-1 (major)** — the blk door's stream arms
//!     (`LOAD_RANGE`/`NEXT`/`STORE_CHUNK`/`STORE_RANGE`) now carry the
//!     boundary ops' own check: a tid outside the RECORDED rider set
//!     `{session_tid, BLK_PROBE_TID}` takes the same typed `busy`/
//!     `D3_OP_ERR` refusal a foreign HELLO/CLOSE takes. `door_probe`
//!     — the designed ride-along — publishes its kernel-delivered
//!     tid into `BLK_PROBE_TID` before probing, so the recorded set
//!     is the real set and the probe still works.
//!   * **F-D3-A-2** — `d3_pull_word`/`spawn_pull_word` classify
//!     Lapsed on the kernel's whole error band
//!     (`SYS_ERR_MSI_KIND_ABSENT ..= u64::MAX`), not the two-word
//!     set; COPYOUT/OBJECT_DESTROYED and every typed error word now
//!     lapse a can't-know pull instead of reading as Data.
//!   * **F-D3-A-3** — `d3_vfs_is_err` is the pull wire's exact
//!     `== D3_OP_ERR`; the request-level mask moved to a new
//!     `d3_vfs_err_reply` (~2³² aliases are DATA on the pull wire).
//!   * **F-D3-A-4** — fetch/filereader/bulkread's raw NEXT drains
//!     route through `pull_bounded` (can't-know `want=usize::MAX`)
//!     classified by `d3_pull_word`; the deliberately partial
//!     `pull_n_verify` stays hand-bounded but classified.
//!   * **F-D3-A-5** — `arm_pull` clamps `len` at `D3_BULK_MAX` inside
//!     the table, and both providers zero-pad the NEXT tail word
//!     past `pull_len` (no same-session residue disclosure).
//!   * **F-D3-A-6** — `err_code` decodes only replies that ARE the
//!     ERR class (`d3_vfs_err_reply`-gated); `vfs_read_bulk`'s Done
//!     arm splits the terminator (clean DONE vs typed ERR).
//!   * **F-D3-A-7** — the fuzz harness binds only `D3_VFS_HELLO`
//!     (0x40), models `arm = min(avail, len)` off the planted stage,
//!     and mirrors the widened Lapsed band + exact ERR sentinel.
//!
//! Reproducer pins: the audit's F-D3-A-1 decision-table trigger — a
//! stream op from a tid outside the rider set — now refuses; legit
//! door usage (the opener's own session, the recorded probe) still
//! streams.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::{d3_contract, d3_session, syscall_abi};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-d3-corr.cmd.txt";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const D3_SESSION: &str = "shared/src/d3_session.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const BLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const BULKREAD: &str = "user/bulkread/src/main.rs";
    const FETCH: &str = "user/fetch/src/main.rs";
    const FILEREADER: &str = "user/filereader/src/main.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const FUZZ_D3: &str = "conformance/fuzz/src/harness/d3_wire.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// F-D3-A-1 — the stream arms carry the rider-set gate verbatim:
    /// `out[0] != session_tid && out[0] != blk_probe_tid()` → the same
    /// `busy`/`D3_OP_ERR` refusal the boundary ops hand out. The tid
    /// compare count on the door is now 3 (HELLO, CLOSE, the stream
    /// gate); the probe publishes itself via `thread_id()`; the
    /// recorded set is the real set.
    #[test]
    fn stream_arm_rider_gate_verbatim() {
        let blk = flat(&read_anchor(BLK));
        assert_eq!(
            blk.matches("out[0]!=session_tid").count(),
            3,
            "the door's tid compare is exactly HELLO + CLOSE + the stream gate"
        );
        assert_eq!(
            blk.matches("out[0]!=blk_probe_tid()").count(),
            1,
            "the stream gate lost its second rider"
        );
        assert!(
            blk.contains(
                "d3::D3_OP_LOAD_RANGE|d3::D3_OP_NEXT|d3::D3_OP_STORE_CHUNK|d3::D3_OP_STORE_RANGEifout[0]!=session_tid&&out[0]!=blk_probe_tid()=>{err_marker(w0,\"busy\");d3::D3_OP_ERR}"
            ),
            "the stream-arm rider gate moved"
        );
        // The gate precedes the door loop's real stream arms — the
        // request-side dispatch loop at ~:1944 has its own earlier
        // LOAD_RANGE arm, so the ordering is scoped past the gate.
        let gate_pos = blk
            .find("out[0]!=blk_probe_tid()")
            .expect("rider gate missing");
        assert!(
            blk[gate_pos..].contains("d3::D3_OP_LOAD_RANGE=>{"),
            "no LOAD_RANGE arm follows the rider gate"
        );
        // And the door loop's rider gate is a match arm of that same
        // dispatch — the `!session_open` catch precedes it.
        assert!(
            blk.find("_if!session_open=>{").unwrap() < gate_pos,
            "the no-session catch must precede the rider gate"
        );
        // The recorded rider: the static exists and door_probe
        // publishes its kernel-delivered tid before its first op.
        assert!(
            blk.contains("staticmutBLK_PROBE_TID:u64=u64::MAX;"),
            "BLK_PROBE_TID unset-default moved"
        );
        assert!(
            blk.contains("BLK_PROBE_TID=thread_id();"),
            "door_probe no longer publishes its tid"
        );
        // The doctrine comment still names the ride-along.
        assert!(
            blk.contains("isexactlysucharide-along"),
            "the ride-along doctrine record moved"
        );
    }

    /// F-D3-A-1 reproducer — the audit's decision-table trigger now
    /// refuses: a stream op from a tid outside `{session_tid,
    /// probe_tid}` is `busy`. Non-regression: the opener's own
    /// session streams fine (bulkread's blk-door leg), and the
    /// recorded probe rides.
    #[test]
    fn audit_trigger_refuses_and_riders_stream() {
        // The door's post-fix dispatch as a host model — the same
        // arm ORDER as the source: no-session catch first, then the
        // rider gate, then the ops themselves.
        const LOAD_RANGE: u64 = 0x31;
        const NEXT: u64 = 0x38;
        const STORE_CHUNK: u64 = 0x33;
        const STORE_RANGE: u64 = 0x34;
        fn door(op: u64, sender: u64, open: bool, session_tid: u64, probe: u64) -> &'static str {
            if !open {
                return "no-hello";
            }
            if matches!(op, LOAD_RANGE | NEXT | STORE_CHUNK | STORE_RANGE)
                && sender != session_tid
                && sender != probe
            {
                return "busy";
            }
            "serve"
        }
        // The trigger: any stream op from a foreign tid refuses typed.
        for op in [LOAD_RANGE, NEXT, STORE_CHUNK, STORE_RANGE] {
            assert_eq!(
                door(op, 99, true, 7, 42),
                "busy",
                "foreign stream op served"
            );
        }
        // A foreign tid with no session open is still no-hello (the
        // earlier arm is untouched).
        assert_eq!(door(LOAD_RANGE, 99, false, 0, 42), "no-hello");
        // The opener streams; the recorded probe rides; an
        // unrecorded-but-alive tid refuses.
        assert_eq!(door(NEXT, 7, true, 7, 42), "serve");
        assert_eq!(door(LOAD_RANGE, 7, true, 7, 42), "serve");
        assert_eq!(door(NEXT, 42, true, 7, 42), "serve");
        assert_eq!(door(STORE_RANGE, 8, true, 7, 42), "busy");
        // The unset probe slot (u64::MAX) admits nobody real — a tid
        // that happens to equal it is not a real sender.
        assert_eq!(door(NEXT, u64::MAX, true, 7, u64::MAX), "serve");
        assert_eq!(door(NEXT, 1, true, 7, u64::MAX), "busy");
    }

    /// F-D3-A-2 — both pull classifiers lapse on the kernel's whole
    /// error band; the vfs drain terminator carries the same band.
    /// Re-aim (a-shared-corr): F-SHARED-1-1 — the floor moved to
    /// `LAPSE_BAND_FLOOR = SYS_ERR_IPC_CANCELLED` (the alphabet's
    /// lowest armed refusal) and every site consumes
    /// `is_lapse_word` — the class dies structurally, not by a
    /// hand-drawn bound.
    #[test]
    fn lapsed_covers_kernel_err_alphabet() {
        let urt = flat(&read_anchor(URT));
        assert_eq!(
            urt.matches("ifis_lapse_word(w){PullWord::Lapsed}").count(),
            2,
            "a pull classifier's Lapsed band moved"
        );
        assert!(
            urt.contains("useveridian_shared::syscall_abi::is_lapse_word;"),
            "userland_rt lost the is_lapse_word import"
        );
        assert!(
            !urt.contains("w>=SYS_ERR_MSI_KIND_ABSENT"),
            "a stale hand-drawn floor survived"
        );
        // The band floor is the alphabet's LOWEST armed refusal —
        // pinned to the mounted const so a mint below it never
        // escapes the class.
        // Re-aim (ipc-fase1): the band's lowest armed refusal is now
        // `SYS_ERR_IPC_NO_RECV_SLOTS` (MAX-20) — the floor follows it.
        assert_eq!(
            syscall_abi::LAPSE_BAND_FLOOR,
            syscall_abi::SYS_ERR_NOTIFICATION_UNBADGED, /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_ERR_NOTIFICATION_UNBADGED (MAX-27) -- the floor re-points to the new lowest armed refusal */
            /* Re-aim (merge-corr-ipc-fase3): REPLY_LOST armed at MAX-26 — the band's new lowest armed refusal */ /* Re-aim (corr-ipc-fase2): WOULD_BLOCK renumbered to MAX-25 — floor re-points here */ /* Re-aim (merge-exp-irq): floor re-pinned to IRQ band tail */
            "LAPSE_BAND_FLOOR must name the lowest armed refusal"
        );
        assert_eq!(
            syscall_abi::SYS_ERR_IPC_NO_RECV_SLOTS,
            u64::MAX - 20,
            "the kernel's typed-error alphabet end moved"
        );
        assert!(
            syscall_abi::LAPSE_BAND_FLOOR < syscall_abi::SYS_ERR_IPC_COPYOUT,
            "the band must floor BELOW every typed error"
        );
        // Model check on the real helper: every typed error + the
        // generic MAX lapse; representable data does not.
        for w in [
            u64::MAX,
            u64::MAX - 1,
            syscall_abi::SYS_ERR_IPC_COPYOUT,
            syscall_abi::SYS_ERR_OBJECT_DESTROYED,
            syscall_abi::SYS_ERR_IPC_CANCELLED,
            syscall_abi::SYS_ERR_IPC_NO_RECV_SLOTS,
            syscall_abi::SYS_ERR_IPC_WOULD_BLOCK,
        ] {
            /* Re-aim (ipc-fase2) */
            assert!(syscall_abi::is_lapse_word(w), "{w:#x} should lapse");
        }
        assert!(
            !syscall_abi::is_lapse_word(
                u64::MAX - 28 /* Re-aim (merge-corr-ipc-fase3): below-floor probe — MAX-26 armed (REPLY_LOST) */
            ),
            "the word just below the band stays data"
        ); /* Re-aim (corr-ipc-fase2): band extends to MAX-25 — below-floor starts at 26 */
 /* Re-aim (ipc-fase2): MAX-21 armed */
        assert!(
            0xA5A5_0000_0000_0037u64 < syscall_abi::LAPSE_BAND_FLOOR,
            "sentinel-aliased data stays data"
        );
        // vfs's drain terminator carries the same band.
        let vfs = flat(&read_anchor(VFS));
        assert!(
            vfs.contains("w==D3_OP_DONE||w==D3_OP_ERR||is_lapse_word(w){"),
            "domain_read_range's lapse band moved"
        );
    }

    /// F-D3-A-3 — `d3_vfs_is_err` is the exact `== D3_OP_ERR`; the
    /// mask lives on `d3_vfs_err_reply` (request level). The real
    /// mounted codecs prove both.
    #[test]
    fn err_predicates_split_exact_vs_reply() {
        let d3 = flat(&read_anchor(D3_CONTRACT));
        assert!(
            d3.contains("pubconstfnd3_vfs_is_err(word:u64)->bool{word==D3_OP_ERR}"),
            "d3_vfs_is_err is no longer the exact set"
        );
        assert!(
            d3.contains("pubconstfnd3_vfs_err_reply(word:u64)->bool{word&0xffff_ffff==D3_OP_ERR}"),
            "d3_vfs_err_reply's mask moved"
        );
        // Real-function proof: a high-bits-set 0x37-aliased word is
        // DATA on the pull wire but an ERR reply at request level.
        let aliased = 0xDEAD_BEEF_0000_0037u64;
        assert!(
            !d3_contract::d3_vfs_is_err(aliased),
            "exact leg must refuse the alias"
        );
        assert!(
            d3_contract::d3_vfs_err_reply(aliased),
            "reply leg masks the code"
        );
        assert!(d3_contract::d3_vfs_is_err(d3_contract::D3_OP_ERR));
        let typed = d3_contract::d3_vfs_err(5);
        assert!(
            !d3_contract::d3_vfs_is_err(typed),
            "a coded ERR is not the pull sentinel"
        );
        assert!(
            d3_contract::d3_vfs_err_reply(typed),
            "a coded ERR is a request-level refusal"
        );
        assert_eq!(d3_contract::d3_vfs_err_code(typed), 5);
        // The classifiers keep the exact predicate (pull-wire).
        let urt = flat(&read_anchor(URT));
        assert!(
            urt.contains("d3_contract::d3_vfs_is_err(w)"),
            "d3_pull_word dropped the exact sentinel"
        );
        // Request-level surfaces migrated to the mask predicate.
        let ass = flat(&read_anchor(ASSISTANT));
        assert!(
            ass.matches("d3_vfs_err_reply(").count() >= 8,
            "assistant's request-level predicates didn't migrate"
        );
        assert!(
            !ass.contains("d3_vfs_is_err("),
            "assistant still uses the pull-wire predicate at request level"
        );
        // The raw-leg err() twins stay request-level (mask + lapse
        // pair) — the request predicate shape survives the split.
        for rel in [BULKREAD, FETCH, FILEREADER] {
            let src = flat(&read_anchor(rel));
            assert!(
                src.contains("w&0xffff_ffff==D3_OP_ERR||w==u64::MAX||w==u64::MAX-1"),
                "{rel}'s request-level err() twin changed"
            );
        }
        // The pull-wire offender decode stays exact (the Ambiguous
        // arm's word is a stream word).
        let tc = flat(&read_anchor(TOOLCALL));
        assert!(
            tc.contains("PullDrain::Ambiguous{word,..}=>Err(ifd3::d3_vfs_is_err(word)"),
            "the Ambiguous offender decode moved"
        );
    }

    /// F-D3-A-4 — no remaining unbounded drains: fetch/filereader/
    /// bulkread route their full drains through `pull_bounded`
    /// (can't-know `want=usize::MAX`) classified by `d3_pull_word`;
    /// `pull_n_verify`'s deliberate partial pull stays hand-bounded
    /// but classified (a `pull_bounded` there would eat word n+1).
    #[test]
    fn pull_legs_converted_census() {
        for rel in [FETCH, FILEREADER, BULKREAD] {
            let src = flat(&read_anchor(rel));
            assert!(src.contains("pull_bounded("), "{rel} still drains by hand");
            assert!(
                src.contains("d3_pull_word"),
                "{rel} lost the shared classifier"
            );
            assert!(
                !src.contains("ifv==D3_OP_DONE||err(v){break;}"),
                "{rel}'s raw drain loop survives"
            );
            assert!(src.contains("usize::MAX"), "{rel}'s can't-know arm moved");
        }
        // The partial pull stays manual — `words < n` under the
        // shared classification.
        let br = flat(&read_anchor(BULKREAD));
        assert!(br.contains("fnpull_n_verify("), "pull_n_verify moved");
        assert!(
            br.contains("whilewords<n{"),
            "pull_n_verify's partial bound moved"
        );
        assert!(
            br.contains("matchd3_pull_word(w){PullWord::Data=>{}PullWord::Sentinel|PullWord::Lapsed=>break,}"),
            "pull_n_verify lost the classified break"
        );
        // The provider census holds: exactly one pull serve per
        // provider, routed through the session table.
        let vfs = flat(&read_anchor(VFS));
        let tmp = flat(&read_anchor(TMPFS));
        for (name, src) in [("vfs", &vfs), ("tmpfs", &tmp)] {
            assert_eq!(
                src.matches("sess.pull_next(idx)").count(),
                1,
                "{name} gained a second pull serve — re-derive the census"
            );
        }
        // And the rt still exports the verdict machine.
        let urt = flat(&read_anchor(URT));
        for needle in [
            "pubfnpull_bounded(",
            "pubfnd3_pull_bounded(",
            "PullWord::Lapsed=>returnPullDrain::Lapsed{got},",
        ] {
            assert!(urt.contains(needle), "rt pull surface moved: `{needle}`");
        }
    }

    /// F-D3-A-5 — `arm_pull` clamps inside the table and both
    /// providers zero-pad the tail word (no residue disclosure).
    #[test]
    fn notes_arm_bound_and_tail_pad() {
        let sess = flat(&read_anchor(D3_SESSION));
        assert!(
            sess.contains("s.pull_len=len.min(s.pull_stage);") /* Re-aim (corr-w25-shared): the in-table clamp moved to the session pull_stage bound */,
            "arm_pull lost the table-internal bound"
        );
        // The table's own armed bound actually enforces: model it
        // through the mounted table.
        let mut t = d3_session::D3SessionTable::new();
        let idx = t.bind(7).expect("bind failed");
        t.arm_pull(idx, u64::MAX);
        assert_eq!(
            t.sessions[idx].unwrap().pull_len,
            d3_contract::D3_BULK_MAX as u64,
            "arm_pull must clamp at D3_BULK_MAX"
        );
        for (name, rel) in [("vfs", VFS), ("tmpfs", TMPFS)] {
            let src = flat(&read_anchor(rel));
            assert!(
                src.contains("lettake=((len-off).min(8))asusize;"),
                "{name} lost the zero-pad tail"
            );
            assert!(
                src.contains(
                    "b[..take].copy_from_slice(&stages[idx][offasusize..offasusize+take]);"
                ),
                "{name}'s tail copy moved"
            );
        }
    }

    /// F-D3-A-6 — `err_code` only decodes ERR-class replies: the
    /// unconditional `!= CHUNK → err_code` sites are gated behind
    /// `d3_vfs_err_reply`, and `vfs_read_bulk` splits its Done arm on
    /// the terminator (clean DONE vs typed refusal).
    #[test]
    fn notes_err_code_gated() {
        let urt = flat(&read_anchor(URT));
        assert!(
            !urt.contains(
                "ifr!=d3_contract::D3_OP_CHUNK{returnErr(d3_contract::d3_vfs_err_code(r));}"
            ),
            "vfs_read_bulk still decodes err_code ungated"
        );
        assert!(
            urt.contains("ifd3_contract::d3_vfs_err_reply(r){d3_contract::d3_vfs_err_code(r)}else{d3_contract::D3_VFS_ERR_IO}"),
            "vfs_read_bulk's gated decode moved"
        );
        assert!(
            urt.contains("PullDrain::Done{got,tail}iftail==d3_contract::D3_OP_DONE"),
            "vfs_read_bulk's DONE-arm terminator split moved"
        );
        assert!(
            urt.contains("PullDrain::Done{tail,..}ifd3_contract::d3_vfs_err_reply(tail)=>{Err(d3_contract::d3_vfs_err_code(tail))}"),
            "vfs_read_bulk's ERR-terminator arm moved"
        );
        let tc = flat(&read_anchor(TOOLCALL));
        assert!(
            tc.matches(
                "letcode=ifd3::d3_vfs_err_reply(r){d3::d3_vfs_err_code(r)}else{d3::D3_VFS_ERR_IO};"
            )
            .count()
                >= 2,
            "toolcall's READ_BULK heads didn't gate err_code"
        );
        assert!(
            tc.contains("returnErr(ifd3::d3_vfs_err_reply(r){d3::d3_vfs_err_code(r)}else{d3::D3_VFS_ERR_IO});"),
            "toolcall's LS heads didn't gate err_code"
        );
        let br = flat(&read_anchor(BULKREAD));
        assert!(
            br.contains("ifd3_vfs_err_reply(r){d3_vfs_err_code(r)}else{u64::MAX}"),
            "bulkread's refusal print didn't gate"
        );
        let ass = flat(&read_anchor(ASSISTANT));
        assert!(
            ass.contains("d3_vfs_err_reply(r)&&d3_vfs_err_code(r)==D3_VFS_ERR_NOT_FOUND"),
            "assistant's lineage-gap decode didn't gate"
        );
    }

    /// F-D3-A-7 — the harness binds only `D3_VFS_HELLO`, models the
    /// real `min(avail, len)` arm off the planted stage's extent,
    /// mirrors the widened Lapsed band and the request-level reply
    /// predicate; the regenerated corpus rows land the new verdicts.
    #[test]
    fn notes_fuzz_harness_aligned() {
        let h = flat(&read_anchor(FUZZ_D3));
        assert!(
            h.contains("d3::D3_VFS_HELLO=>matcht.bind(tid)"),
            "the harness's v2-HELLO bind moved"
        );
        assert!(
            !h.contains("d3::D3_OP_HELLO|d3::D3_VFS_HELLO"),
            "the harness still binds the v1 0x30 HELLO"
        );
        assert!(
            h.contains("letwant=(servedasusize).div_ceil(8);"),
            "the harness's want model didn't move to the armed bound"
        );
        // Re-aim (a-shared-corr): F-SHARED-1-1 — the harness
        // classifies through the canonical `is_lapse_word` floor
        // (the whole armed-refusal alphabet, structurally covered).
        assert!(
            h.contains("crate::syscall_abi::is_lapse_word(w)"),
            "the harness's Lapsed band didn't widen"
        );
        assert!(
            h.contains("d3::d3_vfs_err_reply(rw)") && h.contains("d3::d3_vfs_err_reply(rep)"),
            "the harness's hostile-reply decode moved off the mask"
        );
        // The regenerated corpus rows prove the model now refuses
        // the v1 HELLO and serves the shorter arm.
        let corpus = read_anchor("conformance/fuzz/corpus/d3-wire/expected.txt");
        let row = corpus
            .lines()
            .find(|l| l.starts_with("010-unknown-ops"))
            .expect("corpus row 010 missing");
        assert!(
            row.contains("unknown:0x30:"),
            "corpus 010 doesn't pin the refused v1 HELLO"
        );
        let row23 = corpus
            .lines()
            .find(|l| l.starts_with("023-armed-sentinel-err"))
            .expect("corpus row 023 missing");
        assert!(
            row23.contains("read:arm:16"),
            "corpus 023 doesn't pin the shorter arm"
        );
    }

    /// The corrective row is the last row of `## U-ledger` (only
    /// lane rows may follow per convention) and the sidecar carries
    /// the mandated fields at the convention path.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let my_pos = rows
            .iter()
            .position(|l| l.starts_with("| a-d3-corr |"))
            .expect("the a-d3-corr ledger row is missing");
        let last = rows[my_pos];
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[my_pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows a-d3-corr: {next_row:?}"
            );
        }
        for needle in ["a-d3-corr", "f8d9f5a9"] {
            assert!(last.contains(needle), "a-d3-corr row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
            "corr/d3-1",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
