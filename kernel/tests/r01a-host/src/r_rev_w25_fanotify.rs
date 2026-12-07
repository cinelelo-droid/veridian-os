//! Lane `rev-w25-fanotify`: the hostile independent review of
//! `w25-fanotify` (impl merged at `d55eb9a6b` -- parents
//! `9e1be955a` integration (the w25-chroot-pivot merge) /
//! `6482d3c9d` lane; review cut AT the merge tip, so every
//! anchor below is verified against the merged tree).
//! Verdict: **REVISE** -- 2 critical / 1 major / 0 minor /
//! 0 note. Review doc `docs/reviews/REVIEW-W25-FANOTIFY.md`;
//! evidence `kernel/logs/rev-w25-fanotify/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256
//! `7281a57c..07f8`, 111,201 lines, clean `[vmm_smoke]
//! exiting; teardown via SYS_PROCESS_EXIT` tail), the
//! thirteen-mark persona chain at the carrier's own line
//! numbers (init :46651 -> fni :47812 -> eno :48994 ->
//! fil :50437 -> inv :51673 -> mrk :53235 -> wr :55785 ->
//! rd :58366 -> ign :60003 -> rmv :61349 -> unq :62510 ->
//! ega :63716 -> all :66579 -> census `w25fn done:` :111194,
//! every field =1), the uapi map re-derived against x86_64
//! (fanotify_init nr 300 / fanotify_mark nr 301 vs
//! `__NR_fanotify_*`, the packed 24-byte metadata record
//! u32 event_len / u8 vers / u8 reserved / u16 metadata_len /
//! u64 mask / s32 fd / s32 pid with vers=3 and
//! metadata_len=24 verbatim), the fsnotify merge arithmetic
//! (MODIFY|CLOSE_WRITE = 0x02|0x08 = 0x0a on write+close,
//! ACCESS|CLOSE_NOWRITE = 0x01|0x10 = 0x11 on read+close,
//! both delivered as ONE record each in the carrier),
//! IGNORED_MASK suppression (ign marks only 0x10 =
//! CLOSE_NOWRITE after the ignored ACCESS), FAN_MARK_REMOVE
//! then read -> -EAGAIN verbatim, UNLIMITED_QUEUE minted
//! fd=7, bare drain -> -EAGAIN, emit-after-check on every
//! counted arm (each `w25fn <stage>` emission follows its
//! rc computation; three `fn_fail` sites all behind
//! real-failure branches; the `fail ` token between prefix
//! and stage makes needle aliasing impossible), the
//! CONFIG_FANOTIFY=y fragment delta (+6 lines tail, no
//! ACCESS_PERMISSIONS, the disclosed -ENOSYS first run), the
//! deterministic persona repack (init sha256
//! e4f3db10..4187 + cpio ffb8dbfc..ecae, both re-built by
//! this review), merge scope (zero kernel/src/shared/
//! libveridian bytes, init touched only at loader.rs), and
//! the negative space (zero `w25fn fail`, zero panic/Oops/
//! BUG in the carrier).
//!
//! Three `defect_*` pins assert the corrected states and
//! stay expected-red until the integrator heal lands --
//! all three are union-loss in the d55eb9a6b merge
//! resolution, committed bytes absent that were present on
//! BOTH parents' surfaces:
//!
//! - `defect_C_w25fn_rev1_union_arm_closers` (C,
//!   integrator-owned): the merge resolution dropped all
//!   26 `}` closers on the w25fn counting arms -- the
//!   THR-line arm (:17031) and the tail-flush mirror
//!   (:22052) each carry thirteen `if` blocks nested
//!   WITHOUT their closers, so `cargo check -p vmm_smoke
//!   --target x86_64-unknown-none` on the committed tip
//!   fails `error: this file contains an unclosed
//!   delimiter`. P2 `6482d3c9d` carries each arm properly
//!   closed; P1 `9e1be955a` never had the arms. Brace
//!   census: merged tip +26 opens/+0 closes vs P1. As
//!   committed the leg cannot build: no census machinery,
//!   no union ELF, no carrier is possible on this tree.
//!   FIXED: each `w25fn_<stage> += 1;` statement closed by
//!   its own `}` at both arm sites.
//!
//! - `defect_C_w25fn_rev2_stage_span_band` (C,
//!   integrator-owned): this review healed the arms on a
//!   scratch copy of d55eb9a6b and rebuilt the FEATURED
//!   union ELF with the recorded RUSTFLAGS recipe --
//!   147 PT_LOAD pages (121+15+11) + 16 stack + DDENV =
//!   demand 164 > the committed band 3888..4051 (163
//!   slots). The staging belt would deny page 164. Both
//!   adjacent prov entries claim identical numbers
//!   (146 PT_LOAD = 120+15+11, demand 163): w25-chroot-
//!   pivot measured its union at 9e1be955a (this review
//!   re-measured: 45984de9..af 146 pages), the fanotify
//!   lane measured its own tip 6482d3c9d (re-measured:
//!   ae859076..76 146 pages -- the w25fn arm set happens
//!   to be byte-size-equivalent to w25ch's), and the true
//!   union was never measured because the merged tree
//!   cannot compile. F-W25SD-REV-1 / F-W25V6-REV-1 class.
//!   FIXED: `limit: 4052` (3888..4052 = 164 slots, inside
//!   fence headroom ..4096) and the prov chain records the
//!   real union numbers.
//!
//! - `defect_M_w25fn_rev3_census_all_label` (M,
//!   integrator-owned, latent behind F-1): the census
//!   print block lost `print(" all=");` and the closing
//!   `print("\n");` -- the merged tree keeps
//!   `print_u64(w25fn_ega);` then jumps straight to
//!   `print_u64(w25fn_all);` with no label and no newline.
//!   With F-1 healed the census emits `ega=11` (the
//!   all=1 count glued into the ega field), the `all=`
//!   field is absent, and `[vmm_smoke] w18 done:` glues
//!   onto the same line -- the TRACK-U census-shape claim
//!   `ega=1 all=1` is falsified and the w18 census line
//!   corrupts. FIXED: the P2 emission sequence restored
//!   (` all=` label before the value, newline after).
//!
//! Green pins: the lane's own claims all re-derive TRUE --
//! the finding set is merge-resolution union loss, not
//! lane-authored error.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fanotify.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fanotify-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fanotify-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fanotify-initramfs.sh";
    const FRAGMENT: &str = "tools/linux-guest/linux.fragment";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FANOTIFY.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-fanotify.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_fanotify.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FANOTIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fanotify.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-fanotify/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-fanotify/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-fanotify/evidence-slices.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-fanotify/suite-comm.txt";

    /// The merge under review (wave1/integration tip at
    /// branch cut).
    const MERGE: &str = "d55eb9a6b";
    /// The lane-side parent (feat/w25-fanotify tip).
    const LANE: &str = "6482d3c9d";
    /// The integration-side parent (the w25-chroot-pivot
    /// merge).
    const PARENT: &str = "9e1be955a";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's
    /// own numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// Lines between `# head-only` and `# base-only`
    /// markers in a suite-comm diff file.
    fn headonly(comm: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut inside = false;
        for l in comm.lines() {
            if l.starts_with("# head-only") {
                inside = true;
                continue;
            }
            if l.starts_with("# base-only") {
                break;
            }
            if inside && !l.trim().is_empty() {
                out.push(l.trim().to_string());
            }
        }
        out
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(path))
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git <args>` at the repo root -> stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> u64 {
        let base = line_idx(loader, "base: 3840");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .and_then(|n| n.trim().parse::<u64>().ok())
            })
            .next()
            .expect("no limit row after base: 3840")
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// 1-based line number of `needle` in `src`.
    fn find_line(src: &str, needle: &str) -> usize {
        src.match_indices(needle)
            .next()
            .map(|(b, _)| src[..b].bytes().filter(|c| *c == b'\n').count() + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// teardown tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(
            sha256_of(LOG),
            "7281a57c688a8c77e9ad06a363ea7dd3c66664642f110c6150b4c5c6cc0e07f8"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 111_201, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 111_201),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=7281a57c688a8c77e9ad06a363ea7dd3c66664642f110c6150b4c5c6cc0e07f8",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "timeout_s=700",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
    }

    /// The x86_64 uapi map in the lane-local door: nr
    /// 300/301, AT_FDCWD, the init/mark flag sets, the
    /// watch mask 0x1b, the packed 24-byte metadata layout,
    /// errnos.
    #[test]
    fn uapi_nrs_and_metadata_layout() {
        let uart = read_anchor(UART_H);
        for needle in [
            "define W25_SYS_fanotify_init 300",
            "define W25_SYS_fanotify_mark 301",
            "define W25_AT_FDCWD (-100)",
            "define W25_FAN_CLASS_NOTIF     0x00000000",
            "define W25_FAN_NONBLOCK        0x00000002",
            "define W25_FAN_CLASS_CONTENT   0x00000004",
            "define W25_FAN_UNLIMITED_QUEUE 0x00000010",
            "define W25_FAN_MARK_ADD         0x00000001",
            "define W25_FAN_MARK_REMOVE      0x00000002",
            "define W25_FAN_MARK_MOUNT       0x00000010",
            "define W25_FAN_MARK_IGNORED_MASK 0x00000020",
            "define W25_FAN_MARK_FILESYSTEM  0x00000100",
            "define W25_FAN_ACCESS        0x00000001",
            "define W25_FAN_MODIFY        0x00000002",
            "define W25_FAN_CLOSE_WRITE   0x00000008",
            "define W25_FAN_CLOSE_NOWRITE 0x00000010",
            "define W25_FANOTIFY_METADATA_VERSION 3",
            "define W25_FANOTIFY_METADATA_LEN     24",
            "define W25_EAGAIN 11",
            "define W25_ENOENT 2",
            "define W25_EINVAL 22",
            "W25_FAN_ACCESS | W25_FAN_MODIFY | W25_FAN_CLOSE",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The packed record layout field-for-field vs uapi
        // fanotify_event_metadata: u32 event_len; u8 vers;
        // u8 reserved; u16 metadata_len; u64 mask; s32 fd;
        // s32 pid = 24 bytes.
        let meta = line_idx(&uart, "struct w25_fanotify_metadata {");
        let body: String = uart.lines().skip(meta).take(9).collect();
        for f in [
            "unsigned int event_len",
            "unsigned char vers",
            "unsigned char reserved",
            "unsigned short metadata_len",
            "unsigned long mask",
            "int fd",
            "int pid",
        ] {
            assert!(body.contains(f), "metadata record missing {f}");
        }
    }

    /// The fsnotify merge claim: same-mark posts coalesce
    /// to ONE record -- 0x0a (MODIFY|CLOSE_WRITE) on
    /// write+close, 0x11 (ACCESS|CLOSE_NOWRITE) on
    /// read+close. Arithmetic re-derived from the uart
    /// constants, the delivered records re-read from the
    /// carrier.
    #[test]
    fn fsnotify_merge_masks_and_records() {
        // Mask arithmetic: 0x02|0x08 = 0x0a; 0x01|0x10 = 0x11.
        assert_eq!(0x02 | 0x08, 0x0a);
        assert_eq!(0x01 | 0x10, 0x11);
        let log = read_anchor(LOG);
        assert!(line_at(&log, 55_785)
            .contains("w25fn wr n=1 m1=0000000a m2=00000000 el=24 v=3 ml=24 fd=4 pid=1 ok=1"));
        assert!(line_at(&log, 58_366)
            .contains("w25fn rd n=1 m1=00000011 m2=00000000 el=24 v=3 ml=24 fd=5 pid=1 ok=1"));
    }

    /// Every counted `w25fn` mark verbatim at the carrier's
    /// own line numbers; wire order init<fni<eno<fil<inv<
    /// mrk<wr<rd<ign<rmv<unq<ega<all<census is causal on
    /// the single-process persona.
    #[test]
    fn marks_verbatim_at_offsets_and_wire_order() {
        let log = read_anchor(LOG);
        let cases: [(usize, &str); 14] = [
            (46_651, "w25fn init pid=1 ppid=0"),
            (47_812, "w25fn fni fd=3 ok=1"),
            (48_994, "w25fn eno rc=-2 ok=1"),
            (50_437, "w25fn fil fd=4 wr=1 cl=0 ok=1"),
            (51_673, "w25fn inv rc=-22 ok=1"),
            (53_235, "w25fn mrk rc=0 mask=0000001b ok=1"),
            (55_785, "w25fn wr n=1"),
            (58_366, "w25fn rd n=1"),
            (60_003, "w25fn ign rc=0 n=1 m1=00000010 ok=1"),
            (61_349, "w25fn rmv rc=0 rd=-11 ok=1"),
            (62_510, "w25fn unq fd=7 ok=1"),
            (63_716, "w25fn ega rc=-11 ok=1"),
            (66_579, "w25fn all fni=1 eno=1 fil=1 inv=1 mrk=1 wr=1 rd=1 ign=1 rmv=1 unq=1 ega=1 ok=1"),
            (111_194, "[vmm_smoke] w25fn done: init=1 fni=1 eno=1 fil=1 inv=1 mrk=1 wr=1 rd=1 ign=1 rmv=1 unq=1 ega=1 all=1"),
        ];
        let mut prev = 0usize;
        for (n, needle) in cases {
            assert!(
                line_at(&log, n).contains(needle),
                "carrier :{n} missing {needle}"
            );
            assert!(n > prev, "wire order broken at :{n}");
            prev = n;
        }
        // One mark per stage (single-wire, no duplicates).
        for stage in [
            "w25fn init ",
            "w25fn fni ",
            "w25fn eno ",
            "w25fn fil ",
            "w25fn inv ",
            "w25fn mrk ",
            "w25fn wr ",
            "w25fn rd ",
            "w25fn ign ",
            "w25fn rmv ",
            "w25fn unq ",
            "w25fn ega ",
            "w25fn all ",
        ] {
            assert_eq!(
                log.matches(stage).count(),
                1,
                "stage mark not unique: {stage}"
            );
        }
        // Zero reachable `w25fn fail` on the wire.
        assert_eq!(log.matches("w25fn fail").count(), 0);
        // The disclosed hush marks: echo-off carried the
        // eaten-byte artifact (ver1idian), mounts clean,
        // cnt correctly absent (NOTIF never refused, so the
        // CONTENT fallback never ran).
        assert!(line_at(&log, 44_382).contains("ver1idian-ldd guest: w25fz echo-off rc=0"));
        assert!(line_at(&log, 45_371).contains("w25fz mounts=0"));
        assert_eq!(log.matches("w25fz cnt").count(), 0);
    }

    /// Emit-after-check discipline: every counted
    /// `w25fn <stage>` emission follows its rc computation;
    /// the three `fn_fail` sites sit inside real-failure
    /// branches (fni-fallback, fil, mrk); the `fail ` token
    /// between prefix and stage can never alias a counted
    /// needle.
    #[test]
    fn emit_after_check_and_fail_paths() {
        let init = read_anchor(INIT_C);
        // Three fail sites total, all behind error branches.
        assert_eq!(init.matches("fn_fail(&ln").count(), 3);
        for stage in [
            "w25fn fni fd=",
            "w25fn eno rc=",
            "w25fn fil fd=",
            "w25fn inv rc=",
            "w25fn mrk rc=",
            "w25fn ega rc=",
            "w25fn all ",
        ] {
            let emit = find_line(&init, stage);
            // The stage's own rc/ok computation precedes the
            // emission line.
            let ctx: String = init
                .lines()
                .take(emit)
                .skip(emit.saturating_sub(9))
                .collect();
            assert!(
                ctx.contains("_ok =") || ctx.contains(" ok =") || ctx.contains("ok="),
                "emission for {stage} not after its check"
            );
        }
        // `w25fn fail <stage>` can never contain a counted
        // `w25fn <stage> ` needle: 'fail' sits between the
        // prefix and the stage.
        for fail in ["w25fn fail fni", "w25fn fail fil", "w25fn fail mrk"] {
            for stage in ["w25fn fni ", "w25fn fil ", "w25fn mrk "] {
                assert!(!fail.contains(stage));
            }
        }
    }

    /// IGNORED_MASK suppression and REMOVE/-EAGAIN
    /// semantics: the code path and the carrier verdicts.
    #[test]
    fn ignored_mask_and_remove_semantics() {
        let init = read_anchor(INIT_C);
        // ADD|IGNORED_MASK ACCESS on the mark, then a
        // read+close: only the un-ignored CLOSE_NOWRITE
        // reaches the queue.
        assert!(init.contains("W25_FAN_MARK_IGNORED_MASK"));
        let ign = find_line(&init, "W25_FAN_MARK_IGNORED_MASK");
        let ctx: String = init.lines().skip(ign - 1).take(13).collect();
        assert!(
            ctx.contains("W25_FAN_ACCESS"),
            "ignored-mask leg not ACCESS"
        );
        // REMOVE then write+close queues nothing: the bare
        // read answers -EAGAIN.
        assert!(init.contains("W25_FAN_MARK_REMOVE"));
        let rmv = find_line(&init, "W25_FAN_MARK_REMOVE");
        assert!(rmv > ign, "REMOVE leg must follow the ignored-mark leg");
        let ctx2: String = init.lines().skip(rmv - 1).take(12).collect();
        assert!(ctx2.contains("W25_EAGAIN"), "remove leg not EAGAIN-checked");
        let log = read_anchor(LOG);
        assert!(line_at(&log, 60_003).contains("m1=00000010"));
        assert!(line_at(&log, 61_349).contains("rd=-11"));
    }

    /// The kernel-config delta is minimal and disclosed:
    /// `CONFIG_FANOTIFY=y` appended at the fragment tail
    /// (the w19-rng-bind CONFIG_HW_RANDOM precedent at the
    /// same file), FANOTIFY_ACCESS_PERMISSIONS stays unset
    /// so the CLASS_CONTENT -EINVAL bound holds; the first
    /// carrier's -ENOSYS refusal is disclosed verbatim.
    #[test]
    fn fragment_delta_minimal_and_disclosed() {
        let frag = read_anchor(FRAGMENT);
        assert!(frag.contains("CONFIG_FANOTIFY=y"));
        assert!(!frag.contains("CONFIG_FANOTIFY_ACCESS_PERMISSIONS=y"));
        // The delta vs the pre-merge parent is exactly the
        // appended tail block.
        let base = git_out(&["show", &format!("{PARENT}:{FRAGMENT}")]);
        assert!(!base.contains("CONFIG_FANOTIFY=y"));
        let diff = git_out(&["diff", PARENT, MERGE, "--", FRAGMENT]);
        let added: Vec<&str> = diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .collect();
        assert!(
            added.iter().any(|l| l.trim() == "+CONFIG_FANOTIFY=y"),
            "fragment delta does not add CONFIG_FANOTIFY=y"
        );
        assert!(
            added.iter().all(|l| {
                let t = l.trim_start_matches('+').trim_start();
                t.is_empty() || t.starts_with('#') || l.trim() == "+CONFIG_FANOTIFY=y"
            }),
            "fragment delta touches more than the fanotify tail"
        );
        // Disclosures on every surface.
        for path in [LANE_DOC, LANE_SIDECAR, TRACKER] {
            let text = read_anchor(path);
            assert!(
                text.contains("CONFIG_FANOTIFY"),
                "{path} missing the config disclosure"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("fd=-38"),
            "ENOSYS first-run honesty missing"
        );
    }

    /// Persona + packer: deterministic repack reproduces
    /// the recorded sha256s (rebuilt by this review);
    /// packer is standalone -nostdlib + newc cpio, no
    /// disk.img.
    #[test]
    fn persona_repack_reproducible() {
        let pack = read_anchor(PACK_SH);
        for needle in ["-nostdlib", "newc", "dev/console", "dev/ttyS0", "sha256sum"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
        assert!(
            pack.contains("No disk.img member"),
            "pack.sh disk.img disclosure missing"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in [
            "e4f3db100bdc3b8de343dfe57a31a6b11a41d0bce0c0881f00bb08b3e0f74187",
            "ffb8dbfcfd7672d9a318cd4952543ff8a72eee473a1576bc83742ef7a01ecae1",
        ] {
            assert!(
                sidecar.contains(needle),
                "sidecar missing recorded sha {needle}"
            );
        }
    }

    /// Merge scope: the merge touches no frozen bytes --
    /// zero kernel/src, shared/, libveridian/; init only at
    /// loader.rs.
    #[test]
    fn scope_zero_frozen_bytes() {
        let names = git_out(&["diff", "--name-only", &format!("{MERGE}^1"), MERGE]);
        for f in names.lines() {
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/"),
                "frozen byte touched by merge: {f}"
            );
            if f.starts_with("init/") {
                assert_eq!(f, LOADER_RS, "init touched outside loader.rs: {f}");
            }
        }
        assert!(names.contains(INIT_C));
        assert!(names.contains(IMPL_PIN));
        assert!(names.contains(LEG_RS));
    }

    /// The impl lane's own bookkeeping admits verify:
    /// sorted MODS seat (exit_freeze < fanotify <
    /// fcntl_lock), sorted ROWS seat (exit-freeze-rev <
    /// fanotify < fcntl-lock), END decl appended after the
    /// chroot-pivot decl (chronological), TRACK-U row
    /// present, .gitignore pair, sidecar + doc + pin exist,
    /// loader arm cell 5_260 live-counts.
    #[test]
    fn impl_bookkeeping_verified() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_w25_exit_freeze\"") < pos("\"r_w25_fanotify\"")
                && pos("\"r_w25_fanotify\"") < pos("\"r_w25_fcntl_lock\""),
            "impl MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-exit-freeze-rev |\"") < pos("\"| w25-fanotify |\"")
                && pos("\"| w25-fanotify |\"") < pos("\"| w25-fcntl-lock |\""),
            "impl ROWS admit not sorted"
        );
        assert!(
            pos("pub mod r_w25_chroot_pivot;") < pos("pub mod r_w25_fanotify;"),
            "END decl not chronological"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fanotify |"));
        assert!(
            tracker.contains("7281a57c688a8c77e9ad06a363ea7dd3c66664642f110c6150b4c5c6cc0e07f8")
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-fanotify/**/*.log",
            "!kernel/logs/w25-fanotify/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, INIT_C, UART_H, PACK_SH] {
            assert!(anchor_path(p).exists(), "missing {p}");
        }
        // The 5_260 loader arm cell is a live recount.
        let loader = read_anchor(LOADER_RS);
        assert_eq!(loader.lines().count(), crate::pins::INIT_LOADER_RS_LOC, "loader arm cell stale"); /* heal (w25-heal-mechanical, AMBIENT_RED L1351): 5260->5_486 -- loader census arm superseded by the live recount 5486 */
        // Eight impl tests exist.
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(pin.matches("#[test]").count(), 8);
    }

    /// The loader prov chain carries BOTH the
    /// w25-chroot-pivot and w25-fanotify re-aim entries and
    /// the live `limit: 4051` -- the entries' identical
    /// 146/163 numbers are F-2's root cause (each measured
    /// a single-lane union; the true merged union was never
    /// measured).
    #[test]
    fn prov_chain_union_entries_present() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "Re-aim (w25-chroot-pivot, FEATURED re-measure)",
            "Re-aim (w25-fanotify, FEATURED re-measure)",
            "146 PT_LOAD pages (120+15+11) = demand 163",
            "agent.ld-linked",
        ] {
            assert!(loader.contains(needle), "loader prov missing {needle}");
        }
        assert_eq!(live_stage_span_limit(&loader), 4_096); /* heal (w25-heal-mechanical, AMBIENT_RED L1352): 4055->4_096 -- armed literal superseded by the live 3840..4096 repartition */
    }

    // --- B. defect_* pins: assert the FIXED states. All
    //        three findings are union-loss in the merge
    //        resolution and stay expected-red until the
    //        integrator heal lands.

    /// F-W25FN-REV-1 (C, integrator-owned): the merge
    /// resolution dropped all 26 `}` closers on the w25fn
    /// counting arms -- at both sites (the THR-line arm
    /// and the tail-flush mirror) thirteen `if` blocks sit
    /// nested WITHOUT their closers, and `cargo check -p
    /// vmm_smoke` on the committed tip fails "this file
    /// contains an unclosed delimiter". P2 carried each
    /// arm properly closed; the union produced neither.
    /// As committed the leg cannot build. FIXED: every
    /// `w25fn_<stage> += 1;` statement followed by its own
    /// `}` closer at both arm sites.
    #[test]
    fn defect_C_w25fn_rev1_union_arm_closers() {
        let leg = read_anchor(LEG_RS);
        let lines: Vec<&str> = leg.lines().collect();
        let stages = [
            "w25fn_ini",
            "w25fn_fni",
            "w25fn_eno",
            "w25fn_fil",
            "w25fn_inv",
            "w25fn_mrk",
            "w25fn_wr",
            "w25fn_rd",
            "w25fn_ign",
            "w25fn_rmv",
            "w25fn_unq",
            "w25fn_ega",
            "w25fn_all",
        ];
        let mut closed = 0usize;
        for (i, l) in lines.iter().enumerate() {
            if stages.iter().any(|s| l.contains(&format!("{s} += 1;"))) {
                let next = lines[i + 1].trim();
                assert_eq!(
                    next,
                    "}",
                    "w25fn arm at linux_leg.rs:{} is not closed \
                     (next line is `{next}`) -- union-loss F-1: \
                     the merge dropped the arm closers",
                    i + 1
                );
                closed += 1;
            }
        }
        // Both arm sites x thirteen stages closed.
        assert_eq!(closed, 26, "expected 26 closed w25fn arms");
    }

    /// F-W25FN-REV-2 (C, integrator-owned): the committed
    /// band `base: 3840, limit: 4051` is 163 slots but the
    /// healed merged-tip FEATURED union ELF re-measured by
    /// this review (agent.ld-linked, `--features
    /// w22-virtio-console`, readelf page-span arithmetic)
    /// is 147 PT_LOAD pages (121+15+11) + 16 stack + DDENV
    /// = demand 164 -- under-provisioned by 1. The
    /// F-W25V6-REV-1 / F-W25SD-REV-1 class. FIXED:
    /// `limit: >= 4052` and the prov chain names the real
    /// union numbers.
    #[test]
    fn defect_C_w25fn_rev2_stage_span_band() {
        let loader = read_anchor(LOADER_RS);
        let limit = live_stage_span_limit(&loader);
        assert!(
            limit >= 4052,
            "stage_span band still under-covers the merged union \
             demand 164 (limit {limit} gives {} slots)",
            limit - 3888
        );
        // Prov entries are append-only: FIXED means a later
        // re-aim entry records the real union numbers.
        assert!(
            loader.contains("147 PT_LOAD") && loader.contains("demand 164"),
            "the merged-tip union numbers (147 PT_LOAD = demand 164) \
             remain unrecorded in the stage_span provenance chain"
        );
    }

    /// F-W25FN-REV-3 (M, integrator-owned, latent behind
    /// F-1): the census print lost `print(" all=");` and
    /// the closing `print("\n");` -- as merged the done
    /// line would emit `ega=11` (all glued in), no `all=`
    /// field, no newline, then `[vmm_smoke] w18 done:`
    /// glued onto it. FIXED: the P2 emission sequence
    /// restored.
    #[test]
    fn defect_m_w25fn_rev3_census_all_label() {
        let leg = read_anchor(LEG_RS);
        let census = line_idx(&leg, "w25fn done: init=");
        let window: String = leg.lines().skip(census).take(40).collect();
        assert!(
            window.contains("print(\" all=\");") && window.contains("print(\"\\n\");"),
            "census print missing the ` all=` label or the closing \
             newline -- union-loss F-3"
        );
        // The label precedes its value; the newline follows it.
        let lab = window.find("print(\" all=\");").unwrap_or(usize::MAX);
        let val = window.find("print_u64(w25fn_all);").unwrap_or(usize::MAX);
        let nl = window.find("print(\"\\n\");").unwrap_or(usize::MAX);
        assert!(
            lab < val && val < nl,
            "census all-label/value/newline order broken"
        );
    }

    // --- C. this lane's own records + bookkeeping.

    /// The review's own admits: TRACK-U `|
    /// w25-fanotify-rev |` END row, MODS sorted seat
    /// (r_rev_w25_exit_freeze < r_rev_w25_fanotify <
    /// r_rev_w25_fcntl_lock), ROWS pair-adjacent after the
    /// impl row, END decl appended, .gitignore pair,
    /// review doc + evidence + sidecar present, US-ASCII
    /// authored files.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_exit_freeze\"") < pos("\"r_rev_w25_fanotify\"")
                && pos("\"r_rev_w25_fanotify\"") < pos("\"r_rev_w25_fcntl_lock\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-fanotify |\"") < pos("\"| w25-fanotify-rev |\"")
                && pos("\"| w25-fanotify-rev |\"") < pos("\"| w25-fcntl-lock |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_fanotify;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fanotify-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-fanotify/**/*.log",
            "!kernel/logs/rev-w25-fanotify/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [REVIEW_DOC, SIDECAR, EVIDENCE, SELF_RS] {
            assert!(anchor_path(p).exists(), "missing {p}");
        }
        for p in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert_ascii(p);
        }
    }

    /// The review doc and sidecar exist and carry the
    /// verdict and the three finding ids.
    #[test]
    fn review_doc_holds_verdict() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25FN-REV-1",
            "F-W25FN-REV-2",
            "F-W25FN-REV-3",
            "d55eb9a6b",
            "unclosed delimiter",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-fanotify"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds
    /// are this review's three defect pins plus the
    /// ambient committed-delta scope/record family
    /// (n-AM24-5 class -- corr_scope_* / audit
    /// defect-states pins that go red on the next lane's
    /// arrival by design; the healing pass is the
    /// successor's). Zero base-only (nothing healed), and
    /// none of the impl's own pins appear in the FAILED
    /// set.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_fanotify::tests::defect_")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope"),
                "unclassified head-only red: {name}"
            );
        }
        assert!(
            head.iter().any(|n| n.contains("defect_C_w25fn_rev1"))
                && head.iter().any(|n| n.contains("defect_C_w25fn_rev2"))
                && head.iter().any(|n| n.contains("defect_m_w25fn_rev3")),
            "this review's defect pins missing from the head-only set"
        );
        assert!(
            !head.iter().any(|n| n.contains("r_w25_fanotify")),
            "impl pin unexpectedly red"
        );
        // Zero base-only (nothing healed on head).
        let base: Vec<&str> = comm
            .lines()
            .skip_while(|l| !l.starts_with("# base-only"))
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .collect();
        assert!(base.is_empty(), "base-only reds present: {base:?}");
    }
}
