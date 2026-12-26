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

#pragma pack(push, 1)
struct GgufBlockQ8_0 {
    uint16_t d = 0; /* fp16 scale */
    int8_t qs[32]{};
};

struct GgufBlockQ4_0 {
    uint16_t d = 0; /* fp16 scale */
    uint8_t qs[16]{};
};

struct GgufBlockQ4_K {
    uint16_t d = 0;
    uint16_t dmin = 0;
    uint8_t scales[12]{};
    uint8_t qs[128]{};
};

struct GgufBlockQ6_K {
    uint8_t ql[128]{};
    uint8_t qh[64]{};
    int8_t scales[16]{};
    uint16_t d = 0;
};

struct GgufBlockQ8_K {
    float d = 0.0f;
    int8_t qs[256]{};
    int16_t bsums[16]{};
};

struct GgufBlockQ4_1 {
    uint16_t d = 0;
    uint16_t m = 0;
    uint8_t qs[16]{};
};

struct GgufBlockQ5_0 {
    uint16_t d = 0;
    uint8_t qh[4]{};
    uint8_t qs[16]{};
};

struct GgufBlockQ5_1 {
    uint16_t d = 0;
    uint16_t m = 0;
    uint8_t qh[4]{};
    uint8_t qs[16]{};
};

struct GgufBlockQ2_K {
    uint8_t scales[16]{};
    uint8_t qs[64]{};
    uint16_t d = 0;
    uint16_t dmin = 0;
};

struct GgufBlockQ3_K {
    uint8_t hmask[32]{};
    uint8_t qs[64]{};
    uint8_t scales[12]{};
    uint16_t d = 0;
};

struct GgufBlockQ5_K {
    uint16_t d = 0;
    uint16_t dmin = 0;
    uint8_t scales[12]{};
    uint8_t qh[32]{};
    uint8_t qs[128]{};
};

struct GgufBlockIQ4_NL {
    uint16_t d = 0;
    uint8_t qs[16]{};
};

struct GgufBlockIQ4_XS {
    uint16_t d = 0;
    uint16_t scales_h = 0;
    uint8_t scales_l[4]{};
    uint8_t qs[128]{};
};
#pragma pack(pop)

static_assert(sizeof(GgufBlockQ8_0) == 34, "GgufBlockQ8_0 must match 34-byte GGUF layout");
static_assert(sizeof(GgufBlockQ4_0) == 18, "GgufBlockQ4_0 must match 18-byte GGUF layout");
static_assert(sizeof(GgufBlockQ4_K) == 144, "GgufBlockQ4_K must match 144-byte GGUF layout");
static_assert(sizeof(GgufBlockQ6_K) == 210, "GgufBlockQ6_K must match 210-byte GGUF layout");
static_assert(sizeof(GgufBlockQ8_K) == 292, "GgufBlockQ8_K must match 292-byte GGUF layout");
static_assert(sizeof(GgufBlockQ4_1) == 20, "GgufBlockQ4_1 must match 20-byte GGUF layout");
static_assert(sizeof(GgufBlockQ5_0) == 22, "GgufBlockQ5_0 must match 22-byte GGUF layout");
static_assert(sizeof(GgufBlockQ5_1) == 24, "GgufBlockQ5_1 must match 24-byte GGUF layout");
static_assert(sizeof(GgufBlockQ2_K) == 84, "GgufBlockQ2_K must match 84-byte GGUF layout");
static_assert(sizeof(GgufBlockQ3_K) == 110, "GgufBlockQ3_K must match 110-byte GGUF layout");
static_assert(sizeof(GgufBlockQ5_K) == 176, "GgufBlockQ5_K must match 176-byte GGUF layout");
static_assert(sizeof(GgufBlockIQ4_NL) == 18, "GgufBlockIQ4_NL must match 18-byte GGUF layout");
static_assert(sizeof(GgufBlockIQ4_XS) == 136, "GgufBlockIQ4_XS must match 136-byte GGUF layout");

void quantize_q8_0(const float* src, size_t n, std::vector<BlockQ8_0>& dst);
void dequantize_q8_0(const BlockQ8_0* src, size_t n_blocks, float* dst) noexcept;
float dot_q8_0_f32(const BlockQ8_0* a, const float* b, size_t n_blocks) noexcept;

void quantize_q4_0(const float* src, size_t n, std::vector<BlockQ4_0>& dst);
void dequantize_q4_0(const BlockQ4_0* src, size_t n_blocks, float* dst) noexcept;
float dot_q4_0_f32(const BlockQ4_0* a, const float* b, size_t n_blocks) noexcept;

void dequantize_gguf_q8_0(const GgufBlockQ8_0* src, size_t n_blocks, float* dst) noexcept;
float dot_gguf_q8_0_f32(const GgufBlockQ8_0* a, const float* b, size_t n_blocks) noexcept;

void dequantize_gguf_q4_0(const GgufBlockQ4_0* src, size_t n_blocks, float* dst) noexcept;
float dot_gguf_q4_0_f32(const GgufBlockQ4_0* a, const float* b, size_t n_blocks) noexcept;

void dequantize_q4_k(const GgufBlockQ4_K* src, size_t n_blocks, float* dst) noexcept;
float dot_q4_k_f32(const GgufBlockQ4_K* a, const float* b, size_t n_blocks) noexcept;

void dequantize_q6_k(const GgufBlockQ6_K* src, size_t n_blocks, float* dst) noexcept;
float dot_q6_k_f32(const GgufBlockQ6_K* a, const float* b, size_t n_blocks) noexcept;

void dequantize_q8_k(const GgufBlockQ8_K* src, size_t n_blocks, float* dst) noexcept;
float dot_q8_k_f32(const GgufBlockQ8_K* a, const float* b, size_t n_blocks) noexcept;

void dequantize_q4_1(const GgufBlockQ4_1* src, size_t n_blocks, float* dst) noexcept;
float dot_q4_1_f32(const GgufBlockQ4_1* a, const float* b, size_t n_blocks) noexcept;

void dequantize_q5_0(const GgufBlockQ5_0* src, size_t n_blocks, float* dst) noexcept;
float dot_q5_0_f32(const GgufBlockQ5_0* a, const float* b, size_t n_blocks) noexcept;

void dequantize_q5_1(const GgufBlockQ5_1* src, size_t n_blocks, float* dst) noexcept;
float dot_q5_1_f32(const GgufBlockQ5_1* a, const float* b, size_t n_blocks) noexcept;

void dequantize_q2_k(const GgufBlockQ2_K* src, size_t n_blocks, float* dst) noexcept;
float dot_q2_k_f32(const GgufBlockQ2_K* a, const float* b, size_t n_blocks) noexcept;

void dequantize_q3_k(const GgufBlockQ3_K* src, size_t n_blocks, float* dst) noexcept;
float dot_q3_k_f32(const GgufBlockQ3_K* a, const float* b, size_t n_blocks) noexcept;

void dequantize_q5_k(const GgufBlockQ5_K* src, size_t n_blocks, float* dst) noexcept;
float dot_q5_k_f32(const GgufBlockQ5_K* a, const float* b, size_t n_blocks) noexcept;

void dequantize_iq4_nl(const GgufBlockIQ4_NL* src, size_t n_blocks, float* dst) noexcept;
float dot_iq4_nl_f32(const GgufBlockIQ4_NL* a, const float* b, size_t n_blocks) noexcept;

void dequantize_iq4_xs(const GgufBlockIQ4_XS* src, size_t n_blocks, float* dst) noexcept;
float dot_iq4_xs_f32(const GgufBlockIQ4_XS* a, const float* b, size_t n_blocks) noexcept;

uint16_t f32_to_f16(float v) noexcept;
float f16_to_f32(uint16_t v) noexcept;

uint16_t f32_to_bf16(float v) noexcept;
float bf16_to_f32(uint16_t v) noexcept;

} // namespace ditch::quant
