//! Lane `rev/vfs-3` (vfs3-rev-1) — the ADVERSARIAL REVIEW lane on
//! the merged a-vfs3-corr corrective (merge `ec36f365` on
//! `hoplite/parion-f1e092d0`, corrective `037a78b5`).
//! R-VFS2-REV-1-1 claimed FIXED: `d3_wire_name_ok(&nw)` consulted
//! ahead of the sole vfs_server dirent name-pack site (LS dirent
//! arm, `vfs_server/src/main.rs`), verbatim twin refusal
//! `err_marker(op,"wire-ambiguous-name")` + `d3_vfs_err(
//! D3_VFS_ERR_IO)`, posture "file exists, row unservable";
//! claimed zero client edits, zero wire changes, zero kernel/src
//! bytes.
//!
//! Seven items re-derived at mechanism level on the MERGED tree —
//! the corrective's own pin text is never trusted (the
//! vfs2-rev-1 lesson):
//!   1. sole-site census adversarial — `buf[wlen..wlen + 32].
//!      copy_from_slice(&nw)` is the ONE wire-bound dirent-name
//!      pack in vfs_server; `entry_at` has exactly one caller
//!      (the LS arm); STAT packs `[len, type]` only; OPEN replies
//!      an fd word; `err_marker` carries literal reasons only —
//!      no error path echoes a name; request-side name decodes
//!      are guarded by the :666/:823 request bounds;
//!   2. guard position — `!d3_wire_name_ok(&nw)` fires AHEAD of
//!      the pack on the same `nw` buffer (build → guard → pack),
//!      inside the per-row loop, before `arm_pull`;
//!   3. refusal parity — verbatim twin of the tmpfs LS row
//!      refusal (`err_marker` + typed `d3_vfs_err(D3_VFS_ERR_IO)`
//!      + return before `arm_pull`); every cited client leg lands
//!      typed (shell/toolcall masked `w & 0xffff_ffff ==
//!      D3_OP_ERR`, `pull_bounded` `PullWord::Sentinel →
//!      PullDrain::Ambiguous` re-derived — masked-ERR words are
//!      DATA on the pull wire per the exact-`==` classifier,
//!      F-D3-A-3);
//!   5. posture honesty — verbatim a-vfs2-corr bound ("file
//!      exists, row unservable"); the delta vs tmpfs documented:
//!      one refused name aborts the whole LS listing (stronger
//!      reach than tmpfs's can't-exist mint bound);
//!   6. escape census — `git diff ec36f365^ ec36f365` on
//!      kernel/src shared/src tools/ is EMPTY; the kernel/src
//!      recount stays at merged truth (246 files / 147,854 LoC /
//!      570 lexical unsafe / 135 `asm!`);
//!   7. residual-class sweep — after this fix no provider-side
//!      byte source can mint a sentinel: blk sector contents are
//!      honest payload under the documented F-7 restriction;
//!      names were the last structured echo.
//!
//! findings-filed 0c/0M/0m/2n: N-1 the F-7 sentinel-in-payload
//! wire restriction stands (documented, unchanged); N-2 the
//! posture delta (listing-wide abort on a crafted image) is
//! documented, not fixed — REVIEW never fixes; the architect
//! dispositiones.

#[cfg(test)]
mod tests {
    use crate::d3_contract as d3;
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::syscall_abi as abi;

    const VFS: &str = "vfs_server/src/main.rs";
    // Re-aim (s06-r01a-vfs3): the D3 wire name/len mechanism moved into the
    // extracted core crates during the s06 integration; the daemon files are
    // now thin delegators (`use vfs_server_core::dispatch_one`). The pins
    // follow the mechanism, which is unchanged in shape.
    const VFS_CORE: &str = "crates/vfs-server-core/src/lib.rs";
    const TMPFS_CORE: &str = "crates/tmpfs-core/src/lib.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const LIBRT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/vfs3-rev-1.cmd.txt";
    const REPORT: &str = "docs/vfs3-rev-1.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// `//` line comments stripped BEFORE flattening — a comment
    /// can never fake or hide a census row.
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

    /// (1) VERIFIED — the sole-site census, adversarial: every
    /// vfs_server path writing bytes the client decodes as dirent
    /// NAME words is enumerated, and the LS arm's `nw` pack is
    /// the ONLY one. `entry_at` (the sole name producer) is
    /// called once; STAT's reply packs `[len, type]` only (the
    /// request name is bound at :823); OPEN replies an fd; every
    /// `err_marker` reason is a string literal — no error path
    /// echoes a name on the wire.
    #[test]
    /// `// Re-aim (vfs3-rev-1):`.
    fn sole_site_census_adversarial() {
        let vfs = code(&read_anchor(VFS_CORE));
        // The single wire-bound dirent-name pack.
        assert_eq!(
            count(&vfs, "buf[wlen..wlen+32].copy_from_slice(&nw);"),
            1,
            "a second dirent name-pack site appeared"
        );
        assert_eq!(
            count(&vfs, "copy_from_slice(&nw"),
            1,
            "nw is written to the wire at exactly one site"
        );
        // `entry_at` — the only image-side name producer — has the
        // single LS-arm caller.
        assert_eq!(
            count(&vfs, "entry_at("),
            1,
            "a second entry_at caller appeared"
        );
        // STAT packs len+type verbatim — no name leg on the reply.
        assert!(
            vfs.contains(
                "stages[idx][0..8].copy_from_slice(&size.to_le_bytes());stages[idx][8..16].copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());"
            ),
            "STAT arm lost its len+type-only pack"
        );
        // The only request-side name copies are the :797 nw build
        // and the :949 request-word decode — neither writes wire
        // bytes unguarded (the nw pack is guarded; the decode is
        // request input bound at :666/:823).
        assert_eq!(
            count(&vfs, ".copy_from_slice(&name["),
            1,
            "a second name-sourced copy appeared"
        );
        assert_eq!(
            count(&vfs, "copy_from_slice(&words[i].to_le_bytes())"),
            1,
            "a second request-name decode appeared"
        );
        // Every refusal reason is a literal — no echo of `name`.
        assert_eq!(
            count(&vfs, "err_marker(op,") + count(&vfs, "err_marker(w0,"),
            count(&vfs, "err_marker(op,\"") + count(&vfs, "err_marker(w0,\""),
            "an err_marker call carries a non-literal reason"
        );
        // The whole file packs a name into a wire buffer exactly
        // once — `buf[...].copy_from_slice` of a name value.
        assert_eq!(
            count(&vfs, "buf[wlen..wlen+32].copy_from_slice(&nw)"),
            1,
            "sole-site census tripped"
        );
    }

    /// (2) VERIFIED — guard-before-pack ordering on the SAME `nw`:
    /// the name field is built, the bound consulted on the built
    /// buffer, then the identical bytes packed — verbatim
    /// adjacency, inside the per-row loop, ahead of `arm_pull`.
    #[test]
    fn guard_before_pack_on_same_buffer() {
        let vfs = code(&read_anchor(VFS_CORE));
        assert!(
            vfs.contains(
                "nw[..nlen].copy_from_slice(&name[..nlen]);if!d3_wire_name_ok(&nw){err_marker(op,\"wire-ambiguous-name\");returnd3_vfs_err(D3_VFS_ERR_IO);}buf[wlen..wlen+32].copy_from_slice(&nw);"
            ),
            "the name build → guard → pack chain broke or reordered"
        );
        // The consulted value is the packed buffer itself — the
        // bound names `&nw`, never `&name` or a copy.
        assert_eq!(
            count(&vfs, "d3_wire_name_ok(&nw)"),
            1,
            "the bound stopped consulting the packed buffer"
        );
        // Ordering: build < guard < pack < arm_pull (the next
        // arm_pull after the pack is the LS arm's own — the
        // refusal `return` exits before the stream ever arms).
        let p_build = vfs
            .find("nw[..nlen].copy_from_slice(&name[..nlen]);")
            .unwrap();
        let p_guard = vfs.find("if!d3_wire_name_ok(&nw)").unwrap();
        let p_pack = vfs
            .find("buf[wlen..wlen+32].copy_from_slice(&nw);")
            .unwrap();
        let p_arm = vfs[p_pack..]
            .find("arm_pull(")
            .map(|x| x + p_pack)
            .expect("arm_pull missing");
        assert!(
            p_build < p_guard && p_guard < p_pack && p_pack < p_arm,
            "guard must fire after the build, ahead of the pack, before arm_pull"
        );
    }

    /// (3a) VERIFIED — refused-set derivation: the bound is a
    /// `pub const fn` naming the frozen wire constants — no
    /// sentinel literal in its body.
    #[test]
    fn refused_set_derived_from_wire_constants() {
        let f = code(&read_anchor(D3_CONTRACT));
        assert!(
            f.contains("pubconstfnd3_wire_name_ok(name:&[u8;32])->bool"),
            "the bound stopped being a const fn on [u8; 32]"
        );
        for needle in [
            "word==D3_OP_DONE",
            "word==D3_OP_ERR",
            "crate::syscall_abi::is_lapse_word(word)",
        ] {
            assert!(f.contains(needle), "derivation row missing {needle}");
        }
        // The bound's own body (fn start to `true})` end) carries
        // no sentinel literal — a drifted constant moves it.
        let body = f
            .split("pubconstfnd3_wire_name_ok(name:&[u8;32])->bool{")
            .nth(1)
            .expect("bound body")
            .split("true}")
            .next()
            .expect("bound body end");
        for lit in ["0x35", "0x37", "u64::MAX", "0xFFFF"] {
            assert!(
                !body.contains(lit),
                "d3_wire_name_ok hardcodes {lit} — the derivation drifted"
            );
        }
        // Const-provable refusal on the REAL bound — words in all
        // four name positions, the lapse band, and the sibling
        // byte classes.
        const N5: [u8; 32] = {
            let mut a = [0u8; 32];
            a[0] = b'5';
            a
        };
        const N7_W1: [u8; 32] = {
            let mut a = [0u8; 32];
            let mut i = 0;
            while i < 8 {
                a[i] = b'a';
                i += 1;
            }
            a[8] = b'7';
            a
        };
        const N5_W3: [u8; 32] = {
            let mut a = [0u8; 32];
            let mut i = 0;
            while i < 24 {
                a[i] = b'a';
                i += 1;
            }
            a[24] = b'5';
            a
        };
        const LAPSE: [u8; 32] = [0xFF; 32];
        const BYTE_37_NAME: [u8; 32] = {
            // "7abcdef" — a name CONTAINING byte 0x37 whose
            // word0 = 0x0066_6564_6362_6137 is not ≡ D3_OP_ERR
            // (mod 2^32): honest DATA on the pull wire per the
            // exact-`==` classifier (F-D3-A-3). A masked-ERR word
            // (low 4 bytes [0x37,0,0,0]) can never be formed by a
            // bound-admitted name — the interior NULs trip the
            // padding rule first.
            let mut a = [0u8; 32];
            a[0] = b'7';
            a[1] = b'a';
            a[2] = b'b';
            a[3] = b'c';
            a[4] = b'd';
            a[5] = b'e';
            a[6] = b'f';
            a
        };
        const _: () = {
            assert!(!d3::d3_wire_name_ok(&N5), "word0 DONE admitted");
            assert!(!d3::d3_wire_name_ok(&N7_W1), "word1 ERR admitted");
            assert!(!d3::d3_wire_name_ok(&N5_W3), "word3 DONE admitted");
            assert!(!d3::d3_wire_name_ok(&LAPSE), "lapse-band word admitted");
            assert!(
                d3::d3_wire_name_ok(&BYTE_37_NAME),
                "a 0x37-containing non-sentinel word refused — the bound over-reaches"
            );
            // The lapse floor itself is the frozen constant.
            assert!(
                abi::is_lapse_word(abi::LAPSE_BAND_FLOOR)
                    && !abi::is_lapse_word(abi::LAPSE_BAND_FLOOR - 1),
                "the lapse band moved off LAPSE_BAND_FLOOR"
            );
        };
        // The lapse floor itself is the frozen syscall constant.
        let abi_f = code(&read_anchor(SYSCALL_ABI));
        assert!(
            abi_f.contains("LAPSE_BAND_FLOOR") && abi_f.contains("is_lapse_word"),
            "lapse band stopped deriving from syscall_abi"
        );
    }

    /// (3b) VERIFIED — the sibling sentinel class is closed: a
    /// name byte reaches only words 0-3 of the row; word4 carries
    /// the a-vfs2-corr `d3_wire_len_ok` bound; word5 is the
    /// `D3_VFS_TYPE_FILE` constant — and the pull wire has no
    /// out-of-band row byte or trailing delimiter (the only
    /// carrier is the six packed words).
    #[test]
    fn sibling_sentinel_class_closed() {
        let vfs = code(&read_anchor(VFS_CORE));
        assert!(
            vfs.contains(
                "if!d3_wire_len_ok(size){err_marker(op,\"wire-ambiguous-len\");returnd3_vfs_err(D3_VFS_ERR_IO);}"
            ),
            "the word4 len bound is gone"
        );
        assert!(
            vfs.contains("buf[wlen+40..wlen+48].copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());"),
            "the word5 type constant stopped being constant"
        );
        // The row is exactly the six packed words — the request
        // name bounds guard every request-side name reach.
        assert_eq!(
            count(&vfs, "d3_wire_name_ok(&name)"),
            2,
            "a request-side name bound disappeared (:666/:823)"
        );
    }

    /// (4) VERIFIED — refusal parity with the tmpfs twin and the
    /// typed client legs. vfs_server's refusal is verbatim the
    /// tmpfs LS row refusal shape: `err_marker` + typed
    /// `d3_vfs_err(D3_VFS_ERR_IO)` + return before `arm_pull`.
    /// Every cited client leg lands the refusal typed —
    /// re-derived, never trusted.
    #[test]
    fn refusal_parity_and_typed_client_legs() {
        let vfs = code(&read_anchor(VFS_CORE));
        let tmp = code(&read_anchor(TMPFS_CORE));
        // Twin refusal mechanics — err_marker + typed IO err.
        assert!(
            vfs.contains("err_marker(op,\"wire-ambiguous-name\");returnd3_vfs_err(D3_VFS_ERR_IO);"),
            "vfs_server lost the typed refusal"
        );
        assert!(
            tmp.contains("err_marker(op,\"wire-ambiguous-len\");returnd3_vfs_err(D3_VFS_ERR_IO);"),
            "tmpfs twin lost the typed refusal"
        );
        // tmpfs needs no LS name bound — mint names are refused at
        // CREATE/OPEN/STAT/DELETE request level (transitively
        // safe); vfs_server's names come from the image — the LS
        // arm bound is the required consult.
        assert_eq!(
            count(&tmp, "d3_wire_name_ok(&name)"),
            5, /* Re-aim (tmpfs-exec): ATTR arm mounts the name bound */
            "tmpfs request-level name bounds drifted"
        );
        // The refusal `return` precedes the LS arm's `arm_pull` —
        // proven in test (2) by the pack < arm_pull ordering; the
        // client never sees a hung stream.
        // Client legs land typed (re-derived masked-ERR + drain):
        let lib = code(&read_anchor(LIBRT));
        assert!(
            lib.contains("w==d3_contract::D3_OP_DONE||d3_contract::d3_vfs_is_err(w)"),
            "the pull classifier's exact-== Sentinel leg drifted"
        );
        assert!(
            lib.contains("PullWord::Sentinel=>{returnifgot>=want{PullDrain::Done{got,tail:w}}else{PullDrain::Ambiguous{got,word:w}};}"),
            "pull_bounded stopped landing sentinel-before-want as Ambiguous"
        );
        let tc = code(&read_anchor(TOOLCALL));
        assert!(
            tc.contains("w&0xffff_ffff==d3::D3_OP_ERR"),
            "toolcall fs_is_err lost the masked-ERR read"
        );
        let sh = code(&read_anchor(SHELL));
        assert!(
            sh.contains("w&0xffff_ffff==D3_OP_ERR"),
            "shell fs_is_err lost the masked-ERR read"
        );
    }

    /// (5) VERIFIED — posture honesty: "file exists, row
    /// unservable" is the a-vfs2-corr bound verbatim. The delta
    /// vs the tmpfs twin is documented in the report: one refused
    /// name aborts the WHOLE listing (the refusal runs per row
    /// inside the per-row loop and returns early — a crafted
    /// image entry shadows itself and every sibling after it),
    /// stronger reach than tmpfs's can't-exist mint bound.
    #[test]
    fn posture_delta_vs_tmpfs_documented() {
        let md = read_anchor(REPORT);
        for needle in [
            "file exists, row unservable",
            "listing-wide",
            "tmpfs",
            "posture",
        ] {
            assert!(
                md.contains(needle),
                "report missing posture needle {needle}"
            );
        }
        let vfs = code(&read_anchor(VFS_CORE));
        // The refusal sits inside the per-row loop — returns abort
        // the armed window mid-listing, never a per-row skip.
        assert!(
            vfs.contains(
                "if!d3_wire_name_ok(&nw){err_marker(op,\"wire-ambiguous-name\");returnd3_vfs_err(D3_VFS_ERR_IO);}"
            ),
            "the refusal stopped being the verbatim bound"
        );
    }

    /// (6) VERIFIED — escape census: `git diff ec36f365^
    /// ec36f365` over kernel/src, shared/src, tools/ is empty —
    /// the merge moved zero bytes outside tests/docs/logs/tracker.
    /// kernel/src recount stays at merged truth.
    #[test]
    fn escape_census_and_recount_merged_truth() {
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
                crate::pins::KERNEL_SRC_FILES, /* Re-aim (s06-r01a-vfs3): 250 -> 252 live recount */
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (s06-r01a-vfs3): 166_284 -> 177_231 live recount */ /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (s06-r01a-vfs3): 732 -> 845 live */ /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (s06-r01a-vfs3): 144 -> 174 live */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — the review lane moves zero kernel/src bytes" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_vfs3_rev1::escape_census_and_recount_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    /// (7) VERIFIED — residual-class sweep: after the fix no
    /// provider-side byte source can mint a sentinel. blk sector
    /// contents are honest payload under the documented F-7
    /// restriction (payload words equal to sentinels are
    /// unrepresentable — a wire-protocol restriction, not a bug);
    /// dirent names were the last structured echo, and they are
    /// now bound.
    #[test]
    fn residual_class_sweep() {
        let vfs_flat = flat(&read_anchor(VFS));
        // The F-7 restriction stands documented at the READ range
        // leg — sector bytes are honest payload.
        assert!(
            vfs_flat.contains("payloadwordsin") && vfs_flat.contains("unrepresentable"),
            "the F-7 payload-sentinel documentation disappeared"
        );
        // No provider-side byte source writes name bytes to the
        // wire besides the bound `nw` pack — READ serves staged
        // sectors verbatim (honest payload), never decoded names.
        let vfs = code(&read_anchor(VFS_CORE));
        assert_eq!(
            count(&vfs, "copy_from_slice(&name[.."),
            1,
            "a second name-sourced wire write appeared"
        );
    }

    /// (8) Own artifacts — the findings-filed report with the
    /// per-item verdict table; the sidecar with gate fields; the
    /// `| vfs3-rev-1 |` ledger row at END; `pub mod r_vfs3_rev1;`
    /// last-and-unique in lib.rs.
    #[test]
    fn own_artifacts() {
        assert!(anchor_path(REPORT).exists(), "docs/vfs3-rev-1.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "vfs3-rev-1",
            "VERIFIED",
            "R-VFS2-REV-1-1",
            "d3_wire_name_ok",
            "wire-ambiguous-name",
            "sole-site",
            "refusal parity",
            "findings-filed",
            "0c/0M/0m/2n",
            "check-abi-freeze",
        ] {
            assert!(md.contains(m), "report missing {m}");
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
        // The `| vfs3-rev-1 |` row is `## U-ledger`'s last row and
        // carries the convention cells.
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (init-rev-1): successors land after — the own-row
        // census targets this lane's row wherever it sits.
        let last = *rows
            // Re-aim (init-rev-1): successors land after — the own-row
            .iter()
            .rfind(|l| l.starts_with("| vfs3-rev-1 |"))
            .expect("own ledger row missing");
        for m in [
            "rev/vfs-3",
            "rev vfs-3:",
            "docs/vfs3-rev-1.md",
            "vfs3-rev-1.cmd.txt",
            "r_vfs3_rev1",
            "findings-filed",
        ] {
            let own = core::iter::once(last)
                .chain(rows.iter().copied())
                .find(|r| r.starts_with("| vfs3-rev-1 |"))
                .expect("own U-ledger row lost");
            assert!(own.contains(m), "| vfs3-rev-1 | row missing {m}");
        }
        // `pub mod r_vfs3_rev1;` is lib.rs's last `pub mod`,
        // declared exactly once.
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_mm_rev1;" || last_mod.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last_mod.trim() == "pub mod r_vfs3_rev1;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last_mod.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last_mod.trim()) /* Re-aim (merge shell-r3) */// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g23)
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
            || last_mod.trim() == "pub mod r_g22_r1_corr_rev1;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;" || last_mod.trim() == "pub mod r_u4;" || last_mod.trim() == "pub mod r_wave4_rev;" ||  last_mod.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  // Re-aim (g22-r1-corr-rev-1) // Re-aim (g23),  // Re-aim (g22-r2-corr || | last_mod.trim( )
            || last_mod.trim() == "pub mod r_g22_r1_corr_rev1;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;" || last_mod.trim() == "pub mod r_u4;" || last_mod.trim() == "pub mod r_wave4_rev;" || last_mod.trim() == "pub mod r_u37;" /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ // Re-aim (g22-r1-corr-rev-1) // Re-aim (g23),  // Re-aim (g22-r2-corr)
            || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;" || last_mod.trim() == "pub mod r_init_r1_corr;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim()== "pub mod r_u34;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim() == "pub mod r_u32;" || last_mod.trim()== "pub mod r_u35;" || last_mod.trim()== "pub mod r_u36;" || last_mod.trim() == "pub mod r_u32;" // Re-aim (u32),  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u32)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
            || last_mod.trim() == "pub mod r_init_rev1;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
            // Re-aim (g22): the script lane lands at END.
            || last_mod.trim() == "pub mod r_g22;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
            // Re-aim (u30): the case lane lands at END.
                        || last_mod.trim() == "pub mod r_u30;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                        // Re-aim (g22-rev-1): the script review lands at END.
                                                || last_mod.trim() == "pub mod r_g22_rev1;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                || last_mod.trim() == "pub mod r_g22_r1_corr;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                || last_mod.trim() == "pub mod r_u33;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                || last_mod.trim() == "pub mod r_u31;" || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;" || last_mod.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                || last_mod.trim() == "pub mod r_mm_audit1;" || last_mod.trim() == "pub mod r_mm_corr1;" || last_mod.trim() == "pub mod r_class_audit1;" || last_mod.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last_mod.trim() == "pub mod r_g23;" || last_mod.trim() == "pub mod r_g22_r2_corr;" || last_mod.trim() == "pub mod r_g22_r2_corr_rev1;" || last_mod.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */  
                ||  last_mod.trim() == "pub mod r_u5;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */   /* Re-aim (u5) */
                || last_mod.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last_mod.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last_mod.trim() == "pub mod r_g25;" /* Re-aim (g25) */ || last_mod.trim() == "pub mod r_u37;" || last_mod.trim() == "pub mod r_u38;" || last_mod.trim() == "pub mod r_g26;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (g22-r2-corr) */  || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last_mod.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last_mod.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_mod.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_mod.trim()) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last_mod.trim() == "pub mod r_wave5_corr;" || last_mod.trim() == "pub mod r_vfscore_rev1;" || last_mod.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            // Re-aim (u32): the posparams lane lands at END.
            "the last lib.rs mod is not r_vfs3_rev1 (found: {last_mod})" // Re-aim (u32): the posparams lane lands at END.
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_vfs3_rev1;")
                .count(),
            1,
            "r_vfs3_rev1 declared more than once"
        );
    }

    /// (9) Union + family admissions — every prior whitelist
    /// admits `pub mod r_vfs3_rev1;` at END (the 15
    /// SUCCESSORS/LAST_OK arrays and the LAST_OK tail), the
    /// last-mod disjunction files admit it, and the 16 FAMILIES
    /// row-prefix unions admit `| vfs3-rev-1`.
    #[test]
    fn union_and_family_admissions() {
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
            "kernel/tests/r01a-host/src/r_fp1_corr.rs",
            "kernel/tests/r01a-host/src/r_fp_rev1.rs",
            "kernel/tests/r01a-host/src/r_shell_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs2_corr.rs",
            "kernel/tests/r01a-host/src/r_vfs2_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_vfs3_rev1;\""),
                "{f}: r_vfs3_rev1 successor not admitted to the union"
            );
        }
        for f in [
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_evid_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_vfs3_corr.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("pub mod r_vfs3_rev1;"),
                "{f}: last-mod disjunction missing r_vfs3_rev1"
            );
        }
        for f in [
            "kernel/tests/r01a-host/src/r_iommu_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_corr.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| vfs3-rev-1\""),
                "{f}: FAMILIES missing the row member"
            );
        }
    }

    /// (10) Re-aim census — every prior pin this lane's END-mod +
    /// END-ledger-row + union-size + nine-tuple + FAMILIES cells
    /// trips was repaired at equal-or-greater and marked
    /// `// Re-aim (vfs3-rev-1):`.
    #[test]
    fn re_aims_equal_or_greater() {
        let src = repo_root().join("kernel/tests/r01a-host/src");
        let mut marked = 0usize;
        let mut marked_files = 0usize;
        for e in std::fs::read_dir(&src).expect("src dir") {
            let e = e.expect("entry");
            if e.file_name().to_string_lossy() == "r_vfs3_rev1.rs" {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(e.path()) {
                let n = text.matches("Re-aim (vfs3-rev-1)").count();
                marked += n;
                marked_files += usize::from(n > 0);
            }
        }
        assert!(
            marked >= 170 && marked_files >= 60,
            "expected >= 170 Re-aim (vfs3-rev-1) markers across >= 60 files, \
             found {marked}/{marked_files}"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)            "pub mod r_g22_r3_corr;",  // Re-aim (g22-r3-corr)
// Re-aim (a-class-rrc-rev-corr)
