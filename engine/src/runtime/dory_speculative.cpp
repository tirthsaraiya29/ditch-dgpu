#include "runtime/dory_speculative.hpp"
#include <algorithm>

namespace ditch::runtime {

ditch_status_t dory_self_speculate_verify(
    uint8_t draft_loops,
    uint8_t verify_loops,
    const std::vector<int32_t>& draft_tokens,
    const std::vector<int32_t>& verify_tokens,
    cache::DoryRecurrentState& verify_state,
    const std::vector<std::vector<float>>& pre_draft_snapshot,
    SpeculativeResult& out
) {
    out = SpeculativeResult{};
    if (draft_loops < 1 || verify_loops > 4 || draft_loops >= verify_loops) {
        return DITCH_ERR_INVALID_ARG;
    }
    if (verify_state.loop_count() != verify_loops) {
        return DITCH_ERR_CACHE_MISMATCH;
    }

    size_t n = std::min(draft_tokens.size(), verify_tokens.size());
    size_t accepted = 0;
    while (accepted < n && draft_tokens[accepted] == verify_tokens[accepted]) {
        ++accepted;
    }
    out.accepted_tokens = accepted;
    out.rejected_tokens = draft_tokens.size() - accepted;
    out.committed_tokens.assign(verify_tokens.begin(), verify_tokens.begin() + static_cast<ptrdiff_t>(accepted));

    if (out.rejected_tokens > 0) {
        verify_state.restore_snapshot(pre_draft_snapshot);
        if (accepted < verify_tokens.size()) {
            out.committed_tokens.push_back(verify_tokens[accepted]);
        }
    }
    return DITCH_OK;
}

} // namespace ditch::runtime
