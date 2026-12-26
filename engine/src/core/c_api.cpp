#include "ditch_engine.h"
#include "arch/registry.hpp"
#include "model/gguf_loader.hpp"
#include "runtime/runtime.hpp"
#include "runtime/scheduler.hpp"
#include <cstring>
#include <new>
#include <string>

extern "C" {

ditch_engine_config_t ditch_default_config(void) {
    ditch_engine_config_t cfg{};
    cfg.backend = DITCH_BACKEND_AUTO;
    cfg.power_mode = DITCH_POWER_BALANCED;
    cfg.max_threads = 0;
    cfg.memory_reserve_bytes = 512ull * 1024ull * 1024ull;
    cfg.kv_cache_budget_bytes = 256ull * 1024ull * 1024ull;
    cfg.dory_loop_count = 1;
    cfg.allow_ssd_stream = 1;
    return cfg;
}

ditch_status_t ditch_probe_capabilities(ditch_capabilities_t* out) {
    if (!out) return DITCH_ERR_INVALID_ARG;
    auto hw = ditch::core::probe_hardware();
    auto vk = ditch::backends::probe_vulkan();
    auto mlx = ditch::backends::probe_mlx();
    auto npu = ditch::backends::probe_npu();

    out->abi_major = DITCH_ABI_MAJOR;
    out->abi_minor = DITCH_ABI_MINOR;
    out->logical_cores = hw.logical_cores;
    out->total_ram_bytes = hw.total_ram_bytes;
    out->available_ram_bytes = hw.available_ram_bytes;
    out->has_sse2 = hw.has_sse2 ? 1 : 0;
    out->has_avx2 = hw.has_avx2 ? 1 : 0;
    out->has_avx512 = hw.has_avx512 ? 1 : 0;
    out->has_neon = hw.has_neon ? 1 : 0;
    out->has_vulkan = vk.available ? 1 : 0;
    out->has_mlx = mlx.available ? 1 : 0;
    out->has_npu = npu.available ? 1 : 0;
    out->reserved = 0;
    return DITCH_OK;
}

ditch_status_t ditch_engine_create(const ditch_engine_config_t* cfg, ditch_engine_t** out) {
    if (!cfg || !out) return DITCH_ERR_INVALID_ARG;
    *out = nullptr;
    if (cfg->dory_loop_count < 1 || cfg->dory_loop_count > 4) {
        return DITCH_ERR_INVALID_ARG;
    }

    auto engine = std::unique_ptr<ditch_engine>(new (std::nothrow) ditch_engine());
    if (!engine) return DITCH_ERR_OUT_OF_MEMORY;

    engine->config = *cfg;
    engine->hw = ditch::core::probe_hardware();
    engine->cpu_caps = ditch::backends::probe_cpu();
    engine->vulkan_caps = ditch::backends::probe_vulkan();
    engine->mlx_caps = ditch::backends::probe_mlx();
    engine->npu_caps = ditch::backends::probe_npu();

    uint64_t total = engine->hw.total_ram_bytes > 0 ? engine->hw.total_ram_bytes : (4ull * 1024ull * 1024ull * 1024ull);
    engine->budget = std::make_unique<ditch::memory::MemoryBudget>(total, cfg->memory_reserve_bytes);
    *out = engine.release();
    return DITCH_OK;
}

void ditch_engine_destroy(ditch_engine_t* engine) {
    delete engine;
}

ditch_status_t ditch_engine_memory_stats(const ditch_engine_t* engine, ditch_memory_stats_t* out) {
    if (!engine || !out || !engine->budget) return DITCH_ERR_INVALID_ARG;
    *out = engine->budget->snapshot();
    return DITCH_OK;
}

ditch_status_t ditch_engine_get_telemetry(const ditch_engine_t* engine, ditch_engine_telemetry_t* out) {
    if (!engine || !out) return DITCH_ERR_INVALID_ARG;
    *out = ditch_engine_telemetry_t{};
    out->active_backend = engine->config.backend == DITCH_BACKEND_AUTO
        ? (engine->vulkan_caps.available ? DITCH_BACKEND_VULKAN : DITCH_BACKEND_CPU)
        : engine->config.backend;
    out->power_mode = engine->config.power_mode;
    out->worker_threads = engine->config.max_threads > 0
        ? engine->config.max_threads
        : ditch::backends::recommended_threads(engine->hw.physical_cores, engine->config.power_mode);
    out->dory_loop_count = engine->config.dory_loop_count;
    out->ssd_stream_enabled = engine->config.allow_ssd_stream;

    ditch::runtime::StageTimings tm{};
    tm.io_ns = engine->io_ns.load(std::memory_order_acquire);
    tm.cpu_ns = engine->cpu_ns.load(std::memory_order_acquire);
    tm.vk_ns = engine->vk_ns.load(std::memory_order_acquire);
    tm.npu_ns = engine->npu_ns.load(std::memory_order_acquire);
    tm.sync_ns = engine->sync_ns.load(std::memory_order_acquire);

    out->io_ns = tm.io_ns;
    out->cpu_ns = tm.cpu_ns;
    out->vk_ns = tm.vk_ns;
    out->npu_ns = tm.npu_ns;
    out->sync_ns = tm.sync_ns;
    out->bottleneck = tm.classify_bottleneck();
    return DITCH_OK;
}

ditch_status_t ditch_engine_set_telemetry_sample(
    ditch_engine_t* engine,
    uint64_t io_ns,
    uint64_t cpu_ns,
    uint64_t vk_ns,
    uint64_t npu_ns,
    uint64_t sync_ns
) {
    if (!engine) return DITCH_ERR_INVALID_ARG;
    engine->io_ns.store(io_ns, std::memory_order_release);
    engine->cpu_ns.store(cpu_ns, std::memory_order_release);
    engine->vk_ns.store(vk_ns, std::memory_order_release);
    engine->npu_ns.store(npu_ns, std::memory_order_release);
    engine->sync_ns.store(sync_ns, std::memory_order_release);
    return DITCH_OK;
}

ditch_status_t ditch_engine_set_power_mode(ditch_engine_t* engine, ditch_power_mode_t mode) {
    if (!engine) return DITCH_ERR_INVALID_ARG;
    if (mode > DITCH_POWER_QUIET) return DITCH_ERR_INVALID_ARG;
    engine->config.power_mode = mode;
    return DITCH_OK;
}

ditch_status_t ditch_session_create(
    ditch_engine_t* engine,
    uint64_t session_id,
    uint8_t dory_loops,
    ditch_session_t** out
) {
    if (!engine || !out) return DITCH_ERR_INVALID_ARG;
    *out = nullptr;
    if (dory_loops < 1 || dory_loops > 4) return DITCH_ERR_INVALID_ARG;

    auto sess = std::unique_ptr<ditch_session>(new (std::nothrow) ditch_session());
    if (!sess) return DITCH_ERR_OUT_OF_MEMORY;

    ditch::cache::CacheKeyIdentity id;
    id.model_hash = "no-model-loaded";
    id.tokenizer_hash = "byte-fallback-v1";
    id.context_length = 4096;
    id.dory_loop_count = dory_loops;

    sess->engine = engine;
    sess->session_id = session_id;
    sess->kv = std::make_unique<ditch::cache::PagedKvCache>(id, 16, 16, engine->budget.get());
    sess->dory_state = std::make_unique<ditch::cache::DoryRecurrentState>(dory_loops, 32, engine->budget.get());
    *out = sess.release();
    return DITCH_OK;
}

void ditch_session_destroy(ditch_session_t* session) {
    delete session;
}

ditch_status_t ditch_session_set_dory_loops(ditch_session_t* session, uint8_t loops) {
    if (!session || !session->dory_state || !session->kv) return DITCH_ERR_INVALID_ARG;
    if (loops < 1 || loops > 4) return DITCH_ERR_INVALID_ARG;
    if (loops != session->dory_state->loop_count()) {
        // Semantics change: clear KV cache and rebuild recurrent state.
        session->kv->clear();
        return session->dory_state->set_loop_count(loops);
    }
    return DITCH_OK;
}

ditch_status_t ditch_session_clear_cache(ditch_session_t* session) {
    if (!session) return DITCH_ERR_INVALID_ARG;
    if (session->kv) session->kv->clear();
    if (session->dory_state) session->dory_state->clear();
    return DITCH_OK;
}

ditch_status_t ditch_session_cancel(ditch_session_t* session) {
    if (!session) return DITCH_ERR_INVALID_ARG;
    session->cancelled.store(true, std::memory_order_release);
    return DITCH_OK;
}

uint64_t ditch_session_committed_tokens(const ditch_session_t* session) {
    if (!session || !session->kv) return 0;
    return static_cast<uint64_t>(session->kv->committed_len());
}

const char* ditch_status_str(ditch_status_t status) {
    switch (status) {
        case DITCH_OK: return "ok";
        case DITCH_ERR_INVALID_ARG: return "invalid argument";
        case DITCH_ERR_OUT_OF_MEMORY: return "out of memory";
        case DITCH_ERR_IO: return "io error";
        case DITCH_ERR_PARSE: return "parse error";
        case DITCH_ERR_UNSUPPORTED: return "unsupported";
        case DITCH_ERR_CANCELLED: return "cancelled";
        case DITCH_ERR_BACKEND: return "backend error";
        case DITCH_ERR_CACHE_MISMATCH: return "cache key mismatch";
    }
    return "unknown";
}

static void copy_cstr(char* dst, size_t dst_size, const char* src) noexcept {
    if (!dst || dst_size == 0) return;
    if (!src) {
        dst[0] = '\0';
        return;
    }
    std::strncpy(dst, src, dst_size - 1);
    dst[dst_size - 1] = '\0';
}

ditch_status_t ditch_engine_probe_gguf_header(
    const uint8_t* data,
    size_t size,
    uint64_t file_size_bytes,
    uint64_t avail_ram_bytes,
    uint64_t reserve_bytes,
    ditch_model_probe_t* out
) {
    if (!data || size == 0 || !out) return DITCH_ERR_INVALID_ARG;
    *out = ditch_model_probe_t{};

    ditch::model::ModelManifest manifest;
    std::string err;
    ditch_status_t st = ditch::model::parse_gguf_bytes(data, size, manifest, err);
    if (st != DITCH_OK) return st;

    const auto profile = ditch::arch::lookup_arch_profile(manifest.architecture, manifest.model_name);
    const uint32_t target_ctx = manifest.context_length > 0 ? manifest.context_length : 4096u;
    const auto plan = ditch::arch::compute_memory_plan(manifest, profile, avail_ram_bytes, reserve_bytes, target_ctx);

    out->gguf_version = manifest.gguf_version;
    out->context_length = manifest.context_length;
    out->layer_count = manifest.layer_count;
    out->embedding_dim = manifest.embedding_dim;
    out->head_count = manifest.head_count;
    out->kv_head_count = manifest.kv_head_count;
    out->expert_count = manifest.expert_count;
    out->expert_used_count = manifest.expert_used_count;
    out->sliding_window = manifest.sliding_window > 0 ? manifest.sliding_window : profile.default_sliding_window;
    out->ssm_state_size = manifest.ssm_state_size;
    out->vocab_size = static_cast<uint32_t>(manifest.vocab_size);
    out->family = static_cast<uint32_t>(manifest.family);
    out->residency_policy = static_cast<uint32_t>(plan.strategy);
    out->fits_in_ram = plan.fits_in_ram ? 1u : 0u;
    out->file_size_bytes = file_size_bytes;
    out->weights_bytes = plan.active_weight_bytes + plan.expert_bytes;
    out->kv_bytes_estimate = plan.kv_cache_bytes;
    out->recurrent_bytes_estimate = plan.recurrent_state_bytes;
    out->reserve_bytes = plan.reserve_bytes;
    copy_cstr(out->architecture, sizeof(out->architecture), manifest.architecture.c_str());
    copy_cstr(out->name, sizeof(out->name), manifest.model_name.c_str());
    copy_cstr(out->family_name, sizeof(out->family_name), profile.name);
    return DITCH_OK;
}

ditch_status_t ditch_engine_get_hardware_details(ditch_hw_details_t* out) {
    if (!out) return DITCH_ERR_INVALID_ARG;
    *out = ditch_hw_details_t{};

    const auto hw = ditch::core::probe_hardware();
    const auto vk = ditch::backends::probe_vulkan();

    out->physical_cores = hw.physical_cores;
    out->logical_cores = hw.logical_cores;
    out->has_f16c = hw.has_f16c ? 1 : 0;
    out->has_avx2 = hw.has_avx2 ? 1 : 0;
    out->has_avx512 = hw.has_avx512 ? 1 : 0;
    out->has_neon = hw.has_neon ? 1 : 0;
    out->has_vulkan = vk.available ? 1 : 0;
    out->vulkan_memory_bytes = vk.available ? vk.reported_memory_bytes : 0;
    copy_cstr(out->vulkan_device, sizeof(out->vulkan_device), vk.available ? vk.device_name.c_str() : "");
    return DITCH_OK;
}

} // extern "C"
