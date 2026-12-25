#include "arch/dory2.hpp"
#include <cmath>

namespace ditch::arch {

ditch_status_t dory2_step(
    const Dory2Config& cfg,
    int32_t token_id,
    uint32_t position,
    cache::DoryRecurrentState& state,
    std::vector<float>& out_logits
) {
    if (cfg.loop_count < 1 || cfg.loop_count > 4) {
        return DITCH_ERR_INVALID_ARG;
    }
    if (state.loop_count() != cfg.loop_count) {
        return DITCH_ERR_CACHE_MISMATCH;
    }

    std::vector<float> hidden(cfg.dim, 0.0f);
    for (uint32_t i = 0; i < cfg.dim; ++i) {
        hidden[i] = std::sin(static_cast<float>(token_id + 1) * 0.11f +
                             static_cast<float>(position + 1) * 0.05f +
                             static_cast<float>(i) * 0.07f);
    }

    // Shared recurrent block executed loop_count times with distinct per-loop state.
    for (uint8_t l = 0; l < cfg.loop_count; ++l) {
        std::vector<float> delta(cfg.dim, 0.0f);
        float gate = 1.0f / (1.0f + std::exp(-static_cast<float>(l + 1) * 0.25f));
        for (uint32_t i = 0; i < cfg.dim; ++i) {
            delta[i] = gate * std::tanh(hidden[i] + 0.1f * static_cast<float>(l + 1));
        }
        state.update_loop(l, delta);
        const auto& st = state.loop_state(l);
        for (uint32_t i = 0; i < cfg.dim; ++i) {
            hidden[i] += st[i] * 0.5f;
        }
    }

    out_logits.assign(cfg.vocab_size, 0.0f);
    for (uint32_t v = 0; v < cfg.vocab_size; ++v) {
        float acc = 0.0f;
        for (uint32_t i = 0; i < cfg.dim; ++i) {
            acc += hidden[i] * std::cos(static_cast<float>(v + 1) * 0.03f + static_cast<float>(i) * 0.09f);
        }
        out_logits[v] = acc;
    }
    return DITCH_OK;
}

} // namespace ditch::arch
