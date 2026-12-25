#pragma once

#include "ditch_engine.h"
#include "memory/memory.hpp"
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <vector>

namespace ditch::memory {

struct StreamReadPlan {
    uint64_t offset = 0;
    uint64_t length = 0;
    uint32_t priority = 0;
};

struct StreamStats {
    uint64_t bytes_read = 0;
    uint64_t coalesced_reads = 0;
    uint64_t backpressure_events = 0;
    bool storage_bound = false;
};

// Bounded coalesced read planner & staging buffer for SSD-backed weight streaming.
class SsdStreamer {
public:
    SsdStreamer(size_t staging_bytes, size_t queue_depth, size_t align_bytes = 4096) noexcept;
    ~SsdStreamer() noexcept = default;

    SsdStreamer(const SsdStreamer&) = delete;
    SsdStreamer& operator=(const SsdStreamer&) = delete;

    std::vector<StreamReadPlan> coalesce(const std::vector<StreamReadPlan>& raw) const;
    ditch_status_t submit_prefetch(const StreamReadPlan& plan, MemoryBudget& budget) noexcept;
    void cancel() noexcept { cancelled_.store(true, std::memory_order_release); }
    void reset_cancel() noexcept { cancelled_.store(false, std::memory_order_release); }
    bool is_cancelled() const noexcept { return cancelled_.load(std::memory_order_acquire); }
    StreamStats stats() const noexcept { return stats_; }

private:
    size_t staging_bytes_;
    size_t queue_depth_;
    size_t align_bytes_;
    std::atomic<bool> cancelled_{false};
    StreamStats stats_{};
};

} // namespace ditch::memory
