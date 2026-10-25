#!/usr/bin/env python3
"""View organisation local stack controls; inherited bounds remain unchanged."""
import importlib,json,sys
from pathlib import Path
m=importlib.import_module('check-u83-stack').m
m.LIMITS.update({'console::arrangement_suite::activate':384,'console::arrangement_suite::prepare':768,
 'console::arrangement_suite::apply':768,'console::arrangement_suite::handle':512,
 'console::arrangement_suite::action':128,'console::arrangement_view::paint':768,
 'console::arrangement_suite::import':640,'console::arrangement_suite::export':192,
 'console::arrangement_suite::travel':512,
 '<console::arrangement_history::History>::apply':768})
FRAGMENTS=[['console::arrangement_suite::action','console::arrangement_suite::prepare','<console::view_arrangement::Map>::finish'],
 ['console::arrangement_suite::action','console::arrangement_suite::prepare','<console::arrangement_history::History>::plan'],
 ['console::arrangement_suite::action','console::arrangement_suite::import','<console::view_arrangement::Map>::finish'],
 ['console::arrangement_suite::action','console::arrangement_suite::travel','<console::arrangement_history::History>::travel','<console::arrangement_history::History>::plan'],
 ['console::arrangement_suite::action','console::arrangement_suite::apply','<console::arrangement_history::History>::apply']]
m.LIMITS.update({'<console::view_arrangement::Map>::finish':192,'<console::arrangement_history::History>::plan':192,'<console::arrangement_history::History>::travel':256})
prior_validate=m.validate
def validate(frames):
    result=prior_validate(frames)
    for chain in FRAGMENTS:
        total=sum(frames[name]for name in chain)
        if total>1024:raise ValueError(f'U84 selected call fragment {chain}: {total}>1024; excludes register saves and callers')
    return result
m.validate=validate
if __name__=='__main__':
    m.main()
    p=Path(sys.argv[sys.argv.index('--output')+1]);r=json.loads(p.read_text());r['selected_call_fragments']=[{'functions':chain,'reservation':sum(r['frames'][name]['reservation']for name in chain),'bound':1024}for chain in FRAGMENTS];r['fragment_scope']='Selected nested local reservations only; register saves, return addresses and other callers excluded. Native run still required.';p.write_text(json.dumps(r,indent=2)+'\n')
