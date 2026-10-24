#!/usr/bin/env python3
"""Recheck source-bound U83 host/native evidence, original glyphs and I/O scope."""
import gzip,hashlib,importlib,json,re,struct,subprocess,sys
from pathlib import Path
from PIL import Image
ROOT=Path(__file__).resolve().parents[3];SCRATCH=Path('/workspace/scratch');OUT=ROOT/'kernel/logs/u83'
sys.path.insert(0,str(ROOT/'tools'))
BASE='cfa5e0d40e3008cc95a741de4a942093bbd05528'
def sha(b):return hashlib.sha256(b).hexdigest()
def read(p):return json.loads(Path(p).read_text())
def git(*a):return subprocess.check_output(['git',*a],cwd=ROOT)
def main():
 run=SCRATCH/'u83-native-tcg';session=read(run/'session.json');image=read(run/'image.json');command=read(SCRATCH/'u83-native-command.json');native=importlib.import_module('run-u83-tcg')
 assert session['verdict']=='PASS' and command['exit']==0 and not session['dirty'] and not command['dirty']
 assert session['head']==command['head'] and session['backend']=='TCG' and session['smp']==1
 assert command['argv'][command['argv'].index('--icount')+1]=='3';native.validate(image,run)
 for name,digest in image['source_sha256'].items():
  assert sha((ROOT/name).read_bytes())==digest,name
  assert sha(git('show',session['head']+':'+name))==digest,name
 for name,digest in image['sha256'].items():
  if name!='d1.img':assert sha((run/name).read_bytes())==digest,name
 completed=next(r for r in session['commands']if r.get('native_process_diagnostics_complete'))
 assert completed['implementation_groups']==5 and completed['owned_background_pid']>0 and completed['owned_job']>0
 for key in ['inspector_live_identity','pinned_reference','killed_only_owned_test_job','watch_alert','journal_transition','paged_sealed_report','exported_new_note','acknowledged_owned_child']:assert completed[key],key
 assert completed['observed_transition']=='Ativo > Interrompido' and completed['original_note_preserved']=='keep'
 assert [r['command']for r in session['commands']if r.get('command','').startswith('kill ')]==[f"kill {completed['owned_background_pid']}"]
 assert completed['physical_input_batch_limit']==4 and completed['set2_bytes_upper_bound']==12 and completed['report_complete_pacing']
 assert completed['input_batches'] and all(1<=b['logical_characters']<=4 and b['set2_bytes_upper_bound']==3*(b['logical_characters']+b['shifted_characters'])<=12 for b in completed['input_batches'])
 baseline=read(ROOT/'kernel/logs/u82/tcg/image.json');changed=[n for n in image['sha256']if image['sha256'][n]!=baseline['sha256'][n]]
 boot='esp/EFI/BOOT/BOOTX64.EFI';assert set(changed)-{boot}=={'stage/console.elf','esp/EFI/veridian/initramfs.tar'}
 assert len([n for n in image['sha256']if n.startswith('stage/')and n.endswith('.elf')])==25
 boot_receipt=None
 if boot in changed:
  old=(SCRATCH/'u82-native-tcg'/boot).read_bytes();new=(run/boot).read_bytes();assert sha(old)==baseline['sha256'][boot]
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
 budget=read(run/'process-diagnostics-stack-budget.json');assert budget['verdict']=='PASS'and budget['elf_sha256']==image['sha256']['stage/console.elf']
 importlib.import_module('check-u83-stack').m.validate({n:r['reservation']for n,r in budget['frames'].items()});assert len(budget['frames'])==98
 pins=read(SCRATCH/'u83-full/source-sha256.json')
 for name,digest in pins.items():assert sha((ROOT/name).read_bytes())==digest,name
 assert re.search(r'test result: ok\. 679 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;', (SCRATCH/'u83-full.log').read_text())
 fmt=read(SCRATCH/'u83-format-receipt.json');assert fmt['exit']==0 and len(fmt['source_sha256'])==7
 for name,digest in fmt['source_sha256'].items():assert sha((ROOT/name).read_bytes())==digest,name
 compiled=read(SCRATCH/'u83-source-command.json');assert compiled['exit']==0 and compiled['fresh_compilation']and not compiled['dirty']and compiled['compiled_test_cases']==16217
 assert sha(Path(compiled['binary']).read_bytes())==compiled['binary_sha256']and sha((ROOT/'kernel/tests/r01a-host/src/lib.rs').read_bytes())==compiled['registry_sha256']
 assert not git('diff',compiled['head'],'--','kernel/tests/r01a-host/src')
 assert compiled['inherited_exclusions']==read(ROOT/'kernel/logs/u82/checks/source-command.json')['inherited_exclusions']and len(compiled['inherited_exclusions'])==43
 assert re.search(r'test result: ok\. 696 passed; 0 failed;', (SCRATCH/'u83-source.log').read_text())
 protected=read(ROOT/'kernel/logs/u82/validation.json')['protected_paths']+['console/src/monitor.rs'];assert not git('diff',BASE,'--',*protected)
 serial=(run/'serial.raw.log').read_text(errors='replace');partial=[];contexts=set()
 for block in serial.split('[RENDER]')[1:]:
  block=block.split('[DESKTOP] report complete',1)[0];match=re.match(r' strips=(\d+) pixels=(\d+) full=0',block);context=re.search(r'\[WORKBENCH\] mode=(\d+)',block)
  if match and context and int(context[1])in range(68,73)and int(match[2])>0:partial.append(tuple(map(int,match.groups())));contexts.add(int(context[1]))
 assert partial and all(pixels<480000 for _,pixels in partial)
 for marker in ['[PROCESS_DIAG] ready=1',' base=1 watch=1 alerts=1','status=Relatorio copiado para uma nova nota.','[NOTEBOOK] active=0 documents=2','[NOTES] visible bytes=4 cursor=4','[CONSOLE] wide-integer selfcheck PASS cases=8']:assert marker in serial,marker
 symbols=subprocess.check_output(['nm','-C',str(run/'stage/console.elf')],text=True);assert 'compiler_builtins::math::'not in symbols
 artifacts={}
 def keep(source,name,compressed=False):
  source=Path(source);raw=source.read_bytes();data=gzip.compress(raw,compresslevel=9,mtime=0)if compressed else raw;target=OUT/name;target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(data)
  artifacts[str(target.relative_to(ROOT))]=dict(bytes=len(data),sha256=sha(data),source=str(source),source_bytes=len(raw),source_sha256=sha(raw),gzip=compressed)
 for name in ['session.json','image.json','resource-survey.json','stack-budget.json','creative-stack-budget.json','workflow-stack-budget.json','hub-stack-budget.json','portal-stack-budget.json','file-workflows-stack-budget.json','desktop-personalization-stack-budget.json','terminal-workflows-stack-budget.json','structured-editing-stack-budget.json','process-diagnostics-stack-budget.json']:keep(run/name,'tcg/'+name)
 for name in ['serial.raw.log','build.log','qemu.stderr.log']:keep(run/name,'tcg/'+name+'.gz',True)
 keep(SCRATCH/'u83-qemu-version.log','tcg/qemu-version.log')
 keep(SCRATCH/'u83-native.log','tcg/runner.log.gz',True);keep(SCRATCH/'u83-native-command.json','tcg/command.json');keep(ROOT/'tools/run-u83-tcg.py','tcg/observer.py.gz',True);keep(run/'stage/console.elf','tcg/console.elf.gz',True)
 if boot_receipt:
  p=SCRATCH/'u83-bootloader-comparison.json';p.write_text(json.dumps(boot_receipt,indent=2)+'\n');keep(p,'findings/bootloader-comparison.json');keep(SCRATCH/'u82-native-tcg'/boot,'findings/bootloader-u82.efi.gz',True);keep(run/boot,'findings/bootloader-u83.efi.gz',True)
 expected_names=['process-inspector.png','watching-live.png','process-differences.png','watching-alert.png','process-history.png','diagnostic-preview.png','diagnostic-note.png','original-note.png'];captures=[r for r in session['commands']if 'screenshot'in r];assert[r['screenshot']for r in captures]==expected_names
 review=read(SCRATCH/'u83-image-review.json');assert{r['name']for r in review['images']}==set(expected_names);masks=0
 for r in captures:
  p=run/r['screenshot'];assert sha(p.read_bytes())==r['sha256'];assert any(v['name']==p.name and v['sha256']==r['sha256']and v['inspection']=='direct original PNG'for v in review['images']);frame=Image.open(p).convert('RGB');assert frame.size==(800,600)
  for mask in r['suite_glyphs_verified']:native.portal.u57.verify_text(frame,mask['font'],mask['x'],mask['y'],mask['text'],tuple(mask['ink']),tuple(mask['background']));masks+=1
  x,y=r['pointer_position'];palette=r['palette'];assert r['actual_pointer_pixels_verified'];pointer=native.portal.u57.u56
  assert all(frame.getpixel((x+dx,y+dy))==tuple(palette['paper']if pointer.FACE[dy]&(1<<dx)else palette['ink'])for dy in range(min(20,600-y))for dx in range(min(14,800-x))if pointer.OUTLINE[dy]&(1<<dx));keep(p,'tcg/'+p.name)
 assert masks==27;attempts=[]
 for p in sorted(run.glob('*.png')):
  if p.name not in expected_names:
   attempted=next(r for r in session['commands']if r.get('overlay_snapshot_attempt')==p.name);assert attempted['sha256']==sha(p.read_bytes())and attempted['reason']=='provider between overlay erase and redraw';keep(p,'findings/native-snapshot-attempts/'+p.name);attempts.append(p.name)
 for source,target,compress in [('u83-full.log','host/gui.log.gz',True),('u83-full/source-sha256.json','host/gui-sources.json',False),('u83-gui-receipt.json','host/gui-receipt.json',False),('u83-full/graphics.rs','host/graphics-driver.rs.gz',True),('u83-source.log','checks/source.log.gz',True),('u83-source-command.json','checks/source-command.json',False),('u83-format.log','checks/format.log',False),('u83-format-receipt.json','checks/format-receipt.json',False),('u83-source-archive.json','checks/previous-binary-archive.json',False),('u83-image-review.json','checks/image-review.json',False),('u83-generated-archives/manifest.json','checks/generated-archives.json',False)]:keep(SCRATCH/source,target,compress)
 recovery=read(SCRATCH/'u83-cache-recovery/manifest.json');assert len(recovery['files'])==7 and all(r['restored'] and sha(Path(r['path']).read_bytes())==r['sha256']for r in recovery['files']);keep(SCRATCH/'u83-cache-recovery/manifest.json','checks/restored-cache.json')
 commands=[{k:c[k]for k in ['name','argv','cwd','env']}for c in read(ROOT/'kernel/logs/u82/checks/commands.json')];assert len(commands)==6;commands[0]['argv'][0]=compiled['binary'];p=SCRATCH/'u83-commands.json';p.write_text(json.dumps(commands,indent=2)+'\n');keep(p,'checks/commands.json')
 report=dict(lane='U83',verdict='PASS',base=BASE,native_head=session['head'],native_verdict='PASS',native_sources=len(image['source_sha256']),host={'passed':679,'failed':0,'source_pins':len(pins)},source={'compiled':16217,'selected_passed':696,'failed':0,'inherited_exclusions':43,'full_suite_executed':False},console={'load_pages':image['console_load_pages'],'main_stack_pages':4,'ddenv_pages':1,'demand':image['console_demand'],'reserve':140,'margin':140-image['console_demand']},partial_native_reports=len(partial),partial_native_modes=sorted(contexts),changed_image_members=changed,bootloader_comparison=boot_receipt,staged_elf_members=25,local_stack_reservations=len(budget['frames']),canonical_pngs=expected_names,retained_snapshot_attempts=attempts,independently_rechecked_text_masks=masks,independently_rechecked_pointer_masks=len(captures),native_processes={k:completed[k]for k in ['owned_background_pid','owned_job','inspector_live_identity','pinned_reference','killed_only_owned_test_job','observed_transition','watch_alert','journal_transition','paged_sealed_report','exported_new_note','original_note_preserved','acknowledged_owned_child']},disk_mutation='Only the established P27 startup sector. All new user state stays in session/RAM; no cross-boot persistence.',native_limits='TCG only, light theme. UI is read-only, using manual complete PM LIST snapshots. Test lifecycle uses only its own shell-launched background child. No CPU/memory utilization metrics. Host tests cover both themes, malformed/old/ambiguous observations, absent PIDs, identity/revision exhaustion, eviction, overflow, stale reports and full notebooks. Selected local frames are not a whole-call-chain stack proof.',final_gates='Required at clean delivery HEAD by verify-delivery.py; exact HEAD/exits outside the repository.',protected_paths=protected,collector_sha256=sha(Path(__file__).read_bytes()),artifacts=artifacts)
 assert report['console']['demand']<=140
 OUT.mkdir(parents=True,exist_ok=True);(OUT/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print('U83 evidence PASS:',len(artifacts),'artifacts;',masks,'text masks;',len(captures),'original PNGs')
if __name__=='__main__':main()
