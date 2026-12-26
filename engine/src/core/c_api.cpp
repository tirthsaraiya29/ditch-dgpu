#include "ditch_engine.h"
#include "arch/registry.hpp"
#include "model/gguf_loader.hpp"
#include "runtime/runtime.hpp"
#include "runtime/scheduler.hpp"
#include "sampling/sampling.hpp"
#include <algorithm>
#include <cstdio>
#include <cstring>
#include <new>
#include <string>
#include <vector>

extern "C" {

ditch_engine_config_t ditch_default_config(void) {
    ditch_engine_config_t cfg{};
    cfg.backend = DITCH_BACKEND_AUTO;
    cfg.power_mode = DITCH_POWER_BALANCED;
    cfg.max_threads = 0;
    cfg.memory_reserve_bytes = 512ull * 1024ull * 1024ull;
    cfg.kv_cache_budget_bytes = 256ull * 1024ull * 1024ull;
    cfg.dory_loop_count = 1;
    cfg.allow_ssd_stream = 0;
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
    // ModelRunner executes on CPU; report actual runtime backend instead of probe capability.
    out->active_backend = DITCH_BACKEND_CPU;
    out->power_mode = engine->config.power_mode;
    out->worker_threads = engine->config.max_threads > 0
        ? engine->config.max_threads
        : ditch::backends::recommended_threads(engine->hw.physical_cores, engine->config.power_mode);
    out->dory_loop_count = engine->config.dory_loop_count;
    out->ssd_stream_enabled = engine->model_loaded.load(std::memory_order_acquire)
        ? (engine->model_in_ram.load(std::memory_order_acquire) ? 0 : engine->config.allow_ssd_stream)
        : engine->config.allow_ssd_stream;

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
    {
        std::lock_guard<std::mutex> lock(engine->model_mu);
        if (engine->active_model) {
            id.model_hash = engine->active_model->loaded_model_path;
            id.tokenizer_hash = engine->active_model->tokenizer.has_vocab() ? "gguf-vocab" : "byte-fallback-v1";
            id.context_length = engine->active_model->loaded_max_context > 0 ? engine->active_model->loaded_max_context : 4096;
            sess->kv_session.mode = engine->active_model->kv_mode;
            sess->kv_session.allocated_mode = engine->active_model->kv_mode;
            sess->kv_model_path = engine->active_model->loaded_model_path;
        } else {
            id.model_hash = "no-model-loaded";
            id.tokenizer_hash = "byte-fallback-v1";
            id.context_length = 4096;
        }
        id.dory_loop_count = dory_loops;
    }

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
    std::lock_guard<std::mutex> lock(session->gen_mu);
    if (session->kv) session->kv->clear();
    if (session->dory_state) session->dory_state->reset();
    session->kv_session.reset();
    return DITCH_OK;
}

ditch_status_t ditch_session_cancel(ditch_session_t* session) {
    if (!session) return DITCH_ERR_INVALID_ARG;
    session->cancelled.store(true, std::memory_order_release);
    return DITCH_OK;
}

uint64_t ditch_session_committed_tokens(const ditch_session_t* session) {
    if (!session) return 0;
    auto* mut_sess = const_cast<ditch_session_t*>(session);
    std::lock_guard<std::mutex> lock(mut_sess->gen_mu);
    if (!session->kv_session.tokens.empty()) {
        return static_cast<uint64_t>(session->kv_session.tokens.size());
    }
    if (!session->kv) return 0;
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
    out->weights_bytes = manifest.total_tensor_bytes;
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

static ditch::cache::KvQuantMode parse_kv_quant_mode(const char* kv_quant) noexcept {
    if (!kv_quant) return ditch::cache::KvQuantMode::F32;
    if (std::strcmp(kv_quant, "f16") == 0) return ditch::cache::KvQuantMode::F16;
    if (std::strcmp(kv_quant, "q8_0") == 0) return ditch::cache::KvQuantMode::Q8_0;
    return ditch::cache::KvQuantMode::F32;
}

ditch_status_t ditch_engine_load_model(
    ditch_engine_t* engine,
    const char* model_path,
    uint32_t max_context,
    const char* kv_quant,
    char* err_buf,
    size_t err_cap
) {
    if (!engine || !model_path || model_path[0] == '\0') {
        copy_cstr(err_buf, err_cap, "invalid engine or model_path");
        return DITCH_ERR_INVALID_ARG;
    }
    const uint64_t t_io_start = ditch::core::now_ns();
    auto mmap = std::make_unique<ditch::memory::MmapFile>();
    ditch_status_t st = mmap->open(model_path, false);
    if (st != DITCH_OK) {
        std::string msg = std::string("failed to mmap model: ") + ditch_status_str(st);
        {
            std::lock_guard<std::mutex> lock(engine->model_mu);
            engine->model_loaded.store(false, std::memory_order_release);
            engine->active_model.reset();
            engine->last_load_error = msg;
        }
        copy_cstr(err_buf, err_cap, msg.c_str());
        return st;
    }
    engine->io_ns.store(ditch::core::now_ns() - t_io_start, std::memory_order_release);

    ditch::model::ModelManifest manifest;
    std::string err;
    st = ditch::model::parse_gguf_bytes(mmap->data(), mmap->size(), manifest, err, true);
    if (st != DITCH_OK) {
        std::lock_guard<std::mutex> lock(engine->model_mu);
        engine->model_loaded.store(false, std::memory_order_release);
        engine->active_model.reset();
        engine->last_load_error = err.empty() ? ditch_status_str(st) : err;
        copy_cstr(err_buf, err_cap, engine->last_load_error.c_str());
        return st;
    }

    const uint32_t target_ctx = max_context > 0
        ? max_context
        : (manifest.context_length > 0 ? std::min<uint32_t>(manifest.context_length, 4096u) : 2048u);
    auto runner = std::make_unique<ditch::runtime::ModelRunner>();
    ditch::runtime::ModelRunnerConfig rcfg;
    rcfg.max_context = target_ctx;
    rcfg.max_threads = engine->config.max_threads;
    rcfg.power_mode = engine->config.power_mode;
    rcfg.use_geglu = (manifest.family == ditch::model::ModelFamily::Gemma4);
    st = runner->bind(manifest, mmap->data(), mmap->size(), rcfg, err);
    if (st != DITCH_OK) {
        std::lock_guard<std::mutex> lock(engine->model_mu);
        engine->model_loaded.store(false, std::memory_order_release);
        engine->active_model.reset();
        engine->last_load_error = err.empty() ? ditch_status_str(st) : err;
        copy_cstr(err_buf, err_cap, engine->last_load_error.c_str());
        return st;
    }

    auto loaded = std::make_shared<ditch::runtime::LoadedModel>();
    if (!manifest.tokenizer_tokens.empty()) {
        ditch::model::SpecialTokens specials{-1, -1, -1, -1, -1, -1, -1};
        if (manifest.bos_token_id >= 0) specials.bos = manifest.bos_token_id;
        if (manifest.eos_token_id >= 0) specials.eos = manifest.eos_token_id;
        if (manifest.eot_token_id >= 0) specials.eot = manifest.eot_token_id;
        ditch::model::TokenizerModel tok_kind = ditch::model::TokenizerModel::Auto;
        if (manifest.tokenizer_model == "gpt2") {
            tok_kind = ditch::model::TokenizerModel::Gpt2;
        } else if (manifest.tokenizer_model == "llama") {
            tok_kind = ditch::model::TokenizerModel::SentencePiece;
        }
        loaded->tokenizer.load_vocab(
            manifest.tokenizer_tokens,
            manifest.tokenizer_scores,
            manifest.tokenizer_merges,
            &specials,
            tok_kind
        );
    }
    loaded->mmap_file = std::move(mmap);
    loaded->runner = std::move(runner);
    loaded->manifest = std::move(manifest);
    loaded->kv_mode = parse_kv_quant_mode(kv_quant);
    loaded->loaded_max_context = target_ctx;
    loaded->loaded_model_path = model_path;

    // Load model pages into RAM when it fits within available memory minus reserve.
    const auto hw = ditch::core::probe_hardware();
    const uint64_t reserve = engine->config.memory_reserve_bytes;
    const uint64_t avail = hw.available_ram_bytes > reserve ? (hw.available_ram_bytes - reserve) : 0;
    const uint64_t model_bytes = static_cast<uint64_t>(loaded->mmap_file->size());
    bool fits_in_ram = (avail > 0 && model_bytes <= avail);
    if (fits_in_ram && engine->budget) {
        if (engine->budget->try_acquire(ditch::memory::AllocKind::Weights, model_bytes) == DITCH_OK) {
            loaded->weight_lease = ditch::memory::BudgetLease(
                engine->budget.get(),
                ditch::memory::AllocKind::Weights,
                model_bytes
            );
        } else {
            fits_in_ram = false;
        }
    }
    if (fits_in_ram) {
        loaded->mmap_file->prefault_pages();
    }
    loaded->in_ram = fits_in_ram;

    std::lock_guard<std::mutex> lock(engine->model_mu);
    engine->active_model = std::move(loaded);
    engine->last_load_error.clear();
    engine->model_in_ram.store(fits_in_ram, std::memory_order_release);
    engine->model_loaded.store(true, std::memory_order_release);
    copy_cstr(err_buf, err_cap, "");
    return DITCH_OK;
}

ditch_status_t ditch_engine_unload_model(ditch_engine_t* engine) {
    if (!engine) return DITCH_ERR_INVALID_ARG;
    std::lock_guard<std::mutex> lock(engine->model_mu);
    engine->model_loaded.store(false, std::memory_order_release);
    engine->model_in_ram.store(false, std::memory_order_release);
    engine->active_model.reset();
    engine->last_load_error.clear();
    return DITCH_OK;
}

ditch_status_t ditch_engine_model_status(const ditch_engine_t* engine, ditch_model_status_t* out) {
    if (!engine || !out) return DITCH_ERR_INVALID_ARG;
    *out = ditch_model_status_t{};
    auto* mut_engine = const_cast<ditch_engine_t*>(engine);
    std::lock_guard<std::mutex> lock(mut_engine->model_mu);
    out->loaded = engine->active_model ? 1u : 0u;
    out->active_backend = DITCH_BACKEND_CPU;
    out->vocab_size = (engine->active_model && engine->active_model->runner)
        ? engine->active_model->runner->vocab_size()
        : 0u;
    out->context_limit = engine->active_model ? engine->active_model->loaded_max_context : 0u;
    copy_cstr(
        out->model_path,
        sizeof(out->model_path),
        engine->active_model ? engine->active_model->loaded_model_path.c_str() : ""
    );
    copy_cstr(out->last_error, sizeof(out->last_error), engine->last_load_error.c_str());
    return DITCH_OK;
}

ditch_status_t ditch_session_generate_ex(
    ditch_session_t* session,
    const char* prompt_utf8,
    uint32_t max_tokens,
    const ditch_gen_params_t* params,
    ditch_token_cb_t on_token,
    void* user_data,
    ditch_gen_stats_t* out_stats
) {
    if (!session || !session->engine || !prompt_utf8 || max_tokens == 0) {
        return DITCH_ERR_INVALID_ARG;
    }
    ditch_engine_t* engine = session->engine;
    std::shared_ptr<const ditch::runtime::LoadedModel> loaded;
    {
        std::lock_guard<std::mutex> lock(engine->model_mu);
        loaded = engine->active_model;
    }
    if (!loaded || !loaded->runner) {
        return DITCH_ERR_UNSUPPORTED;
    }

    std::lock_guard<std::mutex> gen_lock(session->gen_mu);
    if (session->kv_model_path != loaded->loaded_model_path || session->kv_session.mode != loaded->kv_mode) {
        session->kv_session.mode = loaded->kv_mode;
        session->kv_session.reset();
        session->kv_model_path = loaded->loaded_model_path;
    }

    session->cancelled.store(false, std::memory_order_release);
    std::vector<int32_t> tokens = loaded->tokenizer.encode(prompt_utf8, true);
    if (tokens.empty()) {
        return DITCH_ERR_INVALID_ARG;
    }
    if (tokens.size() >= loaded->loaded_max_context) {
        return DITCH_ERR_INVALID_ARG;
    }
    const uint32_t prompt_count = static_cast<uint32_t>(tokens.size());
    const uint32_t vocab_size = loaded->runner->vocab_size();
    if (!loaded->tokenizer.has_vocab()) {
        for (auto& tid : tokens) {
            if (tid < 0 || static_cast<uint32_t>(tid) >= vocab_size) {
                tid = 0;
            }
        }
    } else {
        for (size_t i = 0; i < tokens.size(); ++i) {
            const int32_t tid = tokens[i];
            if (tid < 0 || static_cast<uint32_t>(tid) >= vocab_size) {
                std::fprintf(stderr, "ditch: prompt token out of range at index %zu (id=%d, vocab_size=%u)\n",
                             i, tid, vocab_size);
                return DITCH_ERR_PARSE;
            }
        }
    }

    ditch::sampling::SamplerConfig scfg{};
    if (params) {
        scfg.temperature = params->temperature;
        scfg.top_k = params->top_k;
        scfg.top_p = params->top_p > 0.0f ? params->top_p : 1.0f;
        scfg.min_p = params->min_p;
        scfg.repeat_penalty = params->repeat_penalty >= 1.0f ? params->repeat_penalty : 1.0f;
        scfg.seed = params->seed;
    }
    std::mt19937_64 rng(scfg.seed);

    std::vector<float> logits;
    ditch::runtime::RunnerStageTimings tm{};
    size_t reused_prefix = 0;
    const uint64_t t_start = ditch::core::now_ns();

    uint32_t generated = 0;
    for (uint32_t step = 0; step < max_tokens; ++step) {
        if (session->cancelled.load(std::memory_order_relaxed)) {
            return DITCH_ERR_CANCELLED;
        }
        size_t step_reused = 0;
        ditch_status_t st = loaded->runner->eval_prompt(
            tokens,
            session->kv_session,
            logits,
            &tm,
            &session->cancelled,
            &step_reused
        );
        if (st != DITCH_OK) {
            return st;
        }
        if (step == 0) {
            reused_prefix = step_reused;
        }
        const int32_t next = ditch::sampling::sample_token(logits, tokens, scfg, rng);
        const int32_t eos = loaded->tokenizer.specials().eos;
        const int32_t eot = loaded->tokenizer.specials().eot;
        if ((eos >= 0 && next == eos) || (eot >= 0 && next == eot)) {
            break;
        }
        tokens.push_back(next);
        ++generated;
        if (on_token) {
            const std::string piece = loaded->tokenizer.decode({next});
            if (!piece.empty()) {
                on_token(piece.data(), piece.size(), user_data);
            }
        }
        if (tokens.size() >= loaded->loaded_max_context) {
            break;
        }
    }

    const uint64_t total_ns = ditch::core::now_ns() - t_start;
    engine->cpu_ns.store(total_ns, std::memory_order_release);
    if (out_stats) {
        out_stats->prompt_tokens = prompt_count;
        out_stats->completion_tokens = generated;
        out_stats->duration_ns = total_ns;
        out_stats->reused_prefix_tokens = static_cast<uint64_t>(reused_prefix);
    }
    return DITCH_OK;
}

ditch_status_t ditch_session_generate(
    ditch_session_t* session,
    const char* prompt_utf8,
    uint32_t max_tokens,
    ditch_token_cb_t on_token,
    void* user_data,
    ditch_gen_stats_t* out_stats
) {
    return ditch_session_generate_ex(session, prompt_utf8, max_tokens, nullptr, on_token, user_data, out_stats);
}

} // extern "C"
