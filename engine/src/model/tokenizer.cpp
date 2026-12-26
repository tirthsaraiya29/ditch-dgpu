#include "model/tokenizer.hpp"
#include <algorithm>
#include <limits>

namespace ditch::model {

namespace {

int hex_digit(char c) noexcept {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

// Reverse GPT-2 byte-level unicode mapping for non-identity codepoints (U+0100..U+0143).
int gpt2_unicode_to_byte(uint32_t cp) noexcept {
    if (cp < 0x100u || cp > 0x143u) return -1;
    // Order matches GPT-2 bytes_to_unicode(): 0..32, 127..160, 173.
    const uint32_t idx = cp - 0x100u;
    if (idx <= 32u) return static_cast<int>(idx);
    if (idx <= 66u) return static_cast<int>(127u + (idx - 33u));
    if (idx == 67u) return 173;
    return -1;
}

std::string decode_token_piece(const std::string& raw) {
    if (raw.size() == 6 && raw[0] == '<' && raw[1] == '0' && (raw[2] == 'x' || raw[2] == 'X') && raw[5] == '>') {
        int hi = hex_digit(raw[3]);
        int lo = hex_digit(raw[4]);
        if (hi >= 0 && lo >= 0) {
            return std::string(1, static_cast<char>((hi << 4) | lo));
        }
    }

    std::string out;
    out.reserve(raw.size());
    for (size_t i = 0; i < raw.size();) {
        const unsigned char b0 = static_cast<unsigned char>(raw[i]);
        // SentencePiece word-boundary marker U+2581 (\xE2\x96\x81).
        if (b0 == 0xE2 && i + 2 < raw.size() &&
            static_cast<unsigned char>(raw[i + 1]) == 0x96 &&
            static_cast<unsigned char>(raw[i + 2]) == 0x81) {
            out.push_back(' ');
            i += 3;
            continue;
        }
        // 2-byte UTF-8 covering GPT-2 byte-level remapped codepoints (U+0100..U+0143).
        if ((b0 == 0xC4 || b0 == 0xC5) && i + 1 < raw.size()) {
            const unsigned char b1 = static_cast<unsigned char>(raw[i + 1]);
            const uint32_t cp = (static_cast<uint32_t>(b0 & 0x1Fu) << 6) | static_cast<uint32_t>(b1 & 0x3Fu);
            const int mapped = gpt2_unicode_to_byte(cp);
            if (mapped >= 0) {
                out.push_back(static_cast<char>(mapped));
                i += 2;
                continue;
            }
        }
        out.push_back(static_cast<char>(b0));
        ++i;
    }
    return out;
}

} // namespace

Tokenizer::Tokenizer(SpecialTokens specials) noexcept : specials_(specials) {
    auto register_special = [&](int32_t id, const std::string& text) {
        add_token(id, text);
        special_texts_.push_back(text);
    };
    register_special(specials_.bos, "<|bos|>");
    register_special(specials_.eos, "<|eos|>");
    register_special(specials_.eot, "<|eot|>");
    register_special(specials_.think_start, "<think>");
    register_special(specials_.think_end, "</think>");
    register_special(specials_.tool_start, "<tool_call>");
    register_special(specials_.tool_end, "</tool_call>");
    std::sort(special_texts_.begin(), special_texts_.end(), [](const std::string& a, const std::string& b) {
        return a.size() > b.size();
    });
}

void Tokenizer::add_token(int32_t id, const std::string& text) {
    token_to_id_[text] = id;
    id_to_token_[id] = text;
}

void Tokenizer::load_vocab(
    const std::vector<std::string>& tokens,
    const std::vector<float>& scores,
    const std::vector<std::string>& merges,
    const SpecialTokens* specials_override
) {
    if (specials_override) {
        specials_ = *specials_override;
    }
    token_to_id_.clear();
    id_to_token_.clear();
    token_scores_.clear();
    merge_ranks_.clear();
    special_texts_.clear();

    for (size_t i = 0; i < tokens.size(); ++i) {
        const int32_t id = static_cast<int32_t>(i);
        id_to_token_[id] = tokens[i];
        token_to_id_[tokens[i]] = id;
        if (i < scores.size()) {
            token_scores_[tokens[i]] = scores[i];
        }
    }

    for (size_t i = 0; i < merges.size(); ++i) {
        merge_ranks_[merges[i]] = static_cast<int32_t>(i);
    }

    auto ensure_special = [&](int32_t fallback_id, const std::string& text) {
        auto it = token_to_id_.find(text);
        if (it == token_to_id_.end()) {
            // Preserve default special tokens when absent from an embedded vocab.
            if (id_to_token_.find(fallback_id) == id_to_token_.end()) {
                add_token(fallback_id, text);
            }
        }
        special_texts_.push_back(text);
    };
    ensure_special(specials_.bos, "<|bos|>");
    ensure_special(specials_.eos, "<|eos|>");
    ensure_special(specials_.eot, "<|eot|>");
    ensure_special(specials_.think_start, "<think>");
    ensure_special(specials_.think_end, "</think>");
    ensure_special(specials_.tool_start, "<tool_call>");
    ensure_special(specials_.tool_end, "</tool_call>");
    std::sort(special_texts_.begin(), special_texts_.end(), [](const std::string& a, const std::string& b) {
        return a.size() > b.size();
    });

    has_vocab_ = !tokens.empty();
}

std::vector<int32_t> Tokenizer::encode_segment(const std::string& seg) const {
    std::vector<int32_t> out;
    if (seg.empty()) return out;

    if (!merge_ranks_.empty()) {
        // Chunk long inputs into short word-like runs so greedy BPE stays near-linear.
        std::vector<std::string> chunks;
        for (size_t pos = 0; pos < seg.size();) {
            size_t end = pos + 1;
            const bool is_ws = (seg[pos] == ' ' || seg[pos] == '\n' || seg[pos] == '\t' || seg[pos] == '\r');
            while (end < seg.size() && (end - pos) < 64) {
                const bool ch_ws = (seg[end] == ' ' || seg[end] == '\n' || seg[end] == '\t' || seg[end] == '\r');
                if (is_ws) {
                    if (ch_ws) ++end;
                    else break;
                } else {
                    if (!ch_ws) ++end;
                    else break;
                }
            }
            chunks.push_back(seg.substr(pos, end - pos));
            pos = end;
        }

        for (const auto& chunk : chunks) {
            std::vector<std::string> pieces;
            pieces.reserve(chunk.size());
            for (unsigned char ch : chunk) {
                pieces.emplace_back(1, static_cast<char>(ch));
            }

            while (pieces.size() >= 2) {
                int32_t best_rank = std::numeric_limits<int32_t>::max();
                size_t best_pos = pieces.size();
                for (size_t i = 0; i + 1 < pieces.size(); ++i) {
                    std::string pair = pieces[i];
                    pair.push_back(' ');
                    pair += pieces[i + 1];
                    auto it = merge_ranks_.find(pair);
                    if (it != merge_ranks_.end() && it->second < best_rank) {
                        best_rank = it->second;
                        best_pos = i;
                    }
                }
                if (best_pos == pieces.size()) break;
                pieces[best_pos] += pieces[best_pos + 1];
                pieces.erase(pieces.begin() + static_cast<ptrdiff_t>(best_pos + 1));
            }

            for (const auto& p : pieces) {
                auto it = token_to_id_.find(p);
                if (it != token_to_id_.end()) {
                    out.push_back(it->second);
                } else {
                    for (unsigned char ch : p) {
                        auto bit = token_to_id_.find(std::string(1, static_cast<char>(ch)));
                        if (bit != token_to_id_.end()) {
                            out.push_back(bit->second);
                        } else {
                            out.push_back(kByteOffset + static_cast<int32_t>(ch));
                        }
                    }
                }
            }
        }
        return out;
    }

    size_t i = 0;
    while (i < seg.size()) {
        size_t best_len = 0;
        int32_t best_id = -1;
        const size_t max_len = std::min<size_t>(64, seg.size() - i);
        for (size_t len = max_len; len >= 1; --len) {
            auto it = token_to_id_.find(seg.substr(i, len));
            if (it != token_to_id_.end()) {
                best_len = len;
                best_id = it->second;
                break;
            }
        }
        if (best_len > 0) {
            out.push_back(best_id);
            i += best_len;
        } else {
            out.push_back(kByteOffset + static_cast<unsigned char>(seg[i]));
            ++i;
        }
    }
    return out;
}

std::vector<int32_t> Tokenizer::encode(const std::string& text, bool add_bos) const {
    std::vector<int32_t> out;
    if (add_bos) {
        out.push_back(specials_.bos);
    }

    if (!has_vocab_) {
        size_t i = 0;
        while (i < text.size()) {
            // Match special delimiters verbatim before byte fallback.
            if (text[i] == '<') {
                bool matched = false;
                for (const auto& tok : special_texts_) {
                    if (tok.size() <= text.size() - i && text.compare(i, tok.size(), tok) == 0) {
                        auto it = token_to_id_.find(tok);
                        if (it != token_to_id_.end()) {
                            out.push_back(it->second);
                            i += tok.size();
                            matched = true;
                            break;
                        }
                    }
                }
                if (matched) continue;
            }
            out.push_back(kByteOffset + static_cast<unsigned char>(text[i]));
            ++i;
        }
        return out;
    }

    size_t i = 0;
    size_t seg_start = 0;
    while (i < text.size()) {
        bool matched = false;
        for (const auto& tok : special_texts_) {
            if (tok.size() <= text.size() - i && text.compare(i, tok.size(), tok) == 0) {
                auto it = token_to_id_.find(tok);
                if (it != token_to_id_.end()) {
                    if (i > seg_start) {
                        auto seg_ids = encode_segment(text.substr(seg_start, i - seg_start));
                        out.insert(out.end(), seg_ids.begin(), seg_ids.end());
                    }
                    out.push_back(it->second);
                    i += tok.size();
                    seg_start = i;
                    matched = true;
                    break;
                }
            }
        }
        if (!matched) {
            ++i;
        }
    }
    if (seg_start < text.size()) {
        auto seg_ids = encode_segment(text.substr(seg_start));
        out.insert(out.end(), seg_ids.begin(), seg_ids.end());
    }
    return out;
}

std::string Tokenizer::decode(const std::vector<int32_t>& ids) const {
    std::string out;
    for (int32_t id : ids) {
        auto it = id_to_token_.find(id);
        if (it != id_to_token_.end()) {
            out += has_vocab_ ? decode_token_piece(it->second) : it->second;
        } else if (id >= kByteOffset && id < kByteOffset + 256) {
            out.push_back(static_cast<char>(id - kByteOffset));
        }
    }
    return out;
}

} // namespace ditch::model
