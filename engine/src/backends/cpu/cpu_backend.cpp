#include "backends/backends.hpp"
#include "core/core.hpp"
#include <algorithm>
#include <cmath>

namespace ditch::backends {

float cpu_dot_f32_scalar(const float* a, const float* b, size_t n) noexcept {
    float acc = 0.0f;
    for (size_t i = 0; i < n; ++i) {
        acc += a[i] * b[i];
    }
    return acc;
}

float cpu_dot_f32_dispatch(const float* a, const float* b, size_t n) noexcept {
#if defined(DITCH_HAS_AVX2)
    static const bool use_avx2 = core::probe_hardware().has_avx2;
    if (use_avx2 && n >= 8) {
        return cpu_dot_f32_avx2(a, b, n);
    }
#endif
    return cpu_dot_f32_scalar(a, b, n);
}

float cpu_dot_q8_0_f32_dispatch(const quant::BlockQ8_0* a, const float* b, size_t n_blocks) noexcept {
#if defined(DITCH_HAS_AVX2)
    static const bool use_avx2 = core::probe_hardware().has_avx2;
    if (use_avx2 && n_blocks > 0) {
        return cpu_dot_q8_0_f32_avx2(a, b, n_blocks);
    }
#endif
    return quant::dot_q8_0_f32(a, b, n_blocks);
}

float cpu_dot_q4_0_f32_dispatch(const quant::BlockQ4_0* a, const float* b, size_t n_blocks) noexcept {
#if defined(DITCH_HAS_AVX2)
    static const bool use_avx2 = core::probe_hardware().has_avx2;
    if (use_avx2 && n_blocks > 0) {
        return cpu_dot_q4_0_f32_avx2(a, b, n_blocks);
    }
#endif
    return quant::dot_q4_0_f32(a, b, n_blocks);
}

float cpu_dot_gguf_q8_0_f32_dispatch(const quant::GgufBlockQ8_0* a, const float* b, size_t n_blocks) noexcept {
#if defined(DITCH_HAS_AVX2)
    static const bool use_avx2 = core::probe_hardware().has_avx2;
    if (use_avx2 && n_blocks > 0) {
        return cpu_dot_gguf_q8_0_f32_avx2(a, b, n_blocks);
    }
#endif
    return quant::dot_gguf_q8_0_f32(a, b, n_blocks);
}

float cpu_dot_gguf_q4_0_f32_dispatch(const quant::GgufBlockQ4_0* a, const float* b, size_t n_blocks) noexcept {
#if defined(DITCH_HAS_AVX2)
    static const bool use_avx2 = core::probe_hardware().has_avx2;
    if (use_avx2 && n_blocks > 0) {
        return cpu_dot_gguf_q4_0_f32_avx2(a, b, n_blocks);
    }
#endif
    return quant::dot_gguf_q4_0_f32(a, b, n_blocks);
}

float cpu_dot_q4_k_f32_dispatch(const quant::GgufBlockQ4_K* a, const float* b, size_t n_blocks) noexcept {
#if defined(DITCH_HAS_AVX2)
    static const bool use_avx2 = core::probe_hardware().has_avx2;
    if (use_avx2 && n_blocks > 0) {
        return cpu_dot_q4_k_f32_avx2(a, b, n_blocks);
    }
#endif
    return quant::dot_q4_k_f32(a, b, n_blocks);
}

float cpu_dot_q6_k_f32_dispatch(const quant::GgufBlockQ6_K* a, const float* b, size_t n_blocks) noexcept {
#if defined(DITCH_HAS_AVX2)
    static const bool use_avx2 = core::probe_hardware().has_avx2;
    if (use_avx2 && n_blocks > 0) {
        return cpu_dot_q6_k_f32_avx2(a, b, n_blocks);
    }
#endif
    return quant::dot_q6_k_f32(a, b, n_blocks);
}

float cpu_dot_q8_k_f32_dispatch(const quant::GgufBlockQ8_K* a, const float* b, size_t n_blocks) noexcept {
#if defined(DITCH_HAS_AVX2)
    static const bool use_avx2 = core::probe_hardware().has_avx2;
    if (use_avx2 && n_blocks > 0) {
        return cpu_dot_q8_k_f32_avx2(a, b, n_blocks);
    }
#endif
    return quant::dot_q8_k_f32(a, b, n_blocks);
}

void cpu_rmsnorm(const float* x, const float* weight, float* out, size_t n, float eps) noexcept {
    if (n == 0) return;
#if defined(DITCH_HAS_AVX2)
    static const bool use_avx2 = core::probe_hardware().has_avx2;
    if (use_avx2 && n >= 8) {
        cpu_rmsnorm_avx2(x, weight, out, n, eps);
        return;
    }
#endif
    float ss = 0.0f;
    for (size_t i = 0; i < n; ++i) {
        ss += x[i] * x[i];
    }
    float inv = 1.0f / std::sqrt(ss / static_cast<float>(n) + eps);
    for (size_t i = 0; i < n; ++i) {
        out[i] = x[i] * inv * weight[i];
    }
}

void cpu_softmax_f32(const float* x, float* out, size_t n) noexcept {
    if (n == 0) return;
    float max_val = x[0];
    for (size_t i = 1; i < n; ++i) {
        if (x[i] > max_val) max_val = x[i];
    }
    float sum = 0.0f;
    for (size_t i = 0; i < n; ++i) {
        float e = std::exp(x[i] - max_val);
        out[i] = e;
        sum += e;
    }
    if (sum > 0.0f) {
        const float inv = 1.0f / sum;
        for (size_t i = 0; i < n; ++i) {
            out[i] *= inv;
        }
    }
}

void cpu_rope(float* qk, size_t head_dim, uint32_t pos, float theta_base) noexcept {
    size_t half = head_dim / 2;
    for (size_t i = 0; i < half; ++i) {
        float freq = std::pow(theta_base, -static_cast<float>(2 * i) / static_cast<float>(head_dim));
        float angle = static_cast<float>(pos) * freq;
        float cs = std::cos(angle);
        float sn = std::sin(angle);
        float x0 = qk[i];
        float x1 = qk[i + half];
        qk[i] = x0 * cs - x1 * sn;
        qk[i + half] = x0 * sn + x1 * cs;
    }
}

void cpu_rope_precompute(
    size_t head_dim,
    uint32_t max_pos,
    float theta_base,
    float* cos_table,
    float* sin_table
) noexcept {
    const size_t half = head_dim / 2;
    if (half == 0 || !cos_table || !sin_table) return;
    for (uint32_t pos = 0; pos < max_pos; ++pos) {
        const size_t row = static_cast<size_t>(pos) * half;
        for (size_t i = 0; i < half; ++i) {
            float freq = std::pow(theta_base, -static_cast<float>(2 * i) / static_cast<float>(head_dim));
            float angle = static_cast<float>(pos) * freq;
            cos_table[row + i] = std::cos(angle);
            sin_table[row + i] = std::sin(angle);
        }
    }
}

void cpu_rope_apply_table(
    float* qk,
    size_t head_dim,
    uint32_t pos,
    const float* cos_table,
    const float* sin_table
) noexcept {
    const size_t half = head_dim / 2;
    if (half == 0 || !qk || !cos_table || !sin_table) return;
    const size_t row = static_cast<size_t>(pos) * half;
    for (size_t i = 0; i < half; ++i) {
        const float cs = cos_table[row + i];
        const float sn = sin_table[row + i];
        const float x0 = qk[i];
        const float x1 = qk[i + half];
        qk[i] = x0 * cs - x1 * sn;
        qk[i + half] = x0 * sn + x1 * cs;
    }
}

void cpu_rope_apply_table_interleaved(
    float* qk,
    size_t head_dim,
    uint32_t pos,
    const float* cos_table,
    const float* sin_table
) noexcept {
    const size_t half = head_dim / 2;
    if (half == 0 || !qk || !cos_table || !sin_table) return;
    const size_t row = static_cast<size_t>(pos) * half;
    for (size_t i = 0; i < half; ++i) {
        const float cs = cos_table[row + i];
        const float sn = sin_table[row + i];
        const float x0 = qk[2 * i];
        const float x1 = qk[2 * i + 1];
        qk[2 * i] = x0 * cs - x1 * sn;
        qk[2 * i + 1] = x0 * sn + x1 * cs;
    }
}

void cpu_swiglu(const float* gate, const float* up, float* out, size_t n) noexcept {
    for (size_t i = 0; i < n; ++i) {
        float g = gate[i];
        float silu = g / (1.0f + std::exp(-g));
        out[i] = silu * up[i];
    }
}

void cpu_geglu(const float* gate, const float* up, float* out, size_t n) noexcept {
    constexpr float kSqrt2OverPi = 0.7978845608f;
    constexpr float kCubicCoeff = 0.044715f;
    for (size_t i = 0; i < n; ++i) {
        const float g = gate[i];
        const float inner = kSqrt2OverPi * (g + kCubicCoeff * g * g * g);
        const float gelu = 0.5f * g * (1.0f + std::tanh(inner));
        out[i] = gelu * up[i];
    }
}

void cpu_conv1d_step(
    const float* input,
    float* state,
    const float* weight,
    const float* bias,
    float* out,
    size_t channels,
    size_t kernel_size
) noexcept {
    if (channels == 0 || kernel_size == 0 || !input || !state || !weight || !out) return;
    for (size_t c = 0; c < channels; ++c) {
        float* st = state + c * kernel_size;
        const float* wt = weight + c * kernel_size;
        for (size_t k = 0; k + 1 < kernel_size; ++k) {
            st[k] = st[k + 1];
        }
        st[kernel_size - 1] = input[c];
        float acc = bias ? bias[c] : 0.0f;
        for (size_t k = 0; k < kernel_size; ++k) {
            acc += st[k] * wt[k];
        }
        out[c] = acc;
    }
}

void cpu_ssm_selective_scan_step(
    const float* x,
    const float* dt,
    const float* A,
    const float* B,
    const float* C,
    const float* D,
    float* state,
    float* out,
    size_t d_inner,
    size_t d_state
) noexcept {
    if (d_inner == 0 || d_state == 0 || !x || !dt || !A || !B || !C || !state || !out) return;
    for (size_t i = 0; i < d_inner; ++i) {
        const float xi = x[i];
        const float dti = dt[i];
        const float* Ai = A + i * d_state;
        float* si = state + i * d_state;
        float y = D ? D[i] * xi : 0.0f;
        for (size_t s = 0; s < d_state; ++s) {
            const float dA = std::exp(dti * Ai[s]);
            const float dB = dti * B[s];
            const float h = dA * si[s] + dB * xi;
            si[s] = h;
            y += h * C[s];
        }
        out[i] = y;
    }
}

void cpu_matmul_f32(const float* a, const float* b, float* c, size_t m, size_t n, size_t k) noexcept {
    for (size_t row = 0; row < m; ++row) {
        for (size_t col = 0; col < n; ++col) {
            c[row * n + col] = cpu_dot_f32_dispatch(a + row * k, b + col * k, k);
        }
    }
}

uint32_t recommended_threads(uint32_t physical_cores, ditch_power_mode_t mode) noexcept {
    uint32_t c = physical_cores == 0 ? 1u : physical_cores;
    switch (mode) {
        case DITCH_POWER_PERFORMANCE: return c;
        case DITCH_POWER_BALANCED: return std::max(1u, (c * 3u) / 4u);
        case DITCH_POWER_BATTERY: return std::max(1u, c / 2u);
        case DITCH_POWER_QUIET: return std::max(1u, c / 4u);
    }
    return std::max(1u, (c * 3u) / 4u);
}

BackendCapabilities probe_cpu() noexcept {
    auto hw = core::probe_hardware();
    BackendCapabilities caps;
    caps.kind = DITCH_BACKEND_CPU;
    caps.device_name = "CPU";
    caps.available = true;
    caps.shared_memory = true;
    caps.reported_memory_bytes = hw.total_ram_bytes;
    caps.notes = hw.has_avx512 ? "AVX-512 detected"
               : hw.has_avx2 ? "AVX2 detected"
               : hw.has_neon ? "ARM NEON detected"
               : "Scalar/SSE2";
    return caps;
}

} // namespace ditch::backends
