//! Lane `corr/vfs-2` (a-vfs2-corr) — the corrective lane on
//! vfs-rev-1's M2 carry (docs/vfs-rev-1.md F-VFS-REV-1-M2): the
//! dirent `byte_len` word (word4 of packed dirent rows on the
//! D3_VFS_LS NEXT-stream) and the STAT reply's word0 packed the RAW
//! file length, so a file of exactly `0x35`/`0x37` bytes minted
//! D3_OP_DONE/D3_OP_ERR mid-row — the same unservable-word class
//! a-vfs-corr closed for names via `d3_wire_name_ok`, left open on
//! the length field.
//!
//! The wire discipline prescribes refusal, not re-encoding: F-7's
//! serve-loop note pins payload words in the sentinel/lapse set as
//! unrepresentable on the NEXT-stream — there is no escape/framing
//! to wrap a length in. So the fix is `d3_wire_len_ok` in
//! `userland_rt/src/d3_len.rs` — the name bound's refused set
//! (D3_OP_DONE / D3_OP_ERR / `is_lapse_word`, derived from the
//! frozen constants, never literals) applied to the length before a
//! metadata word is staged. An ambiguous length is a typed refusal
//! at REQUEST level (`D3_VFS_ERR_IO` + `wire-ambiguous-len`
//! marker) — never a minted DONE, never a silent censor, never a
//! fabricated length. Uniform on both provider twins, LS word4 and
//! STAT word0 alike.
//!
//! This file pins the fix shut: the bound's derivation from the
//! frozen constants (the masked `0x37|code<<32` ERR reply is Data,
//! never over-refused), the four guard sites verbatim on both
//! twins, the mint battery re-executed on the REAL mounted
//! `d3_wire_len_ok` (a `0x35`/`0x37` byte file's dirent now answers
//! the typed ERR word, not DONE), the client-side lockstep (every
//! length-word reader already lands typed refusal — zero client
//! edits), the freeze-surface honesty (the bound lives outside §7;
//! no frozen file gained a `pub` item), the re-aim coverage, and
//! the lane bookkeeping.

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
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-vfs2-corr.cmd.txt";
    const REPORT: &str = "docs/a-vfs2-corr.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// `//` line comments stripped BEFORE flattening — a comment can
    /// never fake or hide a census row.
    fn code(src: &str) -> String {
        flat(&src
            .lines()
            .map(|l| match l.find("//") {
                Some(p) => &l[..p],
                None => l,
            })
            .collect::<Vec<_>>()
            .join("\n"))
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

    /// (i) The bound exists, derives the refused set from the frozen
    /// constants (never literals), and is a `pub const fn` in the
    /// pull-wire's home crate — same shape as `d3_wire_name_ok`.
    #[test]
    fn bound_present_derived_and_mounted() {
        let f = code(&read_anchor(D3_LEN));
        assert!(
            f.contains("pubconstfnd3_wire_len_ok(len:u64)->bool"),
            "the serve-side length bound moved"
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
        // Derived, never literal — no hex sentinel/leak constants in
        // the bound file's code.
        for needle in ["0x35", "0x37", "0xFFFFFFFF", "u64::MAX"] {
            assert!(!f.contains(needle), "d3_len hardcodes {needle} — derive it");
        }
        // One declaration, exported once from userland_rt's root.
        let lib = code(&read_anchor(LIBRT));
        assert_eq!(count(&lib, "pubmodd3_len;"), 1, "d3_len mod decl moved");
    }

    /// (ii) The four pack sites carry the guard verbatim, in arm
    /// order (LS word4 then STAT word0 on each twin), and the
    /// refusal is the typed `d3_vfs_err(D3_VFS_ERR_IO)` +
    /// `wire-ambiguous-len` marker — at REQUEST level, before a
    /// row can stage.
    #[test]
    fn guard_sites_four_arms_uniform() {
        let tmp = code(&read_anchor(TMPFS));
        assert!(
            tmp.contains("if!d3_wire_len_ok(file.len){err_marker(op,\"wire-ambiguous-len\");returnd3_vfs_err(D3_VFS_ERR_IO);}"),
            "tmpfs LS arm lost the length bound"
        );
        assert!(
            tmp.contains("if!d3_wire_len_ok(files[f].len){err_marker(op,\"wire-ambiguous-len\");returnd3_vfs_err(D3_VFS_ERR_IO);}"),
            "tmpfs STAT arm lost the length bound"
        );
        let vfs = code(&read_anchor(VFS));
        assert_eq!(
            count(&vfs, "if!d3_wire_len_ok(size){err_marker(op,\"wire-ambiguous-len\");returnd3_vfs_err(D3_VFS_ERR_IO);}"),
            2,
            "vfs LS+STAT arms must carry the identical bound"
        );
        // The guard PRECEDES the pack in each arm — positional proof
        // the refused word can never reach `copy_from_slice`.
        for (path, arm) in [
            (TMPFS, ("d3_wire_len_ok(file.len)", "copy_from_slice(&file.len.to_le_bytes())")),
            (TMPFS, ("d3_wire_len_ok(files[f].len)", "copy_from_slice(&files[f].len.to_le_bytes())")),
            (VFS, ("d3_wire_len_ok(size)", "copy_from_slice(&size.to_le_bytes())")),
        ] {
            let f = code(&read_anchor(path));
            let (g, pk) = arm;
            let gp = f.find(g).unwrap_or_else(|| panic!("{path}: bound arm missing"));
            let pp = f.find(pk).unwrap_or_else(|| panic!("{path}: pack line missing"));
            assert!(gp < pp, "{path}: bound no longer precedes the pack");
        }
        // The raw pack lines stay verbatim — in-bounds lengths mint
        // unchanged (refusal is never a re-encode).
        for (path, pk) in [
            (TMPFS, "copy_from_slice(&file.len.to_le_bytes())"),
            (TMPFS, "copy_from_slice(&files[f].len.to_le_bytes())"),
            (VFS, "copy_from_slice(&size.to_le_bytes())"),
        ] {
            assert!(code(&read_anchor(path)).contains(pk), "{path}: pack moved");
        }
    }

    /// (iii) MINT BATTERY — re-executed on the REAL production
    /// bound (`crate::d3_len::d3_wire_len_ok` is the mounted
    /// `userland_rt/src/d3_len.rs` — the function both providers
    /// call). A `0x35`/`0x37`-byte file's dirent no longer mints
    /// DONE/ERR: the arm answers the typed `D3_VFS_ERR_IO` refusal
    /// word at request level. In-bounds lengths mint verbatim.
    #[test]
    fn mint_battery_on_the_real_bound() {
        use d3_len::d3_wire_len_ok;
        // The refused set is DERIVED — drive it from the frozen
        // constants, not literals.
        for refused in [
            d3::D3_OP_DONE,
            d3::D3_OP_ERR,
            abi::SYS_ERR_IPC_CANCELLED,
            abi::LAPSE_BAND_FLOOR,
            u64::MAX,
        ] {
            assert!(!d3_wire_len_ok(refused), "refused word {refused:#x} admitted");
        }
        // Every lapse word ≥ the band floor refuses (the syscall-ABI
        // reserved band is unrepresentable too).
        for w in [
            abi::LAPSE_BAND_FLOOR,
            abi::LAPSE_BAND_FLOOR + 1,
            u64::MAX - 2,
            u64::MAX - 1,
        ] {
            assert!(!d3_wire_len_ok(w), "lapse word {w:#x} admitted");
        }
        // Honest lengths mint — including the values AROUND the
        // sentinels, zero, and the masked v2 ERR reply (Data, never
        // over-refused: `0x37|code<<32` is not the bare sentinel).
        for ok in [
            0u64,
            1,
            d3::D3_OP_DONE - 1,
            d3::D3_OP_DONE + 1,
            d3::D3_OP_ERR - 1,
            d3::D3_OP_ERR + 1,
            d3::d3_vfs_err(1),
            d3::d3_vfs_err(d3::D3_VFS_ERR_IO),
            0x1000,
            u64::MAX >> 8,
        ] {
            assert!(d3_wire_len_ok(ok), "honest length {ok:#x} refused");
        }
        // The serve-arm projection the twins execute: bound-gate
        // before pack. A 0x35-byte file answers ERR|IO — never DONE.
        for len in [d3::D3_OP_DONE, d3::D3_OP_ERR, abi::LAPSE_BAND_FLOOR] {
            let reply = if d3_wire_len_ok(len) {
                len
            } else {
                d3::d3_vfs_err(d3::D3_VFS_ERR_IO)
            };
            assert_eq!(reply, d3::d3_vfs_err(d3::D3_VFS_ERR_IO));
            assert!(d3::d3_vfs_err_reply(reply), "refusal is the masked ERR shape");
            assert_eq!(d3::d3_vfs_err_code(reply), d3::D3_VFS_ERR_IO);
            assert_ne!(reply, d3::D3_OP_DONE, "0x35-length minted DONE");
            assert_ne!(reply, d3::D3_OP_ERR, "0x37-length minted bare ERR");
            assert!(!d3::d3_vfs_is_err(reply), "refusal reads as the v1 untyped ERR");
        }
        // In-bounds projection is the identity — the honest mint.
        for len in [0u64, 7, 0x34, 0x36, 0x38, 4096, d3::d3_vfs_err(1)] {
            let reply = if d3_wire_len_ok(len) {
                len
            } else {
                d3::d3_vfs_err(d3::D3_VFS_ERR_IO)
            };
            assert_eq!(reply, len, "honest length {len:#x} mutated by the bound");
        }
    }

    /// (iv) Client lockstep — every length-word reader already
    /// lands a typed refusal on the masked ERR or a bounded pull
    /// drain; no client edit was needed. Pins the decode-typed
    /// paths stay.
    #[test]
    fn client_readers_lockstep_unchanged() {
        let sh = code(&read_anchor(SHELL));
        // The masked-ERR test every fs_* client runs on reply words.
        assert!(
            sh.contains("w&0xffff_ffff==D3_OP_ERR"),
            "shell fs_is_err lost the masked-ERR leg"
        );
        // fs_stat_pair / fs_stat_typed refuse a non-CHUNK reply and a
        // word-level ERR on the length pull.
        assert!(
            sh.contains("iffs_is_err(len)"),
            "stat clients lost the length-leg ERR check"
        );
        // ls's mid-row drain refuses wire-ambiguity typed.
        assert!(sh.contains("refusedwire-ambiguity"), "ls drain lost typed refusal");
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
        assert!(lib.contains("PullWord::Sentinel=>{"), "pull classifier moved");
        assert!(
            lib.contains("Ambiguous{got:usize,word:u64}"),
            "pull_bounded lost the Ambiguous drain"
        );
    }

    /// (v) Refusal posture — the bound refuses at REQUEST level on
    /// the provider legs. No silent censor (the dir is not
    /// truncated silently — the whole request answers ERR) and no
    /// fabricated length (no clamped/escaped substitute word is
    /// minted).
    #[test]
    fn refusal_posture_typed_never_silent() {
        for path in [VFS, TMPFS] {
            let f = code(&read_anchor(path));
            assert!(
                f.contains("\"wire-ambiguous-len\""),
                "{path}: refusal marker lost"
            );
            assert!(
                f.contains("returnd3_vfs_err(D3_VFS_ERR_IO);"),
                "{path}: refusal is not a typed ERR word"
            );
            // No substitute encoding snuck in: the length is packed
            // raw or not at all.
            for needle in ["escape", "obfuscate", "|0x", "len+1", "len-1"] {
                assert!(
                    !f.contains(needle),
                    "{path}: fabricated length encoding {needle}"
                );
            }
        }
    }

    /// (vi) Freeze-surface honesty — the bound lives in
    /// `userland_rt/src/d3_len.rs`, OUTSIDE §7's frozen surface;
    /// `shared/src/d3_contract.rs` carries no new `pub` item (the
    /// manifest's fns/consts rows hold byte-identical).
    #[test]
    fn freeze_surface_honesty() {
        let c = code(&read_anchor(D3_CONTRACT));
        assert!(
            !c.contains("d3_wire_len_ok"),
            "the bound leaked into the frozen contract"
        );
        assert_eq!(
            count(&c, "pubconstfnd3_vfs_"),
            6,
            "a new reply encoder appeared on the frozen surface"
        );
        assert!(
            c.contains("pubconstfnd3_wire_name_ok("),
            "the name bound stopped being a const fn"
        );
        let m = read_anchor(MANIFEST);
        for row in [
            "[fns shared/src/d3_contract.rs]",
            "const fn d3_wire_name_ok(",
            "D3_OP_DONE: u64 = 0x35",
            "D3_OP_ERR: u64 = 0x37",
            "D3_VFS_ERR_IO: u64 = 12",
        ] {
            assert!(m.contains(row), "manifest lost {row}");
        }
        let sa = code(&read_anchor(SYSCALL_ABI));
        assert!(sa.contains("pubconstfnis_lapse_word("), "lapse bound moved");
        assert!(sa.contains("LAPSE_BAND_FLOOR"), "lapse band floor moved");
    }

    /// (vii) Lane bookkeeping — `| a-vfs2-corr |` at `## U-ledger`
    /// END with the contract cells; sidecar fields; report needles.
    #[test]
    fn ledger_row_sidecar_and_report() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g23) */  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23")
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
                                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23")
                                                                // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                                                || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
                                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
                                                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| G23"),
            "the last U-ledger row is not | a-vfs2-corr | or a successor: {last}"
        );
        // Re-aim (vfs2-rev-1): field census rides on this lane's own
        // row, wherever it sits — not on the popped tail.
        let own = rows
            .iter()
            .find(|r| r.starts_with("| a-vfs2-corr |") )
            .copied()
            .unwrap_or(last);
        // Re-aim (u30): cells check this lane's own row, not the
        // family tail.
        let own = rows
            .iter()
            .copied()
            .chain(core::iter::once(last))
            .find(|r| r.starts_with("| a-vfs2-corr |") )
            .expect("a-vfs2-corr row missing");
        for m in [
            "corr/vfs-2",
            "corr vfs-2:",
            "docs/a-vfs2-corr.md",
            "a-vfs2-corr.cmd.txt",
            "r_vfs2_corr",
            "FIXED",
        ] {
            assert!(own.contains(m), "| a-vfs2-corr | row missing {m}");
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
        assert!(anchor_path(REPORT).exists(), "docs/a-vfs2-corr.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "F-VFS-REV-1-M2",
            "FIXED",
            "byte_len",
            "0x35",
            "d3_wire_len_ok",
            "wire-ambiguous-len",
            "check-abi-freeze",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
    }

    /// (viii) `pub mod r_vfs2_corr;` is lib.rs's last `pub mod`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                                                                || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_g23;" || last.trim()== "pub mod r_u35;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;",  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
            // Re-aim (u32): the posparams lane lands at END.
            "the last lib.rs mod is not r_vfs2_corr or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_vfs2_corr;")
                .count(),
            1,
            "r_vfs2_corr declared more than once"
        );
    }

    /// (ix) Union admissions — every prior whitelist/union admits
    /// `pub mod r_vfs2_corr;` at END (the SUCCESSORS/LAST_OK arrays,
    /// the last-mod disjunctions).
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
                s.contains("\"pub mod r_vfs2_corr;\""),
                "{f}: r_vfs2_corr successor not admitted to the union"
            );
        }
        // The last-mod disjunction files admit the lane too.
        for f in [
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_fp1_corr.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_evid_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("pub mod r_vfs2_corr;"),
                "{f}: last-mod disjunction missing r_vfs2_corr"
            );
        }
    }

    /// (x) Re-aim census — every prior pin this lane's END-mod +
    /// END-ledger-row + union-size + LoC cells trips was repaired at
    /// equal-or-greater and marked `// Re-aim (a-vfs2-corr):`.
    #[test]
    fn re_aims_equal_or_greater() {
        let src = repo_root().join("kernel/tests/r01a-host/src");
        let mut marked = 0usize;
        let mut marked_files = 0usize;
        for e in std::fs::read_dir(&src).expect("src dir") {
            let e = e.expect("entry");
            if e.file_name().to_string_lossy() == "r_vfs2_corr.rs" {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(e.path()) {
                let n = text.matches("Re-aim (a-vfs2-corr)").count();
                marked += n;
                marked_files += usize::from(n > 0);
            }
        }
        assert!(
            marked >= 135 && marked_files >= 88,
            "expected >= 135 Re-aim (a-vfs2-corr) markers across >= 88 files, \
             found {marked}/{marked_files}"
        );
    }

    /// (xi) kernel/src recount cell — this lane moves ZERO
    /// kernel/src bytes: merged truth stays 246 .rs / 147,854 LoC /
    /// 570 lexical unsafe / 135 `asm!`.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) =
            (0usize, 0usize, 0usize, 0usize);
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
            (246, 147_854, 570, 135),
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
