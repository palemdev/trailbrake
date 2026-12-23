// Handles and the SPIR-V check. Needs no GPU.
#include "gfx_support.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void test_slots(void) {
    TbSlot storage[4] = {0}, other_storage[4] = {0};
    TbSlotTable table = {.slots = storage, .count = 4, .kind = 0};
    TbSlotTable other = {.slots = other_storage, .count = 4, .kind = 1};
    int32_t handles[4];
    CHECK(tb_slot_find(&table, 0) == -1);
    for (int i = 0; i < 4; i++) {
        int32_t index = tb_slot_take(&table);
        CHECK(index == i);
        handles[i] = tb_slot_handle(&table, (uint32_t)index);
        CHECK(handles[i] > 0);
        CHECK(tb_slot_find(&table, handles[i]) == i);
        // The same slot and generation of another kind is another handle.
        int32_t twin = tb_slot_take(&other);
        CHECK(twin == i && tb_slot_handle(&other, (uint32_t)twin) != handles[i]);
        CHECK(tb_slot_find(&other, handles[i]) == -1);
    }
    CHECK(tb_slot_take(&table) == -1);
    tb_slot_retire(&table, 2, 7);
    CHECK(table.dying == 1);
    CHECK(tb_slot_find(&table, handles[2]) == -1); // dead at once
    CHECK(tb_slot_take(&table) == -1);             // but not free yet
    tb_slot_free(&table, 2);
    CHECK(table.dying == 0);
    CHECK(tb_slot_take(&table) == 2);
    CHECK(tb_slot_handle(&table, 2) != handles[2]);
    CHECK(tb_slot_find(&table, handles[2]) == -1);
    const int32_t forged[] = {-1, INT32_MIN, INT32_MAX, 1, 5, handles[0] + 4, handles[0] | 1 << 30};
    for (size_t i = 0; i < sizeof forged / sizeof *forged; i++) {
        CHECK(tb_slot_find(&table, forged[i]) == -1);
    }
}

static void test_generations_run_out(void) {
    TbSlot storage[1] = {0};
    TbSlotTable table = {.slots = storage, .count = 1, .kind = 1};
    int32_t last = 0;
    for (uint32_t i = 0; i < TB_SLOT_GENERATION_MAX; i++) {
        CHECK(tb_slot_take(&table) == 0);
        int32_t handle = tb_slot_handle(&table, 0);
        CHECK(handle > last); // so all of them are different
        last = handle;
        tb_slot_free(&table, 0);
    }
    CHECK(tb_slot_take(&table) == -1);
}

static void test_spirv(const char *dir) {
    char path[4096];
    snprintf(path, sizeof path, "%s/quad.frag.spv", dir);
    size_t size = 0;
    uint32_t *words = SDL_LoadFile(path, &size);
    CHECK(words != NULL);
    size_t count = size / 4;
    CHECK(tb_gfx_spirv_valid(words, count, 4));
    CHECK(!tb_gfx_spirv_valid(words, count, 0)); // it isn't a vertex shader
    for (size_t cut = 0; cut < count; cut++) {
        // A copy of the exact size, so that the sanitizer sees a read past the end.
        uint32_t *copy = malloc(cut > 0 ? cut * 4 : 1);
        CHECK(copy != NULL);
        memcpy(copy, words, cut * 4);
        CHECK(!tb_gfx_spirv_valid(copy, cut, 4));
        free(copy);
    }
    for (size_t at = 0; at < count; at++) { // no value of any word may lead it astray
        const uint32_t values[] = {0, UINT32_MAX, words[at] ^ 0x00010000u, 0x0001ffffu};
        uint32_t old = words[at];
        for (size_t i = 0; i < sizeof values / sizeof *values; i++) {
            words[at] = values[i];
            (void)tb_gfx_spirv_valid(words, count, 4);
        }
        words[at] = old;
    }
    SDL_free(words);
}

int main(int argc, char **argv) {
    CHECK(argc == 3);
    test_slots();
    test_generations_run_out();
    test_spirv(argv[1]);
    puts("gfx_slot_test: passed");
    return 0;
}
