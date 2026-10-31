Recovered unattached VeridianOS Git objects

blobs/ contains recoverable file contents no longer attached to a named branch or file path. Each filename is its original Git blob SHA-1.
trees/ preserves recoverable directory snapshots, named by their original Git tree SHA-1. A .veridian-recovery-missing.json file records any unavailable temporary commit-message files.
