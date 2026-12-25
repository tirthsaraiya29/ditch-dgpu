#include "core/core.hpp"
#include <chrono>
#include <limits>
#include <thread>

#if defined(__linux__) || defined(__APPLE__)
#include <unistd.h>
#endif
#if defined(__x86_64__) || defined(_M_X64)
#if defined(__GNUC__) || defined(__clang__)
#include <cpuid.h>
#endif
#endif

namespace ditch::core {

bool checked_mul_u64(uint64_t a, uint64_t b, uint64_t& out) noexcept {
    if (a != 0 && b > std::numeric_limits<uint64_t>::max() / a) {
        return false;
    }
    out = a * b;
    return true;
}

bool checked_add_u64(uint64_t a, uint64_t b, uint64_t& out) noexcept {
    if (b > std::numeric_limits<uint64_t>::max() - a) {
        return false;
    }
    out = a + b;
    return true;
}

size_t dtype_block_size(DType dtype) noexcept {
    switch (dtype) {
        case DType::F32:
        case DType::F16:
        case DType::BF16:
        case DType::I8:
            return 1;
        case DType::Q8_0:
        case DType::Q4_0:
            return 32;
    }
    return 1;
}

size_t dtype_block_bytes(DType dtype) noexcept {
    switch (dtype) {
        case DType::F32: return 4;
        case DType::F16: return 2;
        case DType::BF16: return 2;
        case DType::I8: return 1;
        case DType::Q8_0: return 34; /* fp16 scale (2) + 32 int8 */
        case DType::Q4_0: return 18; /* fp16 scale (2) + 16 packed nibbles */
    }
    return 0;
}

bool TensorShape::checked_elements(uint64_t& out) const noexcept {
    if (dims.empty()) {
        return false;
    }
    uint64_t prod = 1;
    for (int64_t d : dims) {
        if (d <= 0) {
            return false;
        }
        if (!checked_mul_u64(prod, static_cast<uint64_t>(d), prod)) {
            return false;
        }
    }
    out = prod;
    return true;
}

bool TensorShape::checked_bytes(DType dtype, uint64_t& out) const noexcept {
    uint64_t elems = 0;
    if (!checked_elements(elems)) {
        return false;
    }
    uint64_t bsz = dtype_block_size(dtype);
    uint64_t bbytes = dtype_block_bytes(dtype);
    if (bsz == 0 || bbytes == 0 || (elems % bsz) != 0) {
        return false;
    }
    return checked_mul_u64(elems / bsz, bbytes, out);
}

static void detect_simd(HardwareInfo& info) noexcept {
#if defined(__aarch64__) || defined(_M_ARM64)
    info.has_neon = true;
#elif (defined(__x86_64__) || defined(_M_X64)) && (defined(__GNUC__) || defined(__clang__))
    unsigned int eax = 0, ebx = 0, ecx = 0, edx = 0;
    if (__get_cpuid(1, &eax, &ebx, &ecx, &edx)) {
        info.has_sse2 = (edx & (1u << 26)) != 0;
    }
    if (__get_cpuid_count(7, 0, &eax, &ebx, &ecx, &edx)) {
        info.has_avx2 = (ebx & (1u << 5)) != 0;
        info.has_avx512 = (ebx & (1u << 16)) != 0;
    }
#endif
}

HardwareInfo probe_hardware() noexcept {
    HardwareInfo info;
    unsigned hw = std::thread::hardware_concurrency();
    info.logical_cores = hw > 0 ? hw : 1u;

#if defined(__linux__) || defined(__APPLE__)
    long pages = sysconf(_SC_PHYS_PAGES);
    long page_size = sysconf(_SC_PAGESIZE);
    if (pages > 0 && page_size > 0) {
        info.total_ram_bytes = static_cast<uint64_t>(pages) * static_cast<uint64_t>(page_size);
    }
#if defined(_SC_AVPHYS_PAGES)
    long avail = sysconf(_SC_AVPHYS_PAGES);
    if (avail > 0 && page_size > 0) {
        info.available_ram_bytes = static_cast<uint64_t>(avail) * static_cast<uint64_t>(page_size);
    }
#endif
#endif
    detect_simd(info);
#if defined(DITCH_ENABLE_VULKAN)
    info.has_vulkan = true;
#endif
#if defined(DITCH_ENABLE_MLX)
    info.has_mlx = true;
#endif
#if defined(DITCH_ENABLE_NPU)
    info.has_npu = false; /* Hardware-verified NPU runtime required before reporting true. */
#endif
    return info;
}

uint64_t now_ns() noexcept {
    using clock = std::chrono::steady_clock;
    return static_cast<uint64_t>(
        std::chrono::duration_cast<std::chrono::nanoseconds>(clock::now().time_since_epoch()).count()
    );
}

} // namespace ditch::core
