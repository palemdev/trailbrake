# The cars' models

`roadster.glb`, `gt3.glb` and `touring.glb` are the shapes of Trailbrake's cars. Claude made them for this project, with the scripts `roadster.py`, `gt3.py` and `touring.py`, which build everything from numbers. Nothing in them was taken from another model, a scan, a photograph or a generator, and they have no textures.

**Licence:** the [MIT License](../../LICENSE), as the rest of Trailbrake.

All are our own inventions: a small open two-seater with a hoop behind each seat, a racing coupé with a V8 in front, wide arches and a wing, and a long hatchback with five doors, made into a racing car. They have no badge, and they should stay free of anything that recalls a real make, such as a known grille, lamp or outline.

## What exists

**The roadster:**

- **Outside:** the body with arches, sills, shut lines, openings with blades, two dark stripes, door handles, a fuel cap on the left rear fender, head and tail lamps with their insides, a diffuser, exhausts, mirrors and hoops; the windscreen; wheels with tyre, rim, nuts, disc and caliper.
- **Inside:** the tub with a rim of leather, door linings, a dashboard with three round instruments below a hood, air vents, switches, a tunnel with gear lever and hand brake, pedals, mats, two seats, belts, a steering wheel with a mark at its top, and a driver who holds it. The instruments have marks but no needles and no text, since the game's display has the numbers.
- **Soft shade** in corners, as a grey for each vertex.

**The GT3 car,** where it differs:

- **Outside:** a closed roof with a window on each side, one in front, one behind and two small ones; a splitter, two small wings on each corner of the nose, louvres over the front wheels, a skirt, a wing on two struts, a diffuser with fins, two pipes and a lamp for rain; slim lamps, and wheels with a single nut.
- **Inside:** a bare tub with a roll cage, one racing seat with belts, a dashboard with a display, whose signs the game draws, a console with switches, and a steering wheel with grips and buttons, flat at the top. The driver is the roadster's.

**The touring car,** where it differs from the GT3 car:

- **Outside:** four doors with handles and a hatch, arches that swell softly out of the flanks, one wide dark stripe with a thin one on each side, two outlets in the bonnet, a small scoop on the roof, tail lamps that go round the corners, a wing on the roof's edge, and one pipe on the right.
- **Inside:** a tub that goes on over the rear wheels to the hatch, with a roll cage of its own. Dashboard, display, console, seat and steering wheel are the GT3 car's.

## Running it

It needs Blender, and was made with 5.3.0. It opens no window. From the repository's root:

```
blender --background --factory-startup -t 8 --python assets/cars/roadster.py --
blender --background --factory-startup -t 8 --python assets/cars/gt3.py --
blender --background --factory-startup -t 8 --python assets/cars/touring.py --
blender --background --factory-startup -t 8 --python assets/cars/roadster.py -- --out /tmp/car.glb --pictures target/m1
```

| Option | Meaning |
|---|---|
| `--out FILE` | Where to write the model. Without it, over the car's own file in `assets/cars`. |
| `--pictures FOLDER` | Also draws the written file, from seven sides and on one sheet. Takes minutes, on the processor. |
| `--views side,nose` | Only these pictures, and no sheet. Close views from outside: `nose`, `tail`, `door`, `flank`, `wheel`, `headlamp`, `bonnet`, `hood`, `deck`. Inside: `cockpit`, `inside`, `passenger`, `driver`, `hands`. From the driver's eye, without the driver: `eye`, `eye-dials`, `eye-left`, `eye-right`. |
| `--look grey` | `grey` is a plain studio, `colour` has the materials' colours and a sun, and `shade` shows only the soft shade. |
| `--draft` | Writes the file also if a check fails, but never over the car's own file. For work in progress. |
| `--samples N`, `--size PERCENT` | Quality and size of the pictures. |

The same Blender gives the same bytes each time on the same computer with the same number of threads. With another number it thins out some parts differently, such as the seat, so a script writes over the car's own file only with `-t 8`. Another version may thin out the triangles differently, and so may the libraries of another computer, so commit a file only when the shape changed: every version stays in the history. Then run `tools/model/convert.py`, which makes `content/cars/*.model` from it.

| File in `modelling/` | What is in it |
|---|---|
| `file.py` | What all scripts share: the materials, the parts, the file and the options |
| `dimensions.py` | Reads the car's file in `content/cars`, and states the few numbers from the game's code with their source |
| `surface.py` | Subdivision, cuts along drawn lines, thinning, rolled edges |
| `shapes.py` | Bars, turned bodies, lofts, bezels, seams, bolts |
| `soft.py` | Soft solids that melt into each other, for seats, driver and gloves, and straps that lie on them |
| `body.py` | The skin: tables of places that it goes through, swellings, and the lines that cut it into panels |
| `fittings.py`, `wheels.py` | Everything else outside |
| `cabin.py`, `seats.py`, `steering.py`, `driver.py` | The inside |
| `gt3_body.py`, `gt3_fittings.py`, `gt3_wheels.py`, `gt3_cabin.py` | The same for the GT3 car, as far as it has its own |
| `touring_body.py`, `touring_fittings.py`, `touring_cabin.py` | The same for the touring car |
| `shade.py` | The soft shade |
| `paint.py` | The zones of the paint, and the lines that divide them |
| `fit.py` | The checks |
| `wiper.py` | The wiper of the two cars with a roof |
| `pictures.py` | The pictures |

The skin is one Catmull-Clark surface with creases. It is cut into panels, and each border is rolled inwards. Panels get their normals from the dense surface, so cutting doesn't show in the shading, and thinning only where too few points are left. `heed` in `touring_body.py` says where that car's skin keeps them: with the weights of the other cars, the light showed patches behind its rear arches.

## What the converter can rely on

**Format:** one binary glTF 2.0 file. Triangles only, with positions, normals, one grey per vertex (`COLOR_0`) and indices of 16 or 32 bits. No textures, animations, cameras, lights or extensions. Triangles wind counterclockwise as seen from outside.

**Units and axes:** metres. x is left, y up and z forward, as glTF has it, so (x, y, z) in the file is (z, x, y) in the game.

**Origin:** the body's centre of mass, as in the game. It is `mass_height` of the car's file above the ground.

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
| `display` | empty | The middle of the display's glass. Its own z points out of it to the driver, x to the driver's right and y up. |
| `display_corner` | empty | The upper right corner of the glass, which gives its size. Only its place counts. |

The last two are either both there or both missing, as in the roadster, which has round instruments instead.

Wheels and calipers are those of the **left** side. The game mirrors them for the right one, and reverses the winding. They stand upright: toe, camber and steering come from the simulation.

**Materials:** by name. Colour, roughness and metal in the file are suggestions.

| Material | Where |
|---|---|
| `paint` | Zone 0: what is left of the skin, and the stripe on the driver's helmet |
| `stripe` | Zone 1: the stripes along the car |
| `paint middle` | Zone 2: between the stripes |
| `paint low` | Zone 3: a band along the skin's lower edge |
| `paint nose`, `paint tail` | Zones 4 and 5: the ends of the flanks, cut at a slant |
| `paint flash` | Zone 6: a slanted band before the tail |
| `paint roof` | Zone 7: the roof beside the stripes, the mirrors, and the roadster's dashboard before the passenger |
| `dark plastic` | Underbody, wells, insides of openings, mirror arms, tub |
| `alloy` | Rims, hoops, exhausts |
| `rubber`, `brake disc`, `caliper` | Wheels |
| `glass` | Windscreen and lamp covers, each as one sheet. The game shows a sheet from both sides, and counts the reflection of both faces. |
| `lamp`, `brake lamp`, `mirror` | Headlamps, which the game lets shine; brake lamps; mirrors |
| `cloth`, `leather`, `lining`, `belt`, `thread` | Seats, linings, dashboard, steering wheel, gloves; mats; belts; seams |
| `steel`, `instrument`, `marking`, `mark` | Pedals, bolts and buckles; dials and their plate; the marks on them; the mark at the top of the steering wheel |
| `suit`, `helmet`, `visor` | Driver |

The game gives each zone of the paint a colour of its own, so every car needs all eight. Edges between zones are cuts through the triangles, along planes that `paint.py` sets from the axles. Each car thins out its panels by what the cuts add, so that it has about as many triangles as without them.

**Shade:** `COLOR_0` is how much of the sky a vertex sees past the rest of the car, 0 to 1, the same in red, green and blue. The game multiplies the light of the sky and reflections by it, but not the sun. `shade.py` sends 220 rays from each vertex, always in the same directions. Dark corners get back a little of the light from their walls. The road isn't in it. A wheel is shaded only by itself, since it spins, and the steering wheel gets the mean of eight positions. The driver shades the cabin, also when the cockpit camera hides them.

The rays don't see the light that seats, floor and driver throw back, so a cabin below a roof would be almost black. For the closed cars, `convert.py` therefore gives nothing inside less than half of the sky's light, and makes the cabin's dark materials lighter: `BOUNCED` and `LIGHTER`.

## What the script checks

It reads the car file each time, and writes nothing if one of these fails.

- **Triangles** are within the limits of [docs/M2-LOOKS.md](../../docs/M2-LOOKS.md), section 3. All numbers are finite, and all normals have length 1.
- **Wheels:** centres, radii and widths to 5 mm.
- **Outline** against `[body]`, to 30 mm: nose, tail, width, floor, deck and hoops, or the painted roof of a closed car. Nothing reaches more than 10 cm above that. The mirrors stick out further and don't count. The car file has one height for the deck, but the skin curves, so it is measured where the car meets a wall: over the front wheels, and at the tail. The humps behind the seats are higher.
- **Tyres** stay more than 3 mm clear of body and cabin, over the whole suspension travel and from lock to lock, with the simulation's own toe, camber and caster.
- **Nothing floats,** on a car with a roof: each piece outside is at most 3 mm from another, and all of them lead to the body. The wipers once hung 11 mm above the glass, which this finds. The glass doesn't count, so a wiper that only lies on it is found too. It doesn't find a piece that touches the body and should be fixed to it better.
- **View:** from the driver's eyes, nothing solid hides more of the road than on the car that `game/view` generated at dbe19d0, give or take half a degree. It counts what the cockpit camera shows: 48° to either side and 33° down. Nothing solid is within 15 cm of the eyes. In a closed car, the horizon may be hidden only by pillars, at most 6° wide on each side, and the road by them and the mirror over 14° on each side. What is lower than 4.5° below the horizon isn't judged, which is the road nearer than about 13 m. Within 10° of straight ahead, the roof begins at least 8° above the horizon.
- **Holes:** seen from outside, less than one ray in 10,000 meets the back of a triangle.
- **Windscreen:** cabin, driver and steering wheel stay more than 2 mm away from the glass.
