#!/usr/bin/env python3
"""Recheck source-bound U84 host/native evidence, original glyphs and I/O scope."""
import gzip,hashlib,importlib,json,re,struct,subprocess,sys
from pathlib import Path
from PIL import Image
ROOT=Path(__file__).resolve().parents[3];SCRATCH=Path('/workspace/scratch');OUT=ROOT/'kernel/logs/u84'
sys.path.insert(0,str(ROOT/'tools'))
BASE='1ae17049e276decfcdc41912e57efb78e515df8e'
def sha(b):return hashlib.sha256(b).hexdigest()
def read(p):return json.loads(Path(p).read_text())
def git(*a):return subprocess.check_output(['git',*a],cwd=ROOT)
def main():
 run=SCRATCH/'u84-native-tcg';session=read(run/'session.json');image=read(run/'image.json');command=read(SCRATCH/'u84-native-command.json');native=importlib.import_module('run-u84-tcg')
 assert session['verdict']=='PASS' and command['exit']==0 and not session['dirty'] and not command['dirty']
 assert session['head']==command['head'] and session['backend']=='TCG' and session['smp']==1
 assert command['argv'][command['argv'].index('--icount')+1]=='3';native.validate(image,run)
 for name,digest in image['source_sha256'].items():
  assert sha((ROOT/name).read_bytes())==digest,name
  assert sha(git('show',session['head']+':'+name))==digest,name
 for name,digest in image['sha256'].items():
  if name!='d1.img':assert sha((run/name).read_bytes())==digest,name
 completed=next(r for r in session['commands']if r.get('native_view_organisation_complete'))
 assert completed['implementation_groups']==5 and completed['batch_destination']==2 and completed['applied_history_version']==8
 for key in ['manager_minimized','batch_notes_open','focus_notes_and_terminal_minimized','undo_redo_verified','exported_new_note','imported_sealed_note']:assert completed[key],key
 assert completed['original_note_preserved']=='keep'
 assert not any(r.get('command','').startswith(('kill ','run '))for r in session['commands'])
 assert completed['physical_input_batch_limit']==4 and completed['set2_bytes_upper_bound']==12 and completed['report_complete_pacing']
 assert completed['input_batches'] and all(1<=b['logical_characters']<=4 and b['set2_bytes_upper_bound']==3*(b['logical_characters']+b['shifted_characters'])<=12 for b in completed['input_batches'])
 baseline=read(ROOT/'kernel/logs/u83/tcg/image.json');changed=[n for n in image['sha256']if image['sha256'][n]!=baseline['sha256'][n]]
 boot='esp/EFI/BOOT/BOOTX64.EFI';assert set(changed)-{boot}=={'stage/console.elf','esp/EFI/veridian/init.elf','esp/EFI/veridian/initramfs.tar'}
 assert len([n for n in image['sha256']if n.startswith('stage/')and n.endswith('.elf')])==25
 boot_receipt=None
 if boot in changed:
  old=(SCRATCH/'u83-native-tcg'/boot).read_bytes();new=(run/boot).read_bytes();assert sha(old)==baseline['sha256'][boot]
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
 budget=read(run/'arrangement-stack-budget.json');assert budget['verdict']=='PASS'and budget['elf_sha256']==image['sha256']['stage/console.elf']
 importlib.import_module('check-u84-stack').m.validate({n:r['reservation']for n,r in budget['frames'].items()});assert len(budget['frames'])==111
 pins=read(SCRATCH/'u84-delivery/source-sha256.json')
 for name,digest in pins.items():assert sha((ROOT/name).read_bytes())==digest,name
 assert re.search(r'test result: ok\. 706 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;', (SCRATCH/'u84-delivery.log').read_text())
 fmt=read(SCRATCH/'u84-format-receipt.json');assert fmt['exit']==0 and len(fmt['source_sha256'])==9
 for name,digest in fmt['source_sha256'].items():assert sha((ROOT/name).read_bytes())==digest,name
 compiled=read(SCRATCH/'u84-source-command.json');assert compiled['exit']==0 and compiled['fresh_compilation']and not compiled['dirty']and compiled['compiled_test_cases']==16217
 assert sha(Path(compiled['binary']).read_bytes())==compiled['binary_sha256']and sha((ROOT/'kernel/tests/r01a-host/src/lib.rs').read_bytes())==compiled['registry_sha256']
 assert not git('diff',compiled['head'],'--','kernel/tests/r01a-host/src')
 assert compiled['inherited_exclusions']==read(ROOT/'kernel/logs/u83/checks/source-command.json')['inherited_exclusions']and len(compiled['inherited_exclusions'])==43
 assert re.search(r'test result: ok\. 696 passed; 0 failed;', (SCRATCH/'u84-source.log').read_text())
 protected=[p for p in read(ROOT/'kernel/logs/u83/validation.json')['protected_paths']if p!='init']+[p for p in git('ls-tree','-r','--name-only',BASE,'init').decode().splitlines()if p!='init/src/loader.rs'];assert not git('diff',BASE,'--',*protected)
 assert git('diff','--name-only',BASE,'--','init').decode().splitlines()==['init/src/loader.rs']
 resource=json.loads(subprocess.check_output([sys.executable,'-B',str(ROOT/'tools/check-u84-resources.py')],text=True));assert resource['child_grants_unchanged']and resource['all_other_loader_code_unchanged']and resource['console_reserve']==200 and resource['tmpfs_reserve']==59
 negatives=json.loads(subprocess.check_output([sys.executable,'-B',str(ROOT/'tools/check-u59-resources.py')],text=True));assert negatives['negative_bands_refused']==5
 serial=(run/'serial.raw.log').read_text(errors='replace');partial=[];contexts=set()
 for block in serial.split('[RENDER]')[1:]:
  block=block.split('[DESKTOP] report complete',1)[0];match=re.match(r' strips=(\d+) pixels=(\d+) full=0',block);context=re.search(r'\[WORKBENCH\] mode=(\d+)',block)
  if match and context and int(context[1])in range(73,78)and int(match[2])>0:partial.append(tuple(map(int,match.groups())));contexts.add(int(context[1]))
 assert partial and all(pixels<480000 for _,pixels in partial)
 for marker in ['[ARRANGE] space=1','[VIEW] app=7 space=2 state=1',' plan=5 version=',' plan=6 version=',' version=8 records=','status=Layout exportado para uma nova nota.','[NOTEBOOK] active=0 documents=2','[NOTES] visible bytes=4 cursor=4','[CONSOLE] wide-integer selfcheck PASS cases=8']:assert marker in serial,marker
 symbols=subprocess.check_output(['nm','-C',str(run/'stage/console.elf')],text=True);assert 'compiler_builtins::math::'not in symbols
 artifacts={}
 def keep(source,name,compressed=False):
  source=Path(source);raw=source.read_bytes();data=gzip.compress(raw,compresslevel=9,mtime=0)if compressed else raw;target=OUT/name;target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(data)
  artifacts[str(target.relative_to(ROOT))]=dict(bytes=len(data),sha256=sha(data),source=str(source),source_bytes=len(raw),source_sha256=sha(raw),gzip=compressed)
 for name in ['session.json','image.json','resource-survey.json','stack-budget.json','creative-stack-budget.json','workflow-stack-budget.json','hub-stack-budget.json','portal-stack-budget.json','file-workflows-stack-budget.json','desktop-personalization-stack-budget.json','terminal-workflows-stack-budget.json','structured-editing-stack-budget.json','process-diagnostics-stack-budget.json','arrangement-stack-budget.json','arrangement-resource-survey.json']:keep(run/name,'tcg/'+name)
 for name in ['serial.raw.log','build.log','qemu.stderr.log']:keep(run/name,'tcg/'+name+'.gz',True)
 keep(SCRATCH/'u84-qemu-version.log','tcg/qemu-version.log')
 keep(SCRATCH/'u84-native.log','tcg/runner.log.gz',True);keep(SCRATCH/'u84-native-command.json','tcg/command.json');keep(ROOT/'tools/run-u84-tcg.py','tcg/observer.py.gz',True);keep(run/'stage/console.elf','tcg/console.elf.gz',True);keep(run/'esp/EFI/veridian/init.elf','tcg/init.elf.gz',True)
 if boot_receipt:
  p=SCRATCH/'u84-bootloader-comparison.json';p.write_text(json.dumps(boot_receipt,indent=2)+'\n');keep(p,'findings/bootloader-comparison.json');keep(SCRATCH/'u83-native-tcg'/boot,'findings/bootloader-u83.efi.gz',True);keep(run/boot,'findings/bootloader-u84.efi.gz',True)
 expected_names=['manager-preview.png','batch-applied.png','focus-applied.png','history-redo.png','layout-export-preview.png','portable-note.png','layout-import-preview.png','original-note.png'];captures=[r for r in session['commands']if 'screenshot'in r];assert[r['screenshot']for r in captures]==expected_names
 review=read(SCRATCH/'u84-image-review.json');assert{r['name']for r in review['images']}==set(expected_names);masks=0
 for r in captures:
  p=run/r['screenshot'];assert sha(p.read_bytes())==r['sha256'];assert any(v['name']==p.name and v['sha256']==r['sha256']and v['inspection']=='direct original PNG'for v in review['images']);frame=Image.open(p).convert('RGB');assert frame.size==(800,600)
  for mask in r['suite_glyphs_verified']:native.portal.u57.verify_text(frame,mask['font'],mask['x'],mask['y'],mask['text'],tuple(mask['ink']),tuple(mask['background']));masks+=1
  x,y=r['pointer_position'];palette=r['palette'];assert r['actual_pointer_pixels_verified'];pointer=native.portal.u57.u56
  assert all(frame.getpixel((x+dx,y+dy))==tuple(palette['paper']if pointer.FACE[dy]&(1<<dx)else palette['ink'])for dy in range(min(20,600-y))for dx in range(min(14,800-x))if pointer.OUTLINE[dy]&(1<<dx));keep(p,'tcg/'+p.name)
 assert masks==27;attempts=[]
 for p in sorted(run.glob('*.png')):
  if p.name not in expected_names:
   attempted=next(r for r in session['commands']if r.get('overlay_snapshot_attempt')==p.name);assert attempted['sha256']==sha(p.read_bytes())and attempted['reason']=='provider between overlay erase and redraw';keep(p,'findings/native-snapshot-attempts/'+p.name);attempts.append(p.name)
 for source,target,compress in [('u84-delivery.log','host/gui.log.gz',True),('u84-delivery/source-sha256.json','host/gui-sources.json',False),('u84-gui-receipt.json','host/gui-receipt.json',False),('u84-delivery/graphics.rs','host/graphics-driver.rs.gz',True),('u84-source.log','checks/source.log.gz',True),('u84-source-command.json','checks/source-command.json',False),('u84-format.log','checks/format.log',False),('u84-format-receipt.json','checks/format-receipt.json',False),('u84-source-archive.json','checks/previous-binary-archive.json',False),('u84-image-review.json','checks/image-review.json',False),('u84-generated-archives/manifest.json','checks/generated-archives.json',False)]:keep(SCRATCH/source,target,compress)
 finding=read(SCRATCH/'u84-repaint-finding/finding.json');assert finding['initial_full_passed']==705 and finding['initial_full_failed']==1 and finding['reproduction_failed']==1
 failed_pins=read(SCRATCH/'u84-repaint-finding/source-sha256.json')
 import tarfile
 with tarfile.open(SCRATCH/'u84-repaint-finding/sources.tar.gz','r:gz')as tar:
  assert {m.name for m in tar.getmembers()}==set(failed_pins)
  for member in tar.getmembers():assert sha(tar.extractfile(member).read())==failed_pins[member.name]
 for name in ['finding.json','source-sha256.json','sources.tar.gz','initial-full.log.gz','reproduction.log.gz','graphics-driver.rs.gz','graphics-tests.gz']:keep(SCRATCH/'u84-repaint-finding'/name,'findings/repaint/'+name)
 for name in ['correction.diff.gz','disposition.json']:keep(SCRATCH/'u84-repaint-finding'/name,'findings/repaint/'+name)
 failed=SCRATCH/'u84-stack-finding';failed_image=read(failed/'native/image.json');failed_session=read(failed/'native/session.json');failed_command=read(failed/'command.json');assert failed_command['exit']==1 and not failed_command['dirty']and failed_session['verdict']!='PASS'and '[USERFAULT]'in (failed/'native/serial.raw.log').read_text()
 with tarfile.open(failed/'sources.tar.gz','r:gz')as tar:
  assert {m.name for m in tar.getmembers()}==set(failed_image['source_sha256'])
  for member in tar.getmembers():assert sha(tar.extractfile(member).read())==failed_image['source_sha256'][member.name]
 assert sha((failed/'native/stage/console.elf').read_bytes())==failed_image['sha256']['stage/console.elf']
 for name,digest in failed_image['sha256'].items():
  if name not in {'stage/console.elf','esp/EFI/veridian/initramfs.tar','esp/EFI/BOOT/BOOTX64.EFI'}:assert digest==image['sha256'][name],name
 negative=read(failed/'negative-gate.json');assert negative['exit']!=0 and negative['expected_refusal']and 'action: reservation 584 > bound 128'in (failed/'negative-gate.log').read_text()
 oldframes=importlib.import_module('check-u84-stack').m.reservations(subprocess.check_output(['objdump','-d','-C',str(failed/'native/stage/console.elf')],text=True));assert oldframes['console::arrangement_suite::action']==584 and oldframes['console::arrangement_suite::prepare']==720
 assert budget['frames']['console::arrangement_suite::action']['reservation']<=128 and len(budget['selected_call_fragments'])==5 and all(r['reservation']<=1024 for r in budget['selected_call_fragments'])
 for name in ['finding.json','sources.tar.gz','command.json','disposition.json','negative-gate.json']:keep(failed/name,'findings/stack/'+name)
 for name in ['image.json','session.json','arrangement-stack-budget.json']:keep(failed/'native'/name,'findings/stack/'+name)
 for name in ['serial.raw.log','build.log','qemu.stderr.log']:keep(failed/'native'/name,'findings/stack/'+name+'.gz',True)
 keep(failed/'negative-gate.log','findings/stack/negative-gate.log.gz',True)
 keep(failed/'runner.log','findings/stack/runner.log.gz',True);keep(failed/'native/stage/console.elf','findings/stack/console.elf.gz',True)
 import difflib
 with tarfile.open(failed/'sources.tar.gz','r:gz')as tar:
  names=['console/src/arrangement_suite.rs','tools/check-u84-stack.py'];patch=''.join(''.join(difflib.unified_diff(tar.extractfile(n).read().decode().splitlines(keepends=True),(ROOT/n).read_text().splitlines(keepends=True),fromfile='failed/'+n,tofile='corrected/'+n))for n in names)
 p=SCRATCH/'u84-stack-correction.diff';p.write_text(patch);keep(p,'findings/stack/correction.diff.gz',True)
 for p in sorted((failed/'native').glob('*.png')):keep(p,'findings/stack/'+p.name)
 for r in read(SCRATCH/'u84-generated-archives/manifest.json')['files']:
  archived=Path(r['archive']).read_bytes();assert r['verified']and sha(archived)==r['archive_sha256']and sha(gzip.decompress(archived))==r['sha256']
 p=SCRATCH/'u84-resource-negatives.json';p.write_text(json.dumps(negatives,indent=2)+'\n');keep(p,'checks/resource-negatives.json')
 commands=[{k:c[k]for k in ['name','argv','cwd','env']}for c in read(ROOT/'kernel/logs/u83/checks/commands.json')];assert len(commands)==6;commands[0]['argv'][0]=compiled['binary'];p=SCRATCH/'u84-commands.json';p.write_text(json.dumps(commands,indent=2)+'\n');keep(p,'checks/commands.json')
 report=dict(lane='U84',verdict='PASS',base=BASE,native_head=session['head'],native_verdict='PASS',native_sources=len(image['source_sha256']),host={'passed':706,'failed':0,'source_pins':len(pins)},source={'compiled':16217,'selected_passed':696,'failed':0,'inherited_exclusions':43,'full_suite_executed':False},console={'load_pages':image['console_load_pages'],'main_stack_pages':4,'ddenv_pages':1,'demand':image['console_demand'],'reserve':200,'margin':200-image['console_demand']},partial_native_reports=len(partial),partial_native_modes=sorted(contexts),changed_image_members=changed,bootloader_comparison=boot_receipt,staged_elf_members=25,local_stack_reservations=len(budget['frames']),canonical_pngs=expected_names,retained_snapshot_attempts=attempts,independently_rechecked_text_masks=masks,independently_rechecked_pointer_masks=len(captures),native_views={k:completed[k]for k in ['manager_minimized','batch_destination','batch_notes_open','focus_notes_and_terminal_minimized','undo_redo_verified','applied_history_version','exported_new_note','imported_sealed_note','original_note_preserved']},resource_relocation=resource,disk_mutation='Only the established P27 startup sector. All new user state stays in session/RAM; no cross-boot persistence.',native_limits='TCG only, light theme. Placement only; seven existing app models and four spaces. Undo/redo guards exact retained placement and refuses external divergence. Layout interchange contains no documents, themes, space names or authority. Host covers both themes, malformed recipes, stale plans/origins, empty desktop, identity/revision exhaustion, eviction and full notebooks. Selected local stack frames are not a whole-call-chain proof.',final_gates='Required at clean delivery HEAD by verify-delivery.py; exact HEAD/exits outside the repository.',protected_paths=protected,collector_sha256=sha(Path(__file__).read_bytes()),artifacts=artifacts)
 assert report['console']['demand']<=200
 OUT.mkdir(parents=True,exist_ok=True);(OUT/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print('U84 evidence PASS:',len(artifacts),'artifacts;',masks,'text masks;',len(captures),'original PNGs')
if __name__=='__main__':main()
