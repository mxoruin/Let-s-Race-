"""Rebuild shared tree LOD index streams with libmeshoptimizer 0.20."""
import ctypes as c
from pathlib import Path
import struct
import math

lib = c.CDLL("libmeshoptimizer.so")
common = [c.c_void_p, c.c_void_p, c.c_size_t, c.c_char_p, c.c_size_t,
          c.c_size_t, c.c_size_t, c.c_float]
lib.meshopt_simplify.argtypes = common + [c.c_uint, c.c_void_p]
lib.meshopt_simplifySloppy.argtypes = common + [c.c_void_p]
lib.meshopt_simplify.restype = lib.meshopt_simplifySloppy.restype = c.c_size_t
root = Path(__file__).resolve().parents[1] / "crates/game_app/sakura"


def reduce_part(indices, vertices, ratio):
    n = len(indices)
    # Sloppy simplification can select any vertex in a grid cell. Give
    # it only the current material, including for the representative UV.
    ids = list(dict.fromkeys(indices))
    local = {j:i for i,j in enumerate(ids)}
    part = b"".join(vertices[32*j:32*j+32] for j in ids)
    src = (c.c_uint * n)(*(local[i] for i in indices))
    dst = (c.c_uint * n)()
    goal = max(3, round(n * ratio / 3) * 3)
    args = (dst, src, n, part, len(ids), 32, goal, c.c_float(0.25))
    count = lib.meshopt_simplify(*args, 0, None)
    if count > goal * 1.15:
        count = lib.meshopt_simplifySloppy(*args, None)
    assert 0 < count <= n and count % 3 == 0
    reduced = [ids[i] for i in dst[:count]]
    # Keep extremal triangles so silhouette bounds and ground contact match.
    points = list(struct.iter_unpack("<8f", vertices))
    for axis in range(3):
        for fn in (min, max):
            i = fn(indices, key=lambda j: points[j][axis])
            if i not in reduced:
                start = indices.index(i)//3*3
                reduced.extend(indices[start:start+3])
    return reduced


def blossom_cards(indices, vertices, ratio):
    # Independent alpha quads must stay intact. Retain the outer silhouette,
    # then fill the largest spatial gaps first, in deterministic order.
    cards = [indices[i:i+6] for i in range(0,len(indices),6)]
    points = list(struct.iter_unpack("<8f", vertices))
    assert all(len(set(card))==4 for card in cards)
    centers = [tuple(sum(points[j][a] for j in set(card))/4 for a in range(3)) for card in cards]
    chosen = set()
    distances = [float("inf")]*len(cards)
    def add(i):
        chosen.add(i)
        for j, p in enumerate(centers):
            distances[j] = min(distances[j], math.dist(p, centers[i]))
    for axis in range(3):
        for fn in (min,max):
            add(fn(range(len(cards)),key=lambda i:fn(points[j][axis] for j in cards[i])))
    while len(chosen)<round(len(cards)*ratio):
        add(distances.index(max(distances)))
    return [j for i in sorted(chosen) for j in cards[i]]


for name in ("tree", "oak0", "oak1", "oak2"):
    data = (root / (name+".bin")).read_bytes()
    n, = struct.unpack_from("<I", data)
    vertices = data[4:4+n*32]
    parts = [[], []]
    for tri in struct.iter_unpack("<3H", data[4+n*32:]):
        leaf = struct.unpack_from("<f", vertices, 32*tri[0]+24)[0] < 4
        parts[leaf].extend(tri)
    output = bytearray()
    for ratio in (0.25, 0.055):
        if name=="tree":
            indices=blossom_cards(parts[1],vertices,0.42 if ratio==0.25 else 0.13)
            indices+=reduce_part(parts[0],vertices,0.18 if ratio==0.25 else 0.035)
        else:
            indices = sum((reduce_part(part, vertices, ratio) for part in parts), [])
        print(name, ratio, len(indices)//3)
        output.extend(struct.pack(f"<I{len(indices)}H", len(indices), *indices))
    (root / (name+".lod")).write_bytes(output)
