//! Harness 4 — **virtqueue descriptors**.
//!
//! The `vmm_smoke/src/virtio/queue` machinery: `QueueLayout::compute`'s
//! area validation, `SplitQueue::pop_avail`'s available-ring decode +
//! `walk_chain`'s descriptor-table validation (chain loops, OOB next,
//! `addr+len` overflow, unknown flag bits, indirect-table attacks,
//! desc-table wraps), and `vring_need_event`'s wrap-aware comparison.
//!
//! The corpus drives the armed queue engine of a real
//! `VirtioPciDevice` (BARs + negotiation + `enable_queue` per
//! `host.rs`) — the hostile material is the in-guest-RAM table content
//! and ring indices, exactly what the LDD-side driver writes.
//!
//! **Input encoding** (documented in `README.md`):
//! `mode:u8 | head:u16 | avail_idx:u16 | ndesc:u8 | desc-image | indirect-image`
//!
//! - `mode 0` — **chain walk**: `ndesc` (clamped to qsize=8) 16-byte
//!   descriptor entries are written at the direct table; remaining
//!   bytes are the indirect-table image at `ITAB` (consulted when any
//!   descriptor carries `INDIRECT`). `avail.ring[0]=head`,
//!   `avail.idx=avail_idx` posts the chain; `pop_avail` runs until it
//!   drains (`Ok(None)`), stalls on `Err`, or hits the 32-pop cap.
//! - `mode 1` — **layout compute**: first `2+8+8+8` bytes after mode
//!   decode `{size:u16, desc:u64, avail:u64, used:u64}` →
//!   `QueueLayout::compute` verdict.
//! - `mode 2` — **event comparison**: first 6 bytes after mode decode
//!   `{event, new, old}: u16` → `vring_need_event` verdict; plus
//!   `avail_idx`/`used_event` fed through `needs_irq` on the armed
//!   engine.
//!
//! `features` is negotiated with INDIRECT+EVENT_IDX on; a corpus case
//! whose mode byte has bit 7 set replays the SAME bytes with INDIRECT
//! withheld — the `IndirectNotNegotiated` lane.
//!
//! **guest_control transfers**: `frame_decode` totality (random table
//! images), `hello_validate` mutation (valid chain then single-field
//! corruption), `payload_decode` multi-shape sweeps — all in `sweep`.

use crate::corpus;
use crate::host::{self, put_desc, post_avail, ram_with, G0, ITAB, QMAX, RAM_LEN};
use crate::prng::SplitMix64;
use crate::vmm_virtio::pci::{self as vpci, VirtioPciDevice};
use crate::vmm_virtio::queue as vq;
use crate::vmm_virtio::queue::ValidatedDesc;

const NQ: usize = 1;

/// Armed device: negotiated `{lo,hi}` mask, q0 enabled at G0.
fn arm(lo: u32, hi: u32) -> (VirtioPciDevice<'static, NQ>, crate::vmm_virtio::guestmem::GuestMem<'static>) {
    let mut d = VirtioPciDevice::<NQ>::new(0x1041, 0x0180_00, host::DEVCFG, 0, QMAX, RAM_LEN as u64);
    let m = ram_with(RAM_LEN);
    host::program_bars(&mut d);
    host::negotiate_mask(&mut d, lo, hi);
    host::enable_queue(&mut d, 0, QMAX, G0).unwrap();
    (d, m)
}

const FULL_LO: u32 = (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32;
const FULL_HI: u32 = (vpci::VIRTIO_F_VERSION_1 >> 32) as u32;

/// `pop_avail` verdict for one attempt.
fn pop_name(r: Result<Option<vq::AvailChain>, vq::VirtqError>) -> String {
    match r {
        Ok(None) => "done".into(),
        Ok(Some(c)) => format!("pop:h{}:n{}:t{}", c.head, c.len, c.total_bytes),
        Err(e) => format!("err:{e:?}"),
    }
}

fn run_walk(input: &[u8], indirect_ok: bool) -> String {
    let lo = if indirect_ok { FULL_LO } else { vpci::VIRTIO_F_EVENT_IDX as u32 };
    let (mut d, mut m) = arm(lo, FULL_HI);
    let head = u16::from_le_bytes([input[1], input[2]]);
    let avail_idx = u16::from_le_bytes([input[3], input[4]]);
    let descs = &input[6..];
    let ndesc = (input[5] as usize).min(QMAX as usize).min(descs.len() / 16);
    for i in 0..ndesc {
        let e = &descs[i * 16..(i + 1) * 16];
        let addr = u64::from_le_bytes(e[0..8].try_into().unwrap());
        let len = u32::from_le_bytes(e[8..12].try_into().unwrap());
        let flags = u16::from_le_bytes(e[12..14].try_into().unwrap());
        let next = u16::from_le_bytes(e[14..16].try_into().unwrap());
        put_desc(&mut m, G0.desc, i as u16, addr, len, flags, next);
    }
    let itab = &descs[ndesc * 16..];
    let ilen = itab.len().min(0x1000);
    if ilen > 0 {
        m.copy_in(ITAB, &itab[..ilen]).unwrap();
    }
    post_avail(&mut m, G0, 0, head, avail_idx);

    let eng = d.queue_engine_mut(0).expect("q0 enabled");
    let mut scratch: [Option<ValidatedDesc>; QMAX as usize] = [None; QMAX as usize];
    let mut v = Vec::new();
    for _ in 0..32 {
        match eng.pop_avail(&mut m, &mut scratch) {
            Ok(None) => {
                v.push("done".into());
                break;
            }
            r => {
                let name = pop_name(r);
                let stop = name.starts_with("err:");
                v.push(name);
                if stop {
                    break;
                }
            }
        }
    }
    v.push(format!("nr{}", d.needs_reset() as u8));
    v.join(";")
}

fn run_layout(input: &[u8]) -> String {
    let size = u16::from_le_bytes([input[1], input[2]]);
    let desc = u64::from_le_bytes(input[3..11].try_into().unwrap());
    let avail = u64::from_le_bytes(input[11..19].try_into().unwrap());
    let used = u64::from_le_bytes(input[19..27].try_into().unwrap());
    match vq::QueueLayout::compute(size, desc, avail, used, RAM_LEN as u64) {
        Ok(l) => format!("layout:ok:{:#x}:{:#x}", l.used_event_gpa(), l.avail_event_gpa()),
        Err(e) => format!("layout:err:{e:?}"),
    }
}

fn run_event(input: &[u8], indirect_ok: bool) -> String {
    let event = u16::from_le_bytes([input[1], input[2]]);
    let new = u16::from_le_bytes([input[3], input[4]]);
    let old = u16::from_le_bytes([input[5], input[6]]);
    let mut v = vec![format!(
        "need:{}",
        vq::vring_need_event(event, new, old)
    )];
    // Then the armed engine's `needs_irq` read with the case's
    // `used_event` value written at the avail-ring tail and nothing
    // published — the suppression path's honest verdict on a clean
    // engine.
    let lo = if indirect_ok { FULL_LO } else { vpci::VIRTIO_F_EVENT_IDX as u32 };
    let (mut d, mut m) = arm(lo, FULL_HI);
    m.write_obj_unaligned::<u16>(G0.avail + 4 + 2 * u64::from(QMAX), event)
        .unwrap();
    let eng = d.queue_engine_mut(0).expect("q0 enabled");
    match eng.needs_irq(&mut m) {
        Ok(b) => v.push(format!("irq:{b}")),
        Err(e) => v.push(format!("irq:err:{e:?}")),
    }
    v.push(format!("nr{}", d.needs_reset() as u8));
    v.join(";")
}

/// The corpus verdict for one case.
pub fn run(input: &[u8]) -> String {
    if input.len() < 6 {
        return "short".into();
    }
    let indirect_ok = input[0] & 0x80 == 0;
    match input[0] & 0x7F {
        0 => {
            if input.len() < 6 + 16 {
                return "short".into();
            }
            run_walk(input, indirect_ok)
        }
        1 => {
            if input.len() < 27 {
                return "short".into();
            }
            run_layout(input)
        }
        2 => {
            if input.len() < 7 {
                return "short".into();
            }
            run_event(input, indirect_ok)
        }
        _ => "mode:unknown".into(),
    }
}

/// Replay the committed corpus against `expected.txt`.
pub fn run_corpus() -> corpus::Report {
    corpus::replay("virtq-desc", run)
}

/// A canonical valid walk case: 2-desc chain `0(NEXT)->1`, buf in RAM,
/// avail idx=1 — the stream mutation legs corrupt.
fn valid_walk(r: &mut SplitMix64) -> Vec<u8> {
    let mut b = vec![0u8, 0, 0, 1, 0, 2];
    b.extend_from_slice(&vq::encode_desc(host::BUF, 64, vq::VIRTQ_DESC_F_NEXT, 1));
    b.extend_from_slice(&vq::encode_desc(
        host::BUF + 64,
        64,
        if r.bounded(0, 1) == 0 { 0 } else { vq::VIRTQ_DESC_F_WRITE },
        0,
    ));
    b
}

/// Seeded legs. Returns `(cases, pops, err_verdicts)`.
pub fn sweep(seed: u64, iters: u64) -> (u64, u64, u64) {
    let mut r = SplitMix64::new(seed);
    let mut cases = 0u64;
    let mut pops = 0u64;
    let mut errs = 0u64;
    for i in 0..iters {
        let bytes = match i % 4 {
            0 => {
                // frame_decode transfer: random walk input 32–160 B.
                let n = r.bounded(32, 160) as usize;
                let mut b = vec![0u8; n];
                r.fill_bytes(&mut b);
                b[0] = 0;
                b
            }
            1 => {
                // valid-then-corrupt: canonical chain + byte mutation.
                let mut b = valid_walk(&mut r);
                for wi in 0..b.len() {
                    if r.bounded(0, 9) == 0 {
                        b[wi] = r.next_u64() as u8;
                    }
                }
                b
            }
            2 => {
                // Structured desc-shape fuzz: random chains with the
                // hostile shapes biased (loops, OOB next, flag bits,
                // indirect legs).
                let nd = r.bounded(1, 8) as usize;
                let mut b = vec![0u8, 0, 0, 1, 0, nd as u8];
                for j in 0..nd {
                    let addr = match r.bounded(0, 4) {
                        0 => host::BUF + r.bounded(0, 0x1_0000),
                        1 => ITAB,
                        2 => r.next_u64() & !0xF,      // possibly OOB
                        3 => u64::MAX - r.bounded(0, 0xFF),
                        _ => r.bounded(0, RAM_LEN as u64) & !0x3,
                    };
                    let len = match r.bounded(0, 4) {
                        0 => r.bounded(0, 128) as u32,
                        1 => u32::MAX - r.bounded(0, 64) as u32,
                        2 => 0,
                        _ => r.next_u64() as u32,
                    };
                    let flags = match r.bounded(0, 4) {
                        0 => r.bounded(0, 7) as u16,  // known + unknown
                        1 => vq::VIRTQ_DESC_F_NEXT,
                        2 => vq::VIRTQ_DESC_F_INDIRECT,
                        3 => vq::VIRTQ_DESC_F_INDIRECT | vq::VIRTQ_DESC_F_NEXT,
                        _ => r.next_u64() as u16,
                    };
                    let next = match r.bounded(0, 4) {
                        0 => ((j + 1) % nd.max(1)) as u16,  // chains + loops
                        1 => j as u16,                      // self-loop
                        2 => r.bounded(0, 0x20) as u16,     // OOB nexts
                        _ => r.next_u64() as u16,
                    };
                    b.extend_from_slice(&vq::encode_desc(addr, len, flags, next));
                }
                // Some indirect-table bytes for INDIRECT flags.
                let itn = r.bounded(0, 48) as usize;
                let mut it = vec![0u8; itn];
                r.fill_bytes(&mut it);
                b.extend_from_slice(&it);
                b
            }
            _ => {
                // Layout + event legs.
                let mut b = vec![r.bounded(1, 2) as u8];
                let mut t = vec![0u8; 26];
                r.fill_bytes(&mut t);
                b.extend_from_slice(&t);
                b
            }
        };
        let v = run(&bytes);
        cases += 1;
        pops += v.matches("pop:").count() as u64;
        if v.contains("err:") {
            errs += 1;
        }
    }
    (cases, pops, errs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpus_replays_verbatim() {
        let rep = run_corpus();
        for (name, got, want) in &rep.mismatches {
            eprintln!("[virtq-desc] MISMATCH {name}: got `{got}` want `{want}`");
        }
        for name in &rep.unexpected {
            eprintln!("[virtq-desc] case without expected line: {name}");
        }
        assert!(rep.mismatches.is_empty(), "virtq-desc corpus mismatches");
        assert!(rep.unexpected.is_empty(), "virtq-desc corpus coverage holes");
        assert!(
            rep.orphans.is_empty(),
            "virtq-desc expected rows naming no case"
        );
        assert!(!rep.rows.is_empty(), "virtq-desc corpus is empty");
    }

    #[test]
    fn seeded_sweep_green() {
        let (cases, _pops, errs) = sweep(0x1234_5678_9ABC_DEF0, 20_000);
        assert_eq!(cases, 20_000);
        assert!(errs > 0, "sweep must exercise error paths");
    }
}
