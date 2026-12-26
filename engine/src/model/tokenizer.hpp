#pragma once

#include <cstdint>
#include <string>
#include <unordered_map>
#include <vector>

namespace ditch::model {

enum class TokenizerModel : uint8_t {
    Auto = 0,
    Gpt2 = 1,
    SentencePiece = 2,
};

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
    void load_vocab(
        const std::vector<std::string>& tokens,
        const std::vector<float>& scores = {},
        const std::vector<std::string>& merges = {},
        const SpecialTokens* specials_override = nullptr,
        TokenizerModel model_kind = TokenizerModel::Auto
    );
    bool has_vocab() const noexcept { return has_vocab_; }
    size_t vocab_size() const noexcept { return id_to_token_.size(); }
    std::vector<int32_t> encode(const std::string& text, bool add_bos = false) const;
    std::string decode(const std::vector<int32_t>& ids) const;
    const SpecialTokens& specials() const noexcept { return specials_; }

private:
    SpecialTokens specials_;
    std::unordered_map<std::string, int32_t> token_to_id_;
    std::unordered_map<int32_t, std::string> id_to_token_;
    std::unordered_map<std::string, float> token_scores_;
    std::unordered_map<std::string, int32_t> merge_ranks_;
    std::vector<std::string> special_texts_;
    TokenizerModel model_kind_ = TokenizerModel::Auto;
    bool has_vocab_ = false;
    static constexpr int32_t kByteOffset = 256;

    std::vector<int32_t> encode_segment(const std::string& seg) const;
};

} // namespace ditch::model
