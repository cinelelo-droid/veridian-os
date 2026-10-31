//! `fuzz-run` — Phase 39.3 corpus replay + seeded sweeps, printing
//! per-case verdicts and greppable summary lines for the sidecar.
//!
//!   fuzz-run             — replay every corpus + run every sweep.
//!   fuzz-run --no-sweep  — corpus replay only (the CI leg).
//!
//! Exit nonzero when any corpus case mismatches `expected.txt` — the
//! mismatch list is printed verbatim so it lands as a finding row
//! (P39-R8: never edit expected.txt to silence a real drift).

#![forbid(unsafe_code)]

use r39_fuzz::harness::{d3_wire, n1_vb_wire, pci_cfg_write, virtq_desc, vsock_frames};
use r39_fuzz::corpus::Report;

const SEED: u64 = 0x1234_5678_9ABC_DEF0;
/// Seeded-sweep iterations per harness — the same per-leg shape the
/// retired `guest_control` harness used (its ≥1M/300s gate was a
/// background budget; the committed gate here is the corpus + a
/// bounded deterministic sweep sized for the CI window).
const SWEEP_ITERS: u64 = 20_000;

fn report(rep: &Report) -> bool {
    let mut ok = true;
    for (name, got, want) in &rep.rows {
        let mark = if want.is_empty() {
            "?"
        } else if want == got {
            "ok"
        } else {
            "DRIFT"
        };
        if mark != "ok" {
            ok = false;
        }
        println!("  [{mark}] {name} = {got}");
    }
    for (name, got, want) in &rep.mismatches {
        println!("  FINDING {name}: replayed `{got}` vs expected `{want}`");
    }
    for name in &rep.orphans {
        println!("  ORPHAN {name}: expected.txt row names no committed case");
        ok = false;
    }
    println!(
        "[FUZZ-{}] cases={} mismatches={} unexpected={} orphans={}",
        rep.harness,
        rep.rows.len(),
        rep.mismatches.len(),
        rep.unexpected.len(),
        rep.orphans.len()
    );
    ok
}

fn main() {
    let sweep = !std::env::args().any(|a| a == "--no-sweep");
    let mut ok = true;

    println!("== d3-wire ==");
    ok &= report(&d3_wire::run_corpus());
    println!("== n1-vb-wire ==");
    ok &= report(&n1_vb_wire::run_corpus());
    println!("== vsock-frames ==");
    ok &= report(&vsock_frames::run_corpus());
    println!("== virtq-desc ==");
    ok &= report(&virtq_desc::run_corpus());
    println!("== pci-cfg-write ==");
    ok &= report(&pci_cfg_write::run_corpus());

    if sweep {
        let (c, m, e) = d3_wire::sweep(SEED, SWEEP_ITERS);
        println!("[FUZZ-d3-wire] sweep cases={c} msgs={m} errs={e} seed={SEED:#x}");
        let (c, f, cl) = n1_vb_wire::sweep(SEED, SWEEP_ITERS);
        println!("[FUZZ-n1-vb-wire] sweep cases={c} frames={f} closed={cl} seed={SEED:#x}");
        let (c, p, e) = vsock_frames::sweep(SEED, 5_000);
        println!("[FUZZ-vsock-frames] sweep cases={c} pkts={p} errs={e} seed={SEED:#x}");
        let (c, p, e) = virtq_desc::sweep(SEED, SWEEP_ITERS);
        println!("[FUZZ-virtq-desc] sweep cases={c} pops={p} errs={e} seed={SEED:#x}");
        let (c, w, rf) = pci_cfg_write::sweep(SEED, SWEEP_ITERS);
        println!("[FUZZ-pci-cfg-write] sweep cases={c} writes={w} refused={rf} seed={SEED:#x}");
    }

    std::process::exit(if ok { 0 } else { 1 });
}
