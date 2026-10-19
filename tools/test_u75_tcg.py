"""Observer identity and emitted stack guard boundary checks; no simulated OS results."""
import importlib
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
        source=Path(observer.__file__).read_text()
        self.assertIn('choose(32)',source)
        self.assertNotIn('choose(32,None)',source)
        self.assertIn("def choose(mode,application='f7')",source)
        self.assertIn('if application:app(application)',source)

if __name__=='__main__':unittest.main()
