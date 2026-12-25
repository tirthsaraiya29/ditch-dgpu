#pragma once

#include <cstdint>

namespace ditch::runtime {

struct StageTimings {
    uint64_t io_ns = 0;
    uint64_t cpu_ns = 0;
    uint64_t vk_ns = 0;
    uint64_t npu_ns = 0;
    uint64_t sync_ns = 0;

    const char* classify_bottleneck() const noexcept;
};

} // namespace ditch::runtime
