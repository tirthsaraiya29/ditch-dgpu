#include "ditch_engine.hpp"
#include "graph/graph.hpp"
#include "backends/backends.hpp"
#include <cassert>
#include <string>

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
    return 0;
}
