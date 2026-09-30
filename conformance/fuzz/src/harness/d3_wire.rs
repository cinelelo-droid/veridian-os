//! Harness 1 — **D3 wire decode**.
//!
//! The wire the LDD consumes is the `[u64; 8]` message space of
//! `shared/src/d3_contract.rs` dispatched against the session/pull/fd
//! machinery of `shared/src/d3_session.rs::D3SessionTable`. The
//! per-domain `match op` dispatch lives inside the Ring-3 domain
//! mains (`tmpfs/src/main.rs::serve`, `vfs_server/src/main.rs::serve_op`,
//! `crates/virtio-blk-driver`) on libveridian types — not host-
//! compilable; this harness drives the surviving host-compilable
//! surface those dispatches all ride: `bind`/`find`/`release`,
//! `arm_pull`/`lapse_pull`/`pull_next`, `add_fd`/`drop_fd`/`owns_fd`,
//! plus the reply-word codecs `d3_vfs_err`/`d3_vfs_err_reply`/
//! `d3_vfs_err_code`/`d3_vfs_val`/`d3_vfs_val_payload` (the LDD's
//! reply direction — R-LDD-4; a-d3-corr renamed the request-level
//! mask predicate `d3_vfs_err_reply` when `d3_vfs_is_err` became the
//! pull wire's exact `==0x37` — F-D3-A-3).
//!
//! **Input encoding** (documented in `README.md`): the case bytes are
//! LE u64 words; each 8-word group is one wire message
//! `[op, tid, a2..a7]`. `tid` models the kernel-delivered sender the
//! wire binds ops to, so cross-tid handle/session attacks are
//! in-scope. The dispatch:
//!
//! - `D3_VFS_HELLO` (0x40) → `bind(tid)` — ACK slot or
//!   `ERR:sessions-full`. `D3_OP_HELLO` (0x30, the v1 blk alphabet)
//!   does NOT bind — a-d3-corr/F-D3-A-7: the real v2 dispatch lands
//!   it in `_`; the pre-corrective model's 0x30-bind was drift.
//! - `D3_OP_CLOSE` (0x39) → `find`+`release` — idempotent teardown.
//! - `D3_OP_NEXT` (0x38) → `pull_next` — staged CHUNK or DONE.
//! - `D3_VFS_READ` (0x42) / `D3_OP_LOAD_RANGE` (0x31) →
//!   `arm_pull(min(avail, len=a2))` — a-d3-corr/F-D3-A-7: `avail` is
//!   the planted stage's byte extent, so a shorter arm is modeled
//!   (the Ambiguous-producing shape) where the pre-corrective model
//!   armed the request verbatim.
//! - `D3_VFS_OPEN` (0x41) / `D3_VFS_CREATE` (0x47) → `add_fd(fd=a2)`.
//! - `D3_VFS_CLOSE` (0x43) → `owns_fd`+`drop_fd(fd=a2)`.
//! - `STAT/SEEK/WRITE/LS/DELETE` → `lapse_pull` (non-NEXT ops lapse
//!   staged pulls — the session rule).
//! - Any other op word → the wire's ERR answer: `d3_vfs_err`
//!   composed then re-decoded through `d3_vfs_err_reply`/`err_code`
//!   — and `a2` itself decoded as a reply word
//!   (`err_reply`/`err_code`/`val_payload`), the hostile-reply leg.
//!
//! **Slot-index precondition**: `release`/`pull_next`/`arm_pull`/
//! `lapse_pull`/`drop_fd`/`add_fd`/`owns_fd` all index
//! `sessions[idx]`; indices only ever come from `bind`/`find` —
//! exactly the production call discipline (tmpfs binds by tid, never
//! invents an index).
//!
//! **guest_control transfers**: leg `frame_decode` (1–256 B random
//! strings → decode totality) and leg `hello_validate` (valid stream
//! then single-word corruption — epoch=0/MAX, tid=0, downgrade
//! shapes) land in `sweep`.

use std::collections::BTreeMap;

use crate::corpus;
use crate::d3_contract as d3;
use crate::d3_session::D3SessionTable;
use crate::g3_contract as g3;
use crate::prng::SplitMix64;

/// A-G1-1's corpus extension: the `0xFE` pseudo-op plants the staged
/// word values a hypothetical server would serve — `[0xFE, tid,
/// word_idx, value, ..]` stages `value` at index `word_idx` of tid's
/// NEXT armed pull. That is the only way a `.hex` case can place a
/// DONE/ERR-shaped data word INSIDE an armed window — the audit's
/// defect shape — since `pull_next` itself only yields `(off, len)`.
const FUZZ_STAGE: u64 = 0xFE;

/// Benign fill for staged-but-unplanted word indices.
const DEFAULT_WORD: u64 = 0xA5A5_A5A5_A5A5_A5A5;

/// The client-side bounded pull's per-window state — `want` is the
/// word bound `pull_bounded` computes (`ceil(armed_len / 8)` — the
/// session's `pull_next` serves exactly that many words), `got` the
/// words the pull stored, `stage` the planted values.
struct PullModel {
    want: usize,
    got: usize,
    stage: BTreeMap<u64, u64>,
}

/// Per-run pull state: stages not yet armed (`pending`, by tid) and
/// live armed-window models (`models`, by session index).
#[derive(Default)]
struct PullTrace {
    pending: BTreeMap<u64, BTreeMap<u64, u64>>,
    models: BTreeMap<usize, PullModel>,
}

/// Word classes — the mirror of `userland_rt::d3_pull_word`: the
/// call sentinels first (a transport lapse), then the wire's
/// DONE/ERR terminator classes, then data.
enum PullWord {
    Data,
    Sentinel,
    Lapsed,
}

fn d3_pull_classify(w: u64) -> PullWord {
    // a-d3-corr/F-D3-A-2: the lapse band is the kernel's full error
    // alphabet (`LAPSE_BAND_FLOOR ..= u64::MAX`), not the
    // two-word set — COPYOUT/OBJECT_DESTROYED and every typed error
    // lapse the modeled pull like the real classifier.
    // a-shared-corr/F-SHARED-1-1: the floor moved down to
    // `SYS_ERR_IPC_REVOKED` (exp-revoke); the single-source test is
    // `is_lapse_word`, mirroring `userland_rt::d3_pull_word`.
    if crate::syscall_abi::is_lapse_word(w) {
        PullWord::Lapsed
    } else if w == d3::D3_OP_DONE || d3::d3_vfs_is_err(w) {
        PullWord::Sentinel
    } else {
        PullWord::Data
    }
}

/// One 8-word wire message dispatched against the session machinery.
fn step(t: &mut D3SessionTable, tr: &mut PullTrace, w: &[u64; 8]) -> String {
    let op = w[0];
    let tid = w[1];
    match op {
        // a-d3-corr/F-D3-A-7: only `D3_VFS_HELLO` (0x40) binds —
        // `D3_OP_HELLO` (0x30, the v1 alphabet) takes the real v2
        // dispatch's `_` arm like every other unknown op; the
        // pre-corrective model bound both, a fidelity drift that
        // over-counted cross-tid coverage.
        d3::D3_VFS_HELLO => match t.bind(tid) {
            Ok(i) => format!("hello:ack:{i}"),
            Err(c) => format!("hello:err:{c}"),
        },
        FUZZ_STAGE => {
            tr.pending.entry(tid).or_default().insert(w[2], w[3]);
            format!("stage:plant:{}:{:#x}", w[2], w[3])
        }
        d3::D3_OP_CLOSE => match t.find(tid) {
            Some(i) => {
                t.release(i);
                match tr.models.remove(&i) {
                    Some(m) => format!("close:ack:{i};pull:abandoned:{}", m.got),
                    None => format!("close:ack:{i}"),
                }
            }
            None => "close:no-session".into(),
        },
        d3::D3_OP_NEXT => match t.find(tid) {
            Some(i) => match t.pull_next(i) {
                Some((off, len)) => {
                    let mut v = format!("next:chunk:{off}:{len}");
                    if let Some(m) = tr.models.get_mut(&i) {
                        let wv = m
                            .stage
                            .get(&(off / 8))
                            .copied()
                            .unwrap_or(DEFAULT_WORD);
                        match d3_pull_classify(wv) {
                            PullWord::Data => {
                                m.got += 1;
                                v += &format!(";pull:data:{}", m.got);
                            }
                            // A-G1-1's fix, asserted: a
                            // terminator-class word INSIDE the armed
                            // window is the typed `wire-ambiguity`
                            // refusal — never a silent hole.
                            PullWord::Sentinel => {
                                v += &format!(";pull:ambiguity:{}", m.got);
                                tr.models.remove(&i);
                            }
                            PullWord::Lapsed => {
                                v += &format!(";pull:lapsed:{}", m.got);
                                tr.models.remove(&i);
                            }
                        }
                    }
                    v
                }
                None => {
                    let mut v = "next:done".to_string();
                    if let Some(m) = tr.models.remove(&i) {
                        // A DONE word lands cleanly only at the armed
                        // bound — one earlier and it was a sentinel
                        // inside the window: ambiguity, never a hole.
                        v += &if m.got == m.want {
                            format!(";pull:done:{}", m.got)
                        } else {
                            format!(";pull:ambiguity:{}", m.got)
                        };
                    }
                    v
                }
            },
            None => "next:no-session".into(),
        },
        d3::D3_VFS_READ | d3::D3_OP_LOAD_RANGE => match t.find(tid) {
            Some(i) => {
                if let Some(stage) = tr.pending.remove(&tid) {
                    // a-d3-corr/F-D3-A-7: the arm is
                    // `min(avail, len)` — `avail` = the planted
                    // stage's byte extent — never the request
                    // verbatim (the shorter-arm window the real
                    // providers serve). `served` reads back the
                    // table's post-clamp `pull_len` (the A-5 bound
                    // included), and `want` is what `pull_next`
                    // actually serves.
                    let avail = stage
                        .keys()
                        .max()
                        .map(|k| (k + 1) * 8)
                        .unwrap_or(0);
                    t.arm_pull(i, w[2].min(avail));
                    let served = t.sessions[i].map(|s| s.pull_len).unwrap_or(0);
                    let mut v = format!("read:arm:{served}");
                    if let Some(old) = tr.models.remove(&i) {
                        v += &format!(";pull:abandoned:{}", old.got);
                    }
                    let want = (served as usize).div_ceil(8);
                    tr.models.insert(
                        i,
                        PullModel {
                            want,
                            got: 0,
                            stage,
                        },
                    );
                    v += &format!(";pull:arm:{want}");
                    v
                } else {
                    t.arm_pull(i, w[2]);
                    let served = t.sessions[i].map(|s| s.pull_len).unwrap_or(0);
                    format!("read:arm:{served}")
                }
            }
            None => "read:no-session".into(),
        },
        d3::D3_VFS_OPEN | d3::D3_VFS_CREATE => match t.find(tid) {
            Some(i) => match t.add_fd(i, w[2]) {
                Ok(()) => "open:ok".into(),
                Err(c) => format!("open:err:{c}"),
            },
            None => "open:no-session".into(),
        },
        d3::D3_VFS_CLOSE => match t.find(tid) {
            Some(i) => {
                let owned = t.owns_fd(i, w[2]);
                t.drop_fd(i, w[2]);
                format!("hclose:{}", if owned { "owned" } else { "foreign" })
            }
            None => "hclose:no-session".into(),
        },
        // F-39-2-B: the provider's STORE_CHUNK stage bound verbatim —
        // checked arithmetic on a full wire u64 (`off + 48` wraps at
        // off >= 2^64-48), never compute-then-check. The virtio-blk
        // mains run this exact shape on both legs (mailbox req[1],
        // door out[5]).
        d3::D3_OP_STORE_CHUNK => match t.find(tid) {
            Some(_i) => {
                let off = w[2] as usize;
                match off.checked_add(d3::D3_CHUNK_BYTES) {
                    Some(end) if end <= 2048 => format!("store:ack:{off}"),
                    _ => "store:refuse".into(),
                }
            }
            None => "store:no-session".into(),
        },
        // F-39-2-B: STORE_RANGE's count bound precedes the multiply —
        // `count * 512` ahead of the bound wrapped for count >= 2^55.
        d3::D3_OP_STORE_RANGE => match t.find(tid) {
            Some(_i) => {
                let count = w[2];
                if count == 0 || count > g3::D3_MAX_SECTORS {
                    "store-range:refuse".into()
                } else {
                    format!("store-range:ack:{}", count as usize * 512)
                }
            }
            None => "store-range:no-session".into(),
        },
        d3::D3_VFS_STAT | d3::D3_VFS_SEEK | d3::D3_VFS_WRITE | d3::D3_VFS_LS
        | d3::D3_VFS_DELETE => match t.find(tid) {
            Some(i) => {
                t.lapse_pull(i);
                match tr.models.remove(&i) {
                    Some(m) => format!("op:lapse;pull:abandoned:{}", m.got),
                    None => "op:lapse".into(),
                }
            }
            None => "op:no-session".into(),
        },
        _ => {
            // Unknown op word → malformed-ERR reply; and the argument
            // word itself gets decoded as a hostile reply word.
            let rep = d3::d3_vfs_err(d3::D3_VFS_ERR_MALFORMED);
            let rw = w[2];
            // Request-level decode → the mask predicate (a coded
            // `0x37|code<<32` is an ERR reply); the pull wire's
            // exact `d3_vfs_is_err` is for stream words only
            // (a-d3-corr/F-D3-A-3).
            let decoded = if d3::d3_vfs_err_reply(rw) {
                format!("rep:err:{}", d3::d3_vfs_err_code(rw))
            } else {
                format!("rep:val:{}", d3::d3_vfs_val_payload(rw))
            };
            format!(
                "unknown:{op:#x}:{}:{}",
                d3::d3_vfs_err_reply(rep),
                decoded
            )
        }
    }
}

/// The corpus verdict for one case: each message's verdict joined.
pub fn run(input: &[u8]) -> String {
    let mut t = D3SessionTable::new();
    let mut tr = PullTrace::default();
    let mut verdicts = Vec::new();
    let mut tail = false;
    for msg in input.chunks(64) {
        if msg.len() < 64 {
            tail = true;
            break;
        }
        let mut w = [0u64; 8];
        for (i, b) in msg.chunks(8).enumerate() {
            w[i] = u64::from_le_bytes(b.try_into().unwrap());
        }
        verdicts.push(step(&mut t, &mut tr, &w));
    }
    if tail {
        verdicts.push("tail:short".into());
    }
    if verdicts.is_empty() {
        verdicts.push("empty".into());
    }
    verdicts.join(";")
}

/// Replay the committed corpus against `expected.txt`.
pub fn run_corpus() -> corpus::Report {
    corpus::replay("d3-wire", run)
}

/// A canonical valid stream the mutation leg corrupts.
fn valid_stream(r: &mut SplitMix64) -> Vec<u8> {
    let msgs: [[u64; 8]; 7] = [
        [d3::D3_VFS_HELLO, 1, 0, 0, 0, 0, 0, 0],
        [d3::D3_VFS_OPEN, 1, 7, 0, 0, 0, 0, 0],
        [d3::D3_VFS_READ, 1, 64, 0, 0, 0, 0, 0],
        [d3::D3_OP_NEXT, 1, 0, 0, 0, 0, 0, 0],
        [d3::D3_OP_NEXT, 1, 0, 0, 0, 0, 0, 0],
        [d3::D3_VFS_CLOSE, 1, 7, 0, 0, 0, 0, 0],
        [d3::D3_OP_CLOSE, 1, 0, 0, 0, 0, 0, 0],
    ];
    let mut out = Vec::with_capacity(7 * 64);
    for m in msgs {
        for w in m {
            out.extend_from_slice(&w.to_le_bytes());
        }
    }
    // A second session interleaves from a random tid.
    let tid = r.bounded(2, 0xFF);
    for w in [d3::D3_VFS_HELLO, tid, 0, 0, 0, 0, 0, 0] {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out
}

/// Seeded legs: `iters` structured cases through `run`.
/// Returns `(cases, msgs, err_verdicts)` — the gate asserts coverage.
pub fn sweep(seed: u64, iters: u64) -> (u64, u64, u64) {
    let mut r = SplitMix64::new(seed);
    let mut cases = 0u64;
    let mut msgs = 0u64;
    let mut errs = 0u64;
    for i in 0..iters {
        let bytes = match i % 3 {
            0 => {
                // frame_decode transfer: 1–256 B random strings.
                let n = r.bounded(1, 256) as usize;
                let mut b = vec![0u8; n];
                r.fill_bytes(&mut b);
                b
            }
            1 => {
                // hello_validate transfer: valid stream, ~10% words hit.
                let mut b = valid_stream(&mut r);
                let words = b.len() / 8;
                for wi in 0..words {
                    if r.bounded(0, 9) == 0 {
                        let v = match r.bounded(0, 5) {
                            0 => 0,
                            1 => u64::MAX,
                            2 => r.next_u64() & 0x3f,      // low op-space shift
                            3 => r.next_u64() | 0x8000_0000_0000_0000,
                            _ => r.next_u64(),
                        };
                        b[wi * 8..wi * 8 + 8].copy_from_slice(&v.to_le_bytes());
                    }
                }
                b
            }
            _ => {
                // op-space fuzz: dense [0x30..0x4F] + boundary words.
                let nmsgs = r.bounded(1, 4) as usize;
                let mut b = Vec::with_capacity(nmsgs * 64);
                for _ in 0..nmsgs {
                    let op = match r.bounded(0, 3) {
                        0 => r.bounded(0x30, 0x4F),
                        1 => r.bounded(0x00, 0xFF),
                        _ => r.next_u64(),
                    };
                    let mut w = [0u64; 8];
                    w[0] = op;
                    w[1] = r.bounded(0, 6); // tid collisions vs bound sessions
                    w[2] = r.next_u64();
                    for k in 3..8 {
                        w[k] = r.next_u64();
                    }
                    for x in w {
                        b.extend_from_slice(&x.to_le_bytes());
                    }
                }
                b
            }
        };
        let v = run(&bytes);
        cases += 1;
        // a-evid-corr (F-EVID-1-9): count real decoded messages — `run()`
        // consumes the stream in 64B words (a short tail is `tail:short`),
        // so decoded msgs = bytes/64, not the ':' chars in the verdict.
        msgs += (bytes.len() / 64) as u64;
        if v.contains("err") || v.contains("no-session") {
            errs += 1;
        }
    }
    (cases, msgs, errs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpus_replays_verbatim() {
        let rep = run_corpus();
        for (name, got, want) in &rep.mismatches {
            eprintln!("[d3-wire] MISMATCH {name}: got `{got}` want `{want}`");
        }
        for name in &rep.unexpected {
            eprintln!("[d3-wire] case without expected line: {name}");
        }
        assert!(rep.mismatches.is_empty(), "d3-wire corpus mismatches");
        assert!(rep.unexpected.is_empty(), "d3-wire corpus coverage holes");
        assert!(
            rep.orphans.is_empty(),
            "d3-wire expected rows naming no case"
        );
        assert!(!rep.rows.is_empty(), "d3-wire corpus is empty");
    }

    #[test]
    fn seeded_sweep_green() {
        let (cases, msgs, errs) = sweep(0x1234_5678_9ABC_DEF0, 20_000);
        assert_eq!(cases, 20_000);
        assert!(msgs > 0, "sweep must decode at least one message");
        assert!(errs > 0, "sweep must exercise error paths");
    }
}
