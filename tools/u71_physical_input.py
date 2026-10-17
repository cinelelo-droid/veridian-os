"""Complete US ASCII key mapping and bounded Set-2 injection plans for QEMU.

Make/break costs three Set-2 bytes per physical key; a Shift pair costs three
more. A plan uses at most12 of QEMU10's16 queue bytes before model acceptance.
"""
PLAIN = {' ': 'spc', '\n': 'ret', '\r': 'ret', '-': 'minus', '=': 'equal',
         '.': 'dot', ',': 'comma', '/': 'slash', ';': 'semicolon', "'": 'apostrophe',
         '[': 'bracket_left', ']': 'bracket_right', '\\': 'backslash', '`': 'grave_accent'}
SHIFT = {'~': 'grave_accent', '!': '1', '@': '2', '#': '3', '$': '4', '%': '5',
         '^': '6', '&': '7', '*': '8', '(': '9', ')': '0', '_': 'minus', '+': 'equal',
         '{': 'bracket_left', '}': 'bracket_right', '|': 'backslash', ':': 'semicolon',
         '"': 'apostrophe', '<': 'comma', '>': 'dot', '?': 'slash'}


def physical_key(char):
    if len(char) != 1:
        raise ValueError('one ASCII character required')
    if 'A' <= char <= 'Z':
        return char.lower(), True
    if 'a' <= char <= 'z' or '0' <= char <= '9':
        return char, False
    if char in SHIFT:
        return SHIFT[char], True
    if char in PLAIN:
        return PLAIN[char], False
    raise ValueError(f'unsupported physical character: {char!r}')


def batches(value):
    """Yield (accepted prefix length, physical keys, Set-2 upper bound).

    Four plain characters or two shifted characters fit; mixed batches retain
    the same12-byte bound. The caller waits for model acceptance after each.
    """
    keys = []
    cost = 0
    for at, char in enumerate(value):
        key = physical_key(char)
        needed = 6 if key[1] else 3
        if cost + needed > 12:
            yield at, tuple(keys), cost
            keys, cost = [], 0
        keys.append(key)
        cost += needed
    if keys:
        yield len(value), tuple(keys), cost
