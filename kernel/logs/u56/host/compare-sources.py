import hashlib,json,os,subprocess
from pathlib import Path
root=Path('/workspace/veridian-os');sc=Path('/workspace/scratch')
command=json.loads((sc/'u56-regression-command.json').read_text());tests=command['inherited_exclusions'];binary=Path('/workspace/scratch/map-retention-base-target/debug/build/r01a-host-invariants/a83d0ab8cadde72a/out/r01a_host_invariants-a83d0ab8cadde72a')
def sha():
 with binary.open('rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
before=sha();cases=[]
with (sc/'u56-inherited-current.log').open('w')as current,(sc/'u56-inherited-baseline.log').open('w')as baseline:
 for test in tests:
  row={'test':test}
  for label,source,log in [('current',root,current),('baseline',sc/'u56-baseline-source',baseline)]:
   argv=[str(binary),test,'--exact','--nocapture','--test-threads=1'];env=dict(os.environ,RUST_MIN_STACK='16777216',R01A_HOST_REPO_ROOT=str(source))
   p=subprocess.run(argv,cwd='/tmp',env=env,capture_output=True,text=True);out=p.stdout+p.stderr
   log.write(test+'\n'+out+'\n');row[label]='FAIL'if p.returncode else 'PASS';row[label+'_exit']=p.returncode
   assert 'R01A-HARNESS-ENV'not in out and 'No such file'not in out,(test,label,'missing source')
   assert 'running 1 test'in out,(test,label,'wrong filter')
  cases.append(row)
after=sha();assert before==after
record={'binary':str(binary),'binary_sha256_before':before,'binary_sha256_after':after,'baseline_commit':'f8547ba210b90dfba4cde099712074afc59795e0','current_root':str(root),'baseline_root':str(sc/'u56-baseline-source'),'same_compiled_binary':True,'independently_compiled_baseline_crate':False,'cases':cases}
(sc/'u56-source-comparison.json').write_text(json.dumps(record,indent=2)+'\n');assert all(c['current']==c['baseline']=='FAIL'for c in cases)
print('same-binary source comparison:',len(cases),'inherited failures reproduced at both roots')
