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
    uint64_t total_ram_bytes = 0;
    uint64_t available_ram_bytes = 0;
    bool has_sse2 = false;
    bool has_avx2 = false;
    bool has_avx512 = false;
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
