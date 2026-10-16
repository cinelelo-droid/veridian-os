"""Prompt observations must come from actual text outside complete diagnostics."""
import importlib
import unittest
m=importlib.import_module('u62_prompt_observer')
class PromptTests(unittest.TestCase):
    def test_plain_and_interleaved_original_offsets(self):
        for raw in [b'prefix veridian> ',b'prefix veridi[registry] Received IPC! op=OP_REGISTER\r\nan> ',b'prefix v[D3] vfs server: mount ok\r\neridian> ']:
            span=m.prompt_span(raw);self.assertEqual(span,(7,len(raw)));self.assertEqual(raw[span[0]:span[0]+1],b'v');self.assertIsNone(m.prompt_span(raw,span[0]+1))
    def test_diagnostic_only_or_unknown_text_cannot_supply_prompt_bytes(self):
        for raw in [b'[registry] veridian> \n',b'[unknown] veridian> \n',b'[registry] veridian> ',b'v[D3] eridian> \n',b'veri[unknown] event\n dian> ',b'veridi[registry] partial an> ',b'veridiOTHERan> ']:self.assertIsNone(m.prompt_span(raw),raw)
    def test_incomplete_diagnostic_waits_for_real_suffix(self):
        prefix=b'veri[CONSOLE] trace';self.assertIsNone(m.prompt_span(prefix));self.assertIsNone(m.prompt_span(prefix+b'\n'));self.assertEqual(m.prompt_span(prefix+b'\ndian> '),(0,len(prefix)+7))
if __name__=='__main__':unittest.main()
