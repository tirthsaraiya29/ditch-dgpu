#pragma once

#include "core/core.hpp"
#include "ditch_engine.h"
#include <cstdint>
#include <string>
#include <unordered_map>
#include <vector>

namespace ditch::model {

struct TensorInfo {
    std::string name;
    core::TensorShape shape;
    core::DType dtype = core::DType::F32;
    uint64_t offset = 0;
    uint64_t byte_size = 0;
};

struct ModelManifest {
    uint32_t gguf_version = 0;
    std::string architecture;
    uint32_t context_length = 0;
    uint32_t layer_count = 0;
    uint32_t embedding_dim = 0;
    uint32_t head_count = 0;
    uint32_t kv_head_count = 0;
    uint64_t tensor_data_offset = 0;
    std::vector<TensorInfo> tensors;
    std::unordered_map<std::string, std::string> metadata;
    bool is_dory2 = false;
};

// Bounds-checked, overflow-safe GGUF header and tensor table parser.
// Validates every offset, length, and dimension without loading model weights.
ditch_status_t parse_gguf_bytes(const uint8_t* data, size_t size, ModelManifest& out, std::string& err);

} // namespace ditch::model
