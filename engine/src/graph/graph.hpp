#pragma once

#include "ditch_engine.h"
#include <cstdint>
#include <string>
#include <vector>

namespace ditch::graph {

enum class OpKind : uint8_t {
    MatMul = 0,
    RmsNorm = 1,
    RoPE = 2,
    SwiGLU = 3,
    CausalAttention = 4,
    GatedDeltaProduct = 5, /* Dory 2.0 recurrent sequence-mixing op */
    MoERoute = 6,
    GeGLU = 7,
    Conv1D = 8,
    SsmScan = 9,
    SlidingWindowAttention = 10,
    LogitSoftcap = 11,
};

struct GraphNode {
    uint32_t id = 0;
    OpKind op = OpKind::MatMul;
    std::vector<uint32_t> inputs;
    ditch_backend_kind_t assigned_backend = DITCH_BACKEND_CPU;
    uint32_t loop_index = 0; /* 0..3 for Dory 2.0 shared recurrent block */
};

struct ExecutionGraph {
    std::vector<GraphNode> nodes;
    ditch_status_t validate() const noexcept;
    void assign_backends(bool has_vulkan, bool has_mlx, bool has_npu) noexcept;
};

} // namespace ditch::graph
