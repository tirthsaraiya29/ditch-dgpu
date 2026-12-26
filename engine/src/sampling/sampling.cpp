#include "sampling/sampling.hpp"
#include <algorithm>
#include <cmath>
#include <numeric>
#include <random>

namespace ditch::sampling {

int32_t sample_token(
    const std::vector<float>& logits,
    const std::vector<int32_t>& recent_tokens,
    const SamplerConfig& cfg
) {
    std::mt19937_64 rng(cfg.seed);
    return sample_token(logits, recent_tokens, cfg, rng);
}

int32_t sample_token(
    const std::vector<float>& logits,
    const std::vector<int32_t>& recent_tokens,
    const SamplerConfig& cfg,
    std::mt19937_64& rng
) {
    if (logits.empty()) {
        return -1;
    }

    std::vector<float> work = logits;
    if (cfg.logit_softcap > 0.0f) {
        const float cap = cfg.logit_softcap;
        const float inv_cap = 1.0f / cap;
        for (float& v : work) {
            v = cap * std::tanh(v * inv_cap);
        }
    }
    if (cfg.repeat_penalty > 1.0f) {
        std::vector<uint8_t> seen(work.size(), 0);
        for (int32_t tok : recent_tokens) {
            if (tok >= 0 && static_cast<size_t>(tok) < work.size()) {
                const size_t idx = static_cast<size_t>(tok);
                if (seen[idx]) continue;
                seen[idx] = 1;
                if (work[idx] > 0.0f) {
                    work[idx] /= cfg.repeat_penalty;
                } else {
                    work[idx] *= cfg.repeat_penalty;
                }
            }
        }
    }

    if (cfg.temperature <= 0.0f) {
        auto it = std::max_element(work.begin(), work.end());
        return static_cast<int32_t>(std::distance(work.begin(), it));
    }

    std::vector<int32_t> indices(work.size());
    std::iota(indices.begin(), indices.end(), 0);
    auto cmp_desc = [&](int32_t a, int32_t b) {
        return work[static_cast<size_t>(a)] > work[static_cast<size_t>(b)];
    };

    size_t keep = work.size();
    if (cfg.top_k > 0 && cfg.top_k < keep) {
        keep = cfg.top_k;
        std::partial_sort(indices.begin(), indices.begin() + static_cast<ptrdiff_t>(keep), indices.end(), cmp_desc);
    } else {
        std::sort(indices.begin(), indices.end(), cmp_desc);
    }
    indices.resize(keep);

    float max_logit = work[static_cast<size_t>(indices[0])];
    std::vector<float> probs(keep, 0.0f);
    float sum = 0.0f;
    for (size_t i = 0; i < keep; ++i) {
        float p = std::exp((work[static_cast<size_t>(indices[i])] - max_logit) / cfg.temperature);
        probs[i] = p;
        sum += p;
    }
    if (sum <= 0.0f) {
        return indices[0];
    }
    for (float& p : probs) {
        p /= sum;
    }

    if (cfg.min_p > 0.0f) {
        float threshold = probs[0] * cfg.min_p;
        size_t new_keep = 0;
        for (size_t i = 0; i < keep; ++i) {
            if (probs[i] >= threshold) ++new_keep;
            else break;
        }
        keep = std::max<size_t>(1, new_keep);
    }

    if (cfg.top_p > 0.0f && cfg.top_p < 1.0f) {
        float cum = 0.0f;
        size_t new_keep = 0;
        for (size_t i = 0; i < keep; ++i) {
            cum += probs[i];
            ++new_keep;
            if (cum >= cfg.top_p) break;
        }
        keep = std::max<size_t>(1, new_keep);
    }

    std::discrete_distribution<size_t> dist(probs.begin(), probs.begin() + static_cast<ptrdiff_t>(keep));
    return indices[dist(rng)];
}

OutputChannel ChannelRouter::route_token(
    int32_t tok,
    int32_t think_start,
    int32_t think_end,
    int32_t tool_start,
    int32_t tool_end
) noexcept {
    if (tok == think_start) { current = OutputChannel::Reasoning; return current; }
    if (tok == think_end) { current = OutputChannel::Content; return current; }
    if (tok == tool_start) { current = OutputChannel::ToolCall; return current; }
    if (tok == tool_end) { current = OutputChannel::Content; return current; }
    return current;
}

} // namespace ditch::sampling
