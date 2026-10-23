#!/usr/bin/env python3
"""Verify retained source/image evidence and re-derive six gates at clean U81 HEAD."""
import datetime,gzip,hashlib,json,os,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[3];OUT=ROOT/'kernel/logs/u81';SCRATCH=Path('/workspace/scratch')
def digest(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def git(*args):return subprocess.check_output(['git',*args],cwd=ROOT)
def read(p):return json.loads(Path(p).read_text())
def now():return datetime.datetime.now(datetime.timezone.utc).isoformat()
def main():
 assert not git('status','--porcelain'),'delivery requires a clean tree'
 head=git('rev-parse','HEAD').decode().strip();data=read(OUT/'validation.json');assert data['verdict']=='PASS' and data['native_verdict']=='PASS'
 assert digest(OUT/'collect-evidence.py')==data['collector_sha256']
 for name,r in data['artifacts'].items():
  p=ROOT/name;assert p.stat().st_size==r['bytes'] and digest(p)==r['sha256'],name
  b=gzip.decompress(p.read_bytes())if r['gzip']else p.read_bytes();assert len(b)==r['source_bytes'] and hashlib.sha256(b).hexdigest()==r['source_sha256']
 native=read(OUT/'tcg/image.json');session=read(OUT/'tcg/session.json');assert session['verdict']=='PASS' and not session['dirty'] and session['head']==data['native_head']
 for name,sha in native['source_sha256'].items():
  assert digest(ROOT/name)==sha,name
  assert hashlib.sha256(git('show',session['head']+':'+name)).hexdigest()==sha,name
 for name,sha in read(OUT/'host/gui-sources.json').items():assert digest(ROOT/name)==sha,name
 compiled=read(OUT/'checks/source-command.json');assert compiled['exit']==0 and compiled['fresh_compilation'] and digest(compiled['binary'])==compiled['binary_sha256']
 assert digest(ROOT/'kernel/tests/r01a-host/src/lib.rs')==compiled['registry_sha256']
 assert not git('diff',compiled['head'],'--','kernel/tests/r01a-host/src')
 assert not git('diff',data['base'],'--',*data['protected_paths'])
 report={'head':head,'started':now(),'checks':[]};commands=read(OUT/'checks/commands.json');assert len(commands)==6
 for c in commands:
  item=dict(c,head=head,started=now())
  with (SCRATCH/f"u81-prepush-{c['name']}.log").open('w')as f:r=subprocess.run(c['argv'],cwd=c['cwd'],env=dict(os.environ,**c['env']),stdout=f,stderr=subprocess.STDOUT)
  item.update(exit=r.returncode,finished=now());report['checks'].append(item);(SCRATCH/'u81-prepush-receipt.json').write_text(json.dumps(report,indent=2)+'\n');assert r.returncode==0,c['name']
 assert not git('status','--porcelain')
 report.update(verdict='PASS',artifact_count=len(data['artifacts']),native_sources_verified=len(native['source_sha256']),finished=now());(SCRATCH/'u81-prepush-receipt.json').write_text(json.dumps(report,indent=2)+'\n')
 print(f"U81 delivery {head}: PASS; {len(data['artifacts'])} artifacts and six gates")
if __name__=='__main__':main()
