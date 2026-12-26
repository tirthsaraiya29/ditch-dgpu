#pragma once

#include "backends/backends.hpp"
#include "cache/kv_cache.hpp"
#include "cache/recurrent_state.hpp"
#include "core/core.hpp"
#include "ditch_engine.h"
#include "memory/memory.hpp"
#include "memory/mmap_file.hpp"
#include "model/gguf_loader.hpp"
#include "model/tokenizer.hpp"
#include "runtime/model_runner.hpp"
#include <atomic>
#include <memory>
#include <mutex>
#include <string>

namespace ditch::runtime {

struct LoadedModel {
    std::unique_ptr<ditch::memory::MmapFile> mmap_file;
    std::unique_ptr<ditch::runtime::ModelRunner> runner;
    ditch::model::Tokenizer tokenizer;
    ditch::model::ModelManifest manifest;
    ditch::cache::KvQuantMode kv_mode = ditch::cache::KvQuantMode::F32;
    uint32_t loaded_max_context = 0;
    bool in_ram = false;
    ditch::memory::BudgetLease weight_lease;
    std::string loaded_model_path;
};

} // namespace ditch::runtime

struct ditch_engine {
    ditch_engine_config_t config{};
    ditch::core::HardwareInfo hw{};
    std::unique_ptr<ditch::memory::MemoryBudget> budget;
    ditch::backends::BackendCapabilities cpu_caps{};
    ditch::backends::BackendCapabilities vulkan_caps{};
    ditch::backends::BackendCapabilities mlx_caps{};
    ditch::backends::BackendCapabilities npu_caps{};
    std::atomic<uint64_t> io_ns{0};
    std::atomic<uint64_t> cpu_ns{0};
    std::atomic<uint64_t> vk_ns{0};
    std::atomic<uint64_t> npu_ns{0};
    std::atomic<uint64_t> sync_ns{0};

    std::mutex model_mu;
    std::shared_ptr<const ditch::runtime::LoadedModel> active_model;
    std::string last_load_error;
    std::atomic<bool> model_loaded{false};
    std::atomic<bool> model_in_ram{false};
};

struct ditch_session {
    ditch_engine_t* engine = nullptr;
    uint64_t session_id = 0;
    std::atomic<bool> cancelled{false};
    std::mutex gen_mu;
    std::string kv_model_path;
    std::unique_ptr<ditch::cache::PagedKvCache> kv;
    std::unique_ptr<ditch::cache::DoryRecurrentState> dory_state;
    ditch::runtime::KvSession kv_session;
};
