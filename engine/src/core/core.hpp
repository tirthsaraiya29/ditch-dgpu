#pragma once

#include "ditch_engine.h"
#include <cstddef>
#include <cstdint>
#include <string>
#include <vector>

namespace ditch::core {

enum class DType : uint8_t {
    F32 = 0,
    F16 = 1,
    BF16 = 2,
    I8 = 3,
    Q8_0 = 4,
    Q4_0 = 5,
    Q4_1 = 6,
    Q5_0 = 7,
    Q5_1 = 8,
    Q4_K = 9,
    Q5_K = 10,
    Q6_K = 11,
    Q8_K = 12,
    IQ2_XXS = 13,
    IQ3_S = 14,
    IQ4_XS = 15,
    Q2_K = 16,
    Q3_K = 17,
    IQ2_XS = 18,
    IQ3_XXS = 19,
    IQ1_S = 20,
    IQ4_NL = 21,
    IQ2_S = 22,
    IQ1_M = 23,
};

struct TensorShape {
    std::vector<int64_t> dims;

    bool checked_elements(uint64_t& out) const noexcept;
    bool checked_bytes(DType dtype, uint64_t& out) const noexcept;
};

bool checked_mul_u64(uint64_t a, uint64_t b, uint64_t& out) noexcept;
bool checked_add_u64(uint64_t a, uint64_t b, uint64_t& out) noexcept;
size_t dtype_block_size(DType dtype) noexcept;
size_t dtype_block_bytes(DType dtype) noexcept;

struct HardwareInfo {
    uint32_t logical_cores = 1;
    uint32_t physical_cores = 1;
    uint64_t total_ram_bytes = 0;
    uint64_t available_ram_bytes = 0;
    bool has_sse2 = false;
    bool has_avx2 = false;
    bool has_avx512 = false;
    bool has_f16c = false;
    bool has_neon = false;
    bool has_vulkan = false;
    bool has_mlx = false;
    bool has_npu = false;
};

HardwareInfo probe_hardware() noexcept;
uint64_t now_ns() noexcept;

struct StageTiming {
    const char* name = "";
    uint64_t elapsed_ns = 0;
};

} // namespace ditch::core
