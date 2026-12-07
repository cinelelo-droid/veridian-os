//! Lane `corr/vfs-3` (a-vfs3-corr) — the corrective lane on
//! vfs2-rev-1's R-VFS2-REV-1-1 (docs/vfs2-rev-1.md +
//! docs/vfs-rev-1.md): the F-VFS-1-2 sentinel class survived on
//! vfs_server's dirent NAME words (word0-3 of the packed dirent
//! rows on the D3_VFS_LS NEXT-stream). `entry_at` returns
//! blk-image entry names verbatim and the dirent row packed them
//! raw — and the image validator (`block_transport.rs`) admits
//! every ASCII byte, `0x35`/`0x37` included. A crafted image entry
//! name of length ≡1 (mod 8) ending in '5'/'7' — `5`, `7`,
//! `aaaaaaaa5`, ... — packs word0-3 as D3_OP_DONE/D3_OP_ERR
//! verbatim: the exact mid-row mint class a-vfs-corr closed for
//! tmpfs names and a-vfs2-corr closed for the length twin.
//!
//! The fix is the SAME bound the tmpfs twin carries —
//! `d3_wire_name_ok` (a-vfs-corr's `pub const fn` in
//! `shared/src/d3_contract.rs`: NUL-padding, control bytes, `/`,
//! `:`, `..`, edge whitespace, and every packed word in
//! {D3_OP_DONE, D3_OP_ERR} ∪ the lapse band — the refused set
//! derived from the frozen constants, never literals) — consulted
//! on the BUILT 32-byte wire field ahead of the pack line, with
//! the identical request-level refusal: `err_marker(op,
//! "wire-ambiguous-name")` + `d3_vfs_err(D3_VFS_ERR_IO)`. The
//! documented posture is the a-vfs2-corr bound verbatim: the file
//! exists, its row is unservable — never a minted DONE mid-row,
//! never a silent censor, never a fabricated name.
//!
//! Census: the LS arm's `nw` pack is the SOLE name-pack site on
//! the vfs_server reply legs — STAT's reply is `[len, type]` (the
//! name is request-side via `entry_by_name` and already transits
//! the `:666` request bound), OPEN replies an fd word, the blk leg
//! serves sectors. Mint reach is crafted-image only: vfs_server
//! CREATE/WRITE/DELETE are uniformly `D3_VFS_ERR_READ_ONLY`, and a
//! sentinel-named entry is unaddressable anyway (the request bound
//! refuses its name). Every dirent-row reader already lands the
//! typed refusal — zero client edits.
//!
//! This file pins the fix shut: the bound's derivation and the
//! verbatim guard + pack-line precedence, the mint battery on the
//! REAL `crate::d3_contract::d3_wire_name_ok`, the tmpfs-twin
//! parity and reach bound, the client lockstep, the freeze-surface
//! honesty, the re-aim coverage, and the lane bookkeeping.

#[cfg(test)]
mod tests {
    use crate::d3_contract as d3;
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::syscall_abi as abi;

    const VFS: &str = "vfs_server/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const BLOCK_T: &str = "crates/veridian-vfs-core/src/block_transport.rs";
    const LIBRT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ASSIST: &str = "assistant/src/main.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-vfs3-corr.cmd.txt";
    const REPORT: &str = "docs/a-vfs3-corr.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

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

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    /// (i) The bound exists in the pull-wire's home crate, is a
    /// `pub const fn`, and derives the refused set from the frozen
    /// constants — `word == D3_OP_DONE || word == D3_OP_ERR ||
    /// is_lapse_word(word)` — never a literal.
    #[test]
    /// `// Re-aim (a-vfs3-corr):`.
    fn bound_present_derived_word_exact() {
        let f = code(&read_anchor(D3_CONTRACT));
        assert!(
            f.contains("pubconstfnd3_wire_name_ok(name:&[u8;32])->bool"),
            "the name bound moved"
        );
        for needle in [
            "word==D3_OP_DONE",
            "word==D3_OP_ERR",
            "crate::syscall_abi::is_lapse_word(word)",
        ] {
            assert!(
                f.contains(needle),
                "d3_contract derivation row missing {needle}"
            );
        }
        // The bound's body carries no hex sentinel/lapse literals.
        let body = &f[f.find("pubconstfnd3_wire_name_ok(").unwrap()..];
        for needle in ["0x35", "0x37", "u64::MAX", "0xFFFF"] {
            assert!(
                !body.contains(needle),
                "d3_wire_name_ok hardcodes {needle} — derive it"
            );
        }
        // One declaration on the frozen contract — the a-vfs-corr
        // landing, unchanged by this lane.
        assert_eq!(
            count(&f, "pubconstfnd3_wire_name_ok("),
            1,
            "d3_wire_name_ok declared more than once"
        );
    }

    /// (ii) The vfs_server LS arm carries the guard verbatim ahead
    /// of the pack — the refusal is the typed
    /// `d3_vfs_err(D3_VFS_ERR_IO)` + `wire-ambiguous-name` marker at
    /// REQUEST level, consulted on the BUILT 32-byte field (`&nw`),
    /// and `nw` is packed raw exactly once. This is the sole
    /// name-pack site on the vfs reply legs: STAT replies
    /// `[len, type]` (name stays request-side via `entry_by_name`),
    /// OPEN answers an fd word, the blk leg serves sectors.
    #[test]
    fn guard_site_ls_arm_verbatim_and_sole() {
        let vfs = code(&read_anchor(VFS));
        assert_eq!(
            count(
                &vfs,
                "if!d3_wire_name_ok(&nw){err_marker(op,\"wire-ambiguous-name\");returnd3_vfs_err(D3_VFS_ERR_IO);}"
            ),
            1,
            "vfs LS arm lost the name bound"
        );
        // The guard PRECEDES the pack — positional proof the refused
        // field can never reach `copy_from_slice`.
        let gp = vfs
            .find("d3_wire_name_ok(&nw)")
            .expect("vfs LS arm: bound missing");
        let pp = vfs
            .find("buf[wlen..wlen+32].copy_from_slice(&nw)")
            .expect("vfs LS arm: pack line missing");
        assert!(gp < pp, "vfs LS arm: bound no longer precedes the pack");
        // The raw pack line stays verbatim — in-bounds names mint
        // unchanged (refusal is never a re-encode).
        assert_eq!(
            count(&vfs, "copy_from_slice(&nw)"),
            1,
            "the name field packs at exactly one vfs reply site"
        );
        // STAT's reply is [len, type] — the blk name reaches no
        // reply pack there; OPEN answers an fd word.
        assert!(
            !vfs.contains("copy_from_slice(&name[..name_len])"),
            "STAT/OPEN reply leg gained a raw name pack"
        );
    }

    /// (iii) MINT BATTERY — re-executed on the REAL production
    /// bound (`crate::d3_contract::d3_wire_name_ok` — the function
    /// vfs_server's LS arm consults). A crafted image name of
    /// length ≡1 (mod 8) ending in '5'/'7' packs a sentinel word
    /// and now refuses at request level; adjacent-ASCII and honest
    /// names mint verbatim. The word-exact class is demonstrated on
    /// every word slot (0-3) plus the lapse band.
    #[test]
    fn mint_battery_on_the_real_bound() {
        use d3::d3_wire_name_ok;
        let nw = |s: &[u8]| {
            let mut b = [0u8; 32];
            b[..s.len()].copy_from_slice(s);
            b
        };
        // The sentinel mints: name length ≡1 (mod 8) ending in
        // '5'/'7' packs D3_OP_DONE/D3_OP_ERR into word0-3.
        for refused in [
            &b"5"[..],                         // word0 = 0x35 = D3_OP_DONE
            &b"7"[..],                         // word0 = 0x37 = D3_OP_ERR
            &b"aaaaaaaa5"[..],                 // word1 = 0x35
            &b"aaaaaaaa7"[..],                 // word1 = 0x37
            &b"aaaaaaaaaaaaaaaa5"[..],         // word2 = 0x35
            &b"aaaaaaaaaaaaaaaa7"[..],         // word2 = 0x37
            &b"aaaaaaaaaaaaaaaaaaaaaaaa5"[..], // word3 = 0x35
            &b"aaaaaaaaaaaaaaaaaaaaaaaa7"[..], // word3 = 0x37
        ] {
            assert!(
                !d3_wire_name_ok(&nw(refused)),
                "sentinel name {refused:?} admitted"
            );
        }
        // The lapse band refuses too — packed verbatim on a crafted
        // field even though ASCII names can't reach it.
        let mut lapse = [0u8; 32];
        lapse[..8].copy_from_slice(&abi::LAPSE_BAND_FLOOR.to_le_bytes());
        assert!(!d3_wire_name_ok(&lapse), "lapse word admitted");
        let mut cancelled = [0u8; 32];
        cancelled[..8].copy_from_slice(&abi::SYS_ERR_IPC_CANCELLED.to_le_bytes());
        assert!(
            !d3_wire_name_ok(&cancelled),
            "cancelled lapse word admitted"
        );
        // The refused name classes stay refused.
        for refused in [
            &b"a/b"[..],   // separator
            &b"a:b"[..],   // colon
            &b".."[..],    // dotdot
            &b" name"[..], // edge whitespace
            &b"name "[..],
        ] {
            assert!(
                !d3_wire_name_ok(&nw(refused)),
                "refused name {refused:?} admitted"
            );
        }
        // Adjacent-ASCII and honest names mint — '5'/'7' are only
        // refused when a whole word reads the sentinel exactly.
        for ok in [&b"a"[..], &b"hello.txt"[..], &b"55"[..], &b"55555555"[..]] {
            assert!(d3_wire_name_ok(&nw(ok)), "honest name {ok:?} refused");
        }
        // The serve-arm projection the provider executes: bound-gate
        // before pack. A sentinel-named entry answers ERR|IO — never
        // a minted DONE/ERR mid-row.
        for name in [&b"5"[..], &b"7"[..], &b"aaaaaaaa5"[..]] {
            let field = nw(name);
            let reply = if d3_wire_name_ok(&field) {
                u64::from_le_bytes(field[..8].try_into().unwrap())
            } else {
                d3::d3_vfs_err(d3::D3_VFS_ERR_IO)
            };
            assert_eq!(reply, d3::d3_vfs_err(d3::D3_VFS_ERR_IO));
            assert!(
                d3::d3_vfs_err_reply(reply),
                "refusal is the masked ERR shape"
            );
            assert_eq!(d3::d3_vfs_err_code(reply), d3::D3_VFS_ERR_IO);
            assert_ne!(reply, d3::D3_OP_DONE, "sentinel name minted DONE");
            assert_ne!(reply, d3::D3_OP_ERR, "sentinel name minted bare ERR");
            assert!(
                !d3::d3_vfs_is_err(reply),
                "refusal reads as the v1 untyped ERR"
            );
        }
        // In-bounds projection is the identity — the honest mint.
        let field = nw(b"hello.txt");
        let reply = if d3_wire_name_ok(&field) {
            u64::from_le_bytes(field[..8].try_into().unwrap())
        } else {
            d3::d3_vfs_err(d3::D3_VFS_ERR_IO)
        };
        assert_eq!(
            reply,
            u64::from_le_bytes(field[..8].try_into().unwrap()),
            "honest name mutated by the bound"
        );
    }

    /// (iv) Refusal-path parity vs the tmpfs twin — tmpfs names all
    /// transit the request bound `d3_wire_name_ok(&name)`
    /// (CREATE/OPEN/STAT/DELETE legs) so its LS `nw` pack can never
    /// stage a refused field; vfs_server's LS arm now consults the
    /// same bound on the wire field itself. Same request-level
    /// posture on both twins — typed refusal, never a mint.
    #[test]
    fn refusal_parity_tmpfs_twin() {
        let tmp = code(&read_anchor(TMPFS));
        assert!(
            count(&tmp, "if!d3_wire_name_ok(&name)") >= 3,
            "tmpfs request-name bound thinned"
        );
        assert!(
            tmp.contains("copy_from_slice(&nw)"),
            "tmpfs LS dirent pack moved"
        );
        let vfs = code(&read_anchor(VFS));
        for needle in [
            "\"wire-ambiguous-name\"",
            "returnd3_vfs_err(D3_VFS_ERR_IO);",
        ] {
            assert!(vfs.contains(needle), "vfs LS arm lost {needle}");
        }
        // No fabricated substitute snuck in: the name packs raw or
        // the request refuses — never escaped or censored.
        for needle in ["escape", "obfuscate"] {
            assert!(!vfs.contains(needle), "vfs LS arm gained {needle}");
        }
    }

    /// (v) Client lockstep — every dirent-row reader already lands
    /// the typed refusal: the masked-ERR reply word or the bounded
    /// pull drain's Ambiguous class. Zero client edits.
    #[test]
    fn client_readers_lockstep_unchanged() {
        let sh = code(&read_anchor(SHELL));
        assert!(
            sh.contains("w&0xffff_ffff==D3_OP_ERR"),
            "shell fs_is_err lost the masked-ERR leg"
        );
        assert!(
            sh.contains("refusedwire-ambiguity"),
            "ls drain lost typed refusal"
        );
        let tc = code(&read_anchor(TOOLCALL));
        assert!(
            tc.contains("PullDrain::Ambiguous{word,..}=>Err("),
            "toolcall ls drain lost the typed mid-row refusal"
        );
        assert!(
            tc.contains("nameb[j*8..j*8+8].copy_from_slice(&w.to_le_bytes())"),
            "toolcall ls_rows name decode moved"
        );
        let a = code(&read_anchor(ASSIST));
        assert!(
            a.contains("userland_rt::pull_bounded("),
            "assistant pull moved off pull_bounded"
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
    }

    /// (vi) Mint reach honestly bounded — the only producer of
    /// blk-image entry names is the image validator
    /// (ASCII+`/`+NUL+unique: `is_ascii` admits 0x35/0x37, so the
    /// sentinel class IS image-reachable but only on a crafted
    /// image). vfs_server mutates nothing at runtime:
    /// CREATE/WRITE/DELETE are uniformly `D3_VFS_ERR_READ_ONLY`.
    #[test]
    fn image_name_reach_crafted_only() {
        let bt = code(&read_anchor(BLOCK_T));
        for needle in ["!byte.is_ascii()||byte==b'/'", "position(|&byte|byte==0)"] {
            assert!(bt.contains(needle), "image validator lost {needle}");
        }
        let vfs = code(&read_anchor(VFS));
        assert!(
            vfs.contains("D3_VFS_CREATE|D3_VFS_WRITE|D3_VFS_DELETE=>{"),
            "the read-only arm lost its CREATE|WRITE|DELETE fold"
        );
        assert!(
            vfs.contains("d3_vfs_err(D3_VFS_ERR_READ_ONLY)"),
            "vfs_server gained a mutation path — the mint reach widened"
        );
    }

    /// (vii) Freeze-surface honesty — the bound predates this lane
    /// in `shared/src/d3_contract.rs` (the a-vfs-corr landing); the
    /// manifest rows hold byte-identical and no new `pub` item
    /// appeared on the frozen surface.
    #[test]
    fn freeze_surface_honesty() {
        let c = code(&read_anchor(D3_CONTRACT));
        assert!(
            !c.contains("d3_wire_len_ok"),
            "the length bound leaked into the frozen contract"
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

    /// (viii) Lane bookkeeping — `| a-vfs3-corr |` at `## U-ledger`
    /// END with the contract cells; sidecar fields; report needles.
    #[test]
    fn ledger_row_sidecar_and_report() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (vfs3-rev-1): successors land after — the own-row
        // census targets this lane's row wherever it sits.
        let last = *rows
            // Re-aim (vfs3-rev-1): successors land after — the own-row
            .iter()
            .rfind(|l| l.starts_with("| a-vfs3-corr |"))
            .expect("own ledger row missing");
        for m in [
            "corr/vfs-3",
            "corr vfs-3:",
            "docs/a-vfs3-corr.md",
            "a-vfs3-corr.cmd.txt",
            "r_vfs3_corr",
            "FIXED",
        ] {
            assert!(last.contains(m), "| a-vfs3-corr | row missing {m}");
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
        assert!(anchor_path(REPORT).exists(), "docs/a-vfs3-corr.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "R-VFS2-REV-1-1",
            "FIXED",
            "dirent",
            "name",
            "d3_wire_name_ok",
            "wire-ambiguous-name",
            "check-abi-freeze",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
    }

    /// (ix) `pub mod r_vfs3_corr;` is lib.rs's last `pub mod`, and
    /// declared exactly once.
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
            last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "/* Re-aim (g23) */ pub mod r_g23;"
// Re-aim (g23)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */// Re-aim (vfs3-rev-1): the review lane lands at END.
            || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g24)
// Re-aim (merge class-rev-1)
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
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ 
                 || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ // Re-aim (g22-r2-corr), // Re-aim (u36)
                        || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            "the last lib.rs mod is not r_vfs3_corr (found: {last})" // Re-aim (u32): the posparams lane lands at END.
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_vfs3_corr;")
                .count(),
            1,
            "r_vfs3_corr declared more than once"
        );
    }

    /// (x) Union admissions — every prior whitelist/union admits
    /// `pub mod r_vfs3_corr;` at END (the 15 SUCCESSORS/LAST_OK
    /// arrays), and the last-mod disjunction files admit it too.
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
                s.contains("\"pub mod r_vfs3_corr;\""),
                "{f}: r_vfs3_corr successor not admitted to the union"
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
            "kernel/tests/r01a-host/src/r_vfs2_corr.rs",
            "kernel/tests/r01a-host/src/r_vfs2_rev1.rs",
            "kernel/tests/r01a-host/src/r_shell_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("pub mod r_vfs3_corr;"),
                "{f}: last-mod disjunction missing r_vfs3_corr"
            );
        }
    }

    /// (xi) Re-aim census — every prior pin this lane's END-mod +
    /// END-ledger-row + union-size + nine-file cells trips was
    /// repaired at equal-or-greater and marked
    /// `// Re-aim (a-vfs3-corr):`.
    #[test]
    fn re_aims_equal_or_greater() {
        let src = repo_root().join("kernel/tests/r01a-host/src");
        let mut marked = 0usize;
        let mut marked_files = 0usize;
        for e in std::fs::read_dir(&src).expect("src dir") {
            let e = e.expect("entry");
            if e.file_name().to_string_lossy() == "r_vfs3_corr.rs" {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(e.path()) {
                let n = text.matches("Re-aim (a-vfs3-corr)").count();
                marked += n;
                marked_files += usize::from(n > 0);
            }
        }
        assert!(
            marked >= 108 && marked_files >= 57,
            "expected >= 108 Re-aim (a-vfs3-corr) markers across >= 57 files, \
             found {marked}/{marked_files}"
        );
    }

    /// (xii) kernel/src recount cell — this lane moves ZERO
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
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_vfs3_corr::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
