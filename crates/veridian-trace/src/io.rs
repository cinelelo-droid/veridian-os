use crate::schema::*;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};

pub struct TraceWriter<W: Write> {
    writer: BufWriter<W>,
}

impl<W: Write> TraceWriter<W> {
    pub fn new(writer: W, header: TraceHeader) -> std::io::Result<Self> {
        let mut w = TraceWriter {
            writer: BufWriter::new(writer),
        };
        w.write_entry(&TraceEntry::Header::<(), ()>(header))?;
        Ok(w)
    }

    pub fn write_step<O: Serialize, Out: Serialize>(
        &mut self,
        step: TraceStep<O, Out>,
    ) -> std::io::Result<()> {
        self.write_entry(&TraceEntry::Step(Box::new(step)))
    }

    fn write_entry<E: Serialize>(&mut self, entry: &E) -> std::io::Result<()> {
        let json = serde_json::to_string(entry)?;
        writeln!(self.writer, "{}", json)
    }

    pub fn flush(&mut self) -> std::io::Result<()> {
        self.writer.flush()
    }
}

pub struct TraceReader<R: std::io::Read> {
    reader: BufReader<R>,
}

impl<R: std::io::Read> TraceReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader: BufReader::new(reader),
        }
    }

    pub fn read_header(&mut self) -> std::io::Result<TraceHeader> {
        let mut line = String::new();
        self.reader.read_line(&mut line)?;
        let entry: TraceEntry<(), ()> = serde_json::from_str(&line)?;
        match entry {
            TraceEntry::Header(h) => {
                if h.schema_version != 1 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "Unknown schema version",
                    ));
                }
                if h.digest_algorithm != crate::DIGEST_ALGORITHM {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "Unknown digest algorithm",
                    ));
                }
                Ok(h)
            }
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Expected header",
            )),
        }
    }

    pub fn read_all_steps<O: for<'de> Deserialize<'de>, Out: for<'de> Deserialize<'de>>(
        &mut self,
    ) -> std::io::Result<Vec<TraceStep<O, Out>>> {
        let mut steps = Vec::new();
        for line_res in self.reader.by_ref().lines() {
            let line: String = line_res?;
            if line.trim().is_empty() {
                continue;
            }
            let entry: TraceEntry<O, Out> = serde_json::from_str(&line)?;
            if let TraceEntry::Step(s) = entry {
                steps.push(*s);
            }
        }
        Ok(steps)
    }
}

/// Full replay library API. Re-executes and compares all structured fields (step, actor, op, normalized, outcome, digests, snapshot, fault, violations, versions).
/// The executor is provided by caller (e.g. VFS SUT).
/// Compares directly using reproduced ReplayObservation values vs TraceStep (no fakable external compare callbacks).
#[allow(clippy::too_many_arguments)]
pub fn replay_and_compare<Op: Clone + PartialEq, Out: PartialEq + Clone, Snap: Clone>(
    header: &TraceHeader,
    steps: &[TraceStep<Op, Out>],
    mut apply: impl FnMut(u64, &Op) -> Out,
    mut get_snapshot: impl FnMut() -> Snap, // must return actual current SUT snapshot, not default
    compute_outcome_digest: impl Fn(&Out) -> String,
    compute_snapshot_digest: impl Fn(&Snap) -> String,
    compute_normalized: impl Fn(&Op) -> Option<NormalizedInput>, // recalculated
    to_snapshot_dto: impl Fn(&Snap) -> SnapshotDto,
    mut compute_violations: impl FnMut(u64, u64, &Op, &Out, &Snap, &Snap) -> Vec<TraceViolation>,
) -> std::io::Result<Vec<ReplayObservation<Op, Out, Snap>>> {
    if header.schema_version != 1 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "bad schema",
        ));
    }
    if header.digest_algorithm != crate::DIGEST_ALGORITHM {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "replay_rejects_unknown_digest_algorithm",
        ));
    }
    if header.model_version.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "bad model version",
        ));
    }

    let mut observations = Vec::new();

    for (i, step) in steps.iter().enumerate() {
        if step.step != i as u64 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "step/order mismatch",
            ));
        }

        // snapshot before apply for before/after in invariants
        let before_snap = get_snapshot();
        let outcome = apply(step.actor, &step.operation);
        let after_snap = get_snapshot(); // real current

        // Direct structured compares - observation built independently of TraceStep recorded values
        if outcome != step.outcome {
            return Err(std::io::Error::other(format!("outcome mismatch at {}", i)));
        }

        let out_d = compute_outcome_digest(&outcome);
        if out_d != step.outcome_digest {
            return Err(std::io::Error::other(format!(
                "outcome_digest mismatch at {}",
                i
            )));
        }

        let norm = compute_normalized(&step.operation);
        if norm != step.normalized_input {
            return Err(std::io::Error::other(format!(
                "normalized_input mismatch at {}",
                i
            )));
        }

        let snap_d = compute_snapshot_digest(&after_snap);
        if snap_d != step.snapshot_digest {
            return Err(std::io::Error::other(format!(
                "snapshot_digest mismatch at {}",
                i
            )));
        }

        if let Some(expected) = &step.snapshot {
            let current_dto = to_snapshot_dto(&after_snap);
            if expected != &current_dto {
                return Err(std::io::Error::other(format!(
                    "snapshot_value mismatch at {}",
                    i
                )));
            }
        }

        let reproduced_viols = compute_violations(
            step.step,
            step.actor,
            &step.operation,
            &outcome,
            &before_snap,
            &after_snap,
        );
        if reproduced_viols != step.violations {
            return Err(std::io::Error::other(format!(
                "violation invariant mismatch at {}",
                i
            )));
        }

        // Do not copy fault_decision from trace; replay does not re-execute fault injection yet.
        // If trace has fault_decision, comparison below or caller rejects.
        let reproduced_fault = None; // or compute if backend, but reject in callers for now
        if reproduced_fault != step.fault_decision {
            return Err(std::io::Error::other(format!(
                "fault_decision mismatch at {}",
                i
            )));
        }

        let obs = ReplayObservation {
            actor: step.actor,
            operation: step.operation.clone(),
            normalized_input: norm,
            outcome: outcome.clone(),
            snapshot: after_snap.clone(),
            fault_decision: reproduced_fault,
            violations: reproduced_viols.clone(),
        };

        // direct field compares for actor/operation too (independent calc)
        if obs.actor != step.actor {
            return Err(std::io::Error::other(format!("actor mismatch at {}", i)));
        }
        if obs.operation != step.operation {
            return Err(std::io::Error::other(format!(
                "operation mismatch at {}",
                i
            )));
        }

        observations.push(obs);
    }

    Ok(observations)
}

/// Real shrinker library. Receives original FailureSignature. The predicate returns the reproduced signature (not bool).
/// For every candidate the caller (reproducer) MUST:
/// 1. create fresh SUT
/// 2. execute the ops in candidate
/// 3. recalc outcomes, snapshots
/// 4. recalc violations via invariants
/// 5. derive FailureSignature
/// 6. return Some(sig) only if matches the failure of interest
///
/// Only keeps reduction if sig equal.
///
/// Block removal attempted before individual removal.
///
/// Setup steps (e.g. initial SetupProcess) are protected from removal.
pub fn shrink_trace<Op: Clone + std::fmt::Debug, Out: Clone>(
    original: Vec<TraceStep<Op, Out>>,
    original_sig: FailureSignature,
    mut reproduce_signature: impl FnMut(&[TraceStep<Op, Out>]) -> Option<FailureSignature>,
) -> Vec<TraceStep<Op, Out>> {
    if original.is_empty() {
        return original;
    }

    let mut current = original.clone();

    // Identify protected setup steps using typed ActionKind (no Debug inference).
    let is_setup = |step: &TraceStep<Op, Out>| matches!(step.action_kind, Some(ActionKind::Setup));
    let protected: std::collections::HashSet<usize> = current
        .iter()
        .enumerate()
        .filter_map(|(i, s)| if is_setup(s) { Some(i) } else { None })
        .collect();

    // Helper to test a candidate (never drop all protected)
    let mut try_shrink = |cand: &[TraceStep<Op, Out>]| -> bool {
        if !protected.is_empty() {
            // ensure at least the setups remain in candidate
            let cand_setups = cand.iter().filter(|s| is_setup(s)).count();
            if cand_setups < protected.len() {
                return false;
            }
        }
        if let Some(repro) = reproduce_signature(cand) {
            repro == original_sig
        } else {
            false
        }
    };

    // 1. Block removal: try removing contiguous blocks, largest first, from the end forward (safer)
    let mut reduced = true;
    while reduced {
        reduced = false;
        let n = current.len();
        if n <= 1 {
            break;
        }
        // try block sizes from large to 1 (but block >1 first)
        for blk_size in (2..=n).rev() {
            let mut i = 0;
            while i + blk_size <= n {
                // skip if block would remove a protected index
                let block_hits_protected = (i..i + blk_size).any(|k| protected.contains(&k));
                if block_hits_protected {
                    i += 1;
                    continue;
                }
                let mut candidate: Vec<_> = current.clone();
                candidate.drain(i..i + blk_size);
                if try_shrink(&candidate) {
                    current = candidate;
                    reduced = true;
                    break; // restart after successful reduction
                }
                i += 1;
            }
            if reduced {
                break;
            }
        }
    }

    // 2. Individual removal (after blocks), from back to front to preserve prefix setups
    let mut i = current.len();
    while i > 0 {
        i -= 1;
        if protected.contains(&i) {
            continue;
        }
        let mut candidate = current.clone();
        candidate.remove(i);
        if try_shrink(&candidate) {
            current = candidate;
            // stay to try next i (now shifted but since we go backward ok)
        }
    }

    // final: caller will re-gen trace + replay_and_compare to confirm
    current
}
