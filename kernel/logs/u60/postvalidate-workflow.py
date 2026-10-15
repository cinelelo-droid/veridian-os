"""Recheck actual observations without changing the failed observer's verdict."""
import argparse,hashlib,importlib,json,re,sys
from pathlib import Path
ROOT=Path.cwd()
def main():
    parser=argparse.ArgumentParser();parser.add_argument('--scratch',type=Path,default=Path('/workspace/scratch'));scratch=parser.parse_args().scratch
    run=scratch/'u60-complete-workflow-tcg';session=json.loads((run/'session.json').read_text())
    assert session['verdict']=='BOUND'
    assert session['error']=='AssertionError: run stat tmp:u60-copy.txt: missing verified outcome stat: err not-found'
    sys.path.insert(0,str(ROOT/'tools'));u50=importlib.import_module('run-u50-tcg')
    last=[r for r in session['commands'] if r.get('command')=='run stat tmp:u60-copy.txt'][-1]
    assert re.search(u50.raw_literal('stat: err not-found'),last['response'])
    assert re.search(r'wait pid=\d+ exited code=1\b',last['response'])
    required=['documents-notes-light','documents-save-dialog','documents-saved-light','documents-existing-name','documents-imported-copy','documents-unsaved-confirmation','documents-imported-dark','documents-files-search-sort','documents-remove-confirmation','documents-file-removed']
    captures=[r for r in session['commands'] if 'screenshot' in r]
    assert {r['screenshot'] for r in captures}=={n+'.png' for n in required}
    for row in captures:assert hashlib.sha256((run/row['screenshot']).read_bytes()).hexdigest()==row['sha256']
    raw=(run/'serial.raw.log').read_bytes()
    for marker in [b'[DOCUMENT] operation=save name=u60-note.txt status=ready',b'[DOCUMENT] operation=save name=u60-copy.txt status=ready',b'status=exists creation=not-created',b'[DOCUMENT] operation=remove name=u60-copy.txt status=ready',b'[FILES] snapshot root=tmp: entries=1 status=ready',b'[FILES] row name=u60-note.txt bytes=34',b'query=u60 sort=size']:
        assert marker in raw,marker
    assert b'[SHELL] con_read ERR=' not in raw and b'[CONSOLE] transport refusal=' not in raw
    proof={'session_sha256':hashlib.sha256((run/'session.json').read_bytes()).hexdigest(),'original_session_verdict':'BOUND','original_observer_failure':session['error'],'scope':'Actual U60 observations through confirmed removal; error stdout independently matched with established diagnostic-aware comparator. No session verdict rewritten.','stat_not_found_postvalidated':True,'stat_exit':1,'ten_original_captures_verified':True,'remaining_original_snapshot_bytes':34,'not_executed_in_this_workflow':['final cat after removal'],'required_followup':'Final independent native removal/sort/original-content gate must PASS on the identical console ELF.'}
    (scratch/'u60-workflow-postvalidation.json').write_text(json.dumps(proof,indent=2)+'\n');print(json.dumps(proof,indent=2))
if __name__=='__main__':main()
