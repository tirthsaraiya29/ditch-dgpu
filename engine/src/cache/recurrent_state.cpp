#include "cache/recurrent_state.hpp"
#include <algorithm>
#include <stdexcept>

namespace ditch::cache {

DoryRecurrentState::DoryRecurrentState(uint8_t loop_count, uint32_t state_dim, memory::MemoryBudget* budget)
    : loop_count_(std::clamp<uint8_t>(loop_count, 1, 4)),
      state_dim_(state_dim == 0 ? 16 : state_dim),
      budget_(budget) {
    allocate_loops();
}

DoryRecurrentState::~DoryRecurrentState() noexcept {
    clear();
}

void DoryRecurrentState::allocate_loops() {
    leases_.clear();
    per_loop_state_.assign(loop_count_, std::vector<float>(state_dim_, 0.0f));
    if (budget_) {
        uint64_t per_loop_bytes = static_cast<uint64_t>(state_dim_) * sizeof(float);
        for (uint8_t i = 0; i < loop_count_; ++i) {
            if (budget_->try_acquire(memory::AllocKind::RecurrentState, per_loop_bytes) == DITCH_OK) {
                leases_.emplace_back(budget_, memory::AllocKind::RecurrentState, per_loop_bytes);
            }
        }
    }
}

ditch_status_t DoryRecurrentState::set_loop_count(uint8_t new_loops) noexcept {
    if (new_loops < 1 || new_loops > 4) {
        return DITCH_ERR_INVALID_ARG;
    }
    if (new_loops == loop_count_) {
        return DITCH_OK;
    }
    // Loop-count change alters execution semantics: invalidate prior recurrent state.
    const uint8_t prev_loops = loop_count_;
    const uint64_t prev_rev = revision_;
    loop_count_ = new_loops;
    ++revision_;
    try {
        allocate_loops();
    } catch (const std::bad_alloc&) {
        loop_count_ = prev_loops;
        revision_ = prev_rev;
        return DITCH_ERR_OUT_OF_MEMORY;
    }
    return DITCH_OK;
}

void DoryRecurrentState::update_loop(uint8_t loop_idx, const std::vector<float>& delta) noexcept {
    if (loop_idx >= per_loop_state_.size()) {
        return;
    }
    auto& st = per_loop_state_[loop_idx];
    size_t n = std::min(st.size(), delta.size());
    for (size_t i = 0; i < n; ++i) {
        st[i] = st[i] * 0.9f + delta[i];
    }
}

const std::vector<float>& DoryRecurrentState::loop_state(uint8_t loop_idx) const {
    if (loop_idx >= per_loop_state_.size()) {
        throw std::out_of_range("Dory loop index out of range");
    }
    return per_loop_state_[loop_idx];
}

void DoryRecurrentState::save_snapshot(std::vector<std::vector<float>>& out) const {
    out = per_loop_state_;
}

void DoryRecurrentState::restore_snapshot(const std::vector<std::vector<float>>& snap) {
    if (snap.size() == loop_count_ && per_loop_state_.size() == loop_count_) {
        per_loop_state_ = snap;
    }
}

void DoryRecurrentState::reset() noexcept {
    for (auto& st : per_loop_state_) {
        std::fill(st.begin(), st.end(), 0.0f);
    }
}

void DoryRecurrentState::clear() noexcept {
    per_loop_state_.clear();
    leases_.clear();
}

} // namespace ditch::cache
