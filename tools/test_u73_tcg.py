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
if __name__=='__main__':unittest.main()
