#!/usr/bin/env python3
"""Recheck source-bound U85 host/native evidence, original glyphs and I/O scope."""
import gzip,hashlib,importlib,json,re,struct,subprocess,sys
from pathlib import Path
from PIL import Image
ROOT=Path(__file__).resolve().parents[3];SCRATCH=Path('/workspace/scratch');OUT=ROOT/'kernel/logs/u85'
sys.path.insert(0,str(ROOT/'tools'))
BASE='12f7d21f46623df82f9f82903cfdb46776067521'
def sha(b):return hashlib.sha256(b).hexdigest()
def read(p):return json.loads(Path(p).read_text())
def git(*a):return subprocess.check_output(['git',*a],cwd=ROOT)
def main():
 run=SCRATCH/'u85-native-tcg';session=read(run/'session.json');image=read(run/'image.json');command=read(SCRATCH/'u85-native-command.json');native=importlib.import_module('run-u85-tcg')
 assert session['verdict']=='PASS' and command['exit']==0 and not session['dirty'] and not command['dirty']
 assert session['head']==command['head'] and session['backend']=='TCG' and session['smp']==1
 assert command['argv'][command['argv'].index('--icount')+1]=='3';native.validate(image,run)
 for name,digest in image['source_sha256'].items():
  assert sha((ROOT/name).read_bytes())==digest,name
  assert sha(git('show',session['head']+':'+name))==digest,name
 for name,digest in image['sha256'].items():
  if name!='d1.img':assert sha((run/name).read_bytes())==digest,name
 completed=next(r for r in session['commands']if r.get('native_file_discovery_complete'))
 assert completed['implementation_groups']==5
 for key in ['both_roots_observed','baseline_both_roots','dynamic_match_after_creation','exported_new_note']:assert completed[key],key
 assert completed['fresh_open']=='blk:hello.txt'and completed['fresh_open_bytes']==49
 assert completed['saved_search_name']=='Trabalho'and completed['saved_query']=='u85-*'and completed['saved_scope']=='RAM'
 assert completed['owned_file']=='tmp:u85-note.txt'and completed['owned_file_bytes']==4 and completed['owned_file_readback']=='keep'
 assert completed['directory_changes']==1 and completed['directory_change_kind']=='Novo'and completed['filtered_storage_files']==1 and completed['filtered_storage_bytes']==4 and completed['original_note_preserved']=='keep'
 assert any(r.get('fresh_index_read')=='blk:hello.txt'and r['complete_bytes']==49 for r in session['commands'])
 assert any(r.get('command')=='cat tmp:u85-note.txt'for r in session['commands'])
 assert not any(r.get('command','').startswith(('kill ','rm ','run '))for r in session['commands'])
 assert completed['physical_input_batch_limit']==4 and completed['set2_bytes_upper_bound']==12 and completed['report_complete_pacing']
 assert completed['input_batches']and all(1<=b['logical_characters']<=4 and b['set2_bytes_upper_bound']==3*(b['logical_characters']+b['shifted_characters'])<=12 for b in completed['input_batches'])
 baseline=read(ROOT/'kernel/logs/u84/tcg/image.json');changed=[n for n in image['sha256']if image['sha256'][n]!=baseline['sha256'][n]]
 boot='esp/EFI/BOOT/BOOTX64.EFI';assert set(changed)-{boot}=={'stage/console.elf','esp/EFI/veridian/initramfs.tar'}
 assert len([n for n in image['sha256']if n.startswith('stage/')and n.endswith('.elf')])==25
 boot_receipt=None
 if boot in changed:
  old=(SCRATCH/'u84-native-tcg'/boot).read_bytes();new=(run/boot).read_bytes();assert sha(old)==baseline['sha256'][boot]
  def normalize(raw):
   pe=struct.unpack_from('<I',raw,0x3c)[0];assert raw[:2]==b'MZ'and raw[pe:pe+4]==b'PE\0\0';opt=pe+24;assert struct.unpack_from('<H',raw,opt)[0]==0x20b
   count=struct.unpack_from('<H',raw,pe+6)[0];size=struct.unpack_from('<H',raw,pe+20)[0];rva,length=struct.unpack_from('<II',raw,opt+112+48);assert length==28;offsets=[pe+8]
   for i in range(count):
    section=opt+size+i*40;vs,va,rs,pointer=struct.unpack_from('<IIII',raw,section+8)
    if va<=rva<va+max(vs,rs):offsets.append(pointer+rva-va+4)
   assert len(offsets)==2 and struct.unpack_from('<I',raw,offsets[0])==struct.unpack_from('<I',raw,offsets[1]);b=bytearray(raw)
   for offset in offsets:b[offset:offset+4]=bytes(4)
   return offsets,b
  a,x=normalize(old);b,y=normalize(new);assert a==b and x==y
  boot_receipt=dict(old_sha256=sha(old),new_sha256=sha(new),timestamp_offsets=a,normalized_sha256=sha(x),changed_offsets=[i for i,(a,b)in enumerate(zip(old,new))if a!=b],scope='Original PE bytes retained; only parsed COFF/debug timestamps differ. Comparison normalization only, no file editing.')
 builder=importlib.import_module('build_d1_disk');before=builder.build_image(extras=[('runtime.elf',(run/'stage/user-bye.elf').read_bytes()),('binary.bin',(run/'binary.bin').read_bytes())]);after=(run/'d1.img').read_bytes();assert sha(before)==image['sha256']['d1.img']
 offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512;expected=bytearray(range(256))*2;expected[:22]=b'VERIDIAN-P27-SVC-WRITE'
 assert after[:offset]==before[:offset]and after[offset+512:]==before[offset+512:]and after[offset:offset+512]==expected
 budget=read(run/'file-discovery-stack-budget.json');assert budget['verdict']=='PASS'and budget['elf_sha256']==image['sha256']['stage/console.elf']
 stack=importlib.import_module('check-u85-stack');actual=stack.m.reservations(subprocess.check_output(['objdump','-d','-C',str(run/'stage/console.elf')],text=True));assert stack.m.validate(actual)==budget['frames']and len(budget['frames'])==135
 assert len(budget['selected_call_fragments'])==6 and len(budget['inherited_call_fragments'])==5
 for receipt,(functions,bound) in zip(budget['selected_call_fragments'],stack.FRAGMENTS):assert receipt['functions']==functions and receipt['bound']==bound and receipt['reservation']==sum(actual[n]for n in functions)<=bound
 pins=read(SCRATCH/'u85-delivery/source-sha256.json')
 for name,digest in pins.items():assert sha((ROOT/name).read_bytes())==digest,name
 assert re.search(r'test result: ok\. 734 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;', (SCRATCH/'u85-delivery.log').read_text())
 fmt=read(SCRATCH/'u85-format-receipt.json');assert fmt['exit']==0 and len(fmt['source_sha256'])==7
 for name,digest in fmt['source_sha256'].items():assert sha((ROOT/name).read_bytes())==digest,name
 compiled=read(SCRATCH/'u85-source-command.json');assert compiled['exit']==0 and compiled['fresh_compilation']and not compiled['dirty']and compiled['compiled_test_cases']==16217
 assert sha(Path(compiled['binary']).read_bytes())==compiled['binary_sha256']and sha((ROOT/'kernel/tests/r01a-host/src/lib.rs').read_bytes())==compiled['registry_sha256']
 assert not git('diff',compiled['head'],'--','kernel/tests/r01a-host/src')
 assert compiled['inherited_exclusions']==read(ROOT/'kernel/logs/u84/checks/source-command.json')['inherited_exclusions']and len(compiled['inherited_exclusions'])==43
 assert re.search(r'test result: ok\. 696 passed; 0 failed;', (SCRATCH/'u85-source.log').read_text())
 protected=read(ROOT/'kernel/logs/u84/validation.json')['protected_paths']+['init','console/src/files.rs','console/src/preview_tools.rs'];assert not git('diff',BASE,'--',*protected)
 serial=(run/'serial.raw.log').read_text(errors='replace');partial=[];contexts=set()
 for block in serial.split('[RENDER]')[1:]:
  block=block.split('[DESKTOP] report complete',1)[0];match=re.match(r' strips=(\d+) pixels=(\d+) full=0',block);context=re.search(r'\[WORKBENCH\] mode=(\d+)',block)
  if match and context and int(context[1])in range(78,83)and int(match[2])>0:partial.append(tuple(map(int,match.groups())));contexts.add(int(context[1]))
 assert partial and all(pixels<480000 for _,pixels in partial)
 for marker in ['[DISCOVERY] ready=3',' searches=1 scope=2',' compared=1 differences=1','status=Inventario copiado para uma nova nota.','[NOTEBOOK] active=0 documents=2','[NOTES] visible bytes=4 cursor=4','[FILES] preview name=hello.txt bytes=49 captured=49 page=0 mode=text status=ready','[CONSOLE] wide-integer selfcheck PASS cases=8']:assert marker in serial,marker
 symbols=subprocess.check_output(['nm','-C',str(run/'stage/console.elf')],text=True);assert 'compiler_builtins::math::'not in symbols
 artifacts={}
 def keep(source,name,compressed=False):
  source=Path(source);raw=source.read_bytes();data=gzip.compress(raw,compresslevel=9,mtime=0)if compressed else raw;target=OUT/name;target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(data)
  artifacts[str(target.relative_to(ROOT))]=dict(bytes=len(data),sha256=sha(data),source=str(source),source_bytes=len(raw),source_sha256=sha(raw),gzip=compressed)
 for name in ['session.json','image.json','resource-survey.json','stack-budget.json','creative-stack-budget.json','workflow-stack-budget.json','hub-stack-budget.json','portal-stack-budget.json','file-workflows-stack-budget.json','desktop-personalization-stack-budget.json','terminal-workflows-stack-budget.json','structured-editing-stack-budget.json','process-diagnostics-stack-budget.json','arrangement-stack-budget.json','arrangement-resource-survey.json','file-discovery-stack-budget.json']:keep(run/name,'tcg/'+name)
 for name in ['serial.raw.log','build.log','qemu.stderr.log']:keep(run/name,'tcg/'+name+'.gz',True)
 keep(SCRATCH/'u85-qemu-version.log','tcg/qemu-version.log')
 keep(SCRATCH/'u85-native.log','tcg/runner.log.gz',True);keep(SCRATCH/'u85-native-command.json','tcg/command.json');keep(ROOT/'tools/run-u85-tcg.py','tcg/observer.py.gz',True);keep(run/'stage/console.elf','tcg/console.elf.gz',True)
 if boot_receipt:
  p=SCRATCH/'u85-bootloader-comparison.json';p.write_text(json.dumps(boot_receipt,indent=2)+'\n');keep(p,'findings/bootloader-comparison.json');keep(SCRATCH/'u84-native-tcg'/boot,'findings/bootloader-u84.efi.gz',True);keep(run/boot,'findings/bootloader-u85.efi.gz',True)
 expected_names=['joint-index.png','saved-search.png','saved-live.png','directory-changes.png','storage-summary.png','inventory-preview.png','inventory-note.png','original-note.png'];captures=[r for r in session['commands']if 'screenshot'in r];assert[r['screenshot']for r in captures]==expected_names
 review=read(SCRATCH/'u85-image-review.json');assert{r['name']for r in review['images']}==set(expected_names);masks=0
 for r in captures:
  p=run/r['screenshot'];assert sha(p.read_bytes())==r['sha256'];assert any(v['name']==p.name and v['sha256']==r['sha256']and v['inspection']=='direct original PNG'for v in review['images']);frame=Image.open(p).convert('RGB');assert frame.size==(800,600)
  for mask in r['suite_glyphs_verified']:native.portal.u57.verify_text(frame,mask['font'],mask['x'],mask['y'],mask['text'],tuple(mask['ink']),tuple(mask['background']));masks+=1
  x,y=r['pointer_position'];palette=r['palette'];assert r['actual_pointer_pixels_verified'];pointer=native.portal.u57.u56
  assert all(frame.getpixel((x+dx,y+dy))==tuple(palette['paper']if pointer.FACE[dy]&(1<<dx)else palette['ink'])for dy in range(min(20,600-y))for dx in range(min(14,800-x))if pointer.OUTLINE[dy]&(1<<dx));keep(p,'tcg/'+p.name)
 assert masks==31;attempts=[]
 for p in sorted(run.glob('*.png')):
  if p.name not in expected_names:
   attempted=next(r for r in session['commands']if r.get('overlay_snapshot_attempt')==p.name);assert attempted['sha256']==sha(p.read_bytes())and attempted['reason']=='provider between overlay erase and redraw';keep(p,'findings/native-snapshot-attempts/'+p.name);attempts.append(p.name)
 for source,target,compress in [('u85-delivery.log','host/gui.log.gz',True),('u85-delivery/source-sha256.json','host/gui-sources.json',False),('u85-gui-receipt.json','host/gui-receipt.json',False),('u85-delivery/graphics.rs','host/graphics-driver.rs.gz',True),('u85-source.log','checks/source.log.gz',True),('u85-source-command.json','checks/source-command.json',False),('u85-format.log','checks/format.log',False),('u85-format-receipt.json','checks/format-receipt.json',False),('u85-source-archive.json','checks/previous-binary-archive.json',False),('u85-image-review.json','checks/image-review.json',False)]:keep(SCRATCH/source,target,compress)
 finding=SCRATCH/'u85-fixture-finding';f=read(finding/'finding.json');failed_pins=read(finding/'source-sha256.json');assert f['initial_passed']==732 and f['initial_failed']==1 and f['source_pins']==len(failed_pins)
 import tarfile
 with tarfile.open(finding/'sources.tar.gz','r:gz')as tar:
  assert{m.name for m in tar.getmembers()}==set(failed_pins)
  for member in tar.getmembers():assert sha(tar.extractfile(member).read())==failed_pins[member.name]
 assert not git('diff',BASE,'--','console/src/preview_tools.rs')
 for name in ['finding.json','source-sha256.json','sources.tar.gz','initial-full.log.gz','graphics-driver.rs.gz']:keep(finding/name,'findings/fixture/'+name)
 failed=SCRATCH/'u85-stack-finding';failed_image=read(failed/'native/image.json');failed_session=read(failed/'native/session.json');failed_command=read(failed/'u85-native-command.json')
 assert failed_command['exit']==1 and not failed_command['dirty']and failed_session['verdict']!='PASS'
 fault_serial=(failed/'native/serial.raw.log').read_text();assert '[USERFAULT]'in fault_serial and '[FILES] read bytes=49 captured=49 status=ready'in fault_serial
 assert sha((failed/'native/stage/console.elf').read_bytes())==failed_image['sha256']['stage/console.elf']
 with tarfile.open(failed/'sources.tar.gz','r:gz')as tar:
  assert{m.name for m in tar.getmembers()}==set(failed_image['source_sha256'])
  for member in tar.getmembers():assert sha(tar.extractfile(member).read())==failed_image['source_sha256'][member.name]
 negative=read(failed/'negative-gate.json');assert negative['exit']!=0 and negative['expected_refusal']
 assert 'console::graphics::accept_files: reservation 2144 > bound'in (failed/'negative-gate.log').read_text()
 oldframes=stack.m.reservations(subprocess.check_output(['objdump','-d','-C',str(failed/'native/stage/console.elf')],text=True));assert oldframes['console::graphics::accept_files']==2144
 for name in ['finding.json','sources.tar.gz','source-sha256.json','u85-native-command.json','disposition.json','negative-gate.json','u85-image-review.json']:keep(failed/name,'findings/stack/'+name)
 for name in ['image.json','session.json','file-discovery-stack-budget.json']:keep(failed/'native'/name,'findings/stack/'+name)
 for name in ['serial.raw.log','build.log','qemu.stderr.log']:keep(failed/'native'/name,'findings/stack/'+name+'.gz',True)
 keep(failed/'negative-gate.log','findings/stack/negative-gate.log.gz',True);keep(failed/'u85-native.log','findings/stack/runner.log.gz',True);keep(failed/'native/stage/console.elf','findings/stack/console.elf.gz',True)
 import difflib
 with tarfile.open(failed/'sources.tar.gz','r:gz')as tar:
  names=['console/src/graphics.rs','console/src/workspace.rs','tools/check-u85-stack.py'];patch=''.join(''.join(difflib.unified_diff(tar.extractfile(n).read().decode().splitlines(keepends=True),(ROOT/n).read_text().splitlines(keepends=True),fromfile='failed/'+n,tofile='corrected/'+n))for n in names)
 p=SCRATCH/'u85-stack-correction.diff';p.write_text(patch);keep(p,'findings/stack/correction.diff.gz',True)
 for p in sorted((failed/'native').glob('*.png')):keep(p,'findings/stack/'+p.name)
 guard=SCRATCH/'u85-source-guard-finding';g=read(guard/'finding.json');assert g['passed']==695 and g['failed']==1
 assert '695 passed; 1 failed;'in gzip.decompress((guard/'initial.log.gz').read_bytes()).decode()
 archive=read(guard/'binary-archive.json');assert archive['verified']and sha(Path(archive['archive']).read_bytes())==archive['archive_sha256']and sha(gzip.decompress(Path(archive['archive']).read_bytes()))==archive['sha256']==g['old_binary_sha256']
 assert (guard/'r_u57.original.rs').read_bytes()==git('show',g['head']+':kernel/tests/r01a-host/src/r_u57.rs')
 assert b'workspace.files.complete(completion.token,*snapshot)'in(ROOT/'kernel/tests/r01a-host/src/r_u57.rs').read_bytes()
 for name in ['finding.json','initial.log.gz','initial-receipt.json','original-source-command.json','r_u57.original.rs','binary-archive.json','correction.diff']:keep(guard/name,'findings/source-guard/'+name)
 commands=[{k:c[k]for k in ['name','argv','cwd','env']}for c in read(ROOT/'kernel/logs/u84/checks/commands.json')];assert len(commands)==6;commands[0]['argv'][0]=compiled['binary'];p=SCRATCH/'u85-commands.json';p.write_text(json.dumps(commands,indent=2)+'\n');keep(p,'checks/commands.json')
 report=dict(lane='U85',verdict='PASS',base=BASE,native_head=session['head'],native_verdict='PASS',native_sources=len(image['source_sha256']),host={'passed':734,'failed':0,'source_pins':len(pins)},source={'compiled':16217,'selected_passed':696,'failed':0,'inherited_exclusions':43,'full_suite_executed':False},console={'load_pages':image['console_load_pages'],'main_stack_pages':4,'ddenv_pages':1,'demand':image['console_demand'],'reserve':200,'margin':200-image['console_demand']},partial_native_reports=len(partial),partial_native_modes=sorted(contexts),changed_image_members=changed,bootloader_comparison=boot_receipt,staged_elf_members=25,local_stack_reservations=len(budget['frames']),canonical_pngs=expected_names,retained_snapshot_attempts=attempts,independently_rechecked_text_masks=masks,independently_rechecked_pointer_masks=len(captures),native_files={k:completed[k]for k in ['both_roots_observed','baseline_both_roots','fresh_open','fresh_open_bytes','saved_search_name','saved_query','saved_scope','dynamic_match_after_creation','owned_file','owned_file_bytes','directory_changes','directory_change_kind','filtered_storage_files','filtered_storage_bytes','exported_new_note','original_note_preserved','owned_file_readback']},disk_mutation='Only the established P27 startup sector. All new user state stays in session/RAM; no cross-boot persistence.',native_limits='TCG only, light theme. Complete directory metadata from independent accepted LIST responses, 16 rows per root. No cross-root atomic snapshot, inode identity, content-equality or free-space claim. References identify observed paths; opening asks for fresh bytes. Only a new owned four-byte RAM file is created through existing Notes Save. New models and notes stay in session/RAM. Host tests cover both themes, malformed/old/ambiguous observations, disappeared paths, exhaustion, overflow, stale reports and full notebooks. Selected emitted local reservations/fragments exclude other callers, register saves and return addresses; not a whole-stack proof.',final_gates='Required at clean delivery HEAD by verify-delivery.py; exact HEAD/exits outside the repository.',protected_paths=protected,collector_sha256=sha(Path(__file__).read_bytes()),artifacts=artifacts)
 assert report['console']['demand']<=200
 OUT.mkdir(parents=True,exist_ok=True);(OUT/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print('U85 evidence PASS:',len(artifacts),'artifacts;',masks,'text masks;',len(captures),'original PNGs')
if __name__=='__main__':main()
