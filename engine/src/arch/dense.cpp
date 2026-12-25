#include "arch/dense.hpp"
#include <cmath>

namespace ditch::arch {

std::vector<float> dense_step_logits(
    const DenseConfig& cfg,
    int32_t token_id,
    uint32_t position
) {
    std::vector<float> x(cfg.dim, 0.0f);
    std::vector<float> w(cfg.dim, 1.0f);
    std::vector<float> norm(cfg.dim, 0.0f);
    for (uint32_t i = 0; i < cfg.dim; ++i) {
        x[i] = std::sin(static_cast<float>(token_id + 1) * 0.13f + static_cast<float>(i) * 0.07f);
    }
    backends::cpu_rmsnorm(x.data(), w.data(), norm.data(), cfg.dim, cfg.rms_eps);
    backends::cpu_rope(norm.data(), cfg.dim, position, cfg.rope_theta);

    std::vector<float> logits(cfg.vocab_size, 0.0f);
    for (uint32_t v = 0; v < cfg.vocab_size; ++v) {
        float acc = 0.0f;
        for (uint32_t i = 0; i < cfg.dim; ++i) {
            acc += norm[i] * std::cos(static_cast<float>(v + 1) * 0.05f + static_cast<float>(i) * 0.11f);
        }
        logits[v] = acc;
    }
    return logits;
}

} // namespace ditch::arch
