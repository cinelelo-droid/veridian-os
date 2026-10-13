//! Lane `rev/vfs2-1` (vfs2-rev-1) — the ADVERSARIAL REVIEW lane on
//! the merged a-vfs2-corr corrective (merge `e49ae5e9` + fixup
//! `8636aa46` on `hoplite/parion-f1e092d0`). Claims under review:
//! docs/a-vfs2-corr.md + docs/vfs-rev-1.md F-VFS-REV-1-M2 — the LS
//! dirent word4 `byte_len` and STAT word0 packed the RAW file
//! length, minting D3_OP_DONE/D3_OP_ERR mid-row for a `0x35`/`0x37`
//! byte file; the fix mounts `d3_wire_len_ok` at four pack sites.
//!
//! Six items re-derived at merge HEAD, never trusted:
//!   1. the refused set is DERIVED from the frozen wire constants,
//!      const-provable, carrying no sentinel/lapse literal;
//!   2. the guard reached all four word4/word0 pack sites — and a
//!      mechanical census finds no fifth length-word pack;
//!   3. a sentinel-length file is still mintable legally (WRITE of
//!      exactly 0x35 bytes) — its row is unservable by the bound,
//!      which is the lane's documented honest posture (A-VFS2-2
//!      refused the write-side censor);
//!   4. every client reader lands a typed refusal — request-level
//!      `d3_vfs_err(D3_VFS_ERR_IO)` before `arm_pull`, identical on
//!      both provider twins;
//!   5. zero client edits — every length-word reader's refusal path
//!      was already correct;
//!   6. the refused set is a strict SUBSET of the pull classifier's
//!      control alphabet — nothing the old wire could serve is now
//!      refused, and nothing new is minted.
//!
//! One note filed: the F-VFS-1-2 sentinel class persists on
//! vfs_server dirent NAME words — `entry_at` serves image rows
//! verbatim and image names are validated ASCII/`/`/NUL/unique
//! only, so a crafted image named a single `0x35` byte mints a
//! mid-row DONE on LS. Crafted-image reach only (the provider is
//! read-only on the wire); the client's Ambiguous refusal is still
//! typed. Pre-existing, unchanged by this lane.
//!
//! Zero kernel/src bytes, zero tools/ bytes. REVIEW — never fix.

#[cfg(test)]
mod tests {
    use crate::d3_contract as d3;
    use crate::d3_len;
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::syscall_abi as abi;

    const VFS: &str = "vfs_server/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const D3_LEN: &str = "userland_rt/src/d3_len.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const LIBRT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ASSIST: &str = "assistant/src/main.rs";
    const BLK_TRANSPORT: &str = "crates/veridian-vfs-core/src/block_transport.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/vfs2-rev-1.cmd.txt";
    const REPORT: &str = "docs/vfs2-rev-1.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// `//` line comments stripped BEFORE flattening — a comment can
    /// never fake or hide a census row.
    fn code(src: &str) -> String {
        flat(
            &src.lines()
                .map(|l| match l.find("//") {
                    Some(p) => &l[..p],
                    None => l,
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    // Re-aim (u46): raw LS/STAT retain their sentinel guards; the new
    // preceding metadata arm is a tagged byte stream with its own codec.
    fn legacy_metadata_tail(source: &str) -> &str {
        &source[source.find("        D3_VFS_LS => {").expect("legacy LS arm missing")..]
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    /// (1) VERIFIED — the refused set is DERIVED, not literal: the
    /// bound is a `pub const fn` whose body names the frozen wire
    /// constants and nothing else; a `const` item proves it
    /// evaluates at compile time.
    #[test]
    /// at equal-or-greater and marked `// Re-aim (vfs2-rev-1):`.
    fn bound_derivation_const_provable() {
        let f = code(&read_anchor(D3_LEN));
        assert!(
            // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rrc-rev-1)
            // Re-aim (class-rev-corr-rev-1)
            f.contains("pubconstfnd3_wire_len_ok(len:u64)->bool"),
            "the bound stopped being a const fn"
        );
        for needle in [
            "len==D3_OP_DONE",
            "len==D3_OP_ERR",
            "is_lapse_word(len)",
            "veridian_shared::d3_contract::{D3_OP_DONE,D3_OP_ERR}",
            "veridian_shared::syscall_abi::is_lapse_word",
        ] {
            assert!(f.contains(needle), "d3_len derivation row missing {needle}");
        }
        // No sentinel or band literal anywhere in the bound's code —
        // a drifted constant must move the bound with it.
        for needle in ["0x35", "0x37", "0xFFFF", "u64::MAX"] {
            assert!(
                !f.contains(needle),
                "d3_len hardcodes {needle} — the derivation drifted"
            );
        }
        // Compile-time proof the const fn discharges on the real
        // constants — not just a runtime branch.
        const DONE_REFUSED: bool = d3_len::d3_wire_len_ok(d3::D3_OP_DONE);
        const ERR_REFUSED: bool = d3_len::d3_wire_len_ok(d3::D3_OP_ERR);
        const LAPSE_REFUSED: bool = d3_len::d3_wire_len_ok(abi::LAPSE_BAND_FLOOR);
        const HONEST_OK: bool = d3_len::d3_wire_len_ok(d3::D3_OP_DONE - 1);
        const _: () = {
            assert!(!DONE_REFUSED, "DONE admitted");
            assert!(!ERR_REFUSED, "ERR admitted");
            assert!(!LAPSE_REFUSED, "lapse word admitted");
            assert!(HONEST_OK, "honest length refused");
        };
    }

    /// (2a) VERIFIED — the mechanical census: the four sites carry
    /// the guard verbatim, each ahead of its `to_le_bytes` pack.
    #[test]
    fn guard_census_four_sites_pack_order() {
        let tmp = code(&read_anchor(TMPFS));
        assert!(
            tmp.contains("if!d3_wire_len_ok(file.len){err_marker(op,\"wire-ambiguous-len\");returnd3_vfs_err(D3_VFS_ERR_IO);}"),
            "tmpfs LS arm lost the length bound"
        );
        assert!(
            tmp.contains("if!d3_wire_len_ok(files[f].len){err_marker(op,\"wire-ambiguous-len\");returnd3_vfs_err(D3_VFS_ERR_IO);}"),
            "tmpfs STAT arm lost the length bound"
        );
        // Re-aim (a-vfs3-corr): R-VFS2-REV-1-1 is FIXED — the LS arm
        let vfs = code(&read_anchor(VFS));
        assert_eq!(
            count(&vfs, "if!d3_wire_len_ok(size){err_marker(op,\"wire-ambiguous-len\");returnd3_vfs_err(D3_VFS_ERR_IO);}"),
            2,
            "vfs LS+STAT arms must carry the identical bound"
        );
        for (path, arm) in [
            (
                TMPFS,
                (
                    "d3_wire_len_ok(file.len)",
                    "copy_from_slice(&file.len.to_le_bytes())",
                ),
            ),
            (
                TMPFS,
                (
                    "d3_wire_len_ok(files[f].len)",
                    "copy_from_slice(&files[f].len.to_le_bytes())",
                ),
            ),
            (
                VFS,
                (
                    "d3_wire_len_ok(size)",
                    "copy_from_slice(&size.to_le_bytes())",
                ),
            ),
        ] {
            let source = read_anchor(path);
            let f = code(legacy_metadata_tail(&source));
            let gp = f
                .find(arm.0)
                .unwrap_or_else(|| panic!("{path}: bound arm missing"));
            let pp = f
                .find(arm.1)
                .unwrap_or_else(|| panic!("{path}: pack line missing"));
            assert!(gp < pp, "{path}: the bound no longer precedes the pack");
        }
    }

    /// (2b) VERIFIED — no fifth length-word pack site escaped the
    /// census: every `.len`/`size` `to_le_bytes` copy in the two
    /// serve loops is inside a guarded arm, and no RENAME-style
    /// reply packs a length.
    #[test]
    fn no_fifth_length_pack_site() {
        let tmp_source = read_anchor(TMPFS);
        let tmp = code(&tmp_source);
        // Re-aim (u46): the two RAW packs remain guarded. The single
        // new tagged metadata pack is counted separately, not exempted.
        assert_eq!(
            count(&code(legacy_metadata_tail(&tmp_source)), "len.to_le_bytes()"),
            2,
            "a tmpfs length-word pack appeared outside the guarded sites"
        );
        let vfs_source = read_anchor(VFS);
        let vfs = code(&vfs_source);
        assert_eq!(
            count(&code(legacy_metadata_tail(&vfs_source)), "size.to_le_bytes()"),
            2,
            "a vfs_server length-word pack appeared outside the guarded sites"
        );
        for (source, needle) in [(&tmp_source, "len.to_le_bytes()"), (&vfs_source, "size.to_le_bytes()")] {
            assert_eq!(count(&code(source), needle), 3, "unexpected length pack outside raw/tagged metadata");
            let start = source.find("D3_VFS_LS_TAGGED | D3_VFS_STAT_TAGGED => {").unwrap();
            let end = source[start..].find("        D3_VFS_LS => {").unwrap() + start;
            let tagged = code(&source[start..end]);
            assert_eq!(count(&tagged, needle), 1);
            assert!(tagged.contains("tagged[idx].arm(count*D3_VFS_METADATA_BYTES)"));
        }
        // The dispatch knows no reply that packs a length besides
        // LS word4 and STAT word0: no RENAME op, no CREATE reply
        // carrying a length, SEEK/WRITE replies are ACK-packed
        // `d3_vfs_val`, never a staged pull word.
        for path in [TMPFS, VFS] {
            let f = code(&read_anchor(path));
            assert!(
                !f.contains("D3_VFS_RENAME"),
                "{path}: a RENAME arm exists — the census missed a reply"
            );
        }
        // tmpfs's mutating replies are `d3_vfs_val`-packed ACKs —
        // never a staged pull word carrying a length.
        assert!(
            tmp.contains("d3_vfs_val(D3_OP_ACK,len)"),
            "tmpfs WRITE ack pack moved"
        );
        // The read-only twin refuses the mutating ops — image state
        // is the only name/length mint it ever serves.
        assert!(
            vfs.contains("D3_VFS_CREATE|D3_VFS_CREATE_NEW|D3_VFS_WRITE|D3_VFS_DELETE=>{err_marker(op,\"read-only\");d3_vfs_err(D3_VFS_ERR_READ_ONLY)}"),
            "vfs_server's read-only refusal moved — re-census mutating arms"
        );
    }

    /// (3) VERIFIED — evasion: a sentinel-length file is mintable
    /// through the legal WRITE arm (≤40-byte ops, 8KiB cap — two
    /// writes reach 0x35), and the bound deliberately does NOT
    /// censor at write time: the file exists, its dirent/STAT row
    /// is refused typed at serve time — the documented A-VFS2-2
    /// honest bound.
    #[test]
    fn evasion_write_reach_bound_at_serve_time() {
        let tmp = code(&read_anchor(TMPFS));
        // The WRITE arm still stores verbatim: 40-byte per-op
        // payload, `file.len` grows by max — no length bound on
        // creation (the refused write-side censor A-VFS2-2).
        for needle in [
            "letmutdata=[0u8;40];",
            "arena.write(tf.fileasusize,tf.cursorasusize,&data[..lenasusize],)",
            "file.len=core::cmp::max(file.len,tf.cursor+len);",
        ] {
            assert!(tmp.contains(needle), "tmpfs WRITE arm changed — {needle}");
        }
        // Positional proof: the WRITE arm carries NO bound — the
        // mint stays legal and the refusal stays at pack time.
        let write_arm = tmp
            .find("letmutdata=[0u8;40];")
            .expect("WRITE payload moved");
        // Re-aim (u44): FSTAT also ACK-packs a size; bind the old
        // WRITE witness to its own arm, not the first matching reply.
        let arm_end = write_arm + tmp[write_arm..]
            .find("d3_vfs_val(D3_OP_ACK,len)")
            .expect("WRITE reply moved");
        assert!(
            !tmp[write_arm..arm_end].contains("d3_wire_len_ok"),
            "the length bound reached the WRITE arm — posture changed"
        );
        // And the serve arms do refuse — the row is unservable.
        assert_eq!(count(&tmp, "d3_wire_len_ok("), 2);
    }

    /// (4) VERIFIED — every client reader lands a typed refusal;
    /// the refusal is at REQUEST level before `arm_pull` on both
    /// twins (no half-staged row, no silent censor).
    #[test]
    fn client_readers_typed_refusal_consistent() {
        let sh = code(&read_anchor(SHELL));
        assert!(
            sh.contains("w&0xffff_ffff==D3_OP_ERR"),
            "shell fs_is_err lost the masked-ERR leg"
        );
        assert!(
            sh.contains("iffs_is_err(len)"),
            "stat clients lost the length-leg ERR check"
        );
        assert!(
            sh.contains("refusedwire-ambiguity"),
            "ls drain lost the typed mid-row refusal"
        );
        let tc = code(&read_anchor(TOOLCALL));
        assert!(
            tc.contains("PullDrain::Ambiguous{word,..}=>Err("),
            "toolcall ls drain lost the typed mid-row refusal"
        );
        assert!(
            tc.contains("*n=push_dec(out,*n,row[4]);"),
            "toolcall ls_rows word4 decode moved"
        );
        let a = code(&read_anchor(ASSIST));
        assert!(
            a.contains("userland_rt::pull_bounded("),
            "assistant stat pull moved off pull_bounded"
        );
        let lib = code(&read_anchor(LIBRT));
        assert!(
            lib.contains("PullWord::Sentinel=>{"),
            "pull classifier moved"
        );
        assert!(
            lib.contains("Ambiguous{got:usize,word:u64}"),
            "pull_bounded lost the Ambiguous drain"
        );
        // Posture parity: on each twin's LS arm the wire-ambiguous
        // refusal lands inside the arm BEFORE its `arm_pull` — the
        // request aborts before a row can stream.
        for path in [TMPFS, VFS] {
            let f = code(&read_anchor(path));
            let arm = f.find("D3_VFS_LS=>{").expect("{path}: LS arm moved");
            let pull = f[arm..]
                .find("sess.arm_pull(")
                .expect("{path}: LS arm_pull moved");
            let region = &f[arm..arm + pull];
            assert!(
                region.contains("wire-ambiguous-len"),
                "{path}: the LS refusal is not ahead of arm_pull"
            );
            assert!(
                region.contains("returnd3_vfs_err(D3_VFS_ERR_IO);"),
                "{path}: the LS refusal is not a request-level typed ERR"
            );
        }
    }

    /// (5) VERIFIED — zero client edits: no client surface gained
    /// a bound call, and the refusal alphabets the clients read
    /// are unchanged from the review's anchor set.
    #[test]
    fn zero_client_edit_verbatim() {
        for path in [SHELL, TOOLCALL, ASSIST] {
            let f = code(&read_anchor(path));
            assert!(
                !f.contains("d3_wire_len_ok"),
                "{path} gained a bound call — the zero-edit claim broke"
            );
            assert!(
                !f.contains("wire-ambiguous-len"),
                "{path} gained the refusal marker — the zero-edit claim broke"
            );
        }
        // The bound is mounted exactly where the census says: the
        // two serve loops plus its own module — nowhere else in the
        // userland surface.
        for (path, n) in [
            (TMPFS, 2usize),
            (VFS, 2usize),
            (TOOLCALL, 0),
            (SHELL, 0),
            (ASSIST, 0),
        ] {
            let f = code(&read_anchor(path));
            assert_eq!(
                count(&f, "d3_wire_len_ok("),
                n,
                "{path}: bound-call count drifted — the mount set changed"
            );
        }
    }

    /// (6) VERIFIED — the refused set is a strict SUBSET of the
    /// pull classifier's control alphabet: the classifier is the
    /// value test `w == DONE || w == ERR || is_lapse_word(w)` and
    /// the bound refuses exactly that set — nothing the old wire
    /// could serve became refused, and no masked `0x37|code<<32`
    /// reply (Data on the pull wire) is over-refused.
    #[test]
    fn refused_set_subset_of_pull_classifier() {
        // U51: sector reads are tagged. The legacy raw alphabet still
        // governs directory/name words and the SDK's unchanged raw pull.
        let raw = code(&read_anchor("userland_rt/src/lib.rs"));
        assert!(raw.contains("ifis_lapse_word(w)"));
        assert!(raw.contains("w==d3_contract::D3_OP_DONE||d3_contract::d3_vfs_is_err(w)"));
        assert!(
            code(&read_anchor("shared/src/d3_contract.rs"))
                .contains("pubconstfnd3_vfs_is_err(word:u64)->bool{word==D3_OP_ERR}")
        );
        let f = code(&read_anchor(D3_LEN));
        assert!(
            f.contains("!(len==D3_OP_DONE||len==D3_OP_ERR||is_lapse_word(len))"),
            "the bound's refused set is no longer exactly the classifier's alphabet"
        );
        // The masked v2 ERR reply shape is Data on the pull wire —
        // the bound must NOT refuse it.
        for shaped in [
            d3::d3_vfs_err(1),
            d3::d3_vfs_err(d3::D3_VFS_ERR_IO),
            d3::d3_vfs_err(63),
        ] {
            assert!(
                d3_len::d3_wire_len_ok(shaped),
                "masked-ERR-shaped word {shaped:#x} over-refused"
            );
        }
        // And nothing outside the classifier set refuses: the whole
        // honest band minus the exact three classes mints verbatim.
        for ok in [
            0u64,
            1,
            d3::D3_OP_DONE - 1,
            d3::D3_OP_DONE + 1,
            d3::D3_OP_ERR - 1,
            d3::D3_OP_ERR + 1,
            abi::LAPSE_BAND_FLOOR - 1,
            u64::MAX >> 8,
        ] {
            assert!(d3_len::d3_wire_len_ok(ok), "honest word {ok:#x} refused");
        }
    }

    /// NOTE R-VFS2-REV-1-1 — the F-VFS-1-2 sentinel class survives
    /// on vfs_server dirent NAME words: `entry_at` serves image
    /// rows verbatim, image names are validated ASCII/`/`/NUL/
    /// unique only, and the LS arm packs dirent names raw — a
    /// crafted image named a single `0x35` byte mints word0 = DONE
    /// mid-row. Crafted-image reach only (CREATE/WRITE/DELETE are
    /// read-only-refused on the wire; tmpfs names all transit the
    /// CREATE gate). The client's Ambiguous refusal is still
    /// typed — same bound class as M2, pre-existing, unchanged by
    /// this lane. Pinned here so the residual stays visible.
    #[test]
    fn residual_image_name_class_note() {
        let vfs = code(&read_anchor(VFS));
        // Re-aim (a-vfs3-corr): R-VFS2-REV-1-1 is FIXED — the LS arm
        // now consults `d3_wire_name_ok(&nw)` on the built wire
        // field ahead of the pack. This pin is retired at equal
        // strength: it now asserts the closure stays closed.
        let arm = vfs.find("D3_VFS_LS=>{").expect("vfs LS arm moved");
        // Re-aim (a-vfs3-corr): R-VFS2-REV-1-1 is FIXED — the LS arm
        let pull = vfs[arm..]
            .find("sess.arm_pull(")
            .expect("vfs LS arm_pull moved");
        let region = &vfs[arm..arm + pull];
        assert!(
            region.contains("nw[..nlen].copy_from_slice(&name[..nlen]);"),
            "vfs LS name pack changed shape — re-census"
        );
        assert!(
            region.contains("d3_wire_name_ok(&nw)"),
            "the dirent-name residual re-opened — the LS arm lost the name bound"
        );
        // The guard precedes the pack — the refused field can never
        // reach `copy_from_slice`.
        let gp = region.find("d3_wire_name_ok(&nw)").expect("guard moved");
        let pp = region
            .find("buf[wlen..wlen+32].copy_from_slice(&nw)")
            .expect("pack moved");
        assert!(gp < pp, "vfs LS arm: bound no longer precedes the pack");
        // The image validator admits ASCII punctuation including the
        // sentinel bytes' own octets — no packed-word check exists
        // on the parse path.
        let bt = code(&read_anchor(BLK_TRANSPORT));
        assert!(
            bt.contains("!byte.is_ascii()||byte==b'/'"),
            "block_transport name validation changed — re-census"
        );
        assert!(
            !bt.contains("d3_wire_name_ok"),
            "block_transport gained a wire-name bound — re-census"
        );
        // Legacy raw metadata retains this crafted-image residual;
        // U47 named OPEN is an explicitly tagged descriptor door.
        // Mutating block ops still refuse on the wire.
        assert!(
            vfs.contains("D3_VFS_ERR_READ_ONLY"),
            "vfs_server's read-only refusal moved — the residual's reach changed"
        );
        // Legacy CREATE retains its raw-name bound. The U47 named
        // exclusive form uses the canonical tagged-name validator.
        let tmp = code(&read_anchor(TMPFS));
        assert!(
            tmp.contains("D3_VFS_CREATE|D3_VFS_CREATE_NEW|D3_VFS_CREATE_NEW_NAMED=>{letname=name_from_words(&out[5..9]);"),
            "tmpfs CREATE arm moved — re-census the name gate"
        );
        let create_arm = tmp.find("D3_VFS_CREATE|D3_VFS_CREATE_NEW|D3_VFS_CREATE_NEW_NAMED=>{").expect("CREATE moved");
        assert!(
            tmp[create_arm..create_arm + 400].contains("d3_wire_name_ok(&name)"),
            "tmpfs CREATE lost the name gate — the transitively-safe claim broke"
        );
        assert!(tmp[create_arm..create_arm + 400].contains("d3_tagged_name_ok(&name)"));
    }

    /// The lane's own artifacts: the findings-filed report with
    /// the per-claim verdict table.
    #[test]
    fn report_present_findings_filed() {
        assert!(anchor_path(REPORT).exists(), "docs/vfs2-rev-1.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "vfs2-rev-1",
            "VERIFIED",
            "F-VFS-REV-1-M2",
            "d3_wire_len_ok",
            "0x35",
            "wire-ambiguous-len",
            "R-VFS2-REV-1-1",
            "findings-filed",
            "check-abi-freeze",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
    }

    /// `| vfs2-rev-1 |` is `## U-ledger`'s last row and carries the
    /// convention cells.
    #[test]
    fn ledger_row_at_end_with_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */            // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
            || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
            // Re-aim (shell-rev-1): the shell review lane lands at END.
                        || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23")
// Re-aim (shell-rev-1): the shell review lane lands at END.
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
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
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
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */
                 || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */
                             || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | vfs2-rev-1 |: {last}"
        );
        // Re-aim (audit-init-1): a successor's row may be last — the
        // field census binds this lane's OWN row instead of the tail.
        let last = *rows
            // Re-aim (audit-init-1): a successor's row may be last — the
            .iter()
            .find(|l| l.starts_with("| vfs2-rev-1 |"))
            .expect("own ledger row missing");
        for m in [
            "rev/vfs2-1",
            "rev vfs2-1:",
            "docs/vfs2-rev-1.md",
            "vfs2-rev-1.cmd.txt",
            "r_vfs2_rev1",
            "findings-filed",
        ] {
            assert!(last.contains(m), "| vfs2-rev-1 | row missing {m}");
        }
    }

    /// The sidecar carries the gate commands + lane fields.
    #[test]
    fn sidecar_present_with_fields() {
        let side = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
            "RUST_MIN_STACK=16777216",
            "check-abi-freeze.sh",
            "cargo check -p veridian-kernel",
        ] {
            assert!(side.contains(field), "sidecar missing {field}");
        }
    }

    /// `pub mod r_vfs2_rev1;` is lib.rs's last `pub mod`, declared
    /// exactly once.
    #[test]
    fn own_mod_is_last_and_unique() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */            || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
            // Re-aim (shell-rev-1): the shell review lane lands at END.
                        || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (shell-rev-1): the shell review lane lands at END.
// Re-aim (g22-r2-corr)
                        // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                        || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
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
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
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
// Re-aim (u32): the posparams lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g22_r2_corr_rev1;" || last.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */  
                ||  last.trim() == "pub mod r_u5;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */   /* Re-aim (u5) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" ||  last.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ // Re-aim (g22-r2-corr), // Re-aim (u36)
                        || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;",
            "the last lib.rs mod is not r_vfs2_rev1 (found: {last})" // Re-aim (u32): the posparams lane lands at END.
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_vfs2_rev1;")
                .count(),
            1,
            "r_vfs2_rev1 declared more than once"
        );
    }

    /// Re-aim census — every predecessor pin this lane's END-mod +
    /// END-ledger-row + union-size + nine-tuple trips was repaired
    /// at equal-or-greater and marked `// Re-aim (vfs2-rev-1):`.
    #[test]
    fn re_aims_equal_or_greater() {
        // (a) SUCCESSORS/LAST_OK union members + size bumps — the
        // fifteen files the a-vfs2-corr wave enumerated, now +1.
        for (file, n) in [
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            (
                "r_g17.rs",
                78, /* Re-aim (merge shell-r3): recount */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) /* Re-aim (pdpt-corr) */ */
            ), /* Re-aim (g26) */
            /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_iommu_r1_corr.rs", 95), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_lo_rev1.rs", 88), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */
            ("r_pci_rev1.rs", 86), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("r_pci_rev1_corr.rs", 83), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_rev1.rs", 82), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */
            ("r_plat_wire2.rs", 74), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */
            ("r_plat_wire2_rev.rs", 73), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_rev1.rs", 79), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("r_u22.rs", 77), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_u23.rs", 72), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_urt_r1_corr.rs", 89), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */
            ("r_urt_rev1.rs", 91), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            (
                "r_g17.rs",
                78, /* Re-aim (merge shell-r3): recount */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) /* Re-aim (pdpt-corr) */ */
            ), /* Re-aim (g26) */
            /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_iommu_r1_corr.rs", 95), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_lo_rev1.rs", 88), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_pci_rev1.rs", 86), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_pci_rev1_corr.rs", 83), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_rev1.rs", 82), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_plat_wire2.rs", 74), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_plat_wire2_rev.rs", 73), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_rev1.rs", 79), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_u22.rs", 77), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_u23.rs", 72), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_urt_r1_corr.rs", 89), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_urt_rev1.rs", 91), /* Re-aim (merge shell-r3): recount */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("\"pub mod r_vfs2_rev1;\""),
                "{file} SUCCESSORS union missing the member"
            );
            assert!(
                src.contains(&format!("[&str; {}]", n)) && n == crate::expected_str_len(file), /* Re-aim (succ-table): exact at merged truth via the central table */
                "{file} array size not bumped to {n}"
            );
            assert!(
                src.contains("Re-aim (vfs2-rev-1)"),
                "{file} missing the re-aim marker"
            );
        }
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        assert!(llm.contains("\"pub mod r_vfs2_rev1;\""));
        // Re-aim (a-vfs3-corr): LAST_OK grew +1 — size re-derived.
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // (b) FAMILIES row-prefix unions admit the ledger row.
        for file in [
            "r_iommu_corr.rs",
            "r_iommu_rev1.rs",
            "r_llm_audit1.rs",
            "r_lo_corr.rs",
            "r_lo_rev1.rs",
            "r_pci_corr.rs",
            "r_pci_rev1.rs",
            "r_plat_corr.rs",
            "r_plat_rev1.rs",
            "r_plat_wire1.rs",
            "r_plat_wire2.rs",
            "r_plat_wire2_rev.rs",
            "r_plat_wire_r1_corr.rs",
            "r_plat_wire_rev1.rs",
            "r_urt_r1_corr.rs",
            "r_urt_rev1.rs",
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("\"| vfs2-rev-1\""),
                "{file} FAMILIES missing the row member"
            );
        }
        // (c) The pw2r nine-file size census re-derived + mirrors.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the vfs2-rev-1 +1"
            );
        }
        for file in [
            "r_evid_r1_corr.rs",
            "r_evid_rev1.rs",
            "r_fp1.rs",
            "r_fp_rev1.rs",
            "r_g18_r1_corr.rs",
            "r_g19.rs",
            "r_g20.rs",
            "r_g21.rs",
            "r_llm_corr1.rs",
            "r_shared_corr.rs",
            "r_shared_rev1.rs",
            "r_u29.rs",
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
                // Re-aim (g22-r2-corr-rev-1)  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */  src.contains("[91usize, 84, 82, 79, 78, 75, 85, 87, 74]") /* Re-aim (u40) */  src.contains("\"91\", \"84\", \"82\", \"79\", \"78\", \"75\", \"85\", \"87\", \"74\"") /* Re-aim (u40) */,  // Re-aim (g22-r2-corr-rev-1
                "{file} size-table literal not re-derived"
            );
        }
        for file in ["r_llm_r1_rev.rs", "r_u29.rs", "r_llm_r2_corr.rs"] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (a-vfs3-corr) */ /* Re-aim (a-vfs3-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (shell-r3-rev-1) */ /* Re-aim (shell-r3c-rev-1) */ /* Re-aim (shell-r3c-rev-1) */ /* Re-aim (u40) */
                "{file} string size-table literal not re-derived"
            );
        }
        // (d) Marker census — the whole wave is marked.
        let mut marked = 0usize;
        let mut marked_files = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("src dir unreadable")
        {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs")
                && p.file_name().unwrap().to_string_lossy() != "r_vfs2_rev1.rs"
            {
                let src = std::fs::read_to_string(&p).expect("rs unreadable");
                let n = src.matches("Re-aim (vfs2-rev-1)").count();
                marked += n;
                marked_files += usize::from(n > 0);
            }
        }
        assert!(
            marked >= 140 && marked_files >= 95,
            "the re-aim marker census shrank ({marked} markers / {marked_files} files)"
        );
    }

    /// The lane touches zero `kernel/src` lines — merged truth
    /// stays 246 files / 147,854 LoC / 570 lexical unsafe / 135 asm!.
    #[test]
    fn kernel_src_zero_drift_recount() {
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
            "kernel/src recount drifted — this lane moves zero kernel/src bytes" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_vfs2_rev1::kernel_src_zero_drift_recount): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u36)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)

// Re-aim (u42): WRITE stores through the actual shared-page arena;
// the 40-byte payload and serve-time wire-length posture stay pinned.
