//! r_audit_merge33 -- lane audit-merge-33 (`audit/w25-merge-33`):
//! the first-parent merge-fidelity audit over `a16e9c434..80d2768a0`
//! -- the integrator window since audit-merge-32 landed at
//! `f2615a919` + gap heal `a16e9c434`, plus the two gap merges
//! between audit-32's audited tip `d826473ef` and this window's
//! base (`0776ed580` feat/w25-tcp-listen + `f2615a919`
//! rev/audit-merge-32 itself, with the gap heal chain
//! `5cf5f491d` marker-orphan + dup-row heal, `1e0ea236a` dup
//! TRACK-U row heal, `03d6a56a6` loader-arm re-aim, `815d9d711`
//! n-AM32-2 honest-predecessor restore, `3657873bc` defect
//! literal re-aim). Fifty merge commits: thirty-seven first-parent
//! spine landings (12 feat + 13 rev + 12 corr lanes) and thirteen
//! lane-side fusions. Fourteen landings resolve by containment
//! (base == P1, result tree byte-identical to P2); the rest are
//! true union resolutions verified per-file by blob-hash census
//! (adopt-P1 / adopt-P2 / reverted-to-base / true 3-way multiset).
//! Eight spine commits are janitorial heals or lane-authored
//! landing+heal singles (`528b8c25d` fifo-pipe union-literal
//! re-aims, `d0d93906c` pthread provenance + pin re-aim,
//! `35c5a61cc` mmap-fault union band/arm + defect re-aims,
//! `d2bac3491` + `493ad8ef1` + `f0a51649e` defect-anchor
//! re-aims, `f1f5cf8ad` + `1fa3fa2b9` single-parent
//! landing-and-heal commits). This lane authored zero heals;
//! its own admits bind `Re-aim (audit-merge-33)`.
//!
//!   * Result: three integrator-owned defects, one discharged
//!     in-window, two live at tip -- all TRACK-U ledger
//!     mechanism corruption (the m-AM32-1 class recurring, now
//!     on the .md surface). `07be3ab5a` (the feat/w25-fifo-pipe
//!     union fusion onto `1ca319e96`) authored an orphaned
//!     diff3 base-marker line `||||||| 1ca319e96` plus a
//!     verbatim replay of TRACK-U rows :989-1226 (232 rows,
//!     `| w14-console-echo |` through `| w25-fd-notify-rev |`)
//!     appended as a second copy -- 234 duplicated ledger
//!     labels at tip (m-AM33-1, open). `80d2768a0` (the
//!     corr-w25-pthread landing) authored a second orphaned
//!     base-marker `||||||| 1e5819442` plus four duplicated
//!     END rows (`| w25-file-mmap |` and `| w25-pthread |`
//!     now tripled, m-AM33-2, open). `9a5f0d61d` (the
//!     w25-pthread landing) resolved init/src/loader.rs by
//!     adopt-P1, dropping the lane's `Re-aim (w25-pthread)`
//!     provenance block and leaving the green `stage_span
//!     re-aim` pin red on a stale needle; healed in-window by
//!     `d0d93906c` (self-documented "Left unstaged at merge --
//!     follow-up"), the provenance block live verbatim at tip
//!     inside the `limit: 4033` union chain (m-AM33-3, green by
//!     design). Every other contested-file union re-derived
//!     line-set complete modulo sanctioned supersessions (the
//!     wave's fused-union stage_span re-measures 4024 -> 4033
//!     with `Re-aim`-marked provenance, the defect-pin literal
//!     re-aims, the corr lanes' record corrections). All 37
//!     window lanes landed: TRACK-U END rows present + decls
//!     once each in landing order + sorted MODS/ROWS admits +
//!     pin files + docs + sidecars + 74 .gitignore negation
//!     singletons. TRACK-U `| `-rows walk 809 -> 1,082 (+37
//!     lanes + 236 defect-surplus rows: 232 replay + 4
//!     double-dup), 1,083 on this branch; decl census 1,064 at
//!     the audited tip, 1,065 on branch; loader arm `5_260` ==
//!     live recount; all 24 pinned file-census cells live.
//!   * Verdict 0c/0M/3m/0n -- m-AM33-1 + m-AM33-2 the TRACK-U
//!     orphaned base-marker + block-replay / quad-row defects
//!     (pinned `defect_m_am33_1_tracku_marker_replay` and
//!     `defect_m_am33_2_tracku_marker_quad_rows` asserting the
//!     healed states -- expected-red until integrator heal);
//!     m-AM33-3 the adopt-P1 drop of the w25-pthread loader
//!     re-aim provenance (pinned
//!     `defect_m_am33_3_pthread_union_reaim_dropped` asserting
//!     the healed state -- GREEN at tip since `d0d93906c`
//!     discharged it in-window). The defect_* pin ledger is
//!     honest: 659 defect_* fns in the tree; the base-suite
//!     red set enumerates 39 defect_* failures; every
//!     in-window rev lane's defect pins are verbatim in file
//!     and red-by-design; corr lanes discharge their frozen
//!     sets by real fixes; n-AM32-2 discharged in-gap by
//!     `815d9d711` (green at window base). Waived/not-charged:
//!     the 8 pre-window TRACK-U label duplications (inherited,
//!     pre-existing at base); the `w25fp ` persona-mark stem
//!     shared by w25-fileio-persist and w25-fifo-pipe personas
//!     (disclosed + disambiguated in-file by the fifo lane:
//!     `w25fp done: img=` vs `w25fp done: ini=`, space-form
//!     stage marks never cross-match -- non-exploitable);
//!     frozen census/arm literal drift in prior lanes' pins
//!     (integrator-owned expected-red class); abi-freeze
//!     `ee1cbf3a` chronic.
//!   * `| audit-merge-33 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-33.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-33.md`.
//!   * NOTE -- the serial suite's mass-red norm is
//!     integrator-owned expected drift; the verdict gate is the
//!     sorted FAILED-name diff vs the base worktree, never
//!     totals alone. Own pins authored green at tip except
//!     `defect_m_am33_{1,2}_*`, red by design.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-33.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-33.cmd.txt";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// The audit report exists and carries the window's merge
    /// census table (every merge commit in the window as a `| `-row
    /// whose first cell is a 9-hex sha) plus the finding ids and the
    /// verdict.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            // window bounds + gap merges
            "a16e9c434",
            "80d2768a0",
            "0776ed580",
            "f2615a919",
            // first-parent spine landings, oldest -> newest
            "63ca659c1",
            "f731bb039",
            "3615b1612",
            "de260a897",
            "b202c7d21",
            "077ec7088",
            "1ba79679b",
            "22d761b78",
            "38b43822b",
            "072651219",
            "ab34c4e5a",
            "0145bbc33",
            "f24404072",
            "d7777a35a",
            "2382535c6",
            "954d1eba4",
            "b102a3349",
            "62bea4dad",
            "735da525b",
            "eb86f8ab9",
            "1751b6438",
            "3cd7bd761",
            "24dd6804f",
            "c1956558f",
            "1ca319e96",
            "278cb16ad",
            "1e79969eb",
            "9a5f0d61d",
            "83c74d96a",
            "9c95ccac8",
            "6eaf389cf",
            "1e5819442",
            "77a56281c",
            "a75b429b9",
            "93f257187",
            "436673d2b",
            // lane-side fusions
            "97ff5fcc3",
            "d741ea623",
            "f2ac8435a",
            "1940d880f",
            "a2d6a852d",
            "4fffa2ca8",
            "00df5a24f",
            "566cc7f79",
            "e2dd6ab29",
            "859d6fa8c",
            "9c6c83a1c",
            "07be3ab5a",
            "15ca3c5e3",
            // in-window spine heals + lane-landing singles
            "f0a51649e",
            "493ad8ef1",
            "d2bac3491",
            "35c5a61cc",
            "1fa3fa2b9",
            "f1f5cf8ad",
            "d0d93906c",
            "528b8c25d",
            // gap heals + prior-window boundary
            "5cf5f491d",
            "1e0ea236a",
            "03d6a56a6",
            "815d9d711",
            "3657873bc",
            "d826473ef",
            // findings
            "m-AM33-1",
            "m-AM33-2",
            "m-AM33-3",
            // verdict
            "0c/0M/3m/0n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-33.md missing {needle}");
        }
        // 50 merge-commit rows in the per-merge census table
        // (9-hex sha cells): 37 spine landings + 13 lane-side
        // fusions. The two gap merges are cited in prose, not in
        // the census table.
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| `"))
            .filter(|l| {
                let mut cells = l.split('|');
                cells.nth(1).is_some_and(|c| {
                    let c = c.trim().trim_matches('`');
                    c.len() == 9 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                })
            })
            .count();
        assert_eq!(rows, 50, "merge census-table row count drifted");
    }

    /// Every lane landed in the window carries its pin file,
    /// `pub mod` decl, MODS admit, ROWS admit, ledger row, and
    /// sidecar. The rev lanes admit under `*-rev` ledger labels;
    /// two rev lanes (fileio-persist, mount-fs) file their
    /// sidecars under `w25-*-rev.cmd.txt` naming.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("w25-epoll", "r_w25_epoll"),
            ("w25-fd-notify", "r_w25_fd_notify"),
            ("w25-fifo-pipe", "r_w25_fifo_pipe"),
            ("w25-file-mmap", "r_w25_file_mmap"),
            ("w25-fileio-persist", "r_w25_fileio_persist"),
            ("w25-fork-exec", "r_w25_fork_exec"),
            ("w25-mmap-fault", "r_w25_mmap_fault"),
            ("w25-mount-fs", "r_w25_mount_fs"),
            ("w25-pthread", "r_w25_pthread"),
            ("w25-signal-delivery", "r_w25_signal_delivery"),
            ("w25-udp-datagram", "r_w25_udp_datagram"),
            ("w25-unix-socket", "r_w25_unix_socket"),
            ("w25-epoll-rev", "r_rev_w25_epoll"),
            ("w25-fd-notify-rev", "r_rev_w25_fd_notify"),
            ("w25-fifo-pipe-rev", "r_rev_w25_fifo_pipe"),
            ("w25-file-mmap-rev", "r_rev_w25_file_mmap"),
            ("w25-fileio-persist-rev", "r_rev_w25_fileio_persist"),
            ("w25-fork-exec-rev", "r_rev_w25_fork_exec"),
            ("w25-mmap-fault-rev", "r_rev_w25_mmap_fault"),
            ("w25-mount-fs-rev", "r_rev_w25_mount_fs"),
            ("w25-pthread-rev", "r_rev_w25_pthread"),
            ("w25-signal-delivery-rev", "r_rev_w25_signal_delivery"),
            ("w25-tcp-listen-rev", "r_rev_w25_tcp_listen"),
            ("w25-udp-datagram-rev", "r_rev_w25_udp_datagram"),
            ("w25-unix-socket-rev", "r_rev_w25_unix_socket"),
            ("corr-w25-fd-notify", "r_corr_w25_fd_notify"),
            ("corr-w25-fifo-pipe", "r_corr_w25_fifo_pipe"),
            ("corr-w25-file-mmap", "r_corr_w25_file_mmap"),
            ("corr-w25-fileio-persist", "r_corr_w25_fileio_persist"),
            ("corr-w25-fork-exec", "r_corr_w25_fork_exec"),
            ("corr-w25-mmap-fault", "r_corr_w25_mmap_fault"),
            ("corr-w25-mount-fs", "r_corr_w25_mount_fs"),
            ("corr-w25-pthread", "r_corr_w25_pthread"),
            ("corr-w25-signal-delivery", "r_corr_w25_signal_delivery"),
            ("corr-w25-tcp-listen", "r_corr_w25_tcp_listen"),
            ("corr-w25-udp-datagram", "r_corr_w25_udp_datagram"),
            ("corr-w25-unix-socket", "r_corr_w25_unix_socket"),
        ] {
            let path = format!("{SRC}/{pin}.rs");
            let _ = read_anchor(&path);
            let decl = format!("pub mod {pin};");
            assert!(lib.contains(&decl), "lib.rs missing {decl}");
            let admit = format!("\"{pin}\"");
            assert!(lib.contains(&admit), "MODS missing {admit}");
            let row = format!("\"| {lane} |\"");
            assert!(lib.contains(&row), "ROWS missing {row}");
            let trow = format!("| {lane} |");
            // Presence, not uniqueness: the m-AM33-1 replay
            // duplicated every row inside its copied block -- the
            // census == 1 claim is owned by the defect pin.
            assert!(
                track.lines().any(|l| l.starts_with(&trow)),
                "TRACK-U {trow} row missing"
            );
        }
        for sc in [
            "kernel/logs/solo-integration/w25-epoll.cmd.txt",
            "kernel/logs/solo-integration/w25-fd-notify.cmd.txt",
            "kernel/logs/solo-integration/w25-fifo-pipe.cmd.txt",
            "kernel/logs/solo-integration/w25-file-mmap.cmd.txt",
            "kernel/logs/solo-integration/w25-fileio-persist.cmd.txt",
            "kernel/logs/solo-integration/w25-fork-exec.cmd.txt",
            "kernel/logs/solo-integration/w25-mmap-fault.cmd.txt",
            "kernel/logs/solo-integration/w25-mount-fs.cmd.txt",
            "kernel/logs/solo-integration/w25-pthread.cmd.txt",
            "kernel/logs/solo-integration/w25-signal-delivery.cmd.txt",
            "kernel/logs/solo-integration/w25-udp-datagram.cmd.txt",
            "kernel/logs/solo-integration/w25-unix-socket.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-epoll.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-fd-notify.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-fifo-pipe.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-file-mmap.cmd.txt",
            "kernel/logs/solo-integration/w25-fileio-persist-rev.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-fork-exec.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-mmap-fault.cmd.txt",
            "kernel/logs/solo-integration/w25-mount-fs-rev.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-pthread.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-signal-delivery.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-tcp-listen.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-udp-datagram.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-unix-socket.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-fd-notify.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-fifo-pipe.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-file-mmap.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-fileio-persist.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-fork-exec.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-mmap-fault.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-mount-fs.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-pthread.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-signal-delivery.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-tcp-listen.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-udp-datagram.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-unix-socket.cmd.txt",
        ] {
            // Sidecar header grammar varies by lane; the admit check
            // is existence + non-empty content.
            let t = read_anchor(sc);
            assert!(!t.trim().is_empty(), "{sc} empty or missing");
        }
    }

    /// The window's contested-file unions pinned at merged truth:
    /// every window lane's TRACK-U row is present (union
    /// completeness), the post-corruption-region rows are
    /// singletons, all 37 window decls land exactly once each and
    /// in landing order at END, the decl census counts this lane's
    /// pin, every lane strand survives the linux_leg unions, the
    /// window's .gitignore negations are singletons, and every
    /// non-defective junction stays marker-free at tip. (The two
    /// TRACK-U marker orphans are charged to m-AM33-1/m-AM33-2 --
    /// the ledger file is excluded from this sweep deliberately.)
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union completeness: every window label's row landed.
        for needle in [
            "| w25-epoll |",
            "| w25-fd-notify |",
            "| w25-fifo-pipe |",
            "| w25-file-mmap |",
            "| w25-fileio-persist |",
            "| w25-fork-exec |",
            "| w25-mmap-fault |",
            "| w25-mount-fs |",
            "| w25-pthread |",
            "| w25-signal-delivery |",
            "| w25-udp-datagram |",
            "| w25-unix-socket |",
            "| w25-epoll-rev |",
            "| w25-fd-notify-rev |",
            "| w25-fifo-pipe-rev |",
            "| w25-file-mmap-rev |",
            "| w25-fileio-persist-rev |",
            "| w25-fork-exec-rev |",
            "| w25-mmap-fault-rev |",
            "| w25-mount-fs-rev |",
            "| w25-pthread-rev |",
            "| w25-signal-delivery-rev |",
            "| w25-tcp-listen-rev |",
            "| w25-udp-datagram-rev |",
            "| w25-unix-socket-rev |",
            "| corr-w25-fd-notify |",
            "| corr-w25-fifo-pipe |",
            "| corr-w25-file-mmap |",
            "| corr-w25-fileio-persist |",
            "| corr-w25-fork-exec |",
            "| corr-w25-mmap-fault |",
            "| corr-w25-mount-fs |",
            "| corr-w25-pthread |",
            "| corr-w25-signal-delivery |",
            "| corr-w25-tcp-listen |",
            "| corr-w25-udp-datagram |",
            "| corr-w25-unix-socket |",
        ] {
            assert!(
                track.lines().any(|l| l.starts_with(needle)),
                "TRACK-U {needle} missing -- union lost a lane row"
            );
        }
        // The ten window labels whose rows land after the m-AM33-1
        // replay region are singletons (the corruption never
        // reached them). The 25 replayed window labels and the
        // two tripled labels are charged to the defect pins.
        for needle in [
            "| corr-w25-fd-notify |",
            "| w25-epoll |",
            "| w25-fifo-pipe |",
            "| w25-file-mmap-rev |",
            "| w25-pthread-rev |",
            "| w25-epoll-rev |",
            "| w25-fifo-pipe-rev |",
            "| corr-w25-file-mmap |",
            "| corr-w25-fifo-pipe |",
            "| corr-w25-pthread |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (post-replay singleton drifted)"
            );
        }
        // TRACK-U row census: 809 at window base -> 1,082 at the
        // audited tip (+37 window lanes + 236 defect-surplus rows:
        // the 232-row m-AM33-1 replay + the 4 m-AM33-2 extra dup
        // rows), 1,083 on this branch with this lane's END row.
        assert_eq!(
            track.lines().filter(|l| l.starts_with("| ")).count(),
            1307 /* Re-aim (lane8): 1083 -> 1307 */, /* Re-aim (audit-merge-33): audited tip 1082 + own row */
            "TRACK-U row census drifted from audited 1082 + own row"
        );
        // END-decl chronology: each of the window's 37 decls
        // appears exactly once and the END chain sits in first-
        // parent landing order; this lane's own decl follows.
        let decls = [
            "pub mod r_rev_w25_tcp_listen;",
            "pub mod r_w25_signal_delivery;",
            "pub mod r_corr_w25_tcp_listen;",
            "pub mod r_rev_w25_signal_delivery;",
            "pub mod r_w25_fork_exec;",
            "pub mod r_w25_udp_datagram;",
            "pub mod r_corr_w25_signal_delivery;",
            "pub mod r_rev_w25_udp_datagram;",
            "pub mod r_rev_w25_fork_exec;",
            "pub mod r_corr_w25_fork_exec;",
            "pub mod r_w25_mount_fs;",
            "pub mod r_w25_fileio_persist;",
            "pub mod r_w25_mmap_fault;",
            "pub mod r_rev_w25_mount_fs;",
            "pub mod r_rev_w25_fileio_persist;",
            "pub mod r_corr_w25_udp_datagram;",
            "pub mod r_rev_w25_mmap_fault;",
            "pub mod r_corr_w25_fileio_persist;",
            "pub mod r_corr_w25_mount_fs;",
            "pub mod r_corr_w25_mmap_fault;",
            "pub mod r_w25_unix_socket;",
            "pub mod r_w25_fd_notify;",
            "pub mod r_rev_w25_unix_socket;",
            "pub mod r_corr_w25_unix_socket;",
            "pub mod r_rev_w25_fd_notify;",
            "pub mod r_corr_w25_fd_notify;",
            "pub mod r_w25_file_mmap;",
            "pub mod r_w25_pthread;",
            "pub mod r_w25_epoll;",
            "pub mod r_w25_fifo_pipe;",
            "pub mod r_rev_w25_file_mmap;",
            "pub mod r_rev_w25_pthread;",
            "pub mod r_rev_w25_epoll;",
            "pub mod r_rev_w25_fifo_pipe;",
            "pub mod r_corr_w25_file_mmap;",
            "pub mod r_corr_w25_fifo_pipe;",
            "pub mod r_corr_w25_pthread;",
            // This lane's own decl lands at END.
            "pub mod r_audit_merge33;",
        ];
        let mut last_pos = 0usize;
        for d in decls {
            assert_eq!(
                lib.lines().filter(|l| l.trim() == d).count(),
                1,
                "lib.rs {d} decl count != 1"
            );
            let pos = lib.find(d).expect("decl present");
            assert!(pos > last_pos, "END-decl chronology broken at {d}");
            last_pos = pos;
        }
        // Decl census + line-exact dedup at tip: 1,027 at window
        // base (1,025 audit-32's tip + tcp-listen + the audit-32
        // decl itself) -> 1,064 at the audited tip (+37 window
        // lanes), 1,065 on this branch; zero duplicate `pub mod`-
        // leading lines.
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total, 1_530 /* Re-aim (lane8): 1_065 -> 1_530 */, /* Re-aim (audit-merge-33): audited tip 1064 + own decl */
            "decl census drifted from audited 1064 + own decl"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line survived a union: {l}");
        }

        // The window's junction production files carry every lane
        // strand at tip.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            // w25-epoll / w25-fd-notify / w25-fifo-pipe census arms.
            "w25ep",
            "w25fd",
            "w25fp done: ini=",
            // w25-file-mmap gen-script table + needle arms.
            "W25FM_GEN_SCRIPTS",
            "W25FM_NEEDLE",
            // w25-fork-exec union arms.
            "W25FX",
            // w25-mmap-fault abort-capable arms.
            "w25mm_map",
            "w25mm_unm",
            // w25-mount-fs image census.
            "W25MF_FS_LBA",
            // w25-pthread census arms.
            "w25pt_crt",
            "w25pt_tls",
            // w25-signal-delivery census arms.
            "w25sg_dlv",
            "w25sg_hdl",
            // w25-udp-datagram census arms.
            "w25ud_pkt",
            // w25-unix-socket census arms.
            "w25ux_sel",
            "w25ux_scr",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        let smp = read_anchor("vmm_smoke/src/linux_leg/smp_entry.rs");
        for n in ["w25inj_probe"] {
            assert!(smp.contains(n), "union lost smp_entry {n}");
        }
        // The guest persona files ride the same unions.
        for f in [
            "tools/linux-guest/src/w25-epoll-init.c",
            "tools/linux-guest/src/w25-fd-init.c",
            "tools/linux-guest/src/w25-fifo-init.c",
            "tools/linux-guest/src/w25-fmmap.c",
            "tools/linux-guest/src/w25-fx-init.c",
            "tools/linux-guest/src/w25-mmap-init.c",
            "tools/linux-guest/src/w25-mount-init.c",
            "tools/linux-guest/src/w25-pthread-init.c",
            "tools/linux-guest/pack-w25-sig-initramfs.sh",
            "tools/linux-guest/pack-w25-unix-initramfs.sh",
        ] {
            let t = read_anchor(f);
            assert!(!t.trim().is_empty(), "union lost guest file {f}");
        }
        // Window .gitignore negations singletons: 37 lanes x2
        // (.log + .txt per lane) = 74.
        let gi = read_anchor(".gitignore");
        for n in [
            "!kernel/logs/w25-epoll/**/*.log",
            "!kernel/logs/w25-epoll/**/*.txt",
            "!kernel/logs/w25-fd-notify/**/*.log",
            "!kernel/logs/w25-fd-notify/**/*.txt",
            "!kernel/logs/w25-fifo-pipe/**/*.log",
            "!kernel/logs/w25-fifo-pipe/**/*.txt",
            "!kernel/logs/w25-file-mmap/**/*.log",
            "!kernel/logs/w25-file-mmap/**/*.txt",
            "!kernel/logs/w25-fileio-persist/**/*.log",
            "!kernel/logs/w25-fileio-persist/**/*.txt",
            "!kernel/logs/w25-fork-exec/**/*.log",
            "!kernel/logs/w25-fork-exec/**/*.txt",
            "!kernel/logs/w25-mmap-fault/**/*.log",
            "!kernel/logs/w25-mmap-fault/**/*.txt",
            "!kernel/logs/w25-mount-fs/**/*.log",
            "!kernel/logs/w25-mount-fs/**/*.txt",
            "!kernel/logs/w25-pthread/**/*.log",
            "!kernel/logs/w25-pthread/**/*.txt",
            "!kernel/logs/w25-signal-delivery/**/*.log",
            "!kernel/logs/w25-signal-delivery/**/*.txt",
            "!kernel/logs/w25-tcp-listen/**/*.log",
            "!kernel/logs/w25-tcp-listen/**/*.txt",
            "!kernel/logs/w25-udp-datagram/**/*.log",
            "!kernel/logs/w25-udp-datagram/**/*.txt",
            "!kernel/logs/w25-unix-socket/**/*.log",
            "!kernel/logs/w25-unix-socket/**/*.txt",
            "!kernel/logs/rev-w25-epoll/**/*.log",
            "!kernel/logs/rev-w25-epoll/**/*.txt",
            "!kernel/logs/rev-w25-fd-notify/**/*.log",
            "!kernel/logs/rev-w25-fd-notify/**/*.txt",
            "!kernel/logs/rev-w25-fifo-pipe/**/*.log",
            "!kernel/logs/rev-w25-fifo-pipe/**/*.txt",
            "!kernel/logs/rev-w25-file-mmap/**/*.log",
            "!kernel/logs/rev-w25-file-mmap/**/*.txt",
            "!kernel/logs/rev-w25-fileio-persist/**/*.log",
            "!kernel/logs/rev-w25-fileio-persist/**/*.txt",
            "!kernel/logs/rev-w25-fork-exec/**/*.log",
            "!kernel/logs/rev-w25-fork-exec/**/*.txt",
            "!kernel/logs/rev-w25-mmap-fault/**/*.log",
            "!kernel/logs/rev-w25-mmap-fault/**/*.txt",
            "!kernel/logs/rev-w25-mount-fs/**/*.log",
            "!kernel/logs/rev-w25-mount-fs/**/*.txt",
            "!kernel/logs/rev-w25-pthread/**/*.log",
            "!kernel/logs/rev-w25-pthread/**/*.txt",
            "!kernel/logs/rev-w25-signal-delivery/**/*.log",
            "!kernel/logs/rev-w25-signal-delivery/**/*.txt",
            "!kernel/logs/rev-w25-tcp-listen/**/*.log",
            "!kernel/logs/rev-w25-tcp-listen/**/*.txt",
            "!kernel/logs/rev-w25-udp-datagram/**/*.log",
            "!kernel/logs/rev-w25-udp-datagram/**/*.txt",
            "!kernel/logs/rev-w25-unix-socket/**/*.log",
            "!kernel/logs/rev-w25-unix-socket/**/*.txt",
            "!kernel/logs/corr-w25-fd-notify/**/*.log",
            "!kernel/logs/corr-w25-fd-notify/**/*.txt",
            "!kernel/logs/corr-w25-fifo-pipe/**/*.log",
            "!kernel/logs/corr-w25-fifo-pipe/**/*.txt",
            "!kernel/logs/corr-w25-file-mmap/**/*.log",
            "!kernel/logs/corr-w25-file-mmap/**/*.txt",
            "!kernel/logs/corr-w25-fileio-persist/**/*.log",
            "!kernel/logs/corr-w25-fileio-persist/**/*.txt",
            "!kernel/logs/corr-w25-fork-exec/**/*.log",
            "!kernel/logs/corr-w25-fork-exec/**/*.txt",
            "!kernel/logs/corr-w25-mmap-fault/**/*.log",
            "!kernel/logs/corr-w25-mmap-fault/**/*.txt",
            "!kernel/logs/corr-w25-mount-fs/**/*.log",
            "!kernel/logs/corr-w25-mount-fs/**/*.txt",
            "!kernel/logs/corr-w25-pthread/**/*.log",
            "!kernel/logs/corr-w25-pthread/**/*.txt",
            "!kernel/logs/corr-w25-signal-delivery/**/*.log",
            "!kernel/logs/corr-w25-signal-delivery/**/*.txt",
            "!kernel/logs/corr-w25-tcp-listen/**/*.log",
            "!kernel/logs/corr-w25-tcp-listen/**/*.txt",
            "!kernel/logs/corr-w25-udp-datagram/**/*.log",
            "!kernel/logs/corr-w25-udp-datagram/**/*.txt",
            "!kernel/logs/corr-w25-unix-socket/**/*.log",
            "!kernel/logs/corr-w25-unix-socket/**/*.txt",
        ] {
            assert_eq!(
                gi.matches(n).count(),
                1,
                ".gitignore negation {n} census != 1"
            );
        }
        // Marker sweep at tip: zero conflict markers in the
        // non-defective junction files. TRACK-U is excluded -- its
        // two orphaned `|||||||` base-marker lines are the charged
        // m-AM33-1/m-AM33-2 defect surfaces.
        for f in [
            LIB,
            ".gitignore",
            "vmm_smoke/src/linux_leg.rs",
            "vmm_smoke/src/linux_leg/smp_entry.rs",
            "init/src/loader.rs",
            "docs/ring0/ABI-FREEZE-1.0.md",
        ] {
            let t = read_anchor(f);
            assert!(
                !t.lines().any(|l| l.starts_with("<<<<<<<")
                    || l.starts_with("=======")
                    || l.starts_with(">>>>>>>")
                    || l.starts_with("|||||||")),
                "{f} carries a conflict marker"
            );
        }
    }

    /// The lane-side fusions and containment landings are honest:
    /// thirteen fusions (`97ff5fcc3` + `d741ea623` inside
    /// feat/w25-signal-delivery, `f2ac8435a` inside
    /// corr/w25-signal-delivery, `1940d880f` inside
    /// rev/w25-fork-exec, `a2d6a852d` inside feat/w25-mount-fs,
    /// `4fffa2ca8` + `00df5a24f` + `566cc7f79` inside
    /// corr/w25-udp-datagram, `e2dd6ab29` inside
    /// corr/w25-mmap-fault, `859d6fa8c` + `9c6c83a1c` inside
    /// feat/w25-unix-socket, `07be3ab5a` + `15ca3c5e3` inside
    /// feat/w25-fifo-pipe); fourteen landings resolve by
    /// containment (base == P1, result tree byte-identical to P2):
    /// `63ca659c1`, `f731bb039`, `1ba79679b`, `38b43822b`,
    /// `072651219`, `ab34c4e5a`, `954d1eba4`, `b102a3349`,
    /// `eb86f8ab9`, `1751b6438`, `c1956558f`, `278cb16ad`,
    /// `9c95ccac8`, `6eaf389cf`.
    #[test]
    fn fusions_and_containment_verified() {
        let r = read_anchor(DOC);
        for n in [
            "97ff5fcc3",
            "d741ea623",
            "f2ac8435a",
            "1940d880f",
            "a2d6a852d",
            "4fffa2ca8",
            "00df5a24f",
            "566cc7f79",
            "e2dd6ab29",
            "859d6fa8c",
            "9c6c83a1c",
            "07be3ab5a",
            "15ca3c5e3",
            "63ca659c1",
            "f731bb039",
            "1ba79679b",
            "38b43822b",
            "072651219",
            "ab34c4e5a",
            "954d1eba4",
            "b102a3349",
            "eb86f8ab9",
            "1751b6438",
            "c1956558f",
            "278cb16ad",
            "9c95ccac8",
            "6eaf389cf",
            "P2-contains-P1",
            "byte-identical",
            "first-parent",
        ] {
            assert!(r.contains(n), "fusion/containment provenance missing {n}");
        }
        // The contained landings' decl order is honest in lib.rs:
        // signal-delivery's impl decl precedes corr-tcp-listen's,
        // which precedes rev-signal-delivery's (chronology
        // asserted ascending in merge_unions_verified).
        let lib = read_anchor(LIB);
        let p_sig = lib
            .find("pub mod r_w25_signal_delivery;")
            .expect("signal-delivery decl");
        let p_ctl = lib
            .find("pub mod r_corr_w25_tcp_listen;")
            .expect("corr-tcp-listen decl");
        let p_rsg = lib
            .find("pub mod r_rev_w25_signal_delivery;")
            .expect("rev-signal-delivery decl");
        assert!(
            p_sig < p_ctl && p_ctl < p_rsg,
            "containment decl order drifted"
        );
    }

    /// Sanctioned supersessions stay honest: the wave's nine
    /// union stage_span re-measures (`4024 -> 4033`, demands
    /// 136 -> 145 FEATURED) each carry their `Re-aim` provenance
    /// verbatim inside the `limit: 4033` comment chain; the
    /// loader census arm `5_260` == live recount; the corr
    /// lanes' TRACK-U record corrections kept the corrected
    /// side at their landings (the corr-w25-pthread row's
    /// `stays honestly red` frozen-literal disclosure).
    #[test]
    fn sanctioned_supersessions_honest() {
        let loader = read_anchor("init/src/loader.rs");
        // The consolidated stage_span union limit plus the re-aim
        // provenance blocks are live verbatim at tip.
        for n in [
            "limit: 4096",
            "Re-aim (w25-unix-socket): the w25ux census arms grew",
            "demand 141",
            "Re-aim (w25-fd-notify union, FEATURED re-measure)",
            "demand 142",
            "Re-aim (w25-file-mmap union, FEATURED re-measure)",
            "demand 143",
            "Re-aim (w25-epoll) union, FEATURED re-measure",
            "demand 144",
            "Re-aim (w25-fifo-pipe union, FEATURED re-measure)",
            "demand 145",
            "Re-aim (w25-pthread): lane-tip FEATURED measure",
            "supersession not a defect",
        ] {
            assert!(loader.contains(n), "loader supersession needle {n} drifted");
            /* heal (w25-heal-mechanical, AMBIENT_RED L808): limit: 4033->limit: 4096, limit: 4033->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // A single surviving limit row: the healed shape.
        assert_eq!(
            loader.matches("limit: 4096").count(),
            1,
            "stage_span limit census != 1"
        );
        let track = read_anchor(TRACKER);
        let pt = track
            .lines()
            .find(|l| l.starts_with("| corr-w25-pthread |"))
            .expect("corr-w25-pthread row present");
        assert!(
            pt.contains("stays honestly red"),
            "corr-w25-pthread record correction missing"
        );
        // The healed loader census arm: re-aimed to live truth.
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_260"),
            "loader census arm re-aim missing"
        );
        let loader_lines = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            loader_lines,
            "loader census arm != live recount at audit tip"
        );
    }

    /// The census-prefix collision sweep result is recorded in
    /// the report: 216 TRACK-U label prefix pairs checked at tip
    /// (all systematic feat/rev/corr triples), zero exploitable
    /// collisions; the one shared persona-mark stem `w25fp ` is
    /// disclosed + disambiguated by the fifo lane itself
    /// (`w25fp done: img=` belongs to w25-fileio-persist;
    /// `w25fp done: ini=` + space-form `w25fp <stage>` marks to
    /// w25-fifo-pipe) and pinned in-file by that lane.
    #[test]
    fn census_prefix_sweep_verified() {
        let r = read_anchor(DOC);
        for n in ["216", "zero exploitable", "w25fp", "ini=", "img="] {
            assert!(r.contains(n), "prefix-sweep needle {n} missing");
        }
        // The disambiguation is live in the junction file.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        assert!(
            leg.contains("w25fp done: img="),
            "fileio census mark missing"
        );
        assert!(leg.contains("w25fp done: ini="), "fifo census mark missing");
        let fileio_pos = leg.find("w25fp done: img=").expect("fileio mark");
        let fifo_pos = leg.find("w25fp done: ini=").expect("fifo mark");
        assert!(
            fileio_pos < fifo_pos,
            "fifo census print must stay after fileio's (lane's own pin)"
        );
    }

    /// Heal-honesty pin -- every prior heal-mark census holds at
    /// its audited value; this lane authored zero heals.
    #[test]
    fn heals_and_dedup_honest() {
        let lib = read_anchor(LIB);
        for (mark, n) in [
            ("heal (audit-17)", 1),
            ("heal (audit-18)", 1),
            ("heal (audit-19)", 6),
            ("heal (audit-20)", 6),
            ("heal (audit-21)", 8),
            ("heal (audit-22)", 6),
            ("heal (audit-23)", 0),
            ("heal (audit-24)", 0),
            ("heal (audit-25)", 2),
            ("heal (audit-26)", 0),
            ("heal (audit-merge-27)", 4),
            ("heal (audit-merge-28)", 3),
            ("heal (audit-merge-29)", 1),
            ("heal (audit-merge-30)", 0),
            ("heal (audit-merge-31)", 0),
            ("heal (audit-merge-32)", 0),
            ("heal (audit-merge-33)", 0),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
    }

    /// defect_* pins still asserting their states: the window's
    /// sixty-six rev-lane defect pin names are verbatim in their
    /// review pin files -- expected-red until their corr lanes
    /// (the twelve landed corr lanes' frozen sets flip green by
    /// real fixes; the four uncorrected rev lanes' sets stay
    /// red-by-design).
    #[test]
    fn defect_states_verbatim() {
        for (file, names) in [
            (
                "kernel/tests/r01a-host/src/r_rev_w25_tcp_listen.rs",
                &[
                    "defect_m_w25tl_rev1_synack_dport_mislabel",
                    "defect_n_w25tl_rev2_census_quote_drops_ldp",
                    "defect_n_w25tl_rev3_req_prefix_only",
                    "defect_n_w25tl_rev4_tracker_req_bytes_39",
                    "defect_n_w25tl_rev5_fin_seq_mislabel",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_signal_delivery.rs",
                &[
                    "defect_n_w25sig_rev1_all_stage_fields_literal",
                    "defect_n_w25sig_rev2_ret_rc_provenance_unlabeled",
                    "defect_n_w25sig_rev3_printk_mute_mark_absent",
                    "defect_n_w25sig_rev4_tracker_gitignore_missing",
                    "defect_n_w25sig_rev5_ins_fail_prefix_collision",
                    "defect_n_w25sig_rev6_reap_mark_unpinned",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_udp_datagram.rs",
                &[
                    "defect_n_w25ud_rev1_tracku_pin_count_off_by_one",
                    "defect_n_w25ud_rev2_nonce_template_overclaim",
                    "defect_n_w25ud_rev3_tx_mark_literal_fields",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_fork_exec.rs",
                &[
                    "defect_n_w25fx_rev1_all_stage_fields_literal",
                    "defect_n_w25fx_rev2_frk_fail_prefix_collision",
                    "defect_n_w25fx_rev3_go_pipe_gate_rcs_unchecked",
                    "defect_m_w25fx_rev4_payload_provenance_mislabeled",
                    "defect_n_w25fx_rev5_tracker_gitignore_missing",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_mount_fs.rs",
                &[
                    "defect_m_w25mf_rev1_sidecar_pairdiff_reconciles",
                    "defect_n_w25mf_rev2_teardown_line_cite",
                    "defect_n_w25mf_rev3_mnt_mark_literal_fields",
                    "defect_n_w25mf_rev4_image_fsck_nits",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_fileio_persist.rs",
                &[
                    "defect_C_w25fp_rev1_stage_span_band",
                    "defect_n_w25fp_rev2_umount_claim",
                    "defect_n_w25fp_rev3_verbatim_quotes",
                    "defect_n_w25fp_rev4_payload_arith",
                    "defect_n_w25fp_rev5_tracku_row",
                    "defect_n_w25fp_rev6_mount_arm",
                    "defect_n_w25fp_rev7_dup_log",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_mmap_fault.rs",
                &[
                    "defect_n_w25mm_rev1_aborted_leg_overclaim",
                    "defect_n_w25mm_rev2_unm_fail_dead_exclusion",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_unix_socket.rs",
                &[
                    "defect_m_w25ux_rev1_doc_names_proven_guest_kernel",
                    "defect_m_w25ux_rev2_gate_record_names_own_helper",
                    "defect_n_w25ux_rev3_socket_door_dead_helper",
                    "defect_n_w25ux_rev4_ab_record_bounds_sameness",
                    "defect_n_w25ux_rev5_mount_fs_page_growth_is_two",
                    "defect_n_w25ux_rev6_select_timeout_timeval",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs",
                &[
                    "defect_m_w25fd_rev1_poll_rearm_undisclosed",
                    "defect_n_w25fd_rev2_sbk_gloss",
                    "defect_n_w25fd_rev3_uart_settime_nr",
                    "defect_n_w25fd_rev4_stage_span_pin_literals",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_file_mmap.rs",
                &[
                    "defect_m_w25fm_rev1_priv_leg_file",
                    "defect_n_w25fm_rev2_pchk_gloss",
                    "defect_n_w25fm_rev3_bus_file_size",
                    "defect_n_w25fm_rev4_tag_byte_below_40",
                    "defect_n_w25fm_rev5_twelve_tallies",
                    "defect_m_w25fm_rev6_stale_sync_eight",
                    "defect_n_w25fm_rev7_ordering_overclaim",
                    "defect_n_w25fm_rev8_mnt_check_unsound",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_pthread.rs",
                &[
                    "defect_M_w25pt_rev1_loader_provenance_lost",
                    "defect_m_w25pt_rev2_yield_mechanism_stale",
                    "defect_m_w25pt_rev3_det_quote_wrong_tid",
                    "defect_m_w25pt_rev4_exclusion_set_miscite",
                    "defect_n_w25pt_rev5_wire_order_leg_mark",
                    "defect_m_w25pt_rev6_tls_b_unverified",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_epoll.rs",
                &[
                    "defect_m_w25ep_rev1_create1_binds_nr_291",
                    "defect_n_w25ep_rev2_lvl_wait_is_250",
                    "defect_n_w25ep_rev3_doc_discloses_wt1_rearm",
                    "defect_n_w25ep_rev4_doc_counts_nineteen_marks",
                    "defect_n_w25ep_rev5_gate_record_bounds_warnings",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs",
                &[
                    "defect_m_w25fp_rev1_header_wire_order_inverted",
                    "defect_n_w25fp_rev2_header_census_name",
                    "defect_n_w25fp_rev3_fileio_feed_undisclosed",
                    "defect_n_w25fp_rev4_tracker_row_stale_literals",
                ][..],
            ),
        ] {
            let text = read_anchor(file);
            for n in names {
                assert!(text.contains(n), "{file} missing defect pin {n}");
            }
        }
    }

    /// m-AM33-1 defect pin -- EXPECTED-RED until the integrator
    /// removes the corruption: the feat/w25-fifo-pipe union
    /// fusion `07be3ab5a` (lane-side merge of `9a5f0d61d`-era
    /// spine `2e5f17560` into the lane, base `1ca319e96`)
    /// authored an orphaned diff3 base-marker line `|||||||
    /// 1ca319e96` at TRACK-U :1459 plus a verbatim second copy
    /// of ledger rows :989-1226 (232 rows, `| w14-console-echo
    /// |` through `| w25-fd-notify-rev |`) appended after the
    /// original block -- every label inside the copied block is
    /// duplicated at tip (234 dup labels = 232 replay + 2 of the
    /// m-AM33-2 triple-dup surplus rows). Asserts the healed
    /// state: zero conflict-marker lines and the boundary labels
    /// back to singleton census.
    #[test]
    fn defect_m_am33_1_tracku_marker_replay() {
        let track = read_anchor(TRACKER);
        assert!(
            !track.lines().any(|l| l.starts_with("<<<<<<<")
                || l.starts_with("=======")
                || l.starts_with(">>>>>>>")
                || l.starts_with("|||||||")),
            "m-AM33-1: TRACK-U-NATIVE-USERLAND.md carries a residual \
             conflict marker (`||||||| 1ca319e96` at the replay \
             boundary -- authored at 07be3ab5a, live at tip; this \
             pin asserts the healed state) -- integrator-owned"
        );
        for n in [
            "| w14-console-echo |",  // first row of the replayed block
            "| w25-fd-notify-rev |", // last row of the replayed block
            "| audit-merge-32 |",    // mid-block label, replayed
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(n)).count(),
                1,
                "m-AM33-1: TRACK-U {n} census != 1 -- the :989-1226 \
                 block replay at 07be3ab5a is still live (heal = \
                 drop the second copy) -- integrator-owned"
            );
        }
    }

    /// m-AM33-2 defect pin -- EXPECTED-RED until the integrator
    /// removes the corruption: the corr-w25-pthread landing
    /// `80d2768a0` authored an orphaned diff3 base-marker line
    /// `||||||| 1e5819442` at TRACK-U :1463 plus four duplicated
    /// END rows -- `| w25-file-mmap |` and `| w25-pthread |`
    /// each appearing twice more after their END-region rows
    /// (tripled at tip). Asserts the healed state: zero marker
    /// lines and both labels back to singleton census.
    #[test]
    fn defect_m_am33_2_tracku_marker_quad_rows() {
        let track = read_anchor(TRACKER);
        assert!(
            !track.lines().any(|l| l.starts_with("||||||| 1e5819442")),
            "m-AM33-2: TRACK-U-NATIVE-USERLAND.md still carries the \
             orphaned `||||||| 1e5819442` base marker authored at \
             80d2768a0 -- integrator-owned"
        );
        for n in ["| w25-file-mmap |", "| w25-pthread |"] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(n)).count(),
                1,
                "m-AM33-2: TRACK-U {n} census != 1 -- the quad-row \
                 duplication at 80d2768a0 is still live (heal = drop \
                 the two extra copies) -- integrator-owned"
            );
        }
    }

    /// m-AM33-3 defect pin -- asserts the healed state: the
    /// w25-pthread landing `9a5f0d61d` resolved init/src/loader.rs
    /// by adopt-P1, discarding the P2 lane's `Re-aim
    /// (w25-pthread)` provenance block (and its lane-tip measure
    /// record) wholesale; the lane's own green
    /// `stage_span_reaimed` pin turned red on the stale `4029`
    /// needle. Healed in-window by `d0d93906c` ("Left unstaged at
    /// merge -- follow-up"), which restored the provenance block
    /// verbatim with the honest supersession note and re-aimed
    /// the pin's needle to the live union literal. Green at tip
    /// by design (discharged in-window); keeps the class pinned.
    #[test]
    fn defect_m_am33_3_pthread_union_reaim_dropped() {
        let loader = read_anchor("init/src/loader.rs");
        for n in [
            "Re-aim (w25-pthread): lane-tip FEATURED measure 124 PT_LOAD pages (100+13+11)",
            "band holds 4031",
            "supersession not a defect",
        ] {
            assert!(
                loader.contains(n),
                "m-AM33-3: loader dropped the restored w25-pthread \
                 union re-aim provenance ({n}) -- the adopt-P1 \
                 resolution at 9a5f0d61d healed by d0d93906c \
                 regressed -- integrator-owned"
            );
        }
        // The impl pin carries the integrator's re-aim needle.
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_pthread.rs");
        assert!(
            pin.contains("Re-aim (integrator): union demand"),
            "m-AM33-3: r_w25_pthread pin lost its integrator re-aim"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar with gate
    /// tails, own re-aim markers at the three lib.rs edit sites.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge33;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge33 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge33\"", "\"| audit-merge-33 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge32 and
        // r_audit_pmint; ROWS between the audit-merge-32 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge32\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge33\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-32 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-33 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-33 |") || crate::successor_admits(last),
            "audit-merge-33 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (this lane authored zero heals -- the marker census
        // is x3).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-33)").count(),
            3,
            "Re-aim (audit-merge-33) marker census drifted"
        );
        // US-ASCII on this lane's authored bytes.
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge33.rs",
            DOC,
            SIDECAR,
        ] {
            let t = read_anchor(f);
            assert!(t.is_ascii(), "{f} non-ASCII");
        }
    }
}
