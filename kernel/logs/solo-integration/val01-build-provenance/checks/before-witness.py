import importlib.util
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock

spec=importlib.util.spec_from_file_location('old_baseline',Path(__file__).with_name('before-runner.py'))
baseline=importlib.util.module_from_spec(spec);spec.loader.exec_module(baseline)
class Before(unittest.TestCase):
 def test_existing_foreign_cache_cannot_be_the_campaign_target(self):
  with tempfile.TemporaryDirectory() as temp:
   directory=Path(temp);root=directory/'checkout';root.mkdir()
   (root/'rust-toolchain.toml').write_text('[toolchain]\nchannel="nightly-2026-09-02"\n')
   parent=directory/'shared-target';parent.mkdir();(parent/'foreign').write_text('foreign artifact')
   args=SimpleNamespace(output=directory/'output',target_dir=parent)
   def git(*args,**kwargs):return SimpleNamespace(stdout='abc\n' if args[0] in {'rev-parse','branch'} else '')
   with mock.patch.multiple(baseline,ROOT=root,git=git,compare=lambda:dict(refs={'solo-integration':'abc'}),sources=lambda:{'input':'1'*64}):
    campaign=baseline.Campaign(args)
   self.assertNotEqual(campaign.target,parent,'VAL-01: campaign directly consumes a pre-existing foreign build cache')
if __name__=='__main__':unittest.main()
