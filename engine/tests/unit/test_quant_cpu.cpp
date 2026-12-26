#include "backends/backends.hpp"
#include "backends/cpu/thread_pool.hpp"
#include "backends/npu/npu_plugin.hpp"
#include "quant/quant.hpp"
#include "runtime/scheduler.hpp"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <vector>

int main() {
    const size_t n = 128;
    std::vector<float> a(n), b(n);
    for (size_t i = 0; i < n; ++i) {
        a[i] = std::sin(static_cast<float>(i) * 0.13f);
        b[i] = std::cos(static_cast<float>(i) * 0.07f);
    }

    float ref_dot = ditch::backends::cpu_dot_f32_scalar(a.data(), b.data(), n);
    float disp_dot = ditch::backends::cpu_dot_f32_dispatch(a.data(), b.data(), n);
    assert(std::fabs(ref_dot - disp_dot) < 1e-4f);

    std::vector<ditch::quant::BlockQ8_0> q8;
    ditch::quant::quantize_q8_0(a.data(), n, q8);
    float q8_ref = ditch::quant::dot_q8_0_f32(q8.data(), b.data(), q8.size());
    float q8_disp = ditch::backends::cpu_dot_q8_0_f32_dispatch(q8.data(), b.data(), q8.size());
    assert(std::fabs(ref_dot - q8_ref) < 0.15f);
    assert(std::fabs(q8_ref - q8_disp) < 1e-3f);

    std::vector<ditch::quant::BlockQ4_0> q4;
    ditch::quant::quantize_q4_0(a.data(), n, q4);
    float q4_ref = ditch::quant::dot_q4_0_f32(q4.data(), b.data(), q4.size());
    float q4_disp = ditch::backends::cpu_dot_q4_0_f32_dispatch(q4.data(), b.data(), q4.size());
    assert(std::fabs(ref_dot - q4_ref) < 2.0f);
    assert(std::fabs(q4_ref - q4_disp) < 1e-3f);

    // Reusable thread pool correctness across edge sizes.
    ditch::backends::cpu::ThreadPool pool(4);
    for (size_t sz : {0u, 1u, 3u, 4u, 17u, 1024u}) {
        std::vector<size_t> vals(sz, 0);
        pool.parallel_for(0, sz, [&](size_t s, size_t e) {
            for (size_t i = s; i < e; ++i) vals[i] = i + 1;
        });
        for (size_t i = 0; i < sz; ++i) {
            assert(vals[i] == i + 1);
        }
    }

    // f16 round-trip checks (normal, zero, subnormal, inf, NaN).
    assert(ditch::quant::f16_to_f32(ditch::quant::f32_to_f16(0.0f)) == 0.0f);
    assert(std::fabs(ditch::quant::f16_to_f32(ditch::quant::f32_to_f16(1.5f)) - 1.5f) < 1e-4f);
    assert(std::fabs(ditch::quant::f16_to_f32(ditch::quant::f32_to_f16(-3.25f)) + 3.25f) < 1e-3f);
    assert(std::isinf(ditch::quant::f16_to_f32(ditch::quant::f32_to_f16(100000.0f))));
    assert(std::isnan(ditch::quant::f16_to_f32(ditch::quant::f32_to_f16(NAN))));
    float sub = ditch::quant::f16_to_f32(1u);
    assert(sub > 0.0f && sub < 1e-4f);

    // GgufBlockQ8_0 (34B) & GgufBlockQ4_0 (18B) AVX2 vs scalar parity.
    std::vector<ditch::quant::GgufBlockQ8_0> gq8(4);
    std::vector<ditch::quant::GgufBlockQ4_0> gq4(4);
    for (size_t blk = 0; blk < 4; ++blk) {
        gq8[blk].d = ditch::quant::f32_to_f16(q8[blk].scale);
        std::copy(std::begin(q8[blk].qs), std::end(q8[blk].qs), std::begin(gq8[blk].qs));
        gq4[blk].d = ditch::quant::f32_to_f16(q4[blk].scale);
        std::copy(std::begin(q4[blk].qs), std::end(q4[blk].qs), std::begin(gq4[blk].qs));
    }
    float gq8_ref = ditch::quant::dot_gguf_q8_0_f32(gq8.data(), b.data(), gq8.size());
    float gq8_disp = ditch::backends::cpu_dot_gguf_q8_0_f32_dispatch(gq8.data(), b.data(), gq8.size());
    assert(std::fabs(gq8_ref - gq8_disp) < 1e-3f);

    float gq4_ref = ditch::quant::dot_gguf_q4_0_f32(gq4.data(), b.data(), gq4.size());
    float gq4_disp = ditch::backends::cpu_dot_gguf_q4_0_f32_dispatch(gq4.data(), b.data(), gq4.size());
    assert(std::fabs(gq4_ref - gq4_disp) < 1e-3f);

    // Q4_K / Q6_K / Q8_K dequantize & dot parity.
    std::vector<float> b256(256, 1.0f);
    std::vector<float> dq256(256, 0.0f);

    ditch::quant::GgufBlockQ4_K q4k{};
    q4k.d = ditch::quant::f32_to_f16(0.5f);
    q4k.dmin = ditch::quant::f32_to_f16(0.25f);
    for (int i = 0; i < 4; ++i) q4k.scales[i] = 2;
    for (int i = 0; i < 128; ++i) q4k.qs[i] = 0x32;
    ditch::quant::dequantize_q4_k(&q4k, 1, dq256.data());
    float q4k_sum = 0.0f;
    for (float v : dq256) q4k_sum += v;
    assert(std::fabs(ditch::quant::dot_q4_k_f32(&q4k, b256.data(), 1) - q4k_sum) < 1e-3f);

    ditch::quant::GgufBlockQ6_K q6k{};
    q6k.d = ditch::quant::f32_to_f16(0.125f);
    for (int i = 0; i < 16; ++i) q6k.scales[i] = 2;
    for (int i = 0; i < 128; ++i) q6k.ql[i] = 0x11;
    ditch::quant::dequantize_q6_k(&q6k, 1, dq256.data());
    float q6k_sum = 0.0f;
    for (float v : dq256) q6k_sum += v;
    assert(std::fabs(ditch::quant::dot_q6_k_f32(&q6k, b256.data(), 1) - q6k_sum) < 1e-3f);

    ditch::quant::GgufBlockQ8_K q8k{};
    q8k.d = 0.25f;
    for (int i = 0; i < 256; ++i) q8k.qs[i] = static_cast<int8_t>((i % 15) - 7);
    float q8k_ref = ditch::quant::dot_q8_k_f32(&q8k, b256.data(), 1);
    float q8k_disp = ditch::backends::cpu_dot_q8_k_f32_dispatch(&q8k, b256.data(), 1);
    assert(std::fabs(q8k_ref - q8k_disp) < 1e-3f);

    // recommended_threads across power modes and physical core counts.
    for (uint32_t cores : {1u, 2u, 4u, 8u, 16u}) {
        uint32_t perf = ditch::backends::recommended_threads(cores, DITCH_POWER_PERFORMANCE);
        uint32_t bal = ditch::backends::recommended_threads(cores, DITCH_POWER_BALANCED);
        uint32_t bat = ditch::backends::recommended_threads(cores, DITCH_POWER_BATTERY);
        uint32_t quiet = ditch::backends::recommended_threads(cores, DITCH_POWER_QUIET);
        assert(perf == cores);
        assert(perf >= bal && bal >= bat && bat >= quiet && quiet >= 1u);
    }

    // Cost-aware NPU offload decision + bottleneck classification.
    ditch::backends::npu::NpuPluginDescriptor npu;
    assert(!npu.should_offload(ditch::graph::OpKind::MatMul, 10.0, 100, 100.0));
    npu.available = true;
    npu.supported_ops_mask = 1u << static_cast<uint32_t>(ditch::graph::OpKind::MatMul);
    npu.transfer_cost_ns_per_byte = 0.5;
    npu.sync_overhead_ns = 10.0;
    assert(npu.should_offload(ditch::graph::OpKind::MatMul, 20.0, 40, 100.0));
    assert(!npu.should_offload(ditch::graph::OpKind::MatMul, 20.0, 400, 100.0));

    ditch::runtime::StageTimings tm{500, 100, 200, 0, 50};
    assert(std::string(tm.classify_bottleneck()) == "storage-bound");

    float bf_round = ditch::quant::bf16_to_f32(ditch::quant::f32_to_bf16(3.25f));
    assert(std::fabs(bf_round - 3.25f) < 0.05f);

    std::vector<float> w(n, 1.0f), out(n, 0.0f);
    ditch::backends::cpu_rmsnorm(a.data(), w.data(), out.data(), n, 1e-5f);
    float sum_sq = 0.0f;
    for (float v : out) sum_sq += v * v;
    assert(std::fabs(sum_sq / static_cast<float>(n) - 1.0f) < 1e-3f);

    ditch::backends::cpu_swiglu(a.data(), b.data(), out.data(), n);
    assert(std::isfinite(out[0]) && std::isfinite(out[n - 1]));

    // Q4_K / Q6_K AVX2 vs scalar parity (varied scales and nibbles).
    for (int i = 0; i < 12; ++i) q4k.scales[i] = static_cast<uint8_t>((i * 7 + 3) & 0xFF);
    for (int i = 0; i < 128; ++i) q4k.qs[i] = static_cast<uint8_t>((i * 13 + 5) & 0xFF);
    for (int i = 0; i < 256; ++i) b256[i] = std::sin(static_cast<float>(i) * 0.11f);
    float q4k_ref = ditch::quant::dot_q4_k_f32(&q4k, b256.data(), 1);
    float q4k_disp = ditch::backends::cpu_dot_q4_k_f32_dispatch(&q4k, b256.data(), 1);
    assert(std::fabs(q4k_ref - q4k_disp) < 1e-2f);

    for (int i = 0; i < 16; ++i) q6k.scales[i] = static_cast<int8_t>((i % 9) - 4);
    for (int i = 0; i < 128; ++i) q6k.ql[i] = static_cast<uint8_t>((i * 17 + 1) & 0xFF);
    for (int i = 0; i < 64; ++i) q6k.qh[i] = static_cast<uint8_t>((i * 29 + 3) & 0xFF);
    float q6k_ref = ditch::quant::dot_q6_k_f32(&q6k, b256.data(), 1);
    float q6k_disp = ditch::backends::cpu_dot_q6_k_f32_dispatch(&q6k, b256.data(), 1);
    assert(std::fabs(q6k_ref - q6k_disp) < 1e-2f);

#if defined(DITCH_HAS_AVX2)
    float q4k_avx = ditch::backends::cpu_dot_q4_k_f32_avx2(&q4k, b256.data(), 1);
    float q6k_avx = ditch::backends::cpu_dot_q6_k_f32_avx2(&q6k, b256.data(), 1);
    assert(std::fabs(q4k_ref - q4k_avx) < 1e-2f);
    assert(std::fabs(q6k_ref - q6k_avx) < 1e-2f);

    std::vector<float> rms_avx(n, 0.0f);
    ditch::backends::cpu_rmsnorm_avx2(a.data(), w.data(), rms_avx.data(), n, 1e-5f);
    ditch::backends::cpu_rmsnorm(a.data(), w.data(), out.data(), n, 1e-5f);
    for (size_t i = 0; i < n; ++i) {
        assert(std::fabs(rms_avx[i] - out[i]) < 1e-5f);
    }
#endif

    // RoPE precomputed table parity with cpu_rope.
    const size_t head_dim = 16;
    const uint32_t max_pos = 8;
    std::vector<float> cos_tab(max_pos * (head_dim / 2));
    std::vector<float> sin_tab(max_pos * (head_dim / 2));
    ditch::backends::cpu_rope_precompute(head_dim, max_pos, 10000.0f, cos_tab.data(), sin_tab.data());
    std::vector<float> qk_ref(head_dim), qk_tab(head_dim);
    for (size_t i = 0; i < head_dim; ++i) qk_ref[i] = qk_tab[i] = static_cast<float>(i + 1) * 0.25f;
    ditch::backends::cpu_rope(qk_ref.data(), head_dim, 5, 10000.0f);
    ditch::backends::cpu_rope_apply_table(qk_tab.data(), head_dim, 5, cos_tab.data(), sin_tab.data());
    for (size_t i = 0; i < head_dim; ++i) {
        assert(std::fabs(qk_ref[i] - qk_tab[i]) < 1e-6f);
    }

    // GeGLU parity against reference formula.
    std::vector<float> ge_out(4, 0.0f), ge_gate{0.0f, 1.0f, -1.0f, 2.0f}, ge_up{1.0f, 2.0f, 3.0f, 0.5f};
    ditch::backends::cpu_geglu(ge_gate.data(), ge_up.data(), ge_out.data(), 4);
    assert(std::fabs(ge_out[0]) < 1e-6f);
    assert(ge_out[1] > 1.5f && ge_out[1] < 1.8f);
    assert(ge_out[2] < 0.0f && ge_out[2] > -0.6f);
    assert(std::isfinite(ge_out[3]));

    // Softmax sums to 1 and preserves argmax, handles large offsets.
    std::vector<float> sm_in{1000.0f, 1002.0f, 1001.0f}, sm_out(3, 0.0f);
    ditch::backends::cpu_softmax_f32(sm_in.data(), sm_out.data(), 3);
    float sm_sum = sm_out[0] + sm_out[1] + sm_out[2];
    assert(std::fabs(sm_sum - 1.0f) < 1e-5f);
    assert(sm_out[1] > sm_out[2] && sm_out[2] > sm_out[0]);

    // Conv1D depthwise causal step shifts state and applies bias.
    std::vector<float> conv_state(2 * 3, 0.0f);
    std::vector<float> conv_wt{1.0f, 2.0f, 3.0f, 0.5f, 0.5f, 1.0f};
    std::vector<float> conv_bias{0.1f, -0.1f};
    std::vector<float> conv_in1{1.0f, 2.0f}, conv_in2{2.0f, 4.0f}, conv_out(2, 0.0f);
    ditch::backends::cpu_conv1d_step(conv_in1.data(), conv_state.data(), conv_wt.data(), conv_bias.data(), conv_out.data(), 2, 3);
    assert(std::fabs(conv_out[0] - (3.0f + 0.1f)) < 1e-5f);
    assert(std::fabs(conv_out[1] - (2.0f - 0.1f)) < 1e-5f);
    ditch::backends::cpu_conv1d_step(conv_in2.data(), conv_state.data(), conv_wt.data(), conv_bias.data(), conv_out.data(), 2, 3);
    assert(std::fabs(conv_out[0] - (2.0f * 1.0f + 3.0f * 2.0f + 0.1f)) < 1e-5f);
    assert(std::fabs(conv_out[1] - (0.5f * 2.0f + 1.0f * 4.0f - 0.1f)) < 1e-5f);

    // SSM selective scan step updates recurrent state cleanly.
    std::vector<float> ssm_x{1.0f, -0.5f};
    std::vector<float> ssm_dt{0.1f, 0.2f};
    std::vector<float> ssm_A{-1.0f, -2.0f, -1.0f, -2.0f};
    std::vector<float> ssm_B{0.5f, 1.0f};
    std::vector<float> ssm_C{1.0f, 0.5f};
    std::vector<float> ssm_D{0.25f, 0.5f};
    std::vector<float> ssm_state(4, 0.0f), ssm_out(2, 0.0f);
    ditch::backends::cpu_ssm_selective_scan_step(
        ssm_x.data(), ssm_dt.data(), ssm_A.data(), ssm_B.data(), ssm_C.data(), ssm_D.data(),
        ssm_state.data(), ssm_out.data(), 2, 2
    );
    assert(std::fabs(ssm_state[0] - 0.05f) < 1e-6f);
    assert(std::fabs(ssm_state[1] - 0.10f) < 1e-6f);
    assert(std::fabs(ssm_out[0] - (0.25f + 0.05f * 1.0f + 0.10f * 0.5f)) < 1e-5f);
    return 0;
}
