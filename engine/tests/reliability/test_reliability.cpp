#include "ditch_engine.hpp"
#include <cassert>
#include <string>

namespace ditch::serving {
bool is_allowed_bind_host(const std::string& host, bool allow_network) noexcept;
}

int main() {
    // Loopback-only default policy.
    assert(ditch::serving::is_allowed_bind_host("127.0.0.1", false));
    assert(ditch::serving::is_allowed_bind_host("localhost", false));
    assert(!ditch::serving::is_allowed_bind_host("0.0.0.0", false));
    assert(ditch::serving::is_allowed_bind_host("0.0.0.0", true));

    // Repeated create/destroy stress check under ASan/LSan for zero leaks.
    auto cfg = ditch_default_config();
    for (int i = 0; i < 64; ++i) {
        auto engine = ditch::create_engine(cfg);
        auto s1 = ditch::create_session(engine.get(), static_cast<uint64_t>(i * 2), 1);
        auto s2 = ditch::create_session(engine.get(), static_cast<uint64_t>(i * 2 + 1), 4);
        assert(ditch_session_clear_cache(s1.get()) == DITCH_OK);
        assert(ditch_session_clear_cache(s2.get()) == DITCH_OK);
        s1.reset();
        s2.reset();
        ditch_memory_stats_t ms{};
        assert(ditch_engine_memory_stats(engine.get(), &ms) == DITCH_OK);
        assert(ms.active_allocations == 0); /* session destroy releases all budget leases */
    }
    return 0;
}
