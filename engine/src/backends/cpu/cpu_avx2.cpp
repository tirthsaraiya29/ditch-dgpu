#include "backends/backends.hpp"
#include "quant/quant.hpp"
#include <immintrin.h>

namespace ditch::backends {

namespace {

inline float hsum_ps(__m256 v) noexcept {
    __m128 lo = _mm256_castps256_ps128(v);
    __m128 hi = _mm256_extractf128_ps(v, 1);
    __m128 sum = _mm_add_ps(lo, hi);
    __m128 shuf = _mm_movehdup_ps(sum);
    sum = _mm_add_ps(sum, shuf);
    shuf = _mm_movehl_ps(shuf, sum);
    sum = _mm_add_ss(sum, shuf);
    return _mm_cvtss_f32(sum);
}

inline float dot_q8_block_avx2(const int8_t* qs, const float* bp) noexcept {
    __m256 acc = _mm256_setzero_ps();
    for (size_t i = 0; i < 32; i += 8) {
        __m128i qi = _mm_loadl_epi64(reinterpret_cast<const __m128i*>(qs + i));
        __m256i q32 = _mm256_cvtepi8_epi32(qi);
        __m256 qf = _mm256_cvtepi32_ps(q32);
        __m256 bf = _mm256_loadu_ps(bp + i);
        acc = _mm256_fmadd_ps(qf, bf, acc);
    }
    return hsum_ps(acc);
}

inline float dot_q4_block_avx2(const uint8_t* qs, const float* bp) noexcept {
    const __m256i mask = _mm256_set1_epi32(0x0F);
    const __m256i bias = _mm256_set1_epi32(8);
    __m256 acc = _mm256_setzero_ps();
    for (size_t i = 0; i < 16; i += 8) {
        __m128i raw = _mm_loadl_epi64(reinterpret_cast<const __m128i*>(qs + i));
        __m256i u32 = _mm256_cvtepu8_epi32(raw);
        __m256i q0 = _mm256_sub_epi32(_mm256_and_si256(u32, mask), bias);
        __m256i q1 = _mm256_sub_epi32(_mm256_and_si256(_mm256_srli_epi32(u32, 4), mask), bias);
        acc = _mm256_fmadd_ps(_mm256_cvtepi32_ps(q0), _mm256_loadu_ps(bp + i), acc);
        acc = _mm256_fmadd_ps(_mm256_cvtepi32_ps(q1), _mm256_loadu_ps(bp + i + 16), acc);
    }
    return hsum_ps(acc);
}

} // namespace

float cpu_dot_f32_avx2(const float* a, const float* b, size_t n) noexcept {
    __m256 acc = _mm256_setzero_ps();
    size_t i = 0;
    for (; i + 8 <= n; i += 8) {
        __m256 va = _mm256_loadu_ps(a + i);
        __m256 vb = _mm256_loadu_ps(b + i);
        acc = _mm256_fmadd_ps(va, vb, acc);
    }
    float sum = hsum_ps(acc);
    for (; i < n; ++i) {
        sum += a[i] * b[i];
    }
    return sum;
}

float cpu_dot_q8_0_f32_avx2(const quant::BlockQ8_0* a, const float* b, size_t n_blocks) noexcept {
    float total = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        total += dot_q8_block_avx2(a[blk].qs, b + blk * 32) * a[blk].scale;
    }
    return total;
}

float cpu_dot_q4_0_f32_avx2(const quant::BlockQ4_0* a, const float* b, size_t n_blocks) noexcept {
    float total = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        total += dot_q4_block_avx2(a[blk].qs, b + blk * 32) * a[blk].scale;
    }
    return total;
}

float cpu_dot_gguf_q8_0_f32_avx2(const quant::GgufBlockQ8_0* a, const float* b, size_t n_blocks) noexcept {
    float total = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        total += dot_q8_block_avx2(a[blk].qs, b + blk * 32) * quant::f16_to_f32(a[blk].d);
    }
    return total;
}

float cpu_dot_gguf_q4_0_f32_avx2(const quant::GgufBlockQ4_0* a, const float* b, size_t n_blocks) noexcept {
    float total = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        total += dot_q4_block_avx2(a[blk].qs, b + blk * 32) * quant::f16_to_f32(a[blk].d);
    }
    return total;
}

float cpu_dot_q8_k_f32_avx2(const quant::GgufBlockQ8_K* a, const float* b, size_t n_blocks) noexcept {
    float total = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        __m256 acc = _mm256_setzero_ps();
        const int8_t* qs = a[blk].qs;
        const float* bp = b + blk * 256;
        for (size_t i = 0; i < 256; i += 8) {
            __m128i qi = _mm_loadl_epi64(reinterpret_cast<const __m128i*>(qs + i));
            __m256i q32 = _mm256_cvtepi8_epi32(qi);
            acc = _mm256_fmadd_ps(_mm256_cvtepi32_ps(q32), _mm256_loadu_ps(bp + i), acc);
        }
        total += hsum_ps(acc) * a[blk].d;
    }
    return total;
}

} // namespace ditch::backends
