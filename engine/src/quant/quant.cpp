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
