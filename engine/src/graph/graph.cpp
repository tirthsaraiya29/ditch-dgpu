#include "graph/graph.hpp"

namespace ditch::graph {

ditch_status_t ExecutionGraph::validate() const noexcept {
    for (size_t i = 0; i < nodes.size(); ++i) {
        if (nodes[i].id != i) {
            return DITCH_ERR_INVALID_ARG;
        }
        for (uint32_t in_id : nodes[i].inputs) {
            if (in_id >= i) {
                return DITCH_ERR_INVALID_ARG; /* DAG must reference earlier nodes only. */
            }
        }
    }
    return DITCH_OK;
}

void ExecutionGraph::assign_backends(bool has_vulkan, bool has_mlx, bool has_npu) noexcept {
    (void)has_npu; /* NPU placement stays disabled until operator coverage is hardware-verified. */
    for (auto& n : nodes) {
        if (has_mlx && n.op != OpKind::GatedDeltaProduct) {
            n.assigned_backend = DITCH_BACKEND_MLX;
        } else if (has_vulkan && (n.op == OpKind::MatMul || n.op == OpKind::CausalAttention)) {
            n.assigned_backend = DITCH_BACKEND_VULKAN;
        } else {
            n.assigned_backend = DITCH_BACKEND_CPU;
        }
    }
}

} // namespace ditch::graph
