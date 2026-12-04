#!/usr/bin/env python3
"""PCI composition on the existing exact-prefix runner and shared BFS.

Production modules are path-mounted. Carrier cfg helpers and the native
capability evidence walk are copied byte-identically. Facades implement only
storage, syscall success/refusal, and printing, never register semantics.
"""
from _wincompat import rust_paths
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
from interrupt_projection import item


def build(repo, harness, out):
    repo, harness, out = repo.resolve(), harness.resolve(), out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    inputs, slices = {}, []

    def read(rel, root=repo):
        raw = (root / rel).read_bytes()
        inputs[str(root / rel)] = hashlib.sha256(raw).hexdigest()
        return raw.decode()

    def constant(source, name):
        found = re.findall(r'^(?:pub\(crate\) )?const ' + name + r'\b[^\n]+;', source, re.M)
        assert len(found) == 1, name
        slices.append(found[0])
        return found[0] + '\n'

    src = harness / 'kernel/tests/r01a-host/src'
    runner = read('kernel/tests/r01a-host/src/interrupt_products.rs', harness)
    trace = item(runner, 'pub(crate) struct Trace {')
    prefixes = item(runner, 'pub(crate) fn prefixes(')
    slices += [trace, prefixes]
    code = '#![allow(warnings)]\n'
    code += f'#[path="{src / "pm_tests/virtq_graph_products.rs"}"] mod bfs;\n'
    code += 'mod products {use crate::bfs::{self,Counts};\n#[derive(Clone,Debug)]\n' + trace + '\n' + prefixes + '\n}\n'
    for module in ['virtio', 'pt', 'boot']:
        path = repo / f'vmm_smoke/src/{module}/mod.rs'
        code += f'#[path="{path}"] mod {module};\n'
        for path in sorted(path.parent.glob('*.rs')):
            read(str(path.relative_to(repo)))
    read('kernel/tests/r01a-host/src/pm_tests/virtq_graph_products.rs', harness)
    read('kernel/tests/r01a-host/src/cfgspace_products.rs', harness)
    code += f'#[path="{src / "cfgspace_products.rs"}"] mod cfgspace_products;\n'
    leg = read('vmm_smoke/src/linux_leg.rs')
    code += '''mod carrier {
use crate::{boot::{pcihost,consumer as con},virtio::{blk,net,rng,console,pci::VirtioPciError}};
use std::collections::{BTreeMap,BTreeSet};
const CFG_BAR3_LO:u16=0x1c;
const PCI_CONFIG_DATA_PORT:u16=0xcfc;
const W11_GVA_BASE:u64=0x100000000000;
const FRAME_MAP_WRITE:u64=1;
const GMAP_PERM_READ:u64=1;
const GMAP_PERM_WRITE:u64=2;
#[derive(Debug,Default)] pub struct Store {
 pub frames:BTreeMap<u64,Vec<u8>>, pub maps:BTreeMap<u64,u64>, pub vas:BTreeMap<u64,u64>, pub minted:BTreeSet<u64>,
 pub fail_map:bool, pub fail_unmap:bool, pub calls:Vec<String>,
}
thread_local! {pub static STORE:std::cell::RefCell<Store>=std::cell::RefCell::new(Store::default());}
fn gmem_map(_:u64,slot:u64,gpa:u64,_:u64)->Result<(),()> {STORE.with(|s|{let mut s=s.borrow_mut();
 s.calls.push(format!("map:{gpa:x}:{slot}"));
 if s.fail_map || s.maps.contains_key(&gpa){return Err(());} s.maps.insert(gpa,slot); Ok(())})}
fn gmem_unmap(_:u64,gpa:u64)->Result<(),()> {STORE.with(|s|{let mut s=s.borrow_mut();
 s.calls.push(format!("unmap:{gpa:x}"));
 if s.fail_unmap{return Err(());}s.maps.remove(&gpa).map(|_|()).ok_or(())})}
fn vspace_map_frame(slot:u64,va:u64,_:u64)->u64 {STORE.with(|s|{let mut s=s.borrow_mut();
 s.calls.push(format!("va:{va:x}:{slot}"));if s.vas.contains_key(&va){return 1;}s.vas.insert(va,slot);0})}
struct PoolCursor;impl PoolCursor{fn frame(&mut self,slot:u64)->bool{STORE.with(|s|{let mut s=s.borrow_mut();if !s.minted.insert(slot){return false;}s.frames.insert(slot,vec![0;4096]);true})}}
#[derive(Debug,Default)] struct GpaMap{base:u64,len:u64}
impl GpaMap{fn set_window(&mut self,base:u64,len:u64){self.base=base;self.len=len;}}
fn print(_: &str){} fn print_hex(_:u64){} fn print_u64(_:u64){}
'''
    for needle in ['fn w11_cfg_decode(', "enum W12PciDev<'a, 'b> {", "impl W12PciDev<'_, '_> {",
                   'fn w11_bar3_span(', 'fn w12_cfg_write(', 'fn w12_cfg_read(']:
        body = item(leg, needle)
        slices.append(body)
        code += body + '\n'
    extra = ',regions,&mut state.notify_base,&mut state.notify_bits' if 'regions: &' in item(leg, 'fn w12_cfg_write(') else ''
    code += '''
#[derive(Debug,Default)]pub struct State{pub shadow:u32,pub written:bool,pub probe:bool,
 pub mapped:u64,pub pin_slot:u64,pub log:u64,pub win_len:u64,pub notify_base:u64,pub notify_bits:u64,pub next_slot:u64}
pub fn decode(cf8:&pcihost::PciCf8,port:u16)->(usize,u16){w11_cfg_decode(cf8,port)}
pub fn write(dev:&mut blk::VirtioBlk,owner:u8,state:&mut State,off:u16,size:u8,val:u32,
 regions:&[crate::virtio::pci::BarRegion]){
 let mut view=W12PciDev::Blk(dev); let mut cur=PoolCursor;
 let mut slot=if state.next_slot==0{100+u64::from(owner)*16}else{state.next_slot}; let mut map=GpaMap::default();
 w12_cfg_write(&mut view,if owner==0{"w11"}else{"w12"},0x10000+u64::from(owner)*0x1000,
 0,&mut cur,&mut slot,off,size,val,&mut state.shadow,&mut state.written,&mut state.probe,
 &mut state.mapped,&mut state.pin_slot,&mut state.log,&mut state.win_len,&mut map'''+extra+''');
 state.next_slot=slot;
}
pub fn read(dev:&mut blk::VirtioBlk,state:&State,off:u16,size:u8)->u32{
 w12_cfg_read(&W12PciDev::Blk(dev),off,size,state.shadow,state.written,state.probe) as u32
}
pub fn reset(){STORE.with(|s|*s.borrow_mut()=Store::default());}
pub fn snapshot()->String{STORE.with(|s|{let s=s.borrow();let ram:Vec<_>=s.frames.iter().flat_map(|(slot,b)|b.iter().enumerate().filter(|(_,v)|**v!=0).map(move |(o,v)|(*slot,o,*v))).collect();
 format!("{:?}/{:?}/{:?}/{:?}/{}/{}/{ram:?}",s.maps,s.vas,s.minted,s.calls,s.fail_map,s.fail_unmap)})}
pub fn cpu_write(gpa:u64,value:u32)->Option<u64>{STORE.with(|s|{let mut s=s.borrow_mut();let slot=*s.maps.get(&(gpa&!4095))?;
 let frame=s.frames.get_mut(&slot)?;crate::virtio::guestmem::GuestMem::new(frame).write_obj_unaligned(gpa&4095,value).ok()?;Some(slot)})}
pub fn frame(slot:u64)->Vec<u8>{STORE.with(|s|s.borrow().frames.get(&slot).cloned().unwrap_or_default())}
pub fn entry(dev:&crate::virtio::blk::VirtioBlk,vector:u16)->(u64,u32,u32){
 let mut flat=vec![0u8;0x20000];STORE.with(|s|{let s=s.borrow();for (va,slot) in &s.vas{let off=(*va-W11_GVA_BASE) as usize;
 if off+4096<=flat.len(){if let Some(frame)=s.frames.get(slot){flat[off..off+4096].copy_from_slice(frame);}}}});
 dev.transport().msix_table_entry(&crate::virtio::guestmem::GuestMem::new(&mut flat),vector).unwrap()
}
pub fn mapped(gpa:u64)->Option<u64>{STORE.with(|s|s.borrow().maps.get(&gpa).copied())}
}
'''
    # A missing BarRegion on the baseline is a projection type boundary,
    # not a baseline model. The baseline helpers do not consult this type.
    pci = read('vmm_smoke/src/virtio/pci.rs')
    inputs['carrier_overlap_admission_present'] = 'pub struct BarRegion {' in pci
    if 'pub struct BarRegion {' not in pci:
        code = code.replace('crate::virtio::pci::BarRegion', 'crate::BoundRegion')
        code += '#[derive(Clone,Copy,Debug,Default)]struct BoundRegion{device:u8,bar:u8,base:u64,len:u64,memory:bool}\n'
    native = read('kernel/src/pci/ecam.rs')
    chain = read('kernel/src/pci/capchain.rs')
    read('kernel/src/pci/device.rs')
    code += f'mod native {{#[path="{repo / "kernel/src/pci/device.rs"}"] pub mod device;\n'
    code += 'mod capchain {\n'
    for name in ['STATUS_CAP_LIST', 'STANDARD_CAP_MIN', 'STANDARD_CAP_MAX',
                 'CAP_PTR_OFFSET', 'MAX_STANDARD_CAP_HOPS']:
        code += constant(chain, name)
    for needle in ['pub fn status_declares_cap_list(', 'pub fn standard_cap_link_valid(']:
        body = item(chain, needle); slices.append(body); code += body + '\n'
    code += '}\nmod ecam {use super::{capchain,device::Bdf};struct McfgEntry{bytes:[u8;256]} #[derive(Debug)]struct PciError;\n'
    for name in ['CAP_ID_MSI', 'CAP_ID_MSIX']:
        code += constant(native, name)
    code += 'fn read_config_u32(e:&McfgEntry,_:Bdf,off:u16)->Result<u32,PciError>{let off=usize::from(off);let b=e.bytes.get(off..off+4).ok_or(PciError)?;Ok(u32::from_le_bytes(b.try_into().unwrap()))}\n'
    body = item(native, 'fn read_capability_evidence('); slices.append(body); code += body
    code += '\npub fn walk(bytes:[u8;256])->super::device::PciCapabilityEvidence{read_capability_evidence(&McfgEntry{bytes},Bdf{segment:0,bus:0,device:2,function:0},0x10).unwrap()}\n}\npub use ecam::walk; }\n'
    code += 'fn main(){cfgspace_products::run();}\n'
    for body in slices:
        assert body in code
    inputs['compiled_exact_slices'] = [hashlib.sha256(s.encode()).hexdigest() for s in slices]
    inputs['generated_compiler_input_sha256'] = hashlib.sha256(code.encode()).hexdigest()
    inputs['compiler_config'] = ['nightly-2026-09-02', '--edition=2024', '-O', 'feature="w22-virtio-console"']
    (out / 'inputs.json').write_text(rust_paths(json.dumps(inputs, indent=2, sort_keys=True) + '\n'), encoding="utf-8")
    generated = out / 'production-executed.rs'
    generated.write_text(rust_paths(code), encoding="utf-8")
    fidelity = ['--cfg', 'cfgspace_fidelity'] if inputs['carrier_overlap_admission_present'] else []
    subprocess.run(['rustc', '+nightly-2026-09-02', '--edition=2024', '-O', '--cfg',
                    'feature="w22-virtio-console"', *fidelity, str(generated), '-o', str(out / 'products')], check=True)
    return subprocess.run([str(out / 'products')]).returncode


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--repo', type=Path, required=True)
    p.add_argument('--harness', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    a = p.parse_args()
    raise SystemExit(build(a.repo, a.harness, a.out))
