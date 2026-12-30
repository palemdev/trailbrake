// Made by scans.py from tools/photo/surfaces.txt: change that, and run it.

struct Scan {
    float size;   // how many m of a wall a sheet covers
    float relief; // from its lowest place to its highest, in m
    float rough;
};

Scan scan_of(uint sheet) { // a `switch`, see look_of
    switch (sheet) {
        case 12u: return Scan(2.500, 0.0060, 0.950); // plaster_rough
        case 13u: return Scan(3.000, 0.0020, 0.900); // plaster_smooth
        case 14u: return Scan(3.000, 0.0080, 0.950); // plaster_worn
        case 15u: return Scan(1.600, 0.0100, 0.900); // brick_old
        case 16u: return Scan(1.600, 0.0080, 0.800); // brick_painted
        case 17u: return Scan(1.600, 0.0100, 0.900); // brick_dark
        case 18u: return Scan(2.500, 0.0150, 0.900); // stone_dressed
        case 19u: return Scan(2.500, 0.0400, 0.950); // stone_rubble
        case 20u: return Scan(2.000, 0.0600, 0.950); // stone_dry
        case 21u: return Scan(2.000, 0.0100, 0.900); // stone_steps
        case 22u: return Scan(3.000, 0.0030, 0.900); // concrete_clean
        case 23u: return Scan(3.000, 0.0050, 0.950); // concrete_stained
        case 24u: return Scan(2.000, 0.0400, 0.850); // tiles_clay
        case 25u: return Scan(2.000, 0.0120, 0.700); // tiles_slate
        case 26u: return Scan(2.500, 0.0200, 0.500); // roof_metal
        case 27u: return Scan(2.500, 0.0040, 0.700); // copper_green
        case 28u: return Scan(2.000, 0.0020, 0.450); // steel_painted
        case 29u: return Scan(2.000, 0.0030, 0.600); // steel_chipped
        case 30u: return Scan(1.500, 0.0040, 0.950); // rust
        case 31u: return Scan(2.000, 0.0300, 0.500); // steel_corrugated
        case 32u: return Scan(2.400, 0.0360, 0.550); // container
        case 33u: return Scan(2.000, 0.0080, 0.900); // planks_raw
        case 34u: return Scan(2.000, 0.0100, 0.950); // planks_grey
        case 35u: return Scan(2.000, 0.0060, 0.750); // planks_painted
        case 36u: return Scan(1.500, 0.0100, 0.900); // timber_beam
        case 37u: return Scan(1.000, 0.0300, 0.950); // bark
        case 38u: return Scan(1.000, 0.0020, 1.000); // cloth
        case 39u: return Scan(0.500, 0.0100, 1.000); // rope_net
        case 40u: return Scan(1.000, 0.0040, 0.900); // rubber_old
        case 41u: return Scan(1.500, 0.0010, 0.500); // plastic_worn
        case 42u: return Scan(4.000, 0.0040, 0.500); // hull_paint
        case 43u: return Scan(2.000, 0.0200, 0.800); // weed
        default: return Scan(2.0, 0.01, 0.9);
    }
}
