#pragma once

#include "backends/cpu/thread_pool.hpp"
#include "cache/kv_cache.hpp"
#include "ditch_engine.h"
#include "model/gguf_loader.hpp"
#include "quant/quant.hpp"
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <string>
#include <vector>

namespace ditch::runtime {

struct RunnerStageTimings {
    uint64_t embed_ns = 0;
    uint64_t norm_ns = 0;
    uint64_t attn_ns = 0;
    uint64_t ffn_ns = 0;
    uint64_t lm_head_ns = 0;
    uint64_t total_ns = 0;
};

struct ModelRunnerConfig {
    uint32_t max_context = 512;
    uint32_t max_threads = 0;
    ditch_power_mode_t power_mode = DITCH_POWER_BALANCED;
    bool use_geglu = false;
};

struct LayerKvSlot {
    std::vector<float> k_f32;
    std::vector<float> v_f32;
    std::vector<uint16_t> k_f16;
    std::vector<uint16_t> v_f16;
    std::vector<quant::GgufBlockQ8_0> k_q8;
    std::vector<quant::GgufBlockQ8_0> v_q8;
};

struct KvSession {
    cache::KvQuantMode mode = cache::KvQuantMode::F32;
    cache::KvQuantMode allocated_mode = cache::KvQuantMode::F32;
    std::vector<int32_t> tokens;
    std::vector<std::vector<LayerKvSlot>> layers;
    std::vector<float> last_hidden;

    void reset() noexcept {
        tokens.clear();
        for (auto& layer : layers) {
            layer.clear();
        }
        last_hidden.clear();
        allocated_mode = mode;
    }
};

// Tensor-backed dense transformer runner over a caller-owned buffer (e.g. MmapFile).
class ModelRunner {
public:
    ModelRunner() = default;

    ditch_status_t bind(
        const model::ModelManifest& manifest,
        const uint8_t* data,
        size_t size,
        ModelRunnerConfig cfg,
        std::string& err
    );

    bool is_bound() const noexcept { return bound_; }
    uint32_t layer_count() const noexcept { return layer_count_; }
    uint32_t embedding_dim() const noexcept { return dim_; }
    uint32_t kv_dim() const noexcept { return k_dim_; }
    uint32_t vocab_size() const noexcept { return vocab_size_; }

    ditch_status_t eval_prompt(
        const std::vector<int32_t>& tokens,
        KvSession& session,
        std::vector<float>& logits_out,
        RunnerStageTimings* timings = nullptr,
        const std::atomic<bool>* cancelled = nullptr,
        size_t* reused_prefix_out = nullptr
    ) const;

private:
    struct TensorView {
        const uint8_t* ptr = nullptr;
        core::DType dtype = core::DType::F32;
        uint64_t cols = 0;
        uint64_t rows = 0;
        uint64_t depth = 1;
        uint64_t row_bytes = 0;
        uint64_t expert_bytes = 0;

        TensorView slice_expert(uint32_t e) const noexcept {
            TensorView v = *this;
            v.ptr = ptr + static_cast<size_t>(e) * static_cast<size_t>(expert_bytes);
            v.depth = 1;
            return v;
        }
    };

    struct LayerWeights {
        bool is_moe = false;
        bool has_q_bias = false;
        bool has_k_bias = false;
        bool has_v_bias = false;
        bool has_q_norm = false;
        bool has_k_norm = false;
        bool has_post_ffw_norm = false;
        bool has_shared_exp = false;
        bool has_shared_gate_inp = false;
        uint32_t ffn_dim = 0;
        uint32_t shexp_dim = 0;
        TensorView attn_norm;
        TensorView attn_q;
        TensorView attn_k;
        TensorView attn_v;
        TensorView attn_q_bias;
        TensorView attn_k_bias;
        TensorView attn_v_bias;
        TensorView attn_q_norm;
        TensorView attn_k_norm;
        TensorView attn_output;
        TensorView ffn_norm;
        TensorView post_ffw_norm;
        TensorView ffn_gate;
        TensorView ffn_up;
        TensorView ffn_down;
        TensorView ffn_gate_inp;
        TensorView ffn_gate_exps;
        TensorView ffn_up_exps;
        TensorView ffn_down_exps;
        TensorView ffn_gate_shexp;
        TensorView ffn_up_shexp;
        TensorView ffn_down_shexp;
        TensorView ffn_gate_inp_shexp;
    };

    bool bound_ = false;
    bool use_geglu_ = false;
    bool is_gemma_ = false;
    bool interleaved_rope_ = false;
    float embed_scale_ = 1.0f;
    float logit_softcap_ = 0.0f;
    uint32_t layer_count_ = 0;
    uint32_t dim_ = 0;
    uint32_t max_ffn_dim_ = 0;
    uint32_t head_count_ = 0;
    uint32_t kv_head_count_ = 0;
    uint32_t key_dim_ = 0;
    uint32_t val_dim_ = 0;
    uint32_t q_dim_ = 0;
    uint32_t k_dim_ = 0;
    uint32_t v_dim_ = 0;
    uint32_t rope_dim_ = 0;
    uint32_t sliding_window_ = 0;
    uint32_t expert_count_ = 0;
    uint32_t expert_used_count_ = 0;
    uint32_t vocab_size_ = 0;
    uint32_t max_context_ = 0;
    float rms_eps_ = 1e-5f;

    TensorView token_embd_;
    TensorView output_norm_;
    TensorView output_;
    std::vector<LayerWeights> layers_;
    std::vector<float> rope_cos_;
    std::vector<float> rope_sin_;
    mutable std::unique_ptr<backends::cpu::ThreadPool> pool_;

    static bool is_supported_weight_dtype(core::DType dtype) noexcept;
    static float dot_row(const TensorView& w, uint64_t row, const float* x) noexcept;
    void matvec(const TensorView& w, const float* x, float* out) const;
    static void decode_row(const TensorView& w, uint64_t row, float* out) noexcept;
};

} // namespace ditch::runtime
