#include "backends/backends.hpp"

namespace ditch::backends {

BackendCapabilities probe_mlx() noexcept {
    BackendCapabilities caps;
    caps.kind = DITCH_BACKEND_MLX;
    caps.shared_memory = true;
#if defined(DITCH_ENABLE_MLX)
    caps.available = false;
    caps.device_name = "Apple Silicon (MLX SDK pending link)";
    caps.notes = "MLX backend flag enabled; physical Apple Silicon hardware validation required";
#else
    caps.available = false;
    caps.notes = "Built on non-Apple-Silicon target without DITCH_MLX";
#endif
    return caps;
}

} // namespace ditch::backends
