#pragma once

#include "ditch_engine.h"
#include "quant/quant.hpp"
#include <cstddef>
#include <cstdint>
#include <string>

namespace ditch::backends {

struct BackendCapabilities {
    ditch_backend_kind_t kind = DITCH_BACKEND_CPU;
    std::string device_name;
    bool available = false;
    bool shared_memory = true;
    uint64_t reported_memory_bytes = 0;
    std::string notes;
};

// CPU backend kernels (runtime-dispatched AVX2 when compiled & supported, scalar fallback always).
float cpu_dot_f32_scalar(const float* a, const float* b, size_t n) noexcept;
float cpu_dot_f32_dispatch(const float* a, const float* b, size_t n) noexcept;
float cpu_dot_q8_0_f32_dispatch(const quant::BlockQ8_0* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_q4_0_f32_dispatch(const quant::BlockQ4_0* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_gguf_q8_0_f32_dispatch(const quant::GgufBlockQ8_0* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_gguf_q4_0_f32_dispatch(const quant::GgufBlockQ4_0* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_q4_k_f32_dispatch(const quant::GgufBlockQ4_K* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_q6_k_f32_dispatch(const quant::GgufBlockQ6_K* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_q8_k_f32_dispatch(const quant::GgufBlockQ8_K* a, const float* b, size_t n_blocks) noexcept;
void cpu_rmsnorm(const float* x, const float* weight, float* out, size_t n, float eps) noexcept;
void cpu_softmax_f32(const float* x, float* out, size_t n) noexcept;
void cpu_rope(float* qk, size_t head_dim, uint32_t pos, float theta_base) noexcept;
void cpu_rope_precompute(size_t head_dim, uint32_t max_pos, float theta_base, float* cos_table, float* sin_table) noexcept;
void cpu_rope_apply_table(float* qk, size_t head_dim, uint32_t pos, const float* cos_table, const float* sin_table) noexcept;
void cpu_rope_apply_table_interleaved(float* qk, size_t head_dim, uint32_t pos, const float* cos_table, const float* sin_table) noexcept;
void cpu_swiglu(const float* gate, const float* up, float* out, size_t n) noexcept;
void cpu_geglu(const float* gate, const float* up, float* out, size_t n) noexcept;
void cpu_conv1d_step(const float* input, float* state, const float* weight, const float* bias, float* out, size_t channels, size_t kernel_size) noexcept;
void cpu_ssm_selective_scan_step(const float* x, const float* dt, const float* A, const float* B, const float* C, const float* D, float* state, float* out, size_t d_inner, size_t d_state) noexcept;
void cpu_matmul_f32(const float* a, const float* b, float* c, size_t m, size_t n, size_t k) noexcept;

#if defined(DITCH_HAS_AVX2)
float cpu_dot_f32_avx2(const float* a, const float* b, size_t n) noexcept;
float cpu_dot_q8_0_f32_avx2(const quant::BlockQ8_0* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_q4_0_f32_avx2(const quant::BlockQ4_0* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_gguf_q8_0_f32_avx2(const quant::GgufBlockQ8_0* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_gguf_q4_0_f32_avx2(const quant::GgufBlockQ4_0* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_q4_k_f32_avx2(const quant::GgufBlockQ4_K* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_q6_k_f32_avx2(const quant::GgufBlockQ6_K* a, const float* b, size_t n_blocks) noexcept;
float cpu_dot_q8_k_f32_avx2(const quant::GgufBlockQ8_K* a, const float* b, size_t n_blocks) noexcept;
void cpu_rmsnorm_avx2(const float* x, const float* weight, float* out, size_t n, float eps) noexcept;
#endif

BackendCapabilities probe_cpu() noexcept;
BackendCapabilities probe_vulkan() noexcept;
BackendCapabilities probe_mlx() noexcept;
BackendCapabilities probe_npu() noexcept;

uint32_t recommended_threads(uint32_t logical_cores, ditch_power_mode_t mode) noexcept;

} // namespace ditch::backends
