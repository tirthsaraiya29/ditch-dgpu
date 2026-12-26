#pragma once

#include <cstdint>
#include <string>
#include <vector>

namespace ditch::sampling {

struct SamplerConfig {
    float temperature = 0.0f; /* 0 = greedy */
    uint32_t top_k = 0;
    float top_p = 1.0f;
    float min_p = 0.0f;
    float repeat_penalty = 1.0f;
    float logit_softcap = 0.0f;
    uint64_t seed = 42;
};

int32_t sample_token(
    const std::vector<float>& logits,
    const std::vector<int32_t>& recent_tokens,
    const SamplerConfig& cfg
);

// Track output channels without corrupting structured tool-call payloads.
enum class OutputChannel : uint8_t {
    Content = 0,
    Reasoning = 1,
    ToolCall = 2,
};

struct ChannelRouter {
    OutputChannel current = OutputChannel::Content;
    OutputChannel route_token(int32_t tok, int32_t think_start, int32_t think_end, int32_t tool_start, int32_t tool_end) noexcept;
};

} // namespace ditch::sampling
