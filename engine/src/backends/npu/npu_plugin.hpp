#pragma once

#include "graph/graph.hpp"
#include <cstdint>

namespace ditch::backends::npu {

struct NpuPluginDescriptor {
    const char* runtime_name = "none";
    const char* driver_version = "none";
    bool available = false;
    uint32_t supported_ops_mask = 0; /* bit per graph::OpKind */
    double transfer_cost_ns_per_byte = 0.0;
    double sync_overhead_ns = 0.0;

    bool supports_op(graph::OpKind op) const noexcept {
        return available && ((supported_ops_mask & (1u << static_cast<uint32_t>(op))) != 0);
    }

    // Offload only when total estimated NPU path (compute + transfer + sync) beats CPU/iGPU.
    bool should_offload(graph::OpKind op, double est_npu_ns, uint64_t transfer_bytes, double est_alt_ns) const noexcept {
        if (!supports_op(op)) return false;
        double total_npu = est_npu_ns + static_cast<double>(transfer_bytes) * transfer_cost_ns_per_byte + sync_overhead_ns;
        return total_npu < est_alt_ns;
    }
};

} // namespace ditch::backends::npu
