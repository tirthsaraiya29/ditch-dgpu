#include "backends/backends.hpp"
#include "quant/quant.hpp"
#include <immintrin.h>

namespace ditch::backends {

float cpu_dot_f32_avx2(const float* a, const float* b, size_t n) noexcept {
    __m256 acc = _mm256_setzero_ps();
    size_t i = 0;
    for (; i + 8 <= n; i += 8) {
        __m256 va = _mm256_loadu_ps(a + i);
        __m256 vb = _mm256_loadu_ps(b + i);
        acc = _mm256_fmadd_ps(va, vb, acc);
    }
    alignas(32) float buf[8]{};
    _mm256_store_ps(buf, acc);
    float sum = buf[0] + buf[1] + buf[2] + buf[3] + buf[4] + buf[5] + buf[6] + buf[7];
    for (; i < n; ++i) {
        sum += a[i] * b[i];
    }
    return sum;
}

float cpu_dot_q8_0_f32_avx2(const quant::BlockQ8_0* a, const float* b, size_t n_blocks) noexcept {
    float total = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        __m256 acc = _mm256_setzero_ps();
        const int8_t* qs = a[blk].qs;
        const float* bp = b + blk * 32;
        for (size_t i = 0; i < 32; i += 8) {
            __m128i qi = _mm_loadl_epi64(reinterpret_cast<const __m128i*>(qs + i));
            __m256i q32 = _mm256_cvtepi8_epi32(qi);
            __m256 qf = _mm256_cvtepi32_ps(q32);
            __m256 bf = _mm256_loadu_ps(bp + i);
            acc = _mm256_fmadd_ps(qf, bf, acc);
        }
        alignas(32) float buf[8]{};
        _mm256_store_ps(buf, acc);
        float block_sum = buf[0] + buf[1] + buf[2] + buf[3] + buf[4] + buf[5] + buf[6] + buf[7];
        total += block_sum * a[blk].scale;
    }
    return total;
}

float cpu_dot_q4_0_f32_avx2(const quant::BlockQ4_0* a, const float* b, size_t n_blocks) noexcept {
    float total = 0.0f;
    const __m256i mask = _mm256_set1_epi32(0x0F);
    const __m256i bias = _mm256_set1_epi32(8);
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        __m256 acc = _mm256_setzero_ps();
        const uint8_t* qs = a[blk].qs;
        const float* bp = b + blk * 32;
        for (size_t i = 0; i < 16; i += 8) {
            __m128i raw = _mm_loadl_epi64(reinterpret_cast<const __m128i*>(qs + i));
            __m256i u32 = _mm256_cvtepu8_epi32(raw);
            __m256i q0 = _mm256_sub_epi32(_mm256_and_si256(u32, mask), bias);
            __m256i q1 = _mm256_sub_epi32(_mm256_and_si256(_mm256_srli_epi32(u32, 4), mask), bias);
            acc = _mm256_fmadd_ps(_mm256_cvtepi32_ps(q0), _mm256_loadu_ps(bp + i), acc);
            acc = _mm256_fmadd_ps(_mm256_cvtepi32_ps(q1), _mm256_loadu_ps(bp + i + 16), acc);
        }
        alignas(32) float buf[8]{};
        _mm256_store_ps(buf, acc);
        float block_sum = buf[0] + buf[1] + buf[2] + buf[3] + buf[4] + buf[5] + buf[6] + buf[7];
        total += block_sum * a[blk].scale;
    }
    return total;
}

} // namespace ditch::backends
