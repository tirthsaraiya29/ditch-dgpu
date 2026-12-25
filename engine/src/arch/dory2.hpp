#pragma once

#include "cache/recurrent_state.hpp"
#include "ditch_engine.h"
#include <cstdint>
#include <vector>

namespace ditch::arch {

struct Dory2Config {
    uint32_t dim = 32;
    uint8_t loop_count = 1; /* 1..4 */
    uint32_t vocab_size = 256;
};

// Reference Dory 2.0 shared recurrent block with explicit 1..4 loop iterations
// and Gated DeltaProduct-style sequence mixing per loop.
ditch_status_t dory2_step(
    const Dory2Config& cfg,
    int32_t token_id,
    uint32_t position,
    cache::DoryRecurrentState& state,
    std::vector<float>& out_logits
);

} // namespace ditch::arch
