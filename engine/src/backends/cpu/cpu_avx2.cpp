#include "backends/backends.hpp"
#include "quant/quant.hpp"
#include <cmath>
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

static inline void get_scale_min_k4_avx2(int j, const uint8_t* q, uint8_t& d, uint8_t& m) noexcept {
    if (j < 4) {
        d = static_cast<uint8_t>(q[j] & 63);
        m = static_cast<uint8_t>(q[j + 4] & 63);
    } else {
        d = static_cast<uint8_t>((q[j + 4] & 0xF) | ((q[j - 4] >> 6) << 4));
        m = static_cast<uint8_t>((q[j + 4] >> 4) | ((q[j] >> 6) << 4));
    }
}

float cpu_dot_q4_k_f32_avx2(const quant::GgufBlockQ4_K* a, const float* b, size_t n_blocks) noexcept {
    const __m256i mask = _mm256_set1_epi32(0x0F);
    float total = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = quant::f16_to_f32(a[blk].d);
        const float min_val = quant::f16_to_f32(a[blk].dmin);
        const uint8_t* q = a[blk].qs;
        const float* bp = b + blk * 256;
        __m256 acc = _mm256_setzero_ps();
        int is = 0;
        for (int j = 0; j < 256; j += 64) {
            uint8_t sc = 0, m = 0;
            get_scale_min_k4_avx2(is + 0, a[blk].scales, sc, m);
            const __m256 vd1 = _mm256_set1_ps(d * static_cast<float>(sc));
            const __m256 vm1 = _mm256_set1_ps(min_val * static_cast<float>(m));
            get_scale_min_k4_avx2(is + 1, a[blk].scales, sc, m);
            const __m256 vd2 = _mm256_set1_ps(d * static_cast<float>(sc));
            const __m256 vm2 = _mm256_set1_ps(min_val * static_cast<float>(m));
            for (int l = 0; l < 32; l += 8) {
                __m128i raw = _mm_loadl_epi64(reinterpret_cast<const __m128i*>(q + l));
                __m256i u32 = _mm256_cvtepu8_epi32(raw);
                __m256 qlo = _mm256_cvtepi32_ps(_mm256_and_si256(u32, mask));
                __m256 qhi = _mm256_cvtepi32_ps(_mm256_and_si256(_mm256_srli_epi32(u32, 4), mask));
                __m256 w1 = _mm256_fmsub_ps(vd1, qlo, vm1);
                __m256 w2 = _mm256_fmsub_ps(vd2, qhi, vm2);
                acc = _mm256_fmadd_ps(w1, _mm256_loadu_ps(bp + j + l), acc);
                acc = _mm256_fmadd_ps(w2, _mm256_loadu_ps(bp + j + 32 + l), acc);
            }
            q += 32;
            is += 2;
        }
        total += hsum_ps(acc);
    }
    return total;
}

float cpu_dot_q6_k_f32_avx2(const quant::GgufBlockQ6_K* a, const float* b, size_t n_blocks) noexcept {
    const __m256i mask4 = _mm256_set1_epi32(0x0F);
    const __m256i mask2 = _mm256_set1_epi32(0x03);
    const __m256i bias = _mm256_set1_epi32(32);
    float total = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = quant::f16_to_f32(a[blk].d);
        const uint8_t* ql = a[blk].ql;
        const uint8_t* qh = a[blk].qh;
        const int8_t* sc = a[blk].scales;
        const float* bp = b + blk * 256;
        __m256 acc = _mm256_setzero_ps();
        for (int n = 0; n < 256; n += 128) {
            for (int l = 0; l < 32; l += 8) {
                const int is = l / 16;
                __m256i ql0 = _mm256_cvtepu8_epi32(_mm_loadl_epi64(reinterpret_cast<const __m128i*>(ql + l)));
                __m256i ql1 = _mm256_cvtepu8_epi32(_mm_loadl_epi64(reinterpret_cast<const __m128i*>(ql + l + 32)));
                __m256i qhi = _mm256_cvtepu8_epi32(_mm_loadl_epi64(reinterpret_cast<const __m128i*>(qh + l)));

                __m256i q1 = _mm256_sub_epi32(_mm256_or_si256(_mm256_and_si256(ql0, mask4), _mm256_slli_epi32(_mm256_and_si256(qhi, mask2), 4)), bias);
                __m256i q2 = _mm256_sub_epi32(_mm256_or_si256(_mm256_and_si256(ql1, mask4), _mm256_slli_epi32(_mm256_and_si256(_mm256_srli_epi32(qhi, 2), mask2), 4)), bias);
                __m256i q3 = _mm256_sub_epi32(_mm256_or_si256(_mm256_and_si256(_mm256_srli_epi32(ql0, 4), mask4), _mm256_slli_epi32(_mm256_and_si256(_mm256_srli_epi32(qhi, 4), mask2), 4)), bias);
                __m256i q4 = _mm256_sub_epi32(_mm256_or_si256(_mm256_and_si256(_mm256_srli_epi32(ql1, 4), mask4), _mm256_slli_epi32(_mm256_and_si256(_mm256_srli_epi32(qhi, 6), mask2), 4)), bias);

                __m256 s0 = _mm256_set1_ps(d * static_cast<float>(sc[is + 0]));
                __m256 s2 = _mm256_set1_ps(d * static_cast<float>(sc[is + 2]));
                __m256 s4 = _mm256_set1_ps(d * static_cast<float>(sc[is + 4]));
                __m256 s6 = _mm256_set1_ps(d * static_cast<float>(sc[is + 6]));

                acc = _mm256_fmadd_ps(_mm256_mul_ps(s0, _mm256_cvtepi32_ps(q1)), _mm256_loadu_ps(bp + l + 0), acc);
                acc = _mm256_fmadd_ps(_mm256_mul_ps(s2, _mm256_cvtepi32_ps(q2)), _mm256_loadu_ps(bp + l + 32), acc);
                acc = _mm256_fmadd_ps(_mm256_mul_ps(s4, _mm256_cvtepi32_ps(q3)), _mm256_loadu_ps(bp + l + 64), acc);
                acc = _mm256_fmadd_ps(_mm256_mul_ps(s6, _mm256_cvtepi32_ps(q4)), _mm256_loadu_ps(bp + l + 96), acc);
            }
            bp += 128;
            ql += 64;
            qh += 32;
            sc += 8;
        }
        total += hsum_ps(acc);
    }
    return total;
}

void cpu_rmsnorm_avx2(const float* x, const float* weight, float* out, size_t n, float eps) noexcept {
    if (n == 0) return;
    __m256 ss_vec = _mm256_setzero_ps();
    size_t i = 0;
    for (; i + 8 <= n; i += 8) {
        __m256 vx = _mm256_loadu_ps(x + i);
        ss_vec = _mm256_fmadd_ps(vx, vx, ss_vec);
    }
    float ss = hsum_ps(ss_vec);
    for (; i < n; ++i) {
        ss += x[i] * x[i];
    }
    const float inv = 1.0f / std::sqrt(ss / static_cast<float>(n) + eps);
    const __m256 vinv = _mm256_set1_ps(inv);
    i = 0;
    for (; i + 8 <= n; i += 8) {
        __m256 vx = _mm256_loadu_ps(x + i);
        __m256 vw = _mm256_loadu_ps(weight + i);
        _mm256_storeu_ps(out + i, _mm256_mul_ps(_mm256_mul_ps(vx, vinv), vw));
    }
    for (; i < n; ++i) {
        out[i] = x[i] * inv * weight[i];
    }
}

} // namespace ditch::backends
