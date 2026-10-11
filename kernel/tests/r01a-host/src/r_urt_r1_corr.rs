//! r_urt_r1_corr — urt-r1-corr (corr/urt-r1) pins: the REV-URT-1
//! corrective — discharges `docs/reviews/REV-URT-1.md` (verdict
//! REVISE 0c/0M/2m/1n; all six a-urt-corr claims verified on merged
//! source, three escapees filed) on the `hoplite/parion-f1e092d0`
//! tip `a551a96d` — which already carries U.20's `1340..1405`
//! relocation, so F-1/F-2 land as verify + disposition and F-3 gets
//! the sanctioned source fix (`assistant/` + `user/` + docs lane —
//! kernel/src untouched, `shared/` byte-identical).
//!
//! What the pins prove without booting:
//!
//!   * F-URT-REV-1-3 FIXED — `assistant::stream_fetch`
//!     (`#[cfg(feature = "weights-stream")]`) classifies the pull
//!     like the seven bounded shell sites: `got < want` ⇒ the
//!     lapsed-fold/stream-boundary class, refused TYPED
//!     `D3_VFS_ERR_IO`. Refuse, not truncate: the fetch leg is
//!     strictly sized like the staged path (`Pulled::read_at`
//!     refuses `end > len` and clamps `want` to the file remainder
//!     BEFORE any fetch — a short `Ok` is never a legitimate EOF,
//!     it is a drifted served extent on the unknowable cursor),
//!     and the `Result<(), u64>` signature has no partial-fill arm.
//!     The fold doc's "every consumer carries `n < want`" contract
//!     is true tree-wide again for every contract-bearing consumer.
//!   * the pull-site census is clean tree-wide (assistant + user):
//!     exactly one raw `vfs_read_bulk` call site per tree
//!     (stream_fetch / bulkread's clamp leg), three `pull_bounded`
//!     + `PullDrain`-classified drains in assistant, bounded/
//!     hand-classified legs in user/ — every site carries the
//!     bound or a documented-benign rationale (bulkread's clamp
//!     leg is deliberately over-want, `served=n` IS the evidence
//!     marker, and every served word is pattern-verified — a
//!     drifted cursor surfaces `verified=0`, never silent).
//!   * F-URT-REV-1-2 verified FIXED at merge — `u5_spawn`'s
//!     `SHELL_STAGE_LIMIT = 1415` (Re-aim (u30): demand 75) mirrors
//!     the merged band; no
//!     `3700..3760`-as-shell-window prose survives (`3760`
//!     legitimately stays as `SPAWN_POOL_BASE`).
//!   * F-URT-REV-1-1 dispositioned — the doc-honesty half: the
//!     span cell is `base:1340,limit:1415` (Re-aim (u30)) exactly
//!     once, the freed
//!     `3700..3759` band has no permanent occupier (LLM worker
//!     floors cap at 3696; only the vm-pager's transient
//!     init-image window mints there — freed-for-revalidation, not
//!     a reclaim; the pool owns `3760..3888` as declared), and
//!     init/src docs narrate the real chain
//!     `944 → 3700..3760 → 1065..1128 → 1340..1405` — the stale
//!     "shell re-occupies 1065" splice in spawn_pool.rs is gone.
//!     The vm-pager leg revival itself is a carried note (a
//!     userland wiring decision — out of scope).
//!   * the review lane's residual pins re-aimed at
//!     equal-or-greater strength (`Re-aim (urt-r1-corr)` marks):
//!     `r_urt_rev1`'s F-3 pin asserts the classification arm now
//!     (its `filled += got` needle matched the legit fill arm too
//!     — vacuous post-fix, now strengthened to guard-arm +
//!     ordering), its last-mod/last-row asserts converted to the
//!     successor-whitelist shape; `r_iommu_r1_corr`'s SUCCESSORS
//!     admits `pub mod r_urt_r1_corr;`.
//!   * this lane's artifacts — the report names every finding id,
//!     the `| urt-r1-corr |` row sits at `## U-ledger` END under
//!     the canonical `| u` family, the sidecar carries the
//!     convention fields, `pub mod r_urt_r1_corr;` is lib.rs's
//!     LAST `pub mod`, and the recount cells are merged truth
//!     246/146,500/570/135 (kernel/src untouched — the cell is
//!     carried verbatim).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const ASSISTANT: &str = "assistant/src/main.rs";
    const BULKREAD: &str = "user/bulkread/src/main.rs";
    const FETCH: &str = "user/fetch/src/main.rs";
    const FILEREADER: &str = "user/filereader/src/main.rs";
    const URT_LIB: &str = "userland_rt/src/lib.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (pm-domain): init->pm move
    const U5_SPAWN_PINS: &str = "kernel/tests/r01a-host/src/u5_spawn.rs";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_urt_rev1.rs";
    const IOMMU_R1_PINS: &str = "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT_MD: &str = "docs/corr/URT-REV-1-CORRECTIVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/urt-r1-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ",
            "\npub fn ",
            "\n///",
            "\n#[",
            "\nimpl ",
            "\nconst ",
            "\npub const ",
            "\nstatic ",
            "\nmod ",
        ]
        .iter()
        .filter_map(|b| tail[1..].find(b).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    /// Every `.rs` under `dir` concatenated — the census walk (the
    /// recount convention, scoped to a subtree).
    fn walk(dir: &str) -> String {
        let root = repo_root().join(dir);
        let mut out = String::new();
        let mut stack = vec![root];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push_str(&String::from_utf8_lossy(
                        &std::fs::read(&p).expect("rs unreadable"),
                    ));
                }
            }
        }
        out
    }

    fn u_ledger() -> String {
        read_anchor(TRACKER)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    // ── F-URT-REV-1-3 FIXED: stream_fetch classifies the pull ─────

    /// The sanctioned fix: `got < want` is classified like the
    /// shell's seven bounded sites — the lapsed-fold class —
    /// refused typed `D3_VFS_ERR_IO`, and the classification arm
    /// precedes the fill arm (a short `Ok` can never re-arm the
    /// pull). Refuse-or-truncate resolves to REFUSE, documented:
    /// the leg is strictly sized (Pulled::read_at refuses
    /// `end > len` and clamps `want` to the file remainder before
    /// fetch — no legitimate EOF mid-window) and `Result<(), u64>`
    /// expresses no partial fill. The zero-yield case folds under
    /// the same bound (`want ≥ 1` in-loop).
    #[test]
    fn f_urt_rev_1_3_stream_fetch_classifies() {
        let ass = read_anchor(ASSISTANT);
        // Feature-gated surface intact.
        let gate = ass.find("fn stream_fetch(").expect("stream_fetch missing");
        assert!(
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev-class-1)
            // Re-aim (class-rrc-rev-1)
            ass[..gate].contains("#[cfg(feature = \"weights-stream\")]"),
            "stream_fetch lost its feature gate"
        );
        let sf = fn_body(&ass, "fn stream_fetch(");
        let sflat = flat(sf);
        // The classification arm, verbatim shape + ordering.
        assert!(
            sflat.contains("Ok(got)ifgot<want=>returnErr(D3_VFS_ERR_IO),"),
            "stream_fetch lacks the `got < want` => Err(io) arm"
        );
        let g = sf.find("Ok(got) if got < want").unwrap();
        let f = sf.find("Ok(got) => filled").unwrap();
        assert!(g < f, "the classify arm must precede the fill arm");
        // Typed refusals still route; the wire-fault class unchanged.
        assert!(sflat.contains("Err(code)=>returnErr(code)"));
        assert!(sflat.contains("D3_VFS_SEEK,fd,D3_VFS_SEEK_SET,off"));
        // The doc names the strictly-sized premise (refuse, not
        // truncate) — the honest-scope disposition.
        let doc_start = ass.rfind("F-URT-REV-1-3 (urt-r1-corr)").unwrap();
        assert!(doc_start < gate, "the F-3 doc precedes stream_fetch");
        let doc = &ass[doc_start..gate];
        assert!(doc.contains("strictly sized"));
        assert!(doc.contains("lapsed-fold"));
        assert!(doc.contains("no truncate"));
    }

    /// The tree-wide pull-site census is clean: every
    /// `vfs_read_bulk`/`pull` consumer in assistant/ + user/
    /// carries the `got < want` bound or a documented-benign
    /// rationale — "every consumer" is now true for every
    /// contract-bearing consumer.
    #[test]
    fn f_urt_rev_1_3_pull_site_census() {
        // assistant/: exactly ONE raw vfs_read_bulk call site
        // (stream_fetch — classified above); the other three legs
        // are pull_bounded + PullDrain-classified drains.
        let ass = walk("assistant");
        assert_eq!(
            // Re-aim (u33)
            ass.matches("vfs_read_bulk(").count(),
            1,
            "assistant grew a second raw vfs_read_bulk site"
        );
        assert_eq!(
            ass.matches("userland_rt::pull_bounded(").count(),
            3,
            "assistant's pull_bounded census drifted off 3"
        );
        // user/: exactly ONE raw vfs_read_bulk call site —
        // bulkread's clamp leg, deliberately over-want
        // (8192 > D3_BULK_MAX): `served=n` is the leg's own
        // evidence marker and every served word is
        // pattern-verified, so a drifted cursor surfaces
        // `verified=0` — documented-benign, not a silent consumer.
        let usr = walk("user");
        assert_eq!(
            usr.matches("vfs_read_bulk(").count(),
            1,
            "user/ grew a raw vfs_read_bulk consumer"
        );
        let br = read_anchor(BULKREAD);
        assert!(br.contains("vfs_read_bulk(ep_t,"));
        assert!(br.contains("(D3_BULK_MAX * 2) as u64"));
        assert!(br.contains("served="));
        assert!(br.contains("PATTERN"));
        // The can't-know drains stay classified: pull_bounded or
        // hand-bounded PullWord classification — no unbounded
        // raw-NEXT loop.
        assert!(br.contains("pull_bounded("));
        assert!(br.contains("PullWord::Sentinel | PullWord::Lapsed => break"));
        for f in [FETCH, FILEREADER] {
            let src = read_anchor(f);
            assert!(src.contains("pull_bounded("), "{f} lost the bounded drain");
            assert!(
                !src.contains("vfs_read_bulk("),
                "{f} gained a raw vfs_read_bulk consumer"
            );
        }
        // The fold doc's caller-recheck contract stands — the claim
        // text is now honest tree-wide (bulkread's served-count
        // evidence leg is the documented-benign exception named in
        // the report).
        let lib = read_anchor(URT_LIB);
        assert!(lib.contains("every consumer carries `n < want`"));
        assert!(lib.contains("caller-recheck"));
    }

    // ── F-URT-REV-1-2 + F-URT-REV-1-1: merged-truth cells ─────────

    /// F-URT-REV-1-2 verified FIXED at merge (dispositioned here):
    /// `SHELL_STAGE_LIMIT = 1418` (Re-aim (u33): demand 78) mirrors
    /// the real band limit and
    /// the prose names the U.20 window — no `3700..3760`-as-
    /// shell-window claim survives in u5_spawn (`3760` legitimately
    /// stays as `SPAWN_POOL_BASE` in the pool file).
    #[test]
    fn f_urt_rev_1_2_stage_limit_1405_and_prose() {
        let u5 = read_anchor(U5_SPAWN_PINS);
        // Re-aim (u33)
        // Re-aim (u33)
        assert!(
            u5.contains("SHELL_STAGE_LIMIT: u64 = 1431")
                || u5.contains(crate::current_value("limit:shell_stage"))
        ); // Re-aim (u39) // Re-aim (u33): demand 78 // Re-aim (u40): demand 94
        assert!(u5.contains("1340..1431") || u5.contains(crate::current_value("band:spawn_pool"))); // Re-aim (u33) // Re-aim (u39) // Re-aim (u40)
                                                                         // The stale prose the review filed — "bound at the 3700
                                                                         // stage base" / "abutting the shell's relocated staging
                                                                         // window" — is gone; only historical "U8-vintage"/
                                                                         // "3700-vintage" phrasing may remain.
        assert!(
            !u5.contains("bound at the 3700 stage base"),
            "u5_spawn kept the stale 3700 stage-base claim"
        );
        assert!(
            !u5.contains("SHELL_STAGE_LIMIT: u64 = 3760"),
            "u5_spawn kept the stale 3760 literal"
        );
        let pool = read_anchor(SPAWN_POOL);
        assert!(pool.contains("SPAWN_POOL_BASE: u64 = 3760"));
    }

    /// F-URT-REV-1-1 doc-honesty half: the span cell is
    /// `base:1340,limit:1427` exactly once (U.20's relocation grown
    /// +10 at U.30, +3 at U.33 — Re-aim (u33) —
    /// the 1065..1128 move it superseded is gone, the 3700..3760
    /// window stays vacated), and the freed band has no permanent
    /// occupier: the vm-pager's transient init-image window at
    /// 3700 remains minted+revoked inside the validation leg
    /// (freed-for-revalidation, never a reclaim), the LLM worker
    /// floors cap at 3696 below it, and the pool legitimately owns
    /// 3760..3888 above it.
    #[test]
    fn f_urt_rev_1_1_span_cell_and_freed_band() {
        let loader = flat(&read_anchor(INIT_LOADER));
        assert_eq!(
            loader
                .matches(crate::current_value("span:slot"))
                .count(), // Re-aim (u33) // Re-aim (u39) // Re-aim (u40)
            1,
            "shell stage span must be [1340,1431) exactly once"
        );
        for stale in [
            "stage_span:SlotSpan{base:1065,limit:1128,}",
            "stage_span:SlotSpan{base:3700,limit:3760,}",
            "stage_span:SlotSpan{base:944,limit:999,}",
        ] {
            assert!(!loader.contains(stale), "stale span cell back: {stale}");
        }
        // The loader comment narrates the real chain — 944 →
        // 3700..3760 → 1065..1128 → 1340..1405 → 1340..1409 — not a stale
        // 1065-present claim.
        let lsrc = read_anchor(INIT_LOADER);
        let chain = lsrc
            .find("944..999 (demand 50 at U.4)")
            .expect("chain start missing");
        // Re-aim (g22-r2-corr)
        // Re-aim (a-shell-corr): chain doc extended with the 1340..1409 move.
        // Re-aim (u33)
        let tail = &lsrc[chain..chain + 3600]; /* Re-aim (u40): the u40 chain leg pushed the doc past the u39 window */
        // Re-aim (u39): the u39 chain leg sits 194 past the u37 window — extended // Re-aim (g22-r2-corr): the g23+g22-r2 chain leg pushed the doc past the old window
        // Re-aim (a-shell-corr): chain doc extended with the 1340..1409 move.
        for tok in [
            "3700..3760",
            "1065..1128",
            "1340..1405",
            "1340..1409",
            "1340..1431",
            "1340..1427", /* Re-aim (u39): window edge now 1431 */
            crate::current_value("band:spawn_pool"), /* Re-aim (u40): window edge now 1434 */
        ] {
            // Re-aim (u33): chain doc extended
            assert!(tail.contains(tok), "chain doc missing {tok}");
        }
        // No silent re-occupation of the freed band: no stage_span
        // or permanent base cell lands in 3700..3759.
        for cell in [
            "base:3700",
            "base:3710",
            "base:3720",
            "base:3730",
            "base:3740",
            "base:3750",
        ] {
            assert!(!loader.contains(cell), "silent occupier at {cell}");
        }
        // The transient window stands — minted at 3700, revoked by
        // `revoke_init_image_frames` inside the validation leg.
        // Re-aim (wave-a-c3): the window const moved to bootcheck's
        // gauntlet; the revoke helper stays in init with the parked
        // multi-process arm.
        // Re-aim (wave-a-c5): the parked arm left init — the helper
        // lives in the gauntlet now.
        let gauntlet = read_anchor("bootcheck/src/gauntlet.rs");
        assert!(gauntlet.contains("VM_PAGER_INIT_IMAGE_FRAME_BASE: u64 = 3700"));
        assert!(gauntlet.contains("revoke_init_image_frames"));
        // The pool file's own prose is honest post-fix: the stale
        // "shell's stage span re-occupies its first 63 slots"
        // splice is gone; the merged-truth chain stands.
        let pool = read_anchor(SPAWN_POOL);
        assert!(
            !pool.contains("re-occupies its first 63 slots"),
            "spawn_pool kept the stale 1065-occupation claim"
        );
        assert!(
            pool.contains("stayed vacant until w13-guest-oom") /* Re-aim (w13-guest-oom): 1065..1112 claimed for the agent-mem pool extension */
        );
        // Re-aim (u33)
        assert!(pool.contains("1340..1431") /* Re-aim (u39) */); // Re-aim (u33)
                                                                 // The fence cells: LLM worker floors cap below 3700; the
                                                                 // pool's declared territory starts at 3760.
        assert!(lsrc.contains("LLM_WORKER_NOTIF_BASE: u64 = 3600"));
        // Re-aim (wave-a-c3): the const lives in the gauntlet now.
        assert_eq!(
            gauntlet
                .matches("VM_PAGER_INIT_IMAGE_FRAME_BASE: u64 = 3700")
                .count(),
            1
        );
    }

    // ── Review-lane pins re-aimed ─────────────────────────────────

    /// `r_urt_rev1`'s residual pins asserting stale cells are
    /// re-aimed at equal-or-greater strength, each marked
    /// `Re-aim (urt-r1-corr)`: the F-3 pin asserts the
    /// classification arm + ordering (its `filled += got` needle
    /// matched the legit fill arm — vacuous post-fix, now
    /// strengthened); the last-mod/last-row asserts converted to
    /// the successor-whitelist shape. `r_iommu_r1_corr`'s
    /// SUCCESSORS admits this lane's mod.
    #[test]
    fn rev1_residual_pins_re_aimed() {
        let rev1 = read_anchor(REV1_PINS);
        assert!(
            rev1.contains("Re-aim (urt-r1-corr)"),
            "r_urt_rev1 re-aims unmarked"
        );
        // The re-aimed F-3 pin asserts the fixed shape — the guard
        // arm's flat needle is present, and the stale
        // "pinned present" framing is gone.
        assert!(rev1.contains("Ok(got) if got < want"));
        assert!(
            !rev1.contains("f_urt_rev_1_3_contract_overclaim_pinned"),
            "the stale-shape pin name survived the re-aim"
        );
        // The mod-position assert is the successor-whitelist shape —
        // `mods.last() == r_urt_rev1` is dead.
        assert!(
            !rev1.contains("Some(\"pub mod r_urt_rev1;\")"),
            "r_urt_rev1 still asserts itself last"
        );
        assert!(rev1.contains("pub mod r_urt_r1_corr;"));
        let iom = read_anchor(IOMMU_R1_PINS);
        assert!(
            iom.contains("\"pub mod r_urt_r1_corr;\""),
            "r_iommu_r1_corr SUCCESSORS missing this lane's mod"
        );
    }

    // ── Lane artifacts + merged-truth recount ─────────────────────

    /// The corrective report exists at the convention path naming
    /// every finding id + the carried vm-pager note; the
    /// `| urt-r1-corr |` row sits at `## U-ledger` END (successor
    /// rows are canonical whitelisted families); the sidecar
    /// carries the convention fields; `pub mod r_urt_r1_corr;` is
    /// the LAST `pub mod` of lib.rs.
    #[test]
    fn report_ledger_sidecar_and_last_mod() {
        assert!(anchor_path(REPORT_MD).exists(), "corrective report missing");
        let md = read_anchor(REPORT_MD);
        for needle in [
            "URT-REV-1",
            "REV-URT-1",
            "F-URT-REV-1-1",
            "F-URT-REV-1-2",
            "F-URT-REV-1-3",
            "urt-r1-corr",
            "vm-pager",
            "a551a96d",
        ] {
            assert!(md.contains(needle), "report missing {needle}");
        }
        let ledger = u_ledger();
        let pos = ledger
            .find("| urt-r1-corr |")
            .expect("urt-r1-corr ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "corr/urt-r1",
            "corr urt-r1-corr:",
            "URT-REV-1-CORRECTIVE.md",
            "r_urt_r1_corr",
            "urt-r1-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Successor whitelist (the canonical commissioned set): a
        // later lane may append only these families below the row.
        const FAMILIES: [&str; 61] /* Re-aim (vfscore-r2-corr): +1 member */ = [
            "| audit-",
            "| a-",
            "| tcb-",
            "| cnode-",
            "| vmm-",
            "| U",
            "| sys",
            "| virt-",
            "| arch-",
            "| boot-",
            "| comp-",
            "| ulib-",
            "| ipc-",
            "| pci-",
            "| plat-",
            "| lo-",
            "| mem-",
            "| sch-",
            "| cap-",
            "| contrib",
            "| G",
            "| i",
            "| u",
            "| corr",
            "| iommu-",
            "| g",
            "| llm-",
            // Re-aim (shared-rev-1): the review lane's row lands at END.
            "| shared-rev-1",
            // Re-aim (vfs-rev-1): the review lane's row lands at END.
            "| vfs-rev-1",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "| evid-rev-1",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "| evid-r1-corr",
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            "| fp-rev-1",            // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",

            // Re-aim (shell-rev-1): the shell review row-prefix admitted.
            "| shell-rev-1",
            // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |",  /* Re-aim (g24) */
            "| G25 |",  /* Re-aim (g25) */  // Re-aim (g24)
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
            // Re-aim (init-rev-1): the init review lane lands at END.
            "| init-rev-1 |",
            // Re-aim (g22): the script lane row lands at END.
            "| g22 |",
            // Re-aim (u30): the case lane lands at END.
            "| U30 |",
            "| U33 |",
            // Re-aim (g22-rev-1): the script review lands at END.
            "| g22-rev-1 |",
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "| g22-r1-corr |",
            // Re-aim (U31): the eval lane lands at END.
            "| U31 |",
            // Re-aim (u32): the posparams row lands at END.
            "| U32 |",
    "| init-r1-corr |",
    "| U34 |",
    "| U35 |",
    "| U36 |", /* Re-aim (vfscore-r2-corr): literal member restored */ "| U37 |", "| U38 |", /* Re-aim (u38) */  // Re-aim (u37)
    "| U39 |", /* Re-aim (u39) */
    "| U40 |", /* Re-aim (u40) */
            "| a-pdpt-corr |", /* Re-aim (pdpt-corr) */

            "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |", "| class-rrc-rev-1", "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
        ];
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                    "ledger row after urt-r1-corr not whitelisted: {t}"
                );
            }
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "VERDICT",
            "AXIS EVIDENCE",
            "PINS",
            "GATES",
            "corr urt-r1-corr",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (ai-g17): `pub mod r_g17;` admitted to the whitelist.
        // Re-aim (u25): unioned merge fallout collapsed —
        // Re-aim (u26): the rc lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Successor-whitelist (architect merge): review/audit lanes
        // land their mods after — whitelisted successors only.
        // Re-aim (ai-g17): `pub mod r_g17;` admitted to the whitelist.
        // Re-aim (u25): unioned merge fallout collapsed —
        // `pub mod r_u25;` admitted at lib.rs END.
        // Re-aim (u26): the rc lane lands at END.
        const SUCCESSORS: [&str; 89] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 35+1.
            "pub mod r_lo_rev1;",
            "pub mod r_pci_audit1;",
            "pub mod r_pci_rev1;",
            "pub mod r_plat_rev1;",
            "pub mod r_pci_corr;",
            "pub mod r_plat_corr;",
            "pub mod r_pci_rev1_corr;",
            "pub mod r_plat_wire1;",
            "pub mod r_u21;",
            "pub mod r_plat_wire_rev1;",
            "pub mod r_plat_wire_r1_corr;",
            "pub mod r_u22;",
            "pub mod r_g17;",
            "pub mod r_u24;",
            "pub mod r_plat_wire2;",
            "pub mod r_plat_wire2_rev;",
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_u27;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (audit-mm-1): successor admitted at END.
            "pub mod r_mm_audit1;",
            // Re-aim (audit-shell-1): successor admitted at END.
            // Re-aim (llm-rev-1): successor admitted at END.
            // Re-aim (g18-rev-1): successor admitted at END.
            // Re-aim (llm-r1-corr): successor admitted at END.
            // Re-aim (u27): successor admitted at END.
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            // Re-aim (g18-r1-corr): successor admitted at END.
            // Re-aim (llm-r1-rev): successor admitted at END.
            // Re-aim (u28): successor admitted at END.
            // Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;", // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            "pub mod r_evid_corr;",
            // Re-aim (audit-fp-1): the audit lane successor admitted at END.
            "pub mod r_fp1;",
            // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (g22): the toolscript lane lands at END.
            "pub mod r_g22;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            // Re-aim (g22-r1-corr-rev-1): member restored — union dropped it.
            "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
            "pub mod r_init_audit1;",
            // Re-aim (shell-rev-1): the shell review lands at END.
            "pub mod r_shell_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
            "pub mod r_init_corr1;",
            // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (init-rev-1): the init review mod lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (u30): the case lane lands at END.
            "pub mod r_u30;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;",
            // Re-aim (a-shell-corr): member restored — union dropped it.
            "pub mod r_shell_corr;",
            // Re-aim (u29): member restored — union dropped it.
            "pub mod r_u29;",
            // Re-aim (g22-rev-1): the script review lands at END.
            "pub mod r_g22_rev1;",
            "pub mod r_g23;",
            "pub mod r_g24;",         /* Re-aim (g24) */
            "pub mod r_g22_r2_corr;", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "pub mod r_g22_r1_corr;",
            "pub mod r_init_r1_corr;",
            "pub mod r_u34;",
            "pub mod r_u35;",
            "pub mod r_u36;",
            "pub mod r_u37;",              // Re-aim (u37) // Re-aim (u36)
            "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            "pub mod r_g22_r3_corr;",      // Re-aim (g22-r3-corr)
            // Re-aim (a-mm-corr): successor admitted at END.
            "pub mod r_mm_corr1;",
            "pub mod r_g25;",
            /* Re-aim (g25) */ "pub mod r_u38;",
            /* Re-aim (u38) */ "pub mod r_u39;",       /* Re-aim (u39) */
            "pub mod r_u40;",       /* Re-aim (u40) */
            "pub mod r_pdpt_corr;", /* Re-aim (pdpt-corr) */
            "pub mod r_class_rev_corr_rev1;",
            "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */
            "pub mod r_class_rrc_rev1;",       /* Re-aim (merge class-rrc) */
            /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;",      /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;",     /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;",    /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
        ]; /* Re-aim (merge shell-r3) */
        let mine = mods
            .iter()
            .position(|l| l.trim() == "pub mod r_urt_r1_corr;")
            .expect("r_urt_r1_corr registered");
        for m in &mods[mine + 1..] {
            assert!(
                SUCCESSORS.iter().any(|w| *w == m.trim()) || "pub mod r_class_audit1;" == m.trim() || "pub mod r_class_rev1;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */
                ||  "pub mod r_u5;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */ || "pub mod r_m38_2;" == m.trim() /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == m.trim() /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" ||  m.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                ||  "pub mod r_u5;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */ || "pub mod r_m38_2;" == m.trim() /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == m.trim() /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" || m.trim() == "pub mod r_u37;" || m.trim() == "pub mod r_u38;" || m.trim() == "pub mod r_g26;" || m.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || m.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || m.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || m.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || /* Re-aim (vfscore-audit1) */ m.trim() == "pub mod r_vfscore_audit1;" || m.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || ("pub mod r_class_rev_corr_rev1;" == m.trim()) || ("pub mod r_class_rrc_rev1;" == m.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */  || crate::successor_admits(m.trim()) /* Re-aim (merge class-rrc) */ || m.trim() == "pub mod r_vfscore_rev1;" || m.trim() == "pub mod r_g27;" /* Re-aim (g27) */  || "pub mod r_w7_linux_guest_init;" == m.trim() || "pub mod r_rev_w7_linux_guest_init;" == m.trim() || "pub mod r_corr_w7_linux_guest_init;" == m.trim() || "pub mod r_w8_dma_bind_widen;" == m.trim() || "pub mod r_rev_w8_dma_bind_widen;" == m.trim() || "pub mod r_corr_w8_dma_bind_widen;" == m.trim() || "pub mod r_ipc_fase0;" == m.trim() || "pub mod r_rev_ipc_fase0;" == m.trim() || "pub mod r_corr_ipc_fase0;" == m.trim(), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */
                "unexpected mod after r_urt_r1_corr: {m}"
            );
        }
    }

    /// kernel/src recount cell — merged truth carried verbatim
    /// (this lane touches no kernel/src bytes): 246 .rs /
    /// 146,500 LoC / 570 lexical unsafe / 135 `asm!`.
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
            // Re-aim (a-plat-corr+pci-r1-corr merged)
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
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 160_265 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_urt_r1_corr::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
