// What a surface is made of: bits 0 to 7 of TbVertex.surface. The shaders include this too, so it has nothing but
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
#define TB_MATERIAL_COUNT 16

#endif
