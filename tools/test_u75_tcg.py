"""Observer identity and emitted stack guard boundary checks; no simulated OS results."""
import importlib
import ast
from pathlib import Path
import unittest
from unittest.mock import patch

observer=importlib.import_module('run-u75-tcg')
stack=importlib.import_module('check-u75-stack')

class CreativeObserver(unittest.TestCase):
    def test_every_new_module_is_pinned(self):
        for n in ['pixel_studio','contact_book','worksheet','text_pipeline','data_digest','creative_suite','creative_view']:
            self.assertIn('console/src/'+n+'.rs',observer.SOURCES)
        self.assertEqual(len(observer.SOURCES),len(set(observer.SOURCES)))

    def test_metadata_requires_all_five_groups_and_sources(self):
        valid=dict(lane='U75',scenario='native-creative-data-tools',implementation_groups=5,source_sha256=dict.fromkeys(observer.SOURCES,'pin'))
        with patch.object(observer.u,'validate') as inherited:
            observer.validate(valid,Path('/unused'))
            self.assertEqual(inherited.call_args.args[0]['lane'],'U74')
            for field,value in [('lane','U73'),('scenario','other'),('implementation_groups',4),('source_sha256',{})]:
                with self.assertRaises(ValueError):observer.validate(dict(valid,**{field:value}),Path('/unused'))

    def test_new_frame_limits_refuse_missing_and_oversized_symbols(self):
        valid=dict(stack.LIMITS)
        self.assertEqual(len(stack.validate(valid)),len(valid))
        for name in ['console::creative_suite::action','console::creative_suite::handle','<console::contact_book::Book>::import']:
            with self.assertRaises(ValueError):stack.validate(dict(valid,**{name:valid[name]+1}))
            absent=dict(valid);absent.pop(name)
            with self.assertRaises(ValueError):stack.validate(absent)

    def test_digest_saved_name_mask_uses_current_notes_header(self):
        source=Path(observer.__file__).read_text()
        self.assertIn("mask('ui-sans',56,150,'digest.txt')",source)
        self.assertIn("'saved':'tmp:digest.txt'",source)
        self.assertIn('report_complete_pacing',source)

    def test_studio_transition_reopens_notes_before_opening_catalogue(self):
        # Execute the actual nested helper and Studio call against a modal-aware
        # input sink. A global shortcut is consumed while a tool owns input.
        tree=ast.parse(Path(observer.__file__).read_text())
        helper=next(n for n in ast.walk(tree) if isinstance(n,ast.FunctionDef) and n.name=='choose')
        call=next(n for n in ast.walk(tree) if isinstance(n,ast.Call) and isinstance(n.func,ast.Name)
                  and n.func.id=='choose' and n.args and isinstance(n.args[0],ast.Constant) and n.args[0].value==32)
        def replay(invocation):
            state=dict(mode=33,query='ada')
            def app(key):
                self.assertEqual(key,'f7');state.update(mode=None,query='')
            def tap(key,modifiers=()):
                if key=='e' and modifiers==('ctrl',) and state['mode'] is None:
                    state.update(mode=0,query='')
                elif key=='ret' and state['mode']==0 and state['query']=='pix':
                    state.update(mode=32,query='')
                return 0
            def wait(marker,start):
                actual=f"[WORKBENCH] mode={state['mode']} query={state['query']} selected=0".encode()
                self.assertIn(marker,actual)
            def text(value,marker):
                for i in range(1,len(value)+1):
                    state['query']=value[:i];wait(marker(i),0)
            namespace=dict(app=app,tap=tap,wait=wait,text=text)
            exec(compile(ast.Module(body=[helper],type_ignores=[]),'<actual native helper>','exec'),namespace)
            exec(compile(ast.fix_missing_locations(ast.Module(body=[ast.Expr(value=invocation)],type_ignores=[])),
                         '<actual Studio transition>','exec'),namespace)
            self.assertEqual(state['mode'],32)
        replay(call)
        # Negative control recreates the BOUND invocation from the original run.
        negative=ast.Call(func=ast.Name(id='choose',ctx=ast.Load()),args=[ast.Constant(32),ast.Constant(None)],keywords=[])
        with self.assertRaises(AssertionError):replay(negative)

    def test_contact_search_ack_ignores_other_tools_pixel_and_cell_state(self):
        tree=ast.parse(Path(observer.__file__).read_text())
        call=next(n for n in ast.walk(tree) if isinstance(n,ast.Call) and isinstance(n.func,ast.Name)
                  and n.func.id=='text' and n.args and isinstance(n.args[0],ast.Constant) and n.args[0].value=='ada')
        marker=eval(compile(ast.Expression(call.args[1]),'<actual contact ack>','eval'))(3)
        for pixels in [0,20,288]:
            for cell in [0,1,15]:
                actual=f'[CREATIVE] pixels={pixels} contacts=1 focus=0 cell={cell}'.encode()
                self.assertIn(marker,actual)
        self.assertNotIn(marker,b'[CREATIVE] pixels=20 contacts=0 focus=0 cell=1')
        self.assertNotIn(marker,b'[CREATIVE] pixels=20 contacts=1 focus=3 cell=1')
        self.assertNotIn(b'[CREATIVE] pixels=0 contacts=1 focus=0',
                         b'[CREATIVE] pixels=20 contacts=1 focus=0 cell=1')

    def test_contact_closure_keeps_its_own_scope_and_pins_all_sources(self):
        probe=importlib.import_module('run-u75-contact-tcg')
        self.assertIn('tools/run-u75-contact-tcg.py',probe.SOURCES)
        self.assertTrue(set(observer.SOURCES)<=set(probe.SOURCES))
        valid=dict(lane='U75',scenario='native-contact-search-closure',implementation_groups=1,
                   source_sha256=dict.fromkeys(probe.SOURCES,'pin'))
        with patch.object(probe.u,'validate') as inherited:
            probe.validate(valid,Path('/unused'))
            self.assertEqual(inherited.call_args.args[0]['implementation_groups'],5)
            for field,value in [('scenario','native-creative-data-tools'),('implementation_groups',5),('source_sha256',{})]:
                with self.assertRaises(ValueError):probe.validate(dict(valid,**{field:value}),Path('/unused'))

if __name__=='__main__':unittest.main()
