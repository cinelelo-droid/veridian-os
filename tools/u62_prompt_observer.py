"""Match literal shell prompts across complete known diagnostic lines, preserving raw offsets."""
import importlib
import re
import select
import time
old=importlib.import_module('run-u50-tcg')
# D3 also prints during initial prompt delivery; all diagnostic bytes are excluded.
GAP=old.DIAGNOSTIC_GAP.replace('init|bootcheck','init|bootcheck|D3')
DIAGNOSTIC_LINE=re.compile(rb'\[[^\]\r\n]+\][^\n]*(?:\n|$)')
PROMPT=re.compile(GAP.join(re.escape(chr(b)) for b in b'veridian> ').encode('ascii'))

def prompt_span(raw,start=0):
    ranges=[m.span() for m in DIAGNOSTIC_LINE.finditer(raw)]
    for found in PROMPT.finditer(raw,start):
        if not any(a<=found.start()<b for a,b in ranges):return found.span()
    return None

class Session(old.Session):
    def expect(self,marker,start,seconds):
        if marker!=b'veridian> ':return super().expect(marker,start,seconds)
        end=time.monotonic()+seconds
        while True:
            span=prompt_span(self.data,start)
            if span is not None:return span[0]
            if self.process.poll() is not None:raise RuntimeError(f'QEMU exited {self.process.returncode}; waiting for prompt')
            if time.monotonic()>=end:raise TimeoutError(f'console bound waiting for literal prompt, offset={start}, bytes={len(self.data)}')
            if select.select([self.sock],[],[],min(.2,max(0,end-time.monotonic())))[0]:
                data=self.sock.recv(65536)
                if not data:raise RuntimeError('serial socket closed')
                self.data.extend(data);self.log.write(data);self.log.flush()
