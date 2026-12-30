// Made by scans.py from tools/photo/surfaces.txt and tones.txt: change those, and run it.

#define TB_SCAN_GLASS 59u

struct Scan {
    float size;   // how many m of a wall a sheet covers
    float relief; // from its lowest place to its highest, in m
    float rough;
    bool is_own;  // its colour goes all through, so the sun doesn't bleach it
    vec4 tone;    // a colour that is mixed in, and how much of it
};

Scan scan_of(uint sheet) { // a `switch`, see look_of
    switch (sheet) {
        case 12u: return Scan(2.000, 0.0060, 0.950, false, vec4(0.000, 0.000, 0.000, 0.000)); // plaster_rough
        case 13u: return Scan(2.000, 0.0020, 0.920, false, vec4(0.000, 0.000, 0.000, 0.000)); // plaster_smooth
        case 14u: return Scan(1.800, 0.0050, 0.900, false, vec4(0.000, 0.000, 0.000, 0.000)); // plaster_worn
        case 15u: return Scan(2.000, 0.0120, 0.940, true, vec4(0.000, 0.000, 0.000, 0.000)); // brick_old
        case 16u: return Scan(1.800, 0.0080, 0.750, false, vec4(0.000, 0.000, 0.000, 0.000)); // brick_painted
        case 17u: return Scan(1.900, 0.0100, 0.800, true, vec4(0.150, 0.086, 0.067, 0.600)); // brick_dark
        case 18u: return Scan(1.700, 0.0120, 0.850, false, vec4(0.000, 0.000, 0.000, 0.000)); // stone_dressed
        case 19u: return Scan(2.000, 0.0300, 0.850, false, vec4(0.000, 0.000, 0.000, 0.000)); // stone_rubble
        case 20u: return Scan(2.500, 0.0600, 0.950, false, vec4(0.000, 0.000, 0.000, 0.000)); // stone_dry
        case 21u: return Scan(2.400, 0.0040, 0.850, false, vec4(0.000, 0.000, 0.000, 0.000)); // stone_steps
        case 22u: return Scan(2.200, 0.0030, 0.800, false, vec4(0.000, 0.000, 0.000, 0.000)); // concrete_clean
        case 23u: return Scan(2.000, 0.0040, 0.850, false, vec4(0.000, 0.000, 0.000, 0.000)); // concrete_stained
        case 24u: return Scan(2.300, 0.0500, 0.800, true, vec4(0.000, 0.000, 0.000, 0.000)); // tiles_clay
        case 25u: return Scan(1.500, 0.0120, 0.600, false, vec4(0.000, 0.000, 0.000, 0.000)); // tiles_slate
        case 26u: return Scan(2.400, 0.0250, 0.500, false, vec4(0.000, 0.000, 0.000, 0.000)); // roof_metal
        case 27u: return Scan(2.400, 0.0250, 0.800, false, vec4(0.000, 0.000, 0.000, 0.000)); // copper_green
        case 28u: return Scan(2.000, 0.0010, 0.400, false, vec4(0.000, 0.000, 0.000, 0.000)); // steel_painted
        case 29u: return Scan(1.500, 0.0010, 0.450, false, vec4(0.000, 0.000, 0.000, 0.000)); // steel_chipped
        case 30u: return Scan(1.500, 0.0030, 0.930, false, vec4(0.000, 0.000, 0.000, 0.000)); // rust
        case 31u: return Scan(2.000, 0.0350, 0.500, false, vec4(0.000, 0.000, 0.000, 0.000)); // steel_corrugated
        case 32u: return Scan(1.940, 0.0360, 0.600, false, vec4(0.000, 0.000, 0.000, 0.000)); // container
        case 33u: return Scan(2.000, 0.0080, 0.750, false, vec4(0.000, 0.000, 0.000, 0.000)); // planks_raw
        case 34u: return Scan(2.000, 0.0100, 0.900, false, vec4(0.000, 0.000, 0.000, 0.000)); // planks_grey
        case 35u: return Scan(1.500, 0.0080, 0.600, false, vec4(0.000, 0.000, 0.000, 0.000)); // planks_painted
        case 36u: return Scan(1.000, 0.0060, 0.900, true, vec4(0.000, 0.000, 0.000, 0.000)); // timber_beam
        case 37u: return Scan(2.150, 0.0300, 0.950, false, vec4(0.000, 0.000, 0.000, 0.000)); // bark
        case 38u: return Scan(1.100, 0.0020, 1.000, false, vec4(0.000, 0.000, 0.000, 0.000)); // cloth
        case 39u: return Scan(0.500, 0.0120, 1.000, false, vec4(0.000, 0.000, 0.000, 0.000)); // rope_net
        case 40u: return Scan(1.500, 0.0020, 0.850, false, vec4(0.000, 0.000, 0.000, 0.000)); // rubber_old
        case 41u: return Scan(1.500, 0.0010, 0.450, false, vec4(0.000, 0.000, 0.000, 0.000)); // plastic_worn
        case 42u: return Scan(4.000, 0.0060, 0.450, false, vec4(0.000, 0.000, 0.000, 0.000)); // hull_paint
        case 43u: return Scan(1.200, 0.0400, 0.600, false, vec4(0.000, 0.000, 0.000, 0.000)); // weed
        case 44u: return Scan(1.400, 0.0080, 0.920, true, vec4(0.000, 0.000, 0.000, 0.000)); // brick_new
        case 45u: return Scan(2.000, 0.0100, 0.880, true, vec4(0.330, 0.235, 0.145, 0.650)); // brick_yellow
        case 46u: return Scan(1.500, 0.0120, 0.900, false, vec4(0.400, 0.375, 0.325, 0.750)); // brick_whitewashed
        case 47u: return Scan(3.000, 0.0120, 0.870, true, vec4(0.000, 0.000, 0.000, 0.000)); // brick_bands
        case 48u: return Scan(2.500, 0.0150, 0.880, true, vec4(0.100, 0.066, 0.056, 0.600)); // brick_sooty
        case 49u: return Scan(1.850, 0.0200, 0.920, false, vec4(0.000, 0.000, 0.000, 0.000)); // plaster_broken
        case 50u: return Scan(2.400, 0.0120, 0.920, false, vec4(0.000, 0.000, 0.000, 0.000)); // plaster_grooved
        case 51u: return Scan(1.900, 0.0250, 0.800, false, vec4(0.000, 0.000, 0.000, 0.000)); // stone_granite
        case 52u: return Scan(2.100, 0.0100, 0.920, false, vec4(0.000, 0.000, 0.000, 0.000)); // stone_blocks
        case 53u: return Scan(2.000, 0.0200, 0.900, false, vec4(0.000, 0.000, 0.000, 0.000)); // boards_level
        case 54u: return Scan(1.600, 0.0060, 0.850, false, vec4(0.000, 0.000, 0.000, 0.000)); // boards_tarred
        case 55u: return Scan(2.600, 0.0350, 0.850, true, vec4(0.000, 0.000, 0.000, 0.000)); // tiles_flat
        case 56u: return Scan(3.000, 0.0500, 0.850, true, vec4(0.000, 0.000, 0.000, 0.000)); // tiles_mossy
        case 57u: return Scan(2.900, 0.0450, 0.350, false, vec4(0.000, 0.000, 0.000, 0.000)); // tiles_glazed
        case 58u: return Scan(1.500, 0.0300, 1.000, false, vec4(0.000, 0.000, 0.000, 0.000)); // roof_thatch
        case 59u: return Scan(3.000, 0.0005, 0.050, false, vec4(0.000, 0.000, 0.000, 0.000)); // glass
        default: return Scan(2.0, 0.01, 0.9, false, vec4(0.0));
    }
}
