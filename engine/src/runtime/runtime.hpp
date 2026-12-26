#pragma once

#include "backends/backends.hpp"
#include "cache/kv_cache.hpp"
#include "cache/recurrent_state.hpp"
#include "core/core.hpp"
#include "ditch_engine.h"
#include "memory/memory.hpp"
#include <atomic>
#include <memory>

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
};

struct ditch_session {
    ditch_engine_t* engine = nullptr;
    uint64_t session_id = 0;
    std::atomic<bool> cancelled{false};
    std::unique_ptr<ditch::cache::PagedKvCache> kv;
    std::unique_ptr<ditch::cache::DoryRecurrentState> dory_state;
};
