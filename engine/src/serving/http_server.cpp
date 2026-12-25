#include <string>

namespace ditch::serving {

// Default bind is strictly loopback; network exposure requires explicit opt-in.
bool is_allowed_bind_host(const std::string& host, bool allow_network) noexcept {
    if (allow_network) {
        return true;
    }
    return host == "127.0.0.1" || host == "localhost" || host == "::1";
}

} // namespace ditch::serving
