#include "core/core.hpp"
#include "memory/arena.hpp"
#include "memory/memory.hpp"
#include "memory/ssd_streamer.hpp"
#include <cassert>
#include <cstdint>
#include <limits>
#include <vector>

int main() {
    uint64_t out = 0;
    assert(!ditch::core::checked_mul_u64(std::numeric_limits<uint64_t>::max(), 2, out));
    assert(ditch::core::checked_mul_u64(128, 64, out) && out == 8192);
    assert(!ditch::core::checked_add_u64(std::numeric_limits<uint64_t>::max(), 1, out));

    ditch::core::TensorShape s{{64, 32}};
    assert(s.checked_bytes(ditch::core::DType::F32, out) && out == 64ull * 32ull * 4ull);
    assert(s.checked_bytes(ditch::core::DType::Q4_0, out) && out == 64ull * 18ull);

    ditch::core::TensorShape overflow_s{{std::numeric_limits<int64_t>::max(), 4}};
    assert(!overflow_s.checked_bytes(ditch::core::DType::F32, out));

    // MemoryBudget + RAII BudgetLease zero-leak check.
    ditch::memory::MemoryBudget budget(1000, 200);
    assert(budget.available_bytes() == 800);
    {
        assert(budget.try_acquire(ditch::memory::AllocKind::Weights, 600) == DITCH_OK);
        ditch::memory::BudgetLease w(&budget, ditch::memory::AllocKind::Weights, 600);
        assert(budget.pressure_level() == ditch::memory::PressureLevel::Elevated);
        assert(budget.recommended_action().stop_prefetch);
        assert(budget.try_acquire(ditch::memory::AllocKind::KvCache, 300) == DITCH_ERR_OUT_OF_MEMORY);
        assert(budget.try_acquire(ditch::memory::AllocKind::Scratch, 180) == DITCH_OK);
        ditch::memory::BudgetLease sc(&budget, ditch::memory::AllocKind::Scratch, 180);
        assert(budget.pressure_level() == ditch::memory::PressureLevel::Critical);
        assert(budget.recommended_action().reject_new_alloc);
    }
    auto st = budget.snapshot();
    assert(st.active_allocations == 0);
    assert(st.weights_bytes == 0 && st.kv_cache_bytes == 0 && st.scratch_bytes == 0);
    assert(st.peak_bytes == 780);

    // SSD streamer coalescing and backpressure.
    ditch::memory::SsdStreamer ssd(16384, 2, 4096);
    auto merged = ssd.coalesce({{100, 500, 1}, {2000, 3000, 2}, {20000, 100, 1}});
    assert(merged.size() == 2);
    assert(merged[0].offset == 0 && merged[0].length == 8192 && merged[0].priority == 2);
    assert(ssd.submit_prefetch(merged[0], budget) == DITCH_OK);
    assert(ssd.submit_prefetch({0, 32768, 1}, budget) == DITCH_ERR_OUT_OF_MEMORY);
    ssd.cancel();
    assert(ssd.submit_prefetch(merged[0], budget) == DITCH_ERR_CANCELLED);

    // AlignedArena zero-malloc bump allocation and RAII release.
    {
        ditch::memory::MemoryBudget arena_budget(8192, 0);
        {
            ditch::memory::AlignedArena empty(0, &arena_budget);
            assert(empty.capacity_bytes() == 0);
            assert(empty.alloc(64) == nullptr);
            assert(arena_budget.snapshot().active_allocations == 0);
        }
        {
            ditch::memory::AlignedArena too_big(16384, &arena_budget);
            assert(too_big.capacity_bytes() == 0);
            assert(too_big.alloc(64) == nullptr);
            assert(arena_budget.snapshot().active_allocations == 0);
            assert(arena_budget.snapshot().scratch_bytes == 0);
        }
        {
            ditch::memory::AlignedArena overflow(std::numeric_limits<size_t>::max(), &arena_budget);
            assert(overflow.capacity_bytes() == 0);
            assert(overflow.alloc(64) == nullptr);
            assert(arena_budget.snapshot().active_allocations == 0);
        }
        {
            ditch::memory::AlignedArena arena(4096, &arena_budget);
            assert(arena.capacity_bytes() == 4096);
            assert(arena_budget.snapshot().scratch_bytes == 4096);
            float* a = arena.alloc_array<float>(128);
            assert(a != nullptr && (reinterpret_cast<uintptr_t>(a) % 64) == 0);
            void* b = arena.alloc(17, 64);
            assert(b != nullptr && (reinterpret_cast<uintptr_t>(b) % 64) == 0);
            assert(arena.alloc(4096, 64) == nullptr);
            assert(arena.high_water_bytes() >= 512);
            size_t hw = arena.high_water_bytes();
            arena.reset();
            assert(arena.used_bytes() == 0);
            assert(arena.high_water_bytes() == hw);
            assert(arena_budget.snapshot().active_allocations == 1);
        }
        assert(arena_budget.snapshot().active_allocations == 0);
        assert(arena_budget.snapshot().scratch_bytes == 0);
    }
    assert(budget.snapshot().active_allocations == 0);
    return 0;
}
