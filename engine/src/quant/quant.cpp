#include "quant/quant.hpp"
#include <algorithm>
#include <cmath>
#include <cstring>

namespace ditch::quant {

void quantize_q8_0(const float* src, size_t n, std::vector<BlockQ8_0>& dst) {
    size_t n_blocks = (n + 31) / 32;
    dst.assign(n_blocks, BlockQ8_0{});
    for (size_t b = 0; b < n_blocks; ++b) {
        size_t base = b * 32;
        float amax = 0.0f;
        for (size_t i = 0; i < 32; ++i) {
            float v = (base + i < n) ? src[base + i] : 0.0f;
            amax = std::max(amax, std::fabs(v));
        }
        float scale = amax / 127.0f;
        float inv = scale > 0.0f ? (1.0f / scale) : 0.0f;
        dst[b].scale = scale;
        for (size_t i = 0; i < 32; ++i) {
            float v = (base + i < n) ? src[base + i] : 0.0f;
            int q = static_cast<int>(std::lround(v * inv));
            q = std::clamp(q, -127, 127);
            dst[b].qs[i] = static_cast<int8_t>(q);
        }
    }
}

void dequantize_q8_0(const BlockQ8_0* src, size_t n_blocks, float* dst) noexcept {
    for (size_t b = 0; b < n_blocks; ++b) {
        float s = src[b].scale;
        for (size_t i = 0; i < 32; ++i) {
            dst[b * 32 + i] = static_cast<float>(src[b].qs[i]) * s;
        }
    }
}

float dot_q8_0_f32(const BlockQ8_0* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        float block_sum = 0.0f;
        const float* bp = b + blk * 32;
        for (size_t i = 0; i < 32; ++i) {
            block_sum += static_cast<float>(a[blk].qs[i]) * bp[i];
        }
        acc += block_sum * a[blk].scale;
    }
    return acc;
}

void quantize_q4_0(const float* src, size_t n, std::vector<BlockQ4_0>& dst) {
    size_t n_blocks = (n + 31) / 32;
    dst.assign(n_blocks, BlockQ4_0{});
    for (size_t b = 0; b < n_blocks; ++b) {
        size_t base = b * 32;
        float amax = 0.0f;
        for (size_t i = 0; i < 32; ++i) {
            float v = (base + i < n) ? src[base + i] : 0.0f;
            amax = std::max(amax, std::fabs(v));
        }
        float scale = amax / 7.0f;
        float inv = scale > 0.0f ? (1.0f / scale) : 0.0f;
        dst[b].scale = scale;
        for (size_t i = 0; i < 16; ++i) {
            float v0 = (base + i < n) ? src[base + i] : 0.0f;
            float v1 = (base + i + 16 < n) ? src[base + i + 16] : 0.0f;
            int q0 = std::clamp(static_cast<int>(std::lround(v0 * inv)) + 8, 0, 15);
            int q1 = std::clamp(static_cast<int>(std::lround(v1 * inv)) + 8, 0, 15);
            dst[b].qs[i] = static_cast<uint8_t>((q0 & 0x0F) | ((q1 & 0x0F) << 4));
        }
    }
}

void dequantize_q4_0(const BlockQ4_0* src, size_t n_blocks, float* dst) noexcept {
    for (size_t b = 0; b < n_blocks; ++b) {
        float s = src[b].scale;
        for (size_t i = 0; i < 16; ++i) {
            int q0 = static_cast<int>(src[b].qs[i] & 0x0F) - 8;
            int q1 = static_cast<int>(src[b].qs[i] >> 4) - 8;
            dst[b * 32 + i] = static_cast<float>(q0) * s;
            dst[b * 32 + i + 16] = static_cast<float>(q1) * s;
        }
    }
}

float dot_q4_0_f32(const BlockQ4_0* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        float block_sum = 0.0f;
        const float* bp = b + blk * 32;
        for (size_t i = 0; i < 16; ++i) {
            int q0 = static_cast<int>(a[blk].qs[i] & 0x0F) - 8;
            int q1 = static_cast<int>(a[blk].qs[i] >> 4) - 8;
            block_sum += static_cast<float>(q0) * bp[i];
            block_sum += static_cast<float>(q1) * bp[i + 16];
        }
        acc += block_sum * a[blk].scale;
    }
    return acc;
}

void dequantize_gguf_q8_0(const GgufBlockQ8_0* src, size_t n_blocks, float* dst) noexcept {
    for (size_t b = 0; b < n_blocks; ++b) {
        float s = f16_to_f32(src[b].d);
        for (size_t i = 0; i < 32; ++i) {
            dst[b * 32 + i] = static_cast<float>(src[b].qs[i]) * s;
        }
    }
}

float dot_gguf_q8_0_f32(const GgufBlockQ8_0* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        float block_sum = 0.0f;
        const float* bp = b + blk * 32;
        for (size_t i = 0; i < 32; ++i) {
            block_sum += static_cast<float>(a[blk].qs[i]) * bp[i];
        }
        acc += block_sum * f16_to_f32(a[blk].d);
    }
    return acc;
}

void dequantize_gguf_q4_0(const GgufBlockQ4_0* src, size_t n_blocks, float* dst) noexcept {
    for (size_t b = 0; b < n_blocks; ++b) {
        float s = f16_to_f32(src[b].d);
        for (size_t i = 0; i < 16; ++i) {
            int q0 = static_cast<int>(src[b].qs[i] & 0x0F) - 8;
            int q1 = static_cast<int>(src[b].qs[i] >> 4) - 8;
            dst[b * 32 + i] = static_cast<float>(q0) * s;
            dst[b * 32 + i + 16] = static_cast<float>(q1) * s;
        }
    }
}

float dot_gguf_q4_0_f32(const GgufBlockQ4_0* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        float block_sum = 0.0f;
        const float* bp = b + blk * 32;
        for (size_t i = 0; i < 16; ++i) {
            int q0 = static_cast<int>(a[blk].qs[i] & 0x0F) - 8;
            int q1 = static_cast<int>(a[blk].qs[i] >> 4) - 8;
            block_sum += static_cast<float>(q0) * bp[i];
            block_sum += static_cast<float>(q1) * bp[i + 16];
        }
        acc += block_sum * f16_to_f32(a[blk].d);
    }
    return acc;
}

static inline void get_scale_min_k4(int j, const uint8_t* q, uint8_t& d, uint8_t& m) noexcept {
    if (j < 4) {
        d = q[j] & 63;
        m = q[j + 4] & 63;
    } else {
        d = static_cast<uint8_t>((q[j + 4] & 0xF) | ((q[j - 4] >> 6) << 4));
        m = static_cast<uint8_t>((q[j + 4] >> 4) | ((q[j] >> 6) << 4));
    }
}

void dequantize_q4_k(const GgufBlockQ4_K* src, size_t n_blocks, float* dst) noexcept {
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = f16_to_f32(src[blk].d);
        const float min_val = f16_to_f32(src[blk].dmin);
        const uint8_t* q = src[blk].qs;
        float* y = dst + blk * 256;
        int is = 0;
        for (int j = 0; j < 256; j += 64) {
            uint8_t sc = 0, m = 0;
            get_scale_min_k4(is + 0, src[blk].scales, sc, m);
            const float d1 = d * static_cast<float>(sc);
            const float m1 = min_val * static_cast<float>(m);
            get_scale_min_k4(is + 1, src[blk].scales, sc, m);
            const float d2 = d * static_cast<float>(sc);
            const float m2 = min_val * static_cast<float>(m);
            for (int l = 0; l < 32; ++l) {
                y[j + l] = d1 * static_cast<float>(q[l] & 0xF) - m1;
            }
            for (int l = 0; l < 32; ++l) {
                y[j + 32 + l] = d2 * static_cast<float>(q[l] >> 4) - m2;
            }
            q += 32;
            is += 2;
        }
    }
}

float dot_q4_k_f32(const GgufBlockQ4_K* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    float tmp[256]{};
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        dequantize_q4_k(a + blk, 1, tmp);
        const float* bp = b + blk * 256;
        for (size_t i = 0; i < 256; ++i) {
            acc += tmp[i] * bp[i];
        }
    }
    return acc;
}

void dequantize_q6_k(const GgufBlockQ6_K* src, size_t n_blocks, float* dst) noexcept {
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = f16_to_f32(src[blk].d);
        const uint8_t* ql = src[blk].ql;
        const uint8_t* qh = src[blk].qh;
        const int8_t* sc = src[blk].scales;
        float* y = dst + blk * 256;
        for (int n = 0; n < 256; n += 128) {
            for (int l = 0; l < 32; ++l) {
                int is = l / 16;
                const int8_t q1 = static_cast<int8_t>((ql[l + 0] & 0xF) | (((qh[l] >> 0) & 3) << 4)) - 32;
                const int8_t q2 = static_cast<int8_t>((ql[l + 32] & 0xF) | (((qh[l] >> 2) & 3) << 4)) - 32;
                const int8_t q3 = static_cast<int8_t>((ql[l + 0] >> 4) | (((qh[l] >> 4) & 3) << 4)) - 32;
                const int8_t q4 = static_cast<int8_t>((ql[l + 32] >> 4) | (((qh[l] >> 6) & 3) << 4)) - 32;
                y[l + 0] = d * static_cast<float>(sc[is + 0]) * static_cast<float>(q1);
                y[l + 32] = d * static_cast<float>(sc[is + 2]) * static_cast<float>(q2);
                y[l + 64] = d * static_cast<float>(sc[is + 4]) * static_cast<float>(q3);
                y[l + 96] = d * static_cast<float>(sc[is + 6]) * static_cast<float>(q4);
            }
            y += 128;
            ql += 64;
            qh += 32;
            sc += 8;
        }
    }
}

float dot_q6_k_f32(const GgufBlockQ6_K* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    float tmp[256]{};
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        dequantize_q6_k(a + blk, 1, tmp);
        const float* bp = b + blk * 256;
        for (size_t i = 0; i < 256; ++i) {
            acc += tmp[i] * bp[i];
        }
    }
    return acc;
}

void dequantize_q8_k(const GgufBlockQ8_K* src, size_t n_blocks, float* dst) noexcept {
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = src[blk].d;
        for (size_t i = 0; i < 256; ++i) {
            dst[blk * 256 + i] = d * static_cast<float>(src[blk].qs[i]);
        }
    }
}

float dot_q8_k_f32(const GgufBlockQ8_K* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        float block_sum = 0.0f;
        const float* bp = b + blk * 256;
        for (size_t i = 0; i < 256; ++i) {
            block_sum += static_cast<float>(a[blk].qs[i]) * bp[i];
        }
        acc += block_sum * a[blk].d;
    }
    return acc;
}

static constexpr int8_t kIq4NlValues[16] = {
    -127, -104, -83, -65, -49, -35, -22, -10, 1, 13, 25, 38, 53, 69, 89, 113
};

void dequantize_q4_1(const GgufBlockQ4_1* src, size_t n_blocks, float* dst) noexcept {
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = f16_to_f32(src[blk].d);
        const float m = f16_to_f32(src[blk].m);
        float* y = dst + blk * 32;
        for (int i = 0; i < 16; ++i) {
            y[i] = static_cast<float>(src[blk].qs[i] & 0x0F) * d + m;
            y[i + 16] = static_cast<float>(src[blk].qs[i] >> 4) * d + m;
        }
    }
}

float dot_q4_1_f32(const GgufBlockQ4_1* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    float tmp[32]{};
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        dequantize_q4_1(a + blk, 1, tmp);
        const float* bp = b + blk * 32;
        for (size_t i = 0; i < 32; ++i) acc += tmp[i] * bp[i];
    }
    return acc;
}

void dequantize_q5_0(const GgufBlockQ5_0* src, size_t n_blocks, float* dst) noexcept {
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = f16_to_f32(src[blk].d);
        uint32_t qh = 0;
        std::memcpy(&qh, src[blk].qh, sizeof(qh));
        float* y = dst + blk * 32;
        for (int i = 0; i < 16; ++i) {
            const uint8_t xh_0 = static_cast<uint8_t>(((qh >> (i + 0)) << 4) & 0x10u);
            const uint8_t xh_1 = static_cast<uint8_t>((qh >> (i + 12)) & 0x10u);
            const int32_t x0 = static_cast<int32_t>((src[blk].qs[i] & 0x0Fu) | xh_0) - 16;
            const int32_t x1 = static_cast<int32_t>((src[blk].qs[i] >> 4) | xh_1) - 16;
            y[i] = static_cast<float>(x0) * d;
            y[i + 16] = static_cast<float>(x1) * d;
        }
    }
}

float dot_q5_0_f32(const GgufBlockQ5_0* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    float tmp[32]{};
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        dequantize_q5_0(a + blk, 1, tmp);
        const float* bp = b + blk * 32;
        for (size_t i = 0; i < 32; ++i) acc += tmp[i] * bp[i];
    }
    return acc;
}

void dequantize_q5_1(const GgufBlockQ5_1* src, size_t n_blocks, float* dst) noexcept {
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = f16_to_f32(src[blk].d);
        const float m = f16_to_f32(src[blk].m);
        uint32_t qh = 0;
        std::memcpy(&qh, src[blk].qh, sizeof(qh));
        float* y = dst + blk * 32;
        for (int i = 0; i < 16; ++i) {
            const uint8_t xh_0 = static_cast<uint8_t>(((qh >> (i + 0)) << 4) & 0x10u);
            const uint8_t xh_1 = static_cast<uint8_t>((qh >> (i + 12)) & 0x10u);
            const uint32_t x0 = (src[blk].qs[i] & 0x0Fu) | xh_0;
            const uint32_t x1 = (src[blk].qs[i] >> 4) | xh_1;
            y[i] = static_cast<float>(x0) * d + m;
            y[i + 16] = static_cast<float>(x1) * d + m;
        }
    }
}

float dot_q5_1_f32(const GgufBlockQ5_1* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    float tmp[32]{};
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        dequantize_q5_1(a + blk, 1, tmp);
        const float* bp = b + blk * 32;
        for (size_t i = 0; i < 32; ++i) acc += tmp[i] * bp[i];
    }
    return acc;
}

void dequantize_q2_k(const GgufBlockQ2_K* src, size_t n_blocks, float* dst) noexcept {
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = f16_to_f32(src[blk].d);
        const float min_val = f16_to_f32(src[blk].dmin);
        const uint8_t* q = src[blk].qs;
        float* y = dst + blk * 256;
        int is = 0;
        for (int n = 0; n < 256; n += 128) {
            int shift = 0;
            for (int j = 0; j < 4; ++j) {
                uint8_t sc = src[blk].scales[is++];
                float dl = d * static_cast<float>(sc & 0x0Fu);
                float ml = min_val * static_cast<float>(sc >> 4);
                for (int l = 0; l < 16; ++l) {
                    *y++ = dl * static_cast<float>((q[l] >> shift) & 3u) - ml;
                }
                sc = src[blk].scales[is++];
                dl = d * static_cast<float>(sc & 0x0Fu);
                ml = min_val * static_cast<float>(sc >> 4);
                for (int l = 0; l < 16; ++l) {
                    *y++ = dl * static_cast<float>((q[l + 16] >> shift) & 3u) - ml;
                }
                shift += 2;
            }
            q += 32;
        }
    }
}

float dot_q2_k_f32(const GgufBlockQ2_K* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    float tmp[256]{};
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        dequantize_q2_k(a + blk, 1, tmp);
        const float* bp = b + blk * 256;
        for (size_t i = 0; i < 256; ++i) acc += tmp[i] * bp[i];
    }
    return acc;
}

void dequantize_q3_k(const GgufBlockQ3_K* src, size_t n_blocks, float* dst) noexcept {
    constexpr uint32_t kmask1 = 0x03030303u;
    constexpr uint32_t kmask2 = 0x0f0f0f0fu;
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d_all = f16_to_f32(src[blk].d);
        uint32_t aux[4]{};
        std::memcpy(aux, src[blk].scales, 12);
        const uint32_t tmp = aux[2];
        aux[2] = ((aux[0] >> 4) & kmask2) | (((tmp >> 4) & kmask1) << 4);
        aux[3] = ((aux[1] >> 4) & kmask2) | (((tmp >> 6) & kmask1) << 4);
        aux[0] = (aux[0] & kmask2) | (((tmp >> 0) & kmask1) << 4);
        aux[1] = (aux[1] & kmask2) | (((tmp >> 2) & kmask1) << 4);
        const int8_t* scales = reinterpret_cast<const int8_t*>(aux);

        const uint8_t* q = src[blk].qs;
        const uint8_t* hm = src[blk].hmask;
        float* y = dst + blk * 256;
        uint8_t m = 1;
        int is = 0;
        for (int n = 0; n < 256; n += 128) {
            int shift = 0;
            for (int j = 0; j < 4; ++j) {
                float dl = d_all * static_cast<float>(scales[is++] - 32);
                for (int l = 0; l < 16; ++l) {
                    const int v = static_cast<int>((q[l] >> shift) & 3u) - ((hm[l] & m) ? 0 : 4);
                    *y++ = dl * static_cast<float>(v);
                }
                dl = d_all * static_cast<float>(scales[is++] - 32);
                for (int l = 0; l < 16; ++l) {
                    const int v = static_cast<int>((q[l + 16] >> shift) & 3u) - ((hm[l + 16] & m) ? 0 : 4);
                    *y++ = dl * static_cast<float>(v);
                }
                shift += 2;
                m = static_cast<uint8_t>(m << 1);
            }
            q += 32;
        }
    }
}

float dot_q3_k_f32(const GgufBlockQ3_K* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    float tmp[256]{};
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        dequantize_q3_k(a + blk, 1, tmp);
        const float* bp = b + blk * 256;
        for (size_t i = 0; i < 256; ++i) acc += tmp[i] * bp[i];
    }
    return acc;
}

void dequantize_q5_k(const GgufBlockQ5_K* src, size_t n_blocks, float* dst) noexcept {
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = f16_to_f32(src[blk].d);
        const float min_val = f16_to_f32(src[blk].dmin);
        const uint8_t* ql = src[blk].qs;
        const uint8_t* qh = src[blk].qh;
        float* y = dst + blk * 256;
        int is = 0;
        uint8_t u1 = 1;
        uint8_t u2 = 2;
        for (int j = 0; j < 256; j += 64) {
            uint8_t sc = 0, m = 0;
            get_scale_min_k4(is + 0, src[blk].scales, sc, m);
            const float d1 = d * static_cast<float>(sc);
            const float m1 = min_val * static_cast<float>(m);
            get_scale_min_k4(is + 1, src[blk].scales, sc, m);
            const float d2 = d * static_cast<float>(sc);
            const float m2 = min_val * static_cast<float>(m);
            for (int l = 0; l < 32; ++l) {
                y[j + l] = d1 * static_cast<float>((ql[l] & 0x0Fu) + ((qh[l] & u1) ? 16u : 0u)) - m1;
            }
            for (int l = 0; l < 32; ++l) {
                y[j + 32 + l] = d2 * static_cast<float>((ql[l] >> 4) + ((qh[l] & u2) ? 16u : 0u)) - m2;
            }
            ql += 32;
            is += 2;
            u1 = static_cast<uint8_t>(u1 << 2);
            u2 = static_cast<uint8_t>(u2 << 2);
        }
    }
}

float dot_q5_k_f32(const GgufBlockQ5_K* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    float tmp[256]{};
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        dequantize_q5_k(a + blk, 1, tmp);
        const float* bp = b + blk * 256;
        for (size_t i = 0; i < 256; ++i) acc += tmp[i] * bp[i];
    }
    return acc;
}

void dequantize_iq4_nl(const GgufBlockIQ4_NL* src, size_t n_blocks, float* dst) noexcept {
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = f16_to_f32(src[blk].d);
        float* y = dst + blk * 32;
        for (int i = 0; i < 16; ++i) {
            y[i] = d * static_cast<float>(kIq4NlValues[src[blk].qs[i] & 0x0Fu]);
            y[i + 16] = d * static_cast<float>(kIq4NlValues[src[blk].qs[i] >> 4]);
        }
    }
}

float dot_iq4_nl_f32(const GgufBlockIQ4_NL* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    float tmp[32]{};
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        dequantize_iq4_nl(a + blk, 1, tmp);
        const float* bp = b + blk * 32;
        for (size_t i = 0; i < 32; ++i) acc += tmp[i] * bp[i];
    }
    return acc;
}

void dequantize_iq4_xs(const GgufBlockIQ4_XS* src, size_t n_blocks, float* dst) noexcept {
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        const float d = f16_to_f32(src[blk].d);
        const uint8_t* qs = src[blk].qs;
        float* y = dst + blk * 256;
        for (int ib = 0; ib < 8; ++ib) {
            const int ls = static_cast<int>(((src[blk].scales_l[ib / 2] >> (4 * (ib % 2))) & 0x0Fu) |
                (((src[blk].scales_h >> (2 * ib)) & 0x03u) << 4));
            const float dl = d * static_cast<float>(ls - 32);
            for (int j = 0; j < 16; ++j) {
                y[j] = dl * static_cast<float>(kIq4NlValues[qs[j] & 0x0Fu]);
                y[j + 16] = dl * static_cast<float>(kIq4NlValues[qs[j] >> 4]);
            }
            y += 32;
            qs += 16;
        }
    }
}

float dot_iq4_xs_f32(const GgufBlockIQ4_XS* a, const float* b, size_t n_blocks) noexcept {
    float acc = 0.0f;
    float tmp[256]{};
    for (size_t blk = 0; blk < n_blocks; ++blk) {
        dequantize_iq4_xs(a + blk, 1, tmp);
        const float* bp = b + blk * 256;
        for (size_t i = 0; i < 256; ++i) acc += tmp[i] * bp[i];
    }
    return acc;
}

uint16_t f32_to_f16(float v) noexcept {
    uint32_t bits = 0;
    std::memcpy(&bits, &v, sizeof(bits));
    uint32_t sign = (bits >> 16) & 0x8000u;
    uint32_t exp = (bits >> 23) & 0xFFu;
    uint32_t mant = bits & 0x7FFFFFu;

    if (exp == 0xFFu) {
        // Inf or NaN.
        return static_cast<uint16_t>(sign | 0x7C00u | (mant != 0 ? 0x0200u : 0u));
    }
    int32_t new_exp = static_cast<int32_t>(exp) - 127 + 15;
    if (new_exp >= 31) {
        return static_cast<uint16_t>(sign | 0x7C00u);
    }
    if (new_exp <= 0) {
        if (new_exp < -10) {
            return static_cast<uint16_t>(sign);
        }
        mant |= 0x800000u;
        uint32_t shift = static_cast<uint32_t>(14 - new_exp);
        uint32_t half_mant = mant >> shift;
        uint32_t rem = mant & ((1u << shift) - 1u);
        uint32_t mid = 1u << (shift - 1u);
        if (rem > mid || (rem == mid && (half_mant & 1u) != 0u)) {
            ++half_mant;
        }
        return static_cast<uint16_t>(sign | half_mant);
    }
    uint32_t half_mant = mant >> 13;
    uint32_t rem = mant & 0x1FFFu;
    if (rem > 0x1000u || (rem == 0x1000u && (half_mant & 1u) != 0u)) {
        ++half_mant;
        if (half_mant == 0x400u) {
            half_mant = 0;
            ++new_exp;
            if (new_exp >= 31) {
                return static_cast<uint16_t>(sign | 0x7C00u);
            }
        }
    }
    return static_cast<uint16_t>(sign | (static_cast<uint32_t>(new_exp) << 10) | half_mant);
}

float f16_to_f32(uint16_t v) noexcept {
    uint32_t sign = (static_cast<uint32_t>(v) & 0x8000u) << 16;
    uint32_t exp = (v >> 10) & 0x1Fu;
    uint32_t mant = v & 0x3FFu;
    uint32_t out = 0;

    if (exp == 0) {
        if (mant == 0) {
            out = sign;
        } else {
            exp = 1;
            while ((mant & 0x400u) == 0) {
                mant <<= 1;
                --exp;
            }
            mant &= 0x3FFu;
            out = sign | ((exp + 127 - 15) << 23) | (mant << 13);
        }
    } else if (exp == 31) {
        out = sign | 0x7F800000u | (mant << 13);
    } else {
        out = sign | ((exp + 127 - 15) << 23) | (mant << 13);
    }
    float f = 0.0f;
    std::memcpy(&f, &out, sizeof(f));
    return f;
}

uint16_t f32_to_bf16(float v) noexcept {
    uint32_t u = 0;
    std::memcpy(&u, &v, sizeof(u));
    return static_cast<uint16_t>(u >> 16);
}

float bf16_to_f32(uint16_t v) noexcept {
    uint32_t u = static_cast<uint32_t>(v) << 16;
    float f = 0.0f;
    std::memcpy(&f, &u, sizeof(f));
    return f;
}

} // namespace ditch::quant
