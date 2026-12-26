#pragma once

#include "ditch_engine.h"
#include "memory/memory.hpp"
#include <cstdint>
#include <vector>

namespace ditch::cache {

// Separate recurrent/convolutional state per Dory 2.0 loop (1..4).
// Never assumes last-loop-only state equals retaining every loop's state.
class DoryRecurrentState {
public:
    DoryRecurrentState(uint8_t loop_count, uint32_t state_dim, memory::MemoryBudget* budget = nullptr);
    ~DoryRecurrentState() noexcept;

    DoryRecurrentState(const DoryRecurrentState&) = delete;
    DoryRecurrentState& operator=(const DoryRecurrentState&) = delete;

    ditch_status_t set_loop_count(uint8_t new_loops) noexcept;
    uint8_t loop_count() const noexcept { return loop_count_; }
    uint32_t state_dim() const noexcept { return state_dim_; }
    uint64_t revision() const noexcept { return revision_; }

    void update_loop(uint8_t loop_idx, const std::vector<float>& delta) noexcept;
    const std::vector<float>& loop_state(uint8_t loop_idx) const;
    void save_snapshot(std::vector<std::vector<float>>& out) const;
    void restore_snapshot(const std::vector<std::vector<float>>& snap);
    void reset() noexcept;
    void clear() noexcept;

private:
    uint8_t loop_count_;
    uint32_t state_dim_;
    uint64_t revision_ = 1;
    memory::MemoryBudget* budget_;
    std::vector<std::vector<float>> per_loop_state_;
    std::vector<memory::BudgetLease> leases_;

    void allocate_loops();
};

} // namespace ditch::cache
