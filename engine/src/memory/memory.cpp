#include "memory/memory.hpp"
#include "core/core.hpp"
#include <algorithm>
#include <cassert>

namespace ditch::memory {

MemoryBudget::MemoryBudget(uint64_t budget_bytes, uint64_t reserve_bytes) noexcept
    : budget_bytes_(budget_bytes), reserve_bytes_(std::min(reserve_bytes, budget_bytes)) {}

uint64_t MemoryBudget::used_locked() const noexcept {
    return weights_bytes_ + kv_cache_bytes_ + recurrent_bytes_ + scratch_bytes_;
}

ditch_status_t MemoryBudget::try_acquire(AllocKind kind, uint64_t bytes) noexcept {
    if (bytes == 0) {
        return DITCH_OK;
    }
    std::lock_guard<std::mutex> lock(mu_);
    uint64_t next_used = 0;
    if (!core::checked_add_u64(used_locked(), bytes, next_used)) {
        return DITCH_ERR_OUT_OF_MEMORY;
    }
    uint64_t usable = budget_bytes_ > reserve_bytes_ ? (budget_bytes_ - reserve_bytes_) : 0;
    if (next_used > usable) {
        return DITCH_ERR_OUT_OF_MEMORY;
    }
    switch (kind) {
        case AllocKind::Weights: weights_bytes_ += bytes; break;
        case AllocKind::KvCache: kv_cache_bytes_ += bytes; break;
        case AllocKind::RecurrentState: recurrent_bytes_ += bytes; break;
        case AllocKind::Scratch: scratch_bytes_ += bytes; break;
    }
    ++active_allocs_;
    if (next_used > peak_bytes_) {
        peak_bytes_ = next_used;
    }
    return DITCH_OK;
}

void MemoryBudget::release(AllocKind kind, uint64_t bytes) noexcept {
    if (bytes == 0) {
        return;
    }
    std::lock_guard<std::mutex> lock(mu_);
    uint64_t* slot = nullptr;
    switch (kind) {
        case AllocKind::Weights: slot = &weights_bytes_; break;
        case AllocKind::KvCache: slot = &kv_cache_bytes_; break;
        case AllocKind::RecurrentState: slot = &recurrent_bytes_; break;
        case AllocKind::Scratch: slot = &scratch_bytes_; break;
    }
    assert(slot != nullptr && *slot >= bytes);
    *slot = (*slot >= bytes) ? (*slot - bytes) : 0;
    if (active_allocs_ > 0) {
        --active_allocs_;
    }
}

PressureLevel MemoryBudget::pressure_level() const noexcept {
    std::lock_guard<std::mutex> lock(mu_);
    uint64_t usable = budget_bytes_ > reserve_bytes_ ? (budget_bytes_ - reserve_bytes_) : 0;
    if (usable == 0) {
        return PressureLevel::Critical;
    }
    double ratio = static_cast<double>(used_locked()) / static_cast<double>(usable);
    if (ratio >= 0.95) return PressureLevel::Critical;
    if (ratio >= 0.85) return PressureLevel::High;
    if (ratio >= 0.70) return PressureLevel::Elevated;
    return PressureLevel::Normal;
}

PressureAction MemoryBudget::recommended_action() const noexcept {
    PressureLevel lvl = pressure_level();
    PressureAction act;
    if (lvl >= PressureLevel::Elevated) {
        act.stop_prefetch = true;
    }
    if (lvl >= PressureLevel::High) {
        act.shrink_cache = true;
        act.evict_cold = true;
    }
    if (lvl >= PressureLevel::Critical) {
        act.downgrade_weights = true;
        act.reduce_concurrency = true;
        act.reject_new_alloc = true;
    }
    return act;
}

ditch_memory_stats_t MemoryBudget::snapshot() const noexcept {
    std::lock_guard<std::mutex> lock(mu_);
    ditch_memory_stats_t st{};
    st.budget_bytes = budget_bytes_;
    st.weights_bytes = weights_bytes_;
    st.kv_cache_bytes = kv_cache_bytes_;
    st.recurrent_state_bytes = recurrent_bytes_;
    st.scratch_bytes = scratch_bytes_;
    st.reserve_bytes = reserve_bytes_;
    st.peak_bytes = peak_bytes_;
    st.active_allocations = active_allocs_;
    return st;
}

uint64_t MemoryBudget::available_bytes() const noexcept {
    std::lock_guard<std::mutex> lock(mu_);
    uint64_t usable = budget_bytes_ > reserve_bytes_ ? (budget_bytes_ - reserve_bytes_) : 0;
    uint64_t used = used_locked();
    return usable > used ? (usable - used) : 0;
}

BudgetLease::BudgetLease(MemoryBudget* budget, AllocKind kind, uint64_t bytes) noexcept
    : budget_(budget), kind_(kind), bytes_(bytes) {}

BudgetLease::~BudgetLease() noexcept {
    reset();
}

BudgetLease::BudgetLease(BudgetLease&& other) noexcept
    : budget_(other.budget_), kind_(other.kind_), bytes_(other.bytes_) {
    other.budget_ = nullptr;
    other.bytes_ = 0;
}

BudgetLease& BudgetLease::operator=(BudgetLease&& other) noexcept {
    if (this != &other) {
        reset();
        budget_ = other.budget_;
        kind_ = other.kind_;
        bytes_ = other.bytes_;
        other.budget_ = nullptr;
        other.bytes_ = 0;
    }
    return *this;
}

void BudgetLease::reset() noexcept {
    if (budget_ != nullptr) {
        budget_->release(kind_, bytes_);
        budget_ = nullptr;
        bytes_ = 0;
    }
}

} // namespace ditch::memory
