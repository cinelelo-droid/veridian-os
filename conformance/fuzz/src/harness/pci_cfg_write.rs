//! Harness 5 — **PCI config writes**.
//!
//! The cfg-shadow's write-whitelist + drop-histogram surface of
//! `vmm_smoke/src/pt/cfgshadow.rs::CfgShadow` — the path guest-written
//! config dwords land on: `BadSize`/`Misaligned`/`OutOfRange` guards,
//! BAR probe/program rows, the COMMAND masked-forward door, the
//! STATUS W1C ignore, authored MSI field writes (`MsiProgrammed`),
//! the bounded MSI-X `msg_ctrl` door (`MsixMcForwarded`/`DoorRefused`),
//! and every whitelisted-else offset → `ReadOnly`/`Excised` drops
//! counted in `DropHistogram`.
//!
//! The shadow is built over `host::MockDoor` serving a
//! corpus-controlled 256-byte config image — so cap-chain attacks
//! (self-loops, >32-entry lists → `cap_walk_truncated`, pointers
//! under `0x40`) are in-scope too, not just the write surface.
//!
//! **Input encoding** (documented in `README.md`):
//! `declsel:u8 | image:256B | records…`, each record
//! `[off:u16][size:u8][pad:u8][value:u32]` (8 bytes).
//!
//! - `declsel[2:0]` — authored-extent preset for `declared_len`:
//!   0 = nothing authored; 1 = `{BAR0:4KiB}`;
//!   2 = `{BAR0:4KiB, BAR1:64KiB, ROM:8KiB}`; 3 = all six BARs 4KiB.
//! - `declsel[3]` — command door refuses (`DoorRefused`).
//! - `declsel[4]` — MSI-X msg-ctrl door refuses.
//!
//! Verdict = `build:<…>` then per-record `w<off>/<size>:<verdict>`
//! then `drops:<total>` + post-state `cmd:<shadowed command>` +
//! `cw:<command-door writes>` + `mw:<msix-door writes>`.
//!
//! **guest_control transfers**: `frame_decode` totality (random
//! images + records), `hello_validate` mutation (valid write batch
//! then field corruption), `validate_feature_set` packed-field
//! policy (offset/size/value bit-fields) — all in `sweep`.

use crate::corpus;
use crate::host::MockDoor;
use crate::prng::SplitMix64;
use crate::vmm_pt::cfgshadow::{self as cs, CfgShadow, DropClass, SLOT_COUNT};

fn verdict_name(v: cs::WriteVerdict) -> String {
    match v {
        cs::WriteVerdict::BarProbe { bar } => format!("bar-probe:{bar}"),
        cs::WriteVerdict::BarProgram { bar, base } => format!("bar-program:{bar}:{base:#x}"),
        cs::WriteVerdict::CommandForwarded { command } => format!("cmd-fwd:{command:#x}"),
        cs::WriteVerdict::StatusIgnored => "status-ignored".into(),
        cs::WriteVerdict::MsiProgrammed { cap } => format!("msi:{cap}"),
        cs::WriteVerdict::MsixMcForwarded { cap, mc } => format!("msix-mc:{cap}:{mc:#x}"),
        cs::WriteVerdict::Dropped { class } => format!("drop:{class:?}"),
    }
}

fn err_name(e: cs::ShadowError) -> String {
    match e {
        cs::ShadowError::NoDevice => "no-device".into(),
        cs::ShadowError::DoorRead { offset, .. } => format!("door-read:{offset:#x}"),
        cs::ShadowError::DoorWrite { .. } => "door-write".into(),
        cs::ShadowError::BadAccessSize { size } => format!("bad-size:{size}"),
        cs::ShadowError::Misaligned { offset, size } => format!("misaligned:{offset:#x}:{size}"),
        cs::ShadowError::OutOfRange { offset, size } => format!("oor:{offset:#x}:{size}"),
    }
}

/// The corpus verdict for one case.
pub fn run(input: &[u8]) -> String {
    if input.len() < 257 {
        return "short".into();
    }
    let declsel = input[0];
    let mut img = [0u8; 256];
    img.copy_from_slice(&input[1..257]);
    let declared = match declsel & 0x07 {
        1 => {
            let mut d = [0u32; SLOT_COUNT];
            d[0] = 4096;
            d
        }
        2 => {
            let mut d = [0u32; SLOT_COUNT];
            d[0] = 4096;
            d[1] = 65536;
            d[cs::ROM_BAR_INDEX] = 8192;
            d
        }
        3 => {
            let mut d = [0u32; SLOT_COUNT];
            for s in &mut d[..cs::BAR_COUNT] {
                *s = 4096;
            }
            d
        }
        _ => [0u32; SLOT_COUNT],
    };
    let mut door = MockDoor::new(img);
    door.refuse_command = declsel & 0x08 != 0;
    door.refuse_msix = declsel & 0x10 != 0;

    let mut v = Vec::new();
    let mut shadow = match CfgShadow::build(&mut door, declared) {
        Ok(s) => {
            let bars: Vec<String> = (0..SLOT_COUNT)
                .map(|b| format!("{:?}", s.bar_kind(b)))
                .collect();
            v.push(format!(
                "build:ok:caps{}:trunc{}:auth{:?}:msix{:?}:bars[{}]",
                s.capabilities().len(),
                s.cap_walk_truncated() as u8,
                s.authored_caps(),
                s.msix_cap(),
                bars.join(",")
            ));
            s
        }
        Err(e) => {
            v.push(format!("build:err:{}", err_name(e)));
            return v.join(";");
        }
    };

    let mut n = 0;
    for rec in input[257..].chunks(8) {
        if rec.len() < 8 {
            v.push("tail:short".into());
            break;
        }
        let off = u16::from_le_bytes([rec[0], rec[1]]);
        let size = rec[2];
        let value = u32::from_le_bytes(rec[4..8].try_into().unwrap());
        match shadow.write(&mut door, off, size, value) {
            Ok(w) => v.push(format!("w{off:#06x}/{size}:{}", verdict_name(w))),
            Err(e) => v.push(format!("w{off:#06x}/{size}:err:{}", err_name(e))),
        }
        n += 1;
        if n == 24 {
            v.push("rec:cap".into());
            break;
        }
    }
    if n == 0 {
        v.push("no-records".into());
    }
    let d = shadow.drops();
    v.push(format!(
        "drops:{}[{}/{}/{}/{}/{}/{}/{}/{}]",
        d.total(),
        d.count(DropClass::BadSize),
        d.count(DropClass::Misaligned),
        d.count(DropClass::OutOfRange),
        d.count(DropClass::BarPartial),
        d.count(DropClass::AbsentBar),
        d.count(DropClass::ReadOnly),
        d.count(DropClass::DoorRefused),
        d.count(DropClass::Excised),
    ));
    v.push(format!(
        "post:cmd:{:#x}:cw{}:mw{}",
        shadow.command(),
        door.command_writes.len(),
        door.msix_writes.len()
    ));
    v.join(";")
}

/// Replay the committed corpus against `expected.txt`.
pub fn run_corpus() -> corpus::Report {
    corpus::replay("pci-cfg-write", run)
}

/// A plausible virtio-function image for the mutation leg: vendor
/// `0x1AF4`, two mem32 BARs, an MSI cap at `0x40` → `0x50` MSI-X,
/// terminated chain.
fn valid_img() -> [u8; 256] {
    let mut img = [0u8; 256];
    img[0..4].copy_from_slice(&0x1041_1AF4u32.to_le_bytes()); // dev,vendor
    img[0x10..0x14].copy_from_slice(&0x0000_1000u32.to_le_bytes()); // BAR0 mem32
    img[0x14..0x18].copy_from_slice(&0x0000_2000u32.to_le_bytes()); // BAR1 mem32
    img[0x34] = 0x40; // cap ptr
    img[0x40] = 0x05; // MSI
    img[0x41] = 0x50; // next
    img[0x42] = 0x01; // msg ctrl: 64-bit off
    img[0x50] = 0x11; // MSI-X
    img[0x51] = 0x00; // next=0 → end
    img
}

/// A canonical write batch over the valid image.
fn valid_stream(r: &mut SplitMix64) -> Vec<u8> {
    let mut b = vec![2u8]; // declsel 2
    b.extend_from_slice(&valid_img());
    let recs: [(u16, u8, u32); 6] = [
        (0x04, 2, 0x0007),        // COMMAND IO|MEM|BM
        (0x06, 2, 0xFFFF),        // STATUS W1C
        (0x10, 4, 0x8000_0000),   // BAR0 program
        (0x10, 1, 0xFF),          // BAR0 byte → partial
        (0x50 + 2, 2, 0xC000),    // MSI-X msg ctrl
        (0x44, 4, r.next_u64() as u32), // MSI addr
    ];
    for (off, size, val) in recs {
        b.extend_from_slice(&off.to_le_bytes());
        b.push(size);
        b.push(0);
        b.extend_from_slice(&val.to_le_bytes());
    }
    b
}

/// Seeded legs. Returns `(cases, writes, refused)`.
pub fn sweep(seed: u64, iters: u64) -> (u64, u64, u64) {
    let mut r = SplitMix64::new(seed);
    let mut cases = 0u64;
    let mut writes = 0u64;
    let mut refused = 0u64;
    for i in 0..iters {
        let bytes = match i % 3 {
            0 => {
                // frame_decode transfer: declsel + random image + records.
                let mut b = vec![(r.next_u64() as u8) & 0x1F];
                let mut img = [0u8; 256];
                r.fill_bytes(&mut img);
                b.extend_from_slice(&img);
                for _ in 0..r.bounded(1, 8) {
                    let off = r.bounded(0, 0x200) as u16;
                    let size = match r.bounded(0, 4) {
                        0 => 1,
                        1 => 2,
                        2 => 4,
                        _ => r.bounded(0, 9) as u8,
                    };
                    b.extend_from_slice(&off.to_le_bytes());
                    b.push(size as u8);
                    b.push(0);
                    b.extend_from_slice(&(r.next_u64() as u32).to_le_bytes());
                }
                b
            }
            1 => {
                // valid batch then field corruption.
                let mut b = valid_stream(&mut r);
                for wi in 0..b.len() {
                    if r.bounded(0, 19) == 0 {
                        b[wi] = r.next_u64() as u8;
                    }
                }
                b
            }
            _ => {
                // Boundary fuzz: valid image, hostile record shapes.
                let mut b = vec![(r.bounded(0, 3) as u8) | ((r.bounded(0, 1) as u8) << 3) | ((r.bounded(0, 1) as u8) << 4)];
                b.extend_from_slice(&valid_img());
                for _ in 0..r.bounded(1, 6) {
                    let off = match r.bounded(0, 5) {
                        0 => if r.bounded(0, 1) == 0 { 0x04 } else { 0x06 }, // COMMAND/STATUS
                        1 => r.bounded(0x10, 0x28) as u16, // BAR region
                        2 => r.bounded(0x40, 0x80) as u16, // cap region
                        3 => r.bounded(0xF0, 0x110) as u16, // tail edge
                        4 => r.bounded(0, 0xFFF) as u16,
                        _ => 0xFFFE - r.bounded(0, 4) as u16,
                    };
                    let size = r.bounded(0, 8) as u8;
                    b.extend_from_slice(&off.to_le_bytes());
                    b.push(size);
                    b.push(0);
                    b.extend_from_slice(&(r.next_u64() as u32).to_le_bytes());
                }
                b
            }
        };
        let v = run(&bytes);
        cases += 1;
        writes += v.matches("w0x").count() as u64;
        if v.contains("drop:") || v.contains("err:") {
            refused += 1;
        }
    }
    (cases, writes, refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpus_replays_verbatim() {
        let rep = run_corpus();
        for (name, got, want) in &rep.mismatches {
            eprintln!("[pci-cfg-write] MISMATCH {name}: got `{got}` want `{want}`");
        }
        for name in &rep.unexpected {
            eprintln!("[pci-cfg-write] case without expected line: {name}");
        }
        assert!(rep.mismatches.is_empty(), "pci-cfg-write corpus mismatches");
        assert!(rep.unexpected.is_empty(), "pci-cfg-write corpus coverage holes");
        assert!(
            rep.orphans.is_empty(),
            "pci-cfg-write expected rows naming no case"
        );
        assert!(!rep.rows.is_empty(), "pci-cfg-write corpus is empty");
    }

    #[test]
    fn seeded_sweep_green() {
        let (cases, writes, refused) = sweep(0x1234_5678_9ABC_DEF0, 20_000);
        assert_eq!(cases, 20_000);
        assert!(writes > 0, "sweep must issue writes");
        assert!(refused > 0, "sweep must exercise refusals");
    }
}
