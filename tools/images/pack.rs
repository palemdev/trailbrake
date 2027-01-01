//! Packs images into a file for the graphics card. `tools/images/pack` decodes them and starts this program.
//!
//!     pack KIND SIDE OUT.images LAYER...
//!
//! A layer is `SIDE:FILE` with raw RGBA of 8 bits, whose side is that of the file's images or a power of 2 times as much.
//! For `colour` it is two of them with a `+` between, colour and roughness, whose red counts.
//!
//! `map` makes sheets of `plants` whose four parts are numbers that have nothing to do with each other, and `glazed` some
//! whose alpha says where glass is: it stays what it was in the smaller copies.
//!
//!     pack small IN.images OUT.images
//!
//! For browsers: the same images at half their size, all in BC7, since Firefox takes no BC5 in layers.

use std::process::ExitCode;
use tb_types::Images;

/// The mean of each part of a surface's colour. The shader takes it as "no change", so what a surface looks like from
/// afar is the colour of its corners.
const MEAN: f32 = 0.2;

type Pixel = [f32; 4];

/// Square, row by row.
#[derive(Clone)]
struct Image {
    side: usize,
    pixels: Vec<Pixel>,
}

fn main() -> ExitCode {
    match packed(&std::env::args().skip(1).collect::<Vec<String>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("pack: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Leaves out the largest copy of each layer, and packs normals anew.
fn small(from: &str, to: &str) -> Result<(), String> {
    let bytes = std::fs::read(from).map_err(|error| format!("{from}: {error}"))?;
    let file = scenery::ImageFile::read(bytes).map_err(|error| format!("{from}: {error}"))?;
    let length = |side: u32| (0..=side.ilog2()).map(|level| (side >> level).div_ceil(4).pow(2) as usize * 16).sum::<usize>();
    let (whole, side) = (length(file.side), file.side / 2);
    if side == 0 {
        return Err(format!("{from} has no smaller images"));
    }
    let mut blocks = Vec::new();
    for layer in file.blocks().chunks_exact(whole) {
        for block in layer[whole - length(side)..].chunks_exact(16) {
            if file.kind == Images::Normal {
                blocks.extend_from_slice(&bc7(&read_bc5(block).map(|[x, y, _, _]| [x, y, 0, 0])));
            } else {
                blocks.extend_from_slice(block);
            }
        }
    }
    std::fs::write(to, scenery::write_images(file.kind, side, file.layers, &blocks)).map_err(|error| format!("{to}: {error}"))
}

fn packed(words: &[String]) -> Result<(), String> {
    if let [word, from, to] = words {
        if word == "small" {
            return small(from, to);
        }
    }
    let [kind, side, out, layers @ ..] = words else { return Err(String::from("too few words")) };
    let (is_map, is_glazed) = (kind == "map", kind == "glazed");
    let kind = match kind.as_str() {
        "colour" => Images::Colour,
        "normal" => Images::Normal,
        "sheet" => Images::Sheet,
        "plants" | "map" | "glazed" => Images::Plants,
        _ => return Err(format!("there is no kind {kind}")),
    };
    let side: usize = side.parse().map_err(|_| String::from("the side isn't a number"))?;
    let mut blocks = Vec::new();
    for (number, layer) in layers.iter().enumerate() {
        let mut image = match kind {
            Images::Colour => surface(layer)?,
            Images::Normal => leanings(&read(layer)?),
            Images::Plants if is_map => numbers(&read(layer)?),
            Images::Sheet | Images::Plants | Images::Pools | Images::Sky => sheet(&read(layer)?),
        };
        if image.side < side || image.side % side != 0 {
            return Err(format!("{layer} is smaller than {side} pixels"));
        }
        while image.side > side {
            image = half(&image, kind);
        }
        let share = covered(&image, 1.0);
        let mut level = image;
        loop {
            let bytes = stored(&level, kind);
            let from = blocks.len();
            pack(&bytes, level.side, kind, &mut blocks);
            if level.side == side {
                let worst = error(&bytes, side, kind, &blocks[from..]);
                println!("  layer {number}: {worst:.2} of 255 off on average");
            }
            if level.side == 1 {
                break;
            }
            level = if is_map { averaged(&level) } else { half(&level, kind) };
            if !is_map && !is_glazed && matches!(kind, Images::Sheet | Images::Plants) {
                keep_cover(&mut level, share);
            }
        }
    }
    let bytes = scenery::write_images(kind, side as u32, layers.len() as u32, &blocks);
    let file = scenery::ImageFile::read(bytes.clone()).map_err(|error| format!("the game wouldn't take it: {error}"))?;
    println!("  {} images of {side} pixels, {:.1} MB", file.layers, bytes.len() as f64 * 1e-6);
    std::fs::write(out, &bytes).map_err(|error| format!("{out}: {error}"))
}

/// From 0 to 1, as the file has them.
fn read(layer: &str) -> Result<Image, String> {
    let (side, path) = layer.split_once(':').ok_or(format!("{layer} has no side"))?;
    let side: usize = side.parse().map_err(|_| format!("{layer} has no side"))?;
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    if !side.is_power_of_two() || bytes.len() != side * side * 4 {
        return Err(format!("{path} isn't a square whose side is a power of 2"));
    }
    let pixels = bytes.chunks_exact(4).map(|four| [0, 1, 2, 3].map(|i| four[i] as f32 / 255.0)).collect();
    Ok(Image { side, pixels })
}

fn to_linear(x: f32) -> f32 {
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

fn from_linear(x: f32) -> f32 {
    if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}

/// Linear colours whose mean is `MEAN`, and roughness as alpha.
fn surface(layer: &str) -> Result<Image, String> {
    let (colour, rough) = layer.split_once('+').ok_or(format!("{layer} has no roughness"))?;
    let (mut image, rough) = (read(colour)?, read(rough)?);
    if image.side != rough.side {
        return Err(format!("{layer} has two sizes"));
    }
    let mut sums = [0.0f64; 3];
    for (pixel, rough) in image.pixels.iter_mut().zip(&rough.pixels) {
        *pixel = [to_linear(pixel[0]), to_linear(pixel[1]), to_linear(pixel[2]), rough[0]];
        for part in 0..3 {
            sums[part] += pixel[part] as f64;
        }
    }
    let count = image.pixels.len() as f64;
    // What gets too bright is cut off, which lowers the mean, so a few times.
    for _ in 0..8 {
        let mut next = [0.0f64; 3];
        for pixel in &mut image.pixels {
            for part in 0..3 {
                pixel[part] = (pixel[part] * (MEAN as f64 * count / sums[part].max(1e-9)) as f32).min(1.0);
                next[part] += pixel[part] as f64;
            }
        }
        sums = next;
    }
    Ok(image)
}

/// Directions of length 1. In the file, green is up in the image.
fn leanings(image: &Image) -> Image {
    let pixels = image.pixels.iter().map(|pixel| upright([pixel[0] * 2.0 - 1.0, pixel[1] * 2.0 - 1.0, pixel[2] * 2.0 - 1.0, 0.0]));
    Image { side: image.side, pixels: pixels.collect() }
}

fn upright(by: Pixel) -> Pixel {
    let length = (by[0] * by[0] + by[1] * by[1] + by[2] * by[2]).sqrt();
    if length < 1e-6 || by[2] <= 0.0 { [0.0, 0.0, 1.0, 0.0] } else { by.map(|part| part / length) }
}

/// Linear, and alpha is one more number.
fn numbers(image: &Image) -> Image {
    let pixels = image.pixels.iter().map(|pixel| [to_linear(pixel[0]), to_linear(pixel[1]), to_linear(pixel[2]), pixel[3]]);
    Image { side: image.side, pixels: pixels.collect() }
}

/// Linear colours, each times its alpha. Holes get the colour of what is next to them, or edges would be dark.
fn sheet(image: &Image) -> Image {
    let side = image.side;
    let own = |pixel: &Pixel| [to_linear(pixel[0]), to_linear(pixel[1]), to_linear(pixel[2])];
    // Ever smaller copies, in which every pixel ends up with a colour.
    let mut levels = vec![Image {
        side,
        pixels: image.pixels.iter().map(|pixel| {
            let [r, g, b] = own(pixel);
            [r * pixel[3], g * pixel[3], b * pixel[3], pixel[3]]
        }).collect(),
    }];
    while levels[levels.len() - 1].side > 1 {
        levels.push(averaged(&levels[levels.len() - 1]));
    }
    let mut pixels = Vec::with_capacity(side * side);
    for (at, pixel) in image.pixels.iter().enumerate() {
        let (mut x, mut y) = (at % side, at / side);
        let mut found = [0.0; 3];
        for level in &levels {
            let [r, g, b, solid] = level.pixels[y * level.side + x];
            if solid > 0.02 {
                found = [r / solid, g / solid, b / solid];
                break;
            }
            (x, y) = (x / 2, y / 2);
        }
        pixels.push([found[0], found[1], found[2], pixel[3]]);
    }
    Image { side, pixels }
}

/// Four pixels become one.
fn averaged(image: &Image) -> Image {
    let side = image.side / 2;
    let mut pixels = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0.0; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let pixel = image.pixels[(2 * y + dy) * image.side + 2 * x + dx];
                for part in 0..4 {
                    sum[part] += 0.25 * pixel[part];
                }
            }
            pixels.push(sum);
        }
    }
    Image { side, pixels }
}

fn half(image: &Image, kind: Images) -> Image {
    match kind {
        Images::Colour => averaged(image),
        Images::Normal => {
            let mut small = averaged(image);
            for pixel in &mut small.pixels {
                *pixel = upright(*pixel);
            }
            small
        }
        Images::Sheet | Images::Plants | Images::Pools | Images::Sky => {
            // A hole's colour counts next to nothing.
            let weighed = |pixel: &Pixel| {
                let weight = pixel[3] + 1e-3;
                [pixel[0] * weight, pixel[1] * weight, pixel[2] * weight, weight]
            };
            let mut small = averaged(&Image { side: image.side, pixels: image.pixels.iter().map(weighed).collect() });
            for pixel in &mut small.pixels {
                let weight = pixel[3];
                *pixel = [pixel[0] / weight, pixel[1] / weight, pixel[2] / weight, (weight - 1e-3).max(0.0)];
            }
            small
        }
    }
}

/// How much of a sheet is solid, if each alpha counts `times` as much.
fn covered(image: &Image, times: f32) -> f32 {
    image.pixels.iter().filter(|pixel| pixel[3] * times >= 0.5).count() as f32 / image.pixels.len() as f32
}

/// Else a tree would get thinner the further away it is. Of all factors that keep as much solid it takes the one next to 1: a smaller one
/// would bring what is solid close to the shader's 0.5, and the noise of the blocks would make holes in it.
fn keep_cover(image: &mut Image, share: f32) {
    if image.side < 4 {
        return;
    }
    let (mut low, mut high) = (0.25f32, 4.0f32);
    for _ in 0..20 {
        let middle = 0.5 * (low + high);
        if covered(image, middle) < share { low = middle } else { high = middle }
    }
    let kept = covered(image, high);
    if high < 1.0 {
        let (mut less, mut more) = (high, 1.0);
        if covered(image, more) <= kept {
            less = more;
        }
        for _ in 0..20 {
            let middle = 0.5 * (less + more);
            if covered(image, middle) <= kept { less = middle } else { more = middle }
        }
        high = less;
    }
    for pixel in &mut image.pixels {
        pixel[3] = (pixel[3] * high).min(1.0);
    }
}

fn byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// What the graphics card should read.
fn stored(image: &Image, kind: Images) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(image.pixels.len() * 4);
    for &[x, y, z, w] in &image.pixels {
        bytes.extend_from_slice(&match kind {
            // 128 is level, exactly.
            Images::Normal => [x, y, 0.0, 0.0].map(|part| (128.0 + part * 127.0).round() as u8),
            _ => [byte(from_linear(x)), byte(from_linear(y)), byte(from_linear(z)), byte(w)],
        });
    }
    bytes
}

/// Every 4 by 4 pixels. A smaller image repeats.
fn squares(bytes: &[u8], side: usize) -> impl Iterator<Item = [[u8; 4]; 16]> + '_ {
    let across = side.div_ceil(4);
    (0..across * across).map(move |number| {
        let (left, top) = (number % across * 4, number / across * 4);
        std::array::from_fn(|i| {
            let at = ((top + i / 4) % side * side + (left + i % 4) % side) * 4;
            [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]
        })
    })
}

fn pack(bytes: &[u8], side: usize, kind: Images, blocks: &mut Vec<u8>) {
    for square in squares(bytes, side) {
        if kind == Images::Normal {
            for part in 0..2 {
                blocks.extend_from_slice(&bc4(&square.map(|pixel| pixel[part])));
            }
        } else {
            blocks.extend_from_slice(&bc7(&square));
        }
    }
}

/// The mean difference of what counts.
fn error(bytes: &[u8], side: usize, kind: Images, blocks: &[u8]) -> f64 {
    let mut sum = 0u64;
    let parts = if kind == Images::Normal { 2 } else { 4 };
    for (square, block) in squares(bytes, side).zip(blocks.chunks_exact(16)) {
        let read = if kind == Images::Normal { read_bc5(block) } else { read_bc7(block) };
        for i in 0..16 {
            for part in 0..parts {
                sum += square[i][part].abs_diff(read[i][part]) as u64;
            }
        }
    }
    sum as f64 / (side * side * parts) as f64
}

// ---- BC7, of which only mode 6: one line of 16 colours for all pixels, with alpha --------------

const WEIGHTS: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

fn between(a: i32, b: i32, weight: i32) -> i32 {
    ((64 - weight) * a + weight * b + 32) >> 6
}

/// The nearest end that can be stored: 7 bits for each part, and a last one for all four.
fn nearest_end(end: Pixel, last: i32) -> [i32; 4] {
    end.map(|part| (((part - last as f32) / 2.0).round() as i32).clamp(0, 127) * 2 + last)
}

fn best_steps(pixels: &[[u8; 4]; 16], ends: &[[i32; 4]; 2]) -> ([u8; 16], i32) {
    let line = WEIGHTS.map(|weight| [0, 1, 2, 3].map(|part| between(ends[0][part], ends[1][part], weight)));
    let (mut steps, mut sum) = ([0; 16], 0);
    for (i, pixel) in pixels.iter().enumerate() {
        let mut best = i32::MAX;
        for (step, colour) in line.iter().enumerate() {
            let off: i32 = (0..4).map(|part| (pixel[part] as i32 - colour[part]).pow(2)).sum();
            if off < best {
                best = off;
                steps[i] = step as u8;
            }
        }
        sum += best;
    }
    (steps, sum)
}

fn bc7(pixels: &[[u8; 4]; 16]) -> [u8; 16] {
    let points = pixels.map(|pixel| pixel.map(|part| part as f32));
    let mean: Pixel = std::array::from_fn(|part| points.iter().map(|point| point[part]).sum::<f32>() / 16.0);
    // The direction in which the pixels differ most.
    let mut axis = [1.0f32, 1.0, 1.0, 0.5];
    for _ in 0..8 {
        let mut next = [0.0; 4];
        for point in &points {
            let along: f32 = (0..4).map(|part| (point[part] - mean[part]) * axis[part]).sum();
            for part in 0..4 {
                next[part] += along * (point[part] - mean[part]);
            }
        }
        let length = next.iter().map(|part| part * part).sum::<f32>().sqrt();
        if length < 1e-6 {
            break;
        }
        axis = next.map(|part| part / length);
    }
    let along = points.map(|point| (0..4).map(|part| (point[part] - mean[part]) * axis[part]).sum::<f32>());
    let (low, high) = along.iter().fold((0.0f32, 0.0f32), |(low, high), &at| (low.min(at), high.max(at)));
    let mut ends: [Pixel; 2] = [low, high].map(|at| std::array::from_fn(|part| mean[part] + axis[part] * at));

    let mut best = ([[0; 4]; 2], [0u8; 16], i32::MAX);
    for _ in 0..4 {
        let mut round = ([[0; 4]; 2], [0u8; 16], i32::MAX);
        for last in 0..4 {
            let stored = [nearest_end(ends[0], last & 1), nearest_end(ends[1], last >> 1)];
            let (steps, off) = best_steps(pixels, &stored);
            if off < round.2 {
                round = (stored, steps, off);
            }
        }
        if round.2 >= best.2 {
            break;
        }
        best = round;
        // The two ends that suit these steps best, by least squares.
        let (mut aa, mut ab, mut bb) = (0.0f32, 0.0f32, 0.0f32);
        let (mut a_sum, mut b_sum) = ([0.0f32; 4], [0.0f32; 4]);
        for i in 0..16 {
            let b = WEIGHTS[best.1[i] as usize] as f32 / 64.0;
            let a = 1.0 - b;
            (aa, ab, bb) = (aa + a * a, ab + a * b, bb + b * b);
            for part in 0..4 {
                a_sum[part] += a * points[i][part];
                b_sum[part] += b * points[i][part];
            }
        }
        let whole = aa * bb - ab * ab;
        if whole.abs() < 1e-4 {
            break;
        }
        ends = [
            std::array::from_fn(|part| (a_sum[part] * bb - b_sum[part] * ab) / whole),
            std::array::from_fn(|part| (b_sum[part] * aa - a_sum[part] * ab) / whole),
        ];
    }

    let (mut ends, mut steps, _) = best;
    // The first step has only three bits, so it has to be in the lower half.
    if steps[0] >= 8 {
        ends.swap(0, 1);
        steps = steps.map(|step| 15 - step);
    }
    let mut bits = 1u128 << 6;
    let mut at = 7;
    let mut put = |value: u128, count: u32| {
        bits |= value << at;
        at += count;
    };
    for part in 0..4 {
        for end in &ends {
            put(end[part] as u128 >> 1, 7);
        }
    }
    for end in &ends {
        put(end[0] as u128 & 1, 1);
    }
    for (i, &step) in steps.iter().enumerate() {
        put(step as u128, if i == 0 { 3 } else { 4 });
    }
    bits.to_le_bytes()
}

fn read_bc7(block: &[u8]) -> [[u8; 4]; 16] {
    let bits = u128::from_le_bytes(block.try_into().unwrap());
    let take = |at: u32, count: u32| (bits >> at) as i32 & ((1 << count) - 1);
    let end = |which: u32| [0, 1, 2, 3].map(|part| take(7 + 14 * part + 7 * which, 7) << 1 | take(63 + which, 1));
    let (a, b) = (end(0), end(1));
    std::array::from_fn(|i| {
        let step = if i == 0 { take(65, 3) } else { take(64 + 4 * i as u32, 4) };
        [0, 1, 2, 3].map(|part| between(a[part], b[part], WEIGHTS[step as usize]) as u8)
    })
}

// ---- BC5: two parts, each with a line of 8 values ----------------------------------------------

fn line_of(high: u8, low: u8) -> [u8; 8] {
    let (a, b) = (high as u32, low as u32);
    std::array::from_fn(|i| match i {
        0 => high,
        1 => low,
        _ => (((8 - i as u32) * a + (i as u32 - 1) * b + 3) / 7) as u8,
    })
}

fn bc4(values: &[u8; 16]) -> [u8; 8] {
    let (low, high) = (*values.iter().min().unwrap(), *values.iter().max().unwrap());
    let (mut best, mut result) = (u32::MAX, [0; 8]);
    // Ends a little further in are often better.
    let inward = (high - low) / 8;
    for up in 0..inward + 1 {
        for down in 0..inward + 1 {
            let (first, second) = (high - down, low + up);
            let line = line_of(first, second);
            let (mut bits, mut sum) = (0u64, 0);
            for (i, &value) in values.iter().enumerate() {
                let off = |step: usize| (value.abs_diff(line[step]) as u32).pow(2);
                // With two equal ends, the last two of the line would mean 0 and 255.
                let step = if first == second { 0 } else { (0..8).min_by_key(|&step| off(step)).unwrap() };
                bits |= (step as u64) << (16 + 3 * i);
                sum += off(step);
            }
            if sum < best {
                best = sum;
                result = (bits | first as u64 | (second as u64) << 8).to_le_bytes();
            }
        }
    }
    result
}

fn read_bc5(block: &[u8]) -> [[u8; 4]; 16] {
    let half = |from: usize| {
        let bits = u64::from_le_bytes(block[from..from + 8].try_into().unwrap());
        let line = line_of(bits as u8, (bits >> 8) as u8);
        std::array::from_fn::<u8, 16, _>(|i| line[(bits >> (16 + 3 * i)) as usize & 7])
    };
    let (x, y) = (half(0), half(8));
    std::array::from_fn(|i| [x[i], y[i], 0, 0])
}
