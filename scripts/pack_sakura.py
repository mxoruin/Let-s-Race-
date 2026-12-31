"""Pack Jogoss' Sakura Tree 01 GLB for the native instanced renderer."""
import json
from pathlib import Path
import struct
import sys

out = Path(__file__).resolve().parents[1] / "crates/game_app/sakura"
out.mkdir(exist_ok=True)
with open(sys.argv[1], "rb") as f:
    magic, version, _, size, kind = struct.unpack("<4sIII4s", f.read(20))
    assert (magic, version, kind) == (b"glTF", 2, b"JSON")
    doc = json.loads(f.read(size))
    assert f.read(8)[4:] == b"BIN\0"
    data = f.read()

def stream(index, fmt):
    a = doc["accessors"][index]
    v = doc["bufferViews"][a["bufferView"]]
    start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    stride = v.get("byteStride", struct.calcsize(fmt))
    for i in range(a["count"]):
        yield struct.unpack_from(fmt, data, start + i * stride)

vertices, indices = [], []
for part, name in enumerate(["bark", "blossom"]):
    p = doc["meshes"][part]["primitives"][0]
    a = p["attributes"]
    assert p["material"] == part and p["mode"] == 4
    unique = {}
    source = list(zip(stream(a["POSITION"], "<3f"), stream(a["NORMAL"], "<3f"),
                      stream(a["TEXCOORD_0"], "<2f"), strict=True))
    for (i,) in stream(p["indices"], "<I"):
        (x,y,z), (nx,ny,nz), (u,v) = source[i]
        # Z-up to Y-up. Bark wraps so shift it an integer to flag the material.
        assert part or u + 8 > 4
        record = struct.pack("<8f", x*.16,z*.16,-y*.16,nx,nz,-ny,u if part else u+8,v)
        if record not in unique:
            unique[record] = len(vertices)
            vertices.append(record)
        indices.append(unique[record])
    image = doc["bufferViews"][doc["images"][part]["bufferView"]]
    start = image["byteOffset"]
    (out / (name+".png")).write_bytes(data[start:start+image["byteLength"]])
assert len(indices) == 21021
(out / "tree.bin").write_bytes(struct.pack("<I",len(vertices)) + b"".join(vertices)
                               + struct.pack(f"<{len(indices)}H", *indices))
print(len(vertices), "vertices", len(indices)//3, "triangles", (out/"tree.bin").stat().st_size, "bytes")
