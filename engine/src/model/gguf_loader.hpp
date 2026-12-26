#pragma once

#include "core/core.hpp"
#include "ditch_engine.h"
#include <cstdint>
#include <string>
#include <unordered_map>
#include <vector>

namespace ditch::model {

enum class ModelFamily : uint8_t {
    Dense = 0,
    Qwen3 = 1,
    Qwen4 = 2,
    Gemma4 = 3,
    Mellum = 4,
    Mamba = 5,
    Dory2 = 6,
    Ornith = 7,
    Inkling2 = 8,
};

struct TensorInfo {
    std::string name;
    core::TensorShape shape;
    core::DType dtype = core::DType::F32;
    uint64_t offset = 0;
    uint64_t byte_size = 0;
};

struct ModelManifest {
    uint32_t gguf_version = 0;
    ModelFamily family = ModelFamily::Dense;
    std::string architecture;
    std::string model_name;
    uint32_t context_length = 0;
    uint32_t layer_count = 0;
    uint32_t embedding_dim = 0;
    uint32_t head_count = 0;
    uint32_t kv_head_count = 0;
    uint32_t key_length = 0;
    uint32_t value_length = 0;
    uint32_t feed_forward_length = 0;
    uint32_t expert_feed_forward_length = 0;
    uint32_t expert_shared_feed_forward_length = 0;
    uint32_t full_attention_interval = 0;
    uint32_t nextn_predict_layers = 0;
    uint32_t rope_dim = 0;
    uint32_t split_no = 0;
    uint32_t split_count = 0;
    uint32_t sliding_window = 0;
    uint32_t expert_count = 0;
    uint32_t expert_used_count = 0;
    uint32_t ssm_conv_kernel = 0;
    uint32_t ssm_state_size = 0;
    uint32_t ssm_inner_size = 0;
    uint32_t ssm_group_count = 0;
    uint64_t vocab_size = 0;
    uint64_t total_tensor_bytes = 0;
    float rope_freq_base = 0.0f;
    float rms_norm_eps = 0.0f;
    float final_logit_softcap = 0.0f;
    uint64_t tensor_data_offset = 0;
    uint32_t alignment = 32;
    int32_t bos_token_id = -1;
    int32_t eos_token_id = -1;
    int32_t eot_token_id = -1;
    std::string tokenizer_model;
    std::vector<std::string> tokenizer_tokens;
    std::vector<float> tokenizer_scores;
    std::vector<std::string> tokenizer_merges;
    std::vector<TensorInfo> tensors;
    std::unordered_map<std::string, std::string> metadata;
    bool is_dory2 = false;
};

ModelFamily classify_model_family(const std::string& arch, const std::string& model_name) noexcept;

// Bounds-checked, overflow-safe GGUF header and tensor table parser.
// Validates every offset, length, and dimension without loading model weights.
ditch_status_t parse_gguf_bytes(
    const uint8_t* data,
    size_t size,
    ModelManifest& out,
    std::string& err,
    bool load_tokenizer_arrays = false
);

} // namespace ditch::model
