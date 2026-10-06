//! IOMMU products on the shared exact-prefix BFS. All translation, IOTLB,
//! permission verdicts, fault records and DMA copies execute production code.
//! The independent oracle describes fixture mappings and published cache epochs.
use crate::{
    bfs::{self, Counts},
    iommu::*,
    native_iommu::{intel_caps, intel_encoding as enc, intel_invscope as inv},
    native_mapper,
    products::{Trace, prefixes},
    virtio::guestmem::GuestMem,
};
use std::collections::BTreeMap;
const RID: [u16; 2] = [0x0008, 0x0108];
const ROOT: [u64; 2] = [0x1000, 0x5000];
const DATA: [u64; 4] = [0xa000, 0xb000, 0xc000, 0xd000];
const NEW: u64 = 0xe000;
const IOVA: [u64; 2] = [0x4000, 0x5000];
fn p(bits: u8) -> Perms {
    Perms {
        read: bits & 1 != 0,
        write: bits & 2 != 0,
    }
}
fn leaf(aw: u8, domain: usize, page: usize) -> u64 {
    ROOT[domain] + (aw as u64 + 1) * PAGE + (4 + page as u64) * 8
}
fn fixture(aw: u8) -> (Vec<u8>, Vtd) {
    let mut bytes = vec![0u8; 0x10000];
    let mut mem = GuestMem::new(&mut bytes);
    let mut vtd = Vtd::new();
    for d in 0..2 {
        for level in 0..=aw {
            let table = ROOT[d] + level as u64 * PAGE;
            mem.write_obj(table, (table + PAGE) | 3).unwrap();
        }
        for page in 0..2 {
            mem.write_obj(leaf(aw, d, page), DATA[d * 2 + page] | 3)
                .unwrap();
            mem.write_obj(DATA[d * 2 + page], (0x91 + d * 2 + page) as u8)
                .unwrap();
        }
        vtd.create_domain((d + 1) as u16, ROOT[d], aw).unwrap();
        vtd.attach(RID[d], (d + 1) as u16).unwrap();
    }
    mem.write_obj(NEW, 0xa5u8).unwrap();
    vtd.set_enabled(true);
    (bytes, vtd)
}
fn snapshot(bytes: &[u8], vtd: &Vtd, outcomes: &[String]) -> String {
    // Full state, not a hash: every nonzero byte has its original offset.
    let ram: Vec<_> = bytes.iter().enumerate().filter(|(_, v)| **v != 0).collect();
    format!("{vtd:?}/{outcomes:?}/{ram:?}")
}
fn finish(
    bytes: &[u8],
    vtd: &Vtd,
    outcomes: &[String],
    why: Option<String>,
    tally: Counts,
) -> (String, Option<String>, Counts) {
    (snapshot(bytes, vtd, outcomes), why, tally)
}
fn require(ok: bool, why: &mut Option<String>, message: impl Into<String>) {
    if !ok && why.is_none() {
        *why = Some(message.into());
    }
}
fn movement(result: &Result<(), Fault>, index: usize, s: &Trace, tally: &mut Counts) {
    if index + 1 == s.steps.len() {
        tally.completions = u64::from(result.is_ok());
        tally.rejects = u64::from(result.is_err());
    }
}
fn routing(s: &Trace) -> (String, Option<String>, Counts) {
    let (mut bytes, mut vtd) = fixture(s.seed as u8);
    let mut bound = [Some(1u16), Some(2u16)];
    let mut why = None;
    let mut outcomes = vec![];
    let mut tally = Counts::default();
    for (index, &a) in s.steps.iter().enumerate() {
        if a < 6 {
            let device = (a / 3) as usize;
            if a % 3 == 0 {
                let result = vtd.detach(RID[device]);
                require(result.is_ok(), &mut why, "I4 detach refused");
                bound[device] = None;
                outcomes.push(format!("detach{device}:{result:?}"));
            } else {
                let did = (a % 3) as u16;
                let expected = if bound[device].is_some_and(|old| old != did) {
                    Err(ControlError::DeviceBusy)
                } else {
                    Ok(())
                };
                let result = vtd.attach(RID[device], did);
                require(
                    result == expected,
                    &mut why,
                    "I1 cross-DID attach must refuse until detach",
                );
                if result.is_ok() {
                    bound[device] = Some(did);
                }
                outcomes.push(format!("attach{device}/{did}:{result:?}"));
            }
        } else {
            let device = (a - 6) as usize;
            let before = vtd.dma_bytes;
            let mut buffer = [0x55u8];
            let result = vtd.dma_read(
                &GuestMem::new(&mut bytes),
                Request::new(RID[device], IOVA[0], Access::Read),
                &mut buffer,
            );
            match bound[device] {
                Some(did) => {
                    require(
                        result.is_ok()
                            && buffer[0] == 0x91 + (did as u8 - 1) * 2
                            && vtd.dma_bytes == before + 1,
                        &mut why,
                        format!(
                            "I1 wrong full-RID domain data: rid={:#x} did={did} {result:?} {buffer:?}",
                            RID[device]
                        ),
                    );
                }
                None => require(
                    result.is_err_and(|f| f.reason == FaultReason::ContextMissing)
                        && buffer == [0x55]
                        && vtd.dma_bytes == before,
                    &mut why,
                    "I4 post-detach DMA reached an old domain",
                ),
            }
            outcomes.push(format!("read{device}:{result:?}/{buffer:?}"));
            movement(&result, index, s, &mut tally);
        }
        for d in 0..2 {
            require(
                vtd.context(RID[d]).map(|c| c.did) == bound[d],
                &mut why,
                "I1 context and domain lifecycle disagree",
            );
        }
    }
    finish(&bytes, &vtd, &outcomes, why, tally)
}
fn cache(s: &Trace) -> (String, Option<String>, Counts) {
    let (mut bytes, mut vtd) = fixture(0);
    let mut maps = [Some(DATA[0]), Some(DATA[1]), Some(DATA[2])];
    let mut cached: BTreeMap<(u16, u64), Cached> = BTreeMap::new();
    let mut generation = 3u64;
    let selected = [
        Scope::Global,
        Scope::Domain(1),
        Scope::Page {
            did: 1,
            base: IOVA[0],
            am: 0,
        },
    ][s.seed];
    let mut why = None;
    let mut outcomes = vec![];
    let mut tally = Counts::default();
    for (index, &a) in s.steps.iter().enumerate() {
        match a {
            0..=2 => {
                let q = a as usize;
                let did = if q == 2 { 2 } else { 1 };
                let iova = IOVA[usize::from(q == 1)] + 7;
                let key = (did, iova & !(PAGE - 1));
                let old = cached.get(&key).copied();
                let output = old.map(|e| e.output).or(maps[q]);
                let result = vtd.translate(
                    &GuestMem::new(&mut bytes),
                    Request::new(RID[usize::from(q == 2)], iova, Access::Read),
                );
                if let Some(output) = output {
                    let expected = Translation {
                        gpa: output + 7,
                        did: Some(did),
                        perms: Perms::RW,
                        origin: if old.is_some() {
                            Origin::Cache
                        } else {
                            Origin::Walk
                        },
                        generation: old.map(|e| e.generation).unwrap_or(generation),
                    };
                    require(
                        result == Ok(expected),
                        &mut why,
                        format!("I2 wrong published translation: {result:?} != {expected:?}"),
                    );
                    cached.entry(key).or_insert(Cached {
                        did,
                        page: key.1,
                        output,
                        perms: Perms::RW,
                        generation,
                    });
                } else {
                    require(
                        result.is_err_and(|f| f.reason == FaultReason::ReadDenied),
                        &mut why,
                        "I2 unmapped IOVA answered after invalidation",
                    );
                }
                outcomes.push(format!("read{q}:{result:?}"));
                if index + 1 == s.steps.len() {
                    tally.completions = u64::from(result.is_ok());
                    tally.rejects = u64::from(result.is_err());
                }
            }
            3 | 5 | 7 => {
                let q = match a {
                    3 => 0,
                    5 => 1,
                    _ => 2,
                };
                maps[q] = if a == 5 { None } else { Some(NEW) };
                GuestMem::new(&mut bytes)
                    .write_obj(
                        leaf(0, usize::from(q == 2), usize::from(q == 1)),
                        maps[q].map(|g| g | 3).unwrap_or(0),
                    )
                    .unwrap();
                outcomes.push(format!("raw-table-edit{q}"));
            }
            4 | 6 => {
                let scope = if a == 4 {
                    selected
                } else {
                    Scope::Page {
                        did: 2,
                        base: IOVA[0],
                        am: 0,
                    }
                };
                let matches = |e: &Cached| match scope {
                    Scope::Global => true,
                    Scope::Domain(did) => e.did == did,
                    Scope::Page { did, base, am } => {
                        e.did == did && (base..base + (PAGE << am)).contains(&e.page)
                    }
                };
                let before = cached.len();
                cached.retain(|_, e| !matches(e));
                let removed = vtd.invalidate(scope).unwrap();
                generation += 1;
                require(
                    removed == before - cached.len(),
                    &mut why,
                    "I2 PSI removed too many or too few entries",
                );
                outcomes.push(format!("invalidate:{scope:?}/{removed}"));
                if index + 1 == s.steps.len() {
                    tally.resets = 1;
                }
            }
            _ => unreachable!(),
        }
        let actual: BTreeMap<_, _> = vtd
            .cached()
            .iter()
            .flatten()
            .map(|e| ((e.did, e.page), *e))
            .collect();
        require(
            actual == cached,
            &mut why,
            format!(
                "I2 cache conservation including unrelated PSI entries: {actual:?} != {cached:?}"
            ),
        );
    }
    finish(&bytes, &vtd, &outcomes, why, tally)
}
fn permissions(s: &Trace) -> (String, Option<String>, Counts) {
    let aw = (s.seed / 16) as u8;
    let leaf_bits = (s.seed % 16 / 4) as u8;
    let mut parent_bits = (s.seed % 4) as u8;
    let (mut bytes, mut vtd) = fixture(aw);
    {
        let mut mem = GuestMem::new(&mut bytes);
        mem.write_obj(ROOT[0], (ROOT[0] + PAGE) | parent_bits as u64)
            .unwrap();
        mem.write_obj(leaf(aw, 0, 0), DATA[0] | leaf_bits as u64)
            .unwrap();
    }
    let mut cached_bits = None;
    let mut outcomes = vec![];
    let mut why = None;
    let mut tally = Counts::default();
    for (index, &a) in s.steps.iter().enumerate() {
        match a {
            0..=2 => {
                let access = if a == 1 { Access::Write } else { Access::Read };
                let iova = if a == 2 {
                    1u64 << (30 + aw as u32 * 9)
                } else {
                    IOVA[0]
                };
                let bits = cached_bits.unwrap_or(parent_bits & leaf_bits);
                let allowed = a != 2 && bits & (if access == Access::Read { 1 } else { 2 }) != 0;
                let before = vtd.dma_bytes;
                let old_data = bytes[DATA[0] as usize];
                let mut buffer = [0x55];
                let mut mem = GuestMem::new(&mut bytes);
                let r = Request::new(RID[0], iova, access);
                let result = if access == Access::Read {
                    vtd.dma_read(&mem, r, &mut buffer)
                } else {
                    vtd.dma_write(&mut mem, r, &[0x71])
                };
                require(
                    result.is_ok() == allowed,
                    &mut why,
                    format!(
                        "I3 effective R/W verdict: leaf={leaf_bits} parent={parent_bits} cache={cached_bits:?} access={access:?} {result:?}"
                    ),
                );
                if allowed {
                    cached_bits.get_or_insert(bits);
                    require(
                        vtd.dma_bytes == before + 1,
                        &mut why,
                        "I3 permitted copy absent",
                    );
                    if access == Access::Read {
                        require(buffer[0] == old_data, &mut why, "I3 wrong permitted data");
                    }
                } else {
                    let expected = if a == 2 {
                        FaultReason::AddressWidth
                    } else if access == Access::Read {
                        FaultReason::ReadDenied
                    } else {
                        FaultReason::WriteDenied
                    };
                    require(
                        result.is_err_and(|f| f.reason == expected)
                            && vtd.dma_bytes == before
                            && bytes[DATA[0] as usize] == old_data
                            && buffer == [0x55],
                        &mut why,
                        "I3 fault did not refuse the data movement",
                    );
                }
                outcomes.push(format!("dma:{access:?}/{iova:#x}/{result:?}/{buffer:?}"));
                movement(&result, index, s, &mut tally);
            }
            3 => {
                parent_bits = 0;
                GuestMem::new(&mut bytes)
                    .write_obj(ROOT[0], ROOT[0] + PAGE)
                    .unwrap();
                outcomes.push("raw parent permission clear".into());
            }
            4 => {
                vtd.invalidate(Scope::Global).unwrap();
                cached_bits = None;
                outcomes.push("publish permission clear".into());
            }
            _ => unreachable!(),
        }
    }
    finish(&bytes, &vtd, &outcomes, why, tally)
}
fn remap(s: &Trace) -> (String, Option<String>, Counts) {
    let initial = (s.seed + 1) as u8;
    let (mut bytes, mut vtd) = fixture(0);
    GuestMem::new(&mut bytes)
        .write_obj(leaf(0, 0, 0), DATA[0] | initial as u64)
        .unwrap();
    let mut mapping = Some((DATA[0], initial));
    let mut attached = true;
    let mut why = None;
    let mut outcomes = vec![];
    let mut tally = Counts::default();
    for (index, &a) in s.steps.iter().enumerate() {
        match a {
            0 | 1 => {
                let write = a == 1;
                let before_ram = bytes.clone();
                let before = vtd.dma_bytes;
                let mut buffer = [0x55];
                let mut mem = GuestMem::new(&mut bytes);
                let r = Request::new(
                    RID[0],
                    IOVA[0],
                    if write { Access::Write } else { Access::Read },
                );
                let result = if write {
                    vtd.dma_write(&mut mem, r, &[0x61])
                } else {
                    vtd.dma_read(&mem, r, &mut buffer)
                };
                let allowed = attached
                    && mapping.is_some_and(|(_, bits)| bits & (if write { 2 } else { 1 }) != 0);
                require(
                    result.is_ok() == allowed,
                    &mut why,
                    "I6 fault/remap permission or detach verdict mismatch",
                );
                if allowed {
                    let gpa = mapping.unwrap().0 as usize;
                    require(
                        vtd.dma_bytes == before + 1
                            && (if write {
                                bytes[gpa] == 0x61
                            } else {
                                buffer[0] == before_ram[gpa]
                            }),
                        &mut why,
                        "I6 remap answered through an old frame",
                    );
                } else {
                    require(
                        before_ram == bytes && buffer == [0x55] && vtd.dma_bytes == before,
                        &mut why,
                        "I6 fault completed or partially mutated data",
                    );
                }
                outcomes.push(format!("dma{a}:{result:?}/{buffer:?}"));
                movement(&result, index, s, &mut tally);
            }
            2 => {
                let r = vtd.unmap_page(&mut GuestMem::new(&mut bytes), 1, IOVA[0]);
                require(r.is_ok(), &mut why, "I6 unmap failed");
                mapping = None;
                outcomes.push(format!("unmap:{r:?}"));
            }
            3 | 4 => {
                let before = vtd.clone();
                let before_ram = bytes.clone();
                let gpa = if a == 3 { NEW } else { DATA[0] };
                let r = vtd.map_page(&mut GuestMem::new(&mut bytes), 1, IOVA[0], gpa, Perms::RW);
                if mapping.is_some() {
                    require(
                        r == Err(ControlError::AlreadyMapped)
                            && before == vtd
                            && before_ram == bytes,
                        &mut why,
                        "A4 live overlap silently replaced or mutated state",
                    );
                } else {
                    require(r.is_ok(), &mut why, "A4 vacant install refused");
                    mapping = Some((gpa, 3));
                }
                outcomes.push(format!("map{gpa:#x}:{r:?}"));
            }
            5 => {
                for i in 0..FAULTS {
                    vtd.acknowledge_fault(i, FRCD_F);
                }
                vtd.acknowledge_status(PFO);
                outcomes.push("fault W1C".into());
            }
            6 => {
                vtd.detach(RID[0]).unwrap();
                attached = false;
                outcomes.push("detach".into());
            }
            7 => {
                vtd.attach(RID[0], 1).unwrap();
                attached = true;
                outcomes.push("attach".into());
            }
            _ => unreachable!(),
        }
        if !attached {
            require(
                vtd.cached().iter().flatten().all(|e| e.did != 1),
                &mut why,
                "I4 detached DID retained a cached translation",
            );
        }
    }
    finish(&bytes, &vtd, &outcomes, why, tally)
}
fn context(s: &Trace) -> (String, Option<String>, Counts) {
    let (mut bytes, mut vtd) = fixture(0);
    let valid = s.seed & 1 != 0;
    let tt = ((s.seed / 2) % 4) as u8;
    let did = if s.seed / 8 == 0 { 1 } else { 9 };
    vtd.program_context(Context {
        rid: RID[0],
        valid,
        did,
        translation_type: tt,
    })
    .unwrap();
    let mut enabled = true;
    let mut why = None;
    let mut outcomes = vec![];
    let mut tally = Counts::default();
    for (index, &a) in s.steps.iter().enumerate() {
        if a == 3 {
            enabled = !enabled;
            vtd.set_enabled(enabled);
            outcomes.push(format!("TE={enabled}"));
            continue;
        }
        let mut request = Request::new(RID[0], IOVA[0], Access::Read);
        if a == 1 {
            request.pasid = Some(0x12345);
        }
        if a == 2 {
            request.address_type = 2;
        }
        let result = vtd.translate(&GuestMem::new(&mut bytes), request);
        let expected_fault = if !enabled {
            None
        } else if a != 0 {
            Some(FaultReason::UnsupportedRequest)
        } else if !valid {
            Some(FaultReason::ContextMissing)
        } else if tt == 2 {
            None
        } else if tt != 0 {
            Some(FaultReason::TranslationType)
        } else if did == 9 {
            Some(FaultReason::ContextInvalid)
        } else {
            None
        };
        match expected_fault {
            Some(reason) => {
                require(
                    result.is_err_and(|f| f.reason == reason),
                    &mut why,
                    format!("A1 valid/DID/TT/unsupported verdict: {result:?} expected={reason:?}"),
                );
                let Some(fault) = result.err() else {
                    continue;
                };
                let words = fault.words();
                let decoded = enc::decode_frcd(words[0], words[1]);
                require(
                    decoded.present
                        && decoded.read_type
                        && decoded.source_id == RID[0]
                        && decoded.reason == reason as u8
                        && decoded.address_type == request.address_type
                        && decoded.pasid_present == request.pasid.is_some()
                        && decoded.pasid == request.pasid.unwrap_or(0)
                        && decoded.fault_iova == IOVA[0],
                    &mut why,
                    "A6 wrong FRCD request identity",
                );
            }
            None => {
                require(
                    result.is_ok_and(|t| {
                        if !enabled || tt == 2 {
                            t.gpa == IOVA[0] && t.origin == Origin::Bypass
                        } else {
                            t.gpa == DATA[0] && t.did == Some(1)
                        }
                    }),
                    &mut why,
                    "A1 explicit untranslated path or SLPT target wrong",
                );
            }
        }
        outcomes.push(format!("request{a}:{result:?}"));
        if index + 1 == s.steps.len() {
            tally.completions = u64::from(result.is_ok());
            tally.rejects = u64::from(result.is_err());
        }
    }
    finish(&bytes, &vtd, &outcomes, why, tally)
}
fn boundary(s: &Trace) -> (String, Option<String>, Counts) {
    let (mut bytes, mut vtd) = fixture(0);
    let mut outcomes = vec![];
    let mut why = None;
    let mut tally = Counts::default();
    // Script phases are input labels, replayed on real production state.
    for (step, _) in s.steps.iter().enumerate() {
        match s.seed {
            0 => match step {
                0 => {
                    let before = vtd.clone();
                    require(
                        vtd.free_domain(1) == Err(ControlError::DomainBusy) && before == vtd,
                        &mut why,
                        "I4 free of attached DID mutated state",
                    );
                }
                1 => {
                    vtd.translate(
                        &GuestMem::new(&mut bytes),
                        Request::new(RID[0], IOVA[0], Access::Read),
                    )
                    .unwrap();
                }
                2 => {
                    vtd.detach(RID[0]).unwrap();
                }
                3 => {
                    vtd.free_domain(1).unwrap();
                }
                4 => {
                    vtd.create_domain(1, ROOT[1], 0).unwrap();
                }
                5 => {
                    vtd.attach(RID[0], 1).unwrap();
                }
                6..=11 => {
                    let r = vtd.translate(
                        &GuestMem::new(&mut bytes),
                        Request::new(RID[0], IOVA[0], Access::Read),
                    );
                    require(
                        r.is_ok_and(|t| t.gpa == DATA[2] && t.did == Some(1)),
                        &mut why,
                        "I4 recycled DID resurrected old context/cache",
                    );
                    outcomes.push(format!("new-DID-root:{r:?}"));
                }
                _ => unreachable!(),
            },
            1 => match step {
                0 => {
                    let mut mem = GuestMem::new(&mut bytes);
                    for i in 0..17 {
                        mem.write_obj(leaf(0, 0, 0) + i * 8, DATA[0] | 3).unwrap();
                    }
                }
                1 => {
                    for i in 0..17 {
                        vtd.translate(
                            &GuestMem::new(&mut bytes),
                            Request::new(RID[0], IOVA[0] + i * PAGE, Access::Read),
                        )
                        .unwrap();
                    }
                    require(
                        vtd.cached().iter().flatten().count() == CACHE
                            && !vtd.cached().iter().flatten().any(|e| e.page == IOVA[0]),
                        &mut why,
                        "I2 bounded RR cache did not evict oldest entry",
                    );
                }
                2 => {
                    let before = vtd.clone();
                    require(
                        vtd.invalidate(Scope::Page {
                            did: 1,
                            base: IOVA[0] + 1,
                            am: 1,
                        }) == Err(ControlError::BadScope)
                            && before == vtd,
                        &mut why,
                        "I2 malformed PSI mutated cache",
                    );
                }
                3 => {
                    let old: Vec<_> = vtd
                        .cached()
                        .iter()
                        .flatten()
                        .copied()
                        .filter(|e| e.page >= 0x6000)
                        .collect();
                    require(
                        vtd.invalidate(Scope::Page {
                            did: 1,
                            base: 0x4000,
                            am: 1,
                        }) == Ok(1),
                        &mut why,
                        "I2 AM=1 eviction count",
                    );
                    let new: Vec<_> = vtd.cached().iter().flatten().copied().collect();
                    require(
                        old == new,
                        &mut why,
                        "I2 multi-page PSI evicted unrelated entries",
                    );
                }
                4..=11 => {
                    let r = vtd.translate(
                        &GuestMem::new(&mut bytes),
                        Request::new(RID[0], IOVA[0], Access::Read),
                    );
                    require(r.is_ok(), &mut why, "I2 re-walk after RR/PSI failed");
                    outcomes.push(format!("rr:{r:?}"));
                }
                _ => unreachable!(),
            },
            2 => match step {
                0..=5 => {
                    let r = Request::new(
                        0x1234,
                        0x8123 + step as u64 * PAGE,
                        if step % 2 == 0 {
                            Access::Read
                        } else {
                            Access::Write
                        },
                    );
                    let f = vtd.translate(&GuestMem::new(&mut bytes), r);
                    require(
                        f.is_err_and(|f| f.reason == FaultReason::ContextMissing),
                        &mut why,
                        "A6 missing context completed",
                    );
                    if step < FAULTS {
                        require(
                            vtd.fault_words(step) == f.err().map(Fault::words),
                            &mut why,
                            "A6 missing FRCD record before overflow",
                        );
                    }
                    require(
                        vtd.fault_status() & PPF != 0
                            && (vtd.fault_status() & PFO != 0) == (step >= FAULTS),
                        &mut why,
                        "A6 PPF/PFO ordering",
                    );
                }
                6 => {
                    let before = vtd.clone();
                    vtd.acknowledge_fault(0, 0);
                    vtd.acknowledge_fault(99, FRCD_F);
                    require(
                        before == vtd,
                        &mut why,
                        "A6 non-F/bad-index acknowledgment mutated records",
                    );
                }
                7 => {
                    vtd.acknowledge_fault(0, FRCD_F);
                    require(
                        vtd.fault_words(0).is_none() && enc::fsts_fri(vtd.fault_status()) == 1,
                        &mut why,
                        "A6 FRCD release/FRI failed",
                    );
                }
                8 => {
                    vtd.acknowledge_status(PFO | PPF);
                    require(
                        vtd.fault_status() & PFO == 0 && vtd.fault_status() & PPF != 0,
                        &mut why,
                        "A6 PPF was cleared without releasing records",
                    );
                }
                9 => {
                    vtd.translate(
                        &GuestMem::new(&mut bytes),
                        Request::new(0x1234, IOVA[0], Access::Write),
                    )
                    .err()
                    .unwrap();
                    require(
                        vtd.fault_words(0).is_some(),
                        &mut why,
                        "A6 released fault slot not reused",
                    );
                }
                10 | 11 => {
                    for i in 0..FAULTS {
                        vtd.acknowledge_fault(i, FRCD_F);
                    }
                    require(
                        vtd.fault_status() & PPF == 0,
                        &mut why,
                        "A6 released records still pending",
                    );
                }
                _ => unreachable!(),
            },
            3 => match step {
                0 => {
                    vtd.unmap_page(&mut GuestMem::new(&mut bytes), 1, IOVA[1])
                        .unwrap();
                    bytes[0xafff] = 0x99;
                }
                1 => {
                    let before = bytes.clone();
                    let n = vtd.dma_bytes;
                    let r = vtd.dma_write(
                        &mut GuestMem::new(&mut bytes),
                        Request::new(RID[0], 0x4fff, Access::Write),
                        &[0x11, 0x22],
                    );
                    require(
                        r.is_err() && before == bytes && n == vtd.dma_bytes,
                        &mut why,
                        "I3 cross-page fault partially moved data",
                    );
                    outcomes.push(format!("cross-write:{r:?}"));
                }
                2 => {
                    let mut buffer = [0x55; 2];
                    let r = vtd.dma_read(
                        &GuestMem::new(&mut bytes),
                        Request::new(RID[0], 0x4fff, Access::Read),
                        &mut buffer,
                    );
                    require(
                        r.is_err() && buffer == [0x55; 2],
                        &mut why,
                        "I3 cross-page read fault partially returned data",
                    );
                }
                3 => {
                    vtd.map_page(&mut GuestMem::new(&mut bytes), 1, IOVA[1], NEW, Perms::RW)
                        .unwrap();
                }
                4 => {
                    let r = vtd.dma_write(
                        &mut GuestMem::new(&mut bytes),
                        Request::new(RID[0], 0x4fff, Access::Write),
                        &[0x11, 0x22],
                    );
                    require(
                        r.is_ok()
                            && bytes[0xafff] == 0x11
                            && bytes[NEW as usize] == 0x22
                            && bytes[DATA[1] as usize] == 0x92,
                        &mut why,
                        "I6 cross-page remap wrote stale frame",
                    );
                }
                5 => {
                    let before = bytes.clone();
                    let n = vtd.dma_bytes;
                    let r = vtd.dma_write(
                        &mut GuestMem::new(&mut bytes),
                        Request::new(RID[0], IOVA[0], Access::Write),
                        &vec![1; MAX_DMA_BYTES + 1],
                    );
                    require(
                        r.is_err() && bytes == before && vtd.dma_bytes == n,
                        &mut why,
                        "I3 over-bound DMA moved data",
                    );
                }
                6..=11 => {
                    let before = bytes.clone();
                    let r = vtd.dma_write(
                        &mut GuestMem::new(&mut bytes),
                        Request::new(RID[0], u64::MAX, Access::Write),
                        &[1],
                    );
                    require(
                        r.is_err() && bytes == before,
                        &mut why,
                        "I3 overflowing DMA moved data",
                    );
                }
                _ => unreachable!(),
            },
            4 => {
                let (word, reason) = match step % 6 {
                    0 => (DATA[0] | 0x800 | 3, FaultReason::PagingReserved),
                    1 => (DATA[0] | (1 << 62) | 3, FaultReason::PagingReserved),
                    2 => (0xfee0_0000 | 3, FaultReason::InterruptAddress),
                    3 => (0x1_fee0_0000 | 3, FaultReason::PagingInvalid),
                    4 => (0x1_0000 | 3, FaultReason::PagingInvalid),
                    _ => (0, FaultReason::ReadDenied),
                };
                GuestMem::new(&mut bytes)
                    .write_obj(leaf(0, 0, 0), word)
                    .unwrap();
                vtd.invalidate(Scope::Global).unwrap();
                let mut output = [0x55];
                let r = vtd.dma_read(
                    &GuestMem::new(&mut bytes),
                    Request::new(RID[0], IOVA[0], Access::Read),
                    &mut output,
                );
                require(
                    r.is_err_and(|f| f.reason == reason) && output == [0x55] && vtd.dma_bytes == 0,
                    &mut why,
                    format!("A3/A6 malformed/absent/MMIO target: {word:#x} {r:?}"),
                );
                outcomes.push(format!("bad-table:{r:?}"));
            }
            5 => match step {
                0 => {
                    for did in 3..=DOMAINS as u16 {
                        vtd.create_domain(did, ROOT[0], 0).unwrap();
                    }
                }
                1 => {
                    let before = vtd.clone();
                    require(
                        vtd.create_domain(99, ROOT[0], 0) == Err(ControlError::Capacity)
                            && vtd == before,
                        &mut why,
                        "A1 domain capacity half-applied",
                    );
                }
                2 => {
                    for rid in 0x20..0x20 + (CONTEXTS - 2) as u16 {
                        vtd.attach(rid, 1).unwrap();
                    }
                }
                3 => {
                    let before = vtd.clone();
                    require(
                        vtd.attach(0x100, 1) == Err(ControlError::Capacity) && before == vtd,
                        &mut why,
                        "A1 context capacity half-applied",
                    );
                }
                4 => {
                    let before = vtd.clone();
                    require(
                        vtd.create_domain(1, ROOT[1], 0) == Err(ControlError::DomainExists)
                            && before == vtd,
                        &mut why,
                        "A1 domain replace silently allowed",
                    );
                }
                5 => {
                    let before = vtd.clone();
                    require(
                        vtd.attach(RID[0], 9) == Err(ControlError::MissingDomain) && before == vtd,
                        &mut why,
                        "A1 missing DID attach mutated context",
                    );
                }
                6..=11 => {
                    let before = bytes.clone();
                    let state = vtd.clone();
                    let r = vtd.map_page(
                        &mut GuestMem::new(&mut bytes),
                        1,
                        IOVA[0] + 1,
                        NEW,
                        Perms::RW,
                    );
                    require(
                        r == Err(ControlError::BadAddress) && before == bytes && state == vtd,
                        &mut why,
                        "A4 unaligned map mutated state",
                    );
                }
                _ => unreachable!(),
            },
            _ => unreachable!(),
        }
        if step + 1 == s.steps.len() {
            tally.completions = 1;
        }
        outcomes.push(format!("script{}/phase{step}", s.seed));
    }
    finish(&bytes, &vtd, &outcomes, why, tally)
}
fn native_scope(s: &Trace) -> (String, Option<String>, Counts) {
    let (mut bytes, mut vtd) = fixture(0);
    for (rid, iova) in [(RID[0], IOVA[0]), (RID[0], IOVA[1]), (RID[1], IOVA[0])] {
        vtd.translate(
            &GuestMem::new(&mut bytes),
            Request::new(rid, iova, Access::Read),
        )
        .unwrap();
    }
    let cap = (1u64 << 8)
        | (47 << 16)
        | (3 << 48)
        | (if s.seed & 1 != 0 { 1 << 39 } else { 0 })
        | (if s.seed & 2 != 0 { 1 << 7 } else { 0 });
    let caps = intel_caps::probe(cap, 0).unwrap();
    let did = match s.seed / 4 {
        0 => Some(1),
        1 => None,
        2 => Some(0x100),
        _ => Some(2),
    };
    let range = if s.steps.first() == Some(&1) {
        (IOVA[0], PAGE << 5)
    } else {
        (IOVA[0], PAGE)
    };
    let plan = inv::InvalidatePlan::for_iova_range(did, range.0, range.1, &caps);
    let scope = match plan.iotlb {
        inv::IotlbScope::Global(_) => Scope::Global,
        inv::IotlbScope::Domain { did, .. } => Scope::Domain(did),
        inv::IotlbScope::Page { did, iva } => Scope::Page {
            did,
            base: iva & ADDRESS,
            am: (iva & 0x3f) as u8,
        },
    };
    let before: Vec<_> = vtd.cached().iter().flatten().copied().collect();
    let mut why = None;
    let expected = if did.is_none() {
        inv::IotlbScope::Global(inv::GlobalScopeReason::NoDomain)
    } else if s.seed & 2 != 0 {
        inv::IotlbScope::Global(inv::GlobalScopeReason::CachingMode)
    } else if did == Some(0x100) {
        inv::IotlbScope::Global(inv::GlobalScopeReason::DidWidthExceeded)
    } else if s.seed & 1 == 0 {
        inv::IotlbScope::Domain {
            did: did.unwrap(),
            psi: Some(inv::PsiDegrade::Unsupported),
        }
    } else if s.steps.first() == Some(&1) {
        inv::IotlbScope::Domain {
            did: did.unwrap(),
            psi: Some(inv::PsiDegrade::NotCoverable),
        }
    } else {
        inv::IotlbScope::Page {
            did: did.unwrap(),
            iva: enc::encode_iva(IOVA[0], 0, true),
        }
    };
    require(
        plan.iotlb == expected,
        &mut why,
        format!("I2 native scope policy: {:?} != {expected:?}", plan.iotlb),
    );
    if !s.steps.is_empty() {
        vtd.invalidate(scope).unwrap();
        let retained: Vec<_> = before
            .into_iter()
            .filter(|e| match scope {
                Scope::Global => false,
                Scope::Domain(did) => e.did != did,
                Scope::Page { did, base, am } => {
                    e.did != did || !(base..base + (PAGE << am)).contains(&e.page)
                }
            })
            .collect();
        let actual: Vec<_> = vtd.cached().iter().flatten().copied().collect();
        require(
            actual == retained,
            &mut why,
            "I2 native scope plan not honored by production IOTLB",
        );
    }
    finish(
        &bytes,
        &vtd,
        &[format!("{caps:?}/{plan:?}/{scope:?}")],
        why,
        Counts::default(),
    )
}
fn kernel_write_only() -> Counts {
    // PMM storage facade only; real caller gate, authority predicate and leaf
    // encoder/volatile-write body execute. Actual VMM walk consumes that leaf.
    bfs::graph(
        "F-IOMMU-2 native write-only widening",
        0u8,
        |s| s.to_string(),
        |s| match s {
            0 => {
                let allowed =
                    native_mapper::permitted(2, 2) && native_mapper::authority(false, true);
                vec![(
                    "production SYS_DMA_MAP frame gate + broker admit W-only".into(),
                    1,
                    (!allowed).then(|| "legal W-only precondition refused".into()),
                    Counts::default(),
                )]
            }
            1 => {
                let (mut bytes, mut vtd) = fixture(0);
                let word = native_mapper::encode(DATA[0], false, true);
                GuestMem::new(&mut bytes)
                    .write_obj(leaf(0, 0, 0), word)
                    .unwrap();
                let mut output = [0x55];
                let result = vtd.dma_read(
                    &GuestMem::new(&mut bytes),
                    Request::new(RID[0], IOVA[0], Access::Read),
                    &mut output,
                );
                println!(
                    "native W-only witness leaf={word:#x} DMA-read={result:?} data={output:?} copied={}",
                    vtd.dma_bytes
                );
                vec![(
                    "exact kernel map_domain_page(false,true) -> production DMA read".into(),
                    2,
                    (word & 1 != 0 || result.is_ok()).then(|| {
                        "F-IOMMU-2 requested W-only became R+W; DMA read moved data".into()
                    }),
                    Counts {
                        completions: u64::from(result.is_ok()),
                        ..Counts::default()
                    },
                )]
            }
            _ => vec![],
        },
        |s| *s == 2,
    )
}
fn premise(name: &str, execute: impl Fn() -> bool, text: &str) {
    let n = bfs::graph(
        name,
        0u8,
        |s| s.to_string(),
        |s| {
            if *s == 0 {
                vec![(
                    text.into(),
                    1,
                    (!execute()).then(|| text.into()),
                    Counts::default(),
                )]
            } else {
                vec![]
            }
        },
        |s| *s == 1,
    );
    n.print(name);
}
pub fn run(pre: bool, present: bool) {
    use crate::virtio::{blk::*, console::*, net::*, rng::*};
    let blk = BlkDeviceCfg::new(64);
    let net = NetDeviceCfg::new([2, 0, 0, 0, 0, 1], 1);
    let rng = RngDeviceCfg::new();
    let console = ConsoleDeviceCfg::new(80, 25);
    for (name, offered) in [
        (
            "blk",
            VirtioBlk::new(&blk, 256, 0x10000)
                .transport()
                .features_offered(),
        ),
        (
            "net",
            VirtioNet::new(&net, 256, 0x10000)
                .transport()
                .features_offered(),
        ),
        (
            "rng",
            VirtioRng::new(&rng, 256, 0x10000)
                .transport()
                .features_offered(),
        ),
        (
            "console",
            VirtioConsole::new(&console, 256, 0x10000)
                .transport()
                .features_offered(),
        ),
    ] {
        assert_eq!(offered & (1 << 33), 0);
        println!("PRODUCTION CHECK {name} ACCESS_PLATFORM offered=0 features={offered:#x}");
    }
    println!(
        "SOURCE INVENTORY: guest VT-d frontend absent; host model source present={present}; pre-mode={pre}"
    );
    kernel_write_only().print("F-IOMMU-2 native write-only widening");
    if pre {
        println!(
            "BASE BOUND: no VMM IOMMU model; kernel witness uses new host walk as a leaf consumer, not a baseline guest carrier"
        );
        return;
    }
    assert!(present);
    prefixes("IOMMU RID domain lifecycle", 3, 8, 5, routing).print("IOMMU RID domain lifecycle");
    prefixes("IOMMU cache scope publication", 3, 8, 5, cache)
        .print("IOMMU cache scope publication");
    prefixes("IOMMU hierarchical R/W", 48, 5, 4, permissions).print("IOMMU hierarchical R/W");
    prefixes("IOMMU fault remap copies", 3, 8, 4, remap).print("IOMMU fault remap copies");
    prefixes("IOMMU context TT refusal", 16, 4, 4, context).print("IOMMU context TT refusal");
    prefixes("IOMMU boundaries reuse overflow", 6, 1, 12, boundary)
        .print("IOMMU boundaries reuse overflow");
    prefixes("IOMMU native invalidation policy", 16, 2, 1, native_scope)
        .print("IOMMU native invalidation policy");
    premise(
        "SPEC I1 bypass premise",
        || {
            let (mut bytes, mut vtd) = fixture(0);
            vtd.set_enabled(false);
            vtd.translate(
                &GuestMem::new(&mut bytes),
                Request::new(RID[0], IOVA[0], Access::Read),
            )
            .unwrap()
            .gpa == DATA[0]
        },
        "original isolation without TE premise: TE=0 legally returns IOVA, not attached domain leaf",
    );
    premise(
        "SPEC I3 publish premise",
        || {
            let (mut bytes, mut vtd) = fixture(0);
            let r = Request::new(RID[0], IOVA[0], Access::Read);
            vtd.translate(&GuestMem::new(&mut bytes), r).unwrap();
            GuestMem::new(&mut bytes)
                .write_obj(leaf(0, 0, 0), DATA[0] | 2)
                .unwrap();
            vtd.translate(&GuestMem::new(&mut bytes), r).is_err()
        },
        "original live-leaf permission rule without invalidation: cached prior R remains authorized",
    );
    premise(
        "SPEC I5 omitted context",
        || {
            let (mut bytes, mut first) = fixture(0);
            let mut second = first.clone();
            second.detach(RID[0]).unwrap();
            second.attach(RID[0], 2).unwrap();
            let r = Request::new(RID[0], IOVA[0], Access::Read);
            first.translate(&GuestMem::new(&mut bytes), r).unwrap().gpa
                == second.translate(&GuestMem::new(&mut bytes), r).unwrap().gpa
        },
        "same map-set and DMA/invalidation trace, different initial RID binding -> different legal translation",
    );
    println!("EMIT-AFTER-CHECK: IOMMU production products completed; guest marks not-run");
}
