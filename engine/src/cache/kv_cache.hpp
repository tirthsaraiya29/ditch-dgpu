#pragma once

#include "ditch_engine.h"
#include "memory/memory.hpp"
#include "quant/quant.hpp"
#include <cstddef>
#include <cstdint>
#include <string>
#include <vector>

namespace ditch::cache {

enum class KvQuantMode : uint8_t {
    F32 = 0,
    F16 = 1,
    Q8_0 = 2,
};

size_t kv_bytes_per_vector(uint32_t dim, KvQuantMode mode) noexcept;
void kv_pack_f16(const float* src, size_t n, std::vector<uint16_t>& dst);
void kv_unpack_f16(const uint16_t* src, size_t n, float* dst) noexcept;
void kv_pack_q8_0(const float* src, size_t n, std::vector<quant::GgufBlockQ8_0>& dst);
void kv_unpack_q8_0(const quant::GgufBlockQ8_0* src, size_t n_blocks, size_t out_n, float* dst) noexcept;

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
    std::vector<uint16_t> key_f16;
    std::vector<uint16_t> value_f16;
    std::vector<quant::GgufBlockQ8_0> key_q8;
    std::vector<quant::GgufBlockQ8_0> value_q8;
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
    PagedKvCache(
        CacheKeyIdentity id,
        uint32_t kv_dim,
        uint32_t block_size,
        memory::MemoryBudget* budget = nullptr,
        KvQuantMode quant_mode = KvQuantMode::F32
    );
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
    KvQuantMode quant_mode() const noexcept { return quant_mode_; }
    uint64_t entry_bytes() const noexcept { return static_cast<uint64_t>(kv_bytes_per_vector(kv_dim_, quant_mode_)) * 2ull; }
    uint64_t total_storage_bytes() const noexcept { return entry_bytes() * static_cast<uint64_t>(entries_.size()); }
    bool decode_entry(size_t idx, std::vector<float>& k, std::vector<float>& v) const;
    const CacheKeyIdentity& identity() const noexcept { return identity_; }
    const std::vector<KvEntry>& entries() const noexcept { return entries_; }

    // Clone committed state for branching conversations.
    ditch_status_t clone_into(PagedKvCache& dst) const;

private:
    CacheKeyIdentity identity_;
    uint32_t kv_dim_;
    uint32_t block_size_;
    memory::MemoryBudget* budget_;
    KvQuantMode quant_mode_;
    std::vector<KvEntry> entries_;
    std::vector<memory::BudgetLease> leases_;
    size_t total_eval_calls_ = 0;
    size_t last_suffix_len_ = 0;

    static void synthesize_kv(int32_t token_id, uint32_t pos, uint32_t dim, std::vector<float>& k, std::vector<float>& v);
};

} // namespace ditch::cache
