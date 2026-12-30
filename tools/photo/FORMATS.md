# What the groups of docs/PHOTO-TRACKS.md share

Whoever wants to change something here asks the thread that coordinates, since others build on it.

## Files that the game reads

- `content/photo/sky.images` is for all tracks.
- `content/photo/surfaces.images` is for all tracks that use the shared surfaces: the sheets 12 to 59, once, in the format of the other images. Such a track's own `plants.images` leaves them out, and the game puts them between.
- `content/photo/TRACK/plants.images`, `plants.shapes` and `plants.places` are for one track. TRACK is the name of its file without `.track`. The formats inside stay as they are, but for one number:
- The first row of `plants.places` is -1, the track's length, whether the plants are all there are, and whether the sheets 12 to 59 are the surfaces of `surfaces.txt`: 1 or 0. With 1 the game takes their alpha as height, not as holes, and puts them on walls, and the kits begin at 60. With 0, as on the first track, the sheets from 12 on belong to the kits, and walls get no scans.
- The fifth number of that row says what of the track's own scene Photo leaves out, since the kits bring it anew. It is a sum: 1 people, 2 rails and concrete, 4 stands, gantry, bridges, posts and boards, 8 tyre walls with their belts, 16 fences, 32 windows and doors, 64 shop fronts, awnings and signs of shops, 128 street lamps and other furniture of streets and squares, 256 boats, 512 containers and what stands in the port and the shipyard's yard, 1024 beach huts and what stands on the beach, 2048 hedges and garden fences, 4096 the Rabenkamm's chapel, 8192 vines with the bare soil below their rows. 0 leaves out nothing. Only the drawing changes: what a car hits stays as it is.
- The sixth number of that row is the first layer of the map of the land in `plants.images`, or 0 without a map. The map says where cobbles, slabs, sand, fields and meadow lie. It is the last 2 or 8 layers of the file, weights first and then colours, in BC7, and they count among the 128 sheets. The numbers of `MAP` in the track's `land.py` are in the edge of its first layer: middle and width in m, and for each of up to four kinds its sheet, m of ground in a sheet, relief, roughness and colour. A kind may use the ground's sheets 8, 10 and 11, which nothing else reads on these tracks, or a shared surface.
- The seventh number of that row is the first sheet with panes in `plants.images`, and the eighth how many there are. They lie together, after all others and before the map. On them alpha 1 is a frame, 0.75 is glass, and below 0.5 there is a hole. The game refuses the file if a map or panes don't fit into it.
- The eighth number of a place is 0, 1 or 2, and the game takes no other.
  - 1: the shape lies flat on a wall, with its back (+y) to it. Such a place isn't drawn once the camera is behind the wall by 0.5 m and 35% of its distance, and it is in no shadow map. A group asks for it with `FLAT_ON_WALLS = ("windows/*",)` in its places file.
  - 2: the shape is a lawn with a thinner third shape. That one takes over 15 m away, and gets thinner and ends where any lawn does. Without the 2, a shape that has a third one is drawn however far away it is. It needs all three shapes, is at most 1 m high, and has the 2 in all of its places, or the game refuses the file. A group asks for it with `THIN_OUT = ("grass/thinning_*",)`.
  - In both, `*` is for all that begin so. The build writes the number itself, whatever `place` returns there, and refuses a shape that is in both.
- A track without a folder has the light and the sky of "Photo" and the plants of High, as today.

## Sheets, 128 at most for a track

| Number | What |
|---|---|
| 0 to 11 | The ground, as `ground.py` makes it now. Each track may have its own. |
| 12 to 43 | The 32 shared surfaces, in the order of `surfaces.txt` |
| 44 to 59 | More walls and roofs, for groups 12 and 13 |
| 60 and up | Those of the kits, numbered when they are joined |

- A track that uses no shared surfaces may leave out 12 to 59, and its kits begin at 12. The first track does so for now.
- A surface is RGB, coded as the screen's, 0.2 as bright on average in light as `AS_IT_IS` says, with its height as alpha. It repeats without a seam.

## Scans on walls

- `Vertex.surface` has the number of its sheet, 12 to 59, in the bits 16 to 23 while the share in the bits 24 to 31 is 0. 0 is none. Low, Medium and High don't look at it.
- The shader works out where on the wall a point is from its place in the world and the wall's direction. The scan gives structure, relief and dirt, and the vertex the colour, which Photo makes calmer.
- `surfaces.txt` has a row for each: number, name, how many m of the wall a sheet covers, how deep its relief is in m, and how rough it is from 0 to 1.
- `tones.txt` says what a surface makes of a wall's own colour: `paint` has faded in the sun and goes for each surface that isn't listed, `own` is clay, stone or timber, whose reds and browns stay, and a colour of `colours.txt` with a share is mixed in. `backend/shaders/scans.py` puts it into the shaders.

## Kits and places

- `tools/photo/kits/NAME.py` makes shapes and sheets, which it asks for by name. Joining gives the numbers.
- `tools/photo/places/TRACK/NAME.py` says where they stand. `tools/photo/places/TRACK/land.py` says what the land is: forest, meadow, clearing or town.
- `land.old(NAME)` in `tools/photo/lib/land.py` lists the track's own things that kits may replace. Its `building` says what the house of a window or door is. Large buildings have house numbers from 10000 on and churches from 20000, and neither is in `land.old("houses")`.
- `tools/photo/build TRACK SCANS WORK OUT [PYTHON]` makes anew what changed, joins all, and refuses a thing on the road, in a wall or before a camera.
