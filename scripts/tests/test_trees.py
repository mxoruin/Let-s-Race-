import math
import struct
import unittest
from pathlib import Path

ASSETS = Path(__file__).resolve().parents[2] / "crates/game_app/sakura"


class TreeAssets(unittest.TestCase):
    def test_distance_variants(self):
        for name in ("tree", "oak0", "oak1", "oak2"):
            base = (ASSETS / (name + ".bin")).read_bytes()
            n, = struct.unpack_from("<I", base)
            vertices = list(struct.iter_unpack("<8f", base[4:4+32*n]))
            full = (len(base)-4-32*n)//2
            data = (ASSETS / (name + ".lod")).read_bytes()
            for low, high in ((0.23, 0.27), (0.03, 0.08)):
                count, = struct.unpack_from("<I", data)
                self.assertEqual(count % 3, 0)
                self.assertTrue(low < count/full < high)
                indices = struct.unpack_from(f"<{count}H", data, 4)
                data = data[4+2*count:]
                for axis in range(3):
                    for fn in (min, max):
                        self.assertEqual(fn(p[axis] for p in vertices),
                                         fn(vertices[i][axis] for i in indices))
                for i in range(0, count, 3):
                    self.assertEqual(len({vertices[j][6]<4 for j in indices[i:i+3]}), 1)
                if name == "tree":
                    leaves = [i for i in indices if vertices[i][6]<4]
                    self.assertEqual(leaves, list(indices[:len(leaves)]))
                    self.assertEqual(len(set(leaves))*6, len(leaves)*4)
                    for j in range(0, len(leaves), 6):
                        self.assertEqual(len(set(leaves[j:j+6])), 4)
            self.assertFalse(data)

    def test_meshes(self):
        for name, triangles in zip(("tree", "oak0", "oak1", "oak2"),
                                   (7007, 3783, 2951, 7741)):
            with self.subTest(name=name):
                data = (ASSETS / (name + ".bin")).read_bytes()
                count, = struct.unpack_from("<I", data)
                end = 4 + 32 * count
                self.assertEqual(len(data), end + triangles * 6)
                vertices = list(struct.iter_unpack("<8f", data[4:end]))
                self.assertTrue(all(math.isfinite(x) for v in vertices for x in v))
                self.assertLess(abs(min(v[1] for v in vertices)), 0.01)
                self.assertTrue(6 < max(v[1] for v in vertices) < 9)
                parts = set()
                for face in struct.iter_unpack("<3H", data[end:]):
                    self.assertLess(max(face), count)
                    flags = {vertices[i][6] < 4 for i in face}
                    self.assertEqual(len(flags), 1)
                    parts.update(flags)
                self.assertEqual(parts, {True, False})

    def test_texture_dimensions(self):
        for name in ("bark", "blossom", "oak_leaf", "oak_trunk"):
            data = (ASSETS / (name + ".png")).read_bytes()
            self.assertEqual(struct.unpack_from(">II", data, 16),
                             (512 if name == "bark" else 1024, 1024))


if __name__ == "__main__":
    unittest.main()
