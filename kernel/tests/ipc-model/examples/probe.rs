use veridian_ipc_model::model::*;
fn main() {
    let x = veridian_ipc_model::explore_bounded(3_000_000);
    eprintln!("{} states, {} violations", x.states, x.violations.len());
    if let Some(v) = x.violations.first() {
        eprintln!("{}: {}", v.invariant, v.detail);
        let mut m = Model::new();
        for a in v.trace.iter() { m.step(*a); }
        eprintln!("--- state ---");
        for (i, t) in m.threads.iter().enumerate() {
            eprintln!("t{}: gen={} occ={} run={:?} bound={:?} seq={} ft={:?} fd={:?} fc={:?} pend={:?}",
                i, t.generation, t.occupied, t.run, t.bound_wait, t.block_seq,
                t.flag_timeout, t.flag_destroyed, t.flag_cancelled, t.pending);
        }
        for (i, w) in m.waits.iter().enumerate() {
            if let Some(w) = w {
                eprintln!("w{}: owner={}/g{} seq={} on={:?} dir={:?} st={:?} linked={} armed={} comm={}",
                    i, w.owner, w.owner_gen, w.seq, w.on, w.dir, w.state, w.linked, w.armed, w.committed);
            }
        }
    }
}
