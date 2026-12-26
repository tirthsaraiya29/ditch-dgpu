#include "arch/registry.hpp"
#include "model/gguf_loader.hpp"
#include "model/tokenizer.hpp"
#include <cassert>
#include <cmath>
#include <cstring>
#include <limits>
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

std::vector<uint8_t> build_dtype_gguf(uint32_t raw_type, uint64_t dim0, uint64_t dim1) {
    std::vector<uint8_t> b;
    push_val<uint32_t>(b, 0x46554747u);
    push_val<uint32_t>(b, 3);
    push_val<uint64_t>(b, 1); /* 1 tensor */
    push_val<uint64_t>(b, 0); /* 0 kv */
    push_str(b, "w");
    push_val<uint32_t>(b, 2);
    push_val<uint64_t>(b, dim0);
    push_val<uint64_t>(b, dim1);
    push_val<uint32_t>(b, raw_type);
    push_val<uint64_t>(b, 0);
    return b;
}

std::vector<uint8_t> build_rich_metadata_gguf() {
    std::vector<uint8_t> b;
    push_val<uint32_t>(b, 0x46554747u);
    push_val<uint32_t>(b, 3);
    push_val<uint64_t>(b, 0);  /* 0 tensors */
    push_val<uint64_t>(b, 12); /* 12 kv entries */

    push_str(b, "general.architecture");
    push_val<uint32_t>(b, 8);
    push_str(b, "qwen4moe");

    push_str(b, "general.name");
    push_val<uint32_t>(b, 8);
    push_str(b, "qwen4-35b");

    push_str(b, "qwen4moe.context_length");
    push_val<uint32_t>(b, 4);
    push_val<uint32_t>(b, 32768);

    push_str(b, "qwen4moe.block_count");
    push_val<uint32_t>(b, 4);
    push_val<uint32_t>(b, 40);

    push_str(b, "qwen4moe.embedding_length");
    push_val<uint32_t>(b, 4);
    push_val<uint32_t>(b, 2048);

    push_str(b, "qwen4moe.attention.head_count");
    push_val<uint32_t>(b, 4);
    push_val<uint32_t>(b, 16);

    push_str(b, "qwen4moe.attention.head_count_kv");
    push_val<uint32_t>(b, 4);
    push_val<uint32_t>(b, 4);

    push_str(b, "qwen4moe.rope.freq_base");
    push_val<uint32_t>(b, 6); /* f32 */
    push_val<float>(b, 1000000.0f);

    push_str(b, "qwen4moe.attention.layer_norm_rms_epsilon");
    push_val<uint32_t>(b, 6); /* f32 */
    push_val<float>(b, 1e-6f);

    push_str(b, "qwen4moe.expert_count");
    push_val<uint32_t>(b, 5); /* i32 */
    push_val<int32_t>(b, 64);

    push_str(b, "qwen4moe.expert_used_count");
    push_val<uint32_t>(b, 4); /* u32 */
    push_val<uint32_t>(b, 4);

    push_str(b, "tokenizer.ggml.tokens");
    push_val<uint32_t>(b, 9); /* array */
    push_val<uint32_t>(b, 8); /* string elements */
    push_val<uint64_t>(b, 3);
    push_str(b, "a");
    push_str(b, "b");
    push_str(b, "c");

    return b;
}

} // namespace

int main() {
    ditch::model::ModelManifest mf;
    std::string err;

    auto ok = build_synthetic_gguf("dory2", 0, true);
    assert(ditch::model::parse_gguf_bytes(ok.data(), ok.size(), mf, err) == DITCH_OK);
    assert(mf.is_dory2);
    assert(mf.family == ditch::model::ModelFamily::Dory2);
    assert(mf.layer_count == 12);
    assert(mf.tensors.size() == 1 && mf.tensors[0].byte_size == 128);

    // Reject out-of-bounds tensor range.
    auto oob = build_synthetic_gguf("llama", 64, true);
    assert(ditch::model::parse_gguf_bytes(oob.data(), oob.size(), mf, err) == DITCH_ERR_PARSE);

    // Reject bad magic and truncated buffer.
    std::vector<uint8_t> bad(32, 0xAA);
    assert(ditch::model::parse_gguf_bytes(bad.data(), bad.size(), mf, err) == DITCH_ERR_PARSE);
    assert(ditch::model::parse_gguf_bytes(ok.data(), 10, mf, err) == DITCH_ERR_PARSE);

    // Verify all new GGUF dtypes parse with exact block byte sizes.
    struct DtypeCase { uint32_t raw; uint64_t expected_bytes; };
    const DtypeCase cases[] = {
        {3, 20},   /* Q4_1 */
        {6, 22},   /* Q5_0 */
        {7, 24},   /* Q5_1 */
        {12, 144}, /* Q4_K */
        {13, 176}, /* Q5_K */
        {14, 210}, /* Q6_K */
        {15, 292}, /* Q8_K */
        {16, 66},  /* IQ2_XXS */
        {21, 110}, /* IQ3_S */
        {23, 136}, /* IQ4_XS */
    };
    for (const auto& c : cases) {
        auto buf = build_dtype_gguf(c.raw, 256, 1);
        assert(ditch::model::parse_gguf_bytes(buf.data(), buf.size(), mf, err) == DITCH_OK);
        uint64_t mult = (c.raw == 3 || c.raw == 6 || c.raw == 7) ? 8ull : 1ull;
        assert(mf.tensors[0].byte_size == c.expected_bytes * mult);
        assert(mf.total_tensor_bytes == c.expected_bytes * mult);
    }

    // Overflow dimension rejection.
    auto ovf = build_dtype_gguf(12, static_cast<uint64_t>(std::numeric_limits<int64_t>::max()), 4);
    assert(ditch::model::parse_gguf_bytes(ovf.data(), ovf.size(), mf, err) == DITCH_ERR_PARSE);

    // Rich metadata capture (f32, i32, array count).
    auto rich = build_rich_metadata_gguf();
    assert(ditch::model::parse_gguf_bytes(rich.data(), rich.size(), mf, err) == DITCH_OK);
    assert(mf.family == ditch::model::ModelFamily::Qwen4);
    assert(mf.model_name == "qwen4-35b");
    assert(mf.context_length == 32768 && mf.layer_count == 40);
    assert(mf.expert_count == 64 && mf.expert_used_count == 4);
    assert(std::fabs(mf.rope_freq_base - 1000000.0f) < 1.0f);
    assert(std::fabs(mf.rms_norm_eps - 1e-6f) < 1e-8f);
    assert(mf.vocab_size == 3);

    // ModelFamily classification across target families.
    using ditch::model::ModelFamily;
    assert(ditch::model::classify_model_family("qwen3", "") == ModelFamily::Qwen3);
    assert(ditch::model::classify_model_family("qwen3moe", "qwen3.8-27b") == ModelFamily::Qwen3);
    assert(ditch::model::classify_model_family("qwen4", "") == ModelFamily::Qwen4);
    assert(ditch::model::classify_model_family("qwen4moe", "qwen4-35b") == ModelFamily::Qwen4);
    assert(ditch::model::classify_model_family("gemma4", "") == ModelFamily::Gemma4);
    assert(ditch::model::classify_model_family("mellum", "") == ModelFamily::Mellum);
    assert(ditch::model::classify_model_family("mamba", "") == ModelFamily::Mamba);
    assert(ditch::model::classify_model_family("mamba2", "") == ModelFamily::Mamba);
    assert(ditch::model::classify_model_family("ornith", "") == ModelFamily::Ornith);
    assert(ditch::model::classify_model_family("inkling2", "") == ModelFamily::Inkling2);
    assert(ditch::model::classify_model_family("inkling2", "inkling2-mini") == ModelFamily::Inkling2);
    assert(ditch::model::classify_model_family("dory2", "") == ModelFamily::Dory2);

    // Memory planner: FullRam, SsdStreamExperts, HybridKvBudget.
    const uint64_t gib = 1024ull * 1024ull * 1024ull;
    auto dense_prof = ditch::arch::lookup_arch_profile("mellum");
    ditch::model::ModelManifest dense_mf;
    dense_mf.layer_count = 16;
    dense_mf.embedding_dim = 1024;
    dense_mf.head_count = 8;
    dense_mf.kv_head_count = 8;
    dense_mf.total_tensor_bytes = 2 * gib;
    auto full_plan = ditch::arch::compute_memory_plan(dense_mf, dense_prof, 16 * gib, 2 * gib, 4096);
    assert(full_plan.strategy == ditch::arch::ResidencyStrategy::FullRam);
    assert(full_plan.fits_in_ram);
    assert(full_plan.available_bytes == 14 * gib);

    auto hybrid_plan = ditch::arch::compute_memory_plan(dense_mf, dense_prof, 4 * gib, 1 * gib, 131072);
    assert(hybrid_plan.strategy == ditch::arch::ResidencyStrategy::HybridKvBudget);
    assert(hybrid_plan.kv_budget_bytes <= hybrid_plan.available_bytes - dense_mf.total_tensor_bytes);

    auto moe_prof = ditch::arch::lookup_arch_profile("qwen4moe", "qwen4-35b");
    ditch::model::ModelManifest moe_mf;
    moe_mf.layer_count = 40;
    moe_mf.embedding_dim = 2048;
    moe_mf.head_count = 16;
    moe_mf.kv_head_count = 4;
    moe_mf.expert_count = 64;
    moe_mf.expert_used_count = 4;
    moe_mf.total_tensor_bytes = 20 * gib;
    auto moe_plan = ditch::arch::compute_memory_plan(moe_mf, moe_prof, 16 * gib, 2 * gib, 8192);
    assert(moe_plan.strategy == ditch::arch::ResidencyStrategy::SsdStreamExperts);
    assert(moe_plan.fits_in_ram);
    assert(moe_plan.active_weight_bytes < moe_mf.total_tensor_bytes);

    // SSM memory plan has zero KV cache and positive recurrent state.
    auto ssm_prof = ditch::arch::lookup_arch_profile("mamba2");
    ditch::model::ModelManifest ssm_mf;
    ssm_mf.layer_count = 24;
    ssm_mf.embedding_dim = 1024;
    ssm_mf.ssm_inner_size = 2048;
    ssm_mf.ssm_state_size = 64;
    ssm_mf.ssm_conv_kernel = 4;
    ssm_mf.total_tensor_bytes = 1 * gib;
    auto ssm_plan = ditch::arch::compute_memory_plan(ssm_mf, ssm_prof, 8 * gib, 1 * gib, 32768);
    assert(ssm_plan.kv_cache_bytes == 0);
    assert(ssm_plan.recurrent_state_bytes > 0);

    // Tokenizer preserves thinking and tool-call delimiters verbatim.
    ditch::model::Tokenizer tok;
    std::string input = "<think>check</think>hi<tool_call>{}</tool_call>";
    auto ids = tok.encode(input, true);
    assert(ids.front() == tok.specials().bos);
    assert(tok.decode(ids) == "<|bos|>" + input);

    // BPE load_vocab() merges, UTF-8 byte fallback, and special token preservation.
    ditch::model::Tokenizer bpe;
    std::vector<std::string> vocab{
        "<unk>", "<|bos|>", "<|eos|>", "<|eot|>", "<think>", "</think>", "<tool_call>", "</tool_call>",
        "h", "e", "l", "o", "he", "ll", "hello"
    };
    std::vector<std::string> merges{"h e", "l l", "he ll", "hell o"};
    bpe.load_vocab(vocab, {}, merges);
    assert(bpe.has_vocab());
    auto bpe_ids = bpe.encode("<think>he</think>lo!", false);
    assert(bpe.decode(bpe_ids) == "<think>he</think>lo!");
    assert(bpe_ids.front() == 4); /* <think> */
    assert(bpe_ids[1] == 12);     /* merged "he" */
    assert(bpe_ids[2] == 5);      /* </think> */

    // SentencePiece, hex byte, and GPT-2 byte-level decode support.
    ditch::model::Tokenizer sp;
    sp.load_vocab({"<unk>", "\xe2\x96\x81hello", "<0x21>", "\xc4\xa0world", "\xc4\x8a"});
    assert(sp.decode({1, 2, 3, 4}) == " hello! world\n");

    // GGUF tokenizer array loading honors load_tokenizer_arrays flag.
    ditch::model::ModelManifest mf_tok;
    assert(ditch::model::parse_gguf_bytes(rich.data(), rich.size(), mf_tok, err, true) == DITCH_OK);
    assert(mf_tok.tokenizer_tokens.size() == 3);
    assert(mf_tok.tokenizer_tokens[0] == "a" && mf_tok.tokenizer_tokens[2] == "c");
    return 0;
}
