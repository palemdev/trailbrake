// What a surface is made of: bits 0 to 7 of TbVertex.surface, and what lies over it, in bits 16 to 23. The shaders include this too, so it has nothing but
// numbers in it. shaders/light.glsl says what each one looks like.
#ifndef TB_MATERIAL_H
#define TB_MATERIAL_H

#define TB_MATERIAL_PLAIN 0
#define TB_MATERIAL_GLOW 1 // its colour is its own light, which no haze dims
#define TB_MATERIAL_PAINT 2 // of a car, under a clear coat
#define TB_MATERIAL_PLASTIC 3
#define TB_MATERIAL_RUBBER 4
#define TB_MATERIAL_METAL 5
#define TB_MATERIAL_GLASS 6
#define TB_MATERIAL_ASPHALT 7
#define TB_MATERIAL_LINE 8 // paint on asphalt
#define TB_MATERIAL_KERB 9
#define TB_MATERIAL_CONCRETE 10
#define TB_MATERIAL_GRAVEL 11
#define TB_MATERIAL_GRASS 12
#define TB_MATERIAL_LEAVES 13
#define TB_MATERIAL_STEEL 14 // with a dull coat
#define TB_MATERIAL_SKY 15 // the sky in the direction where it is, whatever its colour
#define TB_MATERIAL_DIRT 16
#define TB_MATERIAL_NET 17 // a fence of wire, for TB_DRAW_GLASS. `place` is where on the fence a point is, in m
#define TB_MATERIAL_WATER 18 // level, with waves that don't move. Only where nothing is transparent
#define TB_MATERIAL_PAVING 19 // slabs of stone, along the world's axes
#define TB_MATERIAL_LANTERN 20 // dull by day, and shines in the dark, as TbLight.shine says. `place` is how bright it is then, where
                               // 0 counts as 1, and from 0 to 1 how warm
#define TB_MATERIAL_COUNT 21

// The kinds of tb_images_set.
#define TB_IMAGES_COLOUR 0 // of surfaces
#define TB_IMAGES_NORMAL 1 // of the same surfaces
#define TB_IMAGES_SHEET 2  // of leaves, and whatever else is flat and has holes
#define TB_IMAGES_POOLS 3  // the light of the lamps beside a track, seen from above
#define TB_IMAGES_SKY 4    // a photographed sky, all round, for TB_QUALITY_PHOTO
#define TB_IMAGES_PLANTS 5 // more sheets, from 128 on, for TB_QUALITY_PHOTO
#define TB_IMAGE_KINDS 6

// The layers of TB_IMAGES_PLANTS that can lie on walls. A vertex of anything but ground has one in the bits 16 to 23 of
// TbVertex.surface while nothing lies over it, so while the bits 24 to 31 are 0. Only TB_QUALITY_PHOTO looks at it.
#define TB_SCAN_FIRST 12
#define TB_SCAN_LAST 59

// The layers of the first two. A material without one has a plain colour, as all do whose layer isn't there.
#define TB_LAYER_ASPHALT 0
#define TB_LAYER_CONCRETE 1
#define TB_LAYER_GRAVEL 2
#define TB_LAYER_GRASS 3
#define TB_LAYER_DIRT 4

#endif
