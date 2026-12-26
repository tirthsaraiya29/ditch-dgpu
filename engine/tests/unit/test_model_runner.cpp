#include "ditch_engine.h"
#include "memory/mmap_file.hpp"
#include "model/gguf_loader.hpp"
#include "quant/quant.hpp"
#include "runtime/model_runner.hpp"

#include <algorithm>
#include <atomic>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <filesystem>
#include <fstream>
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

struct SynthTensor {
    std::string name;
    std::vector<uint64_t> dims;
    uint32_t ggml_type = 0; // 0 = F32, 8 = Q8_0
    std::vector<uint8_t> bytes;
};

std::vector<uint8_t> make_f32_bytes(const std::vector<float>& vals) {
    std::vector<uint8_t> out(vals.size() * sizeof(float));
    std::memcpy(out.data(), vals.data(), out.size());
    return out;
}

std::vector<float> deterministic_vals(size_t n, uint32_t seed, float scale) {
    std::vector<float> out(n);
    for (size_t i = 0; i < n; ++i) {
        const float x = static_cast<float>((i * 37u + seed * 131u) % 97u) / 97.0f - 0.5f;
        out[i] = x * scale;
    }
    return out;
}

std::vector<uint8_t> pack_q8_0_rows(const std::vector<float>& vals, size_t rows, size_t cols) {
    assert(cols % 32 == 0);
    const size_t blocks = (rows * cols) / 32u;
    std::vector<ditch::quant::GgufBlockQ8_0> q(blocks);
    for (size_t b = 0; b < blocks; ++b) {
        float amax = 0.0f;
        for (size_t i = 0; i < 32u; ++i) {
            amax = std::max(amax, std::fabs(vals[b * 32u + i]));
        }
        const float s = amax / 127.0f;
        q[b].d = ditch::quant::f32_to_f16(s);
        const float d_f32 = ditch::quant::f16_to_f32(q[b].d);
        const float inv = d_f32 > 0.0f ? (1.0f / d_f32) : 0.0f;
        for (size_t i = 0; i < 32u; ++i) {
            const int v = std::clamp(static_cast<int>(std::lround(vals[b * 32u + i] * inv)), -127, 127);
            q[b].qs[i] = static_cast<int8_t>(v);
        }
    }
    std::vector<uint8_t> out(blocks * sizeof(ditch::quant::GgufBlockQ8_0));
    std::memcpy(out.data(), q.data(), out.size());
    return out;
}

std::vector<uint8_t> build_tiny_gguf(bool use_q8_proj) {
    constexpr uint32_t kDim = 32;
    constexpr uint32_t kFfnDim = 64;
    constexpr uint32_t kVocab = 16;
    constexpr uint32_t kHeads = 4;
    constexpr uint32_t kKvHeads = 2; // Tests GQA.
    constexpr uint32_t kKvDim = (kDim / kHeads) * kKvHeads;

    std::vector<SynthTensor> tensors;
    auto add_1d = [&](const std::string& name, uint64_t len, uint32_t seed) {
        std::vector<float> w(len, 1.0f);
        for (size_t i = 0; i < len; ++i) {
            w[i] = 0.9f + 0.2f * static_cast<float>((i + seed) % 7u) / 6.0f;
        }
        tensors.push_back({name, {len}, 0, make_f32_bytes(w)});
    };
    auto add_2d = [&](const std::string& name, uint64_t cols, uint64_t rows, uint32_t seed, bool allow_q8) {
        auto w = deterministic_vals(static_cast<size_t>(cols * rows), seed, 0.25f);
        if (allow_q8 && use_q8_proj && (cols % 32u) == 0) {
            tensors.push_back({name, {cols, rows}, 8, pack_q8_0_rows(w, static_cast<size_t>(rows), static_cast<size_t>(cols))});
        } else {
            tensors.push_back({name, {cols, rows}, 0, make_f32_bytes(w)});
        }
    };

    add_2d("token_embd.weight", kDim, kVocab, 1, false);
    add_1d("blk.0.attn_norm.weight", kDim, 2);
    add_2d("blk.0.attn_q.weight", kDim, kDim, 3, true);
    add_2d("blk.0.attn_k.weight", kDim, kKvDim, 4, true);
    add_2d("blk.0.attn_v.weight", kDim, kKvDim, 5, false);
    add_2d("blk.0.attn_output.weight", kDim, kDim, 6, false);
    add_1d("blk.0.ffn_norm.weight", kDim, 7);
    add_2d("blk.0.ffn_gate.weight", kDim, kFfnDim, 8, true);
    add_2d("blk.0.ffn_up.weight", kDim, kFfnDim, 9, false);
    add_2d("blk.0.ffn_down.weight", kFfnDim, kDim, 10, false);
    add_1d("output_norm.weight", kDim, 11);
    add_2d("output.weight", kDim, kVocab, 12, true);

    std::vector<uint8_t> buf;
    push_val<uint32_t>(buf, 0x46554747u); // "GGUF"
    push_val<uint32_t>(buf, 3);
    push_val<uint64_t>(buf, tensors.size());
    push_val<uint64_t>(buf, 7); // metadata entries

    push_str(buf, "general.architecture");
    push_val<uint32_t>(buf, 8);
    push_str(buf, "llama");

    push_str(buf, "llama.context_length");
    push_val<uint32_t>(buf, 4);
    push_val<uint32_t>(buf, 64);

    push_str(buf, "llama.block_count");
    push_val<uint32_t>(buf, 4);
    push_val<uint32_t>(buf, 1);

    push_str(buf, "llama.embedding_length");
    push_val<uint32_t>(buf, 4);
    push_val<uint32_t>(buf, kDim);

    push_str(buf, "llama.attention.head_count");
    push_val<uint32_t>(buf, 4);
    push_val<uint32_t>(buf, kHeads);

    push_str(buf, "llama.attention.head_count_kv");
    push_val<uint32_t>(buf, 4);
    push_val<uint32_t>(buf, kKvHeads);

    push_str(buf, "llama.attention.layer_norm_rms_epsilon");
    push_val<uint32_t>(buf, 6);
    push_val<float>(buf, 1e-5f);

    uint64_t offset = 0;
    for (const auto& t : tensors) {
        push_str(buf, t.name);
        push_val<uint32_t>(buf, static_cast<uint32_t>(t.dims.size()));
        for (uint64_t d : t.dims) {
            push_val<uint64_t>(buf, d);
        }
        push_val<uint32_t>(buf, t.ggml_type);
        push_val<uint64_t>(buf, offset);
        offset += t.bytes.size();
    }

    const size_t aligned = ((buf.size() + 31u) / 32u) * 32u;
    buf.resize(aligned, 0);
    for (const auto& t : tensors) {
        buf.insert(buf.end(), t.bytes.begin(), t.bytes.end());
    }
    return buf;
}

float max_abs_diff(const std::vector<float>& a, const std::vector<float>& b) {
    assert(a.size() == b.size());
    float m = 0.0f;
    for (size_t i = 0; i < a.size(); ++i) {
        m = std::max(m, std::fabs(a[i] - b[i]));
    }
    return m;
}

void assert_all_finite(const std::vector<float>& v) {
    for (float x : v) {
        assert(std::isfinite(x));
    }
}

void test_mmap_bounds() {
    ditch::memory::MmapFile mm;
    assert(!mm.is_open());
    assert(mm.slice(0, 1) == nullptr);
    assert(mm.open("/nonexistent/ditch-test-file.gguf") == DITCH_ERR_IO);

    auto tmp_path = std::filesystem::temp_directory_path() / "ditch_mmap_bounds_test.bin";
    {
        std::ofstream f(tmp_path, std::ios::binary);
        const char payload[16] = "0123456789abcde";
        f.write(payload, sizeof(payload));
    }
    assert(mm.open(tmp_path.string(), true) == DITCH_OK);
    assert(mm.is_open());
    assert(mm.size() == 16);
    assert(mm.slice(0, 16) != nullptr);
    assert(mm.slice(4, 8) == mm.data() + 4);
    assert(mm.slice(16, 1) == nullptr);
    assert(mm.slice(15, 2) == nullptr);
    assert(mm.slice(std::numeric_limits<uint64_t>::max(), 1) == nullptr);
    mm.close();
    assert(!mm.is_open());
    std::filesystem::remove(tmp_path);
}

void test_runner_pipeline(bool use_q8_proj) {
    auto gguf = build_tiny_gguf(use_q8_proj);

    auto tmp_path = std::filesystem::temp_directory_path() /
        (use_q8_proj ? "ditch_tiny_q8.gguf" : "ditch_tiny_f32.gguf");
    {
        std::ofstream f(tmp_path, std::ios::binary);
        f.write(reinterpret_cast<const char*>(gguf.data()), static_cast<std::streamsize>(gguf.size()));
    }

    ditch::memory::MmapFile mm;
    assert(mm.open(tmp_path.string()) == DITCH_OK);

    ditch::model::ModelManifest mf_mem;
    ditch::model::ModelManifest mf_mmap;
    std::string err;
    assert(ditch::model::parse_gguf_bytes(gguf.data(), gguf.size(), mf_mem, err) == DITCH_OK);
    assert(ditch::model::parse_gguf_bytes(mm.data(), mm.size(), mf_mmap, err) == DITCH_OK);

    ditch::runtime::ModelRunner runner_mem;
    ditch::runtime::ModelRunner runner_mmap;
    ditch::runtime::ModelRunnerConfig cfg{64, false};
    assert(runner_mem.bind(mf_mem, gguf.data(), gguf.size(), cfg, err) == DITCH_OK);
    assert(runner_mmap.bind(mf_mmap, mm.data(), mm.size(), cfg, err) == DITCH_OK);
    assert(runner_mem.layer_count() == 1);
    assert(runner_mem.vocab_size() == 16);

    const std::vector<int32_t> prefix = {1, 3, 5};
    const std::vector<int32_t> full_prompt = {1, 3, 5, 7, 2};

    // Determinism & in-memory vs mmap exact parity.
    ditch::runtime::KvSession s1, s2, s_mmap;
    ditch::runtime::RunnerStageTimings t1{};
    std::vector<float> l1, l2, l_mmap;
    assert(runner_mem.eval_prompt(full_prompt, s1, l1, &t1) == DITCH_OK);
    assert(runner_mem.eval_prompt(full_prompt, s2, l2) == DITCH_OK);
    assert(runner_mmap.eval_prompt(full_prompt, s_mmap, l_mmap) == DITCH_OK);
    assert_all_finite(l1);
    assert(t1.total_ns > 0);
    assert(max_abs_diff(l1, l2) == 0.0f);
    assert(max_abs_diff(l1, l_mmap) == 0.0f);

    // KV prefix reuse matches full prompt re-eval exactly.
    ditch::runtime::KvSession s_pref;
    std::vector<float> l_pref, l_ext;
    size_t reused = 0;
    assert(runner_mem.eval_prompt(prefix, s_pref, l_pref, nullptr, nullptr, &reused) == DITCH_OK);
    assert(reused == 0);
    assert(runner_mem.eval_prompt(full_prompt, s_pref, l_ext, nullptr, nullptr, &reused) == DITCH_OK);
    assert(reused == prefix.size());
    assert(max_abs_diff(l1, l_ext) == 0.0f);

    // Full cache hit returns identical logits.
    std::vector<float> l_hit;
    assert(runner_mem.eval_prompt(full_prompt, s_pref, l_hit, nullptr, nullptr, &reused) == DITCH_OK);
    assert(reused == full_prompt.size());
    assert(max_abs_diff(l1, l_hit) == 0.0f);

    // F16 and Q8_0 KV quantization drift bounds.
    ditch::runtime::KvSession s_f16, s_q8;
    s_f16.mode = ditch::cache::KvQuantMode::F16;
    s_q8.mode = ditch::cache::KvQuantMode::Q8_0;
    std::vector<float> l_f16, l_q8;
    assert(runner_mem.eval_prompt(full_prompt, s_f16, l_f16) == DITCH_OK);
    assert(runner_mem.eval_prompt(full_prompt, s_q8, l_q8) == DITCH_OK);
    assert_all_finite(l_f16);
    assert_all_finite(l_q8);
    assert(max_abs_diff(l1, l_f16) < 1e-2f);
    assert(max_abs_diff(l1, l_q8) < 5e-2f);

    // Switching session.mode resets KV storage safely instead of reading wrong slot vector.
    s_f16.mode = ditch::cache::KvQuantMode::Q8_0;
    std::vector<float> l_switched;
    assert(runner_mem.eval_prompt(full_prompt, s_f16, l_switched) == DITCH_OK);
    assert_all_finite(l_switched);
    assert(max_abs_diff(l_q8, l_switched) == 0.0f);

    // Unaligned base pointer still evaluates cleanly without alignment UB.
    std::vector<uint8_t> shifted(gguf.size() + 1, 0);
    std::memcpy(shifted.data() + 1, gguf.data(), gguf.size());
    ditch::runtime::ModelRunner runner_unaligned;
    assert(runner_unaligned.bind(mf_mem, shifted.data() + 1, gguf.size(), cfg, err) == DITCH_OK);
    ditch::runtime::KvSession s_unaligned;
    std::vector<float> l_unaligned;
    assert(runner_unaligned.eval_prompt(full_prompt, s_unaligned, l_unaligned) == DITCH_OK);
    assert(max_abs_diff(l1, l_unaligned) < 1e-5f);

    // Cancellation stops cleanly.
    std::atomic<bool> cancel_flag{true};
    ditch::runtime::KvSession s_cancel;
    std::vector<float> l_cancel;
    assert(runner_mem.eval_prompt(full_prompt, s_cancel, l_cancel, nullptr, &cancel_flag) == DITCH_ERR_CANCELLED);
    assert(s_cancel.tokens.empty());

    // C API clear_cache resets kv_session and committed token count.
    if (!use_q8_proj) {
        auto ecfg = ditch_default_config();
        ditch_engine_t* eng = nullptr;
        assert(ditch_engine_create(&ecfg, &eng) == DITCH_OK);
        char err_buf[256]{};
        assert(ditch_engine_load_model(eng, tmp_path.c_str(), 64, "f32", err_buf, sizeof(err_buf)) == DITCH_OK);
        ditch_session_t* csess = nullptr;
        assert(ditch_session_create(eng, 1, 1, &csess) == DITCH_OK);
        ditch_gen_params_t gp{};
        gp.temperature = 0.0f;
        gp.top_p = 1.0f;
        gp.repeat_penalty = 1.0f;
        ditch_gen_stats_t gs{};
        assert(ditch_session_generate_ex(csess, "hi", 2, &gp, nullptr, nullptr, &gs) == DITCH_OK);
        assert(ditch_session_committed_tokens(csess) > 0);
        assert(ditch_session_clear_cache(csess) == DITCH_OK);
        assert(ditch_session_committed_tokens(csess) == 0);
        ditch_session_destroy(csess);
        ditch_engine_destroy(eng);
    }

    mm.close();
    std::filesystem::remove(tmp_path);
}

void test_moe_qk_norm_pipeline() {
    constexpr uint32_t kDim = 32;
    constexpr uint32_t kHeads = 4;
    constexpr uint32_t kKvHeads = 2;
    constexpr uint32_t kKeyDim = 16; // q_dim = 64 != kDim (32)
    constexpr uint32_t kQDim = kHeads * kKeyDim;
    constexpr uint32_t kKvDim = kKvHeads * kKeyDim;
    constexpr uint32_t kExpFfn = 32;
    constexpr uint32_t kExperts = 4;
    constexpr uint32_t kUsed = 2;
    constexpr uint32_t kVocab = 16;

    std::vector<SynthTensor> tensors;
    auto add_1d = [&](const std::string& name, uint64_t len, uint32_t seed) {
        std::vector<float> w(len, 1.0f);
        for (size_t i = 0; i < len; ++i) {
            w[i] = 0.85f + 0.3f * static_cast<float>((i + seed) % 5u) / 4.0f;
        }
        tensors.push_back({name, {len}, 0, make_f32_bytes(w)});
    };
    auto add_nd = [&](const std::string& name, std::vector<uint64_t> dims, uint32_t seed) {
        size_t total = 1;
        for (uint64_t d : dims) total *= static_cast<size_t>(d);
        tensors.push_back({name, std::move(dims), 0, make_f32_bytes(deterministic_vals(total, seed, 0.2f))});
    };

    add_nd("token_embd.weight", {kDim, kVocab}, 1);
    add_1d("blk.0.attn_norm.weight", kDim, 2);
    add_nd("blk.0.attn_q.weight", {kDim, kQDim}, 3);
    add_nd("blk.0.attn_k.weight", {kDim, kKvDim}, 4);
    add_nd("blk.0.attn_v.weight", {kDim, kKvDim}, 5);
    add_1d("blk.0.attn_q_norm.weight", kKeyDim, 6);
    add_1d("blk.0.attn_k_norm.weight", kKeyDim, 7);
    add_nd("blk.0.attn_output.weight", {kQDim, kDim}, 8);
    add_1d("blk.0.ffn_norm.weight", kDim, 9);
    add_nd("blk.0.ffn_gate_inp.weight", {kDim, kExperts}, 10);
    add_nd("blk.0.ffn_gate_exps.weight", {kDim, kExpFfn, kExperts}, 11);
    add_nd("blk.0.ffn_up_exps.weight", {kDim, kExpFfn, kExperts}, 12);
    add_nd("blk.0.ffn_down_exps.weight", {kExpFfn, kDim, kExperts}, 13);
    add_1d("output_norm.weight", kDim, 14);
    add_nd("output.weight", {kDim, kVocab}, 15);

    std::vector<uint8_t> buf;
    push_val<uint32_t>(buf, 0x46554747u);
    push_val<uint32_t>(buf, 3);
    push_val<uint64_t>(buf, tensors.size());
    push_val<uint64_t>(buf, 11);

    auto kv_str = [&](const std::string& k, const std::string& v) {
        push_str(buf, k); push_val<uint32_t>(buf, 8); push_str(buf, v);
    };
    auto kv_u32 = [&](const std::string& k, uint32_t v) {
        push_str(buf, k); push_val<uint32_t>(buf, 4); push_val<uint32_t>(buf, v);
    };
    kv_str("general.architecture", "mellum");
    kv_u32("mellum.context_length", 64);
    kv_u32("mellum.block_count", 2); // 1 backbone + 1 MTP skipped
    kv_u32("mellum.nextn_predict_layers", 1);
    kv_u32("mellum.embedding_length", kDim);
    kv_u32("mellum.attention.head_count", kHeads);
    kv_u32("mellum.attention.head_count_kv", kKvHeads);
    kv_u32("mellum.attention.key_length", kKeyDim);
    kv_u32("mellum.attention.value_length", kKeyDim);
    kv_u32("mellum.expert_count", kExperts);
    kv_u32("mellum.expert_used_count", kUsed);

    uint64_t offset = 0;
    for (const auto& t : tensors) {
        push_str(buf, t.name);
        push_val<uint32_t>(buf, static_cast<uint32_t>(t.dims.size()));
        for (uint64_t d : t.dims) push_val<uint64_t>(buf, d);
        push_val<uint32_t>(buf, t.ggml_type);
        push_val<uint64_t>(buf, offset);
        offset += t.bytes.size();
    }
    buf.resize(((buf.size() + 31u) / 32u) * 32u, 0);
    for (const auto& t : tensors) buf.insert(buf.end(), t.bytes.begin(), t.bytes.end());

    ditch::model::ModelManifest mf;
    std::string err;
    assert(ditch::model::parse_gguf_bytes(buf.data(), buf.size(), mf, err) == DITCH_OK);
    ditch::runtime::ModelRunner runner;
    assert(runner.bind(mf, buf.data(), buf.size(), {64, false}, err) == DITCH_OK);
    assert(runner.layer_count() == 1);
    assert(runner.kv_dim() == kKvDim);

    ditch::runtime::KvSession s1, s2;
    std::vector<float> l1, l2;
    assert(runner.eval_prompt({1, 2, 3}, s1, l1) == DITCH_OK);
    assert(runner.eval_prompt({1, 2, 3}, s2, l2) == DITCH_OK);
    assert_all_finite(l1);
    assert(max_abs_diff(l1, l2) == 0.0f);
}

} // namespace

int main() {
    test_mmap_bounds();
    test_runner_pipeline(false);
    test_runner_pipeline(true);
    test_moe_qk_norm_pipeline();
    return 0;
}
