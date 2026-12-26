#include "core/core.hpp"
#include <algorithm>
#include <chrono>
#include <limits>
#include <set>
#include <thread>
#include <utility>

#if defined(__linux__)
#include <filesystem>
#include <fstream>
#endif
#if defined(__linux__) || defined(__APPLE__)
#include <unistd.h>
#endif
#if defined(__APPLE__)
#include <mach/mach.h>
#include <sys/sysctl.h>
#endif
#if defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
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
        case DType::Q4_1:
        case DType::Q5_0:
        case DType::Q5_1:
            return 32;
        case DType::Q4_K:
        case DType::Q5_K:
        case DType::Q6_K:
        case DType::Q8_K:
        case DType::IQ2_XXS:
        case DType::IQ3_S:
        case DType::IQ4_XS:
        case DType::Q2_K:
        case DType::Q3_K:
        case DType::IQ2_XS:
        case DType::IQ3_XXS:
        case DType::IQ1_S:
        case DType::IQ2_S:
        case DType::IQ1_M:
            return 256;
        case DType::IQ4_NL:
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
        case DType::Q8_0: return 34;    /* fp16 scale (2) + 32 int8 */
        case DType::Q4_0: return 18;    /* fp16 scale (2) + 16 packed nibbles */
        case DType::Q4_1: return 20;    /* fp16 d + fp16 m + 16 qs */
        case DType::Q5_0: return 22;    /* fp16 d + 4 qh + 16 qs */
        case DType::Q5_1: return 24;    /* fp16 d + fp16 m + 4 qh + 16 qs */
        case DType::Q4_K: return 144;   /* fp16 d + fp16 dmin + 12 scales + 128 qs */
        case DType::Q5_K: return 176;   /* fp16 d + fp16 dmin + 12 scales + 32 qh + 128 qs */
        case DType::Q6_K: return 210;   /* 128 ql + 64 qh + 16 scales + fp16 d */
        case DType::Q8_K: return 292;   /* f32 d + 256 qs + 16 int16 bsums */
        case DType::IQ2_XXS: return 66; /* fp16 d + 64 qs */
        case DType::IQ3_S: return 110;  /* fp16 d + 64 qs + 8 qh + 32 signs + 4 scales */
        case DType::IQ4_XS: return 136; /* fp16 d + u16 scales_h + 4 scales_l + 128 qs */
        case DType::Q2_K: return 84;    /* 16 scales + 64 qs + fp16 d + fp16 dmin */
        case DType::Q3_K: return 110;   /* 32 hmask + 64 qs + 12 scales + fp16 d */
        case DType::IQ2_XS: return 74;  /* fp16 d + 64 qs + 8 scales */
        case DType::IQ3_XXS: return 98; /* fp16 d + 96 qs */
        case DType::IQ1_S: return 50;   /* fp16 d + 32 qs + 16 qh */
        case DType::IQ4_NL: return 18;  /* fp16 d + 16 qs */
        case DType::IQ2_S: return 82;   /* fp16 d + 64 qs + 8 qh + 8 scales */
        case DType::IQ1_M: return 56;   /* 32 qs + 16 qh + 8 scales */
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

static uint32_t detect_physical_cores(uint32_t logical_cores) noexcept {
#if defined(__linux__)
    namespace fs = std::filesystem;
    std::error_code ec;
    const fs::path cpu_root("/sys/devices/system/cpu");
    std::set<std::pair<int, int>> unique_cores;
    for (const auto& entry : fs::directory_iterator(cpu_root, ec)) {
        if (ec) break;
        const std::string name = entry.path().filename().string();
        if (name.size() <= 3 || name.rfind("cpu", 0) != 0) continue;
        bool is_num = true;
        for (size_t i = 3; i < name.size(); ++i) {
            if (name[i] < '0' || name[i] > '9') {
                is_num = false;
                break;
            }
        }
        if (!is_num) continue;
        std::ifstream pkg_file(entry.path() / "topology/physical_package_id");
        std::ifstream core_file(entry.path() / "topology/core_id");
        int pkg = 0;
        int core = 0;
        if (pkg_file >> pkg && core_file >> core) {
            unique_cores.emplace(pkg, core);
        }
    }
    if (!unique_cores.empty()) {
        uint32_t phys = static_cast<uint32_t>(unique_cores.size());
        return std::min(phys, std::max(1u, logical_cores));
    }
#endif
    return std::max(1u, logical_cores);
}

static uint64_t read_xcr0() noexcept {
#if (defined(__x86_64__) || defined(_M_X64)) && (defined(__GNUC__) || defined(__clang__))
    uint32_t eax = 0, edx = 0;
    __asm__ __volatile__("xgetbv" : "=a"(eax), "=d"(edx) : "c"(0));
    return (static_cast<uint64_t>(edx) << 32) | eax;
#else
    return 0;
#endif
}

static void detect_simd(HardwareInfo& info) noexcept {
#if defined(__aarch64__) || defined(_M_ARM64)
    info.has_neon = true;
#elif (defined(__x86_64__) || defined(_M_X64)) && (defined(__GNUC__) || defined(__clang__))
    unsigned int eax = 0, ebx = 0, ecx = 0, edx = 0;
    bool osxsave = false;
    if (__get_cpuid(1, &eax, &ebx, &ecx, &edx)) {
        info.has_sse2 = (edx & (1u << 26)) != 0;
        info.has_f16c = (ecx & (1u << 29)) != 0;
        osxsave = (ecx & (1u << 27)) != 0;
    }
    const uint64_t xcr0 = osxsave ? read_xcr0() : 0;
    const bool avx_os = (xcr0 & 0x6u) == 0x6u;
    const bool avx512_os = (xcr0 & 0xE6u) == 0xE6u;
    if (__get_cpuid_count(7, 0, &eax, &ebx, &ecx, &edx)) {
        info.has_avx2 = avx_os && ((ebx & (1u << 5)) != 0);
        info.has_avx512 = avx512_os && ((ebx & (1u << 16)) != 0);
    }
#endif
}

HardwareInfo probe_hardware() noexcept {
    static const HardwareInfo base = []() {
        HardwareInfo info;
        unsigned hw = std::thread::hardware_concurrency();
        info.logical_cores = hw > 0 ? hw : 1u;
        info.physical_cores = detect_physical_cores(info.logical_cores);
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
    }();
    HardwareInfo info = base;

#if defined(_WIN32)
    MEMORYSTATUSEX ms{};
    ms.dwLength = sizeof(ms);
    if (GlobalMemoryStatusEx(&ms)) {
        info.total_ram_bytes = static_cast<uint64_t>(ms.ullTotalPhys);
        info.available_ram_bytes = static_cast<uint64_t>(ms.ullAvailPhys);
    }
#elif defined(__APPLE__)
    uint64_t mem_bytes = 0;
    size_t mem_len = sizeof(mem_bytes);
    if (sysctlbyname("hw.memsize", &mem_bytes, &mem_len, nullptr, 0) == 0) {
        info.total_ram_bytes = mem_bytes;
    }
    mach_msg_type_number_t count = HOST_VM_INFO64_COUNT;
    vm_statistics64_data_t vm_stat{};
    vm_size_t page_size = 0;
    if (host_page_size(mach_host_self(), &page_size) == KERN_SUCCESS &&
        host_statistics64(mach_host_self(), HOST_VM_INFO64, reinterpret_cast<host_info64_t>(&vm_stat), &count) == KERN_SUCCESS) {
        info.available_ram_bytes = (static_cast<uint64_t>(vm_stat.free_count) +
                                    static_cast<uint64_t>(vm_stat.inactive_count)) *
                                   static_cast<uint64_t>(page_size);
    }
#elif defined(__linux__)
    long pages = sysconf(_SC_PHYS_PAGES);
    long page_size = sysconf(_SC_PAGESIZE);
    if (pages > 0 && page_size > 0) {
        info.total_ram_bytes = static_cast<uint64_t>(pages) * static_cast<uint64_t>(page_size);
    }
    // Prefer MemAvailable from /proc/meminfo so reclaimable page cache is counted.
    {
        std::ifstream meminfo("/proc/meminfo");
        std::string key;
        uint64_t kb = 0;
        std::string unit;
        while (meminfo >> key >> kb >> unit) {
            if (key == "MemAvailable:") {
                info.available_ram_bytes = kb * 1024ull;
                break;
            }
        }
    }
#if defined(_SC_AVPHYS_PAGES)
    if (info.available_ram_bytes == 0) {
        long avail = sysconf(_SC_AVPHYS_PAGES);
        if (avail > 0 && page_size > 0) {
            info.available_ram_bytes = static_cast<uint64_t>(avail) * static_cast<uint64_t>(page_size);
        }
    }
#endif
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
