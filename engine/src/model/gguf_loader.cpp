#include "model/gguf_loader.hpp"
#include <cstring>

namespace ditch::model {

namespace {

constexpr uint32_t kGgufMagic = 0x46554747u; /* "GGUF" little-endian */
constexpr size_t kMaxStringLen = 16u * 1024u * 1024u;
constexpr uint64_t kMaxTensors = 65536u;
constexpr uint64_t kMaxKvEntries = 65536u;
constexpr uint32_t kMaxDims = 8u;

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
        case 8: out = core::DType::Q8_0; return true;
        case 24: out = core::DType::I8; return true;
        case 30: out = core::DType::BF16; return true;
        default: return false;
    }
}

bool skip_kv_value(Reader& r, uint32_t vtype, std::string* captured_str, uint32_t* captured_u32) {
    switch (vtype) {
        case 0: case 1: case 7: return r.skip(1); /* u8/i8/bool */
        case 2: case 3: return r.skip(2);         /* u16/i16 */
        case 4: {                                 /* u32 */
            uint32_t v = 0;
            if (!r.read_pod(v)) return false;
            if (captured_u32) *captured_u32 = v;
            return true;
        }
        case 5: case 6: return r.skip(4);         /* i32/f32 */
        case 8: {                                 /* string */
            std::string s;
            if (!r.read_string(s)) return false;
            if (captured_str) *captured_str = std::move(s);
            return true;
        }
        case 9: {                                 /* array */
            uint32_t elem_type = 0;
            uint64_t count = 0;
            if (!r.read_pod(elem_type) || !r.read_pod(count) || count > 1000000u) return false;
            for (uint64_t i = 0; i < count; ++i) {
                if (!skip_kv_value(r, elem_type, nullptr, nullptr)) return false;
            }
            return true;
        }
        case 10: case 11: case 12: return r.skip(8); /* u64/i64/f64 */
        default: return false;
    }
}

} // namespace

ditch_status_t parse_gguf_bytes(const uint8_t* data, size_t size, ModelManifest& out, std::string& err) {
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
        uint32_t uval = 0;
        bool has_s = (vtype == 8);
        bool has_u = (vtype == 4);
        if (!skip_kv_value(r, vtype, has_s ? &sval : nullptr, has_u ? &uval : nullptr)) {
            err = "invalid GGUF metadata value for key: " + key;
            return DITCH_ERR_PARSE;
        }
        if (has_s) {
            out.metadata[key] = sval;
            if (key == "general.architecture") {
                out.architecture = sval;
                if (sval == "dory" || sval == "dory2" || sval == "nemotron_dory") {
                    out.is_dory2 = true;
                }
            }
        } else if (has_u) {
            if (key.ends_with(".context_length")) out.context_length = uval;
            else if (key.ends_with(".block_count")) out.layer_count = uval;
            else if (key.ends_with(".embedding_length")) out.embedding_dim = uval;
            else if (key.ends_with(".attention.head_count")) out.head_count = uval;
            else if (key.ends_with(".attention.head_count_kv")) out.kv_head_count = uval;
        }
    }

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
        out.tensors.push_back(std::move(ti));
    }

    constexpr size_t kAlign = 32;
    size_t aligned = ((r.pos + kAlign - 1) / kAlign) * kAlign;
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
