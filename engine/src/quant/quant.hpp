#pragma once

#include <cstddef>
#include <cstdint>
#include <vector>

namespace ditch::quant {

struct BlockQ8_0 {
    float scale = 0.0f;
    int8_t qs[32]{};
};

struct BlockQ4_0 {
    float scale = 0.0f;
    uint8_t qs[16]{}; /* two 4-bit signed values shifted by +8 per byte */
};

void quantize_q8_0(const float* src, size_t n, std::vector<BlockQ8_0>& dst);
void dequantize_q8_0(const BlockQ8_0* src, size_t n_blocks, float* dst) noexcept;
float dot_q8_0_f32(const BlockQ8_0* a, const float* b, size_t n_blocks) noexcept;

void quantize_q4_0(const float* src, size_t n, std::vector<BlockQ4_0>& dst);
void dequantize_q4_0(const BlockQ4_0* src, size_t n_blocks, float* dst) noexcept;
float dot_q4_0_f32(const BlockQ4_0* a, const float* b, size_t n_blocks) noexcept;

uint16_t f32_to_bf16(float v) noexcept;
float bf16_to_f32(uint16_t v) noexcept;

} // namespace ditch::quant
