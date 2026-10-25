#!/usr/bin/env python3
"""Survey U84 preparation bands and prove all other loader declarations unchanged."""
import importlib,json,re,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
BASE='1ae17049e276decfcdc41912e57efb78e515df8e'
def main():
    m=importlib.import_module('check-u59-resources')
    old=subprocess.check_output(['git','show',BASE+':init/src/loader.rs'],cwd=ROOT,text=True)
    current=(ROOT/'init/src/loader.rs').read_text()
    expected=old
    for name,before,after in [('console.elf',(1200,1340),(1140,1340)),('tmpfs.elf',(1140,1199),(1440,1499))]:
        at=expected.index('elf_name: "'+name+'"');start=expected.index('stage_span: SlotSpan {',at);end=expected.index('}',start)
        chunk=expected[start:end];assert re.search(r'base:\s*'+str(before[0])+r'\b',chunk) and re.search(r'limit:\s*'+str(before[1])+r'\b',chunk)
        chunk=re.sub(r'base:\s*\d+', 'base: '+str(after[0]),chunk);chunk=re.sub(r'limit:\s*\d+','limit: '+str(after[1]),chunk);expected=expected[:start]+chunk+expected[end:]
    def normalized(s):return re.sub(r'\s+','',re.sub(r'/\*.*?\*/|//[^\n]*','',s,flags=re.S))
    assert normalized(expected)==normalized(current),'Only the declared preparation-band relocation is permitted in loader code'
    survey=m.check(current,(ROOT/'shared/src/syscall_abi.rs').read_text());assert survey['console_band']==(1140,1340) and survey['shell_band']==(1340,1440)
    assert next(d['band']for d in survey['domain_bands_checked']if d['domain']=='tmpfs.elf')==[1440,1499]
    survey.update(base=BASE,console_reserve=200,prior_console_reserve=140,tmpfs_reserve=59,child_grants_unchanged=True,all_other_loader_code_unchanged=True,scope='INIT-root preparation slots only; no new child authority, ABI, worker, or kernel changes.')
    print(json.dumps(survey,indent=2))
if __name__=='__main__':main()
