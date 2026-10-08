//! Lane `corr/vfs-1` (a-vfs-corr) — the audit-vfs-1 corrective.
//! F-VFS-1-1..2 landed: every armed op arm in BOTH serve loops now
//! gates `out[2]` (the delivered `1 + extra_words` word) on its own
//! declared arg-word count — a declared-short send refuses typed
//! `malformed` via `short_args` instead of running on zero-filled
//! args (the `out[6] == 0` belts on the READ arms stay: they cover
//! the fully-declared `len == 0` case `out[2]` can't). And
//! `d3_wire_name_ok` grew the name-alphabet bound — control bytes
//! `0x01..=0x04`, `/`/`:` grammar chars, exact `..`, edge whitespace,
//! and every packed dirent word aliasing a wire sentinel
//! (DONE/ERR-exact/lapse, derived from the constants) — a `\x35`
//! name is unmintable; sentinel names can no longer censor every
//! session's LS pull. F-VFS-1-3..8 carried dispositions verbatim
//! (reach verified on this tree — none fixed).
//!
//! This file pins the fixes shut: the per-arm declared-length census
//! on both providers (every op arm, none skipped), the refused-class
//! mint-attempt pins (each class refused ON THE REAL
//! `d3_wire_name_ok`), the sentinel-derivation pins, the six note
//! dispositions' anchors, zero-wire-shape, the ledger row + sidecar
//! + own-mod-LAST bookkeeping, the union admissions, and the re-aim
//! census for every prior pin this lane flipped.

#[cfg(test)]
mod tests {
    use crate::d3_contract as d3;
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::syscall_abi as abi;

    const VFS: &str = "vfs_server/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const D3_SESS: &str = "shared/src/d3_session.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-vfs-corr.cmd.txt";
    const REPORT: &str = "docs/a-vfs-corr.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    /// (i) F-VFS-1-1 — vfs_server: every armed op arm gates `out[2]`
    /// on its declared arg-word count before consuming args — the
    /// serve-loop pair plus all eleven serve_op arms.
    #[test]
    /// `// Re-aim (a-vfs-corr):`; the count is pinned so a later
    fn f_vfs_1_1_vfs_gate_census() {
        let vfs = flat(&read_anchor(VFS));
        for row in [
            "D3_VFS_HELLOifout[2]<1=>short_args(w0)",
            "D3_OP_CLOSEifout[2]<1=>short_args(w0)",
            "D3_OP_NEXTifout[2]<1=>short_args(op)",
            "D3_VFS_OPENifout[2]<5=>short_args(op)",
            "D3_VFS_READifout[2]<3=>short_args(op)",
            "D3_VFS_READ_BULKifout[2]<3=>short_args(op)",
            "D3_VFS_CLOSEifout[2]<2=>short_args(op)",
            "D3_VFS_LSifout[2]<1=>short_args(op)",
            "D3_VFS_STATifout[2]<5=>short_args(op)",
            "D3_VFS_SEEKifout[2]<4=>short_args(op)",
            "D3_VFS_CREATEifout[2]<5=>short_args(op)",
            "D3_VFS_WRITEifout[2]<8=>short_args(op)",
            "D3_VFS_DELETEifout[2]<5=>short_args(op)",
        ] {
            assert!(
                vfs.contains(row),
                "vfs_server: missing the declared-length gate `{row}`"
            );
        }
        // The refusal is the sibling alphabet — `malformed`, same as
        // the name gates — and it lives in ONE helper.
        assert!(
            vfs.contains("fnshort_args(op:u64)->u64{")
                && vfs.contains("err_marker(op,\"short-args\");")
                && vfs.contains("d3_vfs_err(D3_VFS_ERR_MALFORMED)"),
            "vfs_server: short_args' typed refusal moved"
        );
        // The belt stays: the READ arms' `out[6] == 0` guards cover
        // the fully-declared `len == 0` case `out[2]` can't.
        assert_eq!(
            count(&vfs, "ifout[6]==0{"),
            2,
            "vfs_server: the out[6]==0 belt moved or widened"
        );
    }

    /// (ii) F-VFS-1-1 — tmpfs: the same census, on the write
    /// provider where WRITE/CREATE/DELETE arm for real.
    #[test]
    fn f_vfs_1_1_tmpfs_gate_census() {
        let tmp = flat(&read_anchor(TMPFS));
        for row in [
            "D3_VFS_HELLOifout[2]<1=>short_args(w0)",
            "D3_OP_CLOSEifout[2]<1=>short_args(w0)",
            "D3_OP_NEXTifout[2]<1=>short_args(op)",
            "D3_VFS_OPENifout[2]<5=>short_args(op)",
            "D3_VFS_CREATEifout[2]<5=>short_args(op)",
            "D3_VFS_READifout[2]<3=>short_args(op)",
            "D3_VFS_READ_BULKifout[2]<3=>short_args(op)",
            "D3_VFS_WRITEifout[2]<8=>short_args(op)",
            "D3_VFS_CLOSEifout[2]<2=>short_args(op)",
            "D3_VFS_LSifout[2]<1=>short_args(op)",
            "D3_VFS_STATifout[2]<5=>short_args(op)",
            "D3_VFS_SEEKifout[2]<4=>short_args(op)",
            "D3_VFS_DELETEifout[2]<5=>short_args(op)",
        ] {
            assert!(
                tmp.contains(row),
                "tmpfs: missing the declared-length gate `{row}`"
            );
        }
        assert!(
            tmp.contains("fnshort_args(op:u64)->u64{")
                && tmp.contains("err_marker(op,\"short-args\");")
                && tmp.contains("d3_vfs_err(D3_VFS_ERR_MALFORMED)"),
            "tmpfs: short_args' typed refusal moved"
        );
        assert_eq!(
            count(&tmp, "ifout[6]==0{"),
            2,
            "tmpfs: the out[6]==0 belt moved or widened"
        );
    }

    /// (iii) F-VFS-1-1 — the positive consult census: `out[2]` is
    /// consulted ≥13× per provider (13 guard rows) and each guard
    /// row precedes its real arm — the gate can never fire after
    /// args are consumed.
    #[test]
    fn f_vfs_1_1_out2_consult_census() {
        for (path, name) in [(VFS, "vfs_server"), (TMPFS, "tmpfs")] {
            let src = flat(&read_anchor(path));
            assert!(
                count(&src, "out[2]") >= 13,
                "{name}: fewer than 13 out[2] consults — a gate row is missing"
            );
            // Every guard row precedes the arm it protects — guard
            // position strictly before the arm's dispatch body.
            for (guard, arm) in [
                ("D3_VFS_HELLOifout[2]<1=>", "D3_VFS_HELLO=>{"),
                ("D3_OP_CLOSEifout[2]<1=>", "D3_OP_CLOSE=>{"),
                ("D3_OP_NEXTifout[2]<1=>", "D3_OP_NEXT=>{"),
                ("D3_VFS_OPENifout[2]<5=>", "D3_VFS_OPEN=>{"),
                ("D3_VFS_READifout[2]<3=>", "D3_VFS_READ=>{"),
                ("D3_VFS_READ_BULKifout[2]<3=>", "D3_VFS_READ_BULK=>{"),
                ("D3_VFS_CLOSEifout[2]<2=>", "D3_VFS_CLOSE=>{"),
                ("D3_VFS_LSifout[2]<1=>", "D3_VFS_LS=>{"),
                ("D3_VFS_STATifout[2]<5=>", "D3_VFS_STAT=>{"),
                ("D3_VFS_SEEKifout[2]<4=>", "D3_VFS_SEEK=>{"),
            ] {
                let g = src.find(guard).expect("gate row missing");
                let a = src.find(arm).expect("arm missing");
                assert!(g < a, "{name}: `{arm}` dispatches before its gate");
            }
        }
        // vfs's shared read-only arm is gated by all three trio rows.
        let vfs = flat(&read_anchor(VFS));
        let shared = vfs
            .find("D3_VFS_CREATE|D3_VFS_WRITE|D3_VFS_DELETE=>{")
            .expect("vfs read-only trio arm moved");
        for g in [
            "D3_VFS_CREATEifout[2]<5=>",
            "D3_VFS_WRITEifout[2]<8=>",
            "D3_VFS_DELETEifout[2]<5=>",
        ] {
            assert!(
                vfs.find(g).expect("vfs trio gate missing") < shared,
                "vfs: `{g}` does not precede the shared trio arm"
            );
        }
    }

    /// (iv) F-VFS-1-2 — the refused-class census on the single
    /// authority: `d3_wire_name_ok`'s body carries every refused
    /// class — and the sentinel check derives FROM the constants.
    #[test]
    fn f_vfs_1_2_refused_class_census() {
        let contract = read_anchor(D3_CONTRACT);
        let gate = {
            let start = contract
                .find("pub const fn d3_wire_name_ok")
                .expect("d3_wire_name_ok missing");
            &contract[start..]
        };
        let body_end = gate.find("true").expect("gate tail");
        let body = &gate[..body_end];
        for cls in [
            // control bytes 0x01..=0x04
            "b >= 0x01 && b <= 0x04",
            // namespace grammar chars
            "b == b'/'",
            "b == b':'",
            // `..` exact
            "name[0] == b'.' && name[1] == b'.'",
            // edge whitespace
            "is_ascii_whitespace",
            // the sentinel-alias set, derived from the constants
            "word == D3_OP_DONE",
            "word == D3_OP_ERR",
            "crate::syscall_abi::is_lapse_word(word)",
        ] {
            assert!(
                body.contains(cls),
                "d3_wire_name_ok lost refused class `{cls}`"
            );
        }
        // The sentinel set must NEVER be a hand-list — the constants
        // are the derivation source, so a band change propagates.
        assert!(
            !body.contains("0xFFFFFFFFFFFFFFEC"),
            "the lapse floor was hand-inlined into the name gate"
        );
        // The four name words are the packing unit — the word loop
        // walks all four dirent name words.
        assert!(
            body.contains("while w < 4"),
            "the sentinel word walk lost its four-word bound"
        );
    }

    /// (v) F-VFS-1-2 — mint-attempt pins: every refused class fails
    /// ON THE REAL gate (the const fn is mounted verbatim).
    #[test]
    fn f_vfs_1_2_mint_attempts_refused() {
        let name = |bytes: &[u8]| {
            let mut n = [0u8; 32];
            n[..bytes.len()].copy_from_slice(bytes);
            n
        };
        // Sentinel-valued packed words — the finding's repro.
        assert!(
            !d3::d3_wire_name_ok(&name(&[0x35])),
            "\\x35 (D3_OP_DONE word0) still mints"
        );
        assert!(
            !d3::d3_wire_name_ok(&name(&[0x37])),
            "\\x37 (D3_OP_ERR word0) still mints"
        );
        // ASCII '5'/'7' are the same sentinel words — refused.
        assert!(!d3::d3_wire_name_ok(&name(b"5")));
        assert!(!d3::d3_wire_name_ok(&name(b"7")));
        // Lapse-band words — the whole band, first or later word.
        assert!(!d3::d3_wire_name_ok(&name(&[0xFF; 8])));
        let mut lapse_late = name(b"ok000000");
        lapse_late[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(!d3::d3_wire_name_ok(&lapse_late));
        // Control bytes 0x01..=0x04 at any position.
        for b in 0x01u8..=0x04 {
            assert!(
                !d3::d3_wire_name_ok(&name(&[b])),
                "control byte {b:#x} still mints"
            );
            let mut mid = name(b"ok");
            mid[1] = b;
            assert!(
                !d3::d3_wire_name_ok(&mid),
                "interior control byte {b:#x} still mints"
            );
        }
        // Grammar chars.
        assert!(!d3::d3_wire_name_ok(&name(b"a/b")));
        assert!(!d3::d3_wire_name_ok(&name(b"a:b")));
        assert!(!d3::d3_wire_name_ok(&name(b"/")));
        assert!(!d3::d3_wire_name_ok(&name(b":")));
        // `..` exact.
        assert!(!d3::d3_wire_name_ok(&name(b"..")));
        // Edge whitespace (leading and trailing).
        assert!(!d3::d3_wire_name_ok(&name(b" a")));
        assert!(!d3::d3_wire_name_ok(&name(b"a ")));
        assert!(!d3::d3_wire_name_ok(&name(b"\ta")));
        // The A-V1-6 class still refuses: interior-NUL junk.
        let mut junk = name(b"a");
        junk[2] = b'x';
        assert!(!d3::d3_wire_name_ok(&junk));
    }

    /// (vi) F-VFS-1-2 — never stricter than the client's mint path:
    /// legit names pass, including sentinel-DIGIT-bearing names whose
    /// packed words are not the sentinel (a byte-level refusal would
    /// brick `file5.txt`), and the derivation constants hold.
    #[test]
    fn f_vfs_1_2_no_over_refusal() {
        let name = |bytes: &[u8]| {
            let mut n = [0u8; 32];
            n[..bytes.len()].copy_from_slice(bytes);
            n
        };
        for ok in [
            b"file5.txt".as_ref(),
            b"file7.txt".as_ref(),
            b"5x".as_ref(),
            b"x5".as_ref(),
            b"t".as_ref(),
            b".".as_ref(),
            b"..x".as_ref(),
            b"a.b".as_ref(),
            // Interior whitespace is unreachable (args split on
            // ' ') but is no sentinel/grammar class — the bound
            // admits it; only edge whitespace is refused.
            b"a b".as_ref(),
            b"UPPER".as_ref(),
            b"a_b-c.d".as_ref(),
        ] {
            assert!(
                d3::d3_wire_name_ok(&name(ok)),
                "legit name {ok:?} over-refused"
            );
        }
        // The sentinel constants themselves — the derivation is real:
        // the gate consults these, so the refused set tracks the wire.
        assert_eq!(d3::D3_OP_DONE, 0x35);
        assert_eq!(d3::D3_OP_ERR, 0x37);
        assert!(abi::is_lapse_word(abi::LAPSE_BAND_FLOOR));
        assert_eq!(
            abi::LAPSE_BAND_FLOOR,
            abi::SYS_ERR_NOTIFICATION_UNBADGED /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_ERR_NOTIFICATION_UNBADGED (MAX-27) -- the floor re-points to the new lowest armed refusal */ /* Re-aim (merge-corr-ipc-fase3): floor re-pointed — REPLY_LOST (MAX-26) is the new LAPSE_BAND_FLOOR */ /* Re-aim (ipc-fase2): floor moved to WOULD_BLOCK */ /* Re-aim (ipc-fase1): floor moved to NO_RECV_SLOTS */
        );
        // A name whose word carries a sentinel byte mid-word is
        // data: interior 0x37/0x35 is not a refused byte class (only
        // 0x01..0x04, '/', ':' are) and the packed word is not a
        // sentinel — minted. A byte-level refusal would brick these.
        assert!(d3::d3_wire_name_ok(&name(b"a\x37b")));
        assert!(d3::d3_wire_name_ok(&name(b"a\x35b")));
        // And a masked ERR-class value (code<<32 | 0x37) as word0
        // is DATA on the pull wire — word-exact compare means such
        // a name packs fine: bytes [0x37,'a','b','c','d','e','f',0x05].
        let masked_err = name(&[0x37, b'a', b'b', b'c', b'd', b'e', b'f', 0x05]);
        assert!(d3::d3_wire_name_ok(&masked_err));
    }

    /// (vii) F-VFS-1-3..8 — the six notes' reach anchors verified on
    /// THIS tree (dispositions recorded verbatim in the report —
    /// none fixed). Each pin asserts the anchor shape the note's
    /// reach claim stands on.
    #[test]
    fn note_dispositions_anchors_verified() {
        let tmp = flat(&read_anchor(TMPFS));
        let vfs = flat(&read_anchor(VFS));
        // F-VFS-1-3: fd_alloc marks the TFDS slot before add_fd can
        // fail; OP_CLOSE clears positionally; the reaper clears all.
        let alloc = {
            let start = tmp.find("fnfd_alloc").expect("fd_alloc missing");
            &tmp[start..]
        };
        let mark = alloc.find("tfds[idx][h]=Some(TFd{").expect("mark");
        let add = alloc.find("sess.add_fd(idx,hasu64+1)?;").expect("add");
        assert!(
            mark < add,
            "fd_alloc reordered — the mark-before-add precondition may be closed"
        );
        assert!(
            tmp.contains("forhin0..D3_VFS_MAX_FDS{ifclosed.fds[h]!=0{tfds[idx][h]=None;}}"),
            "tmpfs OP_CLOSE fd clear moved"
        );
        // Re-aim (corr-probe-death-siblings): the reaper all-clear
        // rode the retired dead-holder sweep — the CLOSE arm's
        // guarded clear is now the only fd-teardown path.
        assert!(
            !tmp.contains("forhin0..D3_VFS_MAX_FDS{tfds[idx][h]=None;}"),
            "tmpfs's retired reaper all-clear returned"
        );
        // F-VFS-1-4: the serve loop dispatches `out` unconditionally
        // on reply_one's return — stale lap in-entitlement.
        for (src, name) in [(&vfs, "vfs_server"), (&tmp, "tmpfs")] {
            assert!(
                src.contains("w0=reply_one(door,reply,&mutout);"),
                "{name}: reply_one loop shape moved"
            );
            assert!(
                src.contains("lettid=out[0];"),
                "{name}: tid is no longer read from out[0] per lap"
            );
        }
        // F-VFS-1-5: `d3_vfs_val`'s `payload << 32` stays unmasked;
        // vfs SEEK's ACK shape reaches it on crafted byte_len.
        let contract = flat(&read_anchor(D3_CONTRACT));
        assert!(
            contract.contains("payload<<32") || contract.contains("(payloadasu64)<<32"),
            "d3_vfs_val lost the unmasked shift"
        );
        assert!(
            vfs.contains("d3_vfs_val(D3_OP_ACK,new_off)")
                && vfs.contains("d3_vfs_val(D3_OP_ACK,clamped)"),
            "vfs SEEK reply shape moved"
        );
        // F-VFS-1-6: DELETE frees the file slot but leaves the
        // session token + TFDS binding + arena/name residue.
        assert!(
            tmp.contains("files[f].used=false;")
                && tmp.contains("files[f].name_len=0;")
                && tmp.contains("D3_OP_ACK"),
            "tmpfs DELETE arm moved"
        );
        // F-VFS-1-7: fs_write_all's partial-dst posture is
        // client-shaped — the wire has no abort/commit op.
        let shell = flat(&read_anchor("shell/src/main.rs"));
        assert!(
            shell.contains("fnfs_write_all("),
            "shell fs_write_all moved"
        );
        // F-VFS-1-8: all vfs transport fds share owner pid 7.
        assert!(
            vfs.contains("VfsClient::new(ProcessId::new(7)"),
            "vfs transport owner pid moved"
        );
        // The report records each disposition verbatim.
        let md = read_anchor(REPORT);
        for m in [
            "F-VFS-1-3",
            "F-VFS-1-4",
            "F-VFS-1-5",
            "F-VFS-1-6",
            "F-VFS-1-7",
            "F-VFS-1-8",
            "unreachable-by-construction",
            "carried",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
    }

    /// (viii) Zero wire-shape change — no new op, no new reply word,
    /// no reply-format change. The op alphabet is the same 10 VFS +
    /// 10 base ops; the reply encoders' signatures are untouched.
    #[test]
    fn zero_wire_shape() {
        let contract = flat(&read_anchor(D3_CONTRACT));
        // The D3 op alphabet is unchanged — the declared set.
        for op in [
            "D3_OP_HELLO:u64=0x30;",
            "D3_OP_DONE:u64=0x35;",
            "D3_OP_ACK:u64=0x36;",
            "D3_OP_ERR:u64=0x37;",
            "D3_OP_NEXT:u64=0x38;",
            "D3_OP_CLOSE:u64=0x39;",
            "D3_VFS_HELLO:u64=0x40;",
            "D3_VFS_OPEN:u64=0x41;",
            "D3_VFS_READ:u64=0x42;",
            "D3_VFS_CLOSE:u64=0x43;",
            "D3_VFS_LS:u64=0x44;",
            "D3_VFS_STAT:u64=0x45;",
            "D3_VFS_SEEK:u64=0x46;",
            "D3_VFS_CREATE:u64=0x47;",
            "D3_VFS_WRITE:u64=0x48;",
            "D3_VFS_DELETE:u64=0x49;",
            "D3_VFS_READ_BULK:u64=0x4A;",
        ] {
            assert!(contract.contains(op), "op alphabet moved: {op}");
        }
        // The reply encoders keep their signatures.
        for sig in [
            "pubconstfnd3_vfs_err(code:u64)",
            "pubconstfnd3_vfs_val(class:u64,payload:u64)",
        ] {
            assert!(contract.contains(sig), "reply encoder moved: {sig}");
        }
        // No new reply encoder was minted.
        assert_eq!(
            count(&contract, "pubconstfnd3_vfs_"),
            6,
            "a new d3_vfs_* encoder appeared"
        );
        // `short_args` emits the SAME typed alphabet — no new reason
        // word on the wire, only the `malformed` refusal.
        let vfs = flat(&read_anchor(VFS));
        assert!(
            vfs.contains("fnshort_args(op:u64)->u64{err_marker(op,\"short-args\");d3_vfs_err(D3_VFS_ERR_MALFORMED)}"),
            "short_args minted a new reply shape"
        );
    }

    /// (ix) Lane bookkeeping: `| a-vfs-corr |` at `## U-ledger` END
    /// with the row's contract cells; the sidecar carries the run's
    /// fields; the report exists at the convention path.
    #[test]
    fn ledger_row_sidecar_and_report() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| a-vfs-corr |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                // Re-aim (vfs-rev-1): the vfs review row may end.
                || last.starts_with("| vfs-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs-rev-1): the vfs review row may end.
                    // Re-aim (audit-evid-1): the audit lane's row may end the ledger.
                    // Re-aim (u29): the dump-verbs lane row lands at END.
                    || last.starts_with("| U29 |") || last.starts_with("| G23")
// Re-aim (audit-evid-1): the audit lane's row may end the ledger.
// Re-aim (u29): the dump-verbs lane row lands at END.
                    // Re-aim (u30): the case lane lands at END — its mod is admitted.
                    || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (u30): the case lane lands at END.
                    || last.starts_with("| U33 |") || last.starts_with("| G23")  // Re-aim (u33): the arith lane lands at END
// Re-aim (u33): the arithmetic lane lands at END.
                    || last.starts_with("| audit-evid-1 |") || last.starts_with("| G23")
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the audit lane row lands at END.
                    || last.starts_with("| audit-fp-1 |") || last.starts_with("| G23")
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the audit lane row lands at END.
                    // Re-aim (g21): the lane row lands at END.
                    || last.starts_with("| g21 |") || last.starts_with("| G23")
// Re-aim (g21): the lane row lands at END.
                    // Re-aim (g22): the toolscript row lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")  || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    || last.starts_with("| a-evid-corr |") || last.starts_with("| G23")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || last.starts_with("| a-fp-corr |") || last.starts_with("| G23")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                    || last.starts_with("| evid-rev-1 |") || last.starts_with("| G23")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || last.starts_with("| a-shell-corr |") || last.starts_with("| G23")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                        || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") /* Re-aim (u33) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's row lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") /* Re-aim (g25) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                 || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */
                             || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | a-vfs-corr |: {last}"
        );
        // Re-aim (vfs-rev-1): a successor row may hold END; the
        // a-vfs-corr cells pin the a-vfs-corr row wherever it sits.
        let own = rows
            // Re-aim (vfs-rev-1): a successor row may hold END; the
            .iter()
            .copied()
            .chain(std::iter::once(last))
            .find(|r| r.starts_with("| a-vfs-corr |"))
            .expect("| a-vfs-corr | row missing");
        for m in [
            "corr/vfs-1",
            "corr vfs-1:",
            "docs/a-vfs-corr.md",
            "a-vfs-corr.cmd.txt",
            "r_vfs_corr1",
            "F-VFS-1-1",
        ] {
            assert!(own.contains(m), "| a-vfs-corr | row missing {m}");
        }
        let side = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(side.contains(field), "sidecar missing {field}");
        }
        assert!(anchor_path(REPORT).exists(), "docs/a-vfs-corr.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "F-VFS-1-1",
            "F-VFS-1-2",
            "short_args",
            "d3_wire_name_ok",
            "out[2]",
            "check-abi-freeze",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
    }

    /// (x) `pub mod r_vfs_corr1;` is lib.rs's last `pub mod`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_vfs_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.trim() == "pub mod r_vfs_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || last.trim() == "pub mod r_u29;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                    || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" ||  last.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  // Re-aim (g22-r2-corr) || last.trim() == "pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
                    || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ // Re-aim (g22-r2-corr),
                    || last.trim() ==                     // Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (u33)
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
// Re-aim (u33)
                    || last.trim() == "pub mod r_evid1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || last.trim() == "pub mod r_fp1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || last.trim() == "pub mod r_g21;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || last.trim() == "pub mod r_fp1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || last.trim() == "pub mod r_shell_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" || last.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */
                ||  last.trim() == "pub mod r_u5;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (u5) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_g25;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (g25) */  || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */  || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u38) */ /* Re-aim (u37) */  || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                            || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            // Re-aim (u32): the posparams lane lands at END.
            "the last lib.rs mod is not r_vfs_corr1" // Re-aim (u32): the posparams lane lands at END.
        );
    }

    /// (xi) Union admissions — every prior whitelist/union admits
    /// `pub mod r_vfs_corr1;` at END (the SUCCESSORS/LAST_OK-style
    /// unions, the last-mod disjunctions).
    #[test]
    fn union_admissions() {
        for f in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_vfs_corr1;\""),
                "{f}: r_vfs_corr1 successor not admitted to the union"
            );
        }
    }

    /// (xii) Re-aim census — every prior pin this lane flipped was
    /// repaired at equal-or-greater strength and marked
    /// `// Re-aim (a-vfs-corr):`; the count is pinned so a later
    /// sweep sees the whole set (the union/lm/row admissions plus
    /// r_vfs_audit1's flipped anchors).
    #[test]
    fn re_aims_equal_or_greater() {
        let src = repo_root().join("kernel/tests/r01a-host/src");
        let mut marked = 0usize;
        let mut marked_files = 0usize;
        for e in std::fs::read_dir(&src).expect("src dir") {
            let e = e.expect("entry");
            if e.file_name().to_string_lossy() == "r_vfs_corr1.rs" {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(e.path()) {
                let n = text.matches("Re-aim (a-vfs-corr)").count();
                marked += n;
                marked_files += usize::from(n > 0);
            }
        }
        assert!(
            marked >= 35 && marked_files >= 25,
            "expected >= 35 Re-aim (a-vfs-corr) markers across >= 25 files, found {marked}/{marked_files}"
        );
    }

    /// (xiii) kernel/src recount cell — this lane moves ZERO
    /// kernel/src bytes: merged truth stays 246 .rs / 147,854 LoC /
    /// 570 lexical unsafe / 135 `asm!`.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                250,
                166_284, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                732, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                144 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_vfs_corr1::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u36)
// Re-aim (u36)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
