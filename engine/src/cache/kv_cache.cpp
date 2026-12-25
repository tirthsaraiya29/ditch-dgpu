#include "cache/kv_cache.hpp"
#include <cmath>

namespace ditch::cache {

bool CacheKeyIdentity::compatible_with(const CacheKeyIdentity& other) const noexcept {
    return model_hash == other.model_hash &&
           tokenizer_hash == other.tokenizer_hash &&
           context_length == other.context_length &&
           rope_config_hash == other.rope_config_hash &&
           dory_loop_count == other.dory_loop_count &&
           adapter_id == other.adapter_id;
}

PagedKvCache::PagedKvCache(
    CacheKeyIdentity id,
    uint32_t kv_dim,
    uint32_t block_size,
    memory::MemoryBudget* budget
)
    : identity_(std::move(id)),
      kv_dim_(kv_dim == 0 ? 8 : kv_dim),
      block_size_(block_size == 0 ? 16 : block_size),
      budget_(budget) {}

PagedKvCache::~PagedKvCache() noexcept {
    clear();
}

void PagedKvCache::synthesize_kv(
    int32_t token_id,
    uint32_t pos,
    uint32_t dim,
    std::vector<float>& k,
    std::vector<float>& v
) {
    k.resize(dim);
    v.resize(dim);
    for (uint32_t i = 0; i < dim; ++i) {
        float t = static_cast<float>(token_id + 1) * 0.17f + static_cast<float>(pos + 1) * 0.03f;
        k[i] = std::sin(t + static_cast<float>(i) * 0.11f);
        v[i] = std::cos(t + static_cast<float>(i) * 0.09f);
    }
}

ditch_status_t PagedKvCache::eval_incremental(
    const CacheKeyIdentity& req_id,
    const std::vector<int32_t>& full_prompt,
    bool cancelled,
    AppendReport& report
) {
    report = AppendReport{};
    if (!identity_.compatible_with(req_id)) {
        return DITCH_ERR_CACHE_MISMATCH;
    }

    size_t committed = committed_len();
    size_t common = 0;
    while (common < committed && common < full_prompt.size() && entries_[common].token_id == full_prompt[common]) {
        ++common;
    }

    // If prompt diverged inside cached prefix, roll back strictly from divergence point.
    if (common < committed) {
        rollback_from(common);
    }

    if (cancelled) {
        return DITCH_ERR_CANCELLED;
    }

    report.reused_prefix_tokens = common;
    report.full_prefix_recomputed = false;

    size_t suffix_len = full_prompt.size() - common;
    size_t added = 0;
    for (size_t i = common; i < full_prompt.size(); ++i) {
        uint64_t entry_bytes = static_cast<uint64_t>(kv_dim_) * sizeof(float) * 2ull;
        if (budget_) {
            ditch_status_t st = budget_->try_acquire(memory::AllocKind::KvCache, entry_bytes);
            if (st != DITCH_OK) {
                rollback_from(common);
                return st;
            }
            leases_.emplace_back(budget_, memory::AllocKind::KvCache, entry_bytes);
        }
        KvEntry e;
        e.token_id = full_prompt[i];
        e.position = static_cast<uint32_t>(i);
        e.state = TokenSlotState::Committed;
        synthesize_kv(e.token_id, e.position, kv_dim_, e.key, e.value);
        entries_.push_back(std::move(e));
        ++added;
    }

    total_eval_calls_ += added;
    last_suffix_len_ = suffix_len;
    report.evaluated_suffix_tokens = added;
    report.committed_kv_delta = added;
    return DITCH_OK;
}

void PagedKvCache::commit_pending() noexcept {
    for (auto& e : entries_) {
        if (e.state == TokenSlotState::GeneratedPending || e.state == TokenSlotState::InFlight) {
            e.state = TokenSlotState::Committed;
        }
    }
}

void PagedKvCache::rollback_from(size_t pos) noexcept {
    if (pos >= entries_.size()) {
        return;
    }
    entries_.resize(pos);
    if (budget_ && leases_.size() > pos) {
        leases_.resize(pos);
    }
}

void PagedKvCache::clear() noexcept {
    entries_.clear();
    leases_.clear();
    total_eval_calls_ = 0;
    last_suffix_len_ = 0;
}

size_t PagedKvCache::committed_len() const noexcept {
    size_t n = 0;
    for (const auto& e : entries_) {
        if (e.state == TokenSlotState::Committed) ++n;
    }
    return n;
}

void PagedKvCache::clone_into(PagedKvCache& dst) const {
    dst.clear();
    dst.identity_ = identity_;
    dst.kv_dim_ = kv_dim_;
    dst.block_size_ = block_size_;
    dst.entries_ = entries_;
    dst.total_eval_calls_ = total_eval_calls_;
    dst.last_suffix_len_ = last_suffix_len_;
    if (dst.budget_) {
        for (size_t i = 0; i < dst.entries_.size(); ++i) {
            uint64_t b = static_cast<uint64_t>(dst.kv_dim_) * sizeof(float) * 2ull;
            if (dst.budget_->try_acquire(memory::AllocKind::KvCache, b) == DITCH_OK) {
                dst.leases_.emplace_back(dst.budget_, memory::AllocKind::KvCache, b);
            }
        }
    }
}

} // namespace ditch::cache
