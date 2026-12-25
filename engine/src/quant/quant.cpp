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
