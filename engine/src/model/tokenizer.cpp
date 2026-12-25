#include "model/tokenizer.hpp"

namespace ditch::model {

Tokenizer::Tokenizer(SpecialTokens specials) noexcept : specials_(specials) {
    add_token(specials_.bos, "<|bos|>");
    add_token(specials_.eos, "<|eos|>");
    add_token(specials_.eot, "<|eot|>");
    add_token(specials_.think_start, "<think>");
    add_token(specials_.think_end, "</think>");
    add_token(specials_.tool_start, "<tool_call>");
    add_token(specials_.tool_end, "</tool_call>");
}

void Tokenizer::add_token(int32_t id, const std::string& text) {
    token_to_id_[text] = id;
    id_to_token_[id] = text;
}

std::vector<int32_t> Tokenizer::encode(const std::string& text, bool add_bos) const {
    std::vector<int32_t> out;
    if (add_bos) {
        out.push_back(specials_.bos);
    }
    size_t i = 0;
    while (i < text.size()) {
        // Match special delimiters verbatim before byte fallback.
        if (text[i] == '<') {
            bool matched = false;
            for (const auto& [tok, id] : token_to_id_) {
                if (tok.size() <= text.size() - i && text.compare(i, tok.size(), tok) == 0) {
                    out.push_back(id);
                    i += tok.size();
                    matched = true;
                    break;
                }
            }
            if (matched) continue;
        }
        out.push_back(kByteOffset + static_cast<unsigned char>(text[i]));
        ++i;
    }
    return out;
}

std::string Tokenizer::decode(const std::vector<int32_t>& ids) const {
    std::string out;
    for (int32_t id : ids) {
        auto it = id_to_token_.find(id);
        if (it != id_to_token_.end()) {
            out += it->second;
        } else if (id >= kByteOffset && id < kByteOffset + 256) {
            out.push_back(static_cast<char>(id - kByteOffset));
        }
    }
    return out;
}

} // namespace ditch::model
