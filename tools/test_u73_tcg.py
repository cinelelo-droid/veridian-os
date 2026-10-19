"""Refusal and source-derived palette controls for the desktop suite observer."""
import copy
import importlib
import unittest
from unittest.mock import patch
observer=importlib.import_module('run-u73-tcg')
class DesktopSuiteObserverTests(unittest.TestCase):
    def test_current_source_palette_matches_carried_light_and_dark_inputs(self):
        for i,old in enumerate([observer.u57.u56.LIGHT,observer.u57.u56.DARK]):
            p=observer.palette(i)
            for key in old:self.assertEqual(p[key],old[key])
        self.assertEqual(observer.palette(1,0x78a9ff)['cursor'],(120,169,255))
    def test_missing_groups_or_production_sources_are_refused(self):
        d=dict(lane='U73',scenario='native-productivity-suite',implementation_groups=5,source_sha256={n:'pin'for n in observer.SOURCES})
        with patch.object(observer.u,'validate'):
            observer.validate(d,None)
            for change in [dict(implementation_groups=4),dict(source_sha256={}),dict(lane='U72'),dict(scenario='native-desktop-suite')]:
                b=copy.deepcopy(d);b.update(change)
                with self.assertRaises(ValueError):observer.validate(b,None)
    def test_native_inputs_pin_every_new_model_and_both_integration_layers(self):
        for n in ['note_guard','input_field','task_board','json_tree','note_merge','notebook_replace','desktop_preset','productivity','productivity_view','workspace','graphics']:
            self.assertIn('console/src/'+n+'.rs',observer.SOURCES)
class NativeStackBudgetTests(unittest.TestCase):
    def test_missing_symbols_and_oversize_reservations_are_refused(self):
        guard=importlib.import_module('check-u73-stack');good={n:0 for n in guard.LIMITS};guard.validate(good)
        for bad in [{},dict(good,**{'console::productivity::action':2056}),dict(good,**{'<console::json_tree::Parser>::value':4096})]:
            with self.assertRaises(ValueError):guard.validate(bad)
    def test_saved_filename_mask_uses_the_current_notes_name_position(self):
        source=(observer.ROOT/'console/src/notes.rs').read_text()
        self.assertIn('controls::name_label(\n            pixels,\n            56,\n            150,',source)
        source=(observer.ROOT/'tools/run-u73-tcg.py').read_text()
        self.assertIn("mask('ui-sans',56,150,'desk.txt')",source)
        self.assertNotIn("mask('ui-sans',56,118,'desk.txt')",source)
    def test_assembly_reservations_follow_symbol_boundaries(self):
        guard=importlib.import_module('check-u73-stack')
        self.assertEqual(guard.reservations('00004000 <one>:\n  4000: 48 81 ec sub $0x80,%rsp\n00005000 <two>:\n 5000: 48 83 ec sub $0x20,%rsp'),{'one':128,'two':32})
if __name__=='__main__':unittest.main()
