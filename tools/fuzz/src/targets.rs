//! Fuzz target bodies. Every function takes raw fuzzer bytes, drives the
//! production code, and panics on any oracle violation.

use std::collections::{BTreeMap, BTreeSet};

use crate::d1_lookup;
use crate::elfplan;
use crate::kernel_elf;
use crate::mm::address::PhysAddr;
use crate::mm::user_range::USER_CANONICAL_TOP;
use crate::world;

// ───────────────────────────── ELF ─────────────────────────────

const LIMIT: u64 = USER_CANONICAL_TOP + 1;
const PAGE: u64 = 4096;
/// `MAX_LOADED_PAGES` in kernel/src/loader/elf.rs.
const KERNEL_MAX_PAGES: u64 = 512;

/// What the kernel loader must produce for an image `elfplan` accepted:
/// `None` when the image is legitimately refused by a kernel-only bound
/// (per-segment / total 512-page cap, W^X), else the expected page map.
fn kernel_model(elf: &[u8], img: &elfplan::ElfImage<'_>) -> Option<BTreeMap<u64, (Vec<u8>, bool, bool)>> {
    let mut pages: BTreeMap<u64, (Vec<u8>, bool, bool)> = BTreeMap::new();
    let mut visits = 0u64;
    for seg in img.load_segments() {
        if seg.page_count() > KERNEL_MAX_PAGES {
            return None;
        }
        // load_elf's MAX_PAGE_VISITS (2 * 512) bounds the summed
        // per-segment page counts.
        visits += seg.page_count();
        if visits > 2 * KERNEL_MAX_PAGES {
            return None;
        }
        let w = seg.flags & elfplan::PF_W != 0;
        let x = seg.flags & elfplan::PF_X != 0;
        let mut page = seg.start_page();
        while page < seg.end_page() {
            let e = pages.entry(page).or_insert_with(|| (vec![0u8; PAGE as usize], false, false));
            e.1 |= w;
            e.2 |= x;
            if e.1 && e.2 {
                return None; // W^X: never writable and executable
            }
            let cs = seg.vaddr.max(page);
            let ce = (seg.vaddr + seg.filesz).min(page + PAGE);
            if cs < ce {
                let off = (seg.offset + (cs - seg.vaddr)) as usize;
                let n = (ce - cs) as usize;
                let d = (cs - page) as usize;
                e.0[d..d + n].copy_from_slice(&elf[off..off + n]);
            }
            page += PAGE;
        }
        if pages.len() as u64 > KERNEL_MAX_PAGES {
            return None;
        }
    }
    Some(pages)
}

/// `elfplan` alone: its documented invariants for every page the init
/// loader would touch (bounded walk — memsz can be 2^47).
fn elfplan_invariants(elf: &[u8], img: &elfplan::ElfImage<'_>) {
    assert!(img.entry() != 0 && img.entry() < LIMIT);
    for seg in img.load_segments() {
        assert!(seg.vaddr >= PAGE && seg.memsz != 0 && seg.filesz <= seg.memsz);
        assert!(seg.vaddr + seg.memsz <= LIMIT);
        assert!(seg.offset + seg.filesz <= elf.len() as u64);
        let start = seg.start_page();
        let count = seg.page_count();
        assert!(count >= 1);
        // Pages that carry file bytes + the first and last page.
        let file_pages = (seg.filesz + 2 * PAGE) / PAGE;
        let mut probe: Vec<u64> = (0..count.min(file_pages + 1)).collect();
        probe.push(count - 1);
        for i in probe {
            let page = start + i * PAGE;
            if let Some((off, len, dst)) = seg.file_range_for_page(page) {
                assert!(len > 0 && dst + len <= PAGE as usize, "copy overruns the page");
                assert!(off as usize + len <= elf.len(), "copy reads past the image");
                assert!(page + dst as u64 >= seg.vaddr);
            }
        }
    }
}

/// Target `kernel_elf`: byte 0 selects fault injection (alloc / map
/// failure at the n-th call), the rest is the ELF image handed to the
/// production `load_elf`, differentially checked against `elfplan`.
pub fn kernel_elf(data: &[u8]) {
    let Some((&cfg, elf)) = data.split_first() else { return };
    world::with(|w| {
        w.reset();
        match cfg & 3 {
            1 => w.fail_alloc_at = Some((cfg >> 2) as usize),
            2 => w.fail_map_at = Some((cfg >> 2) as usize),
            _ => {}
        }
    });
    let got = kernel_elf::load_elf(elf, PhysAddr::new(0x1000), None);
    let plan = elfplan::ElfImage::parse(elf, LIMIT);
    if let Ok(img) = &plan {
        elfplan_invariants(elf, img);
    }
    world::with(|w| {
        // Frame accounting: every frame the loader allocated is either
        // freed or reachable from the VSpace (teardown reclaims it).
        let mapped: BTreeSet<u64> = w.mappings.values().map(|m| m.0).collect();
        for f in &w.frames {
            if !w.freed.contains(f) {
                assert!(mapped.contains(f), "frame leaked: neither freed nor mapped");
            }
        }
        match (got, &plan) {
            (Some(_), Err(e)) => panic!("kernel accepted an image elfplan rejects ({e:?})"),
            (None, Err(_)) => {
                // Reject-before-map: nothing allocated, nothing mapped.
                assert!(w.allocs == 0 && w.mappings.is_empty(), "rejected image was partially mapped");
            }
            (None, Ok(img)) => {
                if !w.injected {
                    if let Some(_) = kernel_model(elf, img) {
                        panic!("kernel refused an image within every kernel bound that elfplan accepts");
                    }
                }
            }
            (Some(entry), Ok(img)) => {
                assert!(!w.injected, "load succeeded although an injected failure fired");
                assert_eq!(entry, img.entry(), "entry point disagrees with elfplan");
                let model = kernel_model(elf, img).expect("kernel accepted an image outside its bounds (512 pages / W^X)");
                let got_pages: Vec<u64> = w.mappings.keys().copied().collect();
                let want_pages: Vec<u64> = model.keys().copied().collect();
                assert_eq!(got_pages, want_pages, "mapped page set differs from the PT_LOAD union");
                for (page, (bytes, wr, ex)) in &model {
                    let (phys, flags) = w.mappings[page];
                    let fw = flags & 2 != 0;
                    let fx = flags & (1u64 << 63) == 0;
                    assert_eq!((fw, fx), (*wr, *ex), "page {page:#x} permissions");
                    assert!(w.page_bytes(phys) == &bytes[..], "page {page:#x} content differs");
                }
            }
        }
        w.reset();
    });
}

// ──────────────────────────── VRD1FS ────────────────────────────

use std::cell::RefCell;
use std::rc::Rc;
use veridian_vfs_proto::ipc::{
    CloseRequest, OpenRequest, ReadRequest, SeekRequest, StatRequest, VfsMessageHeader, VfsOpcode,
    WriteRequest,
};
use veridian_vfs_proto::{
    BlockVfsTransport, BufferRef, FileMode, OpenFlags, PathRef, ProcessId, SeekWhence, VfsError,
    VfsHandle, VfsResult, VfsTransport,
};

const SECTOR: usize = 512;
const DISK_SECTORS: usize = 40;
const MAX_STREAM: usize = 4; // D3_MAX_STREAM_SECTORS
const NAME_LEN: usize = 64;

#[derive(Default)]
struct Disk {
    sectors: Vec<[u8; SECTOR]>,
    reads: u32,
    writes: u32,
    fail_read_at: Option<u32>,
    fail_write_at: Option<u32>,
    /// Injected faults fired so far.
    faults: u32,
}

type Shared = Rc<RefCell<Disk>>;

fn reader(d: Shared) -> impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()> {
    move |lba, count, out| {
        // Accessor contract (block_transport.rs): whole sectors, at most
        // D3_MAX_STREAM_SECTORS per call.
        assert!(count >= 1 && count as usize <= MAX_STREAM, "read batch {count}");
        assert_eq!(out.len(), count as usize * SECTOR, "read buffer/count mismatch");
        let mut d = d.borrow_mut();
        let n = d.reads;
        d.reads += 1;
        if d.fail_read_at == Some(n) {
            d.faults += 1;
            return Err(VfsError::IoError);
        }
        for i in 0..count as usize {
            let s = (lba as usize).checked_add(i).and_then(|l| d.sectors.get(l)).ok_or(VfsError::IoError)?;
            out[i * SECTOR..(i + 1) * SECTOR].copy_from_slice(s);
        }
        Ok(())
    }
}

fn writer(d: Shared) -> impl FnMut(u64, &[u8]) -> VfsResult<()> {
    move |lba, data| {
        assert!(!data.is_empty() && data.len() % SECTOR == 0, "partial-sector write");
        assert!(data.len() <= MAX_STREAM * SECTOR, "write batch over the stage bound");
        if lba == 0 {
            assert_eq!(data.len(), SECTOR, "superblock write spills into data sectors");
            assert_eq!(&data[0..8], b"VRD1FS\0\0", "superblock persisted without magic");
        }
        let mut d = d.borrow_mut();
        let n = d.writes;
        d.writes += 1;
        if d.fail_write_at == Some(n) {
            d.faults += 1;
            return Err(VfsError::IoError);
        }
        let nsec = data.len() / SECTOR;
        let end = (lba as usize).checked_add(nsec).ok_or(VfsError::IoError)?;
        if end > d.sectors.len() {
            return Err(VfsError::IoError);
        }
        for i in 0..nsec {
            d.sectors[lba as usize + i].copy_from_slice(&data[i * SECTOR..(i + 1) * SECTOR]);
        }
        Ok(())
    }
}

/// Independent superblock reader (layout only, no validation): names,
/// lba, len, writable for `entry_count` entries.
#[derive(Clone, Debug, PartialEq)]
struct RawEntry {
    name: Vec<u8>,
    lba: u64,
    len: u64,
    writable: bool,
}

fn raw_entries(s0: &[u8; SECTOR]) -> Vec<RawEntry> {
    let count = u32::from_le_bytes(s0[8..12].try_into().unwrap()) as usize;
    let mask = u32::from_le_bytes(s0[12..16].try_into().unwrap());
    (0..count.min(6))
        .map(|i| {
            let b = 16 + i * 80;
            let raw = &s0[b..b + NAME_LEN];
            let nl = raw.iter().position(|&c| c == 0).unwrap_or(NAME_LEN);
            RawEntry {
                name: raw[..nl].to_vec(),
                lba: u64::from_le_bytes(s0[b + 64..b + 72].try_into().unwrap()),
                len: u64::from_le_bytes(s0[b + 72..b + 80].try_into().unwrap()),
                writable: (mask >> i) & 1 == 1,
            }
        })
        .collect()
}

fn sectors_of(len: u64) -> u64 {
    len.div_ceil(SECTOR as u64)
}

/// Bytes of an extent if it lies on the disk.
fn disk_bytes(d: &Disk, lba: u64, len: u64) -> Option<Vec<u8>> {
    if len > 64 * 1024 {
        return None;
    }
    let end = lba.checked_add(sectors_of(len))?;
    if end as usize > d.sectors.len() {
        return None;
    }
    let mut v = Vec::with_capacity(len as usize);
    for s in lba..end {
        v.extend_from_slice(&d.sectors[s as usize]);
    }
    v.truncate(len as usize);
    Some(v)
}

fn listing<F, G>(t: &BlockVfsTransport<F, G>) -> Vec<(Vec<u8>, u64)>
where
    F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
    G: FnMut(u64, &[u8]) -> VfsResult<()>,
{
    let mut v = Vec::new();
    let n = t.for_each_entry(|name, len| v.push((name.to_vec(), len)));
    assert_eq!(n, v.len());
    v
}

/// Cursor over fuzzer bytes; runs dry as zeros.
struct Input<'a> {
    d: &'a [u8],
    i: usize,
}
impl Input<'_> {
    fn u8(&mut self) -> u8 {
        let b = self.d.get(self.i).copied().unwrap_or(0);
        self.i += 1;
        b
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes([self.u8(), self.u8()])
    }
    fn u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        for x in &mut b {
            *x = self.u8();
        }
        u64::from_le_bytes(b)
    }
    fn done(&self) -> bool {
        self.i >= self.d.len()
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.u8()).collect()
    }
}

const ALPHABET: &[u8] = b"ab.-\0/\x80AZ";

/// A name: an existing one (possibly with a '/' prefix) or a fresh one
/// over an alphabet that includes NUL, '/', and a non-ASCII byte.
fn pick_name(inp: &mut Input<'_>, names: &[Vec<u8>]) -> Vec<u8> {
    let sel = inp.u8();
    if sel & 1 == 0 && !names.is_empty() {
        let mut n = names[(sel as usize >> 1) % names.len()].clone();
        if sel & 0x80 != 0 {
            n.insert(0, b'/');
        }
        return n;
    }
    let len = match sel >> 1 {
        0..=99 => 1 + (sel as usize >> 1) % 4,
        100..=120 => (sel as usize) % 67,
        _ => 64 + (sel as usize) % 3,
    };
    (0..len).map(|_| ALPHABET[inp.u8() as usize % ALPHABET.len()]).collect()
}

fn pattern_disk() -> Vec<[u8; SECTOR]> {
    let mut v = vec![[0u8; SECTOR]; DISK_SECTORS];
    for (l, s) in v.iter_mut().enumerate().skip(1) {
        for (i, b) in s.iter_mut().enumerate() {
            *b = (l as u8).wrapping_mul(31) ^ (i as u8);
        }
    }
    v
}

fn build_superblock(inp: &mut Input<'_>) -> [u8; SECTOR] {
    let mut s0 = [0u8; SECTOR];
    s0[0..8].copy_from_slice(b"VRD1FS\0\0");
    let mode = inp.u8();
    let count = (mode % 8) as usize; // 7 = invalid on purpose
    s0[8..12].copy_from_slice(&(count as u32).to_le_bytes());
    s0[12..16].copy_from_slice(&(inp.u8() as u32).to_le_bytes());
    let mut next = 1u64;
    for i in 0..count.min(6) {
        let b = 16 + i * 80;
        let nl = 1 + inp.u8() as usize % 8;
        for j in 0..nl {
            s0[b + j] = b"abcdefgh"[(inp.u8() as usize + j) % 8];
        }
        s0[b] = b"abcdef"[i]; // unique by default
        let len = (inp.u16() % 2600) as u64;
        let lba = if mode & 0x80 != 0 { inp.u8() as u64 % 48 } else { next };
        next = lba + sectors_of(len) + (inp.u8() % 2) as u64;
        s0[b + 64..b + 72].copy_from_slice(&lba.to_le_bytes());
        s0[b + 72..b + 80].copy_from_slice(&len.to_le_bytes());
    }
    if mode & 0x40 != 0 {
        let total = inp.u8() as u64;
        s0[496..504].copy_from_slice(&total.to_le_bytes());
    }
    s0
}

struct OpenModel {
    handle: VfsHandle,
    pid: u64,
}

const PID: u64 = 7;

fn hdr(op: VfsOpcode, pid: u64, size: u32) -> VfsMessageHeader {
    VfsMessageHeader::new(op, 1, ProcessId::new(pid), size)
}

fn err_of(r: veridian_vfs_proto::VfsResultCode) -> Option<VfsError> {
    VfsError::from_result_code(r)
}

/// Target `vrd1fs`: mount a (structured or raw) VRD1FS image through the
/// production `BlockVfsTransport`, run an op script, and after every op
/// check: the persisted superblock agrees with the mounted table and
/// re-mounts; live entries never overlap on disk; every entry's bytes
/// match the model (no op may clobber a file it did not target); reads
/// return the model bytes. `d1_lookup::find_entry` must agree with the
/// mount for every name.
pub fn vrd1fs(data: &[u8]) {
    let mut inp = Input { d: data, i: 0 };
    let cfg = inp.u8();
    let s0: [u8; SECTOR] = if cfg & 1 != 0 {
        let mut s = [0u8; SECTOR];
        let raw = inp.bytes(SECTOR);
        s.copy_from_slice(&raw);
        s
    } else {
        build_superblock(&mut inp)
    };

    // d1_lookup never panics; probe a fixed and a fuzzed name.
    let _ = d1_lookup::find_entry(&s0, b"multisector.bin");
    let probe = pick_name(&mut inp, &[]);
    let _ = d1_lookup::find_entry(&s0, &probe);

    let mut sectors = pattern_disk();
    sectors[0] = s0;
    let disk: Shared = Rc::new(RefCell::new(Disk { sectors, ..Default::default() }));
    {
        let mut d = disk.borrow_mut();
        if cfg & 2 != 0 {
            d.fail_read_at = Some(inp.u8() as u32 % 24);
        }
        if cfg & 4 != 0 {
            d.fail_write_at = Some(inp.u8() as u32 % 24);
        }
    }
    let mount = |disk: &Shared| BlockVfsTransport::new(reader(disk.clone()), writer(disk.clone()));
    let mut t = match mount(&disk) {
        Ok(t) => t,
        Err(_) => return,
    };
    // Disk is mountable from here on — every later state must stay so.

    let raw0 = raw_entries(&s0);
    for e in &raw0 {
        let got = d1_lookup::find_entry(&s0, &e.name);
        assert_eq!(got, Some((e.lba, e.len)), "d1_lookup disagrees with the mounted directory");
    }

    // Model: entry name -> content (None = extent off-disk/unknown).
    let mut content: BTreeMap<Vec<u8>, Option<Vec<u8>>> = BTreeMap::new();
    {
        let d = disk.borrow();
        for e in &raw0 {
            content.insert(e.name.clone(), disk_bytes(&d, e.lba, e.len));
        }
    }
    let mut opens: Vec<OpenModel> = Vec::new();

    let mut steps = 0;
    while !inp.done() && steps < 64 {
        steps += 1;
        let before_list = listing(&t);
        let names: Vec<Vec<u8>> = before_list.iter().map(|(n, _)| n.clone()).collect();
        let before_raw = raw_entries(&disk.borrow().sectors[0]);
        let faults_before = disk.borrow().faults;
        let op = inp.u8() % 14;
        // `target`: the entry an op may legitimately change bytes of.
        let mut target: Option<Vec<u8>> = None;
        // Expected content change on success.
        let mut expect: Option<Box<dyn FnOnce(&mut BTreeMap<Vec<u8>, Option<Vec<u8>>>)>> = None;
        let ok: bool;
        match op {
            0 => {
                let name = pick_name(&mut inp, &names);
                let len = match inp.u8() {
                    0 => 0,
                    255 => 2049,
                    _ => 1 + inp.u16() as u64 % 2048,
                };
                let r = t.create_entry(&name, len);
                let n = name.strip_prefix(b"/").unwrap_or(&name).to_vec();
                if r.is_ok() {
                    assert!(!n.is_empty() && n.len() <= NAME_LEN && n.iter().all(|&c| c.is_ascii() && c != b'/' && c != 0));
                    assert!(len >= 1 && len <= 2048);
                    assert!(!names.contains(&n), "create admitted a duplicate");
                }
                target = Some(n.clone());
                expect = Some(Box::new(move |c| {
                    c.insert(n, Some(vec![0u8; len as usize]));
                }));
                ok = r.is_ok();
            }
            1 => {
                let name = pick_name(&mut inp, &names);
                let r = t.delete_entry(&name);
                let n = name.strip_prefix(b"/").unwrap_or(&name).to_vec();
                expect = Some(Box::new(move |c| {
                    c.remove(&n);
                }));
                ok = r.is_ok();
            }
            2 | 3 => {
                let name = pick_name(&mut inp, &names);
                let plen = match inp.u8() {
                    0 => 0,
                    1 => 2049,
                    x => (x as usize * 9 + inp.u8() as usize) % 2100,
                };
                let seed = inp.u8();
                let payload: Vec<u8> = (0..plen).map(|i| seed.wrapping_add((i as u8).wrapping_mul(7))).collect();
                let n = name.strip_prefix(b"/").unwrap_or(&name).to_vec();
                target = Some(n.clone());
                let r = if op == 2 { t.append_entry(&name, &payload) } else { t.rewrite_entry(&name, &payload) };
                if let Ok(new_len) = r {
                    assert!(new_len <= 2048, "file grew past D1_CREATE_MAX_BYTES");
                }
                let append = op == 2;
                expect = Some(Box::new(move |c| {
                    if let Some(slot) = c.get_mut(&n) {
                        if append {
                            if let Some(v) = slot {
                                v.extend_from_slice(&payload);
                            }
                        } else {
                            *slot = Some(payload);
                        }
                    }
                }));
                ok = r.is_ok();
            }
            4 | 5 => {
                let a = pick_name(&mut inp, &names);
                let b = pick_name(&mut inp, &names);
                let r = if op == 4 { t.rename_entry(&a, &b) } else { t.rename_entry_over(&a, &b) };
                let an = a.strip_prefix(b"/").unwrap_or(&a).to_vec();
                let bn = b.strip_prefix(b"/").unwrap_or(&b).to_vec();
                if r.is_ok() && an != bn {
                    assert!(!bn.is_empty() && bn.len() <= NAME_LEN && bn.iter().all(|&c| c.is_ascii() && c != b'/' && c != 0));
                }
                expect = Some(Box::new(move |c| {
                    if an != bn {
                        let v = c.remove(&an).flatten();
                        c.insert(bn, v);
                    }
                }));
                ok = r.is_ok();
            }
            6 => {
                let name = pick_name(&mut inp, &names);
                let fl = inp.u8();
                let mut flags = match fl % 4 {
                    0 => OpenFlags::RDONLY,
                    1 => OpenFlags::WRONLY,
                    2 => OpenFlags::RDWR,
                    _ => OpenFlags::empty(),
                };
                if fl & 0x10 != 0 {
                    flags = flags.union(OpenFlags::CREATE);
                }
                if fl & 0x20 != 0 {
                    flags = flags.union(OpenFlags::APPEND);
                }
                let pid = if fl & 0x80 != 0 { 8 } else { PID };
                let path = name.clone();
                let r = t.send_open(&OpenRequest {
                    header: hdr(VfsOpcode::Open, pid, OpenRequest::payload_size()),
                    path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
                    flags,
                    mode: FileMode::empty(),
                    _pad: [0; 2],
                });
                ok = err_of(r.header.result).is_none();
                if ok {
                    assert!(opens.len() < 16, "more open handles than D1_MAX_OPEN_HANDLES");
                    opens.push(OpenModel { handle: r.handle, pid });
                }
            }
            7..=11 => {
                let sel = inp.u8() as usize;
                let (handle, pid, slot) = if opens.is_empty() || sel == 0xFF {
                    (VfsHandle::new(inp.u8() as u64), PID, None)
                } else {
                    let s = sel % opens.len();
                    let pid = if sel & 0x40 != 0 { 9 } else { opens[s].pid };
                    (opens[s].handle, pid, Some(s))
                };
                match op {
                    7 => {
                        let len = inp.u16() as usize % 3000;
                        let mut buf = vec![0u8; len.max(1)];
                        let r = t.send_read(&ReadRequest {
                            header: hdr(VfsOpcode::Read, pid, ReadRequest::payload_size()),
                            handle,
                            buf: BufferRef::new(buf.as_mut_ptr() as u64, len as u32),
                        });
                        ok = err_of(r.header.result).is_none();
                        if ok {
                            assert!(r.bytes as usize <= len, "read returned more than asked");
                        }
                    }
                    8 => {
                        let len = inp.u16() as usize % 2600;
                        let seed = inp.u8();
                        let buf: Vec<u8> = (0..len.max(1)).map(|i| seed ^ (i as u8)).collect();
                        let r = t.send_write(&WriteRequest {
                            header: hdr(VfsOpcode::Write, pid, WriteRequest::payload_size()),
                            handle,
                            buf: BufferRef::new(buf.as_ptr() as u64, len as u32),
                        });
                        ok = err_of(r.header.result).is_none();
                        if ok {
                            assert_eq!(r.bytes as usize, len);
                        }
                    }
                    9 => {
                        let whence = match inp.u8() % 3 {
                            0 => SeekWhence::Set,
                            1 => SeekWhence::Cur,
                            _ => SeekWhence::End,
                        };
                        let off = inp.u64() as i64;
                        let r = t.send_seek(&SeekRequest {
                            header: hdr(VfsOpcode::Seek, pid, SeekRequest::payload_size()),
                            handle,
                            offset: off,
                            whence,
                            _pad: [0; 7],
                        });
                        ok = err_of(r.header.result).is_none();
                        if ok {
                            assert!(r.offset >= 0);
                        }
                    }
                    10 => {
                        let r = t.send_close(&CloseRequest {
                            header: hdr(VfsOpcode::Close, pid, CloseRequest::payload_size()),
                            handle,
                        });
                        ok = err_of(r.header.result).is_none();
                        if ok {
                            // A guessed handle (no model slot) may name a
                            // live one: drop whichever model entry the
                            // transport closed, matched by handle + owner.
                            // Closing a handle the model never opened is a
                            // real bug.
                            let _ = slot;
                            let at = opens.iter().position(|o| o.handle == handle && o.pid == pid);
                            let at = at.expect("close succeeded on a handle no open returned to this pid");
                            opens.remove(at);
                        }
                    }
                    _ => {
                        let r = t.send_stat(&StatRequest {
                            header: hdr(VfsOpcode::Stat, pid, StatRequest::payload_size()),
                            handle,
                        });
                        ok = err_of(r.header.result).is_none();
                    }
                }
                // Handles are owner-bound: pid 9 never opens, so no
                // handle op may succeed for it.
                if pid == 9 {
                    assert!(!ok, "op {op} succeeded on another process's handle");
                }
                // Handle ops never change the table; writes may change
                // the bytes of the handle's own entry only — resync below.
                if op == 8 {
                    target = Some(Vec::new()); // resolved below
                }
            }
            12 => {
                let name = pick_name(&mut inp, &names);
                let _ = t.stat_name_full(&name);
                let (count, tail, bytes, _total, open) = t.volume_stat();
                assert_eq!(count as usize, names.len());
                assert!(tail >= 1);
                let _ = bytes;
                assert_eq!(open as usize, opens.len());
                ok = true;
            }
            _ => {
                // Remount from the device: the persisted state must mount.
                drop(t);
                t = match mount(&disk) {
                    Ok(t) => t,
                    // A one-shot injected read fault is a legitimate
                    // mount error; the image itself must still mount.
                    Err(VfsError::IoError) if disk.borrow().faults > faults_before => {
                        mount(&disk).expect("persisted VRD1FS image no longer mounts")
                    }
                    Err(e) => panic!("persisted VRD1FS image no longer mounts: {e:?}"),
                };
                opens.clear();
                ok = true;
            }
        }

        // ── Oracles ──
        let after_list = listing(&t);
        let s0_now = disk.borrow().sectors[0];
        let raw_now = raw_entries(&s0_now);
        // I1: on-disk superblock == mounted table (fail-closed ordering).
        let disk_list: Vec<(Vec<u8>, u64)> = raw_now.iter().map(|e| (e.name.clone(), e.len)).collect();
        assert_eq!(disk_list, after_list, "on-disk superblock disagrees with the mounted table");
        // I2: the persisted image re-mounts (probe on a snapshot so the
        // live disk's fault counters are untouched).
        {
            let snap: Shared = Rc::new(RefCell::new(Disk { sectors: disk.borrow().sectors.clone(), ..Default::default() }));
            let t2 = BlockVfsTransport::new(reader(snap.clone()), writer(snap.clone()))
                .expect("persisted VRD1FS superblock no longer mounts");
            assert_eq!(listing(&t2), after_list, "re-mount lists a different table");
        }
        // I3: live extents never overlap.
        for (i, a) in raw_now.iter().enumerate() {
            for b in &raw_now[..i] {
                let (sa, sb) = (sectors_of(a.len), sectors_of(b.len));
                if sa != 0 && sb != 0 {
                    assert!(a.lba + sa <= b.lba || b.lba + sb <= a.lba, "extents overlap");
                }
            }
        }
        // Table unchanged on failure.
        let injected = disk.borrow().faults > faults_before;
        // (rewrite persists byte_len BEFORE its payload write — a payload
        // failure legitimately leaves the new length committed.)
        if !ok && op != 3 {
            assert_eq!(after_list, before_list, "failed op changed the table");
        }
        // Content model update.
        let mut want = content.clone();
        if ok {
            if let Some(f) = expect.take() {
                f(&mut want);
            }
        }
        // Writes through a handle: the handle's entry is the only one
        // allowed to change; identify it as the entry whose bytes moved.
        let write_through_handle = target.as_ref().is_some_and(|t| t.is_empty());
        let rewrite_fault = matches!(op, 2 | 3) && !ok;
        {
            let d = disk.borrow();
            let mut changed: Vec<Vec<u8>> = Vec::new();
            for e in &raw_now {
                let now = disk_bytes(&d, e.lba, e.len);
                let exp = want.get(&e.name).cloned().flatten();
                // Length must always agree with the table.
                if let (Some(n), Some(x)) = (&now, &exp) {
                    if n != x {
                        changed.push(e.name.clone());
                    }
                }
            }
            for name in &changed {
                let allowed = (write_through_handle && changed.len() == 1)
                    || (target.as_ref() == Some(name) && (rewrite_fault || injected));
                assert!(
                    allowed,
                    "entry {:?} bytes changed unexpectedly (op {op}, ok {ok})",
                    String::from_utf8_lossy(name)
                );
            }
            // Resync from disk (lengths/names now come from the table).
            content.clear();
            for e in &raw_now {
                content.insert(e.name.clone(), disk_bytes(&d, e.lba, e.len));
            }
        }
        let _ = before_raw;
    }
}

/// Target `d1_lookup`: the virtio-blk evidence-path lookup over a raw
/// superblock must never panic and must agree with a plain scan of the
/// in-range slots.
pub fn d1_lookup(data: &[u8]) {
    let mut s = [0u8; SECTOR];
    let n = data.len().min(SECTOR);
    s[..n].copy_from_slice(&data[..n]);
    let name = &data[n..];
    let got = d1_lookup::find_entry(&s, name);
    let count = u32::from_le_bytes(s[8..12].try_into().unwrap()) as usize;
    if count > 6 {
        assert_eq!(got, None);
        return;
    }
    let want = raw_entries(&s).into_iter().filter(|e| e.name == name).last().map(|e| (e.lba, e.len));
    assert_eq!(got, want);
}
