PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
BS = chr(92)

# The file is LF-only, so every real CR+LF pair lives inside a string
# literal where a "\r\n" escape was intended. Convert each to the
# 4-char escape text.
CRLF = chr(13) + chr(10)
count = data.count(CRLF)
data = data.replace(CRLF, BS + 'r' + BS + 'n')

open(PATH, 'wb').write(data.encode('utf-8'))
print('fixed CRLF-in-literal count:', count)
