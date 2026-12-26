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

void decode_norm_to_f32(const uint8_t* ptr, core::DType dtype, size_t n, float* dst) noexcept {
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
    }
}

void pack_kv(const float* k, const float* v, size_t n, cache::KvQuantMode mode, LayerKvSlot& slot) {
    if (mode == cache::KvQuantMode::F16) {
        cache::kv_pack_f16(k, n, slot.k_f16);
        cache::kv_pack_f16(v, n, slot.v_f16);
    } else if (mode == cache::KvQuantMode::Q8_0) {
        cache::kv_pack_q8_0(k, n, slot.k_q8);
        cache::kv_pack_q8_0(v, n, slot.v_q8);
    } else {
        slot.k_f32.assign(k, k + n);
        slot.v_f32.assign(v, v + n);
    }
}

void unpack_kv(const LayerKvSlot& slot, size_t n, cache::KvQuantMode mode, float* k, float* v) noexcept {
    if (mode == cache::KvQuantMode::F16) {
        cache::kv_unpack_f16(slot.k_f16.data(), n, k);
        cache::kv_unpack_f16(slot.v_f16.data(), n, v);
    } else if (mode == cache::KvQuantMode::Q8_0) {
        cache::kv_unpack_q8_0(slot.k_q8.data(), slot.k_q8.size(), n, k);
        cache::kv_unpack_q8_0(slot.v_q8.data(), slot.v_q8.size(), n, v);
    } else {
        std::memcpy(k, slot.k_f32.data(), n * sizeof(float));
        std::memcpy(v, slot.v_f32.data(), n * sizeof(float));
    }
}

} // namespace

bool ModelRunner::is_supported_weight_dtype(core::DType dtype) noexcept {
    switch (dtype) {
        case core::DType::F32:
        case core::DType::F16:
        case core::DType::BF16:
        case core::DType::Q8_0:
        case core::DType::Q4_0:
        case core::DType::Q4_K:
        case core::DType::Q6_K:
        case core::DType::Q8_K:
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
        case core::DType::Q8_0:
            return backends::cpu_dot_gguf_q8_0_f32_dispatch(
                reinterpret_cast<const quant::GgufBlockQ8_0*>(rp), x, cols / 32u);
        case core::DType::Q4_0:
            return backends::cpu_dot_gguf_q4_0_f32_dispatch(
                reinterpret_cast<const quant::GgufBlockQ4_0*>(rp), x, cols / 32u);
        case core::DType::Q4_K:
            return backends::cpu_dot_q4_k_f32_dispatch(
                reinterpret_cast<const quant::GgufBlockQ4_K*>(rp), x, cols / 256u);
        case core::DType::Q6_K:
            return backends::cpu_dot_q6_k_f32_dispatch(
                reinterpret_cast<const quant::GgufBlockQ6_K*>(rp), x, cols / 256u);
        case core::DType::Q8_K:
            return backends::cpu_dot_q8_k_f32_dispatch(
                reinterpret_cast<const quant::GgufBlockQ8_K*>(rp), x, cols / 256u);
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
        case core::DType::Q8_0:
            quant::dequantize_gguf_q8_0(reinterpret_cast<const quant::GgufBlockQ8_0*>(rp), cols / 32u, out);
            break;
        case core::DType::Q4_0:
            quant::dequantize_gguf_q4_0(reinterpret_cast<const quant::GgufBlockQ4_0*>(rp), cols / 32u, out);
            break;
        case core::DType::Q4_K:
            quant::dequantize_q4_k(reinterpret_cast<const quant::GgufBlockQ4_K*>(rp), cols / 256u, out);
            break;
        case core::DType::Q6_K:
            quant::dequantize_q6_k(reinterpret_cast<const quant::GgufBlockQ6_K*>(rp), cols / 256u, out);
            break;
        case core::DType::Q8_K:
            quant::dequantize_q8_k(reinterpret_cast<const quant::GgufBlockQ8_K*>(rp), cols / 256u, out);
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
    if (manifest.expert_count > 1) {
        err = "MoE architecture ('" + manifest.architecture + "') with "
            + std::to_string(manifest.expert_count) + " experts is not yet supported by dense ModelRunner";
        return DITCH_ERR_UNSUPPORTED;
    }
    if (manifest.layer_count == 0 || manifest.embedding_dim == 0) {
        err = "manifest missing layer_count or embedding_dim";
        return DITCH_ERR_PARSE;
    }
    if (manifest.head_count == 0) {
        err = "architecture ('" + manifest.architecture
            + "') has head_count=0 (non-attention/SSM/looped model not yet supported by dense ModelRunner)";
        return DITCH_ERR_UNSUPPORTED;
    }

    const uint32_t kv_heads = manifest.kv_head_count > 0 ? manifest.kv_head_count : manifest.head_count;
    if (manifest.embedding_dim % manifest.head_count != 0 || manifest.head_count % kv_heads != 0) {
        err = "incompatible embedding_dim / head_count / kv_head_count";
        return DITCH_ERR_PARSE;
    }
    const uint32_t head_dim = manifest.embedding_dim / manifest.head_count;
    if (head_dim < 2 || (head_dim % 2u) != 0) {
        err = "head_dim must be even and >= 2";
        return DITCH_ERR_PARSE;
    }

    std::unordered_map<std::string, const model::TensorInfo*> index;
    index.reserve(manifest.tensors.size());
    for (const auto& t : manifest.tensors) {
        index.emplace(t.name, &t);
    }

    auto make_view = [&](const std::string& name, bool expect_1d, uint64_t cols, uint64_t rows, TensorView& out) -> bool {
        auto it = index.find(name);
        if (it == index.end()) {
            err = "missing required tensor: " + name;
            return false;
        }
        const model::TensorInfo& ti = *it->second;
        if (expect_1d) {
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
            if (ti.shape.dims.size() != 2 || !is_supported_weight_dtype(ti.dtype)) {
                err = "unsupported 2D dtype (" + std::to_string(static_cast<int>(ti.dtype)) + ") for tensor: " + name;
                return false;
            }
            const uint64_t tc = static_cast<uint64_t>(ti.shape.dims[0]);
            const uint64_t tr = static_cast<uint64_t>(ti.shape.dims[1]);
            if ((cols > 0 && tc != cols) || (rows > 0 && tr != rows)) {
                err = "unexpected 2D shape for: " + name;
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
        out.rows = expect_1d ? 1u : static_cast<uint64_t>(ti.shape.dims[1]);
        const size_t blk = core::dtype_block_size(ti.dtype);
        const size_t blk_bytes = core::dtype_block_bytes(ti.dtype);
        out.row_bytes = (out.cols / static_cast<uint64_t>(blk)) * static_cast<uint64_t>(blk_bytes);
        return true;
    };

    const uint64_t dim = manifest.embedding_dim;
    const uint64_t kv_dim = static_cast<uint64_t>(kv_heads) * head_dim;

    if (!make_view("token_embd.weight", false, dim, 0, token_embd_)) {
        return DITCH_ERR_PARSE;
    }
    if (!make_view("output_norm.weight", true, dim, 1, output_norm_)) {
        return DITCH_ERR_PARSE;
    }
    if (index.find("output.weight") != index.end()) {
        if (!make_view("output.weight", false, dim, token_embd_.rows, output_)) {
            return DITCH_ERR_PARSE;
        }
    } else {
        output_ = token_embd_;
    }

    layers_.resize(manifest.layer_count);
    uint64_t ffn_dim = 0;
    for (uint32_t l = 0; l < manifest.layer_count; ++l) {
        const std::string p = "blk." + std::to_string(l) + ".";
        LayerWeights& lw = layers_[l];
        if (!make_view(p + "attn_norm.weight", true, dim, 1, lw.attn_norm) ||
            !make_view(p + "attn_q.weight", false, dim, dim, lw.attn_q) ||
            !make_view(p + "attn_k.weight", false, dim, kv_dim, lw.attn_k) ||
            !make_view(p + "attn_v.weight", false, dim, kv_dim, lw.attn_v) ||
            !make_view(p + "attn_output.weight", false, dim, dim, lw.attn_output) ||
            !make_view(p + "ffn_norm.weight", true, dim, 1, lw.ffn_norm) ||
            !make_view(p + "ffn_gate.weight", false, dim, ffn_dim, lw.ffn_gate)) {
            return DITCH_ERR_PARSE;
        }
        if (l == 0) {
            ffn_dim = lw.ffn_gate.rows;
        }
        if (!make_view(p + "ffn_up.weight", false, dim, ffn_dim, lw.ffn_up) ||
            !make_view(p + "ffn_down.weight", false, ffn_dim, dim, lw.ffn_down)) {
            return DITCH_ERR_PARSE;
        }
    }

    if (ffn_dim > std::numeric_limits<uint32_t>::max() ||
        kv_dim > std::numeric_limits<uint32_t>::max() ||
        token_embd_.rows > std::numeric_limits<uint32_t>::max()) {
        err = "tensor dimension exceeds uint32_t limits";
        return DITCH_ERR_PARSE;
    }

    layer_count_ = manifest.layer_count;
    dim_ = manifest.embedding_dim;
    ffn_dim_ = static_cast<uint32_t>(ffn_dim);
    head_count_ = manifest.head_count;
    kv_head_count_ = kv_heads;
    head_dim_ = head_dim;
    kv_dim_ = static_cast<uint32_t>(kv_dim);
    vocab_size_ = static_cast<uint32_t>(token_embd_.rows);
    max_context_ = cfg.max_context;
    rms_eps_ = manifest.rms_norm_eps > 0.0f ? manifest.rms_norm_eps : 1e-5f;
    use_geglu_ = cfg.use_geglu || (manifest.family == model::ModelFamily::Gemma4);
    interleaved_rope_ = is_interleaved_rope_arch(manifest.architecture);

    const uint32_t worker_count = backends::recommended_threads(
        core::probe_hardware().physical_cores,
        DITCH_POWER_BALANCED
    );
    if (worker_count > 1) {
        pool_ = std::make_unique<backends::cpu::ThreadPool>(std::min<uint32_t>(worker_count, 8u));
    } else {
        pool_.reset();
    }

    const float rope_base = manifest.rope_freq_base > 0.0f ? manifest.rope_freq_base : 10000.0f;
    const size_t half = head_dim_ / 2u;
    rope_cos_.assign(static_cast<size_t>(max_context_) * half, 0.0f);
    rope_sin_.assign(static_cast<size_t>(max_context_) * half, 0.0f);
    backends::cpu_rope_precompute(head_dim_, max_context_, rope_base, rope_cos_.data(), rope_sin_.data());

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
    std::vector<float> norm_w(dim_, 1.0f);
    std::vector<float> q(dim_, 0.0f);
    std::vector<float> k(kv_dim_, 0.0f);
    std::vector<float> v(kv_dim_, 0.0f);
    std::vector<float> attn_ctx(dim_, 0.0f);
    std::vector<float> proj(dim_, 0.0f);
    std::vector<float> gate(ffn_dim_, 0.0f);
    std::vector<float> up(ffn_dim_, 0.0f);
    std::vector<float> act(ffn_dim_, 0.0f);
    std::vector<float> k_cache(tokens.size() * kv_dim_, 0.0f);
    std::vector<float> v_cache(tokens.size() * kv_dim_, 0.0f);
    std::vector<float> scores(tokens.size(), 0.0f);
    std::vector<float> probs(tokens.size(), 0.0f);

    const float attn_scale = 1.0f / std::sqrt(static_cast<float>(head_dim_));
    const uint32_t gqa_ratio = head_count_ / kv_head_count_;
    auto apply_rope = [&](float* vec, uint32_t p) noexcept {
        if (interleaved_rope_) {
            backends::cpu_rope_apply_table_interleaved(vec, head_dim_, p, rope_cos_.data(), rope_sin_.data());
        } else {
            backends::cpu_rope_apply_table(vec, head_dim_, p, rope_cos_.data(), rope_sin_.data());
        }
    };

    for (size_t pos = common; pos < tokens.size(); ++pos) {
        if (cancelled && cancelled->load(std::memory_order_relaxed)) {
            return DITCH_ERR_CANCELLED;
        }

        const uint64_t t_emb = core::now_ns();
        decode_row(token_embd_, static_cast<uint64_t>(tokens[pos]), x.data());
        local_t.embed_ns += core::now_ns() - t_emb;

        for (uint32_t l = 0; l < layer_count_; ++l) {
            const LayerWeights& lw = layers_[l];

            const uint64_t t_n0 = core::now_ns();
            decode_norm_to_f32(lw.attn_norm.ptr, lw.attn_norm.dtype, dim_, norm_w.data());
            backends::cpu_rmsnorm(x.data(), norm_w.data(), xn.data(), dim_, rms_eps_);
            local_t.norm_ns += core::now_ns() - t_n0;

            const uint64_t t_attn = core::now_ns();
            matvec(lw.attn_q, xn.data(), q.data());
            matvec(lw.attn_k, xn.data(), k.data());
            matvec(lw.attn_v, xn.data(), v.data());

            for (uint32_t h = 0; h < head_count_; ++h) {
                apply_rope(q.data() + static_cast<size_t>(h) * head_dim_, static_cast<uint32_t>(pos));
            }
            for (uint32_t h = 0; h < kv_head_count_; ++h) {
                apply_rope(k.data() + static_cast<size_t>(h) * head_dim_, static_cast<uint32_t>(pos));
            }

            LayerKvSlot slot;
            pack_kv(k.data(), v.data(), kv_dim_, session.mode, slot);
            session.layers[l].push_back(std::move(slot));

            const size_t seq_len = pos + 1;
            std::fill(attn_ctx.begin(), attn_ctx.end(), 0.0f);

            for (size_t t = 0; t < seq_len; ++t) {
                unpack_kv(
                    session.layers[l][t],
                    kv_dim_,
                    session.mode,
                    k_cache.data() + t * kv_dim_,
                    v_cache.data() + t * kv_dim_
                );
            }
            for (uint32_t h = 0; h < head_count_; ++h) {
                const uint32_t kvh = h / gqa_ratio;
                const float* qh = q.data() + static_cast<size_t>(h) * head_dim_;
                for (size_t t = 0; t < seq_len; ++t) {
                    const float* kh = k_cache.data() + t * kv_dim_ + static_cast<size_t>(kvh) * head_dim_;
                    scores[t] = backends::cpu_dot_f32_dispatch(qh, kh, head_dim_) * attn_scale;
                }
                backends::cpu_softmax_f32(scores.data(), probs.data(), seq_len);
                float* ch = attn_ctx.data() + static_cast<size_t>(h) * head_dim_;
                for (size_t t = 0; t < seq_len; ++t) {
                    const float* vh = v_cache.data() + t * kv_dim_ + static_cast<size_t>(kvh) * head_dim_;
                    const float p = probs[t];
                    for (uint32_t d = 0; d < head_dim_; ++d) {
                        ch[d] += p * vh[d];
                    }
                }
            }

            matvec(lw.attn_output, attn_ctx.data(), proj.data());
            for (uint32_t d = 0; d < dim_; ++d) {
                x[d] += proj[d];
            }
            local_t.attn_ns += core::now_ns() - t_attn;

            const uint64_t t_n1 = core::now_ns();
            decode_norm_to_f32(lw.ffn_norm.ptr, lw.ffn_norm.dtype, dim_, norm_w.data());
            backends::cpu_rmsnorm(x.data(), norm_w.data(), xn.data(), dim_, rms_eps_);
            local_t.norm_ns += core::now_ns() - t_n1;

            const uint64_t t_ffn = core::now_ns();
            matvec(lw.ffn_gate, xn.data(), gate.data());
            matvec(lw.ffn_up, xn.data(), up.data());
            if (use_geglu_) {
                backends::cpu_geglu(gate.data(), up.data(), act.data(), ffn_dim_);
            } else {
                backends::cpu_swiglu(gate.data(), up.data(), act.data(), ffn_dim_);
            }
            matvec(lw.ffn_down, act.data(), proj.data());
            for (uint32_t d = 0; d < dim_; ++d) {
                x[d] += proj[d];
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
    decode_norm_to_f32(output_norm_.ptr, output_norm_.dtype, dim_, norm_w.data());
    backends::cpu_rmsnorm(
        session.last_hidden.data(),
        norm_w.data(),
        xn.data(),
        dim_,
        rms_eps_
    );
    logits_out.resize(vocab_size_);
    matvec(output_, xn.data(), logits_out.data());
    local_t.lm_head_ns += core::now_ns() - t_lm;
    local_t.total_ns = core::now_ns() - t_start;

    if (timings) {
        *timings = local_t;
    }
    return DITCH_OK;
}

} // namespace ditch::runtime
