#include "runtime/scheduler.hpp"
#include <algorithm>

namespace ditch::runtime {

const char* StageTimings::classify_bottleneck() const noexcept {
    uint64_t peak = std::max({io_ns, cpu_ns, vk_ns, npu_ns, sync_ns});
    if (peak == 0) return "balanced";
    if (peak == io_ns) return "storage-bound";
    if (peak == sync_ns) return "sync-bound";
    if (peak == vk_ns) return "gpu-bound";
    if (peak == npu_ns) return "npu-bound";
    return "cpu-bound";
}

} // namespace ditch::runtime
