#include "ditch_engine.h"
#include "ditch_engine.hpp"
#include "core/core.hpp"
#include "backends/backends.hpp"
#include <cstdio>
#include <iostream>
#include <string>

static std::string escape_json_str(const std::string& input) {
    std::string out;
    out.reserve(input.size() + 8);
    for (unsigned char c : input) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\b': out += "\\b"; break;
            case '\f': out += "\\f"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (c < 0x20) {
                    char buf[7];
                    std::snprintf(buf, sizeof(buf), "\\u%04x", c);
                    out += buf;
                } else {
                    out.push_back(static_cast<char>(c));
                }
                break;
        }
    }
    return out;
}

int main(int argc, char** argv) {
    bool json = false;
    bool bench = false;
    bool probe = false;
    std::string model_path;
    for (int i = 1; i < argc; ++i) {
        std::string arg = argv[i];
        if (arg == "--json") json = true;
        else if (arg == "--bench") bench = true;
        else if (arg == "--probe") probe = true;
        else if (arg == "--help" || arg == "-h") {
            std::cout << "ditch-infer [--probe] [--bench] [--json] [--model <path>]\n"
                      << "Standalone thin-laptop inference engine (non-NVIDIA, no model loaded by default).\n";
            return 0;
        } else if (arg == "--model") {
            if (i + 1 >= argc) {
                std::cerr << "Missing path argument for --model\n";
                return 1;
            }
            model_path = argv[++i];
        } else {
            std::cerr << "Unknown argument: " << arg << "\n";
            return 1;
        }
    }
    (void)probe;

    const uint64_t bench_start_ns = bench ? ditch::core::now_ns() : 0;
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
    if (ditch_engine_memory_stats(engine.get(), &mem) != DITCH_OK) {
        std::cerr << "Failed to read engine memory stats.\n";
        return 1;
    }

    bool model_loaded = false;
    std::string load_error;
    if (!model_path.empty()) {
        char err_buf[256]{};
        ditch_status_t lst = ditch_engine_load_model(engine.get(), model_path.c_str(), 0, "f32", err_buf, sizeof(err_buf));
        if (lst == DITCH_OK) {
            model_loaded = true;
        } else {
            load_error = err_buf[0] != '\0' ? err_buf : ditch_status_str(lst);
        }
    }

    if (json || bench) {
        const double bench_ms = bench ? static_cast<double>(ditch::core::now_ns() - bench_start_ns) / 1e6 : 0.0;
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
                  << "  \"model_loaded\": " << (model_loaded ? "true" : "false");
        if (bench) {
            std::cout << ",\n  \"bench_elapsed_ms\": " << bench_ms;
        }
        if (!load_error.empty()) {
            std::cout << ",\n  \"load_error\": \"" << escape_json_str(load_error) << "\"";
        }
        std::cout << "\n}\n";
    } else {
        std::cout << "ditch-infer ABI " << caps.abi_major << "." << caps.abi_minor << "\n"
                  << "cores=" << caps.logical_cores << " ram_bytes=" << caps.total_ram_bytes << "\n"
                  << "cpu_simd=" << (caps.has_avx512 ? "avx512" : caps.has_avx2 ? "avx2" : caps.has_neon ? "neon" : "sse2/scalar") << "\n"
                  << "vulkan=" << (vk.available ? vk.device_name : vk.notes) << "\n"
                  << "mlx=" << mlx.notes << "\n"
                  << "npu=" << npu.notes << "\n";
        if (!model_path.empty()) {
            std::cout << "model_loaded=" << (model_loaded ? "true" : "false") << "\n";
            if (!load_error.empty()) {
                std::cout << "load_error=" << load_error << "\n";
            }
        }
    }
    return (!model_path.empty() && !model_loaded) ? 2 : 0;
}
