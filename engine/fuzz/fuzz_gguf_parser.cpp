#include "model/gguf_loader.hpp"
#include <cstddef>
#include <cstdint>
#include <string>

extern "C" int LLVMFuzzerTestOneInput(const uint8_t* data, size_t size) {
    ditch::model::ModelManifest mf;
    std::string err;
    (void)ditch::model::parse_gguf_bytes(data, size, mf, err);
    return 0;
}
