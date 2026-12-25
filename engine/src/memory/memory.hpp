#pragma once

#include "ditch_engine.h"
#include <atomic>
#include <cstdint>
#include <mutex>

namespace ditch::memory {

enum class ResidencyTier : uint8_t {
    DeviceLocal = 0,
    SystemRam = 1,
    Mmap = 2,
    SsdStreamed = 3,
    EvictableCache = 4,
};

enum class PressureLevel : uint8_t {
    Normal = 0,
    Elevated = 1,
    High = 2,
    Critical = 3,
};

enum class AllocKind : uint8_t {
    Weights = 0,
    KvCache = 1,
    RecurrentState = 2,
    Scratch = 3,
};

struct PressureAction {
    bool stop_prefetch = false;
    bool shrink_cache = false;
    bool evict_cold = false;
    bool downgrade_weights = false;
    bool reduce_concurrency = false;
    bool reject_new_alloc = false;
};

class MemoryBudget {
public:
    MemoryBudget(uint64_t budget_bytes, uint64_t reserve_bytes) noexcept;

    ditch_status_t try_acquire(AllocKind kind, uint64_t bytes) noexcept;
    void release(AllocKind kind, uint64_t bytes) noexcept;

    PressureLevel pressure_level() const noexcept;
    PressureAction recommended_action() const noexcept;
    ditch_memory_stats_t snapshot() const noexcept;
    uint64_t available_bytes() const noexcept;

private:
    uint64_t budget_bytes_;
    uint64_t reserve_bytes_;
    mutable std::mutex mu_;
    uint64_t weights_bytes_ = 0;
    uint64_t kv_cache_bytes_ = 0;
    uint64_t recurrent_bytes_ = 0;
    uint64_t scratch_bytes_ = 0;
    uint64_t peak_bytes_ = 0;
    uint64_t active_allocs_ = 0;

    uint64_t used_locked() const noexcept;
};

// RAII guard guaranteeing paired release on every exit path.
class BudgetLease {
public:
    BudgetLease() noexcept = default;
    BudgetLease(MemoryBudget* budget, AllocKind kind, uint64_t bytes) noexcept;
    ~BudgetLease() noexcept;

    BudgetLease(const BudgetLease&) = delete;
    BudgetLease& operator=(const BudgetLease&) = delete;
    BudgetLease(BudgetLease&& other) noexcept;
    BudgetLease& operator=(BudgetLease&& other) noexcept;

    uint64_t bytes() const noexcept { return bytes_; }
    bool valid() const noexcept { return budget_ != nullptr; }
    void reset() noexcept;

private:
    MemoryBudget* budget_ = nullptr;
    AllocKind kind_ = AllocKind::Scratch;
    uint64_t bytes_ = 0;
};

} // namespace ditch::memory
