import io, re

s = io.open('init/src/main.rs', encoding='utf-8').read()

# Match shell_write_str( ... &raw const *b"...", ... , N ) across the file.
# The literal may span source lines via Rust implicit continuation? No —
# byte literals are single-line. Pattern: *b"<body>" ... <count>,
# Allow the 'as *const u8,' wrapper and whitespace between.
pat = re.compile(
    r'\*b"((?:[^"\\]|\\.)*)"\s*(?:as \*const u8\s*,)?\s*(\d+)\s*,',
    re.S,
)

def decoded_len(body: str) -> int:
    # Decode Rust byte-string escapes we emit: \r \n \t \\ \' \xNN
    out = 0
    i = 0
    while i < len(body):
        c = body[i]
        if c != '\\':
            out += 1
            i += 1
            continue
        nxt = body[i+1]
        if nxt in 'rtn0':
            out += 1; i += 2
        elif nxt == '\\' or nxt == "'" or nxt == '"':
            out += 1; i += 2
        elif nxt == 'x':
            out += 1; i += 4
        else:
            out += 1; i += 2
    return out

bad = []
for m in pat.finditer(s):
    body, count = m.group(1), int(m.group(2))
    real = decoded_len(body)
    if real != count:
        line = s[:m.start()].count('\n') + 1
        bad.append((line, real, count, body[:70]))

print(f'{len(bad)} mismatched literal/count pairs')
for line, real, count, body in bad:
    print(f'  line {line}: literal={real}B but count={count} :: {body!r}')
