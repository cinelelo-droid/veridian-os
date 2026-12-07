#!/usr/bin/env python3
"""Compile exact production interrupt slices; no delivery oracle in this file.

The register models, APIC bus and BFS are direct path mounts. Only logging,
door success/refusal and hardware reads are facade boundaries. Every source
slice is checked byte-for-byte in the emitted compiler input and hashed.
"""
from _wincompat import rust_paths
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys


class Drift(Exception):
    """A pinned source anchor no longer matches the tree.

    Reported as one stderr line naming the file, the line and what the
    tree says now, then exit status 2 -- a pin that reads this generator
    fails with an actionable drift report instead of a Python traceback.
    The assertion itself is untouched: drift is still a failure.
    """


# id(text) -> (text, repo-relative path). The text is held here on purpose:
# keeping a reference keeps its id() unique, so a label can never be
# borrowed by an unrelated string that happens to land on the same address.
SOURCE_OF = {}


def label(text):
    return SOURCE_OF.get(id(text), (None, "<derived slice>"))[1]


def find(text, needle, start=0):
    """`text.index(needle)` that reports drift instead of raising ValueError."""
    try:
        return text.index(needle, start)
    except ValueError:
        pass
    head = needle.split("\n")[0].strip()
    where = text.find(head, start) if head else -1
    if where < 0:
        raise Drift("{0}: anchor not found: {1!r}".format(label(text), needle[:160])) from None
    line = text.count("\n", 0, where) + 1
    after = text.find("\n", where)
    nxt = text[after + 1:].split("\n")[0].strip() if after >= 0 else ""
    raise Drift(
        "{0}:{1}: anchor {2!r} is present but its pinned continuation is gone; "
        "the tree continues with {3!r}".format(label(text), line, needle[:160], nxt[:120])
    ) from None


def item(text, needle):
    start = find(text, needle)
    # An unsafe expression may itself be the condition, before the if body.
    brace = find(text, "{", start + len(needle) if needle.startswith("if unsafe {") else start)
    depth = 0
    for i in range(brace, len(text)):
        depth += (text[i] == "{") - (text[i] == "}")
        if depth == 0:
            return text[start:i + 1]
    raise Drift("{0}: slice for {1!r} never closes".format(label(text), needle[:160]))


def build(repo, harness, out, pre=False, timer=False, iommu=False, injection=False, enumeration=False):
    repo, harness, out = repo.resolve(), harness.resolve(), out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    inputs, slices = {}, []

    def read(rel):
        raw = (repo / rel).read_bytes()
        inputs[str(rel)] = hashlib.sha256(raw).hexdigest()
        text = raw.decode()
        SOURCE_OF[id(text)] = (text, str(rel))
        return text

    if enumeration:
        # EXT-ENUM uses the same compiler/provenance gate and production BFS.
        # No interrupt consumption, PCI, IRQ arbitration or timer slices.
        from enumeration_projection import extend
        code = extend(repo, harness, read, item, slices, inputs)
        for body in slices:
            assert body in code
        inputs["compiled_exact_slices"] = [hashlib.sha256(s.encode()).hexdigest() for s in slices]
        generated = out / "production-executed.rs"
        generated.write_text(rust_paths(code), encoding="utf-8")
        inputs["generated_compiler_input_sha256"] = hashlib.sha256(code.encode()).hexdigest()
        common = ["rustc", "+nightly-2026-09-02", "--edition=2024", "-O"]
        modes = [("single", []), ("smp", ["--cfg", 'feature="ext-smp-ipi"']),
                 ("concurrency", ["--cfg", 'feature="ext-smp-ipi"', "--cfg", 'feature="ext-smp-concurrency"'])]
        inputs["compiler_config"] = {mode: common + flags for mode, flags in modes}
        (out / "inputs.json").write_text(rust_paths(json.dumps(inputs, indent=2, sort_keys=True) + "\n"), encoding="utf-8")
        # The featureless BSP shadow and the SMP/concurrency paths both execute.
        for mode, flags in modes:
            binary = out / ("products-" + mode)
            subprocess.run(common + flags + [str(generated), "-o", str(binary)], check=True)
            print("ENUM compiler mode=" + mode, flush=True)
            subprocess.run([str(binary)], check=True)
        return 0

    boot = repo / "vmm_smoke/src/boot/mod.rs"
    src = harness / "kernel/tests/r01a-host/src"
    code = '#![allow(warnings)]\n'
    code += f'#[path="{boot}"] mod boot;\n'
    code += f'#[path="{src / "pm_tests/virtq_graph_products.rs"}"] mod bfs;\n'
    code += f'#[path="{src / "interrupt_witnesses.rs"}"] mod witnesses;\n'
    for rel in ["vmm_smoke/src/boot/consumer.rs", "vmm_smoke/src/boot/eoi_bus.rs", "vmm_smoke/src/boot/ioapic_guest.rs", "vmm_smoke/src/boot/pit.rs", "kernel/src/guest_apic.rs"]:
        read(rel)
    if pre and not timer and not iommu and not injection:
        code += 'fn main(){witnesses::run();}\n'
    else:
        code += f'#[path="{repo / "kernel/src/guest_apic.rs"}"] mod guest_apic;\n'
        code += f'#[path="{src / "interrupt_products.rs"}"] mod products;\n'
        if timer:
            read("vmm_smoke/src/boot/rtc.rs")
            code += f'#[path="{src / "timer_products.rs"}"] mod timer_products;\n'
        # F-IRQ-7: the extracted bodies reference `crate::vm::INJECT_DEST_NONE`
        # verbatim; the door-bound facade nests its own `mod vm`, so the
        # crate-root constant lives here for the extraction to resolve.
        code += 'mod vm { pub(crate) const INJECT_DEST_NONE:u8=u8::MAX; }\n'
        # Reuse the existing deep-audit hardware/storage facade. Its type
        # visibility is widened only to permit this nested module wrapper.
        # The actual door epilogue and VMX injection-ordering slice execute.
        audit = read("kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs")
        prelude = audit.split('const PRELUDE: &str = r#"', 1)[1].split('"#;', 1)[0]
        prelude = prelude.replace("struct VmObject {", "pub(crate) struct VmObject {")
        # 'gen' became reserved in Rust 2024; only the old facade uses it.
        prelude = prelude.replace("let (gen,mut census)", "let (generation,mut census)").replace("Ok((gen,census))", "Ok((generation,census))")
        if injection:
            from event_projection import prelude_extension, extension
            helper = harness / "docs/verification/event_projection.py"
            inputs[str(helper)] = hashlib.sha256(helper.read_bytes()).hexdigest()
            prelude = prelude_extension(prelude)
        vm = read("kernel/src/vm.rs")
        run = read("kernel/src/arch/x86_64/vmxrun.rs")
        cap = read("kernel/src/cap/space.rs")
        door_code = 'mod door_bound {\n' + prelude
        constants = run[find(run, "const W17_STAGED_INJECT_MAX_PARK:"):find(run, "pub(crate) fn vcpu_run")]
        slices.append(constants)
        door_code += constants + '\nimpl VmObject {\n'
        for needle in ["pub fn inject_interrupt(&mut self, vector:", "pub fn inject_pending_demotable(", "pub fn inject_occupied(", "pub fn inject_demotable(", "pub fn inject_interrupt_vcpu(", "pub fn inject_dest(&self)", "pub fn take_inject_dest(&mut self)", "pub fn reset_delivery_epoch("]:
            body = item(vm, needle); slices.append(body); door_code += body + '\n'
        door_code += '}\nimpl System { fn door(&mut self, vector:u8)->Result<(),VmmError> { let vm_id=0; let mut latched:std::vec::Vec<_>=self.cpus.iter_mut().map(|c|(c as *mut VcpuObject,())).collect();\n'
        whole_door = item(cap, "pub(crate) fn vm_inject_interrupt(")
        epilogue = whole_door[find(whole_door, "let pending_demotable ="):]
        slices.append(epilogue); door_code += epilogue + '\n}\n'
        door_code += 'fn consume(vcpu:&mut VcpuObject,vm:&mut VmObject,intst:u64,flags:u64)->Result<Event,VmmError>{vmx::set(intst);let vcpu=vcpu as *mut VcpuObject;let vm=vm as *mut VmObject;let regs=Regs{rflags:flags};let caps=Caps{int_window:true};\n'
        consume = run[find(run, "let (inject_vector, exc, staged_slot)"):find(run, "// W16 (pf-delivery): delivery-side census")]
        slices.append(consume); door_code += consume
        door_code += 'Ok(Event{intr_info,exc_code,inject_vector,exc,deferred_vector,deferred_ext})}\n'
        if injection:
            door_code += extension(repo, harness, read, item, slices, vm, run, cap)
        door_code += '''
std::thread_local! { static STATE:std::cell::RefCell<System>=std::cell::RefCell::new(System::new(2)); }
pub fn reset(){STATE.with(|s| *s.borrow_mut()=System::new(2));crate::boot::eoi_bus::reset();}
pub fn post(v:u8)->Result<(),()>{STATE.with(|s|s.borrow_mut().door(v).map_err(|_|()))}
// F-IRQ-7: the designate-kick -- the production body stores the
// kicked vCPU's table_slot into `inject_dest`; the bookkeeping half
// (kick_pending/dying) is arm-side and stays modeled out.
pub fn kick(cpu:usize){STATE.with(|s|{let mut s=s.borrow_mut(); if let Some(c)=s.cpus.get(cpu){let slot=c.table_slot; s.vm.irq_injection.inject_dest.store(slot as u8, Ordering::Release);}});}
pub fn enter(cpu:usize,flags:u64)->Option<u8>{STATE.with(|s|s.borrow_mut().step(cpu,0,flags).vector())}
pub fn snapshot()->String{STATE.with(|s|format!("{:?}/{:?}",s.borrow().vm,s.borrow().cpus))}
pub fn run(){crate::products::legacy_destination_bound();}
}\n'''
        code += door_code
        consumer = read("vmm_smoke/src/boot/consumer.rs")
        arm = ('lapic.write_deadline_at(value, now);' if 'pub fn write_deadline_at(' in consumer
               else 'lapic.write(con::LAPIC_TSCD_MSR, value);')
        leg = read("vmm_smoke/src/linux_leg.rs")
        section = leg[find(leg, "let want_vector = if lapic.pending_nmi()") :]
        pick = section[:find(section, "if let Some(vector) = want_vector {")].rstrip()
        lapic_commit = item(section, "if let Some(vector) = want_vector {")
        section = section[find(section, lapic_commit) + len(lapic_commit):]
        section = section[find(section, "if rf & 0x200 != 0 && !ap_noisy {") :]
        io_commit = section[:find(section, "// W13: the PIC pair's resolved INT output")]
        slices.extend([pick, lapic_commit, io_commit])
        code += '''mod projection {
use crate::boot::{consumer as con, ioapic_guest::IoApic};
use std::cell::RefCell;
thread_local! {static DOOR:RefCell<(bool,Option<u8>)>=const {RefCell::new((false,None))};}
thread_local! {static KERNEL:std::cell::Cell<bool>=const {std::cell::Cell::new(false)};}
pub fn kernel_facade(enabled:bool){KERNEL.set(enabled);}
fn vm_inject_interrupt(_:u64, vector:u8)->Result<(),()> {
    DOOR.with(|d| {let mut d=d.borrow_mut(); if d.0 || d.1.is_some(){Err(())}else{
        if KERNEL.get(){crate::door_bound::post(vector)?;}
        d.1=Some(vector);Ok(())}})
}
fn print(_: &str) {} fn print_u64(_:u64) {} fn print_hex(_:u64) {}
fn w23_inj_trace(_: &mut u64, _: &str, _:u8, _:u64) {}
// F-IRQ-7: the extracted drains now self-designate through the kick
// channel; `cptr` collapses to the vCPU table slot in this facade.
fn vcpu_kick(cptr:u64)->Result<u64,()> { crate::door_bound::kick(cptr as usize); Ok(0) }
fn ioapic_dest_cptr(dest:u8,_:u64)->u64 { u64::from(dest) }
pub fn lapic_drain(lapic:&mut con::Lapic,rf:u64,ap_noisy:bool,refused:bool)->Option<u8> {
    DOOR.with(|d| *d.borrow_mut()=(refused,None));
    let mut w17_ipi_gate=0; let mut w15_inj_in_flight=false;
    let vm_cptr=0; let vcpu_cptr=0u64; let exits=0; let mut w14_msi_inj=0;
    let mut w23_src=[0u64;6]; let mut w23_inj_log=0;
    let mut w16_tick_credit=0; let mut w16_deferred=0; let mut w10_inject_log=0;
'''
        code += pick + "\n" + lapic_commit + '\nDOOR.with(|d|d.borrow().1)\n}\n'
        code += 'pub fn arm_at(lapic:&mut con::Lapic,value:u64,now:u64){'+arm+'}\n'
        code += '''pub fn io_drain(ioapic:&mut IoApic,rf:u64,refused:bool)->Option<u8> {
    DOOR.with(|d| *d.borrow_mut()=(refused,None));
    let ap_noisy=false; let mut w15_inj_in_flight=false; let vm_cptr=0;
    let bsp_vcpu=0u64;
    let mut w11_injects=0; let mut w16_injects=0; let mut w13_injects=0;
    let mut w16_tick_credit=0; let mut w16_deferred=0;
    let mut w23_src=[0u64;6]; let mut w23_inj_log=0; let exits=0;
    use crate::boot::{pit,uart16550};
'''
        # This prefix contains the exact two enclosing IF gates and loop.
        # Only close its two outer braces; omit the separate PIC drain.
        code += io_commit + '\n}}\nDOOR.with(|d|d.borrow().1)\n}\n}\n'
        if timer:
            runtime = read("kernel/src/vm/guest_apic_runtime.rs")
            # The 0x300 write arm appears above 0x320 too (a range-check
            # arm), so the end anchor must be searched AFTER the start -
            # a plain find() from 0 would slice backwards into an empty,
            # inverted range.
            w_start = find(runtime, "        0x320 => {")
            writes = runtime[w_start:find(runtime, "        0x300 if matches!", w_start)]
            slices.append(writes)
            sleeping = item(runtime, "pub fn sleeping(")
            tail = sleeping[find(sleeping, "    Ok(!legacy"):]
            slices.append(tail)
            code += 'mod timer_projection { use crate::{guest_apic::Bus,boot::{consumer as con,pit,rtc,ioapic_guest::IoApic}};\n'
            code += 'pub fn write(bus:&mut Bus,target:usize,offset:u64,value:u64){let _complete=match offset {\n'+writes+'_=>false,};}\n'
            code += 'pub fn sleeping(bus:&Bus,cpu:usize,flags:u64,shadow:u64,legacy:bool)->Result<bool,()>{struct Slot{table_slot:usize} let v=Slot{table_slot:cpu};\n'+tail+'\n'
            # One real arbitration block with shared door occupancy across
            # LAPIC and IOAPIC. Do not reset the door between these sources.
            code += '''pub fn drain(lapic:&mut con::Lapic,ioapic:&mut IoApic,rf:u64,ap_noisy:bool,refused:bool)->Option<u8>{
use crate::projection::{DOOR,vm_inject_interrupt,print,print_u64,print_hex,w23_inj_trace,vcpu_kick,ioapic_dest_cptr};
DOOR.with(|d| *d.borrow_mut()=(refused,None));
let vm_cptr=0;let vcpu_cptr=0u64;let bsp_vcpu=0u64;let exits=0;let mut w17_ipi_gate=0;let mut w15_inj_in_flight=false;
let mut w14_msi_inj=0;let mut w23_src=[0u64;6];let mut w23_inj_log=0;
let mut w16_tick_credit=0;let mut w16_deferred=0;let mut w10_inject_log=0;
let mut w11_injects=0;let mut w16_injects=0;let mut w13_injects=0;
use crate::boot::uart16550;
'''
            code += pick+'\n'+lapic_commit+'\n'+io_commit+'\n}}\nDOOR.with(|d|d.borrow().1)\n}\n}\n'
            code += 'fn main(){timer_products::run('+str(pre).lower()+');}\n'
            # Visibility changes are restricted to the hardware/door facade.
            for name in ['DOOR','vm_inject_interrupt','print','print_u64','print_hex','w23_inj_trace','vcpu_kick','ioapic_dest_cptr']:
                code = code.replace('static '+name+':','pub(crate) static '+name+':') if name=='DOOR' else code.replace('fn '+name+'(', 'pub(crate) fn '+name+'(')
        elif injection:
            present = (repo / "vmm_smoke/src/event_injection.rs").exists()
            model = (repo if present else harness) / "vmm_smoke/src/event_injection.rs"
            inputs[str(model)] = hashlib.sha256(model.read_bytes()).hexdigest()
            inputs["injection_model_present_in_production_repo"] = present
            inputs["historical_kick_body_commit"] = "5a68c6075^"
            code += f'#[path="{model}"] mod event_injection;\n'
            code += f'#[path="{src / "event_injection_products.rs"}"] mod event_injection_products;\n'
            code += 'fn main(){event_injection_products::run('+str(pre).lower()+','+str(present).lower()+');}\n'
        elif iommu:
            # Reuse the same exact-prefix runner and graph engine. Only the
            # native mapper's PMM leaf storage and caller-cap lookup are
            # facades; the permission checks and leaf-write body are exact.
            for module in ["mod", "guestmem", "pci", "queue", "blk", "net", "rng", "console", "vsock"]:
                read(f"vmm_smoke/src/virtio/{module}.rs")
            code += f'#[path="{repo / "vmm_smoke/src/virtio/mod.rs"}"] mod virtio;\n'
            model = harness / "vmm_smoke/src/iommu.rs"
            inputs[str(model)] = hashlib.sha256(model.read_bytes()).hexdigest()
            code += f'#[path="{model}"] mod iommu;\n'
            code += f'#[path="{src / "iommu_products.rs"}"] mod iommu_products;\n'
            code += 'mod native_iommu {\n'
            for module in ["intel_encoding", "intel_caps", "intel_invscope"]:
                read(f"kernel/src/iommu/{module}.rs")
                code += f'#[path="{repo / ("kernel/src/iommu/"+module+".rs")}"] pub mod {module};\n'
            code += '}\nmod dma_domain {pub const DMA_PERM_READ:u8=1;pub const DMA_PERM_WRITE:u8=2;}\n'
            # Re-aim (corr-w25-acfix-rev): the healed map_domain_page
            # consults crate::mm::phys_window_is_device_mmio behind a
            # BOOT_INFO presence check -- model both so the extracted
            # body still compiles (stub map: never device mmio, so the
            # gate admits and the encode path is unchanged).
            code += 'mod mm{#[derive(Clone,Copy)]pub struct MemoryMap;pub fn phys_window_is_device_mmio(_:&MemoryMap,_:u64,_:u64)->bool{false}}\n'
            code += '#[derive(Clone,Copy)]struct BootInfo{memory_map:mm::MemoryMap}\nstatic BOOT_INFO:Option<BootInfo>=Some(BootInfo{memory_map:mm::MemoryMap});\n'
            native = read("kernel/src/iommu/intel_vtd.rs")
            mapper = item(native, "fn map_domain_page(")
            slices.append(mapper)
            authority = read("kernel/src/platform/broker/authority.rs")
            permissions = item(authority, "pub struct DmaPermissions {")
            permission_impl = item(authority, "impl DmaPermissions {")
            slices.extend([permissions, permission_impl])
            gate = item(cap, "pub(crate) fn dma_domain_map(")
            gate = gate[find(gate, "        // Permission validity"):find(gate, "        // IOVA alignment")]
            slices.append(gate)
            code += '''mod native_mapper {
use crate::native_iommu::intel_encoding::encode_slpt_leaf_entry;
#[derive(Clone,Copy)]struct PhysAddr(u64);
#[derive(Clone,Copy)]struct Iova(u64);
#[derive(Clone,Copy)]struct Hpa(u64);
#[derive(Clone,Copy)]struct DmaPerms{read:bool,write:bool}
#[derive(Debug)]enum IommuError{Storage,AddressOverflow}
struct IommuManager{leaf:u64}
const PAGE_SIZE:u64=4096;
unsafe fn slpt_leaf(manager:&mut IommuManager,_:PhysAddr,_:u64,_:u8)->Result<*mut u64,IommuError>{Ok(&mut manager.leaf)}
'''+permissions+'\n'+permission_impl+'\n'+mapper+'''
pub fn encode(hpa:u64,read:bool,write:bool)->u64{
 let mut manager=IommuManager{leaf:0};
 map_domain_page(&mut manager,PhysAddr(0),Iova(0),Hpa(hpa),DmaPerms{read,write},0).unwrap();manager.leaf
}
struct CapRights;impl CapRights{const READ:u8=1;const WRITE:u8=2;}
struct Frame{rights:u8}impl Frame{fn has_right(&self,right:u8)->bool{self.rights&right!=0}}
#[derive(Debug)]enum DmaDomainError{InvalidArgument(&'static str),NoAuthority}
pub fn permitted(perms:u8,rights:u8)->bool{fn check(perms:u8,frame_cap:Frame)->Result<(),DmaDomainError>{
const KNOWN_PERMS:u8=crate::dma_domain::DMA_PERM_READ|crate::dma_domain::DMA_PERM_WRITE;
'''+gate+'''
Ok(())}check(perms,Frame{rights}).is_ok()}
pub fn authority(read:bool,write:bool)->bool{
 DmaPermissions{read,write}.contains(DmaPermissions{read:false,write:true})
}
}\n'''
            present = (repo / "vmm_smoke/src/iommu.rs").exists()
            inputs["iommu_model_present_in_production_repo"] = present
            inputs["iommu_pre_mode"] = pre
            code += 'fn main(){iommu_products::run('+str(pre).lower()+','+str(present).lower()+');}\n'
        else:
            code += 'fn main(){products::run();}\n'
    for body in slices:
        assert body in code
    inputs["compiled_exact_slices"] = [hashlib.sha256(s.encode()).hexdigest() for s in slices]
    for rel in ["pm_tests/virtq_graph_products.rs", "interrupt_witnesses.rs"] + ([] if pre and not timer and not iommu and not injection else ["interrupt_products.rs"]) + (["timer_products.rs"] if timer else []) + (["iommu_products.rs"] if iommu else []) + (["event_injection_products.rs"] if injection else []):
        inputs[str(src / rel)] = hashlib.sha256((src / rel).read_bytes()).hexdigest()
    generated = out / "production-executed.rs"
    generated.write_text(rust_paths(code), encoding="utf-8")
    inputs["generated_compiler_input_sha256"] = hashlib.sha256(code.encode()).hexdigest()
    inputs["compiler_config"] = ['nightly-2026-09-02', '--edition=2024', '--cfg feature="hypervisor-vmx"', '-O']
    (out / "inputs.json").write_text(rust_paths(json.dumps(inputs, indent=2, sort_keys=True) + "\n"), encoding="utf-8")
    command = ["rustc", "+nightly-2026-09-02", "--edition=2024", "--cfg", 'feature="hypervisor-vmx"', "-O", str(generated), "-o", str(out / "products")]
    subprocess.run(command, check=True)
    return subprocess.run([str(out / "products")]).returncode


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--repo", type=Path, required=True)
    p.add_argument("--harness", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--pre", action="store_true")
    p.add_argument("--timer", action="store_true")
    p.add_argument("--iommu", action="store_true")
    p.add_argument("--injection", action="store_true")
    p.add_argument("--enum", action="store_true", dest="enumeration")
    a = p.parse_args()
    try:
        status = build(a.repo, a.harness, a.out, a.pre, a.timer, a.iommu, a.injection, a.enumeration)
    except Drift as drift:
        print("DRIFT " + str(drift), file=sys.stderr)
        raise SystemExit(2)
    raise SystemExit(status)
