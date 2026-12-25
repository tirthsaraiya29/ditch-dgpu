#include "model/gguf_loader.hpp"
#include "model/tokenizer.hpp"
#include <cassert>
#include <cstring>
#include <string>
#include <vector>

namespace {

void push_pod(std::vector<uint8_t>& buf, const void* p, size_t n) {
    const auto* b = static_cast<const uint8_t*>(p);
    buf.insert(buf.end(), b, b + n);
}

template <typename T>
void push_val(std::vector<uint8_t>& buf, T v) {
    push_pod(buf, &v, sizeof(T));
}

void push_str(std::vector<uint8_t>& buf, const std::string& s) {
    uint64_t len = s.size();
    push_val(buf, len);
    push_pod(buf, s.data(), s.size());
}

std::vector<uint8_t> build_synthetic_gguf(const std::string& arch, uint64_t tensor_offset, bool append_data) {
    std::vector<uint8_t> b;
    uint32_t magic = 0x46554747u;
    uint32_t version = 3;
    uint64_t tensor_count = 1;
    uint64_t kv_count = 2;
    push_val(b, magic);
    push_val(b, version);
    push_val(b, tensor_count);
    push_val(b, kv_count);

    push_str(b, "general.architecture");
    push_val<uint32_t>(b, 8); /* string */
    push_str(b, arch);

    push_str(b, "dory.block_count");
    push_val<uint32_t>(b, 4); /* u32 */
    push_val<uint32_t>(b, 12);

    push_str(b, "blk.0.attn_q.weight");
    push_val<uint32_t>(b, 2);
    push_val<uint64_t>(b, 8);
    push_val<uint64_t>(b, 4);
    push_val<uint32_t>(b, 0); /* F32 = 128 bytes */
    push_val<uint64_t>(b, tensor_offset);

    if (append_data) {
        size_t aligned = ((b.size() + 31) / 32) * 32;
        b.resize(aligned + 128, 0);
    }
    return b;
}

} // namespace

int main() {
    ditch::model::ModelManifest mf;
    std::string err;

    auto ok = build_synthetic_gguf("dory2", 0, true);
    assert(ditch::model::parse_gguf_bytes(ok.data(), ok.size(), mf, err) == DITCH_OK);
    assert(mf.is_dory2);
    assert(mf.layer_count == 12);
    assert(mf.tensors.size() == 1 && mf.tensors[0].byte_size == 128);

    // Reject out-of-bounds tensor range.
    auto oob = build_synthetic_gguf("llama", 64, true);
    assert(ditch::model::parse_gguf_bytes(oob.data(), oob.size(), mf, err) == DITCH_ERR_PARSE);

    // Reject bad magic and truncated buffer.
    std::vector<uint8_t> bad(32, 0xAA);
    assert(ditch::model::parse_gguf_bytes(bad.data(), bad.size(), mf, err) == DITCH_ERR_PARSE);
    assert(ditch::model::parse_gguf_bytes(ok.data(), 10, mf, err) == DITCH_ERR_PARSE);

    // Tokenizer preserves thinking and tool-call delimiters verbatim.
    ditch::model::Tokenizer tok;
    std::string input = "<think>check</think>hi<tool_call>{}</tool_call>";
    auto ids = tok.encode(input, true);
    assert(ids.front() == tok.specials().bos);
    assert(tok.decode(ids) == "<|bos|>" + input);
    return 0;
}
