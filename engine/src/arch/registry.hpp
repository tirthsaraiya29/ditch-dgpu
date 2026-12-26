#pragma once

#include "model/gguf_loader.hpp"
#include <cstdint>
#include <string>

namespace ditch::arch {

enum class FfnActivation : uint8_t {
    SwiGLU = 0,
    GeGLU = 1,
    SsmOnly = 2,
};

enum class ResidencyStrategy : uint8_t {
    FullRam = 0,
    HybridKvBudget = 1,
    SsdStreamExperts = 2,
};

struct ArchProfile {
    model::ModelFamily family = model::ModelFamily::Dense;
    const char* name = "dense";
    bool uses_rope = true;
    bool uses_gqa = true;
    bool uses_sliding_window = false;
    bool uses_softcap = false;
    bool uses_moe = false;
    bool uses_ssm = false;
    bool uses_looped_recurrence = false;
    FfnActivation ffn = FfnActivation::SwiGLU;
    uint32_t default_sliding_window = 0;
    uint32_t default_max_loops = 1;
    uint32_t global_attn_every = 1; /* e.g., 6 means 5 local + 1 global */
};

struct MemoryPlan {
    ResidencyStrategy strategy = ResidencyStrategy::FullRam;
    uint64_t active_weight_bytes = 0;
    uint64_t expert_bytes = 0;
    uint64_t kv_cache_bytes = 0;
    uint64_t recurrent_state_bytes = 0;
    uint64_t total_estimated_bytes = 0;
    uint64_t available_bytes = 0;
    uint64_t reserve_bytes = 0;
    uint64_t kv_budget_bytes = 0;
    bool fits_in_ram = false;
};

ArchProfile lookup_arch_profile(const std::string& arch, const std::string& model_name = "") noexcept;
const char* residency_strategy_name(ResidencyStrategy strategy) noexcept;

// Computes a checked, reserve-respecting memory residency plan for thin laptops.
MemoryPlan compute_memory_plan(
    const model::ModelManifest& manifest,
    const ArchProfile& profile,
    uint64_t total_ram_bytes,
    uint64_t reserve_bytes,
    uint32_t target_ctx_len,
    uint32_t kv_bytes_per_elem = 2u
) noexcept;

} // namespace ditch::arch
