#!/usr/bin/env python3
"""Five native document workflows, paced physical input and original Bochs pixels."""
import hashlib, importlib, json, subprocess, sys
from pathlib import Path
from PIL import Image
import u71_physical_input as physical
u=importlib.import_module('run-u75-tcg')
u57,u55,base=u.u57,u.u55,u.base
prompt=u.prompt
ROOT=Path(__file__).resolve().parents[1]
MODULES=['report_text','graph_data','pattern_query','template_fill','table_report','document_metrics','workflow_suite','workflow_view']
SOURCES=list(dict.fromkeys(u.SOURCES+['console/src/'+n+'.rs' for n in MODULES]+['tools/run-u76-tcg.py','tools/check-u76-stack.py','tools/check-u76-host.py','kernel/tests/r01a-host/fixtures/u76_workflows.rs.in']))
palette=u.palette

def build(args,run):
    u.build(args,run)
    subprocess.run([sys.executable,str(ROOT/'tools/check-u76-stack.py'),'--elf',str(run/'stage/console.elf'),'--output',str(run/'workflow-stack-budget.json')],check=True)
    p=run/'image.json';d=json.loads(p.read_text());d.update(lane='U76',scenario='native-document-workflows',implementation_groups=5)
    d['source_sha256'].update({n:hashlib.sha256((ROOT/n).read_bytes()).hexdigest()for n in SOURCES})
    validate(d,run);p.write_text(json.dumps(d,indent=2)+'\n')

def validate(d,run):
    if d.get('lane')!='U76' or d.get('scenario')!='native-document-workflows' or d.get('implementation_groups')!=5 or not set(SOURCES).issubset(d.get('source_sha256',{})):
        raise ValueError('U76 requires all five workflows and pinned production and observer inputs')
    u.validate(dict(d,lane='U75',scenario='native-creative-data-tools'),run)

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
        query={37:'grafic',38:'padro',39:'variav',40:'relatorio',41:'estat'}[mode]
        text(query,lambda n:f'[WORKBENCH] mode=0 query={query[:n]} selected=0'.encode())
        start=tap('ret');wait(f'[WORKBENCH] mode={mode} query='.encode(),start);return start
    def mask(font,x,y,value,ink='ink',background='paper'):
        return(font,x,y,value,colours[ink],colours[background])
    def title(value):return mask('ui-sans',128,118,value)
    def capture(name,masks):
        move(779,420);move(780,420);u57.capture(qmp,run,records,name,position,[],colours)
        frame=Image.open(run/(name+'.png')).convert('RGB');verified=[]
        for font,x,y,value,ink,background in masks:
            u57.verify_text(frame,font,x,y,value,ink,background);verified.append(dict(font=font,x=x,y=y,text=value,ink=ink,background=background))
        records[-1].update(suite_glyphs_verified=verified,palette=colours)
    def replace_note(value):
        app('f7');start=tap('a',('ctrl',));wait(b'[NOTES] visible bytes=',start)
        text(value,lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
    def prepare():
        start=tap('ret');wait(b' ready=1 bytes=',start);return start
    def input_value(value):
        text(value,lambda n:(' input='+value[:n]).encode())
    try:
        csv='nome,n\nAlfa,12\nBeta,-6\nZero,0\n'
        app('f7');text(csv,lambda n:f'[NOTES] visible bytes={n} cursor={n}'.encode())
        choose(37);prepare()
        capture('signed-chart',[title('Dados: graficos de barras'),mask('ui-sans',136,218,'Alfa'),mask('ui-sans',532,218,'12'),mask('ui-sans',532,240,'-6')])
        frame=Image.open(run/'signed-chart.png').convert('RGB')
        samples=[(400,226,colours['accent']),(520,226,colours['accent']),(335,248,colours['muted']),(390,248,colours['muted']),(397,270,colours['paper'])]
        for x,y,colour in samples:
            if frame.getpixel((x,y))!=tuple(colour):raise ValueError(f'bar sample {x},{y} differs')
        records[-1]['bar_samples_verified']=[dict(x=x,y=y,rgb=c)for x,y,c in samples]

        choose(40);start=click(134,416);wait(b' ready=0 bytes=0',start)
        start=click(268,416);wait(b' ready=0 bytes=0',start);prepare()
        capture('table-json-transposed',[title('Dados: relatorios de tabelas'),mask('ui-sans',136,240,'  ["nome", "Alfa", "Beta", "Zero"],'),mask('ui-sans',136,262,'  ["n", "12", "-6", "0"]')])
        start=click(268,474);wait(b'[NOTEBOOK] active=1 documents=2',start)
        app('f7');capture('table-report-note',[mask('terminal-mono',64,228,'  ["nome", "Alfa", "Beta", "Zero"],')])
        start=click(80,120);wait(b'[NOTEBOOK] active=0 documents=2',start)

        sample='alpha Alpha beta\nbeta gamma\n';replace_note(sample)
        choose(41);prepare()
        capture('document-metrics',[title('Notas: estatisticas do documento'),mask('ui-sans',136,240,'Palavras: 5'),mask('ui-sans',136,372,'alpha: 2')])
        start=tap('pgdn');wait(b' top=8 input=',start)
        capture('document-frequencies',[title('Notas: estatisticas do documento'),mask('ui-sans',136,218,'beta: 2'),mask('ui-sans',136,240,'gamma: 1')])

        choose(38);input_value('b?ta');prepare()
        capture('pattern-results',[title('Notas: pesquisar padroes'),mask('ui-sans',136,220,'1: alpha Alpha beta','paper','accent'),mask('ui-sans',136,240,'2: beta gamma')])
        start=tap('down');wait(b' selected=1 rows=0 hits=2',start)
        start=click(554,474);wait(b'[NOTES] visible bytes=28 cursor=17',start)
        start=tap('end');wait(b'[NOTES] visible bytes=28 cursor=27',start)
        capture('pattern-source-jump',[mask('terminal-mono',64,212,'alpha Alpha beta'),mask('terminal-mono',64,228,'beta gamma')])

        template='Ola {{nome}}!\nDestino: {{cidade}}.\n';replace_note(template)
        choose(39);input_value('nome=Ada;cidade=Porto');prepare()
        capture('template-preview',[title('Notas: modelos com variaveis'),mask('ui-sans',136,218,'Ola Ada!'),mask('ui-sans',136,240,'Destino: Porto.')])
        start=click(554,474);wait(b'[NOTES] visible bytes=25',start)
        app('f7');start=tap('z',('ctrl',));wait(b'[NOTES] visible bytes=35',start)
        start=tap('y',('ctrl',));wait(b'[NOTES] visible bytes=25',start)
        start=tap('s',('ctrl',));wait(b'[DIALOG] visible kind=save name=',start)
        filename='carta.txt';text(filename,lambda n:f'[DIALOG] visible kind=save name={filename[:n]}'.encode())
        start=tap('ret');wait(b'[DOCUMENT] operation=save name=carta.txt status=ready',start)
        capture('template-saved-ram',[mask('ui-sans',56,150,'carta.txt'),mask('terminal-mono',64,212,'Ola Ada!'),mask('terminal-mono',64,228,'Destino: Porto.')])
        app('f4');u55.u54.u53.u51.checked_command(session,records,'echo Workflows-ok',[r'\nWorkflows-ok\n'])
        records.append({'native_document_workflows_complete':True,'implementation_groups':5,'physical_input_batch_limit':4,'set2_bytes_upper_bound':12,'input_batches':batches,'report_complete_pacing':True,'saved':'tmp:carta.txt','scope':'QEMU10 TCG CPUmax smp1 Bochs800x600 icount3; snapshots and RAM save only'})
    finally:qmp.close()

if __name__=='__main__':
    base.diagnose=u55.u54.u53.u50.diagnose
    base.main(build_image=build,drive=exercise,lane='U76',description=__doc__,validate_image=validate,session_type=prompt.Session)
