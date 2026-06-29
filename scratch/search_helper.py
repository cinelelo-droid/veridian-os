import sys
import re

def search_in_file(filepath, pattern):
    regex = re.compile(pattern, re.IGNORECASE)
    with open(filepath, 'r', encoding='utf-8', errors='ignore') as f:
        for line_num, line in enumerate(f, 1):
            if regex.search(line):
                print(f"{line_num}: {line.strip()}")

if __name__ == '__main__':
    search_in_file(sys.argv[1], sys.argv[2])
