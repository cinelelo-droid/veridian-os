#!/usr/bin/env python3
"""Collect and independently recheck exact-source U78 host/native delivery evidence."""
import gzip,hashlib,importlib,json,re,struct,subprocess,sys
from pathlib import Path
from PIL import Image
ROOT=Path(__file__).resolve().parents[3]
SCRATCH=Path('/workspace/scratch');OUT=ROOT/'kernel/logs/u78'
sys.path.insert(0,str(ROOT/'tools'))
def sha(b):return hashlib.sha256(b).hexdigest()
def read(p):return json.loads(Path(p).read_text())
def git(*a):return subprocess.check_output(['git',*a],cwd=ROOT)
def equivalent_build(run,image,session):
 """Recheck the host-only cfg correction against the actually booted bytes."""
 rebuilt=SCRATCH/'u78-hostcfg-build';command=read(SCRATCH/'u78-hostcfg-command.json');current=read(rebuilt/'image.json')
 assert command['exit']==0 and not command['dirty'] and '--build-only' in command['argv']
 importlib.import_module('run-u78-tcg').validate(current,rebuilt)
 assert set(current['source_sha256'])==set(image['source_sha256'])
 changed=[n for n,h in image['source_sha256'].items() if current['source_sha256'][n]!=h]
 assert changed==['console/src/main.rs'],changed
 before=git('show',session['head']+':console/src/main.rs');after=(ROOT/'console/src/main.rs').read_bytes()
 assert after==before.replace(b'    if !wide_math::native_self_check()',b'    #[cfg(target_os="none")] if !wide_math::native_self_check()',1).replace(b'    print("[CONSOLE] wide-integer selfcheck PASS cases=8',b'    #[cfg(target_os="none")] print("[CONSOLE] wide-integer selfcheck PASS cases=8',1)
 for name,digest in current['source_sha256'].items():
  assert sha((ROOT/name).read_bytes())==digest,name
  assert sha(git('show',command['head']+':'+name))==digest,name
 assert set(current['sha256'])==set(image['sha256'])
 archive='esp/EFI/veridian/initramfs.tar'
 assert [n for n in current['sha256']if current['sha256'][n]!=image['sha256'][n]]==[archive]
 for name,digest in current['sha256'].items():assert sha((rebuilt/name).read_bytes())==digest,name
 import tarfile
 old_raw=(run/archive).read_bytes();new_raw=(rebuilt/archive).read_bytes();assert sha(old_raw)==image['sha256'][archive]
 old_normalized=bytearray(old_raw);new_normalized=bytearray(new_raw);members=[]
 with tarfile.open(run/archive)as old,tarfile.open(rebuilt/archive)as new:
  assert old.getnames()==new.getnames() and len(old.getnames())==25
  for a,b in zip(old.getmembers(),new.getmembers()):
   assert a.isfile() and b.isfile() and a.offset==b.offset
   left,right=a.get_info(),b.get_info()
   assert all(left[k]==right[k]for k in left if k not in ['mtime','chksum'])
   payload=old.extractfile(a).read();assert payload==new.extractfile(b).read()
   assert sha(payload)==current['sha256']['stage/'+a.name]
   old_normalized[a.offset+136:a.offset+156]=bytes(20);new_normalized[b.offset+136:b.offset+156]=bytes(20)
   members.append(dict(name=a.name,bytes=len(payload),sha256=sha(payload),header_offset=a.offset,old_mtime=a.mtime,new_mtime=b.mtime))
 assert old_normalized==new_normalized
 parser='init/src/tar.rs';parser_sha=sha((ROOT/parser).read_bytes());assert sha(git('show',session['head']+':'+parser))==parser_sha
 return dict(verdict='PASS',scope='After the QEMU run, a host cargo-check found a native-only function called by an ungated entry point. Only two target_os=none attributes were added, on the same source lines. The rebuilt 25 staged ELFs, kernel, bootloader, separate init and D1 fixture are byte-identical to the executed image. The tar differs only in per-header mtime and checksum fields ignored by the unchanged init parser. No new native execution is claimed for the build-only reconstruction.',native_head=session['head'],rebuild_head=command['head'],changed_source=changed,source_pins=len(current['source_sha256']),identical_nonarchive_image_members=len(current['sha256'])-1,console_elf_sha256=current['sha256']['stage/console.elf'],original_archive_sha256=sha(old_raw),rebuilt_archive_sha256=sha(new_raw),normalized_archive_sha256=sha(old_normalized),ignored_tar_header_ranges={'mtime':[136,148],'checksum':[148,156]},archive_members=members,parser=parser,parser_sha256=parser_sha)

def main():
 run=SCRATCH/'u78-native-tcg';session=read(run/'session.json');image=read(run/'image.json');command=read(SCRATCH/'u78-native-command.json');native=importlib.import_module('run-u78-tcg')
 assert session['verdict']=='PASS' and command['exit']==0 and not session['dirty'] and not command['dirty']
 assert session['head']==command['head'] and session['backend']=='TCG' and session['smp']==1
 assert command['argv'][command['argv'].index('--icount')+1]=='3'
 native.validate(image,run)
 equivalence=equivalent_build(run,image,session)
 equivalence_receipt=SCRATCH/'u78-native-equivalence.json';equivalence_receipt.write_text(json.dumps(equivalence,indent=2)+'\n')
 for name,digest in image['source_sha256'].items():
  assert sha(git('show',session['head']+':'+name))==digest,name
 for name,digest in image['sha256'].items():
  if name!='d1.img':assert sha((run/name).read_bytes())==digest,name
 completed=next(r for r in session['commands'] if r.get('native_desktop_portal_complete'))
 assert completed['abandoned_rename_home_checked']
 assert completed['implementation_groups']==5 and completed['native_wide_integer_cases']==8 and completed['saved']=='tmp:os'
 assert completed['physical_input_batch_limit']==4 and completed['set2_bytes_upper_bound']==12 and completed['report_complete_pacing'] and completed['input_batches']
 assert all(1<=b['logical_characters']<=4 and b['set2_bytes_upper_bound']==3*(b['logical_characters']+b['shifted_characters'])<=12 for b in completed['input_batches'])
 baseline=read(ROOT/'kernel/logs/u77/tcg/image.json')
 changed=[n for n in image['sha256']if baseline['sha256'].get(n)!=image['sha256'][n]]
 assert set(changed)=={'stage/console.elf','esp/EFI/BOOT/BOOTX64.EFI','esp/EFI/veridian/initramfs.tar'},changed
 boot_name='esp/EFI/BOOT/BOOTX64.EFI';old_boot=SCRATCH/'u77-native-tcg'/boot_name
 assert sha(old_boot.read_bytes())==baseline['sha256'][boot_name]
 assert not git('diff','a07424d542d2bced15d3107a24ee5d417f5efccb','--','bootloader')
 def boot_timestamps(raw):
  pe=struct.unpack_from('<I',raw,0x3c)[0];assert raw[:2]==b'MZ' and raw[pe:pe+4]==b'PE\0\0'
  optional=pe+24;assert struct.unpack_from('<H',raw,optional)[0]==0x20b
  count=struct.unpack_from('<H',raw,pe+6)[0];size=struct.unpack_from('<H',raw,pe+20)[0]
  rva,length=struct.unpack_from('<II',raw,optional+112+6*8);assert length==28
  offsets=[pe+8]
  for i in range(count):
   section=optional+size+40*i;virtual_size,virtual_address,raw_size,pointer=struct.unpack_from('<IIII',raw,section+8)
   if virtual_address<=rva<virtual_address+max(virtual_size,raw_size):offsets.append(pointer+rva-virtual_address+4)
  assert len(offsets)==2
  assert struct.unpack_from('<I',raw,offsets[0])==struct.unpack_from('<I',raw,offsets[1])
  normalized=bytearray(raw)
  for offset in offsets:normalized[offset:offset+4]=bytes(4)
  return offsets,normalized
 old_raw=old_boot.read_bytes();new_raw=(run/boot_name).read_bytes();old_offsets,old_normalized=boot_timestamps(old_raw);new_offsets,new_normalized=boot_timestamps(new_raw)
 assert old_offsets==new_offsets and old_normalized==new_normalized
 boot_comparison=dict(scope='Original PE files retained. Only the COFF and parsed IMAGE_DEBUG_DIRECTORY build timestamp fields differ. Normalization is in memory for comparison only.',old_sha256=sha(old_raw),new_sha256=sha(new_raw),bytes=len(new_raw),timestamp_offsets=old_offsets,old_timestamp=struct.unpack_from('<I',old_raw,old_offsets[0])[0],new_timestamp=struct.unpack_from('<I',new_raw,new_offsets[0])[0],changed_byte_offsets=[i for i,(a,b)in enumerate(zip(old_raw,new_raw))if a!=b],normalized_sha256=sha(old_normalized),source_unchanged=True)
 boot_receipt=SCRATCH/'u78-bootloader-comparison.json';boot_receipt.write_text(json.dumps(boot_comparison,indent=2)+'\n')
 assert len([n for n in image['sha256']if n.startswith('stage/') and n.endswith('.elf')])==25
 builder=importlib.import_module('build_d1_disk')
 before=builder.build_image(extras=[('runtime.elf',(run/'stage/user-bye.elf').read_bytes()),('binary.bin',(run/'binary.bin').read_bytes())]);after=(run/'d1.img').read_bytes()
 assert sha(before)==image['sha256']['d1.img']
 offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512
 expected=bytearray(range(256))*2;expected[:22]=b'VERIDIAN-P27-SVC-WRITE'
 assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:] and after[offset:offset+512]==expected
 budget=read(run/'portal-stack-budget.json');assert budget['verdict']=='PASS' and budget['elf_sha256']==image['sha256']['stage/console.elf']
 importlib.import_module('check-u78-stack').m.validate({n:r['reservation']for n,r in budget['frames'].items()})
 pins=read(SCRATCH/'u78-gui-release/source-sha256.json')
 for name,digest in pins.items():assert sha((ROOT/name).read_bytes())==digest,name
 assert re.search(r'test result: ok\. 545 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;', (SCRATCH/'u78-gui-release.log').read_text())
 fmt=read(SCRATCH/'u78-format-receipt.json');assert fmt['exit']==0 and len(fmt['source_sha256'])==11
 for name,digest in fmt['source_sha256'].items():assert sha((ROOT/name).read_bytes())==digest,name
 compiled=read(SCRATCH/'u78-source-command.json')
 assert compiled['exit']==0 and compiled['fresh_compilation'] and not compiled['dirty'] and compiled['compiled_test_cases']==16217
 assert sha(Path(compiled['binary']).read_bytes())==compiled['binary_sha256']
 assert sha((ROOT/'kernel/tests/r01a-host/src/lib.rs').read_bytes())==compiled['registry_sha256']
 assert not git('diff',compiled['head'],'--','kernel/tests/r01a-host/src')
 assert compiled['inherited_exclusions']==read(ROOT/'kernel/logs/u77/checks/source-command.json')['inherited_exclusions']
 assert len(compiled['inherited_exclusions'])==43 and re.search(r'test result: ok\. 696 passed; 0 failed;', (SCRATCH/'u78-source.log').read_text())
 protected=list(dict.fromkeys(read(ROOT/'kernel/logs/u77/validation.json')['protected_paths']+['bootloader']))
 base='a07424d542d2bced15d3107a24ee5d417f5efccb'
 assert not git('diff',base,'--',*protected)
 serial=(run/'serial.raw.log').read_text(errors='replace')
 partial=[];partial_contexts=set()
 for block in serial.split('[RENDER]')[1:]:
  block=block.split('[DESKTOP] report complete',1)[0]
  match=re.match(r' strips=(\d+) pixels=(\d+) full=0',block)
  context=re.search(r'\[WORKBENCH\] mode=(\d+)',block)
  if match and context and int(match[2])>0:
   partial.append(tuple(map(int,match.groups())));partial_contexts.add(int(context[1]))
 assert partial and all(pixels<480000 for _,pixels in partial) and {43,44,45,46}.issubset(partial_contexts)
 assert '[CONSOLE] wide-integer selfcheck PASS cases=8' in serial
 symbols=subprocess.check_output(['nm','-C',str(run/'stage/console.elf')],text=True)
 assert 'compiler_builtins::math::' not in symbols
 for symbol in ['__udivti3','__umodti3','console::wide_math::quotient_probe','console::wide_math::remainder_probe']:
  assert any(line.endswith(' '+symbol) for line in symbols.splitlines()),symbol
 for row in read(SCRATCH/'u78-cache-recovery.json')['files']:
  assert row['restored_verified'] and row['temporary_archive_removed_after_verified_restoration'] and sha(Path(row['path']).read_bytes())==row['sha256']
 artifacts={}
 def keep(source,name,compressed=False):
  source=Path(source);raw=source.read_bytes();data=gzip.compress(raw,compresslevel=9,mtime=0)if compressed else raw;target=OUT/name;target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(data)
  artifacts[str(target.relative_to(ROOT))]=dict(bytes=len(data),sha256=sha(data),source=str(source),source_bytes=len(raw),source_sha256=sha(raw),gzip=compressed)
 for name in ['session.json','image.json','resource-survey.json','stack-budget.json','creative-stack-budget.json','workflow-stack-budget.json','hub-stack-budget.json','portal-stack-budget.json']:
  keep(run/name,'tcg/'+name)
 for name in ['serial.raw.log','build.log','qemu.stderr.log']:keep(run/name,'tcg/'+name+'.gz',True)
 keep(SCRATCH/'u78-native.log','tcg/runner.log.gz',True);keep(SCRATCH/'u78-native-command.json','tcg/command.json')
 keep(ROOT/'tools/run-u78-tcg.py','tcg/observer.py.gz',True);keep(run/'stage/console.elf','tcg/console.elf.gz',True);keep(SCRATCH/'u78-qemu-version.log','tcg/qemu-version.log')
 expected_names=['desktop-home.png','session-search.png','renamed-shortcut.png','navigation-trail.png','navigation-restored-note.png','notification-centre.png','notifications-unread-quiet.png','notification-details.png','notifications-cleared.png']
 captures=[r for r in session['commands'] if 'screenshot'in r];assert [r['screenshot']for r in captures]==expected_names
 review=read(SCRATCH/'u78-image-review.json');assert {r['name']for r in review['images']}==set(expected_names)
 masks=0
 for r in captures:
  p=run/r['screenshot'];assert sha(p.read_bytes())==r['sha256'];assert any(v['name']==p.name and v['sha256']==r['sha256'] and v['inspection']=='direct original PNG' for v in review['images'])
  frame=Image.open(p).convert('RGB');assert frame.size==(800,600)
  for mask in r['suite_glyphs_verified']:
   native.u57.verify_text(frame,mask['font'],mask['x'],mask['y'],mask['text'],tuple(mask['ink']),tuple(mask['background']));masks+=1
  x,y=r['pointer_position'];palette=r['palette'];assert r['actual_pointer_pixels_verified']
  assert all(frame.getpixel((x+dx,y+dy))==tuple(palette['paper']if native.u57.u56.FACE[dy]&(1<<dx)else palette['ink'])for dy in range(min(20,600-y))for dx in range(min(14,800-x))if native.u57.u56.OUTLINE[dy]&(1<<dx))
  for sample in r.get('bar_samples_verified',[]):assert frame.getpixel((sample['x'],sample['y']))==tuple(sample['rgb'])
  keep(p,'tcg/'+p.name)
 assert masks==24
 attempts=[]
 for p in sorted(run.glob('*.png')):
  if p.name not in expected_names:
   attempted=next(r for r in session['commands'] if r.get('overlay_snapshot_attempt')==p.name)
   assert attempted['sha256']==sha(p.read_bytes()) and attempted['reason']=='provider between overlay erase and redraw'
   keep(p,'findings/native-snapshot-attempts/'+p.name);attempts.append(p.name)
 keep(SCRATCH/'u78-image-review.json','checks/image-review.json');keep(SCRATCH/'u78-gui-release.log','host/gui.log.gz',True)
 keep(SCRATCH/'u78-gui-release/source-sha256.json','host/gui-sources.json');keep(SCRATCH/'u78-gui-receipt.json','host/gui-receipt.json')
 keep(SCRATCH/'u78-gui-release/graphics.rs','host/graphics-driver.rs.gz',True)
 keep(SCRATCH/'u78-source.log','checks/source.log.gz',True);keep(SCRATCH/'u78-source-command.json','checks/source-command.json')
 keep(SCRATCH/'u78-source-archive.json','checks/previous-binary-archive.json');keep(SCRATCH/'u78-format.log','checks/format.log');keep(SCRATCH/'u78-format-receipt.json','checks/format-receipt.json')
 keep(SCRATCH/'u78-cache-recovery.json','checks/cache-recovery.json')
 keep(equivalence_receipt,'checks/native-equivalence.json')
 keep(SCRATCH/'u78-hostcfg-build/image.json','rebuild/image.json')
 keep(SCRATCH/'u78-hostcfg-command.json','rebuild/command.json')
 keep(SCRATCH/'u78-hostcfg-build.log','rebuild/runner.log.gz',True)
 keep(SCRATCH/'u78-hostcfg-build/build.log','rebuild/build.log.gz',True)
 keep(run/'esp/EFI/veridian/initramfs.tar','rebuild/executed-initramfs.tar.gz',True)
 keep(SCRATCH/'u78-hostcfg-build/esp/EFI/veridian/initramfs.tar','rebuild/rebuilt-initramfs.tar.gz',True)
 keep(SCRATCH/'u78-hostcfg-gate-attempt.json','findings/host-target/receipt.json')
 keep(SCRATCH/'u78-hostcfg-gate-attempt.log','findings/host-target/cargo-2.log.gz',True)
 keep(SCRATCH/'u78-generated-gui-archive/manifest.json','checks/generated-executable-archives.json')
 keep(SCRATCH/'u78-resource-finding.json','findings/resource-work.json')
 keep(boot_receipt,'findings/bootloader-comparison.json')
 keep(old_boot,'findings/bootloader-u77.efi.gz',True)
 keep(run/boot_name,'findings/bootloader-u78.efi.gz',True)
 keep(SCRATCH/'u78-rename-finding.json','findings/rename-navigation.json')
 keep(SCRATCH/'u78-link-origin.log','findings/link-origin.log.gz',True)
 keep(SCRATCH/'u78-extractions.txt','findings/extra-symbol-extraction.txt')
 keep(SCRATCH/'u78-extractions-final.txt','findings/local-integer-extraction.txt')
 attempt=SCRATCH/'u78-stack-attempt'
 for name in ['image.json','resource-survey.json']:
  keep(attempt/name,'findings/stack-build/'+name)
 keep(attempt/'stage/console.elf','findings/stack-build/console.elf.gz',True)
 keep(SCRATCH/'u78-stack-attempt.log','findings/stack-build/runner.log.gz',True)
 keep(SCRATCH/'u78-stack-attempt-command.json','findings/stack-build/command.json')
 previous=SCRATCH/'u78-before-rename-fix'
 for name in ['image.json','session.json']:
  keep(previous/name,'findings/before-rename-fix/'+name)
 keep(previous/'serial.raw.log','findings/before-rename-fix/serial.raw.log.gz',True)
 keep(SCRATCH/'u78-before-rename-fix.log','findings/before-rename-fix/runner.log.gz',True)
 keep(SCRATCH/'u78-before-rename-fix-command.json','findings/before-rename-fix/command.json')
 commands=[{k:c[k]for k in ['name','argv','cwd','env']}for c in read(ROOT/'kernel/logs/u77/checks/commands.json')]
 assert len(commands)==6;commands[0]['argv'][0]=compiled['binary']
 p=SCRATCH/'u78-commands.json';p.write_text(json.dumps(commands,indent=2)+'\n');keep(p,'checks/commands.json')
 report={'lane':'U78','verdict':'PASS','base':base,'native_head':session['head'],'native_verdict':'PASS','native_source_equivalence':equivalence,'native_sources':len(image['source_sha256']),'host':{'passed':545,'failed':0,'source_pins':len(pins)},'source':{'compiled':16217,'selected_passed':696,'failed':0,'inherited_exclusions':43,'full_suite_executed':False},'wide_integer_validation':{'native_cases':8,'native_paths':'Opaque C ABI and separately emitted / and % operators','unused_math_symbols':0,'host':'Exhaustive small values, power boundaries and 20000 full-width pairs against platform division'},'console':{'load_pages':image['console_load_pages'],'main_stack_pages':4,'ddenv_pages':1,'demand':image['console_demand'],'reserve':140,'margin':140-image['console_demand']},'corrected_development_finding':'The first build refused oversized view frames before VM start. Borrowed metadata and outlined renderers keep the original bounds.','partial_native_reports':len(partial),'changed_image_members':changed,'bootloader_comparison':boot_comparison,'staged_elf_members':25,'local_stack_reservations':len(budget['frames']),'canonical_pngs':expected_names,'retained_snapshot_attempts':attempts,'independently_rechecked_text_masks':masks,'independently_rechecked_pointer_masks':len(captures),'disk_mutation':'Only the established P27 startup service-write sector; generated text saved in tmpfs/RAM, no cross-boot persistence.','final_gates':'Required at clean delivery HEAD by verify-delivery.py; exact-head receipt outside the repository.','protected_paths':protected,'collector_sha256':sha(Path(__file__).read_bytes()),'artifacts':artifacts}
 OUT.mkdir(parents=True,exist_ok=True);(OUT/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print('U78 evidence PASS:',len(artifacts),'artifacts;',masks,'text masks;',len(captures),'original PNGs')
if __name__=='__main__':main()
