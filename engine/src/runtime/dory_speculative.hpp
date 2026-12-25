#pragma once

#include "arch/dory2.hpp"
#include <cstdint>
#include <vector>

namespace ditch::runtime {

struct SpeculativeResult {
    size_t accepted_tokens = 0;
    size_t rejected_tokens = 0;
    std::vector<int32_t> committed_tokens;
};

// Optional Dory self-speculative decode: lower-loop draft verified by higher-loop pass.
// Rolls back recurrent state strictly to the last accepted token.
ditch_status_t dory_self_speculate_verify(
    uint8_t draft_loops,
    uint8_t verify_loops,
    const std::vector<int32_t>& draft_tokens,
    const std::vector<int32_t>& verify_tokens,
    cache::DoryRecurrentState& verify_state,
    const std::vector<std::vector<float>>& pre_draft_snapshot,
    SpeculativeResult& out
);

} // namespace ditch::runtime
