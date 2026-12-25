#pragma once

#include "backends/backends.hpp"
#include "cache/kv_cache.hpp"
#include "ditch_engine.h"
#include <cstdint>
#include <vector>

namespace ditch::arch {

struct DenseConfig {
    uint32_t dim = 64;
    uint32_t hidden_dim = 128;
    uint32_t n_heads = 4;
    uint32_t n_kv_heads = 2;
    uint32_t vocab_size = 512;
    float rms_eps = 1e-5f;
    float rope_theta = 10000.0f;
};

// Deterministic reference dense forward pass step for numerical & cache tests.
std::vector<float> dense_step_logits(
    const DenseConfig& cfg,
    int32_t token_id,
    uint32_t position
);

} // namespace ditch::arch
