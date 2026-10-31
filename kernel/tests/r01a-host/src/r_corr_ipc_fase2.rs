// CORRECTIVE leg — lane `ipc-fase2` (IPC Fase 2: the non-blocking
// doors `SYS_NBSEND` row 89 / `SYS_NBRECV` row 90 +
// `SYS_ERR_IPC_WOULD_BLOCK`). Closes both findings of
// `docs/reviews/REVIEW_IPC_FASE2.md` (REVIEW PR #124 against impl
// head, REVISE 0c/1M/1m/0n) at `corr/ipc-fase2` branched off
// `rev/ipc-fase2` (already fused with `wave1/integration` — the
// merge was a no-op):
//
//   F-IPC2-REV-1 (M) — `SYS_ERR_IPC_WOULD_BLOCK = u64::MAX - 21`
//     collided with the fused `SYS_ERR_IRQ_*` band:
//     `SYS_ERR_IRQ_VECTOR` owns `MAX-21` post-corr-exp-irq, so the
//     IPC code aliased an armed IRQ refusal (contract §2 rendered
//     two `MAX-21` rows). Fixed: renumbered to `u64::MAX - 25` —
//     the first free word below the `MAX-21..=24` IRQ band — in
//     both const twins, the contract error table, the ADR, the
//     tracku doc and the sidecar; `LAPSE_BAND_FLOOR` follows the
//     new lowest armed refusal (`SYS_ERR_IRQ_BOUND` →
//     `SYS_ERR_IPC_WOULD_BLOCK`) so `is_lapse_word(WOULD_BLOCK)`
//     classifies again and the lapse class stays closed — words
//     `u64::MAX - 26` and below are free/reserved. The dispatch
//     arms return the const BY NAME so `kernel/src/syscall/mod.rs`
//     carries zero wire drift; the §13 record row names every
//     drifted manifest row and the manifest is re-baked through
//     the gated `--amend` path.
//   F-IPC2-REV-2 (m) — stale row-88-parked claims on an armed row:
//     `PARKED_ROWS = [88]` in `abi_gates` skipped the density check
//     over an allocated row, the lane pin asserted `!contains("=
//     88;")` (red at fused tip), and the ADR/tracku/sidecar text
//     still claimed a reservation. Fixed: `PARKED_ROWS` machinery
//     removed (row 88 is armed by `SYS_IRQ_CONTROL`, A-EXP-IRQ-1 —
//     rows 89/90 armed alongside it, dense 0…90), every parked
//     claim re-aimed to the armed truth.


use crate::source_pins::read_anchor;
use crate::successor_admits;

const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
const ABI_GATES: &str = "kernel/tests/r01a-host/src/abi_gates.rs";
const ADR: &str = "docs/adr/IPC-FASE2.md";
const TRACKU_DOC: &str = "docs/tracku/IPC_FASE2.md";
const LANE_SIDECAR: &str =
    "kernel/logs/solo-integration/ipc-fase2.cmd.txt";
const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE2.md";
const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_ipc_fase2.rs";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const SIDECAR: &str =
    "kernel/logs/solo-integration/corr-ipc-fase2.cmd.txt";
const LANE_DOC: &str = "docs/tracku/CORR_IPC_FASE2.md";

fn flat(src: &str) -> String {
    src.chars().filter(|c| !c.is_whitespace()).collect()
}

/// F-IPC2-REV-1: the would-block word moved off the fused IRQ
/// band — `MAX-25` in both twins, in the contract table and in
/// the live const; `SYS_ERR_IRQ_VECTOR` still owns `MAX-21`.
#[test]
fn corr_rev1_would_block_renumbered_below_irq_band() {
    let sha = read_anchor(SHARED_ABI);
    let abi = read_anchor(KERNEL_ABI);
    for (file, text) in [(SHARED_ABI, &sha), (KERNEL_ABI, &abi)] {
        let f = flat(text);
        assert!(
            f.contains(
                "SYS_ERR_IPC_WOULD_BLOCK:u64=u64::MAX-25"
            ),
            "{file} must declare WOULD_BLOCK at MAX-25"
        );
        assert!(
            !f.contains(
                "SYS_ERR_IPC_WOULD_BLOCK:u64=u64::MAX-21"
            ),
            "{file} still declares the colliding MAX-21"
        );
        // The IRQ band is intact — VECTOR still owns MAX-21.
        assert!(
            f.contains("SYS_ERR_IRQ_VECTOR:u64=u64::MAX-21"),
            "{file}: IRQ band drifted"
        );
        assert!(
            f.contains("SYS_ERR_IRQ_BOUND:u64=u64::MAX-24"),
            "{file}: IRQ band drifted"
        );
    }
    use crate::syscall_abi as sab;
    assert_eq!(
        sab::SYS_ERR_IPC_WOULD_BLOCK,
        u64::MAX - 25,
        "live twin value drifted"
    );
    assert_eq!(
        crate::syscall::SYS_ERR_IPC_WOULD_BLOCK,
        u64::MAX - 25,
        "kernel door value drifted"
    );
    assert!(
        sab::SYS_ERR_IRQ_VECTOR == u64::MAX - 21,
        "IRQ_VECTOR must keep MAX-21"
    );
    let contract = read_anchor(CONTRACT);
    assert!(
        flat(&contract).contains("MAX-25`|`SYS_ERR_IPC_WOULD_BLOCK`|"),
        "contract error table must list WOULD_BLOCK at MAX-25"
    );
    assert!(
        contract.contains("MAX-26"),
        "contract must name MAX-26 as the free/reserved floor"
    );
    // No kernel door still routes a MAX-21 word.
    let dispatch = read_anchor("kernel/src/syscall/mod.rs");
    assert!(
        !flat(&dispatch).contains("MAX-21"),
        "dispatch must reference WOULD_BLOCK by const name only"
    );
}

/// F-IPC2-REV-1 (contested floor): `LAPSE_BAND_FLOOR` follows
/// the renumber — the band is closed at the new lowest armed
/// refusal and `MAX-26` is the first free word below it.
#[test]
fn corr_rev1_floor_follows_the_renumber() {
    use crate::syscall_abi as abi;
    assert_eq!(
        abi::LAPSE_BAND_FLOOR,
        abi::SYS_ERR_NOTIFICATION_UNBADGED, /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_ERR_NOTIFICATION_UNBADGED (MAX-27) -- the floor re-points to the new lowest armed refusal */ /* Re-aim (merge-corr-ipc-fase3): REPLY_LOST at MAX-26 — the new lowest armed refusal */
        "the floor must sit on the lowest armed refusal"
    );
    assert_eq!(
        abi::LAPSE_BAND_FLOOR,
        u64::MAX - 27 /* Re-aim (merge-w13-guest-oom union): u64::MAX - 26 -> u64::MAX - 27 -- LAPSE floor re-points to SYS_ERR_NOTIFICATION_UNBADGED (IPC-FASE4) */, /* Re-aim (merge-corr-ipc-fase3): floor at MAX-26 */
        "floor literal drifted"
    );
    assert!(abi::is_lapse_word(abi::SYS_ERR_IPC_WOULD_BLOCK));
    assert!(abi::is_lapse_word(abi::SYS_ERR_IRQ_VECTOR));
    assert!(abi::is_lapse_word(abi::SYS_ERR_IRQ_BOUND));
    assert!(abi::is_lapse_word(u64::MAX));
    assert!(
        !abi::is_lapse_word(u64::MAX - 28 /* Re-aim (merge-corr-ipc-fase3): below-floor probe — MAX-26 armed (REPLY_LOST) */),
        "MAX-26 must be the first free word below the band"
    );
    assert!(!abi::is_lapse_word(0));
    let sha = read_anchor(SHARED_ABI);
    assert!(
        flat(&sha).contains(
            "LAPSE_BAND_FLOOR:u64=SYS_ERR_NOTIFICATION_UNBADGED" /* Re-aim (merge-w13-guest-oom union): floor re-points to UNBADGED (ipc-fase4) */
        ) || flat(&sha).contains(
            "LAPSE_BAND_FLOOR:u64=SYS_ERR_IPC_REPLY_LOST"
        ),
        "shared twin floor must be re-pointed to the lowest armed refusal"
    );
}

/// F-IPC2-REV-2: row 88 is armed by `SYS_IRQ_CONTROL` — no
/// parked claim survives in the density gate, the lane docs or
/// the sidecar; the armed census is dense 0…90.
#[test]
fn corr_rev2_row_88_armed_no_parked_claims() {
    let abi = read_anchor(KERNEL_ABI);
    let sha = read_anchor(SHARED_ABI);
    for (file, text) in [(KERNEL_ABI, &abi), (SHARED_ABI, &sha)] {
        assert!(
            flat(text).contains("SYS_IRQ_CONTROL:u64=88"),
            "{file} must declare SYS_IRQ_CONTROL = 88"
        );
        assert!(
            flat(text).contains("SYS_NBSEND:u64=89")
                && flat(text).contains("SYS_NBRECV:u64=90"),
            "{file} must declare the NB rows"
        );
    }
    let gates = read_anchor(ABI_GATES);
    assert!(
        !gates.contains("PARKED_ROWS"),
        "PARKED_ROWS machinery must be gone — row 88 is armed"
    );
    assert!(
        gates.contains("must be contiguous from 0"),
        "the density check must run over every declared row"
    );
    for (file, needle) in [
        (ADR, "const não declarada neste branch"),
        (TRACKU_DOC, "linha 88 parqueada"),
        (LANE_SIDECAR, "deliberadamente parked"),
    ] {
        let text = read_anchor(file);
        assert!(
            !flat(&text).contains(&flat(needle)),
            "{file} still carries a row-88-parked claim"
        );
    }
    let contract = read_anchor(CONTRACT);
    assert!(
        flat(&contract).contains("SYS_IRQ_CONTROL"),
        "contract must still name row 88's door"
    );
}

/// Bookkeeping: TRACK-U carries this corr lane's END row, the
/// impl/rev rows record the correction, lib.rs admits the pin
/// (sorted MODS/ROWS + END decl), the review file is untouched
/// (its defect pins assert the FIXED shape), and the merged-tip
/// census literals ride the sidecar.
#[test]
fn corr_evidence_and_bookkeeping() {
    let tracker = read_anchor(TRACKER);
    let own_row = tracker
        .lines()
        .find(|l| l.starts_with("| corr-ipc-fase2 |"))
        .expect("corr-ipc-fase2 row missing");
    for needle in [
        "F-IPC2-REV-1",
        "F-IPC2-REV-2",
        "corr/ipc-fase2",
        "160_153" /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */,
        "544" /* Re-aim (merge-corr-ipc-fase2): fused-tip row census */,
    ] {
        assert!(own_row.contains(needle), "corr row missing {needle}");
    }
    let last_row = tracker
        .lines()
        .filter(|l| l.starts_with("| "))
        .last()
        .expect("last row");
    assert!(
        last_row.starts_with("| corr-ipc-fase2 |")
            || successor_admits(last_row),
        "the corr row must sit at END (or an admitted successor)"
    );
    for row_label in ["| ipc-fase2 |", "| rev-ipc-fase2 |"] {
        let row = tracker
            .lines()
            .find(|l| l.starts_with(row_label))
            .unwrap_or_else(|| panic!("missing {row_label}"));
        assert!(
            row.contains("correction landed via corr-ipc-fase2"),
            "{row_label} Evidence cell missing corr amendment"
        );
    }
    let lib = read_anchor(LIB);
    assert!(
        lib.contains("\"r_corr_ipc_fase2\""),
        "MODS missing the corr pin mod"
    );
    assert!(
        lib.contains("\"| corr-ipc-fase2 |\""),
        "ROWS missing the corr ledger admit"
    );
    let last_mod = lib
        .lines()
        .filter(|line| line.trim_start().starts_with("pub mod "))
        .last()
        .expect("lib.rs mod decls");
    assert!(
        last_mod == "pub mod r_corr_ipc_fase2;"
            || successor_admits(last_mod),
        "lib.rs END decl drifted"
    );
    // The review file is untouched — its defect pins assert the
    // FIXED shapes and flip green purely through the re-aimed
    // production/doc cells.
    let review = read_anchor(REVIEW_DOC);
    for needle in ["F-IPC2-REV-1", "F-IPC2-REV-2", "REVISE"] {
        assert!(review.contains(needle), "review doc missing {needle}");
    }
    let _ = read_anchor(REV_PINS); // zero-edit constraint: compiles as-is
    // Merged-tip census literals ride the sidecar.
    let sidecar = read_anchor(SIDECAR);
    for needle in [
        "BASE:",
        "BRANCH: corr/ipc-fase2",
        "VERDICT: CLOSED",
        "GATES:",
        "160_153" /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */,
        "corr-ipc-fase2",
    ] {
        assert!(sidecar.contains(needle), "sidecar missing {needle}");
    }
    // F-2 evidence: the lane sidecar no longer claims the row
    // is parked.
    assert!(
        !flat(&read_anchor(LANE_SIDECAR))
            .contains(&flat("deliberadamente parked")),
        "lane sidecar still claims row 88 parked"
    );
    let doc = read_anchor(LANE_DOC);
    for needle in ["F-IPC2-REV-1", "F-IPC2-REV-2", "REVISE"] {
        assert!(doc.contains(needle), "lane doc missing {needle}");
    }
}
