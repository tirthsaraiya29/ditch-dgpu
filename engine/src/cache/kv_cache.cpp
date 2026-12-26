#include "cache/kv_cache.hpp"
#include <algorithm>
#include <cmath>

namespace ditch::cache {

size_t kv_bytes_per_vector(uint32_t dim, KvQuantMode mode) noexcept {
    switch (mode) {
        case KvQuantMode::F32: return static_cast<size_t>(dim) * sizeof(float);
        case KvQuantMode::F16: return static_cast<size_t>(dim) * sizeof(uint16_t);
        case KvQuantMode::Q8_0: {
            const size_t blocks = (static_cast<size_t>(dim) + 31u) / 32u;
            return blocks * sizeof(quant::GgufBlockQ8_0);
        }
    }
    return static_cast<size_t>(dim) * sizeof(float);
}

void kv_pack_f16(const float* src, size_t n, std::vector<uint16_t>& dst) {
    dst.resize(n);
    for (size_t i = 0; i < n; ++i) {
        dst[i] = quant::f32_to_f16(src[i]);
    }
}

void kv_unpack_f16(const uint16_t* src, size_t n, float* dst) noexcept {
    for (size_t i = 0; i < n; ++i) {
        dst[i] = quant::f16_to_f32(src[i]);
    }
}

void kv_pack_q8_0(const float* src, size_t n, std::vector<quant::GgufBlockQ8_0>& dst) {
    const size_t n_blocks = (n + 31u) / 32u;
    dst.assign(n_blocks, quant::GgufBlockQ8_0{});
    for (size_t b = 0; b < n_blocks; ++b) {
        const size_t base = b * 32u;
        float amax = 0.0f;
        for (size_t i = 0; i < 32u; ++i) {
            const float v = (base + i < n) ? src[base + i] : 0.0f;
            amax = std::max(amax, std::fabs(v));
        }
        const float scale = amax / 127.0f;
        dst[b].d = quant::f32_to_f16(scale);
        const float d_f32 = quant::f16_to_f32(dst[b].d);
        const float inv = d_f32 > 0.0f ? (1.0f / d_f32) : 0.0f;
        for (size_t i = 0; i < 32u; ++i) {
            const float v = (base + i < n) ? src[base + i] : 0.0f;
            const int q = std::clamp(static_cast<int>(std::lround(v * inv)), -127, 127);
            dst[b].qs[i] = static_cast<int8_t>(q);
        }
    }
}

void kv_unpack_q8_0(const quant::GgufBlockQ8_0* src, size_t n_blocks, size_t out_n, float* dst) noexcept {
    size_t written = 0;
    for (size_t b = 0; b < n_blocks && written < out_n; ++b) {
        const float s = quant::f16_to_f32(src[b].d);
        for (size_t i = 0; i < 32u && written < out_n; ++i, ++written) {
            dst[written] = static_cast<float>(src[b].qs[i]) * s;
        }
    }
}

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
    memory::MemoryBudget* budget,
    KvQuantMode quant_mode
)
    : identity_(std::move(id)),
      kv_dim_(kv_dim == 0 ? 8 : kv_dim),
      block_size_(block_size == 0 ? 16 : block_size),
      budget_(budget),
      quant_mode_(quant_mode) {}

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
    const uint64_t per_entry_bytes = entry_bytes();
    for (size_t i = common; i < full_prompt.size(); ++i) {
        if (budget_) {
            ditch_status_t st = budget_->try_acquire(memory::AllocKind::KvCache, per_entry_bytes);
            if (st != DITCH_OK) {
                rollback_from(common);
                return st;
            }
            leases_.emplace_back(budget_, memory::AllocKind::KvCache, per_entry_bytes);
        }
        KvEntry e;
        e.token_id = full_prompt[i];
        e.position = static_cast<uint32_t>(i);
        e.state = TokenSlotState::Committed;
        std::vector<float> k_tmp, v_tmp;
        synthesize_kv(e.token_id, e.position, kv_dim_, k_tmp, v_tmp);
        if (quant_mode_ == KvQuantMode::F16) {
            kv_pack_f16(k_tmp.data(), k_tmp.size(), e.key_f16);
            kv_pack_f16(v_tmp.data(), v_tmp.size(), e.value_f16);
        } else if (quant_mode_ == KvQuantMode::Q8_0) {
            kv_pack_q8_0(k_tmp.data(), k_tmp.size(), e.key_q8);
            kv_pack_q8_0(v_tmp.data(), v_tmp.size(), e.value_q8);
        } else {
            e.key = std::move(k_tmp);
            e.value = std::move(v_tmp);
        }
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

bool PagedKvCache::decode_entry(size_t idx, std::vector<float>& k, std::vector<float>& v) const {
    if (idx >= entries_.size()) return false;
    const KvEntry& e = entries_[idx];
    if (quant_mode_ == KvQuantMode::F16) {
        if (e.key_f16.size() < kv_dim_ || e.value_f16.size() < kv_dim_) return false;
        k.resize(kv_dim_);
        v.resize(kv_dim_);
        kv_unpack_f16(e.key_f16.data(), kv_dim_, k.data());
        kv_unpack_f16(e.value_f16.data(), kv_dim_, v.data());
    } else if (quant_mode_ == KvQuantMode::Q8_0) {
        if (e.key_q8.size() * 32u < kv_dim_ || e.value_q8.size() * 32u < kv_dim_) return false;
        k.resize(kv_dim_);
        v.resize(kv_dim_);
        kv_unpack_q8_0(e.key_q8.data(), e.key_q8.size(), kv_dim_, k.data());
        kv_unpack_q8_0(e.value_q8.data(), e.value_q8.size(), kv_dim_, v.data());
    } else {
        if (e.key.size() < kv_dim_ || e.value.size() < kv_dim_) return false;
        k = e.key;
        v = e.value;
    }
    return true;
}

ditch_status_t PagedKvCache::clone_into(PagedKvCache& dst) const {
    dst.clear();
    dst.identity_ = identity_;
    dst.kv_dim_ = kv_dim_;
    dst.block_size_ = block_size_;
    dst.quant_mode_ = quant_mode_;
    dst.entries_ = entries_;
    dst.total_eval_calls_ = total_eval_calls_;
    dst.last_suffix_len_ = last_suffix_len_;
    if (dst.budget_) {
        const uint64_t b = dst.entry_bytes();
        for (size_t i = 0; i < dst.entries_.size(); ++i) {
            ditch_status_t st = dst.budget_->try_acquire(memory::AllocKind::KvCache, b);
            if (st != DITCH_OK) {
                dst.clear();
                return st;
            }
            dst.leases_.emplace_back(dst.budget_, memory::AllocKind::KvCache, b);
        }
    }
    return DITCH_OK;
}

} // namespace ditch::cache
