#!/usr/bin/env python3
"""Final native size-sort identity, removal and original-content postcondition gate."""
import hashlib
import importlib
import json
from pathlib import Path
u=importlib.import_module('run-u60-tcg')
ROOT=Path(__file__).resolve().parents[1]
SOURCE='tools/run-u60-removal-tcg.py'
def build(args,run):
    u.build(args,run)
    path=run/'image.json';data=json.loads(path.read_text())
    data['source_sha256'][SOURCE]=hashlib.sha256((ROOT/SOURCE).read_bytes()).hexdigest()
    data['scenario']='size-sort-removal-postcondition'
    path.write_text(json.dumps(data,indent=2)+'\n')
def validate(data,run):
    u.validate(data,run)
    if SOURCE not in data['source_sha256'] or data.get('scenario')!='size-sort-removal-postcondition':
        raise ValueError('removal runner source and scope required')
def exercise(session,records):
    session.expect(b'[CONSOLE] desktop composed strips=25',0,180)
    run=Path(session.log.name).parent;qmp=u.u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36]
    literal=u.u55.u54.u53.u50.raw_literal
    checked=lambda command,expected,code=0:u.u55.u54.u53.u51.checked_command(session,records,command,expected,code)
    def move(x,y):
        while position!=[x,y]:
            dx,dy=max(-80,min(80,x-position[0])),max(-80,min(80,y-position[1]));start=len(session.data)
            qmp.request('input-send-event',{'events':[{'type':'rel','data':{'axis':'x','value':dx}},{'type':'rel','data':{'axis':'y','value':dy}}]})
            position[0]+=dx;position[1]+=dy
            session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(),start,30)
    def click(x,y):
        move(x,y);start=len(session.data)
        for down in [True,False]:qmp.request('input-send-event',{'events':[{'type':'btn','data':{'down':down,'button':'left'}}]})
        return start
    def tap(key):
        start=len(session.data);qmp.tap(key);return start
    def capture(name,labels):
        move(780,420);p=u.u57.u56.LIGHT
        u.u57.capture(qmp,run,records,name,position,[(x,y,t,p['paper'],p['ink']) for x,y,t in labels],p)
    try:
        checked('run genfile tmp:u60-note.txt 34 Keep-Original',literal('genfile: created bytes=34'))
        checked('run genfile tmp:u60-copy.txt 19 Copy-Discard',literal('genfile: created bytes=19'))
        start=tap('f2');session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        start=click(100,204);session.expect(b'[FILES] visible root=tmp: entries=2 status=ready',start,120)
        start=click(100,396);session.expect(b'[FILES] view shown=2 query= sort=size',start,120)
        # Size order is note34 then copy19, opposite the SDK's name order.
        start=click(230,218);session.expect(b'[FILES] selected name=u60-copy.txt',start,120)
        start=tap('delete');session.expect(b'[DIALOG] visible kind=remove name=u60-copy.txt',start,120)
        capture('removal-current-confirmation',[(200,184,'Remover ficheiro da RAM?'),(200,254,'u60-copy.txt')])
        start=tap('ret');session.expect(b'[DOCUMENT] operation=remove name=u60-copy.txt status=ready',start,120)
        session.expect(b'[FILES] visible root=tmp: entries=1 status=ready',start,120)
        capture('removal-current-result',[(224,180,'u60-note.txt'),(192,474,'Ficheiro removido da RAM.')])
        checked('run stat tmp:u60-copy.txt',literal('stat: err not-found'),1)
        keep=('Keep-Original'*3)[:34]
        checked('run cat tmp:u60-note.txt',literal(keep))
        records.append({'removal_sort_identity_native':True,'original_bytes':34,'removed_bytes':19,'actual_size_order_changed':True,'original_contents_verified_after_removal':keep,'removed_stat_exit':1})
    finally:qmp.close()
if __name__=='__main__':
    u.base.diagnose=u.u55.u54.u53.u50.diagnose
    u.base.main(build_image=build,drive=exercise,lane='U60-removal',validate_image=validate,session_type=u.u55.u54.u53.u50.Session)
