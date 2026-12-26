#include "ditch_engine.h"
#include "ditch_engine.hpp"
#include "core/core.hpp"
#include "backends/backends.hpp"
#include <iostream>
#include <string>

int main(int argc, char** argv) {
    bool json = false;
    bool bench = false;
    for (int i = 1; i < argc; ++i) {
        std::string arg = argv[i];
        if (arg == "--json") json = true;
        else if (arg == "--bench") bench = true;
        else if (arg == "--help" || arg == "-h") {
            std::cout << "ditch-infer [--probe] [--bench] [--json]\n"
                      << "Standalone thin-laptop inference engine (non-NVIDIA, no model loaded by default).\n";
            return 0;
        } else if (arg == "--model") {
            std::cerr << "Model execution is harness-only in this build (header probe via ditch_engine_probe_gguf_header; no weights loaded).\n";
            return 0;
        }
    }

    ditch_capabilities_t caps{};
    if (ditch_probe_capabilities(&caps) != DITCH_OK) {
        std::cerr << "Failed to probe capabilities.\n";
        return 1;
    }

    auto vk = ditch::backends::probe_vulkan();
    auto mlx = ditch::backends::probe_mlx();
    auto npu = ditch::backends::probe_npu();

    // Exercise RAII create/destroy path to verify zero leaks on smoke run.
    auto cfg = ditch_default_config();
    auto engine = ditch::create_engine(cfg);
    ditch_memory_stats_t mem{};
    ditch_engine_memory_stats(engine.get(), &mem);

    if (json || bench) {
        std::cout << "{\n"
                  << "  \"abi\": \"" << caps.abi_major << "." << caps.abi_minor << "\",\n"
                  << "  \"logical_cores\": " << caps.logical_cores << ",\n"
                  << "  \"total_ram_bytes\": " << caps.total_ram_bytes << ",\n"
                  << "  \"available_ram_bytes\": " << caps.available_ram_bytes << ",\n"
                  << "  \"simd\": {\"sse2\": " << (caps.has_sse2 ? "true" : "false")
                  << ", \"avx2\": " << (caps.has_avx2 ? "true" : "false")
                  << ", \"avx512\": " << (caps.has_avx512 ? "true" : "false")
                  << ", \"neon\": " << (caps.has_neon ? "true" : "false") << "},\n"
                  << "  \"backends\": {\"cpu\": true"
                  << ", \"vulkan\": " << (vk.available ? "true" : "false")
                  << ", \"mlx\": " << (mlx.available ? "true" : "false")
                  << ", \"npu\": " << (npu.available ? "true" : "false") << "},\n"
                  << "  \"active_allocations\": " << mem.active_allocations << ",\n"
                  << "  \"model_loaded\": false\n"
                  << "}\n";
    } else {
        std::cout << "ditch-infer ABI " << caps.abi_major << "." << caps.abi_minor << "\n"
                  << "cores=" << caps.logical_cores << " ram_bytes=" << caps.total_ram_bytes << "\n"
                  << "cpu_simd=" << (caps.has_avx512 ? "avx512" : caps.has_avx2 ? "avx2" : caps.has_neon ? "neon" : "sse2/scalar") << "\n"
                  << "vulkan=" << (vk.available ? vk.device_name : vk.notes) << "\n"
                  << "mlx=" << mlx.notes << "\n"
                  << "npu=" << npu.notes << "\n";
    }
    return 0;
}
