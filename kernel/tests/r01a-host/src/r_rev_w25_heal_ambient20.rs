//! Lane `rev-w25-heal-ambient20`: the hostile re-verification of
//! the `w25-heal-ambient20` pin-heal lane (PR #725, merged at
//! `7c88d58f1`; parents `0ca9b8157` integration /
//! `393bac8f3` lane) at merged tip `4e2ff5df8` on
//! `wave1-integration`. The lane claimed twenty ambient-red
//! heals: seventeen `corr_scope_*` guards re-scoped from live
//! `merge_base()..HEAD` windows to frozen `BASE..LANE_HEAD`
//! windows, the fix_vspace_ucv `corr_window_identity`
//! merge-base re-anchored to `0e07b96d4`, the itimer+sendfile
//! pair-adjacency censuses re-derived, the AMBIENT_RED.md
//! post-census addendum folded, and zero kernel/src bytes.
//!
//! Review doc `docs/tracku/reviews/w25-heal-ambient20.md`;
//! sidecar
//! `kernel/logs/solo-integration/rev-w25-heal-ambient20.cmd.txt`;
//! evidence `kernel/logs/rev-w25-heal-ambient20/`.
//!
//! VERDICT: REVISE -- 0C/0M/0m/2n/2nn (F-HA20-1..4).
//!
//! Green re-derivation pins re-verify from git objects:
//! the heal merge's parents and the 47-file lane delta
//! (record-surface only), all sixteen re-scoped `LANE_HEAD`
//! consts against the second parents of the named corr lanes'
//! own integration merges plus all sixteen `BASE` consts
//! against `git merge-base` of those merges' parents (the
//! ipv6/sched/sysv_msq pin files reached first-parent through
//! later union grafts -- `2c0b00781` and `d4cb8b158` -- so
//! their own integration merges `21dfae959` / `61dcd4de93` /
//! `4fc4e7a4d` are walked directly), the two
//! content-commit-convention lanes' post-`LANE_HEAD` commit
//! confinement (pidfd `e11b33b2e`, fix_vspace_ucv
//! `59ce97049`), all eighteen frozen windows' full
//! name-only contents against the recorded sets (including
//! the lanes' honestly declared production bytes -- pidfd's
//! `init/src/loader.rs`, fifo_pipe/rtc_wallclock/fileio's
//! `tools/` personas, fix_vspace_ucv's three declared
//! `kernel/src` defect sites), the `0e07b96d4` re-anchor's
//! identity as the heal lane's own fork merge-base, the
//! itimer/sendfile `impl < rev < corr` ROWS adjacency, the
//! AMBIENT_RED fold's disclosures (all three classes, both
//! re-anchor mentions, the five disclosed left-red rows, the
//! per-file `healed by w25-heal-ambient20` markers), and the
//! three heal-pin tests' bookkeeping-level scope.
//!
//! Four `defect_*` pins assert the FIXED states and stay
//! expected-red until the integrator/corr surfaces land:
//!
//! - `defect_n_w25ha20_rev1_reanchors_self_expiring` (n):
//!   pidfd's `assert_eq!(merge_base(), MERGE_BASE)` and
//!   fix_vspace_ucv's `merge_base().starts_with(BASE_SHA)`
//!   pin live-resolving asserts to the heal lane's fork tip
//!   `0e07b96d4` -- both pins resolve to the merged tip the
//!   instant the lane lands (verified red at `4e2ff5df8`,
//!   left `4e2ff5df8` vs right `0e07b96d4`), so "verified
//!   green at lane head" was green-only-pre-merge. The
//!   cataloged correct-const-stale-anchor convention
//!   (integrator re-anchors each fuse) makes the choice
//!   conformant but permanently churning; the durable fixed
//!   state is dropping the live-equality assert (the frozen
//!   window already confines the delta) or anchoring the
//!   frozen endpoint pair. FIXED: neither file asserts a
//!   live merge-base against the frozen const.
//! - `defect_n_w25ha20_rev2_mods_sorted_admit` (n): the
//!   lane's own MODS admit `r_w25_heal_ambient20` was
//!   inserted after `r_w25_heal_mechanical`, falsifying its
//!   "admitted sorted" arm comment (`ambient20 < derived <
//!   mechanical`; the sorted seat is between
//!   `r_w25_handle_at` and `r_w25_heal_mechanical`). The
//!   ROWS admit is correctly sorted. F-W25SD-REV-2 class.
//!   FIXED: the MODS seat sorts.
//! - `defect_n_w25ha20_rev3_class_partition` (nn): the
//!   addendum fold's class partition reads "17
//!   verbatim-admit-drift + 1 merge-base-drift + 2
//!   ledger-count"; the true partition is 16 + 2 + 2 --
//!   pidfd's red was the `merge_base()==MERGE_BASE` live
//!   tracker at site :365 (merge-base-drift), recorded as
//!   verbatim-admit-drift with a foreign-bytes signature a
//!   frozen window cannot produce. FIXED: the addendum
//!   block records the corrected partition.
//! - `defect_n_w25ha20_rev4_addendum_sites_unarchived` (nn):
//!   the deleted 20-row table's per-row failure sites live
//!   only in git history at `7c88d58f1^1` -- the heal log's
//!   columns carry pin/file/window/result, not the original
//!   failing sites. FIXED: the twenty `r_corr_w25_*.rs:LINE`
//!   site strings are carried in the live ledger
//!   (HEAL_AMBIENT20_LOG.md or AMBIENT_RED.md).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_heal_ambient20.rs";
    const HEAL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_heal_ambient20.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AMBIENT: &str = "docs/tracku/AMBIENT_RED.md";
    const HEAL_LOG: &str = "docs/tracku/HEAL_AMBIENT20_LOG.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-heal-ambient20.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-heal-ambient20.cmd.txt";
    const PIDFD: &str = "kernel/tests/r01a-host/src/r_corr_w25_pidfd.rs";
    const FIXVU: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_ucv.rs";

    /// The heal merge under review.
    const HEAL_MERGE: &str = "7c88d58f1";
    /// Its parents: pre-merge integration tip / lane head.
    const HEAL_P1: &str = "0ca9b81570e000383841138a1ac0605f1e4c9804";
    const HEAL_P2: &str = "393bac8f360ca3c0967f5ba48db5a6d57cf80fa6";
    /// The heal lane's fork tip == the re-anchor target.
    const FORK: &str = "0e07b96d4b39f55a42b3fee22c3e5161a5a81f79";
    /// The merged tip this review was cut at.
    const TIP: &str = "4e2ff5df8";

    /// Run git inside the repo root; `(success, stdout)`.
    fn git_out(args: &[&str]) -> (bool, String) {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git invocation");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }

    /// `git rev-parse` of an expression.
    fn revparse(expr: &str) -> String {
        let (ok, s) = git_out(&["rev-parse", expr]);
        assert!(ok, "rev-parse {expr} failed");
        s.trim().to_string()
    }

    /// `git merge-base` of two revs.
    fn merge_base_of(a: &str, b: &str) -> String {
        let (ok, s) = git_out(&["merge-base", a, b]);
        assert!(ok, "merge-base {a} {b} failed");
        s.trim().to_string()
    }

    /// `git diff --name-only` over `a..b` (unsorted, git order).
    fn diff_names(a: &str, b: &str) -> Vec<String> {
        let (ok, s) = git_out(&["diff", "--name-only", &format!("{a}..{b}")]);
        assert!(ok, "diff {a}..{b} failed");
        s.lines().map(|l| l.to_string()).collect()
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// `src` with all whitespace removed -- fmt-proof needles.
    fn squash(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src` from the `from` needle to the `to` needle.
    fn span<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let a = pos(src, from);
        assert!(a != usize::MAX, "anchor missing: {from}");
        let b = src[a + 1..]
            .find(to)
            .map(|i| a + 1 + i)
            .unwrap_or(src.len());
        &src[a..b]
    }

    /// (lane, integration merge, LANE_HEAD, BASE) -- LANE_HEAD
    /// == the merge's second parent; BASE == merge-base of the
    /// merge's parents. For ipv6/sched/sysv_msq the pin file
    /// reached first-parent via a later union graft, so the
    /// lane's own integration merge is named directly.
    const RESCOPE: &[(&str, &str, &str, &str)] = &[
        (
            "blk_write_path",
            "0f181d5e7",
            "2f4a508ffd2af145f5cb0b652f06461e95fb629a",
            "46efd095a70a6824376770bd9d1ffaff35e15df8",
        ),
        (
            "dns_resolve",
            "44471e336",
            "87dd1950bc642b88686700dcdbe02729568bd335",
            "9efdc31372982bc14d85f176d41dd55ee3df9894",
        ),
        (
            "eventfd",
            "2bc961864",
            "57260240a71f8677a9b078d24e1fcdc23ffd11dc",
            "df79c9ef709b7d63a3b25d5c7d5854f35d649d81",
        ),
        (
            "exit_freeze",
            "6841cad71",
            "465aa11f24161fa3e9da729345825bf6163e20ef",
            "4743cfa20564382e84d18890abf45ebede62a222",
        ),
        (
            "fifo_pipe",
            "436673d2b",
            "9e3a1d1eab380b5070be5effcf10f3805de98603",
            "a75b429b9fee27fb6ef02d03af741abc22c5308f",
        ),
        (
            "fileio_persist",
            "62bea4dad",
            "50922ec1e8429199357c2428bbc6941ddadda21c",
            "2382535c6cb426f5d8167a5f66d9908d33e72cb6",
        ),
        (
            "futex",
            "db37bfcf6",
            "6c7ff33f84d7ddb64b5efce1c388785f2d19ae9d",
            "287bcffe583ceb62801842a3d77c44adb29234e4",
        ),
        (
            "ipv6",
            "21dfae959",
            "ef629bd02838bc68f8a3cacdd0f24096c0230d66",
            "42e2c5aadfa57260f366e205526bfea01904d85e",
        ),
        (
            "madvise",
            "487b25b25",
            "378c6608b9c6ceab48a1d53060fe625e5958ceee",
            "89de722c504ac892f89cac2c49ce47622d8baad9",
        ),
        (
            "rtc_wallclock",
            "457603047",
            "2ce68da0b1ac46b3433a648ad0f402cdbab43aa2",
            "c202a613e2c854e058faff8ae6b45e51c9fa9ccb",
        ),
        (
            "sched",
            "61dcd4de93",
            "935d6f8768acea2b4c9076d9e1ff0af036be9e79",
            "e84a710c5c596bca54977a6474a09e254f795f92",
        ),
        (
            "scm_rights",
            "336d76130",
            "52ea7fe8ae31776f0ebd23859b78fa538236ee63",
            "91283b8cadddd8fd8d8ff9a7d5a88c8242e01e89",
        ),
        (
            "signalfd",
            "d5efe7493",
            "c6f39b683f69b44690f32a98e784a7537cc75982",
            "44f642181678297fa761f69dd4809d86adb38abc",
        ),
        (
            "splice",
            "7accd28ca",
            "da7377d07e2e570c80945f77ae331d71ea6f3b63",
            "4ce57e000d9276e3bcd5c0ba9fcd33629bceb46a",
        ),
        (
            "sysv_msq",
            "4fc4e7a4d",
            "3f74c3e7788380161e9ce072b0c6c968915feccf",
            "36c8ac12e2713296c2d3f2d9f24d9d5a40fa60ae",
        ),
        (
            "sysv_shm",
            "60160baa9",
            "a14fc8f53e83f1bfed01f42901b4b6f775208f6e",
            "4a61d37da835e6e5254714dda4a0b9e60cce97eb",
        ),
    ];
    /// (lane, BASE, LANE_HEAD, recorded name-only diff of
    /// `BASE..LANE_HEAD`) -- each window's full contents as
    /// verified by this review.
    const WINDOWS: &[(&str, &str, &str, &[&str])] = &[
        ("blk_write_path", "46efd095a70a6824376770bd9d1ffaff35e15df8", "2f4a508ffd2af145f5cb0b652f06461e95fb629a", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-BLK-WRITE-PATH.md", "docs/tracku/CORR_W25_BLK_WRITE_PATH.md",
            "docs/tracku/W25_BLK_WRITE_PATH.md", "kernel/logs/corr-w25-blk-write-path/base-failed.txt",
            "kernel/logs/corr-w25-blk-write-path/base-suite.log", "kernel/logs/corr-w25-blk-write-path/head-failed.txt",
            "kernel/logs/corr-w25-blk-write-path/head-suite.log", "kernel/logs/solo-integration/corr-w25-blk-write-path.cmd.txt",
            "kernel/logs/solo-integration/w25-blk-write-path.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_blk_write_path.rs", "kernel/tests/r01a-host/src/r_w25_blk_write_path.rs",
        ]),
        ("dns_resolve", "9efdc31372982bc14d85f176d41dd55ee3df9894", "87dd1950bc642b88686700dcdbe02729568bd335", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-DNS-RESOLVE.md", "docs/tracku/CORR_W25_DNS_RESOLVE.md",
            "docs/tracku/W25_DNS_RESOLVE.md", "kernel/logs/corr-w25-dns-resolve/base-failed.txt",
            "kernel/logs/corr-w25-dns-resolve/base-suite.log", "kernel/logs/corr-w25-dns-resolve/head-failed-merged.txt",
            "kernel/logs/corr-w25-dns-resolve/head-failed.txt", "kernel/logs/corr-w25-dns-resolve/head-suite-merged.log",
            "kernel/logs/corr-w25-dns-resolve/head-suite.log", "kernel/logs/corr-w25-dns-resolve/healed-merged.txt",
            "kernel/logs/corr-w25-dns-resolve/healed.txt", "kernel/logs/corr-w25-dns-resolve/newly-red-merged.txt",
            "kernel/logs/corr-w25-dns-resolve/newly-red.txt", "kernel/logs/corr-w25-dns-resolve/red-at-both-ends-merged.txt",
            "kernel/logs/corr-w25-dns-resolve/red-at-both-ends.txt", "kernel/logs/solo-integration/corr-w25-dns-resolve.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs", "kernel/tests/r01a-host/src/r_corr_w25_dns_resolve.rs",
        ]),
        ("eventfd", "df79c9ef709b7d63a3b25d5c7d5854f35d649d81", "57260240a71f8677a9b078d24e1fcdc23ffd11dc", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-EVENTFD.md", "docs/tracku/CORR_W25_EVENTFD.md",
            "docs/tracku/W25_EVENTFD.md", "kernel/logs/corr-w25-eventfd/base-failed.txt",
            "kernel/logs/corr-w25-eventfd/base-suite.log", "kernel/logs/corr-w25-eventfd/head-failed.txt",
            "kernel/logs/corr-w25-eventfd/head-suite.log", "kernel/logs/solo-integration/corr-w25-eventfd.cmd.txt",
            "kernel/logs/solo-integration/w25-eventfd.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_eventfd.rs",
        ]),
        ("exit_freeze", "4743cfa20564382e84d18890abf45ebede62a222", "465aa11f24161fa3e9da729345825bf6163e20ef", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-EXIT-FREEZE.md", "docs/tracku/CORR_W25_EXIT_FREEZE.md",
            "docs/tracku/W25_EXIT_FREEZE.md", "kernel/logs/corr-w25-exit-freeze/base-failed.txt",
            "kernel/logs/corr-w25-exit-freeze/base-suite.log", "kernel/logs/corr-w25-exit-freeze/head-failed.txt",
            "kernel/logs/corr-w25-exit-freeze/head-suite.log", "kernel/logs/solo-integration/corr-w25-exit-freeze.cmd.txt",
            "kernel/logs/solo-integration/w25-exit-freeze.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_exit_freeze.rs",
        ]),
        ("fifo_pipe", "a75b429b9fee27fb6ef02d03af741abc22c5308f", "9e3a1d1eab380b5070be5effcf10f3805de98603", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-FIFO-PIPE.md", "docs/tracku/CORR_W25_FIFO_PIPE.md",
            "docs/tracku/W25_FIFO_PIPE.md", "kernel/logs/corr-w25-fifo-pipe/base-failed.txt",
            "kernel/logs/corr-w25-fifo-pipe/base-suite.log", "kernel/logs/corr-w25-fifo-pipe/head-failed.txt",
            "kernel/logs/corr-w25-fifo-pipe/head-suite.log", "kernel/logs/solo-integration/corr-w25-fifo-pipe.cmd.txt",
            "kernel/logs/solo-integration/w25-fifo-pipe.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fifo_pipe.rs", "tools/linux-guest/src/w25-fifo-init.c",
        ]),
        ("fileio_persist", "2382535c6cb426f5d8167a5f66d9908d33e72cb6", "50922ec1e8429199357c2428bbc6941ddadda21c", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-FILEIO-PERSIST.md", "docs/tracku/CORR_W25_FILEIO_PERSIST.md",
            "docs/tracku/W25_FILEIO_PERSIST.md", "kernel/logs/corr-w25-fileio-persist/base-failed.txt",
            "kernel/logs/corr-w25-fileio-persist/base-suite.log", "kernel/logs/corr-w25-fileio-persist/head-failed.txt",
            "kernel/logs/corr-w25-fileio-persist/head-suite.log", "kernel/logs/solo-integration/corr-w25-fileio-persist.cmd.txt",
            "kernel/logs/solo-integration/w25-fileio-persist.cmd.txt", "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.bksec172-probe-dropped-variants.log",
            "kernel/tests/r01a-host/src/lib.rs", "kernel/tests/r01a-host/src/r_corr_w25_fileio_persist.rs",
            "kernel/tests/r01a-host/src/r_w25_fileio_persist.rs", "tools/linux-guest/pack-w25-fileio-initramfs.sh",
        ]),
        ("futex", "287bcffe583ceb62801842a3d77c44adb29234e4", "6c7ff33f84d7ddb64b5efce1c388785f2d19ae9d", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/CORR_W25_FUTEX.md", "docs/tracku/W25_FUTEX.md",
            "docs/tracku/reviews/w25-futex.md", "kernel/logs/corr-w25-futex/base-failed.txt",
            "kernel/logs/corr-w25-futex/base-suite.log", "kernel/logs/corr-w25-futex/head-failed.txt",
            "kernel/logs/corr-w25-futex/head-suite.log", "kernel/logs/corr-w25-futex/suite-failed-diff.txt",
            "kernel/logs/solo-integration/corr-w25-futex.cmd.txt", "kernel/logs/solo-integration/w25-futex.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs", "kernel/tests/r01a-host/src/r_corr_w25_futex.rs",
        ]),
        ("ipv6", "42e2c5aadfa57260f366e205526bfea01904d85e", "ef629bd02838bc68f8a3cacdd0f24096c0230d66", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-IPV6.md", "docs/tracku/CORR_W25_IPV6.md",
            "docs/tracku/W25_IPV6.md", "kernel/logs/corr-w25-ipv6/base-failed.txt",
            "kernel/logs/corr-w25-ipv6/base-suite.log", "kernel/logs/corr-w25-ipv6/head-failed.txt",
            "kernel/logs/corr-w25-ipv6/head-suite.log", "kernel/logs/solo-integration/corr-w25-ipv6.cmd.txt",
            "kernel/logs/solo-integration/w25-ipv6.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_ipv6.rs",
        ]),
        ("madvise", "89de722c504ac892f89cac2c49ce47622d8baad9", "378c6608b9c6ceab48a1d53060fe625e5958ceee", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/CORR_W25_MADVISE.md", "docs/tracku/reviews/w25-madvise.md",
            "kernel/logs/corr-w25-madvise/base-failed.txt", "kernel/logs/corr-w25-madvise/base-suite.log",
            "kernel/logs/corr-w25-madvise/head-failed.txt", "kernel/logs/corr-w25-madvise/head-suite.log",
            "kernel/logs/corr-w25-madvise/suite-failed-diff.txt", "kernel/logs/solo-integration/corr-w25-madvise.cmd.txt",
            "kernel/logs/solo-integration/w25-madvise.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_madvise.rs",
        ]),
        ("rtc_wallclock", "c202a613e2c854e058faff8ae6b45e51c9fa9ccb", "2ce68da0b1ac46b3433a648ad0f402cdbab43aa2", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-RTC-WALLCLOCK.md", "docs/tracku/CORR_W25_RTC_WALLCLOCK.md",
            "docs/tracku/W25_RTC_WALLCLOCK.md", "kernel/logs/corr-w25-rtc-wallclock/base-failed.txt",
            "kernel/logs/corr-w25-rtc-wallclock/base-suite.log", "kernel/logs/corr-w25-rtc-wallclock/head-failed.txt",
            "kernel/logs/corr-w25-rtc-wallclock/head-suite.log", "kernel/logs/solo-integration/corr-w25-rtc-wallclock.cmd.txt",
            "kernel/logs/w25-rtc-wallclock/baseline-staging-denied.host-smp1-m768.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_rtc_wallclock.rs", "kernel/tests/r01a-host/src/r_w25_rtc_wallclock.rs",
            "tools/linux-guest/src/w25-rtc-init.c",
        ]),
        ("sched", "e84a710c5c596bca54977a6474a09e254f795f92", "935d6f8768acea2b4c9076d9e1ff0af036be9e79", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-SCHED.md", "docs/tracku/CORR_W25_SCHED.md",
            "kernel/logs/corr-w25-sched/base-failed.txt", "kernel/logs/corr-w25-sched/base-suite.log",
            "kernel/logs/corr-w25-sched/head-failed.txt", "kernel/logs/corr-w25-sched/head-suite.log",
            "kernel/logs/corr-w25-sched/suite-failed-diff-base-only.txt", "kernel/logs/corr-w25-sched/suite-failed-diff-head-only.txt",
            "kernel/logs/solo-integration/corr-w25-sched.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_sched.rs",
        ]),
        ("scm_rights", "91283b8cadddd8fd8d8ff9a7d5a88c8242e01e89", "52ea7fe8ae31776f0ebd23859b78fa538236ee63", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/CORR_W25_SCM_RIGHTS.md", "docs/tracku/reviews/w25-scm-rights.md",
            "kernel/logs/corr-w25-scm-rights/base-failed.txt", "kernel/logs/corr-w25-scm-rights/base-suite.log",
            "kernel/logs/corr-w25-scm-rights/head-failed.txt", "kernel/logs/corr-w25-scm-rights/head-suite.log",
            "kernel/logs/corr-w25-scm-rights/suite-failed-diff.txt", "kernel/logs/solo-integration/corr-w25-scm-rights.cmd.txt",
            "kernel/logs/solo-integration/w25-scm-rights.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_scm_rights.rs",
        ]),
        ("signalfd", "44f642181678297fa761f69dd4809d86adb38abc", "c6f39b683f69b44690f32a98e784a7537cc75982", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-SIGNALFD.md", "docs/tracku/CORR_W25_SIGNALFD.md",
            "docs/tracku/W25_SIGNALFD.md", "kernel/logs/corr-w25-signalfd/base-failed.txt",
            "kernel/logs/corr-w25-signalfd/base-suite.log", "kernel/logs/corr-w25-signalfd/head-failed.txt",
            "kernel/logs/corr-w25-signalfd/head-suite.log", "kernel/logs/solo-integration/corr-w25-signalfd.cmd.txt",
            "kernel/logs/solo-integration/w25-signalfd.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_signalfd.rs",
        ]),
        ("splice", "4ce57e000d9276e3bcd5c0ba9fcd33629bceb46a", "da7377d07e2e570c80945f77ae331d71ea6f3b63", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-SPLICE.md", "docs/tracku/CORR_W25_SPLICE.md",
            "docs/tracku/W25_SPLICE.md", "kernel/logs/corr-w25-splice/abi-freeze.log",
            "kernel/logs/corr-w25-splice/base-failed.txt", "kernel/logs/corr-w25-splice/base-suite.log",
            "kernel/logs/corr-w25-splice/head-failed.txt", "kernel/logs/corr-w25-splice/head-suite.log",
            "kernel/logs/corr-w25-splice/vmm-build.log", "kernel/logs/solo-integration/corr-w25-splice.cmd.txt",
            "kernel/logs/solo-integration/w25-splice.cmd.txt", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_splice.rs",
        ]),
        ("sysv_msq", "36c8ac12e2713296c2d3f2d9f24d9d5a40fa60ae", "3f74c3e7788380161e9ce072b0c6c968915feccf", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-SYSV-MSQ.md", "docs/tracku/CORR_W25_SYSV_MSQ.md",
            "docs/tracku/W25_SYSV_MSQ.md", "kernel/logs/corr-w25-sysv-msq/abi-freeze.log",
            "kernel/logs/corr-w25-sysv-msq/suite-base-failed.txt", "kernel/logs/corr-w25-sysv-msq/suite-base.log",
            "kernel/logs/corr-w25-sysv-msq/suite-failed-healed.txt", "kernel/logs/corr-w25-sysv-msq/suite-failed-new.txt",
            "kernel/logs/corr-w25-sysv-msq/suite-head-failed.txt", "kernel/logs/corr-w25-sysv-msq/suite-head.log",
            "kernel/logs/solo-integration/corr-w25-sysv-msq.cmd.txt", "kernel/logs/solo-integration/w25-sysv-msq.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs", "kernel/tests/r01a-host/src/r_corr_w25_sysv_msq.rs",
        ]),
        ("sysv_shm", "4a61d37da835e6e5254714dda4a0b9e60cce97eb", "a14fc8f53e83f1bfed01f42901b4b6f775208f6e", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-SYSV-SHM.md", "docs/tracku/CORR_W25_SYSV_SHM.md",
            "docs/tracku/W25_SYSV_SHM.md", "kernel/logs/corr-w25-sysv-shm/abi-freeze.log",
            "kernel/logs/corr-w25-sysv-shm/base-failed.txt", "kernel/logs/corr-w25-sysv-shm/base-suite.log",
            "kernel/logs/corr-w25-sysv-shm/gcc-persona.log", "kernel/logs/corr-w25-sysv-shm/head-failed.txt",
            "kernel/logs/corr-w25-sysv-shm/head-suite.log", "kernel/logs/corr-w25-sysv-shm/vmm-build.log",
            "kernel/logs/solo-integration/corr-w25-sysv-shm.cmd.txt", "kernel/logs/solo-integration/w25-sysv-shm.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs", "kernel/tests/r01a-host/src/r_corr_w25_sysv_shm.rs",
        ]),
        ("pidfd", "a4483279b2892f745af7f35b7510f95d9d3ac5d9", "e11b33b2e1816a802ae8b4e4e23afbf3e33f2849", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/CORR_W25_PIDFD.md", "docs/tracku/reviews/w25-pidfd.md",
            "init/src/loader.rs", "kernel/logs/corr-w25-pidfd/MANIFEST.txt",
            "kernel/logs/corr-w25-pidfd/paired-suite-base.log", "kernel/logs/solo-integration/corr-w25-pidfd.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs", "kernel/tests/r01a-host/src/r_corr_w25_pidfd.rs",
            "kernel/tests/r01a-host/src/r_w25_pidfd.rs",
        ]),
        ("fix_vspace_ucv", "bae339c7d", "59ce97049", &[
            ".gitignore", "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/CORR_W25_FIX_VSPACE_UCV.md", "docs/tracku/reviews/w25-fix-vspace-ucv.md",
            "kernel/logs/corr-w25-fix-vspace-ucv/abi-freeze.txt", "kernel/logs/corr-w25-fix-vspace-ucv/ambient-classification.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/base-only.txt", "kernel/logs/corr-w25-fix-vspace-ucv/cargo-check.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/fmt.txt", "kernel/logs/corr-w25-fix-vspace-ucv/head-only.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/suite-base.txt", "kernel/logs/corr-w25-fix-vspace-ucv/suite-head.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/suite-module.txt", "kernel/logs/solo-integration/corr-w25-fix-vspace-ucv.cmd.txt",
            "kernel/src/arch/x86_64/interrupts.rs", "kernel/src/mm/vmm.rs",
            "kernel/src/syscall/mod.rs", "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_ucv.rs",
        ]),
    ];
    /// The heal lane's full authored delta
    /// (`git diff --name-only 7c88d58f1^1..7c88d58f1`) --
    /// 47 record/test-surface files, zero production bytes.
    const LANE_DELTA: &[&str] = &[
        ".gitignore",
        "TRACK-U-NATIVE-USERLAND.md",
        "docs/tracku/AMBIENT_RED.md",
        "docs/tracku/HEAL_AMBIENT20_LOG.md",
        "kernel/logs/solo-integration/w25-heal-ambient20.cmd.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_blk_write_path.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_dns_resolve.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_eventfd.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_exit_freeze.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_fifo_pipe.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_fileio_persist.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_fix_vspace_ucv.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_futex.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_ipv6.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_itimer.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_madvise.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_pidfd.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_rtc_wallclock.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_sched.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_scm_rights.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_sendfile.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_signalfd.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_splice.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_sysv_msq.txt",
        "kernel/logs/w25-heal-ambient20/r_corr_w25_sysv_shm.txt",
        "kernel/tests/r01a-host/src/lib.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_blk_write_path.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_dns_resolve.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_eventfd.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_exit_freeze.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_fifo_pipe.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_fileio_persist.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_ucv.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_futex.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_ipv6.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_itimer.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_madvise.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_pidfd.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_rtc_wallclock.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_sched.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_scm_rights.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_sendfile.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_signalfd.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_splice.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_sysv_msq.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_sysv_shm.rs",
        "kernel/tests/r01a-host/src/r_w25_heal_ambient20.rs",
    ];

    // ----- green pins: the verified heals -----

    /// Merge identity + lane-delta hygiene (VERIFY-5's
    /// zero-production claim): `7c88d58f1` parents are the
    /// pre-merge tip `0ca9b8157` + lane head `393bac8f3`,
    /// the heal lane forked at `0e07b96d4`, and the lane's
    /// authored delta is exactly the recorded 47-file
    /// record/test-surface set -- zero kernel/src/shared/
    /// libveridian/pm/bootloader/tools/init/vmm_smoke bytes.
    #[test]
    fn heal_merge_identity_and_delta_scope() {
        for sha in [HEAL_MERGE, HEAL_P1, HEAL_P2, TIP] {
            assert!(
                git_out(&["merge-base", "--is-ancestor", sha, "HEAD"]).0,
                "{sha} not an ancestor of HEAD"
            );
        }
        assert_eq!(revparse(&format!("{HEAL_MERGE}^1")), HEAL_P1);
        assert_eq!(revparse(&format!("{HEAL_MERGE}^2")), HEAL_P2);
        assert_eq!(
            merge_base_of(HEAL_P1, HEAL_P2),
            FORK,
            "heal lane fork point != recorded re-anchor 0e07b96d4"
        );
        let got = diff_names(&format!("{HEAL_MERGE}^1"), HEAL_MERGE);
        let mut want: Vec<String> = LANE_DELTA.iter().map(|s| s.to_string()).collect();
        want.sort_unstable();
        let mut got_s = got.clone();
        got_s.sort_unstable();
        assert_eq!(got_s, want, "lane delta drifted from the reviewed 47");
        for f in &got {
            for banned in [
                "kernel/src/",
                "shared/",
                "libveridian/",
                "pm/",
                "bootloader/",
                "tools/",
                "init/",
                "vmm_smoke/",
            ] {
                assert!(
                    !f.starts_with(banned),
                    "production bytes in lane delta: {f}"
                );
            }
        }
    }

    /// VERIFY-1: every re-scoped pin's `LANE_HEAD` equals the
    /// second parent of the named corr lane's own integration
    /// merge, and every `BASE` equals `git merge-base` of that
    /// merge's parents -- recomputed, not trusted. For
    /// ipv6/sched/sysv_msq the pin file reached first-parent
    /// through a later union graft, so the lane's own merge
    /// is named directly.
    #[test]
    fn rescope_lane_heads_exact() {
        for &(lane, merge, head, base) in RESCOPE {
            assert_eq!(
                revparse(&format!("{merge}^2")),
                head,
                "{lane}: LANE_HEAD != second parent of merge {merge}"
            );
            assert_eq!(
                merge_base_of(&format!("{merge}^1"), &format!("{merge}^2")),
                base,
                "{lane}: BASE != merge-base of merge {merge} parents"
            );
            // The pinned LANE_HEAD is a real authored commit
            // carrying the lane's pin file.
            assert!(
                git_out(&[
                    "cat-file",
                    "-e",
                    &format!("{head}:kernel/tests/r01a-host/src/r_corr_w25_{lane}.rs")
                ])
                .0,
                "{lane}: pin file absent at pinned LANE_HEAD"
            );
        }
    }

    /// VERIFY-1 (content-commit convention): pidfd and
    /// fix_vspace_ucv pin a declared content commit rather
    /// than merge^2. Verified: `BASE_SHA`/`LANE_FORK` are the
    /// true merge-bases of their integration merges, the
    /// pinned `LANE_HEAD`s are ancestors of the lane tips,
    /// and every commit above `LANE_HEAD` touches only
    /// declared gate-evidence/bookkeeping surfaces.
    #[test]
    fn content_commit_convention_verified() {
        // pidfd: integration merge fea32d094, lane tip
        // 02a8839dd, merge-base a4483279b == BASE_SHA.
        const PIDFD_MERGE: &str = "fea32d094bd7fad75cda5ade3c14678118899849";
        assert_eq!(
            revparse(&format!("{PIDFD_MERGE}^2")),
            "02a8839dd3b622f9bf758ca9bf2f838467050ecb"
        );
        assert_eq!(
            merge_base_of(&format!("{PIDFD_MERGE}^1"), &format!("{PIDFD_MERGE}^2")),
            "a4483279b2892f745af7f35b7510f95d9d3ac5d9",
            "pidfd BASE_SHA != true merge-base of its merge"
        );
        let post = diff_names(
            "e11b33b2e1816a802ae8b4e4e23afbf3e33f2849",
            "02a8839dd3b622f9bf758ca9bf2f838467050ecb",
        );
        for f in &post {
            assert!(
                f == PIDFD
                    || f.starts_with("kernel/logs/corr-w25-pidfd/")
                    || f == "kernel/logs/solo-integration/corr-w25-pidfd.cmd.txt",
                "pidfd post-LANE_HEAD commit touched undeclared surface: {f}"
            );
        }
        // fix_vspace_ucv: integration merge 3e776e238, lane
        // tip 30cd0bebc, merge-base bae339c7d == LANE_FORK.
        const FV_MERGE: &str = "3e776e238";
        assert!(
            merge_base_of(&format!("{FV_MERGE}^1"), &format!("{FV_MERGE}^2"))
                .starts_with("bae339c7d"),
            "fix_vspace_ucv LANE_FORK != true merge-base of its merge"
        );
        let post = diff_names("59ce97049", "30cd0bebc4cc71f139db3a47652c814847e93288");
        for f in &post {
            // c543355b6: lib.rs END decl + LANE_HEAD-freeze record;
            // 30cd0bebc: evidence tails + disclosed "fmt reflow" on
            // two of the lane's three already-declared defect files
            // (vmm.rs + syscall/mod.rs) + pin-file marker fix -- all
            // disclosed in the commit subjects.
            assert!(
                f == FIXVU
                    || f == LIB_RS
                    || f.starts_with("kernel/logs/corr-w25-fix-vspace-ucv/")
                    || f == "kernel/logs/solo-integration/corr-w25-fix-vspace-ucv.cmd.txt"
                    || f == "kernel/src/mm/vmm.rs"
                    || f == "kernel/src/syscall/mod.rs"
                    || f == "kernel/src/arch/x86_64/interrupts.rs",
                "fix_vspace_ucv post-LANE_HEAD commit touched undeclared surface: {f}"
            );
        }
    }

    /// VERIFY-2: every frozen window's name-only diff equals
    /// the recorded set -- only lane-authored bytes (the
    /// universal record trio, lane-named docs/logs/pins, and
    /// each lane's declared production bytes where carried).
    #[test]
    fn frozen_windows_match_recorded_bytes() {
        for &(lane, base, head, want) in WINDOWS {
            let got = diff_names(base, head);
            assert_eq!(
                got.len(),
                want.len(),
                "{lane}: window file count {} != recorded {}",
                got.len(),
                want.len()
            );
            assert_eq!(
                got, want,
                "{lane}: window contents drifted from the reviewed set"
            );
        }
    }

    /// VERIFY-3 (honest): both merge-base re-anchors pin
    /// `0e07b96d4` -- the heal lane's own fork merge-base,
    /// correct when written (the live merge-base at heal
    /// time) and stale the instant the lane merged.
    /// fix_vspace_ucv's frozen authored window has a
    /// DIFFERENT base (`LANE_FORK` bae339c7d, the true
    /// merge-base of its integration merge's parents).
    #[test]
    fn reanchors_pinned_to_heal_fork_tip() {
        assert_eq!(merge_base_of(HEAL_P1, HEAL_P2), FORK);
        let pidfd = read_anchor(PIDFD);
        assert!(
            pidfd.contains(&format!("\"{FORK}\"")),
            "pidfd MERGE_BASE drifted off 0e07b96d4"
        );
        let fv = read_anchor(FIXVU);
        assert!(
            fv.contains("\"0e07b96d4\""),
            "fix_vspace_ucv BASE_SHA drifted off 0e07b96d4"
        );
        assert!(
            fv.contains("\"bae339c7d\""),
            "fix_vspace_ucv LANE_FORK drifted"
        );
        // The frozen endpoint pair's own merge-base is the
        // lane fork -- the durable anchor the live asserts
        // could have used (F-HA20-1's fixed shape exists).
        assert!(
            merge_base_of("bae339c7d", "59ce97049").starts_with("bae339c7d"),
            "fix_vspace_ucv frozen endpoints no longer base-consistent"
        );
    }

    /// VERIFY-4: the itimer and sendfile pair-adjacency
    /// censuses were re-derived as `impl < rev < corr`
    /// adjacent ROWS triples -- verified against the live
    /// lib.rs ledger layout.
    #[test]
    fn census_pair_adjacency_rederived() {
        let lib = read_anchor(LIB_RS);
        let rows: Vec<&str> = lib
            .lines()
            .map(|l| l.trim())
            .filter(|l| l.starts_with("\"| w25-"))
            .collect();
        let at = |needle: &str| -> usize {
            rows.iter()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("{needle} absent from ROWS"))
        };
        for lane in ["itimer", "sendfile"] {
            let i = at(&format!("\"| w25-{lane} |\""));
            let r = at(&format!("\"| w25-{lane}-rev |\""));
            let c = at(&format!("\"| w25-{lane}-corr |\""));
            assert_eq!(r, i + 1, "{lane}: rev row not impl-adjacent");
            assert_eq!(c, r + 1, "{lane}: corr row not rev-adjacent");
        }
    }

    /// VERIFY-5/6 (fold honesty + healed-pin mechanics): the
    /// post-census addendum block names all three heal
    /// classes, both re-anchor mentions at `0e07b96d4`, the
    /// "Verified green at lane head" qualifier, and all five
    /// disclosed left-red pins; every healed pin name lands
    /// in the heal log; every healed file carries the
    /// `healed by w25-heal-ambient20` disclosure; the three
    /// bookkeeping tests exist in the lane's own pin file.
    #[test]
    fn ambient_fold_disclosures_honest() {
        let amb = read_anchor(AMBIENT);
        let fold = span(&amb, "Post-census addendum", "\n## ");
        assert!(fold.contains("`w25-heal-ambient20`"));
        for needle in [
            "verbatim-admit-drift",
            "merge-base-drift",
            "ledger-count",
            "0e07b96d4",
            "Verified green at lane head",
        ] {
            assert!(fold.contains(needle), "fold disclosure absent: {needle}");
        }
        for red in [
            "r_corr_w25_sched::corr_rev2_mods_rows_sorted_admit",
            "r_corr_w25_sysv_msq::corr_rev2_healed_by_integrator",
            "r_corr_w25_itimer::corr_rev4_merged_frame_provenance",
            "r_corr_w25_futex_waitv::corr_scope_declared_surfaces",
            "r_corr_w25_sched_attr::corr_scope_declared_surfaces",
        ] {
            assert!(fold.contains(red), "disclosed left-red absent: {red}");
        }
        let log = read_anchor(HEAL_LOG);
        for &(lane, _m, _h, _b) in RESCOPE {
            let pin = format!("r_corr_w25_{lane}");
            assert!(log.contains(&pin), "healed pin absent from log: {pin}");
            let f = read_anchor(&format!("kernel/tests/r01a-host/src/{pin}.rs"));
            assert!(
                f.contains("healed by w25-heal-ambient20"),
                "{pin} missing the healed-by disclosure"
            );
        }
        for f in [PIDFD, FIXVU] {
            assert!(
                read_anchor(f).contains("healed by w25-heal-ambient20"),
                "{f} missing the healed-by disclosure"
            );
        }
        for f in [
            "kernel/tests/r01a-host/src/r_corr_w25_itimer.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_sendfile.rs",
        ] {
            assert!(
                read_anchor(f).contains("healed by w25-heal-ambient20"),
                "{f} missing the healed-by disclosure"
            );
        }
        let own = read_anchor(HEAL_PIN);
        for t in [
            "heal_log_covers_the_catalog",
            "touched_files_are_test_surface_only",
            "lane_bookkeeping",
        ] {
            assert!(own.contains(&format!("fn {t}")), "heal test absent: {t}");
        }
        assert!(!log.contains("| deferred:"), "log carries a deferred row");
    }

    /// Lane bookkeeping: review doc + TRACK-U END row +
    /// lib.rs x3 admits + .gitignore negations + sidecar
    /// exist; own file is US-ASCII.
    #[test]
    fn review_bookkeeping_and_ascii() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.is_ascii(), "review doc not US-ASCII");
        assert!(doc.contains("VERDICT:") && doc.contains("REVISE"));
        for id in ["F-HA20-1", "F-HA20-2", "F-HA20-3", "F-HA20-4"] {
            assert!(doc.contains(id), "doc missing {id}");
        }
        let tracker = read_anchor(TRACKER);
        let last = tracker.lines().rfind(|l| l.starts_with("| ")).unwrap_or("");
        assert!(
            last.starts_with("| w25-heal-ambient20-rev |") || successor_admits(last),
            "END row does not admit this review lane"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_rev_w25_heal_ambient20\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| w25-heal-ambient20-rev |\""),
            "ROWS admit absent"
        );
        let last_mod = lib.trim_end().lines().last().unwrap_or("").trim();
        assert!(
            last_mod == "pub mod r_rev_w25_heal_ambient20;" || successor_admits(last_mod),
            "END decl missing"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w25-heal-ambient20/**/*.log"));
        assert!(gi.contains("!kernel/logs/rev-w25-heal-ambient20/**/*.txt"));
        assert!(gi.contains("!kernel/logs/solo-integration/rev-w25-heal-ambient20.cmd.txt"));
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(anchor_path(SELF_RS).is_file());
        assert!(read_anchor(SELF_RS).is_ascii(), "pin module not US-ASCII");
    }

    // ----- expected-RED defect pins (assert the FIXED state) -----

    /// F-HA20-1 (n): both merge-base re-anchors pin
    /// live-resolving asserts to the heal lane's fork tip
    /// `0e07b96d4` -- `merge_base()` resolves to the merged
    /// tip itself once landed, so both pins were born red at
    /// merge `7c88d58f1` and stay red at `4e2ff5df8`
    /// (verified). The frozen window already confines the
    /// lane delta; the live tracker adds nothing a frozen
    /// assert cannot. FIXED: neither file asserts a live
    /// merge-base against the frozen const (drop the assert,
    /// or anchor the frozen endpoint pair).
    #[test]
    fn defect_n_w25ha20_rev1_reanchors_self_expiring() {
        let pidfd = squash(&read_anchor(PIDFD));
        assert!(
            !pidfd.contains("assert_eq!(merge_base(),MERGE_BASE"),
            "F-HA20-1 unhealed: pidfd still asserts a live merge-base \
             against frozen MERGE_BASE (red since the lane merged)"
        );
        let fv = squash(&read_anchor(FIXVU));
        assert!(
            !fv.contains("merge_base().starts_with(BASE_SHA)"),
            "F-HA20-1 unhealed: fix_vspace_ucv still anchors a live \
             merge-base to frozen BASE_SHA (red since the lane merged)"
        );
    }

    /// F-HA20-2 (n): `r_w25_heal_ambient20` sits after
    /// `r_w25_heal_mechanical` in MODS though `ambient20 <
    /// mechanical` -- the "admitted sorted" arm comment is
    /// false on the bytes and the seat adds a second sort
    /// violation on top of the pre-existing
    /// mechanical>derived disorder. FIXED: the seat sorts
    /// (`r_w25_handle_at` < ambient20 < `r_w25_heal_mechanical`).
    #[test]
    fn defect_n_w25ha20_rev2_mods_sorted_admit() {
        let lib = read_anchor(LIB_RS);
        assert!(
            pos(&lib, "\"r_w25_handle_at\"") < pos(&lib, "\"r_w25_heal_ambient20\"")
                && pos(&lib, "\"r_w25_heal_ambient20\"") < pos(&lib, "\"r_w25_heal_mechanical\""),
            "F-HA20-2 unhealed: r_w25_heal_ambient20 still seated after \
             r_w25_heal_mechanical (handle_at < ambient20 < mechanical \
             is the sorted seat)"
        );
    }

    /// F-HA20-3 (nn): the addendum fold reads "17
    /// verbatim-admit-drift + 1 merge-base-drift + 2
    /// ledger-count" but the true partition is 16 + 2 + 2 --
    /// pidfd's red was its `merge_base()==MERGE_BASE` live
    /// tracker (site :365), recorded as verbatim-admit-drift
    /// with a foreign-bytes signature a frozen window cannot
    /// produce. FIXED: the addendum block records the
    /// corrected partition.
    #[test]
    fn defect_n_w25ha20_rev3_class_partition() {
        let amb = read_anchor(AMBIENT);
        let fold = span(&amb, "Post-census addendum", "\n## ");
        assert!(
            fold.contains("16 verbatim-admit-drift") && fold.contains("2 merge-base-drift"),
            "F-HA20-3 unhealed: the fold still counts pidfd's merge-base \
             re-anchor among the 17 scope-guard re-scopes (true partition \
             16 verbatim-admit-drift + 2 merge-base-drift + 2 ledger-count)"
        );
    }

    /// F-HA20-4 (nn): the deleted 20-row addendum table's
    /// per-row failure sites exist only in git history at
    /// `7c88d58f1^1` -- the heal log's columns never carried
    /// them. FIXED: each recorded `r_corr_w25_*.rs:LINE`
    /// site lands somewhere in the live ledger (heal log or
    /// ambient doc).
    #[test]
    fn defect_n_w25ha20_rev4_addendum_sites_unarchived() {
        let log = read_anchor(HEAL_LOG);
        let amb = read_anchor(AMBIENT);
        for site in [
            "r_corr_w25_blk_write_path.rs:407",
            "r_corr_w25_dns_resolve.rs:416",
            "r_corr_w25_eventfd.rs:389",
            "r_corr_w25_exit_freeze.rs:432",
            "r_corr_w25_fifo_pipe.rs:348",
            "r_corr_w25_fileio_persist.rs:562",
            "r_corr_w25_futex.rs:390",
            "r_corr_w25_ipv6.rs:413",
            "r_corr_w25_madvise.rs:521",
            "r_corr_w25_pidfd.rs:365",
            "r_corr_w25_rtc_wallclock.rs:354",
            "r_corr_w25_sched.rs:303",
            "r_corr_w25_scm_rights.rs:550",
            "r_corr_w25_signalfd.rs:387",
            "r_corr_w25_splice.rs:442",
            "r_corr_w25_sysv_msq.rs:362",
            "r_corr_w25_sysv_shm.rs:441",
            "r_corr_w25_fix_vspace_ucv.rs:465",
            "r_corr_w25_itimer.rs:689",
            "r_corr_w25_sendfile.rs:732",
        ] {
            assert!(
                log.contains(site) || amb.contains(site),
                "F-HA20-4 unhealed: site {site} unarchived -- lives only \
                 in git history at 7c88d58f1^1"
            );
        }
    }
}
