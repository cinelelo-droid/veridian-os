#!/usr/bin/env python3
"""Check the current console reserve against actual loader and agent memory declarations."""
from pathlib import Path
import json
import re
ROOT = Path(__file__).resolve().parents[1]


def check(loader, abi):
    def plain(source):
        return re.sub(r'/\*.*?\*/|//[^\n]*', '', source, flags=re.S)
    loader, abi = plain(loader), plain(abi)
    def band(name):
        spec = loader.split(f'elf_name: "{name}"', 1)[1].split('grant_untyped:', 1)[0]
        return tuple(map(int, re.search(r'stage_span:\s*SlotSpan\s*\{\s*base:\s*(\d+),\s*limit:\s*(\d+)', spec).groups()))
    console, shell = band('console.elf'), band('shell.elf')
    def constant(name):
        return int(re.search(rf'const {name}:\s*u64\s*=\s*(\d+)', loader)[1])
    agent_floor = constant('FRAME_ALLOC_START') + constant('AGENT_FRAME_STRIDE')
    array = re.search(r'AGENT_MEM_UNTYPED_SLOTS:\s*\[u64;\s*\d+\]\s*=\s*\[(.*?)\];', abi, re.S)[1]
    agent_slots = list(map(int, re.findall(r'\d+', array)))
    low, high = console
    if not (shell[1] <= low < high <= agent_floor):
        raise ValueError('console reserve must follow the full shell reserve and precede agent idx1')
    if any(low <= slot < high for slot in agent_slots):
        raise ValueError('console collides with agent memory authority')
    return {'console_band':console, 'shell_band':shell, 'first_agent_floor':agent_floor,
            'agent_memory_slots_checked':len(agent_slots), 'disjoint':True}


def main():
    loader = (ROOT / 'init/src/loader.rs').read_text()
    abi = (ROOT / 'shared/src/syscall_abi.rs').read_text()
    result = check(loader, abi)
    # The initial failed proposal must be rejected by this same source-derived check.
    bad = loader.replace('base: 1440,\n            limit: 1500,', 'base: 1065,\n            limit: 1129,', 1)
    if bad == loader:
        raise ValueError('negative reserve fixture no longer matches; update it explicitly')
    try:
        check(bad, abi)
    except ValueError:
        result['initial_collision_proposal_refused'] = True
    else:
        raise AssertionError('colliding reserve accepted')
    print(json.dumps(result, indent=2))

if __name__ == '__main__':
    main()
