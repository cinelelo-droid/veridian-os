import sys

with open("init/src/main.rs", "r") as f:
    content = f.read()

content = content.replace(
    'if cnode_copy(CPTR_MINT_ENDPOINT, CPTR_ECHO_CSPACE_ROOT, CHILD_CSPACE_REGISTRY_SLOT) == u64::MAX { fail!("[init-tx] echo reg ep copy failed\\n"); }',
    'if cnode_mint(CPTR_REGISTRY_ENDPOINT, CPTR_ECHO_CSPACE_ROOT, CHILD_CSPACE_REGISTRY_SLOT, CAP_RIGHT_WRITE | CAP_RIGHT_GRANT, 0) == u64::MAX { fail!("[init-tx] echo reg ep mint failed\\n"); }'
)

content = content.replace(
    'if cnode_mint(CPTR_REGISTRY_ENDPOINT, 0, CPTR_MINT_ENDPOINT, CAP_RIGHT_WRITE, 0) == u64::MAX { fail!("[init-tx] reg mint send-only failed\\n"); }',
    '// Registry Endpoint minted directly into child CSpaces later'
)

content = content.replace(
    'if cnode_mint(CPTR_ECHO_ENDPOINT, 0, CPTR_MOVED_ENDPOINT, CAP_RIGHT_WRITE, 0) == u64::MAX { fail!("[init-tx] echo mint send-only failed\\n"); }\n    if cnode_copy(CPTR_MOVED_ENDPOINT, CPTR_ECHO_CSPACE_ROOT, ECHO_SENDONLY_ENDPOINT_SLOT) == u64::MAX { fail!("[init-tx] echo send-only ep copy failed\\n"); }',
    'if cnode_mint(CPTR_ECHO_ENDPOINT, CPTR_ECHO_CSPACE_ROOT, ECHO_SENDONLY_ENDPOINT_SLOT, CAP_RIGHT_WRITE, 0) == u64::MAX { fail!("[init-tx] echo mint send-only ep failed\\n"); }'
)

with open("init/src/main.rs", "w") as f:
    f.write(content)
print("Patched successfully.")
