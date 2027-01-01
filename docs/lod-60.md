# Scenery detail, build 60

The main camera chooses one mesh for both views. Trees and cliffs move to medium detail beyond 92 m, then distant detail beyond 194 m. Returning inside 178 m or 82 m restores detail. Trees use their original bounds. Cliffs use distance to the nearest point of the chunk bounds and keep all 25 vertices on each shared vertical edge.

| Mesh | Near triangles | Medium | Far |
|---|---:|---:|---:|
| Sakura | 7007 | 1776 | 374 |
| Oak 0 | 3783 | 948 | 181 |
| Oak 1 | 2951 | 740 | 156 |
| Oak 2 | 7741 | 1934 | 376 |
| Cliff, 128 columns | 6144 | 1560 | 420 |
| Cliff, 256 columns | 12288 | 3096 | 804 |

The build embeds only extra tree index streams. To regenerate, make libmeshoptimizer 0.20 available to the system loader and run `python3 scripts/tree_lods.py`, followed by `python3 -B -m unittest scripts.tests.test_trees`. Runtime uses the original vertex data and textures. Blossom cards remain whole and expand inside the canopy bounds to compensate for thinning.

Street-facing buildings use the existing district windows. Medium detail keeps the same seeded window lighting and replaces a 60-triangle steel frame with its ten front triangles. Far towers retain the facade palette. The skyline and rear buildings keep their simpler models. City submissions can use one more draw per view. The solo vehicle always stays close to the camera and uses the existing vehicle meshes.

Run `python3 scripts/capture.py --seconds 6 --drive-probe --verify-preload --verify-shadows --max-mean-ms 180` on the installed preview. The LR_LOD line counts active tree and cliff instances before visibility checks. Its triangle totals exclude the city, vehicle and other meshes.
