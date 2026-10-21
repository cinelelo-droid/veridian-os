#!/usr/bin/env python3
"""Collect and independently recheck exact-source U77 host/native delivery evidence."""
import gzip,hashlib,importlib,json,re,subprocess,sys
from pathlib import Path
from PIL import Image
ROOT=Path(__file__).resolve().parents[3]
SCRATCH=Path('/workspace/scratch');OUT=ROOT/'kernel/logs/u77'
sys.path.insert(0,str(ROOT/'tools'))
def sha(b):return hashlib.sha256(b).hexdigest()
def read(p):return json.loads(Path(p).read_text())
def git(*a):return subprocess.check_output(['git',*a],cwd=ROOT)
def main():
 run=SCRATCH/'u77-native-tcg';session=read(run/'session.json');image=read(run/'image.json');command=read(SCRATCH/'u77-native-command.json');native=importlib.import_module('run-u77-tcg')
 assert session['verdict']=='PASS' and command['exit']==0 and not session['dirty'] and not command['dirty']
 assert session['head']==command['head'] and session['backend']=='TCG' and session['smp']==1
 assert command['argv'][command['argv'].index('--icount')+1]=='3'
 native.validate(image,run)
 for name,digest in image['source_sha256'].items():
  assert sha((ROOT/name).read_bytes())==digest,name
  assert sha(git('show',session['head']+':'+name))==digest,name
 for name,digest in image['sha256'].items():
  if name!='d1.img':assert sha((run/name).read_bytes())==digest,name
 completed=next(r for r in session['commands'] if r.get('native_desktop_hub_complete'))
 assert completed['implementation_groups']==5
 assert completed['physical_input_batch_limit']==4 and completed['set2_bytes_upper_bound']==12 and completed['report_complete_pacing'] and completed['input_batches']
 assert all(1<=b['logical_characters']<=4 and b['set2_bytes_upper_bound']==3*(b['logical_characters']+b['shifted_characters'])<=12 for b in completed['input_batches'])
 baseline=read(ROOT/'kernel/logs/u76/tcg/image.json')
 changed=[n for n in image['sha256']if baseline['sha256'].get(n)!=image['sha256'][n]]
 assert set(changed)=={'stage/console.elf','esp/EFI/veridian/initramfs.tar'},changed
 assert len([n for n in image['sha256']if n.startswith('stage/') and n.endswith('.elf')])==25
 builder=importlib.import_module('build_d1_disk')
 before=builder.build_image(extras=[('runtime.elf',(run/'stage/user-bye.elf').read_bytes()),('binary.bin',(run/'binary.bin').read_bytes())]);after=(run/'d1.img').read_bytes()
 assert sha(before)==image['sha256']['d1.img']
 offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512
 expected=bytearray(range(256))*2;expected[:22]=b'VERIDIAN-P27-SVC-WRITE'
 assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:] and after[offset:offset+512]==expected
 budget=read(run/'hub-stack-budget.json');assert budget['verdict']=='PASS' and budget['elf_sha256']==image['sha256']['stage/console.elf']
 importlib.import_module('check-u77-stack').m.validate({n:r['reservation']for n,r in budget['frames'].items()})
 pins=read(SCRATCH/'u77-gui-delivery/source-sha256.json')
 for name,digest in pins.items():assert sha((ROOT/name).read_bytes())==digest,name
 assert re.search(r'test result: ok\. 515 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;', (SCRATCH/'u77-gui-delivery.log').read_text())
 compiled=read(SCRATCH/'u77-source-command.json')
 assert compiled['exit']==0 and compiled['fresh_compilation'] and not compiled['dirty'] and compiled['compiled_test_cases']==16217
 assert sha(Path(compiled['binary']).read_bytes())==compiled['binary_sha256']
 assert sha((ROOT/'kernel/tests/r01a-host/src/lib.rs').read_bytes())==compiled['registry_sha256']
 assert not git('diff',compiled['head'],'--','kernel/tests/r01a-host/src')
 assert compiled['inherited_exclusions']==read(ROOT/'kernel/logs/u76/checks/source-command.json')['inherited_exclusions']
 assert len(compiled['inherited_exclusions'])==43 and re.search(r'test result: ok\. 696 passed; 0 failed;', (SCRATCH/'u77-source.log').read_text())
 protected=read(ROOT/'kernel/logs/u76/validation.json')['protected_paths']
 base='a8fa068ae8d54d523ffa09f27ada7d8364c013c6'
 assert not git('diff',base,'--',*protected)
 serial=(run/'serial.raw.log').read_text(errors='replace')
 partial=[];partial_contexts=set()
 for block in serial.split('[RENDER]')[1:]:
  block=block.split('[DESKTOP] report complete',1)[0]
  match=re.match(r' strips=(\d+) pixels=(\d+) full=0',block)
  context=re.search(r'\[WORKBENCH\] mode=(\d+)',block)
  if match and context and int(match[2])>0:
   partial.append(tuple(map(int,match.groups())));partial_contexts.add(int(context[1]))
 assert partial and all(pixels<480000 for _,pixels in partial) and {0,7,42}.issubset(partial_contexts)
 artifacts={}
 def keep(source,name,compressed=False):
  source=Path(source);raw=source.read_bytes();data=gzip.compress(raw,compresslevel=9,mtime=0)if compressed else raw;target=OUT/name;target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(data)
  artifacts[str(target.relative_to(ROOT))]=dict(bytes=len(data),sha256=sha(data),source=str(source),source_bytes=len(raw),source_sha256=sha(raw),gzip=compressed)
 for name in ['session.json','image.json','resource-survey.json','stack-budget.json','creative-stack-budget.json','workflow-stack-budget.json','hub-stack-budget.json']:
  keep(run/name,'tcg/'+name)
 for name in ['serial.raw.log','build.log','qemu.stderr.log']:keep(run/name,'tcg/'+name+'.gz',True)
 keep(SCRATCH/'u77-native.log','tcg/runner.log.gz',True);keep(SCRATCH/'u77-native-command.json','tcg/command.json')
 keep(ROOT/'tools/run-u77-tcg.py','tcg/observer.py.gz',True);keep(run/'stage/console.elf','tcg/console.elf.gz',True);keep(SCRATCH/'u77-qemu-version.log','tcg/qemu-version.log')
 expected_names=['document-manager.png','contextual-help.png','protected-duplicate.png','confirmed-note-close.png','favorite-command.png','recent-command.png','pinned-clipboard.png','confirmed-clip-delete.png']
 captures=[r for r in session['commands'] if 'screenshot'in r];assert [r['screenshot']for r in captures]==expected_names
 review=read(SCRATCH/'u77-image-review.json');assert {r['name']for r in review['images']}==set(expected_names)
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
 assert masks==17
 attempts=[]
 for p in sorted(run.glob('*.png')):
  if p.name not in expected_names:
   attempted=next(r for r in session['commands'] if r.get('overlay_snapshot_attempt')==p.name)
   assert attempted['sha256']==sha(p.read_bytes()) and attempted['reason']=='provider between overlay erase and redraw'
   keep(p,'findings/native-snapshot-attempts/'+p.name);attempts.append(p.name)
 keep(SCRATCH/'u77-image-review.json','checks/image-review.json');keep(SCRATCH/'u77-gui-delivery.log','host/gui.log.gz',True)
 keep(SCRATCH/'u77-gui-delivery/source-sha256.json','host/gui-sources.json');keep(SCRATCH/'u77-gui-receipt.json','host/gui-receipt.json')
 keep(SCRATCH/'u77-gui-delivery/graphics.rs','host/graphics-driver.rs.gz',True)
 keep(SCRATCH/'u77-source.log','checks/source.log.gz',True);keep(SCRATCH/'u77-source-command.json','checks/source-command.json')
 keep(SCRATCH/'u77-source-archive.json','checks/previous-binary-archive.json');keep(SCRATCH/'u77-format.log','checks/format.log');keep(SCRATCH/'u77-format-receipt.json','checks/format-receipt.json')
 keep(SCRATCH/'u77-cache-recovery.json','checks/cache-recovery.json')
 keep(SCRATCH/'u77-preview-finding.json','findings/preview-width.json')
 attempt=SCRATCH/'u77-native-bytewrap-attempt'
 for name in ['session.json','image.json']:
  keep(attempt/name,'findings/interrupted-native/'+name)
 keep(attempt/'serial.raw.log','findings/interrupted-native/serial.raw.log.gz',True)
 keep(SCRATCH/'u77-native-bytewrap-attempt.log','findings/interrupted-native/runner.log.gz',True)
 keep(SCRATCH/'u77-native-bytewrap-attempt-command.json','findings/interrupted-native/command.json')
 keep(SCRATCH/'u77-bytewrap-attempt-review.json','findings/interrupted-native/review.json')
 for p in sorted(attempt.glob('*.png')):keep(p,'findings/interrupted-native/'+p.name)
 commands=[{k:c[k]for k in ['name','argv','cwd','env']}for c in read(ROOT/'kernel/logs/u76/checks/commands.json')]
 assert len(commands)==6;commands[0]['argv'][0]=compiled['binary']
 p=SCRATCH/'u77-commands.json';p.write_text(json.dumps(commands,indent=2)+'\n');keep(p,'checks/commands.json')
 report={'lane':'U77','verdict':'PASS','base':base,'native_head':session['head'],'native_verdict':'PASS','native_sources':len(image['source_sha256']),'host':{'passed':515,'failed':0,'source_pins':len(pins)},'source':{'compiled':16217,'selected_passed':696,'failed':0,'inherited_exclusions':43,'full_suite_executed':False},'console':{'load_pages':image['console_load_pages'],'main_stack_pages':4,'ddenv_pages':1,'demand':image['console_demand'],'reserve':140,'margin':140-image['console_demand']},'corrected_development_finding':'Measured-glyph wrapping replaces fixed-byte preview rows; interrupted development run retained as BOUND.','partial_native_reports':len(partial),'changed_image_members':changed,'staged_elf_members':25,'local_stack_reservations':len(budget['frames']),'canonical_pngs':expected_names,'retained_snapshot_attempts':attempts,'independently_rechecked_text_masks':masks,'independently_rechecked_pointer_masks':len(captures),'disk_mutation':'Only the established P27 startup service-write sector; generated text saved in tmpfs/RAM, no cross-boot persistence.','final_gates':'Required at clean delivery HEAD by verify-delivery.py; exact-head receipt outside the repository.','protected_paths':protected,'collector_sha256':sha(Path(__file__).read_bytes()),'artifacts':artifacts}
 OUT.mkdir(parents=True,exist_ok=True);(OUT/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print('U77 evidence PASS:',len(artifacts),'artifacts;',masks,'text masks;',len(captures),'original PNGs')
if __name__=='__main__':main()
