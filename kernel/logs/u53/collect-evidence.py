from pathlib import Path
from datetime import datetime,UTC
import importlib.util,json,base64,hashlib,subprocess,re
ROOT=Path('/workspace/veridian-os');SC=Path('/workspace/scratch');DEST=ROOT/'kernel/logs/u53'
spec=importlib.util.spec_from_file_location('retain_u53',DEST/'retain-evidence.py');retain=importlib.util.module_from_spec(spec);spec.loader.exec_module(retain)
records=[]
for source,target,normalize in [
 ('u53-host-final.log','host/behavior.log',True),('u53-host-final/source-sha256.json','host/source-sha256.json',False),
 ('u53-carried-process.log','host/carried-process.log',True),('u53-carried-process/source-sha256.json','host/carried-process-source-sha256.json',False),
 ('u53-carried-launch.log','host/carried-launch.log',True),('u53-carried-launch/source-sha256.json','host/carried-launch-source-sha256.json',False),
 ('u53-regression-initial.log','host/regression-initial.log',True),('u53-regression-initial-command.json','host/regression-initial-command.json',False),
 ('u53-regression-final.log','host/regression-final.log',True),('u53-regression-command.json','host/regression-command.json',False),
 ('u53-source-comparison.json','host/source-comparison.json',False),('u53-source-comparison.log','host/source-comparison.log',True),
 ('u53-inherited-current.log','host/inherited-current.log',True),('u53-inherited-baseline.log','host/inherited-baseline.log',True),
 ('u53-base-export.json','host/base-export.json',False),('u53-compare-sources.py','host/compare-sources.py',False),
 ('u53-census.json','host/census.json',False),('u53-observer-carried.log','host/carried-outcomes.log',True),('u53-pacing-carried.log','host/carried-pacing.log',True),
 ('u53-checks/cargo-1.log','cargo-default.log',True),('u53-checks/cargo-2.log','cargo-featured.log',True),('u53-checks/build-results.json','build-results.json',False),
 ('u53-toolversions.json','toolversions.json',False),('u53-abi-bake.log','abi-amend.log',True),('u53-abi-content.log','abi-content.log',True),
 ('u53-format-check.log','format-check.log',True),('u53-manifest.log','manifest.log',True),('u53-protected-checks.json','protected-checks.json',False),
 ('u53-cache-cleanup.json','cache-cleanup.json',False)]:
 records.append(retain.retain(SC/source,target,normalize))
for folder,label in [('probe-tcg','framebuffer-map-refusal'),('mapped-tcg','first-mapped-prototype'),('clean-interface-tcg','clean-interface'),('final-tcg','extended-input-before-final-format'),('delivery-tcg','final')]:
 source=SC/('u53-'+folder);rel='tcg/'+('final'if label=='final'else'trials/'+label)
 for name in ['session.json','image.json','serial.raw.log','qemu.stderr.log','build.log']:
  p=source/name
  if p.exists():records.append(retain.retain(p,rel+('/serial.log'if name=='serial.raw.log'else'/'+name),name.endswith('.log')))
 driver=SC/('u53-'+folder+'.log')
 if driver.exists():records.append(retain.retain(driver,rel+'/driver.log',True))
 for png in sorted(source.glob('desktop-*.png')):records.append(retain.retain(png,rel+'/'+png.name,False))
 raw=(source/'serial.raw.log').read_bytes();encoded=base64.b64encode(raw)+b'\n';p=DEST/rel/'serial.b64';p.write_bytes(encoded);assert base64.b64decode(encoded)==raw
 records.append({'raw_path':str(source/'serial.raw.log'),'saved_path':str(p.relative_to(ROOT)),'normalization':'base64 exact UART; trailing LF','raw':retain.stats(raw),'saved':retain.stats(encoded)})
c1=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip();session=json.loads((SC/'u53-delivery-tcg/session.json').read_text());image=json.loads((SC/'u53-delivery-tcg/image.json').read_text());assert session['verdict']=='PASS'
for label,d in [('native',image['source_sha256']),('graphics',json.loads((SC/'u53-host-final/source-sha256.json').read_text())),('process',json.loads((SC/'u53-carried-process/source-sha256.json').read_text())),('launch',json.loads((SC/'u53-carried-launch/source-sha256.json').read_text()))]:
 for f,h in d.items():assert hashlib.sha256(subprocess.check_output(['git','show',c1+':'+f],cwd=ROOT)).hexdigest()==h,(label,f)
for path,count in [('u53-host-final.log',33),('u53-carried-process.log',71),('u53-carried-launch.log',113),('u53-regression-final.log',631)]:assert f'{count} passed; 0 failed'in(SC/path).read_text()
comparison=json.loads((SC/'u53-source-comparison.json').read_text());assert len(comparison['cases'])==43 and all(c['current']==c['baseline']=='FAIL'for c in comparison['cases'])
abi=(SC/'u53-abi-content.log').read_text();assert 'all 105 manifest-touching transition(s)'in abi and 'PASS: frozen surface identical'in abi
captures=[r for r in session['commands']if'screenshot'in r];assert len(captures)==5
for r in captures:assert hashlib.sha256((SC/'u53-delivery-tcg'/r['screenshot']).read_bytes()).hexdigest()==r['sha256']
children=re.findall(r'wait pid=(\d+) exited code=', '\n'.join(r.get('response','')for r in session['commands']));assert len(set(children))==4
validation={'timestamp':datetime.now(UTC).isoformat(),'implementation_commit':c1,'base':'f92a258d7c58faa7631868fa1c7ea8bbf850c3f3','integration_base':'c1c46da607a1bdfb5a3d015860be15412c201089',
 'host':{'graphics_passed':33,'carried_process_passed':71,'carried_launch_passed':113,'actual_production_bodies':True,'capability_register_page_inputs_are_H_hooks':True,'native_IO_IRQ_claim_from_host':False},
 'regressions':{'passed':631,'failed':0,'own_pins':6,'initial_passed':630,'initial_failed':1,'inherited_exclusions':43,'same_final_binary_source_comparison_at_both_roots':True,'independently_compiled_baseline_crate':False,'full_suite_green_claim':False,'new_production_case_excluded':False,'reaimed_census_source_files':5,'oom_kill_increase':False},
 'abi':{'decision':'ADR-0023','additive_rows':14,'new_markers':2,'full_provenance_transitions':105,'old_frozen_declarations_changed':False,'full_guard':'PASS'},
 'builds':json.loads((SC/'u53-checks/build-results.json').read_text()),
 'native_tcg':{'verdict':'PASS','head':session['head'],'dirty':session['dirty'],'commands':9,'native_children':4,'captures':captures,'native_PS2_input':'QMP input-send-event, not guest-memory or UART substitution','actual_pixel_glyph_readback':True,'native_read_exit_codes':[0,0,0,7],'serial_retained':True,'keyboard_editing_and_shortcuts':True,'qemu_argv':session['qemu_argv'],'source_sha256':image['source_sha256'],'staged_sha256':image['sha256'],'staging':{k:v for k,v in image.items()if'demand'in k or'band'in k or k in ['delegated_pack','programs','tar_entries']},'backend':'Bochs DISPI800x600x32','terminal_cells':[92,25],'mouse_window_manager_unicode_hardware_KVM_or_inference_claim':False},
 'remaining_limits':{'keyboard':'US ASCII Set1','supported_video_backend':'named Bochs/QEMU backend only','concurrent_bands':4,'pm_rows':20,'shell_jobs':8,'bootstrap_untyped_allocation':'finite, existing U52 frontier remains','assistant_present':False,'block_filesystem':'read-only','persistence_or_unlimited_launch_claim':False},
 'trials':{'framebuffer_map_refusal':'BOUND; RAM-only map corrected to existing IoMem VSpace API','intermediate_PASS_runs':'draft source/image inputs, not final delivery inputs'},
 'inherited_diagnostic':{'message':'unowned declared-window retype minted a cap!','U52_final_exact_line_present':True,'U53_early_probe_exact_line_present':True,'final_delivery_exact_line_present':False,'ownership_refusal_test_credit':False,'kernel_cap_gate_modified':False},
 'protected':json.loads((SC/'u53-protected-checks.json').read_text()),'curation_tool_sha256':hashlib.sha256((DEST/'retain-evidence.py').read_bytes()).hexdigest(),'receipts':records}
(DEST/'validation.json').write_text(json.dumps(validation,indent=2)+'\n');print('retained',len(records),'artifacts;33/71/113/631 host PASS;9 native commands/4 children/5 real VGA captures')
