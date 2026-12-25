#pragma once

#include "memory/memory.hpp"
#include <cstddef>
#include <cstdint>
#include <vector>

namespace ditch::memory {

// 64-byte aligned bump-pointer arena for zero-malloc prefill/decode hot paths.
class AlignedArena {
public:
    AlignedArena(size_t capacity_bytes, MemoryBudget* budget = nullptr);
    ~AlignedArena() noexcept;

    AlignedArena(const AlignedArena&) = delete;
    AlignedArena& operator=(const AlignedArena&) = delete;

    void* alloc(size_t bytes, size_t alignment = 64) noexcept;
    template <typename T>
    T* alloc_array(size_t count) noexcept {
        if (count > capacity_ / sizeof(T)) return nullptr;
        return static_cast<T*>(alloc(count * sizeof(T), alignof(T) > 64 ? alignof(T) : 64));
    }
    void reset() noexcept { offset_ = 0; }
    size_t used_bytes() const noexcept { return offset_; }
    size_t capacity_bytes() const noexcept { return capacity_; }
    size_t high_water_bytes() const noexcept { return high_water_; }

private:
    size_t capacity_ = 0;
    size_t offset_ = 0;
    size_t high_water_ = 0;
    uint8_t* data_ = nullptr;
    BudgetLease lease_;
};

} // namespace ditch::memory
