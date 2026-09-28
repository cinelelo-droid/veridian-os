//! Lane `corr/door-3-l1` (r_door_3_l1): closes L-D3R-1 — the latent
//! filed by the merged `rev/door-3-1` review
//! (`docs/audits/REV-DOOR3-1.md`, `docs/corr/DOOR3-CORRECTIVE.md`).
//! The latent: two pull-word producers bypassed `decode_name`'s
//! sentinel mint gate — the delegation-pack seed replay
//! (`pack::mount` → `proc_table::record`) and the BUDGET arm's raw
//! slot words. Sentinel-free today, so not exploitable; a future
//! producer minting a `0x77`/`0x78`/lapse-band-shaped word would
//! silently re-open F-DOOR2-3.
//!
//! Chosen shape — mechanism fix at the single funnel plus a
//! compile-time proof at the unarmed producer:
//!   * `ProcTable::record` is the ONE funnel every proc-row producer
//!     crosses; it now refuses any name whose packed 32-byte field
//!     carries a pull-sentinel word (`name_field_pull_safe` — the
//!     same derived-from-constants ruling `decode_name` applies:
//!     bare `SPAWN_OP_DONE`/`SPAWN_OP_ERR` or the kernel lapse
//!     band). `0` return, no pid consumed, no row minted.
//!   * `pack::mount` treats an unrecordable seed row as mount-domain
//!     failure: FATAL + `halt()` — never serve a partial census.
//!   * `spawn_pool.rs` carries a `const _: ()` proof that every word
//!     `Pull::arm_budget` can stage — totals, band indices, the
//!     {0,1} used flag (bounded by `0..=MAX_SPAWNED_PROGRAMS`), and
//!     every `program_band(i)` field — is pull-sentinel-free; a
//!     layout change that mints a sentinel word fails the build.
//! `spawn_door.rs`/`decode_name` untouched (census-pinned).
//! Ledger `| door-3-l1 |`; commit `door-3-l1: ×N`.

#[cfg(test)]
mod tests {
    use crate::proc_table::ProcTable;
    use crate::source_pins::read_anchor;
    use crate::spawn_contract as sc;
    use crate::spawn_pool::{
        program_band, MAX_SPAWNED_PROGRAMS, PROGRAM_BAND_STRIDE, SPAWNED_STAGE_SLOTS,
        SPAWN_POOL_BASE, SPAWN_POOL_LIMIT,
    };
    use crate::syscall_abi::is_lapse_word;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door-3-l1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const PT: &str = "pm/src/proc_table.rs";
    const POOL: &str = "pm/src/spawn_pool.rs";
    const PACK: &str = "pm/src/pack.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const DELEG: &str = "init/src/pm_delegation.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The guard lives at the single proc-row funnel: `record` calls
    /// `name_field_pull_safe` on the packed field BEFORE assigning a
    /// pid, and the refused set is derived from the same constants
    /// `decode_name` rules on (bare DONE/ERR + lapse band).
    #[test]
    fn funnel_guard_at_record() {
        let pt = read_anchor(PT);
        assert!(
            pt.contains("fn name_field_pull_safe"),
            "proc_table lost the funnel guard"
        );
        let f = flat(&pt);
        for needle in [
            "word==sc::SPAWN_OP_DONE||word==sc::SPAWN_OP_ERR||is_lapse_word(word)",
            "if!name_field_pull_safe(&field){",
            "useveridian_shared::spawn_contractassc;",
            "useveridian_shared::syscall_abi::is_lapse_word;",
        ] {
            assert!(f.contains(needle), "funnel guard shape moved: {needle}");
        }
        let rec = pt.find("pub fn record(").expect("record gone");
        let gate = pt[rec..]
            .find("name_field_pull_safe(&field)")
            .expect("record does not consult the guard");
        let pid = pt[rec..].find("let pid = self.next_pid;").expect("pid gone");
        assert!(gate < pid, "the guard must run before pid assignment");
    }

    /// Behavioral: sentinel-shaped names mint no row and consume no
    /// pid — the F-DOOR2-3 collision class (`len ≡ 1 (mod 8)` ending
    /// `w`/`x`) is refused at the funnel, `.elf` strips first, and
    /// ordinary names still record. `record` returns `0` on refusal.
    #[test]
    fn sentinel_names_refused_at_funnel() {
        let mut t = ProcTable::new();
        // A refused name mints no row and burns no pid. Re-aim
        // (pm-internals-r1-corr): record takes the F-PMINT-2
        // provenance flag — true on every call here (the funnel
        // ruling is provenance-independent).
        assert_eq!(t.record("w", 500, true), 0, "bare 0x77 word must refuse");
        assert_eq!(t.record("x", 500, true), 0, "bare 0x78 word must refuse");
        assert_eq!(t.len(), 0, "refused names minted rows");
        // len ≡ 1 (mod 8) ending `w`/`x` — the exact F-DOOR2-3 class.
        assert_eq!(t.record("registryw", 500, true), 0, "0x77 at word 1");
        assert_eq!(t.record("registryx", 500, true), 0, "0x78 at word 1");
        // The `.elf` strip runs before the guard.
        assert_eq!(t.record("w.elf", 500, true), 0, ".elf strip precedes guard");
        assert_eq!(t.len(), 0);
        // Controls record — including `p`, whose word is bare
        // `SPAWN_OP_HELLO` (0x70): not in the refused class, matching
        // decode_name's ruling exactly.
        let p1 = t.record("registry", 500, true);
        let p2 = t.record("hello.elf", 500, true);
        let p3 = t.record("p", 500, true);
        assert!(p1 != 0 && p2 != 0 && p3 != 0, "clean names refused");
        assert_eq!(p1, 1, "refusals must not consume pids");
    }

    /// The pack seed replay fails loud: an unrecordable seed row is
    /// a mount-domain FATAL + `halt()`, so a partial boot census is
    /// never served as truth.
    #[test]
    fn seed_replay_halts_on_unrecordable() {
        let pack = read_anchor(PACK);
        // Re-aim (pm-internals-r1-corr): record's signature carries
        // the F-PMINT-2 provenance flag — seed replays pass `false`.
        assert!(
            pack.contains("if proc_table::record(name, band_base, false) == 0 {"),
            "seed replay does not check record's refusal"
        );
        let arm = pack
            .find("proc_table::record(name, band_base, false) == 0")
            .expect("seed refusal arm gone");
        let body = &pack[arm..];
        assert!(
            body.contains("FATAL: delegation pack seed row unrecordable — halting")
                && body.contains("halt();"),
            "seed refusal must halt under the mount failure domain"
        );
    }

    /// BUDGET pull words are sentinel-free by a compile-time proof at
    /// the producer (`const _: ()` sweeps the reachable set in
    /// spawn_pool.rs), re-verified here as a host census of exactly
    /// the words `Pull::arm_budget` stages: totals
    /// {MAX_SPAWNED_PROGRAMS, live() ∈ 0..=MAX, PROGRAM_BAND_STRIDE,
    /// SPAWNED_STAGE_SLOTS, SPAWN_POOL_BASE, SPAWN_POOL_LIMIT} plus
    /// per-band {index, is_used() ∈ {0,1}, cnode_slot, tcb_slot,
    /// stage_span.base, stage_span.limit}.
    #[test]
    fn budget_pull_words_const_proven() {
        let pool = read_anchor(POOL);
        for needle in [
            "const fn budget_word_pull_safe(",
            "const _: () = {",
            "program_band(i)",
            "veridian_shared::syscall_abi::is_lapse_word(w)",
        ] {
            assert!(pool.contains(needle), "const proof moved: {needle}");
        }
        // Host census — the same ruling the const proof applies.
        let sentinel =
            |w: u64| w == sc::SPAWN_OP_DONE || w == sc::SPAWN_OP_ERR || is_lapse_word(w);
        // Totals + every bounded runtime value (index/live/is_used).
        for v in 0..=MAX_SPAWNED_PROGRAMS as u64 {
            assert!(!sentinel(v), "budget word {v} is sentinel-shaped");
        }
        for w in [
            PROGRAM_BAND_STRIDE,
            SPAWNED_STAGE_SLOTS,
            SPAWN_POOL_BASE,
            SPAWN_POOL_LIMIT,
        ] {
            assert!(!sentinel(w), "budget total {w} is sentinel-shaped");
        }
        for i in 0..MAX_SPAWNED_PROGRAMS as u64 {
            let band = program_band(i);
            for w in [
                i,
                band.cnode_slot,
                band.tcb_slot,
                band.stage_span.base,
                band.stage_span.limit,
            ] {
                assert!(!sentinel(w), "band {i} word {w} is sentinel-shaped");
            }
        }
    }

    /// The mint gate is untouched: `spawn_door.rs` holds its
    /// census-pinned size and the funnel guard's refused-class
    /// expression is byte-identical (mod whitespace) to
    /// `decode_name`'s — one ruling, two enforcement points.
    #[test]
    fn decode_name_ruling_unchanged() {
        // Re-aim (door-3-l1): this lane reads expected_count for the
        // untouched-door census — central-table user.
        let door = read_anchor(DOOR);
        assert_eq!(
            door.lines().count(),
            crate::expected_count(DOOR),
            "spawn_door.rs drifted — decode_name must stay the mint site"
        );
        let ruling = "w==sc::SPAWN_OP_DONE||w==sc::SPAWN_OP_ERR||is_lapse_word(w)";
        assert!(
            flat(&door).contains(ruling),
            "decode_name's derived-set ruling changed"
        );
        // Every proc-row producer funnels through the gated record:
        // the door's RUN/RUNV commit and the pack seed replay are the
        // only callers, and init's recorder writes pack rows only.
        assert_eq!(door.matches("proc_table::record(").count(), 1);
        assert_eq!(
            read_anchor(PACK).matches("proc_table::record(").count(),
            1
        );
        assert!(
            !read_anchor(DELEG).contains("proc_table::record("),
            "init's record_proc must not bypass the pack"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_door_3_l1;"
                || crate::successor_admits(last_mod.trim()),
            "r_door_3_l1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_door_3_l1\"", "\"| door-3-l1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door-3-l1 |") || crate::successor_admits(last),
            "door-3-l1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }
}
