#include "ditch_engine.hpp"
#include "graph/graph.hpp"
#include "backends/backends.hpp"
#include <cassert>
#include <cstring>
#include <string>
#include <vector>

namespace {

void push_pod(std::vector<uint8_t>& buf, const void* p, size_t n) {
    const auto* b = static_cast<const uint8_t*>(p);
    buf.insert(buf.end(), b, b + n);
}

template <typename T>
void push_val(std::vector<uint8_t>& buf, T v) {
    push_pod(buf, &v, sizeof(T));
}

void push_str(std::vector<uint8_t>& buf, const std::string& s) {
    push_val<uint64_t>(buf, s.size());
    push_pod(buf, s.data(), s.size());
}

std::vector<uint8_t> build_probe_header(const std::string& arch, const std::string& name, uint32_t layers, uint32_t ctx) {
    std::vector<uint8_t> b;
    push_val<uint32_t>(b, 0x46554747u);
    push_val<uint32_t>(b, 3);
    push_val<uint64_t>(b, 0);
    push_val<uint64_t>(b, 4);

    push_str(b, "general.architecture");
    push_val<uint32_t>(b, 8);
    push_str(b, arch);

    push_str(b, "general.name");
    push_val<uint32_t>(b, 8);
    push_str(b, name);

    push_str(b, arch + ".block_count");
    push_val<uint32_t>(b, 4);
    push_val<uint32_t>(b, layers);

    push_str(b, arch + ".context_length");
    push_val<uint32_t>(b, 4);
    push_val<uint32_t>(b, ctx);
    return b;
}

} // namespace

int main() {
    ditch_capabilities_t caps{};
    assert(ditch_probe_capabilities(&caps) == DITCH_OK);
    assert(caps.abi_major == DITCH_ABI_MAJOR);
    assert(caps.logical_cores >= 1);
    assert(ditch_probe_capabilities(nullptr) == DITCH_ERR_INVALID_ARG);

    auto cfg = ditch_default_config();
    cfg.dory_loop_count = 5;
    ditch_engine_t* bad = nullptr;
    assert(ditch_engine_create(&cfg, &bad) == DITCH_ERR_INVALID_ARG);

    cfg.dory_loop_count = 2;
    auto engine = ditch::create_engine(cfg);
    assert(ditch_engine_set_power_mode(engine.get(), DITCH_POWER_BATTERY) == DITCH_OK);

    // Telemetry wires real StageTimings and bottleneck classification.
    ditch_engine_telemetry_t tm{};
    assert(ditch_engine_get_telemetry(engine.get(), &tm) == DITCH_OK);
    assert(std::string(tm.bottleneck) == "balanced");

    assert(ditch_engine_set_telemetry_sample(engine.get(), 100, 900, 200, 0, 50) == DITCH_OK);
    assert(ditch_engine_get_telemetry(engine.get(), &tm) == DITCH_OK);
    assert(tm.cpu_ns == 900 && tm.io_ns == 100);
    assert(std::string(tm.bottleneck) == "cpu-bound");

    assert(ditch_engine_set_telemetry_sample(engine.get(), 1000, 200, 300, 0, 50) == DITCH_OK);
    assert(ditch_engine_get_telemetry(engine.get(), &tm) == DITCH_OK);
    assert(std::string(tm.bottleneck) == "storage-bound");

    assert(ditch_engine_set_telemetry_sample(engine.get(), 10, 20, 30, 40, 500) == DITCH_OK);
    assert(ditch_engine_get_telemetry(engine.get(), &tm) == DITCH_OK);
    assert(std::string(tm.bottleneck) == "sync-bound");

    auto sess = ditch::create_session(engine.get(), 42, 2);
    assert(ditch_session_committed_tokens(sess.get()) == 0);
    assert(ditch_session_set_dory_loops(sess.get(), 0) == DITCH_ERR_INVALID_ARG);
    assert(ditch_session_set_dory_loops(sess.get(), 4) == DITCH_OK);
    assert(ditch_session_cancel(sess.get()) == DITCH_OK);

    ditch::graph::ExecutionGraph g;
    g.nodes.push_back({0, ditch::graph::OpKind::MatMul, {}, DITCH_BACKEND_CPU, 0});
    g.nodes.push_back({1, ditch::graph::OpKind::GatedDeltaProduct, {0}, DITCH_BACKEND_CPU, 1});
    assert(g.validate() == DITCH_OK);
    g.assign_backends(true, true, false);
    assert(g.nodes[0].assigned_backend == DITCH_BACKEND_MLX);
    assert(g.nodes[1].assigned_backend == DITCH_BACKEND_CPU);

    // Invalid forward edge rejected.
    g.nodes.push_back({2, ditch::graph::OpKind::RmsNorm, {2}, DITCH_BACKEND_CPU, 0});
    assert(g.validate() == DITCH_ERR_INVALID_ARG);

    // Expanded ExecutionGraph ops validation and backend assignment.
    ditch::graph::ExecutionGraph g2;
    g2.nodes.push_back({0, ditch::graph::OpKind::GeGLU, {}, DITCH_BACKEND_CPU, 0});
    g2.nodes.push_back({1, ditch::graph::OpKind::Conv1D, {0}, DITCH_BACKEND_CPU, 0});
    g2.nodes.push_back({2, ditch::graph::OpKind::SsmScan, {1}, DITCH_BACKEND_CPU, 0});
    g2.nodes.push_back({3, ditch::graph::OpKind::SlidingWindowAttention, {0}, DITCH_BACKEND_CPU, 0});
    g2.nodes.push_back({4, ditch::graph::OpKind::LogitSoftcap, {3}, DITCH_BACKEND_CPU, 0});
    assert(g2.validate() == DITCH_OK);
    g2.assign_backends(true, false, false);
    assert(g2.nodes[0].assigned_backend == DITCH_BACKEND_CPU);
    assert(g2.nodes[1].assigned_backend == DITCH_BACKEND_CPU);
    assert(g2.nodes[2].assigned_backend == DITCH_BACKEND_CPU);
    assert(g2.nodes[3].assigned_backend == DITCH_BACKEND_VULKAN);
    assert(g2.nodes[4].assigned_backend == DITCH_BACKEND_CPU);

    // Harness-only GGUF header probe across target model families.
    struct ProbeCase { const char* arch; const char* name; uint32_t expected_family; };
    const ProbeCase cases[] = {
        {"qwen3moe", "qwen3.8-27b", 1},
        {"qwen4moe", "qwen4-35b", 2},
        {"gemma4", "gemma4", 3},
        {"mellum", "mellum", 4},
        {"mamba2", "mamba2", 5},
        {"ornith", "ornith", 7},
        {"inkling2", "inkling2-mini", 8},
        {"dory2", "dory2", 6},
    };
    const uint64_t gib = 1024ull * 1024ull * 1024ull;
    for (const auto& c : cases) {
        auto hdr = build_probe_header(c.arch, c.name, 16, 4096);
        ditch_model_probe_t probe{};
        assert(ditch_engine_probe_gguf_header(hdr.data(), hdr.size(), 2 * gib, 16 * gib, 2 * gib, &probe) == DITCH_OK);
        assert(probe.gguf_version == 3);
        assert(probe.layer_count == 16);
        assert(probe.context_length == 4096);
        assert(probe.family == c.expected_family);
        assert(probe.file_size_bytes == 2 * gib);
        assert(std::string(probe.architecture) == c.arch);
        assert(std::string(probe.name) == c.name);
        assert(std::strlen(probe.family_name) > 0);
    }

    // Truncated / invalid header rejection.
    ditch_model_probe_t bad_probe{};
    auto sample_hdr = build_probe_header("mellum", "mellum", 8, 2048);
    assert(ditch_engine_probe_gguf_header(nullptr, 0, 0, 0, 0, &bad_probe) == DITCH_ERR_INVALID_ARG);
    assert(ditch_engine_probe_gguf_header(sample_hdr.data(), 12, 12, gib, 0, &bad_probe) == DITCH_ERR_PARSE);
    assert(ditch_engine_probe_gguf_header(sample_hdr.data(), sample_hdr.size(), 0, gib, 0, nullptr) == DITCH_ERR_INVALID_ARG);

    // Detailed hardware info sanity check.
    ditch_hw_details_t hw{};
    assert(ditch_engine_get_hardware_details(nullptr) == DITCH_ERR_INVALID_ARG);
    assert(ditch_engine_get_hardware_details(&hw) == DITCH_OK);
    assert(hw.logical_cores >= 1 && hw.physical_cores >= 1);
    return 0;
}
