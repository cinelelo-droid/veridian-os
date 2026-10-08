//! r_door_3 — lane door-3 (corr/door-3): corrective closing
//! audit-door-2's sole defect plus dispositions for its six
//! latent/note findings.
//!
//!   * F-DOOR2-3 (minor) CLOSED — `spawn_pull_word` now classifies
//!     pull sentinels under `door_contract`'s EXACT-WORD rule
//!     (`w == SPAWN_OP_DONE || w == SPAWN_OP_ERR`, never the
//!     class-band split), AND `decode_name` refuses sentinel-shaped
//!     names at the mint gate — the packed field words ride the
//!     STATUS/LIST pull verbatim, so a bare `0x77`/`0x78` field word
//!     (a program literally named `w`/`x`, or `w`/`x` final at a
//!     word's byte 0) is unmintable instead of forever-lapsing its
//!     `spawn_wait` (the `d3_wire_name_ok` F-VFS-1-2 precedent —
//!     derived from the constants, typed `malformed` refusal).
//!   * Latents pinned: F-DOOR2-1/-2 (kernel zero-fill +
//!     declared-length copy bound), F-DOOR2-4 (registry_srv twin
//!     confined to bootcheck.elf's `.registry_srv.text`).
//!   * Notes disposed in `docs/corr/DOOR3-CORRECTIVE.md`: F-DOOR2-5
//!     (documented deferral), F-DOOR2-6 (trusted producer),
//!     F-DOOR2-7 (display-only tag table).
//!   * `| door-3 |` is the END ledger row and
//!     `kernel/logs/solo-integration/door-3.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door-3.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/corr/DOOR3-CORRECTIVE.md";
    const URT: &str = "userland_rt/src/lib.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// F-DOOR2-3 half 1 — the pull classifier is exact-word: only a
    /// word that IS `SPAWN_OP_DONE`/`SPAWN_OP_ERR` whole terminates
    /// the pull; a word merely naming the class in its low 32 is
    /// DATA. The old `spawn_reply_split` class-band match is gone
    /// from the classifier (request-level replies still class-band —
    /// `spawn_wait`'s tail decode is untouched).
    #[test]
    fn exact_word_classifier() {
        let urt = flat(&read_anchor(URT));
        assert!(
            urt.contains(
                "pubfnspawn_pull_word(w:u64)->PullWord{ifis_lapse_word(w){PullWord::Lapsed}elseifw==spawn_contract::SPAWN_OP_DONE||w==spawn_contract::SPAWN_OP_ERR{PullWord::Sentinel}else{PullWord::Data}}"
            ),
            "spawn_pull_word exact-word classifier shape changed"
        );
        assert!(
            !urt.contains(
                "let(class,_)=spawn_contract::spawn_reply_split(w);ifclass==spawn_contract::SPAWN_OP_DONE"
            ),
            "class-band sentinel match back — F-DOOR2-3 regressed"
        );
        // The contract's pull-wire ruling the classifier now rides.
        let dc = read_anchor("shared/src/door_contract.rs");
        assert!(
            dc.contains("exact-word"),
            "door_contract lost the exact-word ruling"
        );
        assert!(
            dc.contains("word == err_class"),
            "door_contract's door_err_exact moved"
        );
        // Request-level/tail replies remain class-band — the contract
        // rules only the pull stream.
        let urt_src = read_anchor(URT);
        assert!(
            urt_src.contains("let (tc, tcode) = spawn_contract::spawn_reply_split(tail);"),
            "spawn_wait tail decode moved"
        );
    }

    /// F-DOOR2-3 half 2 — the mint gate: `decode_name` refuses a name
    /// whose packed field word IS a pull sentinel (or a lapse word) —
    /// the set derives from the constants (`sc::SPAWN_OP_DONE` /
    /// `sc::SPAWN_OP_ERR` / `is_lapse_word`), never a hand-list.
    #[test]
    fn sentinel_names_unmintable() {
        let door = read_anchor(DOOR);
        assert!(
            door.contains("use veridian_shared::syscall_abi::{is_lapse_word, SYS_CALL};"),
            "spawn_door lost the is_lapse_word import"
        );
        let start = door
            .find("fn decode_name(words: &[u64; 8], out: &mut [u8; 32]) -> Option<usize> {")
            .expect("decode_name gone");
        let end = door[start..]
            .find("\nfn ")
            .map(|i| start + i)
            .expect("decode_name has no following fn");
        let body = &door[start..end];
        assert!(
            body.contains("w == sc::SPAWN_OP_DONE || w == sc::SPAWN_OP_ERR || is_lapse_word(w)"),
            "decode_name lost the sentinel-name refusal"
        );
        // The refusal iterates the packed field words, not the
        // decoded bytes — it is placed AFTER the charset loop and
        // before the copy-out.
        let gate = body
            .find("for &w in &words[1..5]")
            .expect("sentinel-word scan gone");
        let copy = body
            .find("out[..len].copy_from_slice(&field[..len]);")
            .expect("copy-out moved");
        assert!(gate < copy, "sentinel gate must precede the copy-out");
        // Exactly one `Some(len)` — the refusal returns `None` on
        // every path (r_rev_spawn_runv_r1's single-exit pin shape).
        assert_eq!(
            body.matches("Some(len)").count(),
            1,
            "decode_name gained a second Some(len) exit"
        );
        // decode_name census unchanged: def + RUN + RUNV.
        assert_eq!(
            door.matches("decode_name(").count().to_string(),
            crate::current_value("census:spawn_door_decode_name_refs"),
            "decode_name census drifted"
        );
    }

    /// The model check: under the exact-word rule a class-band word
    /// (`0x77` in the low 32 with a nonzero high 32 — a typed ERR, a
    /// pid, a state|code row word) is DATA; the bare word is still
    /// the sentinel — which is exactly why the mint gate, not the
    /// classifier, retires the collision for a name whose packed
    /// word IS the bare sentinel.
    #[test]
    fn exact_word_model_check() {
        #[derive(PartialEq, Debug)]
        enum PW {
            Data,
            Sentinel,
            Lapsed,
        }
        // Mirrors userland_rt::spawn_pull_word's merged shape.
        let classify = |w: u64| {
            if w >= u64::MAX - 19 {
                PW::Lapsed
            } else if w == 0x78 || w == 0x77 {
                PW::Sentinel
            } else {
                PW::Data
            }
        };
        // Bare sentinels still terminate — note 119/120 ARE the
        // bare `0x77`/`0x78` words (a pid can never reach them:
        // `PROC_TABLE_MAX` is 20).
        assert_eq!(classify(0x77), PW::Sentinel);
        assert_eq!(classify(0x78), PW::Sentinel);
        assert_eq!(classify(119u64), PW::Sentinel);
        assert_eq!(classify(120u64), PW::Sentinel);
        // Class-band words that are NOT the bare sentinel are data:
        // a typed ERR (0x77 | code<<32) or any word naming the class
        // in its low 32 with nonzero high bits.
        assert_eq!(classify(0x77 | (1u64 << 32)), PW::Data);
        assert_eq!(classify(0x78 | (5u64 << 32)), PW::Data);
        assert_eq!(classify(u64::MAX), PW::Lapsed);
        assert_eq!(classify(u64::MAX - 1), PW::Lapsed);

        // The mint-gate model: pack a name the wire way (LE bytes
        // into the 4 field words) and apply decode_name's refusal.
        let pack = |name: &str| -> [u64; 4] {
            let mut words = [0u64; 4];
            for (i, &b) in name.as_bytes().iter().enumerate() {
                words[i / 8] |= (b as u64) << (8 * (i % 8));
            }
            words
        };
        let mint_ok = |words: &[u64; 4]| {
            !words
                .iter()
                .any(|&w| w == 0x78 || w == 0x77 || w >= u64::MAX - 19)
        };
        // The finding's reachable collision class: `w`, `x`, and
        // `w`/`x` final at a word's byte 0 (`len-1 ≡ 0 mod 8`) —
        // every one packs a bare sentinel field word.
        for name in ["w", "x", "abcdefghw", "abcdefghijklmnopx"] {
            assert!(
                !mint_ok(&pack(name)),
                "{name}: sentinel-shaped name still mintable"
            );
        }
        // `w`/`x` NOT at a byte-0 offset is fine — the sentinel must
        // occupy the FULL word.
        assert!(mint_ok(&pack("aw")));
        assert!(mint_ok(&pack("wx")));
        assert!(mint_ok(&pack("ls")));
        assert!(mint_ok(&pack("fetch")));
        // Why the classifier alone cannot fix it: the packed "w"
        // word IS the bare sentinel — both rules classify it
        // Sentinel. The mint gate is the load-bearing half.
        assert_eq!(classify(pack("w")[0]), PW::Sentinel);
        assert_eq!(pack("x")[0], 0x78);
    }

    /// Row-shape bound: under the exact-word rule only the name
    /// field could stage a bare sentinel — the pid word is bounded
    /// by `PROC_TABLE_MAX` (20 < 0x77) and the state word is
    /// `state | code<<32` with `state` ∈ 1..=4 (the low 32 can never
    /// be 0x77/0x78). The mint gate covers the sole remaining field.
    #[test]
    fn row_shape_bounds_collision_class() {
        let sc = read_anchor("shared/src/spawn_contract.rs");
        for needle in [
            "pub const SPAWN_ROW_WORDS: usize = 6;",
            "pub const SPAWN_STATE_LIVE: u64 = 1;",
            "pub const SPAWN_STATE_FAULTED: u64 = 4;",
            "pub const SPAWN_OP_ERR: u64 = 0x77;",
            "pub const SPAWN_OP_DONE: u64 = 0x78;",
        ] {
            assert!(sc.contains(needle), "spawn_contract missing {needle}");
        }
        let pt = read_anchor("pm/src/proc_table.rs");
        assert_eq!(pt.matches("PROC_TABLE_MAX: usize = 20").count(), 1);
        assert!(pt.contains("row.state | (row.exit_status << 32)"));
        // The NEXT arm's terminator is still the bare DONE word.
        let door = read_anchor(DOOR);
        assert!(
            door.contains("sc::spawn_reply(sc::SPAWN_OP_DONE, 0)"),
            "NEXT pull terminator moved"
        );
    }

    /// F-DOOR2-1/-2 latent guard — the kernel zero-fills every
    /// message's word array and copies only the declared
    /// `extra_words`, so under-declared v1/v2 ops (pm RUN/STATUS/
    /// KILL/NEXT/BUDGET, registry NOTIFY_EXIT) always read 0 in the
    /// undeclared tail and land on the existing typed refusals.
    #[test]
    fn latent_zero_fill_guard() {
        let msg = read_anchor("kernel/src/ipc/message.rs");
        assert!(
            msg.contains("words: [0; MAX_MSG_WORDS],"),
            "MessageRegisters lost zero-fill — re-audit F-DOOR2-1/-2"
        );
        assert!(
            msg.contains("let mut msg = Self::empty();"),
            "one_word no longer zero-fills the tail"
        );
        let sc = read_anchor("kernel/src/syscall/mod.rs");
        assert_eq!(
            sc.matches("let dst_words = &mut msg.words[1..(1 + extra_words)];")
                .count(),
            4, /* Re-aim (merge-corr-ipc-fase3): +1 — SYS_REPLY arm declared-length copy bound */
            "declared-length copy bound moved (SYS_SEND + SYS_CALL) — re-audit F-DOOR2-1/-2"
        );
        assert_eq!(
            // Re-aim (ipc-fase1): each of SYS_SEND + SYS_CALL now has a
            // buffered-envelope leg and a legacy leg — both publish the
            // same declared length, 2→6 sites.
            sc.matches("msg.info.length = 1 + extra_words;").count(),
            8, /* Re-aim (merge-corr-ipc-fase3): +2 — SYS_REPLY envelope + reply_recv leg */
            /* Re-aim (ipc-fase2): +2 — NBSEND buffered+legacy legs */
            "declared-length publication moved"
        );
    }

    /// F-DOOR2-4 latent guard — the divergent registry_srv twin lives
    /// only inside `bootcheck.elf` (`.registry_srv.text`); no
    /// production door source references it, so its Send-leg relay /
    /// scope-blindness can never serve a production client.
    #[test]
    fn registry_srv_bootcheck_confined() {
        let bc = read_anchor("bootcheck/src/lib.rs");
        assert!(
            bc.contains("pub mod payload_registry;"),
            "registry_srv twin moved out of bootcheck — re-audit F-DOOR2-4"
        );
        for d in [
            "pm/src",
            "registry/src",
            "tmpfs/src",
            "vfs_server/src",
            "console/src",
            "assistant/src",
            "shell/src",
            "init/src",
            "libveridian/src",
            "userland_rt/src",
            "kernel/src",
        ] {
            let dir = repo_root().join(d);
            for e in std::fs::read_dir(&dir).unwrap_or_else(|_| panic!("{d} unreadable")) {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    assert_eq!(
                        t.matches("registry_srv").count() + t.matches("payload_registry").count(),
                        0,
                        "{p:?}: production source references the bootcheck twin — F-DOOR2-4 no longer confined"
                    );
                }
            }
        }
    }

    /// Report pins: the corr doc carries every finding's disposition.
    #[test]
    fn report_sections() {
        let r = read_anchor(REPORT);
        for needle in [
            "F-DOOR2-3",
            "F-DOOR2-1",
            "F-DOOR2-2",
            "F-DOOR2-4",
            "F-DOOR2-5",
            "F-DOOR2-6",
            "F-DOOR2-7",
            "exact-word",
            "CLOSED",
            "latent",
            "zero-fill",
            "bootcheck",
            "spawn_pull_word",
            "decode_name",
        ] {
            assert!(r.contains(needle), "DOOR3-CORRECTIVE.md missing {needle}");
        }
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
        // Re-aim (rev-door-3-1): the END decl admits a successor
        // through the MODS hatch (r_rev_door3_1 now holds END).
        assert!(
            last_mod.trim() == "pub mod r_door_3;" || crate::successor_admits(last_mod.trim()),
            "r_door_3 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_door_3\"", "\"| door-3 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door-3 |") || crate::successor_admits(last),
            "door-3 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (door-3)` marker census — 4 in lib.rs (MODS insert,
    /// ROWS insert, END decl block, the `pm/src/spawn_door.rs`
    /// expected_count cell) plus the marked production re-derivations.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (door-3)").count(),
            4,
            "Re-aim (door-3) marker census drifted in lib.rs"
        );
        // The audit pin was re-derived, not deleted.
        let ad = read_anchor("kernel/tests/r01a-host/src/r_audit_door2.rs");
        assert!(
            ad.contains("Re-aim (door-3): F-DOOR2-3 closed"),
            "r_audit_door2 defect pin not re-aimed"
        );
    }
}
