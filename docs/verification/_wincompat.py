r"""Shared Windows compatibility shim for the docs/verification generators.

The generators were written on the Linux CI host. Two host differences
break them on Windows without changing any assertion:

  * `#[path="..."]` attributes embedded in generated Rust must not carry
    Windows backslashes — rustc reads `\U`, `\l`, ... as invalid escapes
    and the generated harness does not compile. `rust_paths()` rewrites
    every path attribute to forward slashes, which rustc accepts on both
    hosts (and which is byte-identical to the Linux output).
  * Python's default text codec here is cp1252, not UTF-8: every
    `read_text`/`write_text` in these scripts therefore carries an
    explicit `encoding="utf-8"` (the codec it already got on Linux), so
    the sliced kernel sources stay intact and the emitted Rust stays
    valid UTF-8.
"""
import re

_PATH_ATTR = re.compile(r'#\[path="([^"]*)"\]')


def rust_paths(code):
    """Forward-slash every `#[path="..."]` attribute in generated code."""
    return _PATH_ATTR.sub(lambda m: '#[path="%s"]' % m.group(1).replace("\\", "/"), code)
