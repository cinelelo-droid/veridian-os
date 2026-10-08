//! r_fabric_hygiene — lane fabric-hygiene (feat/fabric-hygiene),
//! Track U wave C item C2: the fabric hygiene tail — three bounds
//! re-derived against measured truth at the merged tip.
//!
//!   * tmpfs (`measured-and-kept`): 8 files / 64 KiB arena / 8 KiB
//!     slice stay — organic live peak is ≤7 files (assistant ≤4 +
//!     foreign ≤3, measured `df tmpfs slots=3/8`), the largest
//!     legitimate single file is the 8192-byte transcript (equal to
//!     TMPFS_FILE_CAP to the byte), and the exhaust evidence legs
//!     calibrate `too-many-files`/`file-too-large` to exactly these
//!     numbers — a raise would de-calibrate evidence, not serve
//!     demand.
//!   * pm BUDGET (`still-impossible-with-reason`): re-surveyed —
//!     `UntypedMemory.watermark` remains `pub(crate)` kernel state,
//!     the syscall alphabet carries no query op, telemetry/inventory
//!     pages hold no untyped datum, and init-side accounting is
//!     unsound (10 `grant_untyped: true` domains share and draw on
//!     the bootstrap untyped). BUDGET's wire surface is band
//!     occupancy — the honest binding bound. No faked number.
//!   * registry (`measured-and-kept`): `MAX_SERVICES = 32` stays —
//!     every lease path is `count`-relative (tombstone eviction,
//!     scope reclaim, sweep bounds all scale), the badge-0 writer
//!     census caps live names at ≤8 (+≤8 tombstones ≈16 < 32), so a
//!     lift would be aspirational, not measured.
//!   * `| fabric-hygiene |` is the TRACK-U END row;
//!     `kernel/logs/solo-integration/fabric-hygiene.cmd.txt` holds
//!     the verbatim gate tails; the doc is
//!     `docs/tracku/FABRIC-HYGIENE.md`. No ABI moved — no §13 row.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TMPFS: &str = "tmpfs/src/main.rs";
    const FILEREADER: &str = "user/filereader/src/main.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASSIST_CONTRACT: &str = "shared/src/assist_contract.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (merge fabric-hygiene): door moved init→pm
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const LOADER: &str = "init/src/loader.rs";
    const UNTYPED: &str = "kernel/src/cap/untyped.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const LIBVERIDIAN_IPC: &str = "libveridian/src/ipc.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/FABRIC-HYGIENE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fabric-hygiene.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-stripped needle match (r_u2's helper, verbatim).
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice the flat body of `sig`'s fn (r_u2's helper, verbatim).
    fn fn_body(src: &str, sig: &str) -> String {
        let f = flat(src);
        let i = f.find(sig).expect("fn signature drifted");
        f[i..].to_string()
    }

    /// C2.1: the tmpfs bounds stand verbatim AND the measurement that
    /// backs them is pinned: organic demand ≤7 live files (assistant
    /// `MAX_HISTORY_FILES = 4` + the documented ≤3 foreign footprint),
    /// per-file organic ceiling = `ASSIST_MAX_TRANSCRIPT_BYTES = 8192`
    /// == `TMPFS_FILE_CAP`, and the filereader exhaust legs stay
    /// calibrated to the bound (fr_big saturates 8192; fr_1..fr_8
    /// reach `too-many-files` at the seventh create).
    #[test]
    fn tmpfs_bounds_measured() {
        let t = flat(&read_anchor(TMPFS));
        for needle in [
            "constTMPFS_ARENA_BYTES:usize=64*1024;",
            "constTMPFS_MAX_FILES:usize=8;",
            "constTMPFS_FILE_CAP:usize=TMPFS_ARENA_BYTES/TMPFS_MAX_FILES;",
        ] {
            assert!(t.contains(needle), "tmpfs bound `{needle}` drifted");
        }
        // Organic demand pins: the assistant's own-namespace history
        // bound and the transcript cap — the largest legitimate file.
        let a = flat(&read_anchor(ASSISTANT));
        assert!(
            a.contains("constMAX_HISTORY_FILES:usize=4;"),
            "assistant own-file bound drifted — re-measure organic peak"
        );
        assert!(
            a.contains("constTRANSCRIPT_MAX:usize=ac::ASSIST_MAX_TRANSCRIPT_BYTESasusize;"),
            "transcript cap wire drifted"
        );
        let ac = flat(&read_anchor(ASSIST_CONTRACT));
        assert!(
            ac.contains("pubconstASSIST_MAX_TRANSCRIPT_BYTES:u32=8192;"),
            "transcript cap = 8192 == TMPFS_FILE_CAP — the slice is sized to it"
        );
        // Evidence calibration pins: the exhaust legs must keep
        // proving `file-too-large` at 8192 and `too-many-files` at
        // the eighth slot — re-derive these if the bound ever moves.
        let fr = flat(&read_anchor(FILEREADER));
        for needle in ["\"fr_big.tmp\"", "\"fr_1.tmp\"", "\"fr_8.tmp\""] {
            assert!(fr.contains(needle), "exhaust leg lost `{needle}`");
        }
    }

    /// C2.2: the impossibility stands — no init-readable untyped
    /// watermark exists on any surface. Pinned so a faked number can
    /// never be smuggled in: the watermark field stays `pub(crate)`,
    /// the syscall alphabet carries no untyped/query op, the
    /// telemetry page stays counters-only, the shared bootstrap
    /// untyped stays minted to all grant_untyped domains (init-side
    /// accounting would undercount), and the BUDGET contract still
    /// names the honest limit verbatim.
    #[test]
    fn budget_still_has_no_untyped_surface() {
        let u = flat(&read_anchor(UNTYPED));
        assert!(
            u.contains("pub(crate)watermark:u64,"),
            "untyped watermark left the crate — survey BUDGET again"
        );
        // The syscall alphabet: no op may query untyped pressure.
        let abi = read_anchor(SYSCALL_ABI);
        for line in abi.lines() {
            let l = line.trim_start();
            if l.starts_with("pub const SYS_") && !l.contains("SYS_ERR") {
                let name_end = l.find(':').unwrap_or(l.len());
                let name = &l[..name_end];
                for forbidden in ["UNTYPED", "WATERMARK", "QUERY", "FREE_MEM", "USAGE"] {
                    assert!(
                        !name.contains(forbidden),
                        "syscall `{name}` looks like an untyped query — \
                         BUDGET's impossibility must be re-surveyed"
                    );
                }
            }
        }
        // Telemetry page stays counters-only — no memory datum.
        let abi_flat = flat(&abi);
        for field in [
            "pubcontext_switches:AtomicU64,",
            "pubsyscall_count:AtomicU64,",
            "pubpage_faults:AtomicU64,",
            "pubcpu_ticks:AtomicU64,",
        ] {
            assert!(
                abi_flat.contains(field),
                "telemetry counter `{field}` drifted"
            );
        }
        // Init-side accounting is unsound: the bootstrap untyped is
        // minted ALL-rights into every grant_untyped domain spec, and
        // domains draw on it themselves (tmpfs's scratch TCB retype).
        let l = flat(&read_anchor(LOADER));
        assert_eq!(
            l.matches("grant_untyped:true,").count(),
            10,
            "grant_untyped domain census drifted — re-derive the shared-pool argument"
        );
        // Re-aim (corr-probe-death-siblings): tmpfs's only bootstrap-
        // untyped draw was the scratch-probe retype feeding the
        // retired dead-holder sweep — it no longer retypes at all.
        let t = flat(&read_anchor(TMPFS));
        assert!(
            !t.contains("CSPACE_BOOTSTRAP_UNTYPED_SLOT"),
            "tmpfs's scratch-probe retype returned"
        );
        // Spawned programs still carry no retype authority.
        let d = flat(&read_anchor(SPAWN_DOOR));
        assert!(
            d.contains("grant_untyped:false,"),
            "spawned programs gained untyped authority"
        );
        // The contract still names the honest limit: band occupancy
        // is the entire wire figure; the watermark comment stands.
        for needle in [
            "NOuntypedwatermarkonthewire",
            "pubconstSPAWN_BUDGET_ROW_WORDS:usize=6;",
        ] {
            assert!(
                d.contains(needle) || flat(&read_anchor(SPAWN_CONTRACT)).contains(needle),
                "BUDGET contract lost `{needle}`"
            );
        }
        assert!(
            flat(&read_anchor(SPAWN_CONTRACT)).contains("NOinit-readablesurface"),
            "spawn contract dropped the no-readable-surface note"
        );
    }

    /// C2.3: `MAX_SERVICES = 32` stands and the death-lease shape is
    /// count-relative end to end — a table past 32 is mechanically
    /// safe (every path binds `count`; tombstones drain before live
    /// probes; a same-name tombstone claim consumes no slot). The
    /// writer census is closed: REGISTER is badge-0 only, so the
    /// ≤8-name live set + ≤8 tombstones stays under 32 at ≥2×.
    #[test]
    fn registry_bound_is_count_relative() {
        let r = flat(&read_anchor(REGISTRY));
        assert!(
            r.contains("constMAX_SERVICES:usize=32;"),
            "MAX_SERVICES drifted — re-aim here and in r_u2 / r_v_audit1"
        );
        for needle in [
            "ifself.count>=MAX_SERVICES{",
            "self.services[i]=self.services[self.count-1];",
            "(0..self.count)",
            "constSWEEP_BUDGET:usize=4;",
            "constTOMBSTONE_TID:u64=u64::MAX;",
            "fnclaim_tombstone(&mutself,i:usize,cap:u64,owner_tid:u64,boot_class_only:bool,member:[u8;16],member_tid:u64,)", // Re-aim (registry-tidpin): +member arg // Re-aim (corr-registry-2-r1): +member_tid arg
            "fnsweep_bounded(&mutself)",
            "fnsweep_dead(&mutself",
        ] {
            assert!(r.contains(needle), "lease path lost `{needle}`");
        }
        // Capacity leg drains tombstones before spending live probes.
        let sd = fn_body(&read_anchor(REGISTRY), "fnsweep_dead(&mutself)");
        let tomb = sd.find("self.services[i].2==TOMBSTONE_TID").unwrap();
        let probe = sd.find("tcb_bind_thread").unwrap();
        assert!(tomb < probe, "tombstone eviction must precede live probes");
        // Closed writer class: badged (spawned) callers are refused.
        assert!(
            r.contains("ifout.badge!=0{status=5;"),
            "REGISTER badge-0 gate drifted — the name census is no longer closed"
        );
        // Name census: six loader specs + pm + llm_agent ≤ 8.
        let l = flat(&read_anchor(LOADER));
        assert_eq!(
            l.matches("service:Some(DomainServiceSpec").count(),
            6,
            "service-spec census drifted — re-derive the ≤8-name bound"
        );
        let sc = flat(&read_anchor(SPAWN_CONTRACT));
        assert!(
            sc.contains("pubconstSPAWN_SERVICE_NAME:&str=\"pm\";"),
            "pm's registered name drifted"
        );
        let ipc = flat(&read_anchor(LIBVERIDIAN_IPC));
        assert!(
            ipc.contains("pubconstOP_REGISTER:u64=1;"),
            "registry wire drifted"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, MODS/ROWS members
    /// admitted sorted, ledger row at END, doc + sidecar present.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_fabric_hygiene;"
                || crate::successor_admits(last_mod.trim()),
            "r_fabric_hygiene decl missing from lib.rs"
        );
        assert!(
            crate::successor_admits("pub mod r_fabric_hygiene"),
            "MODS missing"
        );
        assert!(
            crate::successor_admits("| fabric-hygiene |"),
            "ROWS missing"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| fabric-hygiene |") || crate::successor_admits(last),
            "fabric-hygiene must be the ledger END row"
        );
        assert!(repo_root().join(DOC).exists(), "doc missing");
        let sc = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH:", "VERDICT:", "GATES:", "test result"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }

    /// This lane's own sorted inserts + re-derived cells in lib.rs
    /// carry the `Re-aim (fabric-hygiene)` marker: MODS + ROWS +
    /// the END decl = 3.
    #[test]
    fn reaim_marker_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (fabric-hygiene)").count(),
            3,
            "lib.rs re-aim marker census drifted"
        );
    }
}
