#include "model/gguf_loader.hpp"
#include <algorithm>
#include <cctype>
#include <cstring>
#include <limits>

namespace ditch::model {

namespace {

constexpr uint32_t kGgufMagic = 0x46554747u; /* "GGUF" little-endian */
constexpr size_t kMaxStringLen = 16u * 1024u * 1024u;
constexpr uint64_t kMaxTensors = 65536u;
constexpr uint64_t kMaxKvEntries = 65536u;
constexpr uint32_t kMaxDims = 8u;

std::string to_lower_ascii(const std::string& s) {
    std::string out = s;
    std::transform(out.begin(), out.end(), out.begin(), [](unsigned char c) {
        return static_cast<char>(std::tolower(c));
    });
    return out;
}

struct Reader {
    const uint8_t* data;
    size_t size;
    size_t pos = 0;

    bool read_bytes(void* dst, size_t n) noexcept {
        if (n > size - pos) return false;
        std::memcpy(dst, data + pos, n);
        pos += n;
        return true;
    }

    template <typename T>
    bool read_pod(T& out) noexcept {
        return read_bytes(&out, sizeof(T));
    }

    bool read_string(std::string& out) {
        uint64_t len = 0;
        if (!read_pod(len) || len > kMaxStringLen || len > size - pos) {
            return false;
        }
        out.assign(reinterpret_cast<const char*>(data + pos), static_cast<size_t>(len));
        pos += static_cast<size_t>(len);
        return true;
    }

    bool skip(uint64_t n) noexcept {
        if (n > size - pos) return false;
        pos += static_cast<size_t>(n);
        return true;
    }
};

bool map_ggml_type(uint32_t raw, core::DType& out) noexcept {
    switch (raw) {
        case 0: out = core::DType::F32; return true;
        case 1: out = core::DType::F16; return true;
        case 2: out = core::DType::Q4_0; return true;
        case 3: out = core::DType::Q4_1; return true;
        case 6: out = core::DType::Q5_0; return true;
        case 7: out = core::DType::Q5_1; return true;
        case 8: out = core::DType::Q8_0; return true;
        case 10: out = core::DType::Q2_K; return true;
        case 11: out = core::DType::Q3_K; return true;
        case 12: out = core::DType::Q4_K; return true;
        case 13: out = core::DType::Q5_K; return true;
        case 14: out = core::DType::Q6_K; return true;
        case 15: out = core::DType::Q8_K; return true;
        case 16: out = core::DType::IQ2_XXS; return true;
        case 17: out = core::DType::IQ2_XS; return true;
        case 18: out = core::DType::IQ3_XXS; return true;
        case 19: out = core::DType::IQ1_S; return true;
        case 20: out = core::DType::IQ4_NL; return true;
        case 21: out = core::DType::IQ3_S; return true;
        case 22: out = core::DType::IQ2_S; return true;
        case 23: out = core::DType::IQ4_XS; return true;
        case 24: out = core::DType::I8; return true;
        case 29: out = core::DType::IQ1_M; return true;
        case 30: out = core::DType::BF16; return true;
        default: return false;
    }
}

struct KvCapture {
    std::string* str = nullptr;
    uint16_t* u16 = nullptr;
    uint32_t* u32 = nullptr;
    int32_t* i32 = nullptr;
    float* f32 = nullptr;
    uint64_t* u64 = nullptr;
    uint64_t* array_count = nullptr;
    std::vector<std::string>* str_array = nullptr;
    std::vector<float>* f32_array = nullptr;
    std::vector<uint32_t>* u32_array = nullptr;
};

bool skip_kv_value(Reader& r, uint32_t vtype, KvCapture* cap) {
    switch (vtype) {
        case 0: case 1: case 7: return r.skip(1); /* u8/i8/bool */
        case 2: {                                 /* u16 */
            uint16_t v = 0;
            if (!r.read_pod(v)) return false;
            if (cap && cap->u16) *cap->u16 = v;
            return true;
        }
        case 3: return r.skip(2);                 /* i16 */
        case 4: {                                 /* u32 */
            uint32_t v = 0;
            if (!r.read_pod(v)) return false;
            if (cap && cap->u32) *cap->u32 = v;
            return true;
        }
        case 5: {                                 /* i32 */
            int32_t v = 0;
            if (!r.read_pod(v)) return false;
            if (cap && cap->i32) *cap->i32 = v;
            return true;
        }
        case 6: {                                 /* f32 */
            float v = 0.0f;
            if (!r.read_pod(v)) return false;
            if (cap && cap->f32) *cap->f32 = v;
            return true;
        }
        case 8: {                                 /* string */
            std::string s;
            if (!r.read_string(s)) return false;
            if (cap && cap->str) *cap->str = std::move(s);
            return true;
        }
        case 9: {                                 /* array */
            uint32_t elem_type = 0;
            uint64_t count = 0;
            if (!r.read_pod(elem_type) || !r.read_pod(count) || count > 1000000u) return false;
            if (cap && cap->array_count) *cap->array_count = count;
            if (cap && cap->str_array && elem_type == 8) {
                cap->str_array->clear();
                cap->str_array->reserve(static_cast<size_t>(count));
                for (uint64_t i = 0; i < count; ++i) {
                    std::string s;
                    if (!r.read_string(s)) return false;
                    cap->str_array->push_back(std::move(s));
                }
                return true;
            }
            if (cap && cap->f32_array && elem_type == 6) {
                cap->f32_array->clear();
                cap->f32_array->reserve(static_cast<size_t>(count));
                for (uint64_t i = 0; i < count; ++i) {
                    float v = 0.0f;
                    if (!r.read_pod(v)) return false;
                    cap->f32_array->push_back(v);
                }
                return true;
            }
            if (cap && cap->u32_array && (elem_type == 4 || elem_type == 5)) {
                cap->u32_array->clear();
                cap->u32_array->reserve(static_cast<size_t>(count));
                for (uint64_t i = 0; i < count; ++i) {
                    if (elem_type == 4) {
                        uint32_t v = 0;
                        if (!r.read_pod(v)) return false;
                        cap->u32_array->push_back(v);
                    } else {
                        int32_t v = 0;
                        if (!r.read_pod(v)) return false;
                        cap->u32_array->push_back(v > 0 ? static_cast<uint32_t>(v) : 0u);
                    }
                }
                return true;
            }
            for (uint64_t i = 0; i < count; ++i) {
                if (!skip_kv_value(r, elem_type, nullptr)) return false;
            }
            return true;
        }
        case 10: {                                /* u64 */
            uint64_t v = 0;
            if (!r.read_pod(v)) return false;
            if (cap && cap->u64) *cap->u64 = v;
            return true;
        }
        case 11: case 12: return r.skip(8);       /* i64/f64 */
        default: return false;
    }
}

} // namespace

ModelFamily classify_model_family(const std::string& arch, const std::string& model_name) noexcept {
    std::string a = to_lower_ascii(arch);
    std::string n = to_lower_ascii(model_name);
    auto has = [&](const char* needle) {
        return a.find(needle) != std::string::npos || n.find(needle) != std::string::npos;
    };
    if (has("dory") || has("nemotron_dory")) return ModelFamily::Dory2;
    if (has("qwen4")) return ModelFamily::Qwen4;
    if (has("qwen3")) return ModelFamily::Qwen3;
    if (has("gemma4")) return ModelFamily::Gemma4;
    if (has("mellum")) return ModelFamily::Mellum;
    if (has("mamba")) return ModelFamily::Mamba;
    if (has("ornith")) return ModelFamily::Ornith;
    if (has("inkling2") || has("inkling")) return ModelFamily::Inkling2;
    return ModelFamily::Dense;
}

ditch_status_t parse_gguf_bytes(
    const uint8_t* data,
    size_t size,
    ModelManifest& out,
    std::string& err,
    bool load_tokenizer_arrays
) {
    out = ModelManifest{};
    err.clear();
    if (!data || size < 24) {
        err = "buffer too small for GGUF header";
        return DITCH_ERR_PARSE;
    }

    Reader r{data, size, 0};
    uint32_t magic = 0;
    uint32_t version = 0;
    uint64_t tensor_count = 0;
    uint64_t kv_count = 0;
    if (!r.read_pod(magic) || !r.read_pod(version) || !r.read_pod(tensor_count) || !r.read_pod(kv_count)) {
        err = "truncated GGUF header";
        return DITCH_ERR_PARSE;
    }
    if (magic != kGgufMagic) {
        err = "invalid GGUF magic";
        return DITCH_ERR_PARSE;
    }
    if (version < 2 || version > 3) {
        err = "unsupported GGUF version";
        return DITCH_ERR_UNSUPPORTED;
    }
    if (tensor_count > kMaxTensors || kv_count > kMaxKvEntries) {
        err = "GGUF header counts exceed safety limits";
        return DITCH_ERR_PARSE;
    }
    out.gguf_version = version;

    for (uint64_t i = 0; i < kv_count; ++i) {
        std::string key;
        uint32_t vtype = 0;
        if (!r.read_string(key) || !r.read_pod(vtype)) {
            err = "truncated GGUF metadata entry";
            return DITCH_ERR_PARSE;
        }
        std::string sval;
        uint16_t u16val = 0;
        uint32_t uval = 0;
        int32_t ival = 0;
        float fval = 0.0f;
        uint64_t u64val = 0;
        uint64_t arr_count = 0;
        std::vector<uint32_t> u32_arr;
        KvCapture cap{};
        if (vtype == 8) cap.str = &sval;
        else if (vtype == 2) cap.u16 = &u16val;
        else if (vtype == 4) cap.u32 = &uval;
        else if (vtype == 5) cap.i32 = &ival;
        else if (vtype == 6) cap.f32 = &fval;
        else if (vtype == 10) cap.u64 = &u64val;
        else if (vtype == 9) {
            cap.array_count = &arr_count;
            if (key.ends_with(".attention.head_count") || key.ends_with(".attention.head_count_kv")) {
                cap.u32_array = &u32_arr;
            }
            if (load_tokenizer_arrays) {
                if (key == "tokenizer.ggml.tokens") cap.str_array = &out.tokenizer_tokens;
                else if (key == "tokenizer.ggml.merges") cap.str_array = &out.tokenizer_merges;
                else if (key == "tokenizer.ggml.scores") cap.f32_array = &out.tokenizer_scores;
            }
        }

        if (!skip_kv_value(r, vtype, &cap)) {
            err = "invalid GGUF metadata value for key: " + key;
            return DITCH_ERR_PARSE;
        }
        if (vtype == 2) {
            if (key == "split.no") out.split_no = u16val;
            else if (key == "split.count") out.split_count = u16val;
        } else if (vtype == 8) {
            out.metadata[key] = sval;
            if (key == "general.architecture") {
                out.architecture = sval;
            } else if (key == "general.name") {
                out.model_name = sval;
            } else if (key == "tokenizer.ggml.model") {
                out.tokenizer_model = sval;
            }
        } else if (vtype == 4) {
            if (key == "general.alignment") {
                if (uval == 0 || (uval & (uval - 1u)) != 0 || uval > (1u << 20)) {
                    err = "invalid general.alignment value";
                    return DITCH_ERR_PARSE;
                }
                out.alignment = uval;
            } else if (key == "split.no") out.split_no = uval;
            else if (key == "split.count") out.split_count = uval;
            else if (key == "tokenizer.ggml.bos_token_id" && uval <= static_cast<uint32_t>(INT32_MAX)) {
                out.bos_token_id = static_cast<int32_t>(uval);
            } else if (key == "tokenizer.ggml.eos_token_id" && uval <= static_cast<uint32_t>(INT32_MAX)) {
                out.eos_token_id = static_cast<int32_t>(uval);
            } else if (key == "tokenizer.ggml.eot_token_id" && uval <= static_cast<uint32_t>(INT32_MAX)) {
                out.eot_token_id = static_cast<int32_t>(uval);
            } else if (key.ends_with(".context_length")) out.context_length = uval;
            else if (key.ends_with(".block_count")) out.layer_count = uval;
            else if (key.ends_with(".embedding_length")) out.embedding_dim = uval;
            else if (key.ends_with(".feed_forward_length")) out.feed_forward_length = uval;
            else if (key.ends_with(".expert_feed_forward_length")) out.expert_feed_forward_length = uval;
            else if (key.ends_with(".expert_shared_feed_forward_length")) out.expert_shared_feed_forward_length = uval;
            else if (key.ends_with(".attention.head_count")) out.head_count = uval;
            else if (key.ends_with(".attention.head_count_kv")) out.kv_head_count = uval;
            else if (key.ends_with(".attention.key_length")) out.key_length = uval;
            else if (key.ends_with(".attention.value_length")) out.value_length = uval;
            else if (key.ends_with(".attention.sliding_window")) out.sliding_window = uval;
            else if (key.ends_with(".full_attention_interval")) out.full_attention_interval = uval;
            else if (key.ends_with(".nextn_predict_layers")) out.nextn_predict_layers = uval;
            else if (key.ends_with(".rope.dimension_count")) out.rope_dim = uval;
            else if (key.ends_with(".expert_count")) out.expert_count = uval;
            else if (key.ends_with(".expert_used_count")) out.expert_used_count = uval;
            else if (key.ends_with(".ssm.conv_kernel")) out.ssm_conv_kernel = uval;
            else if (key.ends_with(".ssm.state_size")) out.ssm_state_size = uval;
            else if (key.ends_with(".ssm.inner_size")) out.ssm_inner_size = uval;
            else if (key.ends_with(".ssm.group_count")) out.ssm_group_count = uval;
        } else if (vtype == 5) {
            if (key == "tokenizer.ggml.bos_token_id" && ival >= 0) out.bos_token_id = ival;
            else if (key == "tokenizer.ggml.eos_token_id" && ival >= 0) out.eos_token_id = ival;
            else if (key == "tokenizer.ggml.eot_token_id" && ival >= 0) out.eot_token_id = ival;
            else if (ival > 0) {
                uint32_t uv = static_cast<uint32_t>(ival);
                if (key.ends_with(".context_length")) out.context_length = uv;
                else if (key.ends_with(".block_count")) out.layer_count = uv;
                else if (key.ends_with(".embedding_length")) out.embedding_dim = uv;
                else if (key.ends_with(".feed_forward_length")) out.feed_forward_length = uv;
                else if (key.ends_with(".attention.head_count")) out.head_count = uv;
                else if (key.ends_with(".attention.head_count_kv")) out.kv_head_count = uv;
                else if (key.ends_with(".full_attention_interval")) out.full_attention_interval = uv;
                else if (key.ends_with(".attention.sliding_window")) out.sliding_window = uv;
                else if (key.ends_with(".attention.key_length")) out.key_length = uv;
                else if (key.ends_with(".attention.value_length")) out.value_length = uv;
                else if (key.ends_with(".nextn_predict_layers")) out.nextn_predict_layers = uv;
                else if (key.ends_with(".rope.dimension_count")) out.rope_dim = uv;
                else if (key.ends_with(".expert_count")) out.expert_count = uv;
                else if (key.ends_with(".expert_used_count")) out.expert_used_count = uv;
                else if (key.ends_with(".ssm.conv_kernel")) out.ssm_conv_kernel = uv;
                else if (key.ends_with(".ssm.state_size")) out.ssm_state_size = uv;
                else if (key.ends_with(".ssm.inner_size")) out.ssm_inner_size = uv;
                else if (key.ends_with(".ssm.group_count")) out.ssm_group_count = uv;
            }
        } else if (vtype == 6) {
            if (key.ends_with(".rope.freq_base")) out.rope_freq_base = fval;
            else if (key.ends_with(".attention.layer_norm_rms_epsilon")) out.rms_norm_eps = fval;
            else if (key.ends_with(".final_logit_softcapping")) out.final_logit_softcap = fval;
        } else if (vtype == 10) {
            if (key == "tokenizer.ggml.vocab_size" || key == "general.vocab_size") {
                out.vocab_size = u64val;
            }
        } else if (vtype == 9) {
            if (key == "tokenizer.ggml.tokens") {
                out.vocab_size = arr_count;
            } else if (key.ends_with(".attention.head_count") && !u32_arr.empty()) {
                for (uint32_t hv : u32_arr) {
                    if (hv > 0) {
                        out.head_count = hv;
                        break;
                    }
                }
            } else if (key.ends_with(".attention.head_count_kv") && !u32_arr.empty()) {
                for (uint32_t hv : u32_arr) {
                    if (hv > 0) {
                        out.kv_head_count = hv;
                        break;
                    }
                }
            }
        }
    }

    out.family = classify_model_family(out.architecture, out.model_name);
    out.is_dory2 = (out.family == ModelFamily::Dory2);

    out.tensors.reserve(static_cast<size_t>(tensor_count));
    for (uint64_t i = 0; i < tensor_count; ++i) {
        TensorInfo ti;
        uint32_t ndims = 0;
        uint32_t raw_type = 0;
        if (!r.read_string(ti.name) || !r.read_pod(ndims)) {
            err = "truncated GGUF tensor header";
            return DITCH_ERR_PARSE;
        }
        if (ndims == 0 || ndims > kMaxDims) {
            err = "invalid tensor rank for: " + ti.name;
            return DITCH_ERR_PARSE;
        }
        ti.shape.dims.reserve(ndims);
        for (uint32_t d = 0; d < ndims; ++d) {
            uint64_t dim = 0;
            if (!r.read_pod(dim) || dim == 0 || dim > static_cast<uint64_t>(INT64_MAX)) {
                err = "invalid tensor dimension for: " + ti.name;
                return DITCH_ERR_PARSE;
            }
            ti.shape.dims.push_back(static_cast<int64_t>(dim));
        }
        if (!r.read_pod(raw_type) || !r.read_pod(ti.offset)) {
            err = "truncated tensor type/offset for: " + ti.name;
            return DITCH_ERR_PARSE;
        }
        if (!map_ggml_type(raw_type, ti.dtype)) {
            err = "unsupported tensor dtype for: " + ti.name;
            return DITCH_ERR_UNSUPPORTED;
        }
        if (!ti.shape.checked_bytes(ti.dtype, ti.byte_size)) {
            err = "tensor byte size overflow or unaligned block for: " + ti.name;
            return DITCH_ERR_PARSE;
        }
        if (!core::checked_add_u64(out.total_tensor_bytes, ti.byte_size, out.total_tensor_bytes)) {
            err = "total tensor bytes overflow at: " + ti.name;
            return DITCH_ERR_PARSE;
        }
        out.tensors.push_back(std::move(ti));
    }

    const size_t align = out.alignment > 0 ? static_cast<size_t>(out.alignment) : 32u;
    if (align - 1u > std::numeric_limits<size_t>::max() - r.pos) {
        err = "tensor data offset alignment overflow";
        return DITCH_ERR_PARSE;
    }
    size_t aligned = ((r.pos + align - 1u) / align) * align;
    out.tensor_data_offset = static_cast<uint64_t>(aligned);

    // Ensure tensor byte ranges never overflow or exceed buffer when data is present.
    for (const auto& t : out.tensors) {
        uint64_t start = 0;
        uint64_t end = 0;
        if (!core::checked_add_u64(out.tensor_data_offset, t.offset, start) ||
            !core::checked_add_u64(start, t.byte_size, end)) {
            err = "tensor offset overflow for: " + t.name;
            return DITCH_ERR_PARSE;
        }
        if (size > aligned && end > size) {
            err = "tensor range exceeds file length for: " + t.name;
            return DITCH_ERR_PARSE;
        }
    }

    return DITCH_OK;
}

} // namespace ditch::model
