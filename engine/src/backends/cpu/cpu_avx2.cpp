#include "backends/backends.hpp"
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

} // namespace ditch::backends
