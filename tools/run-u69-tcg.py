#!/usr/bin/env python3
"""Five native desktop features with original QEMU pixels and shared-reader checks."""
import hashlib
import importlib
import json
from pathlib import Path
import subprocess
from PIL import Image
u=importlib.import_module('run-u68-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=importlib.import_module('u62_prompt_observer')
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+name+'.rs' for name in ['calculator','text_tools','transcript','file_places','appearance','file_read','console_log']]+['tools/run-u69-tcg.py']))
def build(args,run):
    u.build(args,run);path=run/'image.json';data=json.loads(path.read_text());data.update(lane='U69',scenario='native-desktop-expansion')
    data['source_sha256'].update({p:hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data,run);path.write_text(json.dumps(data,indent=2)+'\n')
def validate(data,run):
    if data.get('lane')!='U69' or data.get('scenario')!='native-desktop-expansion' or not set(SOURCES).issubset(data.get('source_sha256',{})):
        raise ValueError('U69 requires all five production implementations and its actual observer')
    u.validate(dict(data,lane='U68',scenario='native-desktop-toolkit'),run)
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
    shifted_keys=dict(u55.u54.u53.SHIFT,**{'(':'9',')':'0','*':'8','%':'5'})
    def field(value,marker):
        for offset in range(0,len(value),4):
            start=len(session.data)
            for char in value[offset:offset+4]:
                shifted=char.isupper() or char in shifted_keys
                key=shifted_keys.get(char,u55.u54.u53.PLAIN.get(char,char.lower()))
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
    checked=lambda command,expected,exit_code=None:u55.u54.u53.u51.checked_command(session,records,command,expected,exit_code)
    try:
        start=tap('f12');session.expect(b'[SESSION] visible=12',start,120)
        expression='(12+8)*3'
        field(expression,lambda n:('[CALC] input='+expression[:n]).encode())
        start=tap('ret');session.expect(b'[CALC] input=(12+8)*3 result=60 history=1 status=ready',start,120)
        field('1/0',lambda n:('[CALC] input='+'1/0'[:n]).encode())
        start=tap('ret');session.expect(b'[CALC] input=1/0 result=none history=1 status=Divisao por zero.',start,120)
        start=click(450,170);session.expect(b'[CALC] input=(12+8)*3 result=60 history=1 status=ready',start,120)
        capture('calculator-history',texts=[('terminal-mono',68,142,expression,palette['ink'],palette['menu']),('terminal-mono',56,208,'60',palette['ink'],palette['paper'])])

        start=tap('f7');note(start,0,0,False)
        draft='alpha\nbeta';field(draft,lambda n:f'[NOTES] visible bytes={n} cursor={n} dirty=yes'.encode())
        start=tap('g',('ctrl',));session.expect(b'[TEXTTOOLS] words=2 lines=2 query= status=ready',start,120)
        field('2',lambda n:b'[TEXTTOOLS] words=2 lines=2 query=2 status=ready')
        start=tap('ret');note(start,10,6)
        start=tap('g',('ctrl',));session.expect(b'[TEXTTOOLS] words=2 lines=2 query= status=ready',start,120)
        start=click(250,334);note(start,10,10)
        start=click(250,284);note(start,14,14)
        capture('notes-logical-tools',[(188,162,'Ferramentas de texto',palette['paper']),(258,184,'2',palette['paper'])],texts=[('terminal-mono',64,212,'alpha',palette['ink'],palette['paper']),('terminal-mono',96,228,'BETA',palette['paper'],palette['cursor'])])
        start=tap('esc');session.expect(b'[NOTES] visible bytes=14',start,120)
        start=tap('z',('ctrl',));note(start,10,10)
        start=tap('z',('ctrl',));note(start,10,6)
        start=tap('y',('ctrl',));note(start,10,10)
        start=tap('y',('ctrl',));note(start,14,14)

        start=tap('f4');session.expect(b'[SESSION] visible=4',start,120)
        start=tap('l',('ctrl',));session.expect(b'[CONSOLE] rx drained n=1',start,120)
        checked('seq 1 12',[r'\n1\n2\n',r'\n11\n12\n'])
        u55.type_text(qmp,session,'echo kept-')
        glyphs=u55.u54.glyphs('ui-sans',palette['paper'],palette['menu'])
        label_x=248+(48-sum(glyphs[b][0] for b in b'Nota'))//2
        capture('terminal-capture-control',[(label_x,70,'Nota',palette['menu'])])
        start=click(272,78);session.expect(b'[TRANSCRIPT] lines=10 bytes=42 status=ready',start,120)
        session.expect(b'[SESSION] visible=7',start,120)
        capture('terminal-captured-note',[(56,150,'Sem nome',palette['paper'])],texts=[('terminal-mono',64,212,'4',palette['ink'],palette['paper']),('terminal-mono',64,356,'veridian> echo kept-',palette['ink'],palette['paper'])])
        start=tap('tab',('ctrl','shift'));note(start,14,14)
        capture('notes-draft-restored',[(56,150,'Sem nome',palette['paper'])],texts=[('terminal-mono',64,212,'alpha',palette['ink'],palette['paper']),('terminal-mono',96,228,'BETA',palette['ink'],palette['paper'])])
        start=tap('tab',('ctrl',));note(start,42,42)
        start=tap('f4');session.expect(b'[SESSION] visible=4',start,120)
        start=len(session.data);u55.type_text(qmp,session,'ok\n');at=session.expect(b'[SHELL] cmd=echo',start,120);at=session.expect(b'kept-ok',at,120);session.expect(b'veridian> ',at+7,120)
        records.append({'terminal_capture_preserves_shell_draft':'echo kept-ok','existing_note_retained':True})

        start=tap('f2');session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        for _ in range(3):
            start=tap('down')
        session.expect(b'[FILES] selected name=hello.txt',start,120)
        start=tap('ret');session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49',start,120)
        start=tap('b',('ctrl',));session.expect(b'[PLACES] mode=0 favorites=1 recent=1',start,120)
        start=tap('esc');session.expect(b'[FILES] selected name=hello.txt',start,120)
        start=click(100,246);session.expect(b'[PLACES] mode=1 favorites=1 recent=1',start,120)
        capture('file-session-favorites',[(192,142,'Favoritos da sessao',palette['paper']),(202,181,'blk:',palette['menu']),(248,181,'hello.txt',palette['menu'])])
        start=tap('down');session.expect(b'[PLACES] mode=1 favorites=1 recent=1',start,120)
        start=tap('ret');session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49',start,120)
        start=tap('esc');session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        start=click(100,246);session.expect(b'[PLACES] mode=1 favorites=1 recent=1',start,120)
        start=tap('down');session.expect(b'[PLACES] mode=1 favorites=1 recent=1',start,120)
        start=tap('delete');session.expect(b'[PLACES] mode=1 favorites=0 recent=1',start,120)
        start=click(100,280);session.expect(b'[PLACES] mode=2 favorites=0 recent=1',start,120)
        start=tap('down');session.expect(b'[PLACES] mode=2 favorites=0 recent=1',start,120)
        start=tap('ret');session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49',start,120)
        start=tap('esc');session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        for _ in range(2):start=tap('down')
        session.expect(b'[FILES] selected name=binary.bin',start,120)
        start=tap('d',('ctrl',));session.expect(b'[DIALOG] visible kind=copy',start,120)
        name='u69-copy.bin';field(name,lambda n:('[DIALOG] visible kind=copy name='+name[:n]).encode())
        start=tap('ret');session.expect(b'[DOCUMENT] operation=copy name=u69-copy.bin status=ready',start,120)
        start=tap('f4');session.expect(b'[SESSION] visible=4',start,120)
        crc,length=subprocess.check_output(['cksum',str(run/'binary.bin')],text=True).split()[:2]
        checked('run cksum tmp:u69-copy.bin',[rf'\b{crc} {length} tmp:u69-copy\.bin\b'],0)
        records.append({'shared_reader_copy':{'name':'tmp:u69-copy.bin','crc':int(crc),'bytes':int(length)},'favorites_delete_mutates_reference_only':True})
        start=tap('f2');session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        for _ in range(3):start=tap('down')
        session.expect(b'[FILES] selected name=runtime.elf',start,120)
        runtime_crc,runtime_bytes=subprocess.check_output(['cksum',str(run/'stage/user-bye.elf')],text=True).split()[:2]
        marker=f'[PROPERTIES] name=runtime.elf bytes={runtime_bytes} crc={runtime_crc} status=ready'.encode()
        start=tap('p',('ctrl',));session.expect(marker,start,120)
        capture('shared-reader-properties',[(208,152,'Propriedades do ficheiro',palette['paper']),(392,344,runtime_crc,palette['paper'])])

        start=tap('f6');session.expect(b'[SESSION] visible=6',start,120)
        start=click(416,406);session.expect(b'[STYLE] accent=2 colour=27203',start,120)
        palette=dict(palette,cursor=(0,106,67))
        glyphs=u55.u54.glyphs('ui-sans',palette['paper'],palette['cursor'])
        green_x=384+(64-sum(glyphs[b][0] for b in b'Verde'))//2
        capture('preferences-accent-green',[(232,124,'Escolhe o teu ambiente',palette['paper']),(green_x,398,'Verde',palette['cursor'],palette['paper'])])
        start=tap('f5');session.expect(b'[CONSOLE] desktop theme=Escuro',start,120);session.expect(b'[STYLE] accent=2 colour=6871982',start,120)
        palette=dict(u57.u56.DARK,muted=(177,173,195),cursor=(104,219,174))
        capture('preferences-accent-dark',[(232,124,'Escolhe o teu ambiente',palette['paper']),(green_x,398,'Verde',palette['cursor'],palette['paper'])])
        start=tap('f4');session.expect(b'[SESSION] visible=4',start,120)
        checked('echo Five-features-ok',[r'\nFive-features-ok\n'])
        records.append({'native_expansion_complete':True,'implementations':5,'input_pacing':'at most four logical UI characters; U66 burst finding remains open','shared_reader_properties':{'name':'runtime.elf','crc':int(runtime_crc),'bytes':int(runtime_bytes)}})
    finally:qmp.close()
if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U69',description=__doc__,validate_image=validate,session_type=prompt.Session)
