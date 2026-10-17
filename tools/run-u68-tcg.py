#!/usr/bin/env python3
"""Native retained-history search, editor line tools, full checksum and accessibility."""
import hashlib
import importlib
import json
from pathlib import Path
import subprocess
from PIL import Image
u=importlib.import_module('run-u67-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=importlib.import_module('u62_prompt_observer')
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/terminal_search.rs','console/src/text_navigation.rs','console/src/file_inspect.rs','console/src/accessibility.rs','tools/run-u68-tcg.py']))
def build(args,run):
    u.build(args,run);path=run/'image.json';data=json.loads(path.read_text());data.update(lane='U68',scenario='native-desktop-toolkit')
    data['source_sha256'].update({p:hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data,run);path.write_text(json.dumps(data,indent=2)+'\n')
def validate(data,run):
    if data.get('lane')!='U68' or data.get('scenario')!='native-desktop-toolkit' or not set(SOURCES).issubset(data.get('source_sha256',{})):
        raise ValueError('U68 requires all four production implementations and its actual observer')
    u.validate(dict(data,lane='U67',scenario='native-productivity-suite'),run)
def exercise(session,records):
    session.expect(b'[CONSOLE] desktop composed strips=25',0,180)
    run=Path(session.log.name).parent;qmp=u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36]
    palette=dict(u57.u56.LIGHT,muted=(121,120,137))
    def tap(key,modifiers=()):
        start=len(session.data)
        for modifier in modifiers:qmp.key(modifier,True)
        qmp.tap(key)
        for modifier in reversed(modifiers):qmp.key(modifier,False)
        return start
    def move(x,y):
        while position!=[x,y]:
            dx,dy=max(-80,min(80,x-position[0])),max(-80,min(80,y-position[1]));start=len(session.data)
            qmp.request('input-send-event',{'events':[{'type':'rel','data':{'axis':'x','value':dx}},{'type':'rel','data':{'axis':'y','value':dy}}]})
            position[0]+=dx;position[1]+=dy;session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(),start,30)
    def click(x,y):
        move(x,y);start=len(session.data)
        for down in (True,False):qmp.request('input-send-event',{'events':[{'type':'btn','data':{'down':down,'button':'left'}}]})
        return start
    def note(start,length,cursor,dirty=True):session.expect(f'[NOTES] visible bytes={length} cursor={cursor} dirty={"yes" if dirty else "no"}'.encode(),start,120)
    def field(value,marker):
        for offset in range(0,len(value),4):
            start=len(session.data)
            for char in value[offset:offset+4]:
                shifted=char.isupper() or char in u55.u54.u53.SHIFT
                key=u55.u54.u53.SHIFT.get(char,u55.u54.u53.PLAIN.get(char,char.lower()))
                if shifted:qmp.key('shift',True)
                qmp.tap(key)
                if shifted:qmp.key('shift',False)
            session.expect(marker(offset+len(value[offset:offset+4])),start,120)
    def capture(name,labels=(),texts=(),caret=None):
        move(779,420);move(780,420);u57.capture(qmp,run,records,name,position,labels,palette)
        frame=Image.open(run/(name+'.png')).convert('RGB');verified=[]
        for font,x,y,text,ink,bg in texts:
            u57.verify_text(frame,font,x,y,text,ink,bg);verified.append({'font':font,'x':x,'y':y,'text':text,'ink':ink,'background':bg})
        records[-1]['toolkit_glyphs_verified']=verified
        records[-1]['palette']=palette
        if caret:
            x,y,width,height,colour=caret
            assert all(frame.getpixel((xx,yy))==colour for yy in range(y,y+height) for xx in range(x,x+width))
            records[-1]['strong_caret_pixels']={'x':x,'y':y,'width':width,'height':height,'colour':colour}
    checked=lambda command,expected:u55.u54.u53.u51.checked_command(session,records,command,expected)
    try:
        start=tap('l',('ctrl',));session.expect(b'[CONSOLE] rx drained n=1',start,120)
        checked('seq 1 28',[r'\n1\n2\n',r'\n27\n28\n'])
        u55.type_text(qmp,session,'echo kept-')
        start=tap('f',('ctrl',));session.expect(b'[TERMSEARCH] open=1 matches=0',start,120)
        field('seq',lambda n:('query='+'seq'[:n]+' status=ready').encode())
        session.expect(b'[TERMSEARCH] open=1 matches=1 row=0 col=10 query=seq status=ready',start,120)
        glyphs=u55.u54.glyphs('ui-sans',palette['paper'],palette['cursor'])
        search_x=160+(80-sum(glyphs[b][0] for b in b'Procurar'))//2
        capture('terminal-retained-search',[(search_x,70,'Procurar',palette['cursor'],palette['paper'])],[('terminal-mono',112,100,'seq',palette['paper'],palette['cursor']),('terminal-mono',32,116,'1',palette['ink'],palette['paper'])])
        start=tap('esc');session.expect(b'[TERMSEARCH] open=0',start,120)
        start=len(session.data);u55.type_text(qmp,session,'ok\n');at=session.expect(b'[SHELL] cmd=echo',start,120);at=session.expect(b'kept-ok',at,120);session.expect(b'veridian> ',at+7,120)
        records.append({'shell_draft_preserved':'echo kept-ok','search_query_excluded_from_shell':True})
        start=tap('f7');note(start,0,0,False)
        field('one two',lambda n:f'[NOTES] visible bytes={n} cursor={n} dirty=yes'.encode())
        start=tap('left',('ctrl',));note(start,7,4)
        start=tap('left',('ctrl','shift'));note(start,7,0);session.expect(b'[EDITOR] selected=4',start,120)
        start=tap('home',('ctrl',));note(start,7,0)
        start=tap('d',('ctrl',));note(start,15,8)
        capture('notes-logical-line-tools',[(56,150,'Sem nome',palette['paper'])],[('terminal-mono',64,212,'one two',palette['ink'],palette['paper'])])
        start=tap('k',('ctrl',));note(start,7,7)
        start=tap('z',('ctrl',));note(start,15,8)
        start=tap('z',('ctrl',));note(start,7,0)
        start=tap('y',('ctrl',));note(start,15,8)
        start=tap('f2');session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        start=click(230,304);session.expect(b'[FILES] selected name=runtime.elf',start,120)
        reference=subprocess.check_output(['cksum',str(run/'stage/user-bye.elf')],text=True).split()[:2]
        marker=f'[PROPERTIES] name=runtime.elf bytes={reference[1]} crc={reference[0]} status=ready'.encode()
        start=tap('p',('ctrl',));session.expect(marker,start,120)
        capture('files-complete-properties',[(208,152,'Propriedades do ficheiro',palette['paper']),(392,344,reference[0],palette['paper'])])
        start=tap('f6');session.expect(b'[SESSION] visible=6',start,120)
        start=click(110,222);session.expect(b'[A11Y] contrast=0 caret=0 status=ready',start,120)
        start=tap('c');session.expect(b'[A11Y] contrast=1 caret=0 status=ready',start,120)
        start=tap('b');session.expect(b'[A11Y] contrast=1 caret=1 status=ready',start,120)
        palette=dict(ink=(0,0,0),paper=(255,255,255),cursor=(22,57,185),menu=(240,240,240),muted=(51,51,51))
        capture('preferences-accessible-light',[(232,124,'Uma interface mais legivel',palette['paper'])])
        start=tap('f7');note(start,15,8)
        start=tap('f5');session.expect(b'[CONSOLE] desktop theme=Escuro',start,120);session.expect(b'[A11Y] contrast=1 caret=1 status=ready',start,120)
        palette=dict(ink=(255,255,255),paper=(0,0,0),cursor=(255,215,0),menu=(24,24,24),muted=(221,221,221))
        capture('notes-accessible-dark',[(56,150,'Sem nome',palette['paper'])],[('terminal-mono',64,212,'one two',palette['ink'],palette['paper'])],(64,228,4,14,palette['cursor']))
        start=tap('f4');session.expect(b'[SESSION] visible=4',start,120)
        checked('echo Four-features-ok',[r'\nFour-features-ok\n'])
        records.append({'native_toolkit_complete':True,'implementations':4,'file_checksum':{'name':'runtime.elf','crc':int(reference[0]),'bytes':int(reference[1])},'input_pacing':'at most four logical UI characters; U66 burst finding remains open'})
    finally:qmp.close()
if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U68',description=__doc__,validate_image=validate,session_type=prompt.Session)
