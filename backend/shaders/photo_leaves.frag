#version 460
#extension GL_GOOGLE_include_directive : require
// The same for what has holes. Only this one chooses its samples: a shader that does so keeps the graphics card from leaving out
// early what is hidden, and has to say it for each pixel.
#define PHOTO
#define LEAVES
#include "light.glsl"
#include "surface.glsl"
