"""Observer identity and emitted stack guard boundary checks; no simulated OS results."""
import importlib
from pathlib import Path
import unittest
from unittest.mock import patch

observer=importlib.import_module('run-u74-tcg')
stack=importlib.import_module('check-u74-stack')

class EssentialsObserver(unittest.TestCase):
    def test_every_new_module_is_pinned(self):
        for n in ['calendar','snippets','data_codec','finance','layout_library','essentials','essentials_view']:
            self.assertIn('console/src/'+n+'.rs',observer.SOURCES)
        self.assertEqual(len(observer.SOURCES),len(set(observer.SOURCES)))

    def test_metadata_requires_all_five_groups_and_sources(self):
        valid=dict(lane='U74',scenario='native-desktop-essentials',implementation_groups=5,source_sha256=dict.fromkeys(observer.SOURCES,'pin'))
        with patch.object(observer.u,'validate') as inherited:
            observer.validate(valid,Path('/unused'))
            self.assertEqual(inherited.call_args.args[0]['lane'],'U73')
            for field,value in [('lane','U73'),('scenario','other'),('implementation_groups',4),('source_sha256',{})]:
                with self.assertRaises(ValueError):observer.validate(dict(valid,**{field:value}),Path('/unused'))

    def test_new_frame_limits_refuse_missing_and_oversized_symbols(self):
        valid=dict(stack.LIMITS)
        self.assertEqual(len(stack.validate(valid)),len(valid))
        for name in ['console::essentials::action','console::essentials::handle','<console::calendar::Agenda>::import']:
            with self.assertRaises(ValueError):stack.validate(dict(valid,**{name:valid[name]+1}))
            absent=dict(valid);absent.pop(name)
            with self.assertRaises(ValueError):stack.validate(absent)

    def test_agenda_saved_name_mask_uses_current_notes_header(self):
        source=Path(observer.__file__).read_text()
        self.assertIn("mask('ui-sans',56,150,'agenda.txt')",source)
        self.assertIn("'agenda_saved':'tmp:agenda.txt'",source)
        self.assertIn('report_complete_pacing',source)

if __name__=='__main__':unittest.main()
