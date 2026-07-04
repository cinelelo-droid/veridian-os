import struct
import json
import os

shape = [16, 16]
num_elements = shape[0] * shape[1]

header_dict = {
    "test_weight": {
        "dtype": "F32",
        "shape": shape,
        "data_offsets": [0, num_elements * 4]
    },
    "__metadata__": {"format": "pt"}
}
json_str = json.dumps(header_dict)

padding = (32 - ((8 + len(json_str)) % 32)) % 32
if padding:
    json_str += " " * padding

json_bytes = json_str.encode('utf-8')
header_size = len(json_bytes)

# Save to target directory which is used by create-disk.ps1
os.makedirs("target", exist_ok=True)
with open("target/dummy.safetensors", "wb") as f:
    f.write(struct.pack("<Q", header_size))
    f.write(json_bytes)
    f.write(struct.pack("<f", 1.0) * num_elements)
