#include "memory/arena.hpp"
#include <algorithm>
#include <cstdlib>
#include <limits>
#if defined(_WIN32)
#include <malloc.h>
#endif

namespace ditch::memory {

AlignedArena::AlignedArena(size_t capacity_bytes, MemoryBudget* budget)
    : capacity_(capacity_bytes) {
    if (capacity_ == 0) return;
    if (capacity_ > std::numeric_limits<size_t>::max() - 63) {
        capacity_ = 0;
        return;
    }
    size_t aligned_cap = ((capacity_ + 63) / 64) * 64;
    if (budget) {
        if (budget->try_acquire(AllocKind::Scratch, aligned_cap) != DITCH_OK) {
            capacity_ = 0;
            return;
        }
        lease_ = BudgetLease(budget, AllocKind::Scratch, aligned_cap);
    }
    capacity_ = aligned_cap;
#if defined(_WIN32)
    data_ = static_cast<uint8_t*>(_aligned_malloc(capacity_, 64));
#else
    void* p = nullptr;
    if (posix_memalign(&p, 64, capacity_) == 0) {
        data_ = static_cast<uint8_t*>(p);
    }
#endif
    if (!data_) {
        capacity_ = 0;
        lease_.reset();
    }
}

AlignedArena::~AlignedArena() noexcept {
    if (data_) {
#if defined(_WIN32)
        _aligned_free(data_);
#else
        std::free(data_);
#endif
        data_ = nullptr;
    }
}

void* AlignedArena::alloc(size_t bytes, size_t alignment) noexcept {
    if (!data_ || bytes == 0) return nullptr;
    size_t align = alignment < 8 ? 8 : alignment;
    size_t rem = offset_ % align;
    size_t pad = rem == 0 ? 0 : (align - rem);
    if (pad > capacity_ - offset_ || bytes > capacity_ - offset_ - pad) {
        return nullptr;
    }
    void* ptr = data_ + offset_ + pad;
    offset_ += pad + bytes;
    high_water_ = std::max(high_water_, offset_);
    return ptr;
}

} // namespace ditch::memory
