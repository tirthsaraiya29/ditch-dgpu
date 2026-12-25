#include "cache/kv_cache.hpp"
#include "memory/memory.hpp"
#include <cassert>
#include <cmath>
#include <vector>

// Release-blocking invariant test (Spec Sections 11, 12, 24):
// P+S from empty MUST match cached P + append S, with zero prefix recompute
// and committed_kv_delta == |S|.
int main() {
    ditch::memory::MemoryBudget budget(1024 * 1024, 64 * 1024);
    ditch::cache::CacheKeyIdentity id{"model-sha-1", "tok-v1", 4096, 100, 1, ""};

    std::vector<int32_t> P{10, 20, 30, 40, 50};
    std::vector<int32_t> S{60, 70, 80};
    std::vector<int32_t> PS = P;
    PS.insert(PS.end(), S.begin(), S.end());

    ditch::cache::PagedKvCache full_cache(id, 16, 4, &budget);
    ditch::cache::AppendReport r_full;
    assert(full_cache.eval_incremental(id, PS, false, r_full) == DITCH_OK);
    assert(r_full.reused_prefix_tokens == 0);
    assert(r_full.evaluated_suffix_tokens == PS.size());
    assert(r_full.committed_kv_delta == PS.size());

    ditch::cache::PagedKvCache inc_cache(id, 16, 4, &budget);
    ditch::cache::AppendReport r_p, r_s;
    assert(inc_cache.eval_incremental(id, P, false, r_p) == DITCH_OK);
    assert(inc_cache.committed_len() == P.size());

    // Append S after cache hit on P: MUST NOT recompute P.
    assert(inc_cache.eval_incremental(id, PS, false, r_s) == DITCH_OK);
    assert(!r_s.full_prefix_recomputed);
    assert(r_s.reused_prefix_tokens == P.size());
    assert(r_s.evaluated_suffix_tokens == S.size());
    assert(r_s.committed_kv_delta == S.size());
    assert(inc_cache.committed_len() == PS.size());
    assert(inc_cache.total_eval_calls() == PS.size());

    // Exact KV parity between full P+S and incremental P then S.
    for (size_t i = 0; i < PS.size(); ++i) {
        assert(full_cache.entries()[i].token_id == inc_cache.entries()[i].token_id);
        assert(full_cache.entries()[i].position == inc_cache.entries()[i].position);
        for (size_t d = 0; d < 16; ++d) {
            assert(std::fabs(full_cache.entries()[i].key[d] - inc_cache.entries()[i].key[d]) < 1e-6f);
            assert(std::fabs(full_cache.entries()[i].value[d] - inc_cache.entries()[i].value[d]) < 1e-6f);
        }
    }

    // Tool-call round trip: append tool result tokens only.
    std::vector<int32_t> tool_turn = PS;
    tool_turn.push_back(6);
    tool_turn.push_back(99);
    tool_turn.push_back(7);
    ditch::cache::AppendReport r_tool;
    assert(inc_cache.eval_incremental(id, tool_turn, false, r_tool) == DITCH_OK);
    assert(r_tool.reused_prefix_tokens == PS.size());
    assert(r_tool.committed_kv_delta == 3);

    // Branching clone preserves prefix without corrupting parent.
    ditch::cache::PagedKvCache branch(id, 16, 4, &budget);
    inc_cache.clone_into(branch);
    std::vector<int32_t> branch_prompt = PS;
    branch_prompt.push_back(123);
    ditch::cache::AppendReport r_branch;
    assert(branch.eval_incremental(id, branch_prompt, false, r_branch) == DITCH_OK);
    assert(branch.committed_len() == PS.size() + 1);
    assert(inc_cache.committed_len() == tool_turn.size());

    // Cancellation leaves cache valid without partial commit.
    ditch::cache::AppendReport r_cancel;
    assert(inc_cache.eval_incremental(id, tool_turn, true, r_cancel) == DITCH_ERR_CANCELLED);

    // Incompatible identity (e.g. Dory loop count change) rejected.
    auto bad_id = id;
    bad_id.dory_loop_count = 3;
    assert(inc_cache.eval_incremental(bad_id, tool_turn, false, r_cancel) == DITCH_ERR_CACHE_MISMATCH);

    full_cache.clear();
    inc_cache.clear();
    branch.clear();
    assert(budget.snapshot().active_allocations == 0);
    return 0;
}
