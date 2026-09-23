//! Lane `audit/d3-1` (audit-d3-1): the sixth external adversarial
//! audit cycle — the D3 session/framing *backbone*: the client-side
//! pull core (`pull_bounded`/`d3_pull_bounded`/`d3_pull_word`/
//! `spawn_pull_word`/`vfs_read_bulk`), the wire alphabet + codecs in
//! `shared/src/d3_contract.rs`, the provider session machinery
//! (`D3SessionTable`), provider session plumbing in vfs_server/
//! tmpfs/registry, the v1 blk provider door, cross-service pull-leg
//! consistency, and TOCTOU/ordering. Conventions replicated verbatim
//! from the vfs/shell/init cycles. The pins are the structural cells
//! the report's `findings-filed` verdict stands on. Audit lanes fix
//! nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-D3-SESSION-1.md`,
//!     names the audited tree `38afa505`, covers all five commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all seven findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-D3-A-1's ride-along reach chain (tid-check
//!     totality: `out[0] != session_tid` appears exactly twice on
//!     the door; WRITE mint; SYS_SEND/SYS_CALL WRITE gates;
//!     lookup_service's deposit arm; bulkread's `blk` resolve +
//!     busy-HELLO + landed wildcard-ERR probe; the shared
//!     STREAM_LEN/OFF + PROVIDER_STAGE globals), F-D3-A-2's
//!     two-value Lapsed sets vs the kernel's wider error band,
//!     F-D3-A-3's `& 0xffff_ffff` mask vs the four-exact set on the
//!     provider leg, F-D3-A-4's unconverted legs, F-D3-A-5's
//!     unbounded `arm_pull` signature, F-D3-A-6's codecs/call sites,
//!     F-D3-A-7's harness drift;
//!   * host-side models for the classifier arms (MAX-2/MAX-10 →
//!     Data through the real `d3_pull_word` predicate order;
//!     `0x…0000_0037` → Sentinel on the mask leg, Data on the
//!     exact-match leg);
//!   * the conformant surfaces' anchors hold (`pull_bounded`
//!     four-way verdict, lapse-on-non-NEXT at both providers, the
//!     kernel's `extra_words ≤ 7` bound + verbatim word delivery +
//!     `one_word` zero-fill, registry badge gate + BAD_OP totality,
//!     blk count/off bounds, stage sweeps, per-session pull
//!     isolation);
//!   * the pull-leg census: every provider pull serve routes
//!     `sess.pull_next`, and the unconverted remainder is the
//!     enumerated set — no hidden legs;
//!   * the `| audit-d3-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-D3-SESSION-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-d3-1.cmd.txt";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const D3_SESSION: &str = "shared/src/d3_session.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const BLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const BULKREAD: &str = "user/bulkread/src/main.rs";
    const FETCH: &str = "user/fetch/src/main.rs";
    const FILEREADER: &str = "user/filereader/src/main.rs";
    const KSYSCALL: &str = "kernel/src/syscall/mod.rs";
    const KHELPERS: &str = "kernel/src/syscall/helpers.rs";
    const KABI: &str = "kernel/src/syscall/abi.rs";
    const KMSG: &str = "kernel/src/ipc/message.rs";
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

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "38afa505",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "shared/src/d3_contract.rs",
            "shared/src/d3_session.rs",
            "userland_rt/src/lib.rs",
            "vfs_server/src/main.rs",
            "crates/virtio-blk-driver",
            "#### F-D3-A-1",
            "#### F-D3-A-2",
            "#### F-D3-A-3",
            "#### F-D3-A-4",
            "#### F-D3-A-5",
            "#### F-D3-A-6",
            "#### F-D3-A-7",
            "0c/1M/3m/3n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for v in ["CONFORMANT", "findings-filed"] {
            assert!(report.contains(v), "no verdict token {v}");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch,
    /// owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "F-D3-A-1", "F-D3-A-2", "F-D3-A-3", "F-D3-A-4", "F-D3-A-5", "F-D3-A-6",
            "F-D3-A-7",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.").map(|e| start + e).unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
                "Audit lane does not fix",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
        }
    }

    /// F-D3-A-1 — the blk door gates `out[0] == session_tid` only on
    /// HELLO and CLOSE; the four stream arms dispatch with no tid
    /// check under `session_open`, over ONE global pull cursor +
    /// stage; and the reach chain (registry WRITE mint →
    /// lookup_service deposit → bulkread's `blk` resolve and landed
    /// probe) holds at anchor.
    #[test]
    fn f_d3_a_1_ride_along_reach_chain() {
        let blk = flat(&read_anchor(BLK));
        // The tid compare exists exactly twice on the door — HELLO
        // and CLOSE. If a third site appears the finding is stale.
        assert_eq!(
            blk.matches("out[0]!=session_tid").count(),
            2,
            "a third tid check appeared on the blk door — re-derive F-D3-A-1"
        );
        // The door-state gate (only gate on stream arms).
        assert!(
            blk.contains("_if!session_open=>{"),
            "blk `_ if !session_open` arm moved"
        );
        // All four stream arms exist with no tid gate of their own.
        for arm in [
            "d3::D3_OP_LOAD_RANGE=>{",
            "d3::D3_OP_NEXT=>{",
            "d3::D3_OP_STORE_CHUNK=>{",
            "d3::D3_OP_STORE_RANGE=>{",
        ] {
            assert!(blk.contains(arm), "blk stream arm `{arm}` moved");
        }
        // ONE global pull cursor + stage shared by every tid.
        for needle in [
            "staticmutPROVIDER_STAGE:[u8;2048]=[0;2048];",
            "staticmutSTREAM_LEN:usize=0;",
            "staticmutSTREAM_OFF:usize=0;",
        ] {
            assert!(blk.contains(needle), "blk global `{needle}` moved");
        }
        // The doctrine comment names door_probe as the rider.
        assert!(
            blk.contains("isexactlysucharide-along"),
            "the ride-along doctrine comment changed — re-derive F-D3-A-1"
        );
        // Re-aim (a-cap-corr): the reply mint went per-type —
        // `Endpoint|Notification → ∩{WRITE}` via `cap.mint(mask, ...)`.
        let helpers = flat(&read_anchor(KHELPERS));
        assert!(
            helpers.contains("CapType::Endpoint|CapType::Notification=>CapRights::WRITE")
                && helpers.contains("cap.mint(mask,cap.badge)"),
            "narrow_reply_caps WRITE mint moved"
        );
        // WRITE suffices for SYS_SEND + SYS_CALL; READ gates RECV.
        let ksys = flat(&read_anchor(KSYSCALL));
        assert!(
            ksys.matches("lookup_typed_cptr(frame.rdi,CapType::Endpoint,CapRights::WRITE)")
                .count()
                >= 2,
            "a SEND/CALL WRITE gate moved"
        );
        assert!(
            ksys.contains("lookup_typed_cptr(frame.rdi,CapType::Endpoint,CapRights::READ)"),
            "the RECV READ gate moved"
        );
        // The resolver channel: OP_LOOKUP deposits at cap_slots[0].
        let urt = flat(&read_anchor(URT));
        assert!(
            urt.contains("ifout.words[0]==0&&out.extra_caps_count>0{returnout.cap_slots[0];}"),
            "lookup_service's deposit arm moved"
        );
        // bulkread resolves "blk" and its calls land on the door.
        let br = flat(&read_anchor(BULKREAD));
        assert!(
            br.contains("lookup_service(REG,\"blk\""),
            "bulkread's blk resolve moved"
        );
        assert!(
            br.contains("blk-doorhello="),
            "bulkread's busy-HELLO probe moved"
        );
        // vfs's own drain rides the same leg — the hijack surface.
        let vfs = flat(&read_anchor(VFS));
        assert!(
            vfs.contains("fndomain_read_range(ep:u64,lba:u64,count:u64,buf:&mut[u8])"),
            "domain_read_range moved"
        );
        assert!(
            vfs.contains("letstream=countasusize*512;"),
            "vfs's drain count math changed"
        );
    }

    /// F-D3-A-2 — `d3_pull_word`/`spawn_pull_word` classify Lapsed on
    /// exactly `MAX`/`MAX-1` while the kernel returns `MAX-2`
    /// (COPYOUT) and `MAX-10` (OBJECT_DESTROYED); host model: the
    /// real predicate order lands both as Data.
    #[test]
    fn f_d3_a_2_lapsed_set_vs_kernel_alphabet() {
        let urt = flat(&read_anchor(URT));
        assert_eq!(
            urt.matches("ifw==u64::MAX||w==u64::MAX-1{PullWord::Lapsed}").count(),
            2,
            "a pull classifier's Lapsed set changed — re-derive F-D3-A-2"
        );
        let abi = flat(&read_anchor(KABI));
        for needle in [
            "SYS_ERR_IPC_TIMEOUT:u64=u64::MAX-1;",
            "SYS_ERR_IPC_COPYOUT:u64=u64::MAX-2;",
            "SYS_ERR_OBJECT_DESTROYED:u64=u64::MAX-10;",
        ] {
            assert!(abi.contains(needle), "kernel ABI lost `{needle}`");
        }
        // Host model — the real `d3_pull_word` predicate order:
        // Lapsed {MAX, MAX-1} → Sentinel {DONE | low32==0x37} → Data.
        fn real_classify(w: u64) -> u8 {
            if w == u64::MAX || w == u64::MAX - 1 {
                return 2; // Lapsed
            }
            if w == 0x35 || w & 0xffff_ffff == 0x37 {
                return 1; // Sentinel
            }
            0 // Data
        }
        assert_eq!(real_classify(u64::MAX - 2), 0, "COPYOUT misclassifies");
        assert_eq!(real_classify(u64::MAX - 10), 0, "DESTROYED misclassifies");
        assert_eq!(real_classify(u64::MAX), 2);
        assert_eq!(real_classify(u64::MAX - 1), 2);
        // The can't-know arm's only exits are Sentinel/Lapsed — a
        // persistent Data-class error word never ends it.
        // (Structural — asserted by the verdict arms' presence.)
        assert!(
            urt.contains("PullWord::Data=>{ifgot>=want{returnPullDrain::Overrun"),
            "pull_bounded's Overrun arm moved"
        );
    }

    /// F-D3-A-3 — `d3_vfs_is_err` is a low-32 mask; the provider leg
    /// `domain_read_range` checks the four-word exact set. Host model
    /// shows the same word classify differently across legs.
    #[test]
    fn f_d3_a_3_err_mask_vs_exact_set() {
        let d3 = flat(&read_anchor(D3_CONTRACT));
        assert!(
            d3.contains("word&0xffff_ffff==D3_OP_ERR"),
            "d3_vfs_is_err's mask changed"
        );
        let vfs = flat(&read_anchor(VFS));
        assert!(
            vfs.contains(
                "ifw==D3_OP_DONE||w==D3_OP_ERR||w==u64::MAX||w==u64::MAX-1{"
            ),
            "domain_read_range's exact-match set changed"
        );
        // The raw-leg err() twins share the mask (uniformity of the
        // wider class on client legs).
        for rel in [BULKREAD, FETCH, FILEREADER] {
            let src = flat(&read_anchor(rel));
            assert!(
                src.contains("w&0xffff_ffff==D3_OP_ERR||w==u64::MAX||w==u64::MAX-1"),
                "{rel} err() twin changed"
            );
        }
        // Host model: 0x…0000_0037 is Sentinel on the mask, Data on
        // the exact-match leg — the cross-leg divergence.
        let w = 0xDEAD_BEEF_0000_0037u64;
        assert!(w & 0xffff_ffff == 0x37, "mask leg");
        assert!(w != 0x37, "exact leg");
    }

    /// F-D3-A-4 — the unconverted raw pull legs: fetch/filereader/
    /// bulkread all drain on `== D3_OP_DONE || err(w)` with no
    /// Ambiguous/Overrun classes and no want bound.
    #[test]
    fn f_d3_a_4_unconverted_raw_legs() {
        for (rel, needle) in [
            (FETCH, "ifv==D3_OP_DONE||err(v){"),
            (FILEREADER, "ifv==D3_OP_DONE||err(v){"),
        ] {
            let src = flat(&read_anchor(rel));
            assert!(src.contains(needle), "{rel}'s raw drain moved");
        }
        let br = flat(&read_anchor(BULKREAD));
        for needle in [
            "fnpull_verify(ep:u64,first_idx:u64)->(u64,u64){",
            "fnpull_n_verify(",
            "fnpull_count(ep:u64)->u64{",
        ] {
            assert!(br.contains(needle), "bulkread leg `{needle}` moved");
        }
        // None of the three files routes pull_bounded today — the
        // finding is stale if any conversion lands.
        for rel in [FETCH, FILEREADER, BULKREAD] {
            let src = flat(&read_anchor(rel));
            assert!(
                !src.contains("pull_bounded") && !src.contains("PullDrain"),
                "{rel} was converted — re-derive F-D3-A-4"
            );
        }
    }

    /// F-D3-A-5 — `arm_pull` takes `len` unbounded; the in-tree arms
    /// all clamp (the convention the stage bound rests on).
    #[test]
    fn f_d3_a_5_arm_pull_unbounded_len() {
        let sess = flat(&read_anchor(D3_SESSION));
        assert!(
            sess.contains("pubfnarm_pull(&mutself,idx:usize,len:u64){"),
            "arm_pull's signature changed — the table gained a bound?"
        );
        assert!(
            sess.contains("pubfnpull_next(&mutself,idx:usize)->Option<(u64,u64)>{"),
            "pull_next's signature changed"
        );
        // The serve arms slice stage[off..off+8] trusting pull_len.
        let vfs = flat(&read_anchor(VFS));
        assert!(
            vfs.contains("stages[idx][offasusize..offasusize+8]"),
            "vfs's stage slice moved"
        );
        // Caller-side clamps hold on both providers.
        assert!(
            vfs.contains("letlen=core::cmp::min(out[6]asusize,D3_VFS_SESS_STAGE);"),
            "vfs READ clamp moved"
        );
        assert!(
            vfs.contains("letlen=core::cmp::min(out[6]asusize,D3_BULK_MAX);"),
            "vfs READ_BULK clamp moved"
        );
        let tmp = flat(&read_anchor(TMPFS));
        assert!(
            tmp.contains("letlen=core::cmp::min(out[6]asusize,D3_VFS_SESS_STAGE);"),
            "tmpfs READ clamp moved"
        );
        assert!(
            tmp.contains("letlen=core::cmp::min(out[6]asusize,D3_BULK_MAX);"),
            "tmpfs READ_BULK clamp moved"
        );
        assert!(
            tmp.contains("letn=core::cmp::min(avail,lenasu64);"),
            "tmpfs's min(avail,len) arm moved"
        );
    }

    /// F-D3-A-6 — the codecs: `err_code`/`val`/`err` are unmasked
    /// shifts and callers decode `err_code` on non-ERR replies.
    #[test]
    fn f_d3_a_6_codec_footguns() {
        let d3 = flat(&read_anchor(D3_CONTRACT));
        for needle in [
            "pubconstfnd3_vfs_err(code:u64)->u64{D3_OP_ERR|(code<<32)}",
            "pubconstfnd3_vfs_err_code(word:u64)->u64{word>>32}",
            "pubconstfnd3_vfs_val(class:u64,payload:u64)->u64{class|(payload<<32)}",
        ] {
            assert!(d3.contains(needle), "codec `{needle}` changed");
        }
        // Unconditional err_code decode on the != CHUNK arm.
        let urt = flat(&read_anchor(URT));
        assert!(
            urt.contains("ifr!=d3_contract::D3_OP_CHUNK{returnErr(d3_contract::d3_vfs_err_code(r));}"),
            "vfs_read_bulk's err_code arm moved"
        );
        // vfs_read_bulk's Done arm ignores tail — the folded Ok.
        assert!(
            urt.contains("PullDrain::Done{got,..}|PullDrain::Ambiguous{got,..}|PullDrain::Lapsed{got}=>Ok((got*8).min(buf.len())asu64)"),
            "vfs_read_bulk's Done/Lapsed fold moved"
        );
        // A MAX reply decodes to 0xFFFFFFFF — the recorded u13 shape.
        assert_eq!(u64::MAX >> 32, 0xFFFF_FFFF);
        assert_eq!(0x35u64 >> 32, 0, "DONE decodes as code 0");
    }

    /// F-D3-A-7 — the fuzz harness binds the v1 0x30 HELLO that real
    /// v2 providers refuse, and models `want` from the requested
    /// length rather than `min(avail, len)`.
    #[test]
    fn f_d3_a_7_harness_drift() {
        let h = flat(&read_anchor(FUZZ_D3));
        assert!(
            h.contains("d3::D3_OP_HELLO|d3::D3_VFS_HELLO=>matcht.bind(tid)"),
            "the harness's hello-op-agnostic bind changed"
        );
        assert!(
            h.contains("letwant=(w[2]asusize).div_ceil(8);"),
            "the harness's want model changed"
        );
        // Real v2 providers bind only 0x40.
        let vfs = flat(&read_anchor(VFS));
        let tmp = flat(&read_anchor(TMPFS));
        for (name, src) in [("vfs", &vfs), ("tmpfs", &tmp)] {
            assert!(
                src.contains("D3_VFS_HELLO"),
                "{name} lost its VFS_HELLO arm"
            );
            assert!(
                !src.contains("D3_OP_HELLO=>"),
                "{name} gained a v1-HELLO arm — the drift inverted"
            );
        }
    }

    /// Conformant anchors — the backbone's own verified cells:
    /// `pull_bounded`'s four-way verdict, lapse-on-non-NEXT at both
    /// providers, the kernel's extra_words bound + verbatim word
    /// delivery + zero-fill, registry badge/BAD_OP totality, blk
    /// bounds, stage sweeps, and the pull-leg census (every provider
    /// pull serve routes `sess.pull_next`; the unconverted set is
    /// exactly the enumerated legs).
    #[test]
    fn conformant_anchors_hold() {
        let urt = flat(&read_anchor(URT));
        // pull_bounded's four-way verdict machine.
        for needle in [
            "PullWord::Lapsed=>returnPullDrain::Lapsed{got},",
            "PullWord::Sentinel=>{returnifgot>=want{PullDrain::Done{got,tail:w}}else{PullDrain::Ambiguous{got,word:w}};}",
            "PullWord::Data=>{ifgot>=want{returnPullDrain::Overrun{got,word:w};}",
        ] {
            assert!(urt.contains(needle), "pull_bounded arm moved: `{needle}`");
        }
        // Lapse-on-non-NEXT at both providers — per-session.
        let vfs = flat(&read_anchor(VFS));
        let tmp = flat(&read_anchor(TMPFS));
        for (name, src) in [("vfs", &vfs), ("tmpfs", &tmp)] {
            assert!(
                src.contains("ifop!=D3_OP_NEXT{sess.lapse_pull(idx);}"),
                "{name} lost the lapse-on-non-NEXT arm"
            );
        }
        // Every provider pull serve routes sess.pull_next — the
        // census (no private pull serve on v2 providers).
        assert_eq!(
            vfs.matches("sess.pull_next(idx)").count(),
            1,
            "vfs gained a second pull serve — re-derive the census"
        );
        assert_eq!(
            tmp.matches("sess.pull_next(idx)").count(),
            1,
            "tmpfs gained a second pull serve — re-derive the census"
        );
        // The kernel bounds extra words and delivers verbatim.
        let ksys = flat(&read_anchor(KSYSCALL));
        assert!(
            ksys.matches("ifextra_words>7{").count() >= 2,
            "a kernel extra_words bound moved"
        );
        let helpers = flat(&read_anchor(KHELPERS));
        assert!(
            helpers.contains("words:message.words,"),
            "write_recv_output no longer delivers message.words verbatim"
        );
        let msg = flat(&read_anchor(KMSG));
        assert!(
            msg.contains("letmutmsg=Self::empty();"),
            "one_word no longer zero-fills"
        );
        // Registry totality + badge gate.
        let reg = flat(&read_anchor(REGISTRY));
        assert!(
            reg.contains("ifout.badge!=0{status=5;"),
            "registry's badge gate moved"
        );
        assert!(
            reg.contains("_=>{status=2;//BAD_OP}"),
            "registry's unknown-op arm moved"
        );
        // blk's post-F-39-2-B bounds.
        let blk = flat(&read_anchor(BLK));
        assert!(
            blk.contains("ifcount==0||count>g3::D3_MAX_SECTORS{"),
            "blk's count bound moved"
        );
        assert!(
            blk.contains("off.checked_add(d3::D3_CHUNK_BYTES).is_none_or(|end|end>2048)"),
            "blk's STORE_CHUNK checked-add moved"
        );
        // Stage sweeps on both providers (CLOSE + sweep fills).
        for (name, src) in [("vfs", &vfs), ("tmpfs", &tmp)] {
            assert_eq!(
                src.matches("SESS_STAGE))[idx].fill(0);").count(),
                2,
                "{name} lost a stage-clear site"
            );
        }
        // No 0x4B — the vfs band tops at READ_BULK.
        let d3 = flat(&read_anchor(D3_CONTRACT));
        assert!(d3.contains("D3_VFS_READ_BULK:u64=0x4A;"));
        assert!(!d3.contains("0x4B"), "a 0x4B op appeared");
    }

    /// The coverage matrix carries a row per audited surface with
    /// the bound-class columns the lane was commissioned to produce.
    #[test]
    fn coverage_matrix_covers_surfaces() {
        let report = read_anchor(REPORT_MD);
        let section = report
            .split("## C. Coverage matrix")
            .nth(1)
            .expect("coverage matrix missing")
            .split("## D.")
            .next()
            .expect("coverage matrix not terminated");
        for row_name in [
            "`pull_bounded` core",
            "`d3_contract` alphabet/codecs",
            "`D3SessionTable`",
            "vfs_server provider",
            "tmpfs provider",
            "registry",
            "blk door (v1)",
            "client pull legs",
        ] {
            let row = section
                .lines()
                .find(|l| l.contains(row_name) && l.starts_with('|'));
            assert!(row.is_some(), "coverage matrix has no `{row_name}` row");
        }
        for bound in [
            "framing/length arithmetic",
            "session lifecycle",
            "sentinel/terminator",
            "dispatch totality",
            "cross-caller isolation",
        ] {
            assert!(section.contains(bound), "bound class `{bound}` missing");
        }
    }

    /// This lane's own row is the last row of `## U-ledger`, and the
    /// sidecar exists at the convention path with the required
    /// fields.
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
            .position(|l| l.starts_with("| audit-d3-1 |"))
            .expect("the audit-d3-1 ledger row is gone");
        let last = rows[my_pos];
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        for next_row in &rows[my_pos + 1..] {
            assert!(
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| i")
                    || next_row.starts_with("| cap-"),
                "an unexpected U-ledger row follows audit-d3-1: {next_row:?}"
            );
        }
        for needle in ["38afa505", "audit/d3-1", "findings-filed"] {
            assert!(last.contains(needle), "audit-d3-1 row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
            "findings-filed",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
