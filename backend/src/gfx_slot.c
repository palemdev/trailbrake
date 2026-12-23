#include "gfx_internal.h"

#define INDEX_MASK ((1u << TB_SLOT_INDEX_BITS) - 1u)
#define KIND_SHIFT (TB_SLOT_INDEX_BITS + TB_SLOT_GENERATION_BITS)

_Static_assert(KIND_SHIFT == 30u, "a handle has to stay below 2^31");
_Static_assert(TB_MAX_MESHES <= INDEX_MASK + 1u && TB_MAX_TEXTURES <= INDEX_MASK + 1u, "index bits");

int32_t tb_slot_take(TbSlotTable *table) {
    for (uint32_t i = 0; i < table->count; i++) {
        TbSlot *slot = &table->slots[i];
        if (slot->state == TB_SLOT_FREE && slot->generation < TB_SLOT_GENERATION_MAX) {
            slot->generation++;
            slot->state = TB_SLOT_LIVE;
            return (int32_t)i;
        }
    }
    return -1;
}

int32_t tb_slot_handle(const TbSlotTable *table, uint32_t index) {
    return (int32_t)(table->kind << KIND_SHIFT | table->slots[index].generation << TB_SLOT_INDEX_BITS | index);
}

int32_t tb_slot_find(const TbSlotTable *table, int32_t handle) {
    if (handle < 0) {
        return -1;
    }
    uint32_t index = (uint32_t)handle & INDEX_MASK;
    // A slot that was never used has generation 0, but then it isn't live.
    if (index >= table->count || table->slots[index].state != TB_SLOT_LIVE ||
        tb_slot_handle(table, index) != handle) {
        return -1;
    }
    return (int32_t)index;
}

void tb_slot_retire(TbSlotTable *table, uint32_t index, uint64_t serial) {
    table->slots[index].state = TB_SLOT_DYING;
    table->slots[index].serial = serial;
    table->dying++;
}

void tb_slot_free(TbSlotTable *table, uint32_t index) {
    if (table->slots[index].state == TB_SLOT_DYING) {
        table->dying--;
    }
    table->slots[index].state = TB_SLOT_FREE;
}
