#!/usr/bin/env python3
"""Observe five native desktop workflows with report-complete input pacing and original pixels."""
import hashlib
import importlib
import json
from pathlib import Path
import re
from PIL import Image
import u71_physical_input as physical

u=importlib.import_module('run-u71-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=importlib.import_module('u62_prompt_observer')
ROOT=Path(__file__).resolve().parents[1]
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs'for n in ['recovery','visual_profiles','csv_table','file_compare','desktop_suite','desktop_suite_view']]+['tools/run-u72-tcg.py']))

def build(args,run):
    u.build(args,run)
    p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U72',scenario='native-desktop-suite',implementation_groups=5)
    d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES})
    validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')

def validate(d,run):
    if d.get('lane')!='U72' or d.get('scenario')!='native-desktop-suite' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):
        raise ValueError('U72 requires five desktop groups and every production/observer input')
    u.validate(dict(d,lane='U71',scenario='native-workbench'),run)

def palette(index,accent=None):
    source=(ROOT/'console/src/theme.rs').read_text();section=source.split('pub const '+('LIGHT'if index==0 else'DARK')+': Theme =',1)[1]
    section=section.split('pub const ',1)[0]
    result={}
    for key in ['paper','ink','muted','menu','accent']:
        colour=int(re.search(r'\b'+key+r':\s*(0x[0-9a-fA-F]+)',section).group(1),16)
        result[key]=tuple((colour>>shift)&255 for shift in [16,8,0])
    if accent is not None:result['accent']=tuple((accent>>shift)&255 for shift in [16,8,0])
    result['cursor']=result['accent'];return result

def exercise(session,records):
    session.expect(b'[DESKTOP] report complete',0,180)
    run=Path(session.log.name).parent;qmp=u55.u54.u53.Qmp(run/'monitor.sock');position=[12,36];colours=palette(0);batches=[]
    def wait(marker,start,seconds=120):
        at=session.expect(marker,start,seconds)
        session.expect(b'[DESKTOP] report complete',at,seconds)
        return at
    def tap(key,modifiers=()):
        start=len(session.data)
        for m in modifiers:qmp.key(m,True)
        qmp.tap(key)
        for m in reversed(modifiers):qmp.key(m,False)
        return start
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
    def text(value,marker):
        previous=0
        for end,keys,cost in physical.batches(value):
            start=len(session.data)
            for key,shifted in keys:
                if shifted:qmp.key('shift',True)
                qmp.tap(key)
                if shifted:qmp.key('shift',False)
            wait(marker(end),start)
            batches.append({'logical_characters':end-previous,'shifted_characters':sum(int(s)for _,s in keys),'set2_bytes_upper_bound':cost});previous=end
    def app(key):
        start=tap(key);wait(b'[SUITE] space=1 panel=0',start);return start
    def choose(mode,application='f7'):
        if application:app(application)
        start=tap('e',('ctrl',));wait(b'[WORKBENCH] mode=0 query= selected=0',start)
        for selected in [8,16]:
            start=tap('pgdn');wait(f'[WORKBENCH] mode=0 query= selected={selected}'.encode(),start)
        start=click(300,222+(mode-17)*30);wait(f'[WORKBENCH] mode={mode} query='.encode(),start);return start
    def mask(font,x,y,value,ink='ink',background='paper'):
        return(font,x,y,value,colours[ink],colours[background])
    def title(value):return mask('ui-sans',128,118,value)
    def capture(name,masks):
        move(779,420);move(780,420);u57.capture(qmp,run,records,name,position,[],colours)
        frame=Image.open(run/(name+'.png')).convert('RGB');verified=[]
        for font,x,y,value,ink,background in masks:
            u57.verify_text(frame,font,x,y,value,ink,background);verified.append(dict(font=font,x=x,y=y,text=value,ink=ink,background=background))
        records[-1].update(suite_glyphs_verified=verified,palette=colours)
    try:
        # Edit a real CSV note, keep changes private to the table, then apply.
        app('f7');original='name,n\nz,2\na,1\n'
        text(original,lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
        choose(20)
        capture('notes-table-grid',[title('Notas: editor de tabelas CSV'),mask('ui-sans',166,238,'name','paper','accent'),mask('ui-sans',294,266,'2','ink','menu')])
        start=click(294,268);wait(b'[TABLE] row=1 col=1 editing=0 value=2',start)
        start=tap('ret');wait(b'[TABLE] row=1 col=1 editing=1 value=2 input=2',start)
        start=tap('backspace');wait(b'[TABLE] row=1 col=1 editing=1 value=2 input=\r\n',start)
        text('9',lambda _:b'[TABLE] row=1 col=1 editing=1 value=2 input=9')
        start=tap('ret');wait(b'[TABLE] row=1 col=1 editing=0 value=9 input=9',start)
        start=tap('left');wait(b'[TABLE] row=1 col=0 editing=0 value=z',start)
        start=click(454,474);wait(b'[TABLE] row=1 col=0 editing=0 value=a',start)
        start=click(554,474);wait(b'status=Tabela aplicada na nota; Ctrl+Z desfaz numa etapa.',start)
        app('f7')
        capture('notes-table-applied',[mask('terminal-mono',64,228,'a,1'),mask('terminal-mono',64,244,'z,9')])

        # Recover into a separate tab; the modified source remains open.
        choose(19);start=click(270,474);wait(b' checkpoints=1 table_rows=3 table_cols=2',start)
        capture('notes-recovery-checkpoint',[title('Notas: pontos de recuperacao'),mask('ui-sans',136,234,'name,n','paper','accent'),mask('ui-sans',584,212,'15','paper','accent')])
        app('f7');tap('a',('ctrl',));text('R',lambda _:b'[NOTES] visible bytes=1 cursor=1')
        choose(19);start=click(554,474);wait(b'status=Ponto recuperado numa nova nota; origem preservada.',start)
        session.expect(b'[NOTEBOOK] active=1 documents=2',start,120)
        capture('notes-recovered-copy',[mask('terminal-mono',64,228,'a,1'),mask('terminal-mono',64,244,'z,9')])

        # Empty spaces remain usable; moving a view retains its application model.
        choose(17);start=click(410,214);wait(b'[WORKBENCH] mode=17 query= selected=1',start)
        start=click(554,474);wait(b'[SUITE] space=2 panel=0',start)
        capture('desktop-empty-space',[mask('ui-sans',558,5,'2','paper','accent'),mask('ui-sans',268,260,'A tua area de trabalho')])
        start=tap('f2');wait(b'[SPACES] current=2 views=1 files_home=2 notes_home=1',start)
        # Stay in space 2 when opening the selector: do not invoke the Notes shortcut.
        choose(17,application=None);start=click(134,214);wait(b'[WORKBENCH] mode=17 query= selected=0',start)
        start=click(402,474);wait(b'status=Vista movida; os dados da aplicacao foram preservados.',start)
        session.expect(b'[SPACES] current=2 views=0 files_home=1 notes_home=1',start,120)
        capture('desktop-moved-file-view',[title('Ambiente: espacos de trabalho'),mask('ui-sans',140,218,'Principal','paper','accent'),mask('ui-sans',196,250,'3','paper','accent')])
        start=click(554,474);wait(b'[SUITE] space=1 panel=0',start)

        # Edit, save and apply a named dark profile; then restore the default.
        choose(18);start=tap('down');wait(b' profile=1 profile_theme=1 profile_accent=0 profile_caret=0',start)
        start=tap('c');wait(b' profile=1 profile_theme=1 profile_accent=1 profile_caret=0',start)
        start=tap('b');wait(b' profile=1 profile_theme=1 profile_accent=1 profile_caret=1',start)
        start=click(402,474);wait(b'status=Perfil guardado nesta sessao.',start)
        start=tap('ret');wait(b'[CONSOLE] desktop theme=Escuro',start)
        session.expect(b'[STYLE] accent=1',start,120);colours=palette(1,0x78a9ff)
        capture('desktop-dark-visual-profile',[title('Ambiente: perfis visuais'),mask('ui-sans',524,216,'Escuro','muted','menu'),mask('ui-sans',524,260,'Azul','muted','menu'),mask('ui-sans',524,348,'Sim','muted','menu')])
        start=tap('up');wait(b' profile=0 profile_theme=0 profile_accent=0 profile_caret=0',start)
        start=tap('ret');wait(b'[CONSOLE] desktop theme=Claro',start);colours=palette(0)

        # Pin A, read B through VFS, compare exact original bytes, then visit B.
        start=app('f2');session.expect(b'[FILES] visible root=blk: entries=6 status=ready',start,120)
        start=tap('down');wait(b'[FILES] selected name=about.txt',start)
        start=tap('ret');wait(b'[FILES] preview name=about.txt bytes=57 captured=57',start)
        start=choose(21,'f2');session.expect(b' compare=1 differences=0',start,120)
        app('f2');start=tap('esc');wait(b'[FILES] view shown=6 query= sort=name',start)
        start=tap('down');wait(b'[FILES] selected name=binary.bin',start)
        start=tap('down');wait(b'[FILES] selected name=hello.txt',start)
        start=tap('ret');wait(b'[FILES] preview name=hello.txt bytes=49 captured=49',start)
        start=choose(21,'f2');session.expect(b' compare=2 differences=',start,120)
        files=dict(importlib.import_module('build_d1_disk').FILES);a,b=files['about.txt'],files['hello.txt']
        different=[i for i in range(max(len(a),len(b)))if a[i:i+1]!=b[i:i+1]];first=different[0]
        capture('files-binary-comparison',[title('Ficheiros: comparar capturas binarias'),mask('ui-sans',136,173,'Ficheiros diferentes','muted'),mask('ui-sans',192,208,'about.txt'),mask('ui-sans',476,208,'hello.txt'),mask('terminal-mono',136,266,str(first),'paper','accent'),mask('terminal-mono',256,266,f'{a[first]:02X}','paper','accent'),mask('terminal-mono',540,266,f'{b[first]:02X}','paper','accent')])
        start=click(402,474);wait(b'status=Relatorio copiado; sem alterar documentos.',start)
        start=click(554,474);wait(b'[SUITE] space=1 panel=0',start)
        session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49 page=0 mode=hex status=ready',start,120)
        line=importlib.import_module('run-u58-tcg').hex_line(b,0)
        capture('files-comparison-byte-jump',[mask('terminal-mono',200,175,line)])
        app('f4');u55.u54.u53.u51.checked_command(session,records,'echo Suite-ok',[r'\nSuite-ok\n'])
        records.append({'native_desktop_suite_complete':True,'implementation_groups':5,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'compared_differences':len(different),'scope':'QEMU TCG only; captures and models; no arbitrary-speed physical keyboard guarantee'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U72',description=__doc__,validate_image=validate,session_type=prompt.Session)
