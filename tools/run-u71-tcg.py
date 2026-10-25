#!/usr/bin/env python3
"""Observe the native U71 workbench with bounded physical input and original VGA pixels."""
import hashlib
import importlib
import json
from pathlib import Path
import subprocess
from PIL import Image
import u71_physical_input as physical

u = importlib.import_module('run-u70-tcg')
u57, u55, base = u.u57, u.u55, u.base
prompt = importlib.import_module('u62_prompt_observer')
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u.SOURCES + ['console/src/' + n + '.rs' for n in
    ['clipboard', 'text_batch', 'notebook_query', 'markup', 'preview_tools', 'integer_expr', 'units', 'workbench']]
    + ['tools/run-u71-tcg.py', 'tools/u71_physical_input.py', 'tools/check-u59-resources.py', 'bootcheck/src/runtime.rs', 'init/src/main.rs']))


def build(args, run):
    with (run / 'resource-survey.json').open('w') as out:
        subprocess.run(['python3', str(ROOT / 'tools/check-u59-resources.py')], check=True, stdout=out)
    u.build(args, run)
    path = run / 'image.json'
    data = json.loads(path.read_text())
    data.update(lane='U71', scenario='native-workbench')
    data['source_sha256'].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    validate(data, run)
    path.write_text(json.dumps(data, indent=2) + '\n')


def validate(data, run):
    if data.get('lane') != 'U71' or data.get('scenario') != 'native-workbench' or not set(SOURCES).issubset(data.get('source_sha256', {})):
        raise ValueError('U71 requires all production tools and its actual observer')
    if data['console_band'] not in ([1200,1340],[1140,1340]) or data['console_demand'] > data['console_band'][1]-data['console_band'][0]:
        raise ValueError('U71 requires its explicitly surveyed INIT-root reserve')
    u.validate(dict(data, lane='U70', scenario='native-desktop-workflows'), run)


def exercise(session, records):
    session.expect(b'[CONSOLE] desktop composed strips=25', 0, 180)
    run = Path(session.log.name).parent
    qmp = u55.u54.u53.Qmp(run / 'monitor.sock')
    position = [12, 36]
    palette = dict(u57.u56.LIGHT, muted=(121, 120, 137))
    input_batches = []

    def tap(key, modifiers=()):
        start = len(session.data)
        for modifier in modifiers:
            qmp.key(modifier, True)
        qmp.tap(key)
        for modifier in reversed(modifiers):
            qmp.key(modifier, False)
        return start

    def move(x, y):
        while position != [x, y]:
            dx, dy = max(-80, min(80, x-position[0])), max(-80, min(80, y-position[1]))
            start = len(session.data)
            qmp.request('input-send-event', {'events': [
                {'type': 'rel', 'data': {'axis': 'x', 'value': dx}},
                {'type': 'rel', 'data': {'axis': 'y', 'value': dy}}]})
            position[0] += dx
            position[1] += dy
            session.expect(f'[CONSOLE] pointer x={position[0]} y={position[1]}'.encode(), start, 30)

    def click(x, y):
        move(x, y)
        start = len(session.data)
        for down in (True, False):
            qmp.request('input-send-event', {'events': [{'type': 'btn', 'data': {'down': down, 'button': 'left'}}]})
        return start

    def type_text(value, marker):
        accepted = 0
        for end, keys, cost in physical.batches(value):
            start = len(session.data)
            for key, shifted in keys:
                if shifted:
                    qmp.key('shift', True)
                qmp.tap(key)
                if shifted:
                    qmp.key('shift', False)
            session.expect(marker(end), start, 120)
            input_batches.append({'logical_characters':end-accepted,'set2_bytes_upper_bound':cost,'shifted_characters':sum(int(shift)for _,shift in keys)})
            accepted = end

    def note(start, length, cursor=None):
        prefix = f'[NOTES] visible bytes={length}'
        if cursor is not None:
            prefix += f' cursor={cursor}'
        session.expect(prefix.encode(), start, 120)

    def choose(query, mode, app='f7'):
        if app:
            start = tap(app)
            session.expect(b'[SESSION] visible=', start, 120)
        start = tap('e', ('ctrl',))
        session.expect(b'[WORKBENCH] mode=0 query= selected=0', start, 120)
        if app is None:
            type_text(query, lambda n: ('[WORKBENCH] mode=0 query='+query[:n]+' selected=0').encode())
            start = tap('ret')
        else:
            index = mode-1 if mode else {'proteger':8, 'alternar vista':13}[query]
            if index >= 8:
                start = tap('pgdn')
                session.expect(b'[WORKBENCH] mode=0 query= selected=8', start, 120)
            start = click(300, 222+(index%8)*30)
        if mode:
            session.expect(f'[WORKBENCH] mode={mode} query='.encode(), start, 120)
        return start

    def field(value, mode):
        type_text(value, lambda n: (f'[WORKBENCH] mode={mode} query='+value[:n]+' selected=0').encode())

    def capture(name, texts=()):
        move(779, 420)
        move(780, 420)
        u57.capture(qmp, run, records, name, position, [], palette)
        frame = Image.open(run / (name+'.png')).convert('RGB')
        verified = []
        for font, x, y, text, ink, background in texts:
            u57.verify_text(frame, font, x, y, text, ink, background)
            verified.append(dict(font=font, x=x, y=y, text=text, ink=ink, background=background))
        records[-1]['workbench_glyphs_verified'] = verified
        records[-1]['palette'] = palette

    def title(text):
        return ('ui-sans', 128, 118, text, palette['ink'], palette['paper'])

    template = '# Reuniao\n\n## Objetivo\n\n## Decisoes\n\n## Proximos passos\n- [ ] Responsavel: tarefa\n'
    try:
        # Open from Terminal: Ctrl+E must be captured before the shell receives it.
        choose('model', 1, app=None)
        start = tap('ret')
        note(start, len(template), len(template))
        capture('notes-document-template', [('terminal-mono', 64, 212, '# Reuniao', palette['ink'], palette['paper'])])
        start = tap('a', ('ctrl',))
        session.expect(f'[EDITOR] selected={len(template)}'.encode(), start, 120)
        start = tap('c', ('ctrl',))
        session.expect(f' clipboard={len(template)}'.encode(), start, 120)

        messy = 'z  \na \nz  \n'
        type_text(messy, lambda n: f'[NOTES] visible bytes={n} cursor={n}'.encode())
        for query, mode in [('limpar e', 2), ('ordenar linhas', 3), ('duplicados', 4)]:
            start = choose(query, mode)
            session.expect(b'status=Transformacao aplicada.', start, 120)
        start = tap('f7')
        note(start, 4)
        capture('notes-atomic-line-tools', [('terminal-mono', 64, 212, 'a', palette['ink'], palette['paper']),
            ('terminal-mono', 64, 228, 'z', palette['ink'], palette['paper'])])
        start = tap('z', ('ctrl',))
        note(start, 6)
        start = tap('y', ('ctrl',))
        note(start, 4)

        tap('a', ('ctrl',))
        choose('historico da', 7)
        capture('notes-clipboard-history', [title('Notas: historico da area de transferencia'),
            ('ui-sans',136,173,'Textos desta sessao. Enter cola o texto completo.',palette['muted'],palette['paper']),
            ('ui-sans',184,215,'# Reuniao',palette['paper'],palette['cursor'])])
        start = tap('ret')
        note(start, len(template))
        choose('Markdown', 5)
        capture('notes-markdown-preview', [title('Notas: pre-visualizar Markdown'),
            ('ui-sans',136,173,'Somente leitura. Setas e PageUp/PageDown percorrem.',palette['muted'],palette['paper']),
            ('terminal-mono', 176, 210, 'Reuniao', palette['cursor'], palette['paper'])])

        start = tap('f7')
        note(start, len(template))
        start = tap('t', ('ctrl',))
        note(start, 0)
        second = '# Reuniao\nDifferent'
        type_text(second, lambda n: f'[NOTES] visible bytes={n} cursor={n}'.encode())
        choose('comparar', 8)
        capture('notes-side-by-side-comparison', [title('Notas: comparar separadores'),
            ('ui-sans',136,173,'Atual: nota',palette['muted'],palette['paper']),
            ('terminal-mono',212,173,'2',palette['ink'],palette['paper']),
            ('ui-sans',420,173,'Outra: nota',palette['muted'],palette['paper']),
            ('terminal-mono',502,173,'1',palette['ink'],palette['paper']),
            ('ui-sans', 176, 215, 'Different', palette['paper'], palette['cursor'])])
        choose('todos', 6)
        field('Objetivo', 6)
        start = tap('ret')
        note(start, len(template))
        session.expect(b'[NOTEBOOK] active=0 documents=2', start, 120)
        start = choose('proteger', None)
        note(start, len(template))
        start = tap('x')
        note(start, len(template))
        session.expect(b'status=Documento protegido contra edicao.', start, 120)
        capture('notes-protected-document', [('ui-sans', 368, 150, 'Protegido', palette['muted'], palette['paper'])])
        choose('proteger', None)

        choose('programador', 15, app='f12')
        field('0xFF & 0b1010', 15)
        start = tap('ret')
        session.expect(b' value=10 result= status=Concluido.', start, 120)
        capture('calculator-programmer', [title('Calculo: modo programador de 64 bits'),
            ('terminal-mono', 136, 238, '10', palette['ink'], palette['paper']),
            ('terminal-mono', 136, 294, 'A', palette['ink'], palette['paper'])])
        choose('unidades', 16, app='f12')
        field('1.5 h min', 16)
        start = click(600, 480)
        session.expect(b' result=90 status=Concluido.', start, 120)
        capture('calculator-exact-units', [title('Calculo: converter unidades exatas'),
            ('ui-sans', 136, 346, '90', palette['ink'], palette['paper'])])

        start = tap('f2')
        session.expect(b'[FILES] visible root=blk: entries=6 status=ready', start, 120)
        choose('filtro', 10, app='f2')
        field('hello ext:txt min:1', 10)
        start = tap('ret')
        session.expect(b'[FILES] view shown=1 query=hello ext:txt min:1', start, 120)
        start = tap('down')
        session.expect(b'[FILES] selected name=hello.txt', start, 120)
        start = tap('ret')
        session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49', start, 120)
        choose('procurar texto', 11, app='f2')
        field('hello', 11)
        start = tap('ret')
        session.expect(b' value=27 result= status=Concluido.', start, 120)
        choose('sequencia', 12, app='f2')
        field('56 45 52', 12)
        start = tap('ret')
        session.expect(b' value=0 result= status=Concluido.', start, 120)
        choose('ir para', 13, app='f2')
        field('0x1', 13)
        start = tap('ret')
        session.expect(b' value=69 result= status=Concluido.', start, 120)
        capture('files-byte-inspector', [title('Ficheiros: ir para byte e inspecionar'),
            ('terminal-mono', 136, 238, '69', palette['ink'], palette['paper']),
            ('terminal-mono', 136, 294, '45', palette['ink'], palette['paper'])])
        # F2 may overtake queued mouse input. A generic preview receipt also
        # exists while the catalog is open; require each actual mode change
        # before sending the next application shortcut.
        for mode in ('text', 'hex'):
            start = choose('alternar vista', None, app='f2')
            session.expect(f'[FILES] preview name=hello.txt bytes=49 captured=49 page=0 mode={mode} status=ready'.encode(), start, 120)
        start = tap('f2')
        session.expect(b'[FILES] preview name=hello.txt bytes=49 captured=49 page=0 mode=hex status=ready', start, 120)
        first = importlib.import_module('run-u58-tcg').hex_line(b'VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk\n', 0)
        capture('files-forced-hex-view', [('terminal-mono', 200, 175, first, palette['ink'], palette['paper'])])
        start = tap('f4')
        session.expect(b'[SESSION] visible=4', start, 120)
        u55.u54.u53.u51.checked_command(session, records, 'echo Workbench-ok', [r'\nWorkbench-ok\n'])
        records.append({'native_workbench_complete': True, 'implementation_groups': 15,
            'physical_input_batch_limit': 4, 'set2_bytes_upper_bound': 12, 'input_batches':input_batches,
            'claims': 'QEMU TCG only; bounded/acknowledged PS2 input; no arbitrary-speed keyboard guarantee'})
    finally:
        qmp.close()


if __name__ == '__main__':
    base.diagnose = u55.u54.u53.u50.diagnose
    base.main(build_image=build, drive=exercise, lane='U71', description=__doc__,
              validate_image=validate, session_type=prompt.Session)
