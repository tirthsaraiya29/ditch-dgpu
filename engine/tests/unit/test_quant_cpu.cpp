#include "backends/backends.hpp"
#include "quant/quant.hpp"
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
    float q8_dot = ditch::quant::dot_q8_0_f32(q8.data(), b.data(), q8.size());
    assert(std::fabs(ref_dot - q8_dot) < 0.15f);

    std::vector<ditch::quant::BlockQ4_0> q4;
    ditch::quant::quantize_q4_0(a.data(), n, q4);
    float q4_dot = ditch::quant::dot_q4_0_f32(q4.data(), b.data(), q4.size());
    assert(std::fabs(ref_dot - q4_dot) < 2.0f);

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
