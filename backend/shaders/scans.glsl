// Made by scans.py from tools/photo/surfaces.txt: change that, and run it.

#define TB_SCAN_GLASS 59u

struct Scan {
    float size;   // how many m of a wall a sheet covers
    float relief; // from its lowest place to its highest, in m
    float rough;
};

Scan scan_of(uint sheet) { // a `switch`, see look_of
    switch (sheet) {
        case 12u: return Scan(2.000, 0.0060, 0.950); // plaster_rough
        case 13u: return Scan(2.000, 0.0020, 0.920); // plaster_smooth
        case 14u: return Scan(1.800, 0.0050, 0.900); // plaster_worn
        case 15u: return Scan(2.000, 0.0120, 0.940); // brick_old
        case 16u: return Scan(1.800, 0.0080, 0.750); // brick_painted
        case 17u: return Scan(1.900, 0.0100, 0.800); // brick_dark
        case 18u: return Scan(1.700, 0.0120, 0.850); // stone_dressed
        case 19u: return Scan(2.000, 0.0300, 0.850); // stone_rubble
        case 20u: return Scan(2.500, 0.0600, 0.950); // stone_dry
        case 21u: return Scan(2.400, 0.0040, 0.850); // stone_steps
        case 22u: return Scan(2.200, 0.0030, 0.800); // concrete_clean
        case 23u: return Scan(2.000, 0.0040, 0.850); // concrete_stained
        case 24u: return Scan(2.300, 0.0500, 0.800); // tiles_clay
        case 25u: return Scan(1.500, 0.0120, 0.600); // tiles_slate
        case 26u: return Scan(2.400, 0.0250, 0.500); // roof_metal
        case 27u: return Scan(2.400, 0.0250, 0.800); // copper_green
        case 28u: return Scan(2.000, 0.0010, 0.400); // steel_painted
        case 29u: return Scan(1.500, 0.0010, 0.450); // steel_chipped
        case 30u: return Scan(1.500, 0.0030, 0.930); // rust
        case 31u: return Scan(2.000, 0.0350, 0.500); // steel_corrugated
        case 32u: return Scan(1.940, 0.0360, 0.600); // container
        case 33u: return Scan(2.000, 0.0080, 0.750); // planks_raw
        case 34u: return Scan(2.000, 0.0100, 0.900); // planks_grey
        case 35u: return Scan(1.500, 0.0080, 0.600); // planks_painted
        case 36u: return Scan(1.000, 0.0060, 0.900); // timber_beam
        case 37u: return Scan(2.150, 0.0300, 0.950); // bark
        case 38u: return Scan(1.100, 0.0020, 1.000); // cloth
        case 39u: return Scan(0.500, 0.0120, 1.000); // rope_net
        case 40u: return Scan(1.500, 0.0020, 0.850); // rubber_old
        case 41u: return Scan(1.500, 0.0010, 0.450); // plastic_worn
        case 42u: return Scan(4.000, 0.0060, 0.450); // hull_paint
        case 43u: return Scan(1.200, 0.0400, 0.600); // weed
        case 44u: return Scan(1.400, 0.0080, 0.920); // brick_new
        case 45u: return Scan(2.000, 0.0100, 0.880); // brick_yellow
        case 46u: return Scan(1.500, 0.0120, 0.900); // brick_whitewashed
        case 47u: return Scan(3.000, 0.0120, 0.870); // brick_bands
        case 48u: return Scan(2.500, 0.0150, 0.880); // brick_sooty
        case 49u: return Scan(1.850, 0.0200, 0.920); // plaster_broken
        case 50u: return Scan(2.400, 0.0120, 0.920); // plaster_grooved
        case 51u: return Scan(1.900, 0.0250, 0.800); // stone_granite
        case 52u: return Scan(2.100, 0.0100, 0.920); // stone_blocks
        case 53u: return Scan(2.000, 0.0200, 0.900); // boards_level
        case 54u: return Scan(1.600, 0.0060, 0.850); // boards_tarred
        case 55u: return Scan(2.600, 0.0350, 0.850); // tiles_flat
        case 56u: return Scan(3.000, 0.0500, 0.850); // tiles_mossy
        case 57u: return Scan(2.900, 0.0450, 0.350); // tiles_glazed
        case 58u: return Scan(1.500, 0.0300, 1.000); // roof_thatch
        case 59u: return Scan(3.000, 0.0005, 0.050); // glass
        default: return Scan(2.0, 0.01, 0.9);
    }
}
