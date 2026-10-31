//! Track U.12 (track-u/12-bulkread): A-U12-BULK — the vfs bulk-read
//! op, the U6 named carry closed.
//!
//! What the pins prove without booting:
//!
//!   * `D3_VFS_READ_BULK` is strictly additive — 0x4A, the next free
//!     code in the vfs band (the 0x40s are still v1+v2 contiguous,
//!     everything stays under the ASSIST alphabet at 0x50; an ABI row
//!     is never touched);
//!   * `D3_BULK_MAX` is the honest band bound — 4096 bytes: eight
//!     times the chunked pull window and twice the blk provider's own
//!     reply band (`g3::D3_MAX_SECTORS` = 4 sectors = 2048 staged
//!     bytes per `D3_OP_LOAD_RANGE`), and the per-session stage it
//!     sizes costs `D3_VFS_MAX_SESSIONS` × `D3_BULK_MAX` = 16 KiB per
//!     provider — measured inside the declared staging spans, never
//!     inflated past them;
//!   * the contract records the amendment under its own convention —
//!     an `A-U12-BULK` doc block with a PROPOSED status line and the
//!     additive-only statement, same class as A-31-BLK/A-U6-VFS;
//!   * BOTH vfs-band providers serve the op: a `D3_VFS_READ_BULK =>`
//!     arm on the READ gates verbatim (`len==0` → malformed,
//!     foreign fd → bad-handle, the `no-session`/`find` gate shared
//!     with every non-HELLO op), clamping `len` to `D3_BULK_MAX`, on
//!     the fd's own cursor, arming the session's own stage —
//!     independent windows per requester by construction;
//!   * the client stack is honest: `userland_rt::vfs_read_bulk`
//!     drains the CHUNK-armed pull to DONE and returns the typed
//!     refusal verbatim; the shell's cat is bulk-first and falls back
//!     to the chunked loop ONLY on `unknown-op` — every other ERR
//!     ends the read the way the chunked path did (never silent);
//!   * the spawned evidence program `user/bulkread` is a workspace
//!     member staged as `user-bulkread.elf` by the U12 runner, whose
//!     [BR] chain includes the armed-pull interleave markers.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::read_anchor;

    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const VFS_MAIN: &str = "vfs_server/src/main.rs";
    const TMPFS_MAIN: &str = "tmpfs/src/main.rs";
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const RT: &str = "userland_rt/src/lib.rs";
    const BULKREAD: &str = "user/bulkread/src/main.rs";
    const RUNNER: &str = "tools/run-u12-bulkread-tcg.sh";
    const MANIFEST: &str = "manifest/userland.toml";
    const WORKSPACE: &str = "Cargo.toml";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// Slice an already-flattened match arm: from `sig` into a
    /// bounded window. Match arms nest `=>` heads (`match read {
    /// Ok(bytes) => ...`) so a "to the next `=>`" cut ends inside the
    /// arm — a fixed window covers the arm plus slack, and the
    /// ordered-token assertion below is what carries the proof.
    fn arm_body<'a>(f: &'a str, sig: &str) -> &'a str {
        let start = f.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let end = (start + 3200).min(f.len());
        &f[start..end]
    }

    /// Slice from `sig`'s occurrence to the next item boundary
    /// (r27_7/r28_7 idiom).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
            "\nimpl ",
            "\nmod ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    // ── wire op + bound ──────────────────────────────────────────

    /// The bulk op is the vfs band's next free code — additive,
    /// contiguous with v2, under the ASSIST alphabet.
    #[test]
    fn u12_bulk_op_additive_band() {
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        // The 0x40..0x49 alphabet is untouched — v1/v2 clients serve
        // identically.
        assert!(dc::D3_VFS_READ_BULK > dc::D3_VFS_DELETE);
        assert_eq!(dc::D3_VFS_DELETE, 0x49);
        assert!(
            dc::D3_VFS_READ_BULK < 0x50,
            "the vfs band must stay under the ASSIST alphabet"
        );
        // Distinct from the provider-band ops (0x30s) and the pull
        // machinery (0x34..0x37).
        for op in [
            dc::D3_OP_HELLO,
            dc::D3_OP_ACK,
            dc::D3_OP_ERR,
            dc::D3_OP_CHUNK,
            dc::D3_OP_NEXT,
            dc::D3_OP_DONE,
            dc::D3_OP_CLOSE,
        ] {
            assert_ne!(dc::D3_VFS_READ_BULK, op);
        }
    }

    /// The declared bound is honest arithmetic, not an aspiration:
    /// 8 × the chunked window, 2 × the blk provider's real reply band,
    /// and a provider-stage budget that stays inside the declared
    /// staging spans.
    #[test]
    fn u12_bulk_bound_honest() {
        assert_eq!(dc::D3_BULK_MAX, 4096);
        assert_eq!(
            dc::D3_BULK_MAX % dc::D3_VFS_SESS_STAGE,
            0,
            "the band must be a whole number of pull windows"
        );
        assert_eq!(dc::D3_BULK_MAX / dc::D3_VFS_SESS_STAGE, 8);
        // The wire's real downstream reply band: the blk provider
        // stages at most D3_MAX_SECTORS sectors per LOAD_RANGE —
        // 4 × 512 = 2048 B. The bulk band is declared exactly twice
        // that (two hops inside the blk-backed provider), not more.
        assert_eq!(
            dc::D3_BULK_MAX,
            2 * crate::g3_contract::D3_MAX_SECTORS as usize * 512,
            "the band tracks the blk provider's real reply capacity"
        );
        assert_eq!(
            dc::D3_VFS_MAX_SESSIONS * dc::D3_BULK_MAX,
            16384,
            "per-session staged budget = 16 KiB per provider"
        );
    }

    /// The amendment is recorded under the contract's own convention —
    /// an additive doc block with a status line, not an ABI row.
    #[test]
    fn u12_contract_amendment_block() {
        let src = read_anchor(CONTRACT);
        let f = flat(&src);
        for token in [
            "A-U12-BULK",
            "status:PROPOSED",
            "D3_VFS_READ_BULK",
            "D3_BULK_MAX",
            "unknown-op",
        ] {
            assert!(f.contains(token), "contract is missing `{token}`");
        }
        // The additive statement must sit near the amendment marker —
        // the same rule the older amendment blocks carry.
        let start = f.find("A-U12-BULK").unwrap();
        let window = &f[start..start + 4000.min(f.len() - start)];
        assert!(
            window.contains("Additive"),
            "A-U12-BULK must record the additive-only rule"
        );
    }

    // ── provider coverage ────────────────────────────────────────

    /// Both vfs-band providers serve the op on the READ gates:
    /// malformed on len==0, bad-handle on a foreign fd, the band clamp,
    /// the fd's own cursor, the per-session stage pull. The shared
    /// wildcard arm remains the typed `unknown-op` refusal for any
    /// provider that does not serve it.
    #[test]
    fn u12_both_providers_serve_bulk() {
        for (path, tag) in [(VFS_MAIN, "vfs_server"), (TMPFS_MAIN, "tmpfs")] {
            let f = flat(&read_anchor(path));
            // The serve arm itself.
            assert!(
                f.contains("D3_VFS_READ_BULK=>"),
                "{tag}: no D3_VFS_READ_BULK arm"
            );
            // In-order within the arm: malformed gate → bad-handle
            // gate → band clamp → stage → arm_pull → CHUNK.
            let arm = arm_body(&f, "D3_VFS_READ_BULK=>");
            assert_in_order(
                arm,
                &[
                    "out[6]==0",
                    "D3_VFS_ERR_MALFORMED",
                    "bad-handle",
                    "D3_VFS_ERR_BAD_HANDLE",
                    "D3_BULK_MAX",
                    "arm_pull",
                    "D3_OP_CHUNK",
                ],
            );
            // The per-session stage is sized by the band, not the
            // chunk window.
            assert!(
                f.contains("[[u8;D3_BULK_MAX]") || f.contains("[0;D3_BULK_MAX]"),
                "{tag}: SESS_STAGE must be [[u8; D3_BULK_MAX]; ..]"
            );
            // The chunked op keeps its own 512-B clamp — no drift.
            let chunked = arm_body(&f, "D3_VFS_READ=>");
            assert!(
                chunked.contains("D3_VFS_SESS_STAGE"),
                "{tag}: chunked READ lost its 512-B clamp"
            );
            // The typed refusal on the wire: the wildcard arm answers
            // unknown-op, never a bare silent ERR.
            assert!(
                f.contains("D3_VFS_ERR_UNKNOWN_OP"),
                "{tag}: wildcard arm must refuse typed"
            );
        }
    }

    // ── client coverage ──────────────────────────────────────────

    /// The rt helper drains the armed pull to DONE and returns the
    /// typed refusal verbatim — `unknown-op` is the documented
    /// fallback cue.
    #[test]
    fn u12_rt_helper_drains_to_done() {
        let src = read_anchor(RT);
        let body = flat(fn_body(&src, "pub fn vfs_read_bulk"));
        // a-g1-corr: the drain is `d3_pull_bounded` — bounded by the
        // `min(len, D3_BULK_MAX)` ceiling word count — not the raw
        // `next_word`/`D3_OP_DONE` sentinel loop.
        assert_in_order(
            &body,
            &[
                "D3_VFS_READ_BULK",
                "D3_OP_CHUNK",
                "d3_pull_bounded(ep,want,buf)",
                "PullDrain::Done",
                "PullDrain::Overrun{..}=>Err(d3_contract::D3_VFS_ERR_IO)",
            ],
        );
        assert!(src.contains("D3_VFS_ERR_UNKNOWN_OP"));
    }

    /// The shell's cat is bulk-first with the chunked path kept:
    /// READ_BULK issues first, `unknown-op` is the only switch-back
    /// cue, the chunked op is still issued, the NEXT-leg pull drains
    /// via the shared `next_word` helper (re-aimed post a-s1-corr —
    /// the leg rides `pull_bounded` now), and the round-trip
    /// counters print on every cat.
    #[test]
    fn u12_shell_cat_bulk_first_fallback() {
        let src = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&src, "fn vfs_cat_body"));
        assert_in_order(
            &body,
            &[
                "D3_VFS_READ_BULK",
                "D3_VFS_READ",
                "D3_OP_CHUNK",
                "D3_VFS_ERR_UNKNOWN_OP",
                "next_word",
                "bulk_reads=",
                "chunked_equiv=",
            ],
        );
        // The fallback is scoped to the refusal: the code compares
        // against the ERR code, not a bare-failure guess.
        assert!(body.contains("d3_vfs_err_code"));
    }

    // ── evidence program + runner ────────────────────────────────

    /// The spawned evidence program exists, is a workspace member and
    /// a manifest program member, and carries the lane's legs.
    #[test]
    fn u12_bulkread_program_declared() {
        let ws = flat(&read_anchor(WORKSPACE));
        assert!(
            ws.contains("\"user/bulkread\""),
            "workspace does not list user/bulkread"
        );
        let toml = flat(&read_anchor("user/bulkread/Cargo.toml"));
        assert!(toml.contains("name=\"bulkread\""));
        let manifest = flat(&read_anchor(MANIFEST));
        assert!(manifest.contains("name=\"bulkread\""));
        assert!(manifest.contains("elf=\"user-bulkread.elf\""));
        assert!(manifest.contains("run=\"bulkread\""));

        let prog = flat(&read_anchor(BULKREAD));
        assert_in_order(
            &prog,
            &[
                "[BR]alive",
                "[BR]refusalpre-sessioncode=",
                "[BR]fillwrote=",
                "[BR]refusallen0code=",
                "[BR]refusalbad-handlecode=",
                "[BR]samefd",
                "[BR]pull-armedhalf=",
                "[BR]resumed-pull",
                "[BR]clamp",
                "[BR]refusalblk-doorcode=",
                "[BR]epochs-released",
            ],
        );
    }

    /// The runner stages the program and drives the interleave leg —
    /// the shell cat is sent while the armed pull is parked.
    #[test]
    fn u12_runner_stages_and_interleaves() {
        let f = flat(&read_anchor(RUNNER));
        for token in [
            "user-$member.elf",
            "bulkread",
            "runbulkread",
            "pull-armedhalf=256",
            "chunked_equiv=8",
            "resumed-pull",
            "runfilereader",
            "CHAIN_U",
            "ORDER_PAIRS",
        ] {
            assert!(f.contains(token), "runner missing `{token}`");
        }
        // The cat lands between the armed-pull marker and the resume —
        // in the ORDER_PAIRS declaration, not just the comments.
        let pairs_start = f.find("ORDER_PAIRS=(").unwrap();
        let pairs_end = f[pairs_start..].find(')').unwrap() + pairs_start;
        let pairs = &f[pairs_start..pairs_end];
        assert!(pairs.contains("pull-armedhalf=256|chunked_equiv=8"));
        assert!(pairs.contains("chunked_equiv=8|[BR]resumed-pull"));
    }
}
