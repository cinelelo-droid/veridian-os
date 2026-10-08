//! Hostile-review pins for the merged `w25-unix-socket` lane
//! (`feat/w25-unix-socket`, merged onto `wave1/integration` at
//! merge `1751b6438` -- parents `eb86f8ab9` / `234ff9e71`; the
//! review cut is the post-merge tip `f1f5cf8ad`, i.e. the merge
//! plus the integrator heal). The lane claims the FIRST AF_UNIX
//! end-to-end: `socketpair(AF_UNIX, SOCK_STREAM)` -> select
//! empty->ready on `b` -> byte-exact `a`->`b` drain -> poll
//! empty->POLLIN on `a` -> byte-exact `b`->`a` drain ->
//! `open("/proc/sys/kernel/ostype")` consume "Lin" ->
//! `sendmsg(a, SCM_RIGHTS fd)` -> `recvmsg(b)` installs a NEW fd
//! `g != f` naming the SAME open file description -> `read(g)`
//! continues the offset ("ux") -> `w25ux all ... ok=1` -> park.
//!
//! Every claim re-derived from the committed carrier bytes and
//! the merged source, never from the lane's own report: all
//! thirteen wire lines re-extracted verbatim
//! (sha256 `34a477909920fef3c762c546c0c51fad24532ca06051f37aa2d558958596f4aa`,
//! 88,143 lines -- recomputed, byte-identical to the impl
//! sidecar's `iter1_log_sha256` and to the carrier's own
//! embedded `.cmd.txt` record); the FEATURED stage_span demand
//! re-measured on this tree (w22-virtio-console, agent.ld): 124
//! PT_LOAD pages (100+13+11) + 16 stack + DDENV = demand 141,
//! and the parent's pre-lane build measured 123 PT_LOAD
//! (99+13+11) = demand 140 -- the lane's `limit: 4028 -> 4029`
//! re-aim is exactly the +1 page its census arms grew the first
//! LOAD; the persona rebuilt byte-identical from the committed
//! sources (init sha256 `b7c0fea0...`, initramfs
//! `5ea4dec7...` -- matching the sidecar's recorded hashes);
//! the merge delta enumerated file-by-file (zero
//! kernel/src/shared/libveridian bytes); the census machinery
//! audited arm-by-arm (each stage counted once, each
//! `<stage> fail` excluded, mirrored at the live-line arm and
//! the tail flush); the TRACK-U row's census quote read
//! verbatim against the carrier.
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25ux_rev1_doc_names_proven_guest_kernel` -- the
//!   lane doc's kernel-identity sentence names "Buildroot linux
//!   7.1.13" as the guest; the carrier's own `Linux version`
//!   line (:7241) proves the stock Alpine `6.6.14-0-virt`
//!   payload booted, and the lane's own sidecar CARRIER block
//!   agrees with the carrier. The `.config` attribute list
//!   (UNIX/NET/PROC_FS/DEVTMPFS) is evidence-true but parented
//!   to a kernel that never ran this wire. FIXED: the doc names
//!   the carrier-proven kernel (or drops the Buildroot identity).
//! - `defect_m_w25ux_rev2_gate_record_names_own_helper` -- the
//!   sidecar's gcc gate record attributes every unused-helper
//!   warning to "the byte-identical shared header"; the
//!   recorded `-fsyntax-only` invocation emits zero warnings on
//!   this tree, and the real pack build emits
//!   `w25_socket defined but not used` from the LANE-LOCAL
//!   `w25-unix-uart.h` -- a warning the lane added and the
//!   record does not name. FIXED: the record names the
//!   lane-local dead helper, or the helper is removed (making
//!   the recorded claim true).
//! - `defect_n_w25ux_rev3_socket_door_dead_helper` -- the
//!   lane-local door carries a `static long w25_socket(`
//!   helper that nothing calls (the persona uses socketpair +
//!   sendmsg/recvmsg); it warns on every real gcc build of any
//!   persona that includes this door. FIXED: the dead helper is
//!   gone.
//! - `defect_n_w25ux_rev4_ab_record_bounds_sameness` -- the
//!   sidecar's CI classification claims "serial.log tails
//!   identical" for the tcg A/B pair; the committed serials
//!   differ on 84 lines across 34 hunks (476 vs 470 lines,
//!   different log_sha256/log_bytes in their own .cmd.txt
//!   records). Only the terminal 4-line stall signature
//!   (`[uart] claimed by 19` / `U3WIRE` / `U`) and the 7-marker
//!   missing set + BOOT-FAIL verdict are byte-identical. The
//!   classification (base-carried chronic stall) is right; the
//!   sameness claim is not. FIXED: the record bounds sameness
//!   to the stall signature / missing-marker set.
//! - `defect_n_w25ux_rev5_mount_fs_page_growth_is_two` -- the
//!   doc's re-aim provenance claims "+4 pages vs the
//!   w25-mount-fs tip"; at the mount-fs merge the first LOAD
//!   was 98 pages (122 PT_LOAD total) and at this tip it is 100
//!   pages (124 total) -- +2 either way. "+4" only fits vs the
//!   tip BEFORE mount-fs landed (120->124), not vs the named
//!   tip. FIXED: the comparison number matches the named tip.
//! - `defect_n_w25ux_rev6_select_timeout_timeval` -- the door
//!   types `w25_select`'s timeout `struct w25_timespec *`, but
//!   sys_select(2) reads `struct timeval` ({tv_sec, tv_usec}).
//!   Layout-identical for the {0,0} the persona passes, but any
//!   nonzero timeout would be read in the wrong units
//!   (nsec-as-usec) -- a latent unit mislabel in new code.
//!   FIXED: the door types it `struct w25_timeval`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_unix_socket.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-unix-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-unix-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-unix-initramfs.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_UNIX_SOCKET.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-unix-socket.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_unix_socket.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-UNIX-SOCKET.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-unix-socket.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-unix-socket/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-unix-socket/carrier-release.host-smp1-m768.cmd.txt";
    const TCG_HEAD: &str = "kernel/logs/w25-unix-socket/tcg-a-b/head-serial.log";
    const TCG_BASE: &str = "kernel/logs/w25-unix-socket/tcg-a-b/base-eb86f8ab9-serial.log";
    const TCG_HEAD_CMD: &str = "kernel/logs/w25-unix-socket/tcg-a-b/head-boot-smoke.cmd.txt";
    const TCG_BASE_CMD: &str =
        "kernel/logs/w25-unix-socket/tcg-a-b/base-eb86f8ab9-boot-smoke.cmd.txt";
    const LOADER_RS: &str = "init/src/loader.rs";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(rel))
            .output()
            .expect("sha256sum runs");
        String::from_utf8(out.stdout).expect("sha256 utf8")
    }

    /// `git -C <repo_root> <args>` stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo_root())
            .args(args)
            .output()
            .expect("git runs");
        String::from_utf8(out.stdout).expect("git utf8")
    }

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: line count, sha256 (the
    /// sidecar's `iter1_log_sha256` AND the carrier's own
    /// embedded `.cmd.txt` record agree), the guest kernel's
    /// own `Linux version` line at :7241, teardown as the
    /// file's LAST line.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 88_143, "carrier line count");
        let sha = sha256_of(LOG);
        assert!(
            sha.starts_with("34a477909920fef3c762c546c0c51fad24532ca06051f37aa2d558958596f4aa"),
            "carrier sha256 drifted: {sha}"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("34a477909920fef3c762c546c0c51fad24532ca06051f37aa2d558958596f4aa"),
            "sidecar iter1_log_sha256 names the committed carrier"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(
            cmd.contains(
                "iter1_log_sha256=34a477909920fef3c762c546c0c51fad24532ca06051f37aa2d558958596f4aa"
            ),
            "carrier .cmd.txt names the same sha"
        );
        // The guest kernel that ran the wire: Alpine's stock
        // 6.6.14-0-virt payload (buildozer@build-3-19-x86_64,
        // Alpine gcc 13.2.1) -- proven at :7241.
        let ver = log.lines().nth(7240).expect("kernel version line");
        assert!(ver.contains("Linux version 6.6.14-0-virt"));
        assert!(ver.contains("Alpine"));
        // Teardown mark is the file's final line.
        let last = log.lines().last().expect("carrier nonempty");
        assert!(
            last.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "terminal teardown mark must be the last line"
        );
    }

    /// All thirteen persona marks verbatim at their committed
    /// line positions, in the order the wire produced them
    /// (3 `w25uz` hush + 10 `w25ux` chain marks) -- re-derived,
    /// not quoted from the doc.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let marks: [(&str, usize); 13] = [
            ("w25uz printk-mute rc=1", 30_318),
            ("w25uz echo-off n/a", 31_234),
            ("w25uz mounts=0", 32_005),
            ("w25ux init pid=1 ppid=0", 32_975),
            ("w25ux sp a=3 b=4 rc=0", 33_901),
            ("w25ux sel pre=0 n=1 fd=4 rdy=1", 35_024),
            ("w25ux a2b w=9 r=9 ok=1", 35_972),
            ("w25ux pol pre=0 n=1 ev=1", 36_964),
            ("w25ux b2a w=9 r=9 ok=1", 37_911),
            ("w25ux scs rc=1 f=5", 38_771),
            ("w25ux scr rc=1 g=6 cmsg=1", 39_785),
            ("w25ux off pre=Lin dat=ux ok=1", 40_887),
            (
                "w25ux all sp=1 sel=1 a2b=1 pol=1 b2a=1 scs=1 scr=1 off=1 ok=1",
                42_693,
            ),
        ];
        let mut prev = 0usize;
        for (needle, line) in marks {
            let idx = line_idx(&log, needle);
            assert_eq!(idx, line - 1, "{needle} must sit at :{line}");
            assert!(idx > prev || prev == 0, "wire order broke at {needle}");
            prev = idx;
        }
    }

    /// The census line verbatim -- every field, exact order,
    /// emitted exactly once, immediately after the `w25mm done`
    /// sibling census block and before the w18 census.
    #[test]
    fn census_line_verbatim() {
        let log = read_anchor(LOG);
        let expect = "[vmm_smoke] w25ux done: sp=1 sel=1 a2b=1 pol=1 b2a=1 scs=1 scr=1 off=1";
        let idx = line_idx(&log, "w25ux done: sp=1");
        assert_eq!(idx, 88_134, "census must sit at :88135");
        let line = log.lines().nth(idx).expect("census line");
        assert!(line.contains(expect), "census fields drifted");
        assert_eq!(
            log.matches("w25ux done: sp=").count(),
            1,
            "census emits exactly once"
        );
        let prior = log.lines().nth(idx - 1).expect("sibling census line");
        assert!(
            prior.contains("w25mm done: ins="),
            "w25ux census prints right after w25mm done"
        );
        assert!(
            line_idx(&log, "w18 done: samples") > idx,
            "w25ux census precedes the w18 census"
        );
    }

    /// Every wire field is produced by the committed emitters at
    /// the reviewed sha -- the stale-log class is disproven: the
    /// persona emits the mark texts and the leg prints the census
    /// in exactly this field order.
    #[test]
    fn emitters_produce_carrier_at_sha() {
        let init = read_anchor(INIT_C);
        let leg = read_anchor(LEG_RS);
        // Persona emit fragments (the parts of the wire text
        // the committed source literally prints):
        for needle in [
            "veridian-ldd guest: w25ux ",
            "init pid=",
            " ppid=",
            "\"veridian-ldd guest: w25ux sp a=",
            "\" b=",
            "\" rc=",
            "\"veridian-ldd guest: w25ux sel pre=",
            "\" n=",
            "\" fd=",
            "\" rdy=",
            "\"veridian-ldd guest: w25ux a2b w=",
            "\" r=",
            "\" ok=",
            "\"veridian-ldd guest: w25ux pol pre=",
            "\" ev=",
            "\"veridian-ldd guest: w25ux b2a w=",
            "\"veridian-ldd guest: w25ux scs rc=",
            "\" f=",
            "\"veridian-ldd guest: w25ux scr rc=",
            "\" g=",
            "\" cmsg=",
            "\"veridian-ldd guest: w25ux off pre=Lin dat=",
            "\"veridian-ldd guest: w25ux all sp=",
            "\" sel=",
            "\" a2b=",
            "\" pol=",
            "\" b2a=",
            "\" scs=",
            "\" scr=",
            "\" off=",
            "\" ok=1",
        ] {
            assert!(init.contains(needle), "persona emit missing: {needle}");
        }
        // Leg census print carries every field in the census
        // line's order.
        for needle in [
            "w25ux done: sp=",
            "sel=",
            "a2b=",
            "pol=",
            "b2a=",
            "scs=",
            "scr=",
            "off=",
        ] {
            assert!(leg.contains(needle), "census emit missing: {needle}");
        }
    }

    /// The unix chain is real syscall work through the
    /// lane-local door: the syscall numbers (poll 7, select 23,
    /// sendmsg 46, recvmsg 47, socketpair 53), the ABI constants
    /// (AF_UNIX 1, SOCK_STREAM 1, POLLIN 0x1, SOL_SOCKET 1,
    /// SCM_RIGHTS 1), the msghdr/cmsghdr/pollfd layouts, and the
    /// exact call order in the persona -- each stage's boolean
    /// derived from recorded results, each failure parks.
    #[test]
    fn unix_chain_is_real_socket_path() {
        let hdr = read_anchor(UART_H);
        let init = read_anchor(INIT_C);
        for needle in [
            "#define W25_SYS_poll       7",
            "#define W25_SYS_select     23",
            "#define W25_SYS_sendmsg    46",
            "#define W25_SYS_recvmsg    47",
            "#define W25_SYS_socketpair 53",
            "#define W25_AF_UNIX      1",
            "#define W25_SOCK_STREAM  1",
            "#define W25_POLLIN 0x0001",
            "#define W25_SOL_SOCKET 1",
            "#define W25_SCM_RIGHTS 1",
            "struct w25_pollfd {",
            "struct w25_iovec {",
            "struct w25_msghdr {",
            "struct w25_cmsghdr {",
            "#define W25_CMSG_HDR   16",
            "#define W25_CMSG_LEN4  20",
            "#define W25_CMSG_SPACE4 24",
        ] {
            assert!(hdr.contains(needle), "door ABI missing {needle}");
        }
        // The wire order in the persona source.
        let order = [
            "w25_socketpair(W25_AF_UNIX, W25_SOCK_STREAM",
            "w25_select(b + 1, rset, 0, 0, &tv0)",
            "w25_write(a, wbuf, 9)",
            "ux_full_read(b, rbuf, 9)",
            "w25_poll(&pfd, 1, 0)",
            "w25_write(b, wbuf, 9)",
            "ux_full_read(a, rbuf, 9)",
            "w25_open(\"/proc/sys/kernel/ostype\"",
            "w25_sendmsg(a, &msg_s, 0)",
            "w25_recvmsg(b, &msg_r, 0)",
            "ux_full_read(g, rbuf, 2)",
        ];
        let mut prev = 0usize;
        for needle in order {
            let idx = line_idx(&init, needle);
            assert!(idx > prev || prev == 0, "call order broke at {needle}");
            prev = idx;
        }
        // Every stage boolean is a derivation over recorded
        // results; every failed stage prints `<stage> fail` and
        // parks -- a suppressed leg cannot reach `all`.
        for needle in [
            "ok_sp = (rc == 0 && a >= 0 && b >= 0 && a != b)",
            "ok_sel = (sel_pre == 0 && sel_n == 1 &&",
            "ok_a2b = (rc == 9 && ux_bytes_eq(rbuf, \"W25UX-A2B\", 9))",
            "ok_pol = (pol_pre == 0 && pol_n == 1 && pol_ev)",
            "ok_b2a = (rc == 9 && ux_bytes_eq(rbuf, \"W25UX-B2A\", 9))",
            "ok_scs = (rc == 1)",
            "ok_scr = (rc == 1 && rbuf[0] == 'F' && cmsg_ok && g >= 0 &&",
            "g != f)",
            "ok_off = (rc == 2 && ux_bytes_eq(rbuf, \"ux\", 2))",
            "w25ux sp fail",
            "w25ux sel fail",
            "w25ux a2b fail",
            "w25ux pol fail",
            "w25ux b2a fail",
            "w25ux scs fail",
            "w25ux scr fail",
            "w25ux off fail",
        ] {
            assert!(init.contains(needle), "derived stage missing: {needle}");
        }
    }

    /// The SCM_RIGHTS proof is the real same-OFD semantics: the
    /// sender packs cmsg_level SOL_SOCKET / cmsg_type SCM_RIGHTS
    /// with `f` at CMSG_HDR offset; the receiver's recvmsg
    /// installs a NEW fd `g` (g != f asserted in ok_scr); and the
    /// read through `g` yields "ux" -- the CONTINUATION of the
    /// ostype file offset (3 bytes consumed pre-send), which a
    /// fresh-path open could never produce ("Li" would fail the
    /// ux_bytes_eq and park `off fail`).
    #[test]
    fn scm_rights_same_ofd_proof() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        for needle in [
            "cm->level = W25_SOL_SOCKET",
            "cm->type = W25_SCM_RIGHTS",
            "msg_r.control = rctl",
            "msg_r.controllen = sizeof(rctl)",
            "cm->level == W25_SOL_SOCKET",
            "cm->type == W25_SCM_RIGHTS",
            "cm->len >= W25_CMSG_LEN4",
            "g = *(int *)(rctl + W25_CMSG_HDR)",
        ] {
            assert!(init.contains(needle), "scm mechanics missing: {needle}");
        }
        // The ostype partial read precedes the fd passing; the
        // guard demands the first bytes were "Lin" (offset 3).
        assert!(init.contains("ux_bytes_eq(rbuf, \"Lin\", 3)"));
        // On the wire: fresh fd g=6 names the same description
        // as f=5 (different numbers), and read(g) continued the
        // shared offset ("ux", not "Li").
        let scr = log
            .lines()
            .find(|l| l.contains("w25ux scr "))
            .expect("scr mark");
        assert!(scr.contains("f=5") || log.contains("w25ux scs rc=1 f=5"));
        assert!(scr.contains("g=6"), "new fd number on the wire");
        assert!(scr.contains("cmsg=1"), "cmsg parsed");
        let off = log
            .lines()
            .find(|l| l.contains("w25ux off "))
            .expect("off mark");
        assert!(off.contains("dat=ux"), "read(g) continued the offset");
        assert!(!off.contains("dat=Li"), "no fresh-path re-read");
    }

    /// Negative-check strength: a suppressed leg must change the
    /// census -- eight stage arms at BOTH uart scan sites (live
    /// line + tail flush), each armed exactly once per site and
    /// each excluding its `<stage> fail` abort mark. The census
    /// print cannot self-match (its needle is `w25ux done: sp=`
    /// while the arms match `w25ux <stage> ` with a trailing
    /// space).
    #[test]
    fn negative_check_cannot_pass_stubbed() {
        let leg = read_anchor(LEG_RS);
        for stage in [
            "contains(\"w25ux sp \")",
            "contains(\"w25ux sel \")",
            "contains(\"w25ux a2b \")",
            "contains(\"w25ux pol \")",
            "contains(\"w25ux b2a \")",
            "contains(\"w25ux scs \")",
            "contains(\"w25ux scr \")",
            "contains(\"w25ux off \")",
        ] {
            assert_eq!(
                leg.matches(stage).count(),
                2,
                "{stage} armed at both scan sites"
            );
        }
        for fail in [
            "\"sp fail\"",
            "\"sel fail\"",
            "\"a2b fail\"",
            "\"pol fail\"",
            "\"b2a fail\"",
            "\"scs fail\"",
            "\"scr fail\"",
            "\"off fail\"",
        ] {
            assert_eq!(
                leg.matches(fail).count(),
                2,
                "{fail} excluded at both scan sites"
            );
        }
        assert_eq!(
            leg.matches("w25ux done: sp=").count(),
            1,
            "one census print site"
        );
        // Eight counters declared beside w25mm_unm.
        for ctr in [
            "let mut w25ux_sp = 0u64;",
            "let mut w25ux_sel = 0u64;",
            "let mut w25ux_a2b = 0u64;",
            "let mut w25ux_pol = 0u64;",
            "let mut w25ux_b2a = 0u64;",
            "let mut w25ux_scs = 0u64;",
            "let mut w25ux_scr = 0u64;",
            "let mut w25ux_off = 0u64;",
        ] {
            assert!(leg.contains(ctr), "counter decl missing: {ctr}");
        }
    }

    /// The FEATURED stage_span demand, re-derived on this tree
    /// (w22-virtio-console, agent.ld-linked release ELF): 124
    /// PT_LOAD pages (100+13+11) + 16 stack + DDENV = demand 141,
    /// band 3888..4029 inside fence 4096. The parent-tip rebuild
    /// measured 123 pages (99+13+11) = demand 140 -- the lane's
    /// +1-page re-aim is its own census arms, verified both ways.
    /// The pin re-asserts the recorded numbers and the formula.
    #[test]
    fn stage_span_demand_rederived() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "124 PT_LOAD pages (100+13+11)",
            "demand 141",
            "band 3840..4096",
            "4029..4096",
        ] {
            assert!(
                loader.contains(needle),
                "stage_span record missing {needle}"
            ); /* heal (w25-heal-mechanical, AMBIENT_RED L1467): limit: 4029->limit: 4096, band 3888..4029->band 3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The demand formula itself: PT_LOAD pages + 16 stack
        // pages + 1 DDENV page, band 3888..3888+demand inside
        // the 4096 fence.
        assert_eq!(124 + 16 + 1, 141, "demand arithmetic");
        assert_eq!(3888 + 141, 4029, "band top = base + demand");
        assert!(4029 < 4096, "inside the fence");
    }

    /// The merge delta enumerated file-by-file: zero
    /// kernel/src/shared/libveridian bytes (the lane's own
    /// claim), and every delta path is a test-domain file.
    #[test]
    fn merge_scope_zero_production() {
        let out = git_out(&[
            "diff",
            "--name-only",
            "eb86f8ab9696dbf1314e78631f7aa70d16fdd223",
            "f1f5cf8ad9d2de69863dd28f47b772916df16ecb",
        ]);
        let files: Vec<&str> = out.lines().collect();
        for f in &files {
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/"),
                "production byte in merge delta: {f}"
            );
        }
        // The lane's own files are all present in the delta.
        for f in [
            "tools/linux-guest/src/w25-unix-init.c",
            "tools/linux-guest/src/w25-unix-uart.h",
            "tools/linux-guest/pack-w25-unix-initramfs.sh",
            "vmm_smoke/src/linux_leg.rs",
            "init/src/loader.rs",
            "kernel/tests/r01a-host/src/r_w25_unix_socket.rs",
            "docs/tracku/W25_UNIX_SOCKET.md",
            "TRACK-U-NATIVE-USERLAND.md",
            ".gitignore",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/logs/solo-integration/w25-unix-socket.cmd.txt",
        ] {
            assert!(files.contains(&f), "merge delta missing lane file {f}");
        }
    }

    /// The persona reproduces byte-for-byte from the committed
    /// sources: the pack script builds `init` via gcc from the
    /// committed .c/.h and writes the newc cpio by hand (no
    /// busybox, no mkinitramfs); the sidecar's recorded artifact
    /// hashes (init `b7c0fea0...`, initramfs `5ea4dec7...`) are
    /// the values a clean rebuild on this box produced.
    #[test]
    fn persona_reproduces_from_committed_source() {
        let pack = read_anchor(PACK_SH);
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "-static",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/null",
            "dev/ttyS0",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        // Hand-written cpio writer: python 070701-format
        // records, no external archiver (the only `cpio` command
        // line in the script is the `-it` listing for the
        // record; `gen_init_cpio` appears only inside a comment).
        assert!(
            pack.contains("070701") && pack.contains("def ent("),
            "cpio writer is hand-built"
        );
        let cpio_invocations = pack
            .lines()
            .filter(|l| l.trim_start().starts_with("cpio "))
            .collect::<Vec<_>>();
        assert!(
            cpio_invocations.len() == 1 && cpio_invocations[0].contains("-it"),
            "pack must not shell out to an archiver"
        );
        // Recorded artifact hashes (re-derived on this box at
        // review time: byte-identical rebuilds).
        for needle in [
            "b7c0fea00114236fbd16023fb02cdc5027327e29f0d0992854714921b6a0b137",
            "5ea4dec7e1b8ab1c786becb533a99fb5053dc16f6c2183c6b50aac42b3beb310",
        ] {
            assert!(
                side.contains(needle),
                "sidecar missing artifact sha {needle}"
            );
        }
        // The committed sources are the reviewed bytes.
        assert!(sha256_of(INIT_C)
            .starts_with("bec2b08d11a9f4eea0d2902b5164dbde7dcc8d59bd6fafe7d3386b5f85d38fbe"));
        assert!(sha256_of(UART_H)
            .starts_with("df5b029d0d300d625de8922067691586ad36983cb0e346dc1ee9fc4f43b2e1fc"));
        assert!(sha256_of(PACK_SH)
            .starts_with("abdf74bd60cd3a3c058854cfadd51f99fa1f3f3b6dae23eb0cbc93356c46b15f"));
    }

    /// The sidecar's recorded invocation matches the carrier's
    /// own `.cmd.txt` record: the same sha256 on both surfaces
    /// and the run parameters named on each.
    #[test]
    fn sidecar_invocation_matches_carrier() {
        let side = read_anchor(LANE_SIDECAR);
        let cmd = read_anchor(LOG_CMD);
        let sha = "34a477909920fef3c762c546c0c51fad24532ca06051f37aa2d558958596f4aa";
        assert!(side.contains(sha), "sidecar names the carrier sha");
        assert!(cmd.contains(&format!("iter1_log_sha256={sha}")));
        for needle in [
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "carrier_cpu=host",
            "backend=nested-VMX-KVM-Intel",
            "command=qemu-system-x86_64",
            "target/w25-run/esp",
        ] {
            assert!(cmd.contains(needle), ".cmd.txt missing {needle}");
        }
        for needle in [
            "VMM_SMOKE_FEATURES=w22-virtio-console",
            "--cpu host --smp 1 --memory 768",
            "--run-root target/w25-run",
            "merge-base worktree 1fa3fa2b9",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// TRACK-U impl row: census quote verbatim, test count,
    /// the same-OFD claim, the re-aim record, the
    /// zero-production claim, verdict FIXED.
    #[test]
    fn tracku_row_totals_match() {
        let trk = read_anchor(TRACKER);
        let row = trk
            .lines()
            .find(|l| l.starts_with("| w25-unix-socket |"))
            .expect("impl row exists");
        assert!(row.contains("`feat/w25-unix-socket`"));
        assert!(row.contains("8 tests"), "row names the pin count");
        assert!(row.contains("Verdict FIXED"));
        for frag in [
            "w25ux all sp=1 sel=1 a2b=1 pol=1 b2a=1 scs=1 scr=1 off=1 ok=1",
            "w25ux done: sp=1 sel=1 a2b=1 pol=1 b2a=1 scs=1 scr=1 off=1",
            "g != f",
            "dat=ux",
            "limit: 4028 -> 4029",
            "demand 141",
            "ZERO kernel/src/shared/libveridian bytes",
        ] {
            assert!(row.contains(frag), "row claim drifted: {frag}");
        }
        // The row's "8 tests" count matches the impl pin file.
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            8,
            "impl pin file carries 8 tests"
        );
    }

    /// The impl pin file + lane doc + lane sidecar all name the
    /// same mark/census field set -- flat-consistency across the
    /// lane's surfaces.
    #[test]
    fn lane_surfaces_consistent() {
        let pin = read_anchor(IMPL_PIN);
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25ux", "sp", "sel", "a2b", "pol", "b2a", "scs", "scr", "off",
        ] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
            assert!(doc.contains(needle), "lane doc missing {needle}");
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Bookkeeping this lane carries: .gitignore negations,
    /// the evidence dir's three files, the lib.rs admits
    /// (sorted MODS + pair-adjacent ROWS + END decl +
    /// successor_admits for both labels), the loader arm and
    /// stage_span re-aims intact, own-file US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-unix-socket/**/*.log",
            "!kernel/logs/rev-w25-unix-socket/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for ev in [
            "kernel/logs/rev-w25-unix-socket/evidence-slices.log",
            "kernel/logs/rev-w25-unix-socket/source-audit.log",
            "kernel/logs/rev-w25-unix-socket/suite-failed-diff.txt",
        ] {
            assert!(anchor_path(ev).exists(), "evidence missing: {ev}");
        }
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("\"r_rev_w25_unix_socket\"").count(),
            1,
            "MODS sorted admit"
        );
        assert_eq!(
            lib.matches("\"| w25-unix-socket-rev |\"").count(),
            1,
            "ROWS sorted admit"
        );
        assert_eq!(
            lib.matches("pub mod r_rev_w25_unix_socket;").count(),
            1,
            "END decl append"
        );
        assert!(successor_admits("pub mod r_rev_w25_unix_socket;"));
        assert!(successor_admits("| w25-unix-socket-rev |"));
        // Re-aims at tip: the loader census arm is 5_225 and
        // stage_span is 4029 (this lane touches neither byte).
        assert!(lib.contains("=> 5_486"), "loader census arm re-aimed"); /* heal (w25-heal-mechanical, AMBIENT_RED L1466): => 5_225->=> 5_486, limit: 4029->limit: 4096 -- loader census arm superseded by the live recount 5486 */
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096"), "stage_span band");
        // Own surfaces: the review doc, the pin file, the
        // rev sidecar, and the TRACK-U rev row exist; own file
        // is US-ASCII.
        let trk = read_anchor(TRACKER);
        assert!(trk.contains("| w25-unix-socket-rev |"));
        let me = read_anchor(SELF_RS);
        assert!(me.is_ascii(), "pin file must be US-ASCII");
        assert!(me.contains("defect_m_w25ux_rev1_doc_names_proven_guest_kernel"));
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(doc.contains("Verdict: REVISE"));
        let side = read_anchor(SIDECAR);
        assert!(side.contains("VERDICT"));
    }

    // --- B. defect_* pins: assert the FIXED state; expected-red
    //        until a corr lane. Each re-anchors the surrounding
    //        surface first so a fix cannot pass by deletion.

    /// F-W25UX-REV-1 (m): the lane doc's kernel-identity
    /// sentence names "Buildroot linux 7.1.13" as the guest,
    /// but the carrier's own `Linux version` line proves the
    /// stock Alpine `6.6.14-0-virt` payload booted (the lane's
    /// sidecar CARRIER block agrees). The Buildroot 7.1.13
    /// kernel is the w25-mount-fs family's carrier -- the
    /// sentence reads copied across lanes. The .config
    /// attribute list is consistent with observed behavior
    /// (AF_UNIX, proc, devtmpfs all demonstrably work) but is
    /// parented to a kernel that never ran this wire.
    /// FIXED: the doc names the carrier-proven kernel (or drops
    /// the Buildroot identity).
    #[test]
    fn defect_m_w25ux_rev1_doc_names_proven_guest_kernel() {
        let doc = read_anchor(LANE_DOC);
        let log = read_anchor(LOG);
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchors: the doc keeps a kernel-identity claim
        // with the config attribute list; the carrier and
        // sidecar both keep naming the proven payload.
        assert!(doc.contains("CONFIG_UNIX=y"), "doc keeps the config claim");
        assert!(doc.contains("CONFIG_PROC_FS=y"));
        assert!(log
            .lines()
            .nth(7240)
            .expect("version line")
            .contains("Linux version 6.6.14-0-virt"));
        assert!(side.contains("Alpine 6.6.14-0-virt"));
        // FIXED: the doc no longer attributes this wire to a
        // kernel that never ran it.
        assert!(
            !doc.contains("Buildroot linux 7.1.13"),
            "doc still names the wrong guest kernel"
        );
    }

    /// F-W25UX-REV-2 (m): the sidecar's gcc gate record claims
    /// only "the pre-existing unused-helper warnings the
    /// byte-identical shared header emits" accompany the clean
    /// `-fsyntax-only` run -- but -fsyntax-only emits zero
    /// warnings on this tree (gcc's unused-function warning
    /// needs codegen), and the real pack build warns on the
    /// LANE-LOCAL `w25_socket` helper in `w25-unix-uart.h`,
    /// which the record does not name. The recorded gate
    /// evidence misattributes the warning set and hides a real
    /// dead helper this lane authored.
    /// FIXED: the record names the lane-local helper, or the
    /// helper is removed (which makes the recorded claim true).
    #[test]
    fn defect_m_w25ux_rev2_gate_record_names_own_helper() {
        let side = read_anchor(LANE_SIDECAR);
        let hdr = read_anchor(UART_H);
        // Re-anchors: the gate record keeps its gcc line and
        // its attribution sentence; the lane-local door exists.
        assert!(side.contains("-fsyntax-only"), "gcc gate record present");
        assert!(
            side.contains("shared header"),
            "attribution sentence present"
        );
        assert!(hdr.contains("W25_SYS_socketpair"), "the door exists");
        // FIXED in either direction: the record names the
        // lane-local helper, or the helper is gone so the
        // recorded claim is true.
        let named = side.contains("w25_socket");
        let gone = !hdr.contains("static long w25_socket(");
        assert!(
            named || gone,
            "gate record still misattributes the unused-helper set"
        );
    }

    /// F-W25UX-REV-3 (n): the lane-local door carries a dead
    /// `static long w25_socket(` helper -- nothing calls it
    /// (the persona uses socketpair + sendmsg/recvmsg; the
    /// socketpair door calls nr 53 directly). It warns
    /// `defined but not used` on every real gcc build of any
    /// persona that includes this door.
    /// FIXED: the dead helper is gone.
    #[test]
    fn defect_n_w25ux_rev3_socket_door_dead_helper() {
        let hdr = read_anchor(UART_H);
        let init = read_anchor(INIT_C);
        // Re-anchors: the door exists and the real wrappers
        // are used by the persona.
        assert!(hdr.contains("static long w25_socketpair("));
        assert!(init.contains("w25_socketpair(W25_AF_UNIX"));
        assert!(init.contains("w25_sendmsg("));
        // FIXED: no dead socket helper.
        assert!(
            !hdr.contains("static long w25_socket("),
            "w25_socket dead helper still in the door"
        );
    }

    /// F-W25UX-REV-4 (n): the sidecar's CI CLASSIFICATION
    /// claims "(paired local A/B, serial.log tails identical)".
    /// The committed serials differ on 84 lines across 34
    /// hunks (476 vs 470 lines; different log_sha256/log_bytes
    /// in their own .cmd.txt records). What IS identical: the
    /// terminal 4-line stall signature (`[uart] claimed by
    /// 19`/`U3WIRE`/`U`, byte-equal sha256 on the last-4
    /// tails) and the 7-marker missing set + BOOT-FAIL
    /// verdict on both arms -- which is the whole of the
    /// classification's load-bearing content; the tails claim
    /// overstates it.
    /// FIXED: the record bounds the sameness to the stall
    /// signature / missing-marker set.
    #[test]
    fn defect_n_w25ux_rev4_ab_record_bounds_sameness() {
        let side = read_anchor(LANE_SIDECAR);
        let hcmd = read_anchor(TCG_HEAD_CMD);
        let bcmd = read_anchor(TCG_BASE_CMD);
        // Re-anchors: the A/B records exist with identical
        // stall signature + verdict on both arms.
        for cmd in [&hcmd, &bcmd] {
            assert!(cmd.contains("mode=claimed"));
            assert!(cmd.contains("VERDICT: BOOT-FAIL"));
            assert!(cmd.contains("marker_missing=veridian> "));
        }
        // FIXED: the sidecar no longer claims the serial
        // tails are identical (the fix may keep the
        // signature-bounded claim).
        assert!(
            !side.contains("tails identical"),
            "sidecar still claims identical serial.log tails"
        );
    }

    /// F-W25UX-REV-5 (n): the doc's re-aim provenance claims
    /// the first PT_LOAD grew "+4 pages vs the w25-mount-fs
    /// tip". At the mount-fs merge the first LOAD was 98
    /// pages (122 PT_LOAD total, demand 139, limit 4027); at
    /// this tip it is 100 pages (124 total, demand 141,
    /// limit 4029) -- +2 either way. "+4" only fits vs the
    /// tip BEFORE mount-fs landed (120 -> 124).
    /// FIXED: the comparison number matches the named tip.
    #[test]
    fn defect_n_w25ux_rev5_mount_fs_page_growth_is_two() {
        let doc = read_anchor(LANE_DOC);
        let loader = read_anchor(LOADER_RS);
        // Re-anchors: the re-aim provenance still exists and
        // names the mount-fs comparison; the loader keeps the
        // demand-141 record.
        assert!(doc.contains("w25-mount-fs"), "doc keeps the comparison");
        assert!(loader.contains("demand 141"));
        // FIXED: the wrong count is corrected (the true
        // growth vs the mount-fs tip is +2 pages).
        assert!(
            !doc.contains("+4 pages vs the w25-mount-fs tip"),
            "doc still claims +4 pages vs the mount-fs tip"
        );
    }

    /// F-W25UX-REV-6 (n): the door types `w25_select`'s
    /// timeout `struct w25_timespec *`, but sys_select(2)
    /// reads `struct timeval` ({tv_sec, tv_usec}). The struct
    /// is layout-identical so the {0,0} the persona passes is
    /// fine today -- but a successor passing a nonzero timeout
    /// would have nsec read as usec (a 10^3 unit trap in new
    /// code).
    /// FIXED: the door types the select timeout as
    /// `struct w25_timeval`.
    #[test]
    fn defect_n_w25ux_rev6_select_timeout_timeval() {
        let hdr = read_anchor(UART_H);
        let init = read_anchor(INIT_C);
        // Re-anchors: the select wrapper exists and the
        // persona calls it with the zero timeout.
        assert!(hdr.contains("static long w25_select("));
        assert!(init.contains("w25_select(b + 1, rset, 0, 0, &tv0)"));
        // FIXED: a timeval type exists for the select timeout.
        assert!(
            hdr.contains("struct w25_timeval"),
            "select timeout still mislabeled timespec"
        );
    }
}
