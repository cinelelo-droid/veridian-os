"""Resource collision controls and refusal checks for the native workbench observer."""
import copy
import importlib
import unittest
from unittest.mock import patch

observer = importlib.import_module('run-u71-tcg')
resources = importlib.import_module('check-u59-resources')
physical = importlib.import_module('u71_physical_input')


class WorkbenchObserverTests(unittest.TestCase):
    def test_all_printable_ascii_and_newline_have_physical_keys(self):
        for char in ''.join(chr(i) for i in range(32,127))+'\n':
            key,shifted=physical.physical_key(char)
            self.assertTrue(key)
            self.assertIsInstance(shifted,bool)

    def test_bitwise_symbols_use_actual_qcodes_and_shift(self):
        for char,key in [('&','7'),('|','backslash'),('^','6'),('~','grave_accent'),('<','comma'),('>','dot')]:
            self.assertEqual(physical.physical_key(char),(key,True))

    def test_batches_preserve_every_key_and_never_exceed_twelve_set2_bytes(self):
        for text in ['abcde','ABCDE','0xFF & 0b1010','1.5 h min',''.join(chr(i)for i in range(32,127))+'\n']:
            at=0
            for end,keys,cost in physical.batches(text):
                self.assertEqual(keys,tuple(physical.physical_key(c)for c in text[at:end]))
                self.assertEqual(cost,sum(6 if shift else 3 for _,shift in keys))
                self.assertLessEqual(cost,12)
                self.assertLessEqual(len(keys),4)
                at=end
            self.assertEqual(at,len(text))
        self.assertEqual(next(physical.batches('abcd'))[0],4)
        self.assertEqual(next(physical.batches('ABCD'))[0],2)

    def test_unsupported_characters_are_refused_before_qmp(self):
        for char in ['','ab','\x00','é']:
            with self.assertRaises(ValueError):physical.physical_key(char)

    def setUp(self):
        self.loader = (observer.ROOT / 'init/src/loader.rs').read_text()
        self.abi = (observer.ROOT / 'shared/src/syscall_abi.rs').read_text()
        self.band = 'base: 1200,\n            limit: 1340,'

    def test_current_reserve_covers_no_other_domain_or_agent_memory(self):
        report = resources.check(self.loader, self.abi)
        self.assertEqual(report['console_band'], (1200, 1340))
        self.assertEqual(report['shell_band'], (1340, 1440))
        self.assertEqual(report['agent_memory_slots_checked'], 72)
        self.assertGreaterEqual(len(report['domain_bands_checked']), 8)
        self.assertGreater(report['fixed_numeric_consumers_checked'], 100)

    def test_old_agent_memory_collision_and_fixed_controls_are_refused(self):
        for a,b in [(1065,1129),(890,900),(1339,1400),(1490,1510),(1140,1201)]:
            proposed = self.loader.replace(self.band, f'base: {a},\n            limit: {b},', 1)
            self.assertNotEqual(proposed, self.loader)
            with self.assertRaises(ValueError):
                resources.check(proposed, self.abi)

    def test_future_fixed_constant_in_the_reserved_band_is_refused(self):
        with self.assertRaises(ValueError):
            resources.check(self.loader+'\nconst FUTURE_FRAME_SLOT: u64 = 1250;\n', self.abi)

    def test_observer_refuses_wrong_budget_or_missing_model_provenance(self):
        data = dict(lane='U71', scenario='native-workbench', console_band=[1200,1340],
                    console_demand=69, source_sha256={name:'pinned' for name in observer.SOURCES})
        with patch.object(observer.u, 'validate'):
            observer.validate(data, None)
            for change in [dict(console_band=[1065,1129]), dict(console_demand=141),
                           dict(source_sha256={}), dict(scenario='other')]:
                modified=copy.deepcopy(data)
                modified.update(change)
                with self.assertRaises(ValueError):
                    observer.validate(modified, None)


if __name__ == '__main__':
    unittest.main()
