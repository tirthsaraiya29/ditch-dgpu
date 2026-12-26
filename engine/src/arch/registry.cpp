#include "arch/registry.hpp"
#include "core/core.hpp"
#include <algorithm>
#include <cctype>

namespace ditch::arch {

namespace {

std::string to_lower(const std::string& s) {
    std::string out = s;
    std::transform(out.begin(), out.end(), out.begin(), [](unsigned char c) {
        return static_cast<char>(std::tolower(c));
    });
    return out;
}

bool contains_ci(const std::string& hay, const char* needle) {
    return hay.find(needle) != std::string::npos;
}

uint64_t sat_add(uint64_t a, uint64_t b) noexcept {
    uint64_t out = 0;
    return core::checked_add_u64(a, b, out) ? out : UINT64_MAX;
}

uint64_t sat_mul(uint64_t a, uint64_t b) noexcept {
    uint64_t out = 0;
    return core::checked_mul_u64(a, b, out) ? out : UINT64_MAX;
}

} // namespace

ArchProfile lookup_arch_profile(const std::string& arch, const std::string& model_name) noexcept {
    model::ModelFamily fam = model::classify_model_family(arch, model_name);
    std::string a = to_lower(arch);
    std::string n = to_lower(model_name);
    bool is_moe_name = contains_ci(a, "moe") || contains_ci(n, "moe");

    ArchProfile p{};
    p.family = fam;
    switch (fam) {
        case model::ModelFamily::Qwen3:
            p.name = contains_ci(n, "qwen3.8") || contains_ci(a, "qwen3.8") ? "qwen3.8"
                   : is_moe_name ? "qwen3moe" : "qwen3";
            p.uses_moe = is_moe_name;
            p.ffn = FfnActivation::SwiGLU;
            return p;
        case model::ModelFamily::Qwen4:
            p.name = is_moe_name || contains_ci(n, "35b") ? "qwen4moe" : "qwen4";
            p.uses_moe = is_moe_name || contains_ci(n, "35b");
            p.ffn = FfnActivation::SwiGLU;
            return p;
        case model::ModelFamily::Gemma4:
            p.name = "gemma4";
            p.uses_sliding_window = true;
            p.uses_softcap = true;
            p.ffn = FfnActivation::GeGLU;
            p.default_sliding_window = 4096;
            p.global_attn_every = 6;
            return p;
        case model::ModelFamily::Mellum:
            p.name = "mellum";
            p.ffn = FfnActivation::SwiGLU;
            return p;
        case model::ModelFamily::Mamba:
            p.name = (contains_ci(a, "mamba2") || contains_ci(n, "mamba2")) ? "mamba2" : "mamba";
            p.uses_rope = false;
            p.uses_gqa = false;
            p.uses_ssm = true;
            p.ffn = FfnActivation::SsmOnly;
            return p;
        case model::ModelFamily::Ornith:
            p.name = "ornith";
            p.ffn = FfnActivation::SwiGLU;
            return p;
        case model::ModelFamily::Inkling2:
            p.name = contains_ci(n, "mini") ? "inkling2-mini" : "inkling2";
            p.ffn = FfnActivation::SwiGLU;
            return p;
        case model::ModelFamily::Dory2:
            p.name = "dory2";
            p.uses_looped_recurrence = true;
            p.default_max_loops = 4;
            p.ffn = FfnActivation::SwiGLU;
            return p;
        case model::ModelFamily::Dense:
            p.name = "dense";
            return p;
    }
    return p;
}

const char* residency_strategy_name(ResidencyStrategy strategy) noexcept {
    switch (strategy) {
        case ResidencyStrategy::FullRam: return "full-ram";
        case ResidencyStrategy::HybridKvBudget: return "hybrid-kv-budget";
        case ResidencyStrategy::SsdStreamExperts: return "ssd-stream-experts";
    }
    return "unknown";
}

MemoryPlan compute_memory_plan(
    const model::ModelManifest& manifest,
    const ArchProfile& profile,
    uint64_t total_ram_bytes,
    uint64_t reserve_bytes,
    uint32_t target_ctx_len,
    uint32_t kv_bytes_per_elem
) noexcept {
    MemoryPlan plan{};
    plan.reserve_bytes = reserve_bytes;
    plan.available_bytes = total_ram_bytes > reserve_bytes ? (total_ram_bytes - reserve_bytes) : 0;

    uint32_t layers = manifest.layer_count > 0 ? manifest.layer_count : 1u;
    uint32_t emb = manifest.embedding_dim;
    uint32_t heads = manifest.head_count > 0 ? manifest.head_count : 1u;
    uint32_t kv_heads = manifest.kv_head_count > 0 ? manifest.kv_head_count : heads;
    uint32_t head_dim = emb > 0 ? (emb / heads) : 0u;
    uint32_t ctx = target_ctx_len > 0 ? target_ctx_len : manifest.context_length;
    uint32_t win = manifest.sliding_window > 0 ? manifest.sliding_window : profile.default_sliding_window;

    // Split weight footprint between always-resident and routed expert tensors when MoE.
    bool is_moe = profile.uses_moe || manifest.expert_count > 1;
    uint64_t total_weights = manifest.total_tensor_bytes;
    if (is_moe && total_weights > 0) {
        uint32_t used = manifest.expert_used_count > 0 ? manifest.expert_used_count : 2u;
        uint32_t total_exp = manifest.expert_count > used ? manifest.expert_count : (used * 4u);
        uint64_t expert_share = (total_weights / 5u) * 4u; // Conservative 80% routed FFN estimate when per-tensor tags absent.
        uint64_t active_expert_bytes = (expert_share / total_exp) * used;
        plan.expert_bytes = expert_share;
        plan.active_weight_bytes = sat_add(total_weights - expert_share, active_expert_bytes);
    } else {
        plan.active_weight_bytes = total_weights;
        plan.expert_bytes = 0;
    }

    // KV cache bytes for K + V per element per layer.
    const uint64_t kv_elem_bytes = sat_mul(kv_bytes_per_elem > 0 ? kv_bytes_per_elem : 2u, 2u);
    if (!profile.uses_ssm && ctx > 0 && head_dim > 0) {
        uint64_t kv_per_tok = sat_mul(sat_mul(kv_heads, head_dim), kv_elem_bytes);
        uint64_t total_kv = 0;
        if (profile.uses_sliding_window && win > 0 && profile.global_attn_every > 1) {
            uint32_t global_layers = (layers + profile.global_attn_every - 1u) / profile.global_attn_every;
            uint32_t local_layers = layers - global_layers;
            uint32_t local_ctx = std::min(ctx, win);
            uint64_t local_bytes = sat_mul(sat_mul(local_layers, local_ctx), kv_per_tok);
            uint64_t global_bytes = sat_mul(sat_mul(global_layers, ctx), kv_per_tok);
            total_kv = sat_add(local_bytes, global_bytes);
        } else {
            total_kv = sat_mul(sat_mul(layers, ctx), kv_per_tok);
        }
        plan.kv_cache_bytes = total_kv;
    }

    // Recurrent/SSM state bytes (fp32 for numerical stability).
    if (profile.uses_ssm) {
        uint32_t inner = manifest.ssm_inner_size > 0 ? manifest.ssm_inner_size : (emb * 2u);
        uint32_t state = manifest.ssm_state_size > 0 ? manifest.ssm_state_size : 16u;
        uint32_t conv = manifest.ssm_conv_kernel > 0 ? manifest.ssm_conv_kernel : 4u;
        uint64_t ssm_bytes = sat_mul(sat_mul(inner, state), 4u);
        uint64_t conv_bytes = sat_mul(sat_mul(inner, conv), 4u);
        plan.recurrent_state_bytes = sat_mul(layers, sat_add(ssm_bytes, conv_bytes));
    } else if (profile.uses_looped_recurrence) {
        uint32_t loops = profile.default_max_loops > 0 ? profile.default_max_loops : 1u;
        uint64_t per_loop = sat_mul(emb > 0 ? emb : 32u, sizeof(float));
        plan.recurrent_state_bytes = sat_mul(sat_mul(layers, loops), per_loop);
    }

    uint64_t full_weights = sat_add(
        is_moe && total_weights > 0 ? total_weights : plan.active_weight_bytes,
        0
    );
    uint64_t state_total = sat_add(plan.kv_cache_bytes, plan.recurrent_state_bytes);
    plan.total_estimated_bytes = sat_add(full_weights, state_total);

    if (plan.total_estimated_bytes <= plan.available_bytes) {
        plan.strategy = ResidencyStrategy::FullRam;
        plan.fits_in_ram = true;
        plan.kv_budget_bytes = plan.kv_cache_bytes;
        return plan;
    }

    uint64_t min_resident = sat_add(plan.active_weight_bytes, plan.recurrent_state_bytes);
    if (is_moe && min_resident <= plan.available_bytes) {
        plan.strategy = ResidencyStrategy::SsdStreamExperts;
        plan.fits_in_ram = true;
        uint64_t headroom = plan.available_bytes - min_resident;
        plan.kv_budget_bytes = std::min(plan.kv_cache_bytes, headroom);
        return plan;
    }

    plan.strategy = ResidencyStrategy::HybridKvBudget;
    plan.fits_in_ram = (full_weights <= plan.available_bytes);
    plan.kv_budget_bytes = plan.fits_in_ram ? (plan.available_bytes - full_weights) : 0;
    return plan;
}

} // namespace ditch::arch
