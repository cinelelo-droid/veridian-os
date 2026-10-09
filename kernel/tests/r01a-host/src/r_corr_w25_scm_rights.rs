//! CORRECTIVE leg -- lane `corr-w25-scm-rights` closing the
//! three findings of the hostile review `rev-w25-scm-rights`
//! (verdict REVISE -- 0C/0M/0m/3nn, report
//! `docs/tracku/reviews/w25-scm-rights.md`; this lane
//! branched off `origin/wave1/integration` tip `91283b8ca`
//! -- the tip carrying this review's own merge `91283b8ca`,
//! itself merging `d4acb3a8b`). All three findings are
//! record-honesty nits on the impl sidecar
//! `kernel/logs/solo-integration/w25-scm-rights.cmd.txt`;
//! the `defect_*_w25sr_rev*` pins in the frozen
//! `kernel/tests/r01a-host/src/r_rev_w25_scm_rights.rs`
//! assert the corrected states and this module re-derives
//! the healed states host-side: the verbatim pack re-run is
//! re-executed (init + cpio sha256 measured off the emitted
//! artifacts), the host-kernel 2-cmsg coalescing probe is
//! re-compiled and re-run (the real kernel's received
//! msg_controllen), and the frozen carrier's `w25rtc done:`
//! line is re-parsed. Zero edits to the review pin file, the
//! impl pin, and every production surface (kernel/src,
//! shared, libveridian, vmm_smoke, init, pm, tools); the
//! review doc's findings stand verbatim (an append-only
//! `## Corrective addendum (corr-w25-scm-rights)` section
//! closes the report).
//!
//! Findings + closures:
//!  F-W25SR-REV-1 (nn) -- the sidecar's recorded `init ELF
//!      sha256 d2cded30...` was a stale needle off a
//!      pre-final persona build. CLOSED: the sidecar records
//!      the verbatim pack-emitted init sha256
//!      `40d9870703b81b58bdd4680fdb3e4cd6cda07f7fca914ccb03bd78d8c32275c0`
//!      (the recorded cpio sha `1c300c3e...` reproduces
//!      byte-exact, proving the toolchain) and discloses the
//!      stale value verbatim.
//!  F-W25SR-REV-2 (nn) -- the sidecar's nxh read-out claimed
//!      a 40-byte `cl` receipt (`CMSG_SPACE(8)`) the mark does
//!      not carry and the ABI does not produce. CLOSED: the
//!      read-out records ncm=1 with no cl field and the
//!      received msg_controllen 24 = CMSG_LEN(8), the
//!      host-kernel probe's verbatim measure.
//!  F-W25SR-REV-3 (nn) -- the sidecar's foreign-census sweep
//!      claimed every `w25**` counter 0 while `w25rtc`'s
//!      device-ambient counters were nonzero and
//!      undisclosed. CLOSED: the sweep names w25rtc's
//!      ambient counters (`idx=32 drd=30 dwr=2 uip=6`)
//!      verbatim alongside the disclosed w25mf sentinels.
//!
//! Corr doc `docs/tracku/CORR_W25_SCM_RIGHTS.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-scm-rights.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-scm-rights/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_scm_rights.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_scm_rights.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_scm_rights.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-scm-rights.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SCM_RIGHTS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-scm-rights.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-scm-rights.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SCM_RIGHTS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-scm-rights-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-scm-rights-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-scm-rights-initramfs.sh";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-scm-rights/pack-rerun.txt";
    const HOST_PROBE: &str = "kernel/logs/rev-w25-scm-rights/host-probe.txt";
    const DIFF: &str = "kernel/logs/corr-w25-scm-rights/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-scm-rights/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-scm-rights/head-failed.txt";
    const MARK: &str = "corr-w25-scm-rights";

    /// The verbatim pack re-run's emitted init sha256 (the
    /// corrected record) -- also re-measured in-pin.
    const MEASURED_INIT_SHA: &str =
        "40d9870703b81b58bdd4680fdb3e4cd6cda07f7fca914ccb03bd78d8c32275c0";
    /// The stale needle the sidecar previously recorded (kept
    /// as a disclosed correction note).
    const STALE_INIT_SHA: &str = "d2cded303070ddeb9ccadf5260027ce110ecd7e4a23f8ffb9628fdca9efbb13d";
    /// The recorded cpio sha256 the pack re-run reproduces
    /// byte-exact.
    const RECORDED_CPIO_SHA: &str =
        "1c300c3e3a492855d7992b6338d48b4247ecc439422629f1ac0e7f06db36b3d2";

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Parse `key=value` (signed) from a census line.
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`91283b8ca`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `336d76130`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "52ea7fe8ae31776f0ebd23859b78fa538236ee63";
    fn merge_base() -> String {
        "91283b8cadddd8fd8d8ff9a7d5a88c8242e01e89".to_string()
    }
    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// sha256 of a file on disk (byte-exact, via sha256sum).
    fn file_sha256(path: &std::path::Path) -> String {
        let out = Command::new("sha256sum")
            .arg(path)
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// First 64-hex token after `anchor` in `text`.
    fn sha_after<'a>(text: &'a str, anchor: &str) -> &'a str {
        text.split(anchor)
            .nth(1)
            .and_then(|s| {
                s.split_whitespace()
                    .find(|t| t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit()))
            })
            .expect("64-hex token missing after anchor")
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The lane's own pack invocation re-run on this tree:
    /// emits `target/corr-w25-scm-rights-host/initramfs.cpio`
    /// (with the compiled init at
    /// `target/w25-scm-rights-initramfs/init`) and returns
    /// (init sha256, cpio sha256). The pack script is
    /// deterministic -- fixed inos + mtime 0.
    fn pack_rerun() -> &'static (String, String) {
        static OUT: OnceLock<(String, String)> = OnceLock::new();
        OUT.get_or_init(|| {
            let dir = repo_root().join("target/corr-w25-scm-rights-host");
            std::fs::create_dir_all(&dir).expect("host out dir");
            let cpio = dir.join("initramfs.cpio");
            let run = Command::new("bash")
                .arg(repo_root().join(PACK_SH))
                .arg(&cpio)
                .current_dir(repo_root())
                .output()
                .expect("pack script runs");
            assert!(
                run.status.success(),
                "pack re-run failed: {}",
                String::from_utf8_lossy(&run.stderr)
            );
            let init = repo_root().join("target/w25-scm-rights-initramfs/init");
            (file_sha256(&init), file_sha256(&cpio))
        })
    }

    /// The host-kernel coalescing probe re-compiled and
    /// re-run on this box: one sendmsg carrying TWO
    /// consecutive 1-fd SCM_RIGHTS cmsgs, then one recvmsg
    /// reporting msg_controllen + the received cmsg count +
    /// the first cmsg's cmsg_len. Mirrors the review's
    /// host-probe.txt source shape.
    fn host_probe() -> &'static String {
        static OUT: OnceLock<String> = OnceLock::new();
        OUT.get_or_init(|| {
            let dir = repo_root().join("target/corr-w25-scm-rights-host");
            std::fs::create_dir_all(&dir).expect("host out dir");
            let src = dir.join("probe.c");
            let bin = dir.join("probe");
            std::fs::write(
                &src,
                r#"
#include <sys/socket.h>
#include <sys/types.h>
#include <sys/uio.h>
#include <unistd.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>

int main(void) {
    int sv[2];
    if (socketpair(AF_UNIX, SOCK_DGRAM, 0, sv) != 0) return 2;
    int f1 = open("/dev/null", O_WRONLY);
    int f2 = open("/proc/sys/kernel/ostype", O_RDONLY);
    if (f1 < 0 || f2 < 0) return 3;
    char buf = 'x';
    struct iovec iov = { &buf, 1 };
    char ctl[128];
    memset(ctl, 0, sizeof(ctl));
    struct msghdr m;
    memset(&m, 0, sizeof(m));
    m.msg_iov = &iov; m.msg_iovlen = 1;
    m.msg_control = ctl; m.msg_controllen = 2 * CMSG_SPACE(4);
    struct cmsghdr *c1 = CMSG_FIRSTHDR(&m);
    c1->cmsg_level = SOL_SOCKET; c1->cmsg_type = SCM_RIGHTS;
    c1->cmsg_len = CMSG_LEN(4); memcpy(CMSG_DATA(c1), &f1, 4);
    struct cmsghdr *c2 = CMSG_NXTHDR(&m, c1);
    c2->cmsg_level = SOL_SOCKET; c2->cmsg_type = SCM_RIGHTS;
    c2->cmsg_len = CMSG_LEN(4); memcpy(CMSG_DATA(c2), &f2, 4);
    int s = (int)sendmsg(sv[0], &m, 0);
    char rb = 0;
    struct iovec riov = { &rb, 1 };
    char rcbuf[256];
    struct msghdr rm;
    memset(&rm, 0, sizeof(rm));
    rm.msg_iov = &riov; rm.msg_iovlen = 1;
    rm.msg_control = rcbuf; rm.msg_controllen = sizeof(rcbuf);
    int r = (int)recvmsg(sv[1], &rm, 0);
    int n = 0;
    long first_len = 0;
    struct cmsghdr *c;
    for (c = CMSG_FIRSTHDR(&rm); c; c = CMSG_NXTHDR(&rm, c)) {
        if (n == 0) first_len = (long)c->cmsg_len;
        n++;
    }
    printf("send=%d recv=%d controllen=%d SPACE4=%d SPACE8=%d LEN8=%d\n",
           s, r, (int)rm.msg_controllen, (int)CMSG_SPACE(4),
           (int)CMSG_SPACE(8), (int)CMSG_LEN(8));
    printf("cmsg0len=%ld ncmsgs=%d flags=%d\n",
           first_len, n, (int)rm.msg_flags);
    return 0;
}
"#,
            )
            .expect("probe.c write");
            let build = Command::new("gcc")
                .args(["-O2", "-o"])
                .arg(&bin)
                .arg(&src)
                .current_dir(repo_root())
                .output()
                .expect("gcc runs");
            assert!(
                build.status.success(),
                "probe build failed: {}",
                String::from_utf8_lossy(&build.stderr)
            );
            let run = Command::new(&bin)
                .current_dir(repo_root())
                .output()
                .expect("probe runs");
            assert!(run.status.success(), "probe exited nonzero");
            String::from_utf8(run.stdout).expect("probe stdout utf8")
        })
    }

    // === F-W25SR-REV-1 (nn): the sidecar records the
    //        verbatim pack-emitted init sha256.

    /// The lane's own pack invocation is re-run on this
    /// tree: the emitted init hashes to `40d98707...` and
    /// the emitted cpio reproduces the recorded
    /// `1c300c3e...` byte-exact -- the toolchain + sources
    /// are the lane's own, so `40d98707...` is provably the
    /// packed artifact's init. The sidecar now records the
    /// emitted sha (first 64-hex token after `init ELF
    /// sha256`) and keeps the stale `d2cded30...` needle
    /// verbatim inside the correction note; the review's
    /// own pack-rerun.txt measurement agrees.
    #[test]
    fn corr_rev1_init_sha_verbatim() {
        let (init_sha, cpio_sha) = pack_rerun();
        assert_eq!(init_sha, MEASURED_INIT_SHA, "emitted init sha moved");
        assert_eq!(cpio_sha, RECORDED_CPIO_SHA, "emitted cpio not byte-exact");
        // The review's recorded re-run measured the same sha.
        let rerun = read_anchor(PACK_RERUN);
        assert_eq!(
            sha_after(&rerun, "init sha256"),
            MEASURED_INIT_SHA,
            "review pack-rerun measure moved"
        );
        // The sidecar's recorded init sha IS the emitted sha.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert_eq!(
            sha_after(&sidecar, "init ELF sha256"),
            init_sha.as_str(),
            "sidecar does not record the emitted init sha"
        );
        // The stale needle survives only as the disclosed
        // prior record.
        assert!(
            sidecar.contains(STALE_INIT_SHA),
            "the stale record is not disclosed verbatim"
        );
        assert!(
            sidecar.contains("stale needle"),
            "the correction note does not name the staleness"
        );
    }

    // === F-W25SR-REV-2 (nn): the nxh read-out records the
    //        true coalesced receipt.

    /// The `w25sr nxh` mark on the frozen carrier carries
    /// `snt=2 ncm=1` and no `cl` field at all; the persona
    /// door header declares `W25_CMSG_SPACE8 24`; and the
    /// host-kernel probe re-run on this box measures the
    /// received `msg_controllen` at 24 with ONE coalesced
    /// cmsg (cmsg_len 24 = CMSG_LEN(8)) -- there is no
    /// 40-byte control receipt anywhere in the chain. The
    /// sidecar's read-out now records exactly that.
    #[test]
    fn corr_rev2_nxh_controllen_honest() {
        // The frozen mark is the wire truth: two cmsgs
        // sent, one coalesced received, no cl field.
        let log = read_anchor(LOG);
        let nxh = log
            .lines()
            .find(|l| l.contains("w25sr nxh "))
            .expect("nxh mark missing");
        assert!(nxh.contains("snt=2") && nxh.contains("ncm=1"));
        assert!(!nxh.contains(" cl="), "nxh mark carries a cl field");
        // The persona ABI declares SPACE8 = LEN8 = 24.
        let hdr = read_anchor(UART_H);
        for name in ["W25_CMSG_SPACE8", "W25_CMSG_LEN8"] {
            let line = hdr
                .lines()
                .find(|l| l.starts_with(&format!("#define {name}")))
                .unwrap_or_else(|| panic!("{name} missing"));
            assert_eq!(
                line.split_whitespace().nth(2),
                Some("24"),
                "{name} moved: {line}"
            );
        }
        // The review's recorded host probe measured 24.
        let recorded = read_anchor(HOST_PROBE);
        assert!(recorded.contains("controllen=24"));
        assert!(recorded.contains("ncmsgs=1"));
        // Re-compiled + re-run on this box: the real kernel
        // coalesces the two 1-fd cmsgs into ONE cmsg,
        // received msg_controllen 24 = CMSG_LEN(8).
        let probe = host_probe();
        assert!(
            probe.contains("controllen=24"),
            "host probe controllen moved: {probe}"
        );
        assert!(probe.contains("SPACE8=24"), "host SPACE(8) moved: {probe}");
        assert!(
            probe.contains("cmsg0len=24") && probe.contains("ncmsgs=1"),
            "host probe did not observe one coalesced 2-fd cmsg: {probe}"
        );
        // The sidecar's corrected read-out: no fabricated
        // control length, the honest 24-byte measure named.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("cl=40"),
            "the fabricated control length survives"
        );
        let at = sidecar.find("* nxh --").expect("nxh read-out missing");
        let para = &sidecar[at..sidecar.len().min(at + 700)];
        assert!(
            para.contains("ncm=1"),
            "nxh read-out dropped the coalescing verdict"
        );
        assert!(
            para.contains("no cl field"),
            "nxh read-out does not record the absent cl field"
        );
        assert!(
            para.contains("msg_controllen is 24"),
            "nxh read-out does not record the 24-byte receipt"
        );
    }

    // === F-W25SR-REV-3 (nn): the foreign-census sweep
    //        discloses w25rtc's ambient counters.

    /// The frozen carrier's `w25rtc done:` line carries
    /// device-ambient nonzero counters (the kernel's own
    /// rtc_cmos boot probe hits the emulated RTC door --
    /// no persona marks needed): `idx=32 drd=30 dwr=2
    /// uip=6` verbatim off this run. The sidecar's sweep
    /// now scopes its zero-claim to mark-driven counters
    /// and names w25rtc's ambient exception verbatim next
    /// to the already-disclosed w25mf sentinels.
    #[test]
    fn corr_rev3_rtc_ambient_disclosed() {
        let log = read_anchor(LOG);
        let rtc = log
            .lines()
            .find(|l| l.contains("w25rtc done:"))
            .expect("w25rtc census missing from the carrier");
        // The ambient counters are nonzero, verbatim.
        assert_eq!(sfield(rtc, "idx="), 32, "w25rtc idx moved");
        assert_eq!(sfield(rtc, "drd="), 30, "w25rtc drd moved");
        assert_eq!(sfield(rtc, "dwr="), 2, "w25rtc dwr moved");
        assert_eq!(sfield(rtc, "uip="), 6, "w25rtc uip moved");
        // w25mf's -1 sentinels stay the other disclosed
        // exception.
        let mf = log
            .lines()
            .find(|l| l.contains("w25mf done:"))
            .expect("w25mf census missing");
        assert!(mf.contains("18446744073709551615"));
        // The corrected sweep names the ambient exception
        // inside the sweep window (the w25mf disclosure's
        // neighbourhood), marked as device-ambient rather
        // than mark-driven.
        let sidecar = read_anchor(LANE_SIDECAR);
        let at = sidecar.find("w25mf done:").expect("sweep window moved");
        let tail = &sidecar[at..sidecar.len().min(at + 2600)];
        assert!(tail.contains("w25rtc"), "the sweep still omits w25rtc");
        assert!(
            tail.contains("AMBIENT") || tail.contains("ambient"),
            "the sweep does not mark w25rtc ambient"
        );
        assert!(
            tail.contains("idx=32") && tail.contains("drd=30"),
            "the sweep does not carry w25rtc's verbatim fields"
        );
        // The unqualified every-counter-zero claim is gone.
        let sweep_at = sidecar
            .find("censuses print")
            .expect("sweep paragraph moved");
        let sweep = &sidecar[sweep_at..sidecar.len().min(sweep_at + 3000)];
        assert!(
            !sweep.contains("every counter 0"),
            "the unqualified zero-claim survives"
        );
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes exactly the three.

    /// Every `defect_*_w25sr_rev*` pin exists verbatim in
    /// the frozen review pin file, every finding id is
    /// verbatim in the review doc, and the addendum marks
    /// exactly the three CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_1_w25sr_rev1_sidecar_init_sha_stale",
            "defect_2_w25sr_rev1_nxh_cl40_fabricated",
            "defect_3_w25sr_rev1_rtc_ambient_undisclosed",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25SR-REV-1", "F-W25SR-REV-2", "F-W25SR-REV-3"] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-scm-rights)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in ["F-W25SR-REV-1", "F-W25SR-REV-2", "F-W25SR-REV-3"] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes; the frozen pins + impl doc +
    //        carrier + evidence untouched; the review doc
    //        append-only; the impl sidecar delta confined to
    //        the three fix sites; the TRACKER delta the new
    //        END row alone; lib.rs/.gitignore add-only.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `init`, `pm`, or `tools` bytes; the
    /// frozen review pin, impl pin, impl doc, impl-sidecar
    /// neighbours, carrier pair, and both
    /// `kernel/logs/{w25,rev-w25}-scm-rights/` dirs are
    /// byte-identical; the review doc delta is append-only;
    /// the impl sidecar delta's removed lines are confined
    /// to the three fix sites; the TRACKER delta adds only
    /// the `| corr-w25-scm-rights |` END row; the lib.rs
    /// and .gitignore deltas are add-only; everything else
    /// sits on declared record surfaces.
    #[test]
    fn corr_scope_record_surfaces_only() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "init",
            "pm",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            IMPL_PIN,
            LANE_DOC,
            LOG,
            LOG_CMD,
            PACK_RERUN,
            HOST_PROBE,
            "kernel/logs/w25-scm-rights",
            "kernel/logs/rev-w25-scm-rights",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only over the
        // merge base -- the findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The impl sidecar delta's removed lines are
        // confined to the three fix sites: the fabricated
        // nxh control-length gloss, the stale sha's
        // re-flowed PERSONA block, and the foreign-census
        // sweep's unqualified zero-claim plus its
        // disclosure re-flow.
        let fix_sites = [
            "cl=40",
            "g4=12",
            "write(g5)",
            "init ELF sha256",
            "previously",
            "print all-zero",
            "every counter 0",
            "w25xa",
            "sx=0",
            "honest zeros",
            "counter convention",
            "w25mf done:",
            "staged feed",
            "w25-itimer",
            "did not exist",
            "fuse commit",
            "8b6624299",
            "census.",
        ];
        for l in diff_text(&base, LANE_SIDECAR).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    fix_sites.iter().any(|n| b.contains(n)),
                    "impl sidecar delta exceeded the fix sites: {b:?}"
                );
            }
        }
        // The TRACKER delta adds only this lane's END row
        // (plus the blank separator the append carries).
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-scm-rights |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // lib.rs and .gitignore deltas are add-only.
        for path in [LIB_RS, GITIGNORE] {
            for l in diff_text(&base, path).lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    panic!("{path} delta removed a line: {l:?}");
                }
            }
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LIB_RS,
            SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-scm-rights/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files
    /// exist, US-ASCII authored surfaces, the review
    /// addendum marked, and the `.gitignore` negations
    /// for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-scm-rights |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-scm-rights");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-scm-rights").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_scm_rights;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_scm_rights;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_scm_rights\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-scm-rights |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_sched <
        // r_corr_w25_scm_rights < r_corr_w25_seccomp.
        let mine = line_idx(&lib, "\"r_corr_w25_scm_rights\"");
        let prev = line_idx(&lib, "\"r_corr_w25_sched\"");
        let next = line_idx(&lib, "\"r_corr_w25_seccomp\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-scm-rights-rev |.
        let rev_row = line_idx(&lib, "\"| w25-scm-rights-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-scm-rights |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25SR-REV-1", "F-W25SR-REV-2", "F-W25SR-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR, LANE_SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_scm_rights") || l.contains("corr-w25-scm-rights"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-scm-rights/ -- the
        // .gitignore negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-scm-rights/**/*.log",
            "!kernel/logs/corr-w25-scm-rights/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
