import math
import struct
import unittest
from pathlib import Path

ASSETS = Path(__file__).resolve().parents[2] / "crates/game_app/sakura"


class TreeAssets(unittest.TestCase):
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
