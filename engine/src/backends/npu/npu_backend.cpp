#include "backends/backends.hpp"

namespace ditch::backends {

BackendCapabilities probe_npu() noexcept {
    BackendCapabilities caps;
    caps.kind = DITCH_BACKEND_NPU;
    caps.available = false;
    caps.shared_memory = true;
    caps.notes = "No hardware-validated NPU runtime available; capability-gated fallback to CPU/Vulkan";
    return caps;
}

} // namespace ditch::backends
