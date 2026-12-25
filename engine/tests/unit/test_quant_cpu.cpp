#include "backends/backends.hpp"
#include "backends/cpu/thread_pool.hpp"
#include "backends/npu/npu_plugin.hpp"
#include "quant/quant.hpp"
#include "runtime/scheduler.hpp"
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

    // Reusable thread pool correctness.
    ditch::backends::cpu::ThreadPool pool(4);
    std::vector<float> squares(64, 0.0f);
    pool.parallel_for(0, squares.size(), [&](size_t s, size_t e) {
        for (size_t i = s; i < e; ++i) squares[i] = static_cast<float>(i * i);
    });
    assert(squares[10] == 100.0f && squares[63] == 3969.0f);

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
    return 0;
}
