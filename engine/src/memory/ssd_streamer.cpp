#include "memory/ssd_streamer.hpp"
#include "core/core.hpp"
#include <algorithm>

namespace ditch::memory {

SsdStreamer::SsdStreamer(size_t staging_bytes, size_t queue_depth, size_t align_bytes) noexcept
    : staging_bytes_(staging_bytes),
      queue_depth_(queue_depth == 0 ? 1 : queue_depth),
      align_bytes_(align_bytes == 0 ? 4096 : align_bytes) {}

std::vector<StreamReadPlan> SsdStreamer::coalesce(const std::vector<StreamReadPlan>& raw) const {
    if (raw.empty()) {
        return {};
    }
    std::vector<StreamReadPlan> sorted = raw;
    std::sort(sorted.begin(), sorted.end(), [](const StreamReadPlan& a, const StreamReadPlan& b) {
        return a.offset < b.offset;
    });

    std::vector<StreamReadPlan> out;
    for (const auto& r : sorted) {
        if (r.length == 0) continue;
        uint64_t aligned_off = (r.offset / align_bytes_) * align_bytes_;
        uint64_t end = 0;
        if (!core::checked_add_u64(r.offset, r.length, end)) {
            continue;
        }
        uint64_t padded = 0;
        if (!core::checked_add_u64(end, align_bytes_ - 1, padded)) {
            padded = UINT64_MAX - (UINT64_MAX % align_bytes_);
        }
        uint64_t aligned_end = (padded / align_bytes_) * align_bytes_;
        if (aligned_end <= aligned_off) {
            continue;
        }
        uint64_t aligned_len = aligned_end - aligned_off;
        uint64_t cur_end = 0;
        if (!out.empty() &&
            core::checked_add_u64(out.back().offset, out.back().length, cur_end) &&
            aligned_off <= cur_end) {
            uint64_t new_end = std::max(cur_end, aligned_end);
            out.back().length = new_end - out.back().offset;
            out.back().priority = std::max(out.back().priority, r.priority);
        } else {
            out.push_back(StreamReadPlan{aligned_off, aligned_len, r.priority});
        }
    }
    return out;
}

ditch_status_t SsdStreamer::submit_prefetch(const StreamReadPlan& plan, MemoryBudget& budget) noexcept {
    if (is_cancelled()) {
        return DITCH_ERR_CANCELLED;
    }
    if (budget.recommended_action().stop_prefetch) {
        ++stats_.backpressure_events;
        return DITCH_ERR_OUT_OF_MEMORY;
    }
    if (plan.length > staging_bytes_) {
        ++stats_.backpressure_events;
        stats_.storage_bound = true;
        return DITCH_ERR_OUT_OF_MEMORY;
    }
    if (stats_.coalesced_reads >= queue_depth_) {
        ++stats_.backpressure_events;
    }
    stats_.bytes_read += plan.length;
    ++stats_.coalesced_reads;
    return DITCH_OK;
}

} // namespace ditch::memory
