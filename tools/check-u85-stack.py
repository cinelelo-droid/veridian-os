#!/usr/bin/env python3
"""File discovery local reservations and selected fragments; inherited bounds unchanged."""
import importlib,json,sys
from pathlib import Path
u=importlib.import_module('check-u84-stack');m=u.m
m.LIMITS.update({'console::graphics::accept_files':1152,
 'console::graphics::take_file_completion':1152,'console::graphics::compose_step':512,
 '<console::workspace::Workspace>::preview_complete':64,'<console::files::Browser>::complete_preview':1152,
 '<console::file_index::Index>::observe':384,'<console::file_index::Index>::at':256,
 '<console::file_index::Index>::delta':192,'console::file_index::totals':192,
 'console::file_discovery::activate':128,'console::file_discovery::accept':128,
 'console::file_discovery::handle':192,'console::file_discovery::action':128,
 'console::file_discovery::open':192,'console::file_discovery::save_search':128,
 'console::file_discovery::load_search':128,'console::file_discovery::use_search':128,
 'console::file_discovery::plan':128,'console::file_discovery::export':128,
 'console::file_discovery_view::paint':384,'console::file_discovery_view::summary':256,
 'console::file_inventory::prepare':128,'console::file_inventory::emit':256,
 '<console::saved_file_search::Library>::save':256})
FRAGMENTS=[(['console::file_discovery::action','console::file_discovery::save_search','<console::saved_file_search::Library>::save'],512),
 (['console::file_discovery::action','console::file_discovery::plan','console::file_inventory::prepare','console::file_inventory::emit','console::file_index::totals','<console::file_index::Index>::at'],1024),
 (['console::graphics::accept_files','console::file_discovery::accept','<console::file_index::Index>::observe'],1536),
 (['console::file_discovery_view::paint','console::file_discovery_view::summary','console::file_index::totals','<console::file_index::Index>::at'],1024),
 (['console::graphics::compose_step','console::graphics::accept_files','console::graphics::take_file_completion'],2816),
 (['console::graphics::compose_step','console::graphics::accept_files','<console::workspace::Workspace>::preview_complete','<console::files::Browser>::complete_preview'],2816)]
prior=m.validate
def validate(frames):
    result=prior(frames)
    for chain,bound in FRAGMENTS:
        actual=sum(frames[n]for n in chain)
        if actual>bound:raise ValueError(f'U85 selected fragment {chain}: {actual}>{bound}')
    return result
m.validate=validate
if __name__=='__main__':
    m.main();p=Path(sys.argv[sys.argv.index('--output')+1]);r=json.loads(p.read_text());r['inherited_call_fragments']=[{'functions':c,'reservation':sum(r['frames'][n]['reservation']for n in c),'bound':1024}for c in u.FRAGMENTS];r['selected_call_fragments']=[{'functions':c,'reservation':sum(r['frames'][n]['reservation']for n in c),'bound':b}for c,b in FRAGMENTS];r['fragment_scope']='Selected local reservations only; excludes other callers, register saves and return addresses. Native run required.';p.write_text(json.dumps(r,indent=2)+'\n')
