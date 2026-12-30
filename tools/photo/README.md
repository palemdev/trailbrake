# How to add things to the quality "Photo"

For the groups of [PHOTO-TRACKS.md](../../docs/PHOTO-TRACKS.md). [FORMATS.md](FORMATS.md) has the files and numbers. A group writes one **kit**, which makes shapes, and for each track one file of **places**. It edits nobody else's files, and never `lib/`: if something is missing there, tell the coordinating thread.

## Try it

[kits/example.py](kits/example.py) makes a bench. Save this as `tools/photo/places/moewenkai/example.py`, and don't commit it:

```python
KITS = ("example",)            # the kits that it takes shapes from

def place(land):
    return [land.put("example/bench", d, 1, back=1.5) for d in range(1000, 1040, 5)]
```

```bash
C=~/.cache/trailbrake
tools/photo/build content/tracks/moewenkai $C/photo-track/scans:$C/photo-tracks/scans $C/photo-tracks/work \
    $C/photo-tracks/work/out/moewenkai-example $C/photo-track/venv/bin/python --only example
```

- **`--only` builds just your groups,** in 3 to 5 s. Other groups' places are missing then, but the land is the same. `--only example,grass` adds the lawn.
- **WORK (the third) is shared by all agents,** and OUT (the fourth) is your own. A kit is made anew only if its script, the parts of `lib` that it uses, or its scans have changed. So nobody makes the trees again, which take a minute.
- **OUT** gets the files for the game, `report.txt` with your triangles, sheets and places, and `map.png`, on which each group has a colour.
- **To see it,** copy a game's `content` folder to one of your own, put OUT's three `plants.*` files into its `photo/TRACK` and `surfaces.images` into its `photo`, and draw with `tools/offscreen --beside GAME --content FOLDER ...` and `SDL_AUDIO_DRIVER=dummy`. The game is in `~/.cache/trailbrake/photo-tracks/game`, and its README has the commands. Without `surfaces.images`, right in the content's `photo` folder and not in the track's, there is no Photo on this track.

## A kit

`make(k)` returns shapes by name, each as three: from near, from further away, and from afar. The last ones may be `None`, and then nothing is drawn there. `whole`, `low` and `same` of `lib/solids.py` do that for you.

- **In m, front to -y,** which is where the track is. x goes along it, z up. The foot is at 0, and walls go down to `FOOT`, since land is never level.
- **`Solids(k)`** has `face`, `box`, `beam`, `log`, `mound`, `gable`, `window` and `model`, which takes an object of a scan and thins it to so many triangles. Corners of a face go counterclockwise as seen from outside, for the drafts in Blender. The game draws both sides, and lights each by its corners' normals.
- **`Growing(k)`** in `lib/growing.py` has trees, low plants and cards of grass.
- **Chance** is `k.rng`, after `k.dice(NUMBER)`. Never take other chance or the time, or a build differs from the last one.
- **`fine`:** the middle shape should have a quarter of the triangles or fewer. Only something as simple as the bench can't save that much.

**Shared surfaces first.** `k.surface("rust")` is one of [surfaces.txt](surfaces.txt), and costs no sheet. `surfaces.jpg` in WORK shows them all. Its size on a wall is right by itself. Its colour is `k.colour("rust")`, or a paint of [colours.txt](colours.txt), to which all keep: `k.colour("NAME", 0.8)` is a fifth darker. The track's `land.py` needs `SURFACES = True`, as the two new ones have.

**Sheets of your own** are few, since a track can have 128, and 60 of them are ground and shared surfaces. The build refuses a kit that uses more than this:

| Kits | Sheets |
|---|---|
| `trees` | 20 |
| `grass` | 2 |
| `people` | 4 |
| `barriers` | 2 |
| `stands` | 3 |
| `service` | 3 |
| `paddock` | 2 |
| `windows` | 4 |
| `boats` | 4 |
| `slopes` | 3 |
| any other | 2 |

They come from `k.painted_scan("old_planks_02", "Diffuse.jpg")` for a surface, `k.scan(...)` for what a model of Poly Haven has on it, or `k.add_sheet(pixels, alpha)`. There the colour `(1, 1, 1)` leaves the scan as it is. New scans go to `~/.cache/trailbrake/photo-tracks/scans/NAME`, and each file with its address, SHA-256 and licence into `tools/photo/sources/NAME.txt`, your group's own list.

## Places

`place(land)` returns rows. `d` is in m along the track, `side` is 1 for left and -1 for right, and `back` is how far behind the wall.

| Call | Gives |
|---|---|
| `land.put(name, d, side, back, turn=0, size=1, along=0, reach=0)` | One thing with its front to the track, turned by degrees. |
| `land.rows(kind, xy, size, sunk, turn, bright, reach)` | Many at once, at places of the world. `turn` is in rad, and by chance if left out. |
| `land.kind("trees/fir_a")`, `land.kinds("trees/fir_")` | The number of a shape, or of all that begin so |
| `land.beside(d, side, back)` | A place, the way along the wall, and the way from it |
| `land.scattered(step)` | A place by chance in each square of so many m |
| `land.height(xy)`, `lowest(xy, reach)`, `slope(xy)` | Exact heights, on banks too |
| `land.is_made_of(xy, "grass", "paving")` | What the ground is there |
| `land.behind`, `depth`, `stands_on`, `sight` | Grids of 2 m, read with `land.cell_of(xy)`: m behind the wall, m into the forest, what the scene has, where cameras look |
| `land.old("windows")` | The track's own things of a sort that kits may replace, each with `kind`, `foot`, `turn`, `size`, `colour`, `house` and `side`. `land.old("houses")` has the houses. `lib/land.py` says more. |
| `land.vine_rows()`, `land.scene["lamps"]` | The feet of the vines, and any section of the `.scene` file |
| `land.fitting(rows)` | Leaves out what the build would refuse. Only for plants by chance. |

- **On a slope** things stay upright. Give `reach`, half their width, and the foot is on the lowest land below. Make long things of short pieces.
- **`clear(land)`,** if your file has it, keeps plants of the land's plan away: `land.keep_free(xy, reach)`.
- **Forest, lawn and the like** are in `lib/planting.py`. `places/falkenbruch/sites.py` shows places with many things.

**The ground.** A places file may have `ground(paint)`, also without `place`. It paints cobbles, sand, fields and meadow on grass and paving, never on the road, its kerbs or gravel.

| Call | Paints |
|---|---|
| `paint.area(points, kind, soft=1.5, colour=None, way=None, much=1.0)` | What is inside of these x, y in the world |
| `paint.line(points, wide, kind, ...)` | A path |
| `paint.beside(from_m, to_m, side, near, far, kind, ...)` | A strip along the lap, `near` to `far` m behind the wall |

- **`kind`** is one of `MAP` in the track's `land.py`, four at most: its sheet or `None`, m of ground in a sheet, relief in m, roughness, colour, and maybe `"slabs"` for the joints of paving. `None` as a kind gives the game's own ground back.
- **`soft`** is how wide the edge is in m, `colour` is linear and replaces the kind's own, `much` is the share, and `way` turns the sheet, in degrees from x towards y, in steps of 5.6.
- **Later calls lie over earlier ones,** groups by the alphabet. `--only` still paints all groups' ground.
- **How fine it is:** `wide` / (992 * `tiles`) m, so 0.7 m for 1400 m and 2 m for 4096 m. Beyond its square, the map is mirrored. It takes 2 sheets with `tiles` 1 and 8 with 2.

**Panes.** `GLASS_SHEETS = (0, 1)` at the top of a kit says that its first two sheets have panes: alpha 1 is a frame, 0.75 is glass, which then mirrors the sky over what the sheet shows, and below 0.5 there is a hole.

**In place of the track's own.** `REPLACES` in the track's `land.py` names what the kits bring anew: `people`, `stands`, `rails` (with concrete), `tyres` (with belts), `fences`, `windows` (with doors, frames, sills, shutters and boxes, but not those of modern houses, of large single buildings, and of walls that nobody sees from the road), `shops` (fronts, panes, their doors, awnings, boards and signs), `street` (lamps), `boats` (not the freighters), `yards` (containers), `beach` (huts), `gardens` (fences, hedges, bushes and beds, but not the lawn), `chapel` and `vines` (with the bare soil below them). The wall behind a window or a shop is whole. `land.old(NAME)` has the places of the last nine, and a kit of a sort has to cover all of them. The game no longer draws the track's own ones of a sort once something of it is placed: by the group of that name for the first two, and for the others of a shape that a places file names, such as `STANDS_IN = {"barriers/rail*": "rails"}`, where `*` is for all that begin so. `--only` counts just the groups that it builds.

**What lies flat on a wall**, such as windows, a places file names with `FLAT_ON_WALLS = ("windows/*",)`. The game then leaves such a place out once the camera is well behind the wall, and out of all shadow maps. That saves the processor most of its work with thousands of them. Only name shapes that turn their back (+y) to a wall, which hides them from behind, and whose shadow nobody misses: frames and shutters, but not balconies or awnings.

**A lawn that costs less** is `planting.lawn(land, word="thinning")` with `THIN_OUT = ("grass/thinning_*",)` in the places file. From 15 m on it has a third of the cards, each 1.4 times as wide, and it ends where any lawn does. That saves about a third of the lawn's time on the graphics card. `THIN_OUT` tells the game to end shapes that have one for afar, so they need all three and are at most 1 m high.

**Barriers named in `STANDS_IN`** may stand at the wall, but only where the track has its own of that sort, with face and top within 5 cm of it. For the face of rails and concrete, the wall that a car touches counts as well, which in bends is a little beside the drawn one. `land.faces` has the faces as the game draws them, and `land.upright` all upright ones. The build writes each one that is off into `refused.txt` in OUT.

**The start gantry** of the Rabenkamm has a leg before the wall. `STANDS_IN = {"stands/gantry": "gantry"}` in a places file lets that shape pass, if its place, the middle between its feet, is within 10 cm of the old one's, and what is before the wall is within 60 cm of an old foot. `land.own["gantry"]` has the feet, left and right.

## What the build refuses

It names the group, the shape and the place. Move the thing, and never work around it.

- **Before a wall:** anything more than 20 cm high, up to 4.5 m, where a car may get to. Grass on grass may be 70 cm high. Leaves may reach 30 cm through a wall's face, and solid things 12 cm.
- **Inside a building** of the track's own scene. It doesn't know the houses that kits make.
- **Before a camera beside the track:** what hides cars from it over more than 8 m of the lap.
- **Too much:** more sheets than your budget, or for the game more than 128 sheets, 512 shapes, 200,000 places, 60 MB of shapes, or 33,000 triangles in one shape.

It doesn't see things inside each other, or in the air. Look at pictures.

## Keep to your budget

Your ms are in the plan, and only measuring tells them. Until then look at `report.txt`: the whole first track has 97,000 places, 63 sheets and 179,000 triangles in its near and middle shapes. Many small places cost the processor most: better one shape with ten tufts than ten places.
