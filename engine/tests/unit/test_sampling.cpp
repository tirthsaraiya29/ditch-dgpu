#include "sampling/sampling.hpp"
#include <cassert>
#include <vector>

int main() {
    std::vector<float> logits{0.1f, 3.5f, 1.2f, 2.0f};
    ditch::sampling::SamplerConfig greedy;
    assert(ditch::sampling::sample_token(logits, {}, greedy) == 1);

    // Repeat penalty shifts winner away from repeated token.
    ditch::sampling::SamplerConfig pen;
    pen.repeat_penalty = 5.0f;
    assert(ditch::sampling::sample_token(logits, {1}, pen) == 3);

    // Seeded determinism.
    ditch::sampling::SamplerConfig stochastic;
    stochastic.temperature = 0.8f;
    stochastic.top_k = 3;
    stochastic.top_p = 0.9f;
    stochastic.min_p = 0.05f;
    stochastic.seed = 12345;
    int32_t s1 = ditch::sampling::sample_token(logits, {}, stochastic);
    int32_t s2 = ditch::sampling::sample_token(logits, {}, stochastic);
    assert(s1 == s2 && s1 >= 0 && s1 < 4);

    // Output channel routing preserves reasoning/tool boundaries.
    ditch::sampling::ChannelRouter router;
    assert(router.route_token(4, 4, 5, 6, 7) == ditch::sampling::OutputChannel::Reasoning);
    assert(router.route_token(99, 4, 5, 6, 7) == ditch::sampling::OutputChannel::Reasoning);
    assert(router.route_token(5, 4, 5, 6, 7) == ditch::sampling::OutputChannel::Content);
    assert(router.route_token(6, 4, 5, 6, 7) == ditch::sampling::OutputChannel::ToolCall);
    assert(router.route_token(7, 4, 5, 6, 7) == ditch::sampling::OutputChannel::Content);

    // Gemma 4 logit softcap preserves ordering below saturation and bounds extreme logits.
    std::vector<float> capped_order{15.0f, 25.0f, -1000.0f, 0.0f, 10.0f, 20.0f};
    ditch::sampling::SamplerConfig sc;
    sc.logit_softcap = 30.0f;
    sc.temperature = 0.0f;
    assert(ditch::sampling::sample_token(capped_order, {}, sc) == 1);
    std::vector<float> extreme{1000.0f, 1005.0f, -1000.0f, 0.0f, 10.0f, 20.0f};
    sc.temperature = 1.0f;
    sc.top_k = 2;
    sc.seed = 77;
    int32_t picked = ditch::sampling::sample_token(extreme, {}, sc);
    assert(picked == 0 || picked == 1);

    // Persistent RNG produces a sequence instead of repeating step 0.
    std::vector<float> flat{1.0f, 1.0f, 1.0f, 1.0f, 1.0f, 1.0f, 1.0f, 1.0f};
    ditch::sampling::SamplerConfig seq_cfg;
    seq_cfg.temperature = 1.0f;
    seq_cfg.seed = 999;
    std::mt19937_64 rng(seq_cfg.seed);
    bool saw_diff = false;
    int32_t first = ditch::sampling::sample_token(flat, {}, seq_cfg, rng);
    for (int i = 0; i < 16; ++i) {
        if (ditch::sampling::sample_token(flat, {}, seq_cfg, rng) != first) {
            saw_diff = true;
            break;
        }
    }
    assert(saw_diff);
    return 0;
}
