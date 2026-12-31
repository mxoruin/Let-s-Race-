"""Merge the three DJMaesen oak hierarchies into three indexed meshes."""
import json
import struct
import sys
from pathlib import Path

out = Path(__file__).resolve().parents[1] / "crates/game_app/sakura"
with open(sys.argv[1],"rb") as f:
    f.seek(12)
    doc = json.loads(f.read(struct.unpack("<I4x",f.read(8))[0]))
    f.read(8)
    data = f.read()

def stream(index,fmt):
    a = doc["accessors"][index]
    v = doc["bufferViews"][a["bufferView"]]
    start = v.get("byteOffset",0)+a.get("byteOffset",0)
    stride = v.get("byteStride",struct.calcsize(fmt))
    for i in range(a["count"]):
        yield struct.unpack_from(fmt,data,start+i*stride)

def transform(p,m,w):
    return tuple(sum(m[4*j+k]*v for j,v in enumerate((*p,w))) for k in range(3))

def walk(index, parents):
    node=doc["nodes"][index]
    matrices=([node["matrix"]] if "matrix" in node else [])+parents
    if "mesh" in node:
        yield node,matrices
    for child in node.get("children",[]):
        yield from walk(child,matrices)

for variant, root in enumerate(doc["nodes"][2]["children"]):
    vertices, indices, lookup = [], [], {}
    for node,matrices in walk(root,[]):
        p = doc["meshes"][node["mesh"]]["primitives"][0]
        a = p["attributes"]
        rows = list(zip(stream(a["POSITION"],"<3f"),stream(a["NORMAL"],"<3f"),
                        stream(a["TEXCOORD_0"],"<2f"),strict=True))
        for i, in stream(p["indices"],"<I"):
            xyz,n,(u,v) = rows[i]
            for m in matrices:
                xyz,n = transform(xyz,m,1),transform(n,m,0)
            center=doc["nodes"][root]["matrix"][12:15]
            xyz=tuple(x-c for x,c in zip(xyz,center))
            key = (*xyz,*n,u if p["material"] else u+8,v)
            if key not in lookup:
                lookup[key] = len(vertices)
                vertices.append(key)
            indices.append(lookup[key])
    low, high = min(p[1] for p in vertices),max(p[1] for p in vertices)
    scale = (6.6+variant)/(high-low)
    with (out / f"oak{variant}.bin").open("wb") as f:
        f.write(struct.pack("<I",len(vertices)))
        for x,y,z,*rest in vertices:
            f.write(struct.pack("<8f",x*scale,(y-low)*scale,z*scale,*rest))
        f.write(struct.pack(f"<{len(indices)}H",*indices))
    print(variant,len(vertices),len(indices)//3,low,high)

for i,name in [(0,"oak_trunk"),(3,"oak_leaf")]:
    v=doc["bufferViews"][doc["images"][i]["bufferView"]]
    start=v["byteOffset"]
    (out/(name+".png")).write_bytes(data[start:start+v["byteLength"]])
