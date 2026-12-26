#include "arch/dory2.hpp"
#include "runtime/dory_speculative.hpp"
#include "memory/memory.hpp"
#include <cassert>
#include <cmath>
#include <stdexcept>
#include <vector>

int main() {
    ditch::memory::MemoryBudget budget(1024 * 1024, 64 * 1024);

    // Verify Dory 2.0 loop counts 1..4 all execute and produce distinct states/logits.
    std::vector<std::vector<float>> all_logits;
    for (uint8_t loops = 1; loops <= 4; ++loops) {
        ditch::cache::DoryRecurrentState st(loops, 32, &budget);
        ditch::arch::Dory2Config cfg{32, loops, 64};
        std::vector<float> logits;
        assert(ditch::arch::dory2_step(cfg, 42, 0, st, logits) == DITCH_OK);
        assert(logits.size() == 64);
        all_logits.push_back(std::move(logits));
    }
    assert(std::fabs(all_logits[0][0] - all_logits[3][0]) > 1e-4f);

    // Changing loop count bumps revision and invalidates old recurrent state.
    ditch::cache::DoryRecurrentState st(2, 32, &budget);
    st.update_loop(0, std::vector<float>(32, 1.0f));
    uint64_t rev_before = st.revision();
    assert(st.set_loop_count(4) == DITCH_OK);
    assert(st.revision() == rev_before + 1);
    assert(st.loop_state(0)[0] == 0.0f);
    assert(st.set_loop_count(5) == DITCH_ERR_INVALID_ARG);

    // Self-speculative verify rolls back recurrent state on rejection.
    std::vector<std::vector<float>> snap;
    st.save_snapshot(snap);
    st.update_loop(0, std::vector<float>(32, 9.0f));
    ditch::runtime::SpeculativeResult sr;
    assert(ditch::runtime::dory_self_speculate_verify(2, 4, {10, 20, 30}, {10, 99, 30}, st, snap, sr) == DITCH_OK);
    assert(sr.accepted_tokens == 1);
    assert(sr.rejected_tokens == 2);
    assert(sr.committed_tokens.size() == 2 && sr.committed_tokens[1] == 99);
    assert(st.loop_state(0)[0] == 0.0f); /* rolled back cleanly */

    st.clear();
    assert(budget.snapshot().active_allocations == 0);
    assert(budget.snapshot().recurrent_state_bytes == 0);

    // Calling update_loop after clear() must not mutate unleased memory.
    st.update_loop(0, std::vector<float>(32, 5.0f));
    assert(budget.snapshot().active_allocations == 0);
    bool threw = false;
    try {
        (void)st.loop_state(0);
    } catch (const std::out_of_range&) {
        threw = true;
    }
    assert(threw);

    // set_loop_count() re-allocates and acquires fresh leases.
    assert(st.set_loop_count(2) == DITCH_OK);
    assert(budget.snapshot().active_allocations == 2);
    assert(st.loop_state(0)[0] == 0.0f);
    st.clear();
    assert(budget.snapshot().active_allocations == 0);
    return 0;
}
