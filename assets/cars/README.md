# The car's model

`roadster.glb` is the shape of Trailbrake's car. Claude made it for this project, with the script `roadster.py`, which builds everything from numbers. Nothing in it was taken from another model, a scan, a photograph or a generator, and it has no textures.

**Licence:** part of Trailbrake, all rights as the repository.

The car is our own invention: a small open two-seater with a hoop behind each seat. It has no badge, and it should stay free of anything that recalls a real make, such as a known grille, lamp or outline.

## What exists

| Now: the shape from outside | Later: the details and the cabin |
|---|---|
| Body with arches, sills, shut lines of bonnet, boot and doors, nose opening, slots, lamp housings, tail panel, diffuser, exhausts, mirrors and hoops | Stripes (material `stripe`, not in the file yet), door handles, fuel cap, vents, the insides of the lamps |
| Windscreen and lamp covers | |
| Wheels with tyre, rim, disc and caliper | Wheel nuts, finer spokes |
| `cabin`, `driver` and `steering_wheel` as plain stand-ins, to judge the proportions | The real tub, dashboard, seats, pedals, driver and steering wheel |
| Normals | Soft shade in corners, stored per vertex |

## Running it

It needs Blender, and was made with 5.3.0. It opens no window. From the repository's root:

```
blender --background --factory-startup --python assets/cars/roadster.py --
blender --background --factory-startup -t 6 --python assets/cars/roadster.py -- --out /tmp/car.glb --pictures target/m1
```

| Option | Meaning |
|---|---|
| `--out FILE` | Where to write the model. Without it, over `assets/cars/roadster.glb`. |
| `--pictures FOLDER` | Also draws the written file in grey, from seven sides and on one sheet. Takes minutes, on the processor. |
| `--views side,nose` | Only these pictures, and no sheet. Close views: `nose`, `tail`, `door`, `flank`, `cockpit`, `wheel`. |
| `--samples N`, `--size PERCENT` | Quality and size of the pictures. |

The same Blender gives the same bytes each time. Another version may thin out the triangles differently, so commit the file only when the shape changed: every version stays in the history.

| File in `modelling/` | What is in it |
|---|---|
| `dimensions.py` | Reads `content/cars/roadster.car`, and states the few numbers from the game's code with their source |
| `surface.py` | Subdivision, cuts along drawn lines, thinning, rolled edges |
| `shapes.py` | Bars, turned bodies, lofts |
| `body.py` | The skin: tables of places that it goes through, swellings, and the lines that cut it into panels |
| `fittings.py`, `wheels.py`, `cabin.py` | Everything else |
| `fit.py` | The checks |
| `pictures.py` | The grey pictures |

The skin is one Catmull-Clark surface with creases. It is cut into panels, and each border is rolled inwards. Panels get their normals from the dense surface, so neither cutting nor thinning shows in the shading.

## What the converter can rely on

**Format:** one binary glTF 2.0 file. Triangles only, with positions, normals and indices of 16 or 32 bits. No textures, colours per vertex, animations, cameras, lights or extensions. Triangles wind counterclockwise as seen from outside.

**Units and axes:** metres. x is left, y up and z forward, as glTF has it, so (x, y, z) in the file is (z, x, y) in the game.

**Origin:** the body's centre of mass, as in the game. It is `mass_height` (0.47 m) above the ground.

**Nodes:** all are at the top level and have a name from this table. Apply each node's transform.

| Node | Its place | What it is |
|---|---|---|
| `body` | on the ground, below the centre of mass | Skin, underbody, wheel wells, lamp housings, headlamps, exhausts, mirrors, hoops |
| `cabin` | as `body` | What one sees inside |
| `driver` | as `body` | Hidden in the cockpit camera |
| `glass` | as `body` | Windscreen and lamp covers, see-through |
| `brake_lamps` | as `body` | Bright while braking |
| `steering_wheel` | its centre, leaning | Turns round its own z |
| `tyre_front`, `rim_front`, `tyre_rear`, `rim_rear` | the wheel's centre at rest | Spin round their own x. The rim includes the brake disc. |
| `caliper_front`, `caliper_rear` | the wheel's centre at rest | Steer and lean with the wheel, but don't spin |
| `driver_eye` | empty | The driver's eye, `EYES` in `cabin.rs` |
| `bonnet_camera` | empty | The camera above the bonnet, from `camera.rs` |
| `steering_axis` | empty | The steering wheel's centre. Its own z is the axis, forwards and down, and its own y is the wheel's top. |

Wheels and calipers are those of the **left** side. The game mirrors them for the right one, and reverses the winding. They stand upright: toe, camber and steering come from the simulation.

**Materials:** by name. Colour, roughness and metal in the file are suggestions.

| Material | Where |
|---|---|
| `paint` | Skin and mirrors |
| `dark plastic` | Underbody, wells, insides of openings, mirror arms, tub |
| `alloy` | Rims, hoops, exhausts |
| `rubber`, `brake disc`, `caliper` | Wheels |
| `glass` | Windscreen and lamp covers. The windscreen has an inner and an outer side. |
| `lamp`, `brake lamp`, `mirror` | Headlamps, brake lamps, mirrors |
| `cloth`, `leather` | Seats; steering wheel and gloves |
| `suit`, `helmet`, `visor` | Driver |
| `stripe` | Not yet in the file |

## What the script checks

It reads the car file each time, and writes nothing if one of these fails.

- **Triangles** are within the limits of [docs/M2-LOOKS.md](../../docs/M2-LOOKS.md), section 3. All numbers are finite, and all normals have length 1.
- **Wheels:** centres, radii and widths to 5 mm.
- **Outline** against `[body]`, to 30 mm: nose, tail, width, floor, deck and hoops. The mirrors stick out further and don't count. The car file has one height for the deck, but the skin curves, so it is measured where the car meets a wall: over the front wheels, and at the tail. The humps behind the seats are higher.
- **Tyres** stay more than 3 mm clear of body and cabin, over the whole suspension travel and from lock to lock, with the simulation's own toe, camber and caster.
- **View:** from the driver's eyes, nothing solid hides more of the road than on the car that `game/view` generated at dbe19d0, give or take half a degree. It counts what the cockpit camera shows: 48° to either side and 33° down. Nothing solid is within 15 cm of the eyes.
- **Holes:** seen from outside, less than one ray in 10,000 meets the back of a triangle.
