#include "runtime/model_runner.hpp"

#include "backends/backends.hpp"
#include "core/core.hpp"
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <limits>
#include <unordered_map>

namespace ditch::runtime {

namespace {

bool is_interleaved_rope_arch(const std::string& arch) noexcept {
    return arch == "llama" || arch == "mistral" || arch == "codellama" || arch == "starcoder" || arch == "internlm2";
}

void decode_norm_to_f32(const uint8_t* ptr, core::DType dtype, size_t n, float* dst, float offset = 0.0f) noexcept {
    if (dtype == core::DType::F32) {
        std::memcpy(dst, ptr, n * sizeof(float));
    } else if (dtype == core::DType::F16) {
        for (size_t i = 0; i < n; ++i) {
            uint16_t raw = 0;
            std::memcpy(&raw, ptr + i * sizeof(uint16_t), sizeof(uint16_t));
            dst[i] = quant::f16_to_f32(raw);
        }
    } else if (dtype == core::DType::BF16) {
        for (size_t i = 0; i < n; ++i) {
            uint16_t raw = 0;
            std::memcpy(&raw, ptr + i * sizeof(uint16_t), sizeof(uint16_t));
            dst[i] = quant::bf16_to_f32(raw);
        }
    } else {
        std::fill(dst, dst + n, 1.0f);
        return;
    }
    if (offset != 0.0f) {
        for (size_t i = 0; i < n; ++i) {
            dst[i] += offset;
        }
    }
}

void add_bias_f32(const uint8_t* ptr, core::DType dtype, size_t n, float* dst) noexcept {
    if (dtype == core::DType::F32) {
        for (size_t i = 0; i < n; ++i) {
            float b = 0.0f;
            std::memcpy(&b, ptr + i * sizeof(float), sizeof(float));
            dst[i] += b;
        }
    } else if (dtype == core::DType::F16) {
        for (size_t i = 0; i < n; ++i) {
            uint16_t raw = 0;
            std::memcpy(&raw, ptr + i * sizeof(uint16_t), sizeof(uint16_t));
            dst[i] += quant::f16_to_f32(raw);
        }
    } else if (dtype == core::DType::BF16) {
        for (size_t i = 0; i < n; ++i) {
            uint16_t raw = 0;
            std::memcpy(&raw, ptr + i * sizeof(uint16_t), sizeof(uint16_t));
            dst[i] += quant::bf16_to_f32(raw);
        }
    }
}

} // namespace

bool ModelRunner::is_supported_weight_dtype(core::DType dtype) noexcept {
    switch (dtype) {
        case core::DType::F32:
        case core::DType::F16:
        case core::DType::BF16:
        case core::DType::I8:
        case core::DType::Q8_0:
        case core::DType::Q4_0:
        case core::DType::Q4_1:
        case core::DType::Q5_0:
        case core::DType::Q5_1:
        case core::DType::Q2_K:
        case core::DType::Q3_K:
        case core::DType::Q4_K:
        case core::DType::Q5_K:
        case core::DType::Q6_K:
        case core::DType::Q8_K:
        case core::DType::IQ4_NL:
        case core::DType::IQ4_XS:
            return true;
        default:
            return false;
    }
}

float ModelRunner::dot_row(const TensorView& w, uint64_t row, const float* x) noexcept {
    const uint8_t* rp = w.ptr + static_cast<size_t>(row * w.row_bytes);
    const size_t cols = static_cast<size_t>(w.cols);
    switch (w.dtype) {
        case core::DType::F32: {
            if ((reinterpret_cast<uintptr_t>(rp) % alignof(float)) == 0) {
                return backends::cpu_dot_f32_dispatch(reinterpret_cast<const float*>(rp), x, cols);
            }
            float acc = 0.0f;
            for (size_t i = 0; i < cols; ++i) {
                float v = 0.0f;
                std::memcpy(&v, rp + i * sizeof(float), sizeof(float));
                acc += v * x[i];
            }
            return acc;
        }
        case core::DType::F16: {
            float acc = 0.0f;
            for (size_t i = 0; i < cols; ++i) {
                uint16_t raw = 0;
                std::memcpy(&raw, rp + i * sizeof(uint16_t), sizeof(uint16_t));
                acc += quant::f16_to_f32(raw) * x[i];
            }
            return acc;
        }
        case core::DType::BF16: {
            float acc = 0.0f;
            for (size_t i = 0; i < cols; ++i) {
                uint16_t raw = 0;
                std::memcpy(&raw, rp + i * sizeof(uint16_t), sizeof(uint16_t));
                acc += quant::bf16_to_f32(raw) * x[i];
            }
            return acc;
        }
        case core::DType::I8: {
            const auto* q = reinterpret_cast<const int8_t*>(rp);
            float acc = 0.0f;
            for (size_t i = 0; i < cols; ++i) acc += static_cast<float>(q[i]) * x[i];
            return acc;
        }
        case core::DType::Q8_0:
            return backends::cpu_dot_gguf_q8_0_f32_dispatch(
                reinterpret_cast<const quant::GgufBlockQ8_0*>(rp), x, cols / 32u);
        case core::DType::Q4_0:
            return backends::cpu_dot_gguf_q4_0_f32_dispatch(
                reinterpret_cast<const quant::GgufBlockQ4_0*>(rp), x, cols / 32u);
        case core::DType::Q4_1:
            return quant::dot_q4_1_f32(
                reinterpret_cast<const quant::GgufBlockQ4_1*>(rp), x, cols / 32u);
        case core::DType::Q5_0:
            return quant::dot_q5_0_f32(
                reinterpret_cast<const quant::GgufBlockQ5_0*>(rp), x, cols / 32u);
        case core::DType::Q5_1:
            return quant::dot_q5_1_f32(
                reinterpret_cast<const quant::GgufBlockQ5_1*>(rp), x, cols / 32u);
        case core::DType::Q2_K:
            return quant::dot_q2_k_f32(
                reinterpret_cast<const quant::GgufBlockQ2_K*>(rp), x, cols / 256u);
        case core::DType::Q3_K:
            return quant::dot_q3_k_f32(
                reinterpret_cast<const quant::GgufBlockQ3_K*>(rp), x, cols / 256u);
        case core::DType::Q4_K:
            return backends::cpu_dot_q4_k_f32_dispatch(
                reinterpret_cast<const quant::GgufBlockQ4_K*>(rp), x, cols / 256u);
        case core::DType::Q5_K:
            return quant::dot_q5_k_f32(
                reinterpret_cast<const quant::GgufBlockQ5_K*>(rp), x, cols / 256u);
        case core::DType::Q6_K:
            return backends::cpu_dot_q6_k_f32_dispatch(
                reinterpret_cast<const quant::GgufBlockQ6_K*>(rp), x, cols / 256u);
        case core::DType::Q8_K:
            return backends::cpu_dot_q8_k_f32_dispatch(
                reinterpret_cast<const quant::GgufBlockQ8_K*>(rp), x, cols / 256u);
        case core::DType::IQ4_NL:
            return quant::dot_iq4_nl_f32(
                reinterpret_cast<const quant::GgufBlockIQ4_NL*>(rp), x, cols / 32u);
        case core::DType::IQ4_XS:
            return quant::dot_iq4_xs_f32(
                reinterpret_cast<const quant::GgufBlockIQ4_XS*>(rp), x, cols / 256u);
        default:
            return 0.0f;
    }
}

void ModelRunner::matvec(const TensorView& w, const float* x, float* out) const {
    if (pool_ && pool_->size() > 1 && w.rows >= 64) {
        pool_->parallel_for(0, static_cast<size_t>(w.rows), [&](size_t begin, size_t end) {
            for (size_t r = begin; r < end; ++r) {
                out[r] = dot_row(w, static_cast<uint64_t>(r), x);
            }
        });
        return;
    }
    for (uint64_t r = 0; r < w.rows; ++r) {
        out[r] = dot_row(w, r, x);
    }
}

void ModelRunner::decode_row(const TensorView& w, uint64_t row, float* out) noexcept {
    const uint8_t* rp = w.ptr + static_cast<size_t>(row * w.row_bytes);
    const size_t cols = static_cast<size_t>(w.cols);
    switch (w.dtype) {
        case core::DType::F32:
            std::memcpy(out, rp, cols * sizeof(float));
            break;
        case core::DType::F16: {
            for (size_t i = 0; i < cols; ++i) {
                uint16_t raw = 0;
                std::memcpy(&raw, rp + i * sizeof(uint16_t), sizeof(uint16_t));
                out[i] = quant::f16_to_f32(raw);
            }
            break;
        }
        case core::DType::BF16: {
            for (size_t i = 0; i < cols; ++i) {
                uint16_t raw = 0;
                std::memcpy(&raw, rp + i * sizeof(uint16_t), sizeof(uint16_t));
                out[i] = quant::bf16_to_f32(raw);
            }
            break;
        }
        case core::DType::I8: {
            const auto* q = reinterpret_cast<const int8_t*>(rp);
            for (size_t i = 0; i < cols; ++i) out[i] = static_cast<float>(q[i]);
            break;
        }
        case core::DType::Q8_0:
            quant::dequantize_gguf_q8_0(reinterpret_cast<const quant::GgufBlockQ8_0*>(rp), cols / 32u, out);
            break;
        case core::DType::Q4_0:
            quant::dequantize_gguf_q4_0(reinterpret_cast<const quant::GgufBlockQ4_0*>(rp), cols / 32u, out);
            break;
        case core::DType::Q4_1:
            quant::dequantize_q4_1(reinterpret_cast<const quant::GgufBlockQ4_1*>(rp), cols / 32u, out);
            break;
        case core::DType::Q5_0:
            quant::dequantize_q5_0(reinterpret_cast<const quant::GgufBlockQ5_0*>(rp), cols / 32u, out);
            break;
        case core::DType::Q5_1:
            quant::dequantize_q5_1(reinterpret_cast<const quant::GgufBlockQ5_1*>(rp), cols / 32u, out);
            break;
        case core::DType::Q2_K:
            quant::dequantize_q2_k(reinterpret_cast<const quant::GgufBlockQ2_K*>(rp), cols / 256u, out);
            break;
        case core::DType::Q3_K:
            quant::dequantize_q3_k(reinterpret_cast<const quant::GgufBlockQ3_K*>(rp), cols / 256u, out);
            break;
        case core::DType::Q4_K:
            quant::dequantize_q4_k(reinterpret_cast<const quant::GgufBlockQ4_K*>(rp), cols / 256u, out);
            break;
        case core::DType::Q5_K:
            quant::dequantize_q5_k(reinterpret_cast<const quant::GgufBlockQ5_K*>(rp), cols / 256u, out);
            break;
        case core::DType::Q6_K:
            quant::dequantize_q6_k(reinterpret_cast<const quant::GgufBlockQ6_K*>(rp), cols / 256u, out);
            break;
        case core::DType::Q8_K:
            quant::dequantize_q8_k(reinterpret_cast<const quant::GgufBlockQ8_K*>(rp), cols / 256u, out);
            break;
        case core::DType::IQ4_NL:
            quant::dequantize_iq4_nl(reinterpret_cast<const quant::GgufBlockIQ4_NL*>(rp), cols / 32u, out);
            break;
        case core::DType::IQ4_XS:
            quant::dequantize_iq4_xs(reinterpret_cast<const quant::GgufBlockIQ4_XS*>(rp), cols / 256u, out);
            break;
        default:
            std::fill(out, out + cols, 0.0f);
            break;
    }
}

ditch_status_t ModelRunner::bind(
    const model::ModelManifest& manifest,
    const uint8_t* data,
    size_t size,
    ModelRunnerConfig cfg,
    std::string& err
) {
    bound_ = false;
    layers_.clear();
    rope_cos_.clear();
    rope_sin_.clear();

    if (!data || size == 0 || cfg.max_context == 0) {
        err = "invalid model buffer or context limit";
        return DITCH_ERR_INVALID_ARG;
    }
    if (manifest.split_count > 1) {
        err = "multi-part (" + std::to_string(manifest.split_count)
            + " shards) GGUF loading is not yet supported by ModelRunner";
        return DITCH_ERR_UNSUPPORTED;
    }
    if (manifest.layer_count == 0 || manifest.embedding_dim == 0) {
        err = "manifest missing layer_count or embedding_dim";
        return DITCH_ERR_PARSE;
    }
    if (manifest.head_count == 0) {
        err = "architecture ('" + manifest.architecture
            + "') has head_count=0 (non-attention/SSM model not yet supported by ModelRunner)";
        return DITCH_ERR_UNSUPPORTED;
    }

    const uint32_t kv_heads = manifest.kv_head_count > 0 ? manifest.kv_head_count : manifest.head_count;
    if (manifest.head_count % kv_heads != 0) {
        err = "incompatible head_count / kv_head_count";
        return DITCH_ERR_PARSE;
    }
    const uint32_t key_dim = manifest.key_length > 0
        ? manifest.key_length
        : (manifest.embedding_dim / manifest.head_count);
    const uint32_t val_dim = manifest.value_length > 0 ? manifest.value_length : key_dim;
    if (key_dim < 2 || (key_dim % 2u) != 0 || val_dim == 0) {
        err = "invalid key_length / value_length (key_dim must be even and >= 2)";
        return DITCH_ERR_PARSE;
    }

    uint32_t rope_dim = manifest.rope_dim > 0 ? manifest.rope_dim : key_dim;
    if (rope_dim > key_dim || (rope_dim % 2u) != 0) {
        rope_dim = key_dim;
    }

    const uint32_t backbone_layers = manifest.layer_count > manifest.nextn_predict_layers
        ? (manifest.layer_count - manifest.nextn_predict_layers)
        : manifest.layer_count;

    std::unordered_map<std::string, const model::TensorInfo*> index;
    index.reserve(manifest.tensors.size());
    for (const auto& t : manifest.tensors) {
        index.emplace(t.name, &t);
    }

    auto make_view = [&](const std::string& name, size_t expect_rank, uint64_t cols, uint64_t rows, uint64_t depth, TensorView& out) -> bool {
        auto it = index.find(name);
        if (it == index.end()) {
            err = "missing required tensor: " + name;
            return false;
        }
        const model::TensorInfo& ti = *it->second;
        if (expect_rank == 1) {
            const bool norm_ok = (ti.dtype == core::DType::F32 || ti.dtype == core::DType::F16 || ti.dtype == core::DType::BF16);
            if (ti.shape.dims.size() != 1 || !norm_ok) {
                err = "expected 1D F32/F16/BF16 tensor: " + name;
                return false;
            }
            if (cols > 0 && static_cast<uint64_t>(ti.shape.dims[0]) != cols) {
                err = "unexpected 1D length for: " + name;
                return false;
            }
        } else {
            if (ti.shape.dims.size() != expect_rank || !is_supported_weight_dtype(ti.dtype)) {
                err = "unsupported " + std::to_string(expect_rank) + "D dtype ("
                    + std::to_string(static_cast<int>(ti.dtype)) + ") for tensor: " + name;
                return false;
            }
            const uint64_t tc = static_cast<uint64_t>(ti.shape.dims[0]);
            const uint64_t tr = static_cast<uint64_t>(ti.shape.dims[1]);
            const uint64_t td = expect_rank == 3 ? static_cast<uint64_t>(ti.shape.dims[2]) : 1u;
            if ((cols > 0 && tc != cols) || (rows > 0 && tr != rows) || (depth > 0 && td != depth)) {
                err = "unexpected shape for: " + name;
                return false;
            }
            const size_t blk = core::dtype_block_size(ti.dtype);
            if (blk == 0 || (tc % blk) != 0) {
                err = "row width not aligned to dtype block size: " + name;
                return false;
            }
        }
        uint64_t start = 0;
        uint64_t end = 0;
        if (!core::checked_add_u64(manifest.tensor_data_offset, ti.offset, start) ||
            !core::checked_add_u64(start, ti.byte_size, end) ||
            end > static_cast<uint64_t>(size)) {
            err = "tensor out of buffer bounds: " + name;
            return false;
        }
        out.ptr = data + static_cast<size_t>(start);
        out.dtype = ti.dtype;
        out.cols = static_cast<uint64_t>(ti.shape.dims[0]);
        out.rows = expect_rank >= 2 ? static_cast<uint64_t>(ti.shape.dims[1]) : 1u;
        out.depth = expect_rank == 3 ? static_cast<uint64_t>(ti.shape.dims[2]) : 1u;
        const size_t blk = core::dtype_block_size(ti.dtype);
        const size_t blk_bytes = core::dtype_block_bytes(ti.dtype);
        out.row_bytes = (out.cols / static_cast<uint64_t>(blk)) * static_cast<uint64_t>(blk_bytes);
        out.expert_bytes = out.rows * out.row_bytes;
        return true;
    };

    const uint64_t dim = manifest.embedding_dim;
    const uint64_t q_dim = static_cast<uint64_t>(manifest.head_count) * key_dim;
    const uint64_t k_dim = static_cast<uint64_t>(kv_heads) * key_dim;
    const uint64_t v_dim = static_cast<uint64_t>(kv_heads) * val_dim;
    const uint64_t attn_out_in = static_cast<uint64_t>(manifest.head_count) * val_dim;

    if (!make_view("token_embd.weight", 2, dim, 0, 1, token_embd_)) {
        return DITCH_ERR_PARSE;
    }
    if (!make_view("output_norm.weight", 1, dim, 1, 1, output_norm_)) {
        return DITCH_ERR_PARSE;
    }
    if (index.find("output.weight") != index.end()) {
        if (!make_view("output.weight", 2, dim, token_embd_.rows, 1, output_)) {
            return DITCH_ERR_PARSE;
        }
    } else {
        output_ = token_embd_;
    }

    layers_.resize(backbone_layers);
    uint32_t max_ffn_dim = 0;
    uint32_t detected_experts = manifest.expert_count;

    for (uint32_t l = 0; l < backbone_layers; ++l) {
        const std::string p = "blk." + std::to_string(l) + ".";
        LayerWeights& lw = layers_[l];
        if (!make_view(p + "attn_norm.weight", 1, dim, 1, 1, lw.attn_norm)) {
            return DITCH_ERR_PARSE;
        }
        if (index.find(p + "attn_q.weight") == index.end()) {
            if (index.find(p + "attn_qkv.weight") != index.end()) {
                err = "fused QKV attention tensor ('" + p + "attn_qkv.weight') is not yet supported by ModelRunner (arch='" + manifest.architecture + "')";
            } else {
                err = "hybrid/SSM attention layer ('" + p + "attn_q.weight' missing) is not yet supported by ModelRunner (arch='" + manifest.architecture + "')";
            }
            return DITCH_ERR_UNSUPPORTED;
        }
        if (!make_view(p + "attn_q.weight", 2, dim, q_dim, 1, lw.attn_q) ||
            !make_view(p + "attn_k.weight", 2, dim, k_dim, 1, lw.attn_k) ||
            !make_view(p + "attn_v.weight", 2, dim, v_dim, 1, lw.attn_v) ||
            !make_view(p + "attn_output.weight", 2, attn_out_in, dim, 1, lw.attn_output)) {
            return DITCH_ERR_PARSE;
        }
        if (index.find(p + "attn_q.bias") != index.end()) {
            if (!make_view(p + "attn_q.bias", 1, q_dim, 1, 1, lw.attn_q_bias)) {
                return DITCH_ERR_PARSE;
            }
            lw.has_q_bias = true;
        }
        if (index.find(p + "attn_k.bias") != index.end()) {
            if (!make_view(p + "attn_k.bias", 1, k_dim, 1, 1, lw.attn_k_bias)) {
                return DITCH_ERR_PARSE;
            }
            lw.has_k_bias = true;
        }
        if (index.find(p + "attn_v.bias") != index.end()) {
            if (!make_view(p + "attn_v.bias", 1, v_dim, 1, 1, lw.attn_v_bias)) {
                return DITCH_ERR_PARSE;
            }
            lw.has_v_bias = true;
        }
        if (index.find(p + "attn_q_norm.weight") != index.end()) {
            if (!make_view(p + "attn_q_norm.weight", 1, key_dim, 1, 1, lw.attn_q_norm)) {
                return DITCH_ERR_PARSE;
            }
            lw.has_q_norm = true;
        }
        if (index.find(p + "attn_k_norm.weight") != index.end()) {
            if (!make_view(p + "attn_k_norm.weight", 1, key_dim, 1, 1, lw.attn_k_norm)) {
                return DITCH_ERR_PARSE;
            }
            lw.has_k_norm = true;
        }
        if (index.find(p + "ffn_norm.weight") != index.end()) {
            if (!make_view(p + "ffn_norm.weight", 1, dim, 1, 1, lw.ffn_norm)) {
                return DITCH_ERR_PARSE;
            }
        } else if (index.find(p + "post_attention_norm.weight") != index.end()) {
            if (!make_view(p + "post_attention_norm.weight", 1, dim, 1, 1, lw.ffn_norm)) {
                return DITCH_ERR_PARSE;
            }
        } else {
            // Parallel-residual architectures (e.g. Cohere2) share attn_norm across FFN.
            lw.ffn_norm = lw.attn_norm;
        }
        if (index.find(p + "post_ffw_norm.weight") != index.end()) {
            if (!make_view(p + "post_ffw_norm.weight", 1, dim, 1, 1, lw.post_ffw_norm)) {
                return DITCH_ERR_PARSE;
            }
            lw.has_post_ffw_norm = true;
        } else if (index.find(p + "post_feedforward_layernorm.weight") != index.end()) {
            if (!make_view(p + "post_feedforward_layernorm.weight", 1, dim, 1, 1, lw.post_ffw_norm)) {
                return DITCH_ERR_PARSE;
            }
            lw.has_post_ffw_norm = true;
        }

        if (index.find(p + "ffn_gate.weight") != index.end()) {
            lw.is_moe = false;
            if (!make_view(p + "ffn_gate.weight", 2, dim, 0, 1, lw.ffn_gate)) {
                return DITCH_ERR_PARSE;
            }
            const uint64_t lffn = lw.ffn_gate.rows;
            if (!make_view(p + "ffn_up.weight", 2, dim, lffn, 1, lw.ffn_up) ||
                !make_view(p + "ffn_down.weight", 2, lffn, dim, 1, lw.ffn_down)) {
                return DITCH_ERR_PARSE;
            }
            lw.ffn_dim = static_cast<uint32_t>(lffn);
            max_ffn_dim = std::max(max_ffn_dim, lw.ffn_dim);
        } else if (index.find(p + "ffn_gate_exps.weight") != index.end()) {
            lw.is_moe = true;
            if (!make_view(p + "ffn_gate_inp.weight", 2, dim, detected_experts, 1, lw.ffn_gate_inp)) {
                return DITCH_ERR_PARSE;
            }
            if (detected_experts == 0) {
                detected_experts = static_cast<uint32_t>(lw.ffn_gate_inp.rows);
            }
            if (!make_view(p + "ffn_gate_exps.weight", 3, dim, 0, detected_experts, lw.ffn_gate_exps)) {
                return DITCH_ERR_PARSE;
            }
            const uint64_t effn = lw.ffn_gate_exps.rows;
            if (!make_view(p + "ffn_up_exps.weight", 3, dim, effn, detected_experts, lw.ffn_up_exps) ||
                !make_view(p + "ffn_down_exps.weight", 3, effn, dim, detected_experts, lw.ffn_down_exps)) {
                return DITCH_ERR_PARSE;
            }
            lw.ffn_dim = static_cast<uint32_t>(effn);
            max_ffn_dim = std::max(max_ffn_dim, lw.ffn_dim);

            if (index.find(p + "ffn_gate_shexp.weight") != index.end()) {
                if (!make_view(p + "ffn_gate_shexp.weight", 2, dim, 0, 1, lw.ffn_gate_shexp)) {
                    return DITCH_ERR_PARSE;
                }
                const uint64_t sdim = lw.ffn_gate_shexp.rows;
                if (!make_view(p + "ffn_up_shexp.weight", 2, dim, sdim, 1, lw.ffn_up_shexp) ||
                    !make_view(p + "ffn_down_shexp.weight", 2, sdim, dim, 1, lw.ffn_down_shexp)) {
                    return DITCH_ERR_PARSE;
                }
                lw.has_shared_exp = true;
                lw.shexp_dim = static_cast<uint32_t>(sdim);
                max_ffn_dim = std::max(max_ffn_dim, lw.shexp_dim);
                if (index.find(p + "ffn_gate_inp_shexp.weight") != index.end()) {
                    if (!make_view(p + "ffn_gate_inp_shexp.weight", 1, dim, 1, 1, lw.ffn_gate_inp_shexp)) {
                        return DITCH_ERR_PARSE;
                    }
                    lw.has_shared_gate_inp = true;
                }
            }
        } else {
            err = "missing supported FFN tensors (ffn_gate or ffn_gate_exps) in layer " + std::to_string(l);
            return DITCH_ERR_UNSUPPORTED;
        }
    }

    if (k_dim > std::numeric_limits<uint32_t>::max() ||
        v_dim > std::numeric_limits<uint32_t>::max() ||
        q_dim > std::numeric_limits<uint32_t>::max() ||
        token_embd_.rows > std::numeric_limits<uint32_t>::max()) {
        err = "tensor dimension exceeds uint32_t limits";
        return DITCH_ERR_PARSE;
    }

    layer_count_ = backbone_layers;
    dim_ = manifest.embedding_dim;
    max_ffn_dim_ = max_ffn_dim;
    head_count_ = manifest.head_count;
    kv_head_count_ = kv_heads;
    key_dim_ = key_dim;
    val_dim_ = val_dim;
    q_dim_ = static_cast<uint32_t>(q_dim);
    k_dim_ = static_cast<uint32_t>(k_dim);
    v_dim_ = static_cast<uint32_t>(v_dim);
    rope_dim_ = rope_dim;
    sliding_window_ = manifest.sliding_window;
    expert_count_ = detected_experts;
    expert_used_count_ = manifest.expert_used_count > 0
        ? std::min(manifest.expert_used_count, std::max(1u, detected_experts))
        : (detected_experts > 0 ? std::min(2u, detected_experts) : 0u);
    vocab_size_ = static_cast<uint32_t>(token_embd_.rows);
    max_context_ = cfg.max_context;
    rms_eps_ = manifest.rms_norm_eps > 0.0f ? manifest.rms_norm_eps : 1e-5f;
    use_geglu_ = cfg.use_geglu || (manifest.family == model::ModelFamily::Gemma4);
    is_gemma_ = (manifest.family == model::ModelFamily::Gemma4) ||
                manifest.architecture.starts_with("gemma");
    embed_scale_ = is_gemma_ ? std::sqrt(static_cast<float>(dim_)) : 1.0f;
    logit_softcap_ = manifest.final_logit_softcap > 0.0f ? manifest.final_logit_softcap : 0.0f;
    interleaved_rope_ = is_interleaved_rope_arch(manifest.architecture);

    const uint32_t worker_count = cfg.max_threads > 0
        ? cfg.max_threads
        : backends::recommended_threads(core::probe_hardware().physical_cores, cfg.power_mode);
    if (worker_count > 1) {
        pool_ = std::make_unique<backends::cpu::ThreadPool>(std::min<uint32_t>(worker_count, 8u));
    } else {
        pool_.reset();
    }

    const float rope_base = manifest.rope_freq_base > 0.0f ? manifest.rope_freq_base : 10000.0f;
    const size_t half = rope_dim_ / 2u;
    rope_cos_.assign(static_cast<size_t>(max_context_) * half, 0.0f);
    rope_sin_.assign(static_cast<size_t>(max_context_) * half, 0.0f);
    backends::cpu_rope_precompute(rope_dim_, max_context_, rope_base, rope_cos_.data(), rope_sin_.data());

    bound_ = true;
    return DITCH_OK;
}

ditch_status_t ModelRunner::eval_prompt(
    const std::vector<int32_t>& tokens,
    KvSession& session,
    std::vector<float>& logits_out,
    RunnerStageTimings* timings,
    const std::atomic<bool>* cancelled,
    size_t* reused_prefix_out
) const {
    if (!bound_) {
        return DITCH_ERR_INVALID_ARG;
    }
    if (tokens.empty() || tokens.size() > static_cast<size_t>(max_context_)) {
        return DITCH_ERR_INVALID_ARG;
    }
    for (int32_t tid : tokens) {
        if (tid < 0 || static_cast<uint32_t>(tid) >= vocab_size_) {
            return DITCH_ERR_INVALID_ARG;
        }
    }

    const uint64_t t_start = core::now_ns();
    RunnerStageTimings local_t{};

    if (session.layers.size() != layer_count_ || session.allocated_mode != session.mode) {
        session.reset();
        session.layers.resize(layer_count_);
    }

    size_t common = 0;
    const size_t limit = std::min(session.tokens.size(), tokens.size());
    while (common < limit && session.tokens[common] == tokens[common]) {
        ++common;
    }
    if (common < session.tokens.size()) {
        session.tokens.resize(common);
        for (auto& layer : session.layers) {
            layer.resize(common);
        }
        session.last_hidden.clear();
    }
    if (reused_prefix_out) {
        *reused_prefix_out = common;
    }

    std::vector<float> x(dim_, 0.0f);
    std::vector<float> xn(dim_, 0.0f);
    std::vector<float> norm_w(std::max(dim_, key_dim_), 1.0f);
    std::vector<float> q(q_dim_, 0.0f);
    std::vector<float> k(k_dim_, 0.0f);
    std::vector<float> v(v_dim_, 0.0f);
    std::vector<float> attn_ctx(static_cast<size_t>(head_count_) * val_dim_, 0.0f);
    std::vector<float> proj(dim_, 0.0f);
    std::vector<float> gate(max_ffn_dim_, 0.0f);
    std::vector<float> up(max_ffn_dim_, 0.0f);
    std::vector<float> act(max_ffn_dim_, 0.0f);
    std::vector<float> exp_out(dim_, 0.0f);
    std::vector<float> router_logits(expert_count_, 0.0f);
    std::vector<float> router_probs(expert_count_, 0.0f);
    std::vector<std::pair<float, uint32_t>> top_exps;
    if (expert_count_ > 0) top_exps.reserve(expert_count_);
    std::vector<float> k_cache(tokens.size() * k_dim_, 0.0f);
    std::vector<float> v_cache(tokens.size() * v_dim_, 0.0f);
    std::vector<float> scores(tokens.size(), 0.0f);
    std::vector<float> probs(tokens.size(), 0.0f);

    const float attn_scale = 1.0f / std::sqrt(static_cast<float>(key_dim_));
    const uint32_t gqa_ratio = head_count_ / kv_head_count_;
    auto apply_rope = [&](float* vec, uint32_t p) noexcept {
        if (interleaved_rope_) {
            backends::cpu_rope_apply_table_interleaved(vec, rope_dim_, p, rope_cos_.data(), rope_sin_.data());
        } else {
            backends::cpu_rope_apply_table(vec, rope_dim_, p, rope_cos_.data(), rope_sin_.data());
        }
    };

    for (size_t pos = common; pos < tokens.size(); ++pos) {
        if (cancelled && cancelled->load(std::memory_order_relaxed)) {
            return DITCH_ERR_CANCELLED;
        }

        const uint64_t t_emb = core::now_ns();
        decode_row(token_embd_, static_cast<uint64_t>(tokens[pos]), x.data());
        if (embed_scale_ != 1.0f) {
            for (uint32_t d = 0; d < dim_; ++d) {
                x[d] *= embed_scale_;
            }
        }
        local_t.embed_ns += core::now_ns() - t_emb;

        const float norm_offset = is_gemma_ ? 1.0f : 0.0f;
        for (uint32_t l = 0; l < layer_count_; ++l) {
            const LayerWeights& lw = layers_[l];

            const uint64_t t_n0 = core::now_ns();
            decode_norm_to_f32(lw.attn_norm.ptr, lw.attn_norm.dtype, dim_, norm_w.data(), norm_offset);
            backends::cpu_rmsnorm(x.data(), norm_w.data(), xn.data(), dim_, rms_eps_);
            local_t.norm_ns += core::now_ns() - t_n0;

            const uint64_t t_attn = core::now_ns();
            matvec(lw.attn_q, xn.data(), q.data());
            matvec(lw.attn_k, xn.data(), k.data());
            matvec(lw.attn_v, xn.data(), v.data());
            if (lw.has_q_bias) add_bias_f32(lw.attn_q_bias.ptr, lw.attn_q_bias.dtype, q_dim_, q.data());
            if (lw.has_k_bias) add_bias_f32(lw.attn_k_bias.ptr, lw.attn_k_bias.dtype, k_dim_, k.data());
            if (lw.has_v_bias) add_bias_f32(lw.attn_v_bias.ptr, lw.attn_v_bias.dtype, v_dim_, v.data());

            if (lw.has_q_norm) {
                decode_norm_to_f32(lw.attn_q_norm.ptr, lw.attn_q_norm.dtype, key_dim_, norm_w.data(), norm_offset);
                for (uint32_t h = 0; h < head_count_; ++h) {
                    float* qh = q.data() + static_cast<size_t>(h) * key_dim_;
                    backends::cpu_rmsnorm(qh, norm_w.data(), qh, key_dim_, rms_eps_);
                }
            }
            if (lw.has_k_norm) {
                decode_norm_to_f32(lw.attn_k_norm.ptr, lw.attn_k_norm.dtype, key_dim_, norm_w.data(), norm_offset);
                for (uint32_t h = 0; h < kv_head_count_; ++h) {
                    float* kh = k.data() + static_cast<size_t>(h) * key_dim_;
                    backends::cpu_rmsnorm(kh, norm_w.data(), kh, key_dim_, rms_eps_);
                }
            }

            for (uint32_t h = 0; h < head_count_; ++h) {
                apply_rope(q.data() + static_cast<size_t>(h) * key_dim_, static_cast<uint32_t>(pos));
            }
            for (uint32_t h = 0; h < kv_head_count_; ++h) {
                apply_rope(k.data() + static_cast<size_t>(h) * key_dim_, static_cast<uint32_t>(pos));
            }

            LayerKvSlot slot;
            if (session.mode == cache::KvQuantMode::F16) {
                cache::kv_pack_f16(k.data(), k_dim_, slot.k_f16);
                cache::kv_pack_f16(v.data(), v_dim_, slot.v_f16);
            } else if (session.mode == cache::KvQuantMode::Q8_0 && (k_dim_ % 32u == 0) && (v_dim_ % 32u == 0)) {
                cache::kv_pack_q8_0(k.data(), k_dim_, slot.k_q8);
                cache::kv_pack_q8_0(v.data(), v_dim_, slot.v_q8);
            } else {
                slot.k_f32.assign(k.data(), k.data() + k_dim_);
                slot.v_f32.assign(v.data(), v.data() + v_dim_);
            }
            session.layers[l].push_back(std::move(slot));

            const size_t seq_len = pos + 1;
            const size_t win_start = (sliding_window_ > 0 && seq_len > sliding_window_)
                ? (seq_len - sliding_window_)
                : 0;
            const size_t att_len = seq_len - win_start;
            std::fill(attn_ctx.begin(), attn_ctx.end(), 0.0f);

            for (size_t t = win_start; t < seq_len; ++t) {
                const LayerKvSlot& s = session.layers[l][t];
                float* kt = k_cache.data() + (t - win_start) * k_dim_;
                float* vt = v_cache.data() + (t - win_start) * v_dim_;
                if (session.mode == cache::KvQuantMode::F16) {
                    cache::kv_unpack_f16(s.k_f16.data(), k_dim_, kt);
                    cache::kv_unpack_f16(s.v_f16.data(), v_dim_, vt);
                } else if (session.mode == cache::KvQuantMode::Q8_0 && !s.k_q8.empty()) {
                    cache::kv_unpack_q8_0(s.k_q8.data(), s.k_q8.size(), k_dim_, kt);
                    cache::kv_unpack_q8_0(s.v_q8.data(), s.v_q8.size(), v_dim_, vt);
                } else {
                    std::memcpy(kt, s.k_f32.data(), k_dim_ * sizeof(float));
                    std::memcpy(vt, s.v_f32.data(), v_dim_ * sizeof(float));
                }
            }
            for (uint32_t h = 0; h < head_count_; ++h) {
                const uint32_t kvh = h / gqa_ratio;
                const float* qh = q.data() + static_cast<size_t>(h) * key_dim_;
                for (size_t t = 0; t < att_len; ++t) {
                    const float* kh = k_cache.data() + t * k_dim_ + static_cast<size_t>(kvh) * key_dim_;
                    scores[t] = backends::cpu_dot_f32_dispatch(qh, kh, key_dim_) * attn_scale;
                }
                backends::cpu_softmax_f32(scores.data(), probs.data(), att_len);
                float* ch = attn_ctx.data() + static_cast<size_t>(h) * val_dim_;
                for (size_t t = 0; t < att_len; ++t) {
                    const float* vh = v_cache.data() + t * v_dim_ + static_cast<size_t>(kvh) * val_dim_;
                    const float pr = probs[t];
                    for (uint32_t d = 0; d < val_dim_; ++d) {
                        ch[d] += pr * vh[d];
                    }
                }
            }

            matvec(lw.attn_output, attn_ctx.data(), proj.data());
            for (uint32_t d = 0; d < dim_; ++d) {
                x[d] += proj[d];
            }
            local_t.attn_ns += core::now_ns() - t_attn;

            const uint64_t t_n1 = core::now_ns();
            decode_norm_to_f32(lw.ffn_norm.ptr, lw.ffn_norm.dtype, dim_, norm_w.data(), norm_offset);
            backends::cpu_rmsnorm(x.data(), norm_w.data(), xn.data(), dim_, rms_eps_);
            local_t.norm_ns += core::now_ns() - t_n1;

            const uint64_t t_ffn = core::now_ns();
            if (!lw.is_moe) {
                matvec(lw.ffn_gate, xn.data(), gate.data());
                matvec(lw.ffn_up, xn.data(), up.data());
                if (use_geglu_) {
                    backends::cpu_geglu(gate.data(), up.data(), act.data(), lw.ffn_dim);
                } else {
                    backends::cpu_swiglu(gate.data(), up.data(), act.data(), lw.ffn_dim);
                }
                matvec(lw.ffn_down, act.data(), proj.data());
                if (lw.has_post_ffw_norm) {
                    decode_norm_to_f32(lw.post_ffw_norm.ptr, lw.post_ffw_norm.dtype, dim_, norm_w.data(), norm_offset);
                    backends::cpu_rmsnorm(proj.data(), norm_w.data(), proj.data(), dim_, rms_eps_);
                }
                for (uint32_t d = 0; d < dim_; ++d) {
                    x[d] += proj[d];
                }
            } else {
                matvec(lw.ffn_gate_inp, xn.data(), router_logits.data());
                backends::cpu_softmax_f32(router_logits.data(), router_probs.data(), expert_count_);
                top_exps.clear();
                for (uint32_t e = 0; e < expert_count_; ++e) {
                    top_exps.emplace_back(router_probs[e], e);
                }
                std::partial_sort(
                    top_exps.begin(),
                    top_exps.begin() + expert_used_count_,
                    top_exps.end(),
                    [](const auto& a, const auto& b) { return a.first > b.first; }
                );
                float w_sum = 0.0f;
                for (uint32_t i = 0; i < expert_used_count_; ++i) w_sum += top_exps[i].first;
                const float inv_w = w_sum > 0.0f ? (1.0f / w_sum) : 1.0f;

                std::fill(proj.begin(), proj.end(), 0.0f);
                for (uint32_t i = 0; i < expert_used_count_; ++i) {
                    const uint32_t e = top_exps[i].second;
                    const float wt = top_exps[i].first * inv_w;
                    matvec(lw.ffn_gate_exps.slice_expert(e), xn.data(), gate.data());
                    matvec(lw.ffn_up_exps.slice_expert(e), xn.data(), up.data());
                    if (use_geglu_) {
                        backends::cpu_geglu(gate.data(), up.data(), act.data(), lw.ffn_dim);
                    } else {
                        backends::cpu_swiglu(gate.data(), up.data(), act.data(), lw.ffn_dim);
                    }
                    matvec(lw.ffn_down_exps.slice_expert(e), act.data(), exp_out.data());
                    for (uint32_t d = 0; d < dim_; ++d) {
                        proj[d] += wt * exp_out[d];
                    }
                }
                if (lw.has_shared_exp) {
                    float sh_scale = 1.0f;
                    if (lw.has_shared_gate_inp) {
                        const float g = dot_row(lw.ffn_gate_inp_shexp, 0, xn.data());
                        sh_scale = 1.0f / (1.0f + std::exp(-g));
                    }
                    matvec(lw.ffn_gate_shexp, xn.data(), gate.data());
                    matvec(lw.ffn_up_shexp, xn.data(), up.data());
                    if (use_geglu_) {
                        backends::cpu_geglu(gate.data(), up.data(), act.data(), lw.shexp_dim);
                    } else {
                        backends::cpu_swiglu(gate.data(), up.data(), act.data(), lw.shexp_dim);
                    }
                    matvec(lw.ffn_down_shexp, act.data(), exp_out.data());
                    for (uint32_t d = 0; d < dim_; ++d) {
                        proj[d] += sh_scale * exp_out[d];
                    }
                }
                if (lw.has_post_ffw_norm) {
                    decode_norm_to_f32(lw.post_ffw_norm.ptr, lw.post_ffw_norm.dtype, dim_, norm_w.data(), norm_offset);
                    backends::cpu_rmsnorm(proj.data(), norm_w.data(), proj.data(), dim_, rms_eps_);
                }
                for (uint32_t d = 0; d < dim_; ++d) {
                    x[d] += proj[d];
                }
            }
            local_t.ffn_ns += core::now_ns() - t_ffn;
        }

        session.tokens.push_back(tokens[pos]);
        session.last_hidden = x;
    }

    if (cancelled && cancelled->load(std::memory_order_relaxed)) {
        return DITCH_ERR_CANCELLED;
    }

    const uint64_t t_lm = core::now_ns();
    const float out_norm_offset = is_gemma_ ? 1.0f : 0.0f;
    decode_norm_to_f32(output_norm_.ptr, output_norm_.dtype, dim_, norm_w.data(), out_norm_offset);
    backends::cpu_rmsnorm(
        session.last_hidden.data(),
        norm_w.data(),
        xn.data(),
        dim_,
        rms_eps_
    );
    logits_out.resize(vocab_size_);
    matvec(output_, xn.data(), logits_out.data());
    if (logit_softcap_ > 0.0f) {
        const float cap = logit_softcap_;
        const float inv_cap = 1.0f / cap;
        for (float& lv : logits_out) {
            lv = cap * std::tanh(lv * inv_cap);
        }
    }
    local_t.lm_head_ns += core::now_ns() - t_lm;
    local_t.total_ns = core::now_ns() - t_start;

    if (timings) {
        *timings = local_t;
    }
    return DITCH_OK;
}

} // namespace ditch::runtime
