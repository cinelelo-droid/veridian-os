#!/usr/bin/env python3
"""Bound selected emitted x86_64 stack reservations; not a whole-program stack proof."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

LIMITS = {'console::creative_suite::action':768,'console::creative_suite::run':256,'console::creative_suite::handle':256,'console::creative_suite::activate':256,'console::creative_suite::secondary':512, '<console::contact_book::Book>::import':768,'<console::pixel_studio::Studio>::draw':384,'<console::text_pipeline::Pipeline>::build':256,'<console::worksheet::Parser>::atom':192,'<console::worksheet::Sheet>::recalculate':256,'<console::data_digest::Digest>::load':768, 'console::essentials::action':768, 'console::essentials::run':512,
          'console::essentials::handle':256, 'console::essentials::activate':256,
          'console::essentials::secondary':512, '<console::finance::Finance>::calculate':384,
          '<console::calendar::Agenda>::import':512, 'console::productivity::action':768, 'console::productivity::apply':1024,
          'console::productivity::handle':128, 'console::productivity::activate':256,
          'console::desktop_preset::parse':1024, '<console::json_tree::Parser>::value':384,
          '<console::note_merge::Merge>::accept':512, 'console::graphics::route_inputs':1536,
          'console::workbench::run':128}


def reservations(assembly):
    frames = {}; name = None
    for line in assembly.splitlines():
        symbol = re.match(r'[0-9a-f]+ <(.*)>:', line)
        if symbol:
            name = symbol[1]; frames[name] = 0
        amount = re.search(r'sub\s+\$0x([0-9a-f]+),%rsp', line)
        if amount and name is not None:
            frames[name] += int(amount[1], 16)
    return frames


def validate(frames):
    for name, limit in LIMITS.items():
        if name not in frames or frames[name] > limit:
            raise ValueError(f'{name}: reservation {frames.get(name)} > bound {limit}, or symbol missing')
    return {name:dict(reservation=frames[name],bound=limit) for name,limit in LIMITS.items()}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--elf',required=True);parser.add_argument('--output',required=True)
    args=parser.parse_args();elf=Path(args.elf)
    assembly=subprocess.check_output(['objdump','-d','-C',str(elf)],text=True)
    result={'elf_sha256':hashlib.sha256(elf.read_bytes()).hexdigest(),
            'scope':'Selected emitted local stack reservations only; excludes register saves, return addresses and complete call-chain proof.',
            'frames':validate(reservations(assembly)),'verdict':'PASS'}
    Path(args.output).write_text(json.dumps(result,indent=2)+'\n')
    print('U75 emitted stack-reservation controls: PASS')


if __name__=='__main__':main()
