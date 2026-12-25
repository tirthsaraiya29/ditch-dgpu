#pragma once

#include <cstdint>
#include <string>
#include <unordered_map>
#include <vector>

namespace ditch::model {

struct SpecialTokens {
    int32_t bos = 1;
    int32_t eos = 2;
    int32_t eot = 3;
    int32_t think_start = 4;
    int32_t think_end = 5;
    int32_t tool_start = 6;
    int32_t tool_end = 7;
};

// Minimal deterministic byte-fallback tokenizer with explicit special-token preservation.
class Tokenizer {
public:
    explicit Tokenizer(SpecialTokens specials = {}) noexcept;

    void add_token(int32_t id, const std::string& text);
    std::vector<int32_t> encode(const std::string& text, bool add_bos = false) const;
    std::string decode(const std::vector<int32_t>& ids) const;
    const SpecialTokens& specials() const noexcept { return specials_; }

private:
    SpecialTokens specials_;
    std::unordered_map<std::string, int32_t> token_to_id_;
    std::unordered_map<int32_t, std::string> id_to_token_;
    static constexpr int32_t kByteOffset = 256;
};

} // namespace ditch::model
