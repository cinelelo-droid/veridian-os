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
    if not (0 <= low < high <= agent_floor):
        raise ValueError('console reserve must precede agent idx1')
    # U71: legacy1200/1300 probes execute in the extracted bootcheck CNode.
    # Survey every live domain's INIT-root staging band, not an ordering heuristic.
    domains = re.findall(r'elf_name:\s*"([^"]+)".*?stage_span:\s*SlotSpan\s*\{\s*base:\s*(\d+),\s*limit:\s*(\d+)', loader, re.S)
    checked = []
    for name, start, end in domains:
        if name == 'console.elf':
            continue
        start, end = int(start), int(end)
        if low < end and start < high:
            raise ValueError(f'console collides with {name} staging')
        checked.append({'domain':name, 'band':[start,end]})
    # Fixed control/service slots are live alongside staging frames.
    # Include console's own control caps; exclude only stage-span `base`,
    # whose complete interval was checked above.
    fixed = [(name,value) for name,value in re.findall(r'(\w*(?:slot|base)):\s*(\d+)', loader)
             if name != 'base']
    constants = re.findall(r'const\s+(\w+):\s*u64\s*=\s*(\d+)\s*;', loader)
    for name, value in fixed + constants:
        if low <= int(value) < high:
            raise ValueError(f'console collides with fixed INIT-root consumer {name}={value}')
    if any(low <= slot < high for slot in agent_slots):
        raise ValueError('console collides with agent memory authority')
    return {'console_band':console, 'shell_band':shell, 'first_agent_floor':agent_floor,
            'agent_memory_slots_checked':len(agent_slots), 'domain_bands_checked':checked,
            'fixed_numeric_consumers_checked':len(fixed + constants), 'disjoint':True}


def main():
    loader = (ROOT / 'init/src/loader.rs').read_text()
    abi = (ROOT / 'shared/src/syscall_abi.rs').read_text()
    result = check(loader, abi)
    # The initial failed proposal must be rejected by this same source-derived check.
    source_band = 'base: 1140,\n            limit: 1340,'
    bad = loader.replace(source_band, 'base: 1065,\n            limit: 1129,', 1)
    if bad == loader:
        raise ValueError('negative reserve fixture no longer matches; update it explicitly')
    try:
        check(bad, abi)
    except ValueError:
        result['initial_collision_proposal_refused'] = True
    else:
        raise AssertionError('colliding reserve accepted')
    for proposed in [(1339,1400),(1490,1510),(1130,1201),(1439,1450)]:
        bad = loader.replace(source_band, f'base: {proposed[0]},\n            limit: {proposed[1]},', 1)
        try:
            check(bad,abi)
        except ValueError:
            pass
        else:
            raise AssertionError(f'colliding reserve accepted: {proposed}')
    result['negative_bands_refused'] = 5
    print(json.dumps(result, indent=2))

if __name__ == '__main__':
    main()
