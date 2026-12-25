#pragma once

#include "ditch_engine.h"
#include "memory/memory.hpp"
#include <cstddef>
#include <cstdint>
#include <string>
#include <vector>

namespace ditch::cache {

struct CacheKeyIdentity {
    std::string model_hash;
    std::string tokenizer_hash;
    uint32_t context_length = 0;
    uint32_t rope_config_hash = 0;
    uint8_t dory_loop_count = 1;
    std::string adapter_id;

    bool compatible_with(const CacheKeyIdentity& other) const noexcept;
};

enum class TokenSlotState : uint8_t {
    Committed = 0,
    InFlight = 1,
    GeneratedPending = 2,
    Speculative = 3,
    Discarded = 4,
};

struct KvEntry {
    int32_t token_id = 0;
    uint32_t position = 0;
    TokenSlotState state = TokenSlotState::Committed;
    std::vector<float> key;
    std::vector<float> value;
};

struct AppendReport {
    size_t reused_prefix_tokens = 0;
    size_t evaluated_suffix_tokens = 0;
    size_t committed_kv_delta = 0;
    bool full_prefix_recomputed = false;
};

// Append-only, prefix-reusing paged KV cache with strict identity and cancellation safety.
class PagedKvCache {
public:
    PagedKvCache(CacheKeyIdentity id, uint32_t kv_dim, uint32_t block_size, memory::MemoryBudget* budget = nullptr);
    ~PagedKvCache() noexcept;

    PagedKvCache(const PagedKvCache&) = delete;
    PagedKvCache& operator=(const PagedKvCache&) = delete;

    // Matches reusable prefix, evaluates ONLY uncached suffix, appends |S| entries.
    ditch_status_t eval_incremental(
        const CacheKeyIdentity& req_id,
        const std::vector<int32_t>& full_prompt,
        bool cancelled,
        AppendReport& report
    );

    void commit_pending() noexcept;
    void rollback_from(size_t pos) noexcept;
    void clear() noexcept;

    size_t committed_len() const noexcept;
    size_t total_eval_calls() const noexcept { return total_eval_calls_; }
    size_t last_suffix_len() const noexcept { return last_suffix_len_; }
    const CacheKeyIdentity& identity() const noexcept { return identity_; }
    const std::vector<KvEntry>& entries() const noexcept { return entries_; }

    // Clone committed state for branching conversations.
    void clone_into(PagedKvCache& dst) const;

private:
    CacheKeyIdentity identity_;
    uint32_t kv_dim_;
    uint32_t block_size_;
    memory::MemoryBudget* budget_;
    std::vector<KvEntry> entries_;
    std::vector<memory::BudgetLease> leases_;
    size_t total_eval_calls_ = 0;
    size_t last_suffix_len_ = 0;

    static void synthesize_kv(int32_t token_id, uint32_t pos, uint32_t dim, std::vector<float>& k, std::vector<float>& v);
};

} // namespace ditch::cache
