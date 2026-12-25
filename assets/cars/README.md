# The car's model

`roadster.glb` is the shape of Trailbrake's car. Claude made it for this project, with the script `roadster.py`, which builds everything from numbers. Nothing in it was taken from another model, a scan, a photograph or a generator, and it has no textures.

**Licence:** the [MIT License](../../LICENSE), as the rest of Trailbrake.

The car is our own invention: a small open two-seater with a hoop behind each seat. It has no badge, and it should stay free of anything that recalls a real make, such as a known grille, lamp or outline.

## What exists

- **Outside:** the body with arches, sills, shut lines, openings with blades, two dark stripes, door handles, a fuel cap on the left rear fender, head and tail lamps with their insides, a diffuser, exhausts, mirrors and hoops; the windscreen; wheels with tyre, rim, nuts, disc and caliper.
- **Inside:** the tub with a rim of leather, door linings, a dashboard with three round instruments below a hood, air vents, switches, a tunnel with gear lever and hand brake, pedals, mats, two seats, belts, a steering wheel with a mark at its top, and a driver who holds it. The instruments have marks but no needles and no text, since the game's display has the numbers.
- **Soft shade** in corners, as a grey for each vertex.

## Running it

It needs Blender, and was made with 5.3.0. It opens no window. From the repository's root:

```
blender --background --factory-startup --python assets/cars/roadster.py --
blender --background --factory-startup -t 6 --python assets/cars/roadster.py -- --out /tmp/car.glb --pictures target/m1
```

| Option | Meaning |
|---|---|
| `--out FILE` | Where to write the model. Without it, over `assets/cars/roadster.glb`. |
| `--pictures FOLDER` | Also draws the written file, from seven sides and on one sheet. Takes minutes, on the processor. |
| `--views side,nose` | Only these pictures, and no sheet. Close views from outside: `nose`, `tail`, `door`, `flank`, `wheel`, `headlamp`, `bonnet`, `hood`, `deck`. Inside: `cockpit`, `inside`, `passenger`, `driver`, `hands`. From the driver's eye, without the driver: `eye`, `eye-dials`, `eye-left`, `eye-right`. |
| `--look grey` | `grey` is a plain studio, `colour` has the materials' colours and a sun, and `shade` shows only the soft shade. |
| `--draft` | Writes the file also if a check fails, but never over `roadster.glb`. For work in progress. |
| `--samples N`, `--size PERCENT` | Quality and size of the pictures. |

The same Blender gives the same bytes each time. Another version may thin out the triangles differently, so commit the file only when the shape changed: every version stays in the history.

| File in `modelling/` | What is in it |
|---|---|
| `dimensions.py` | Reads `content/cars/roadster.car`, and states the few numbers from the game's code with their source |
| `surface.py` | Subdivision, cuts along drawn lines, thinning, rolled edges |
| `shapes.py` | Bars, turned bodies, lofts, bezels, seams, bolts |
| `soft.py` | Soft solids that melt into each other, for seats, driver and gloves, and straps that lie on them |
| `body.py` | The skin: tables of places that it goes through, swellings, and the lines that cut it into panels |
| `fittings.py`, `wheels.py` | Everything else outside |
| `cabin.py`, `seats.py`, `steering.py`, `driver.py` | The inside |
| `shade.py` | The soft shade |
| `fit.py` | The checks |
| `pictures.py` | The pictures |

The skin is one Catmull-Clark surface with creases. It is cut into panels, and each border is rolled inwards. Panels get their normals from the dense surface, so neither cutting nor thinning shows in the shading.

## What the converter can rely on

**Format:** one binary glTF 2.0 file. Triangles only, with positions, normals, one grey per vertex (`COLOR_0`) and indices of 16 or 32 bits. No textures, animations, cameras, lights or extensions. Triangles wind counterclockwise as seen from outside.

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
| `paint` | Skin, mirrors, and the dashboard before the passenger |
| `stripe` | Two stripes along the car |
| `dark plastic` | Underbody, wells, insides of openings, mirror arms, tub |
| `alloy` | Rims, hoops, exhausts |
| `rubber`, `brake disc`, `caliper` | Wheels |
| `glass` | Windscreen and lamp covers, each as one sheet. The game shows a sheet from both sides, and counts the reflection of both faces. |
| `lamp`, `brake lamp`, `mirror` | Headlamps, brake lamps, mirrors |
| `cloth`, `leather`, `lining`, `belt`, `thread` | Seats, linings, dashboard, steering wheel, gloves; mats; belts; seams |
| `steel`, `instrument`, `marking`, `mark` | Pedals, bolts and buckles; dials and their plate; the marks on them; the mark at the top of the steering wheel |
| `suit`, `helmet`, `visor` | Driver |

**Shade:** `COLOR_0` is how much of the sky a vertex sees past the rest of the car, 0 to 1, the same in red, green and blue. The game multiplies the light of the sky and reflections by it, but not the sun. `shade.py` sends 220 rays from each vertex, always in the same directions. Dark corners get back a little of the light from their walls. The road isn't in it. A wheel is shaded only by itself, since it spins, and the steering wheel gets the mean of eight positions. The driver shades the cabin, also when the cockpit camera hides them.

## What the script checks

It reads the car file each time, and writes nothing if one of these fails.

- **Triangles** are within the limits of [docs/M2-LOOKS.md](../../docs/M2-LOOKS.md), section 3. All numbers are finite, and all normals have length 1.
- **Wheels:** centres, radii and widths to 5 mm.
- **Outline** against `[body]`, to 30 mm: nose, tail, width, floor, deck and hoops. The mirrors stick out further and don't count. The car file has one height for the deck, but the skin curves, so it is measured where the car meets a wall: over the front wheels, and at the tail. The humps behind the seats are higher.
- **Tyres** stay more than 3 mm clear of body and cabin, over the whole suspension travel and from lock to lock, with the simulation's own toe, camber and caster.
- **View:** from the driver's eyes, nothing solid hides more of the road than on the car that `game/view` generated at dbe19d0, give or take half a degree. It counts what the cockpit camera shows: 48° to either side and 33° down. Nothing solid is within 15 cm of the eyes.
- **Holes:** seen from outside, less than one ray in 10,000 meets the back of a triangle.
- **Windscreen:** cabin, driver and steering wheel stay more than 2 mm away from the glass.
