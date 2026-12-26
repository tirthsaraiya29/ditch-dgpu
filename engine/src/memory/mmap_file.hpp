#pragma once

#include "ditch_engine.h"
#include <cstddef>
#include <cstdint>
#include <string>

namespace ditch::memory {

// Read-only memory-mapped file view for zero-copy tensor access.
class MmapFile {
public:
    MmapFile() noexcept = default;
    ~MmapFile() noexcept;

    MmapFile(const MmapFile&) = delete;
    MmapFile& operator=(const MmapFile&) = delete;
    MmapFile(MmapFile&& other) noexcept;
    MmapFile& operator=(MmapFile&& other) noexcept;

    ditch_status_t open(const std::string& path, bool sequential = false) noexcept;
    void close() noexcept;
    void advise_willneed() const noexcept;
    void prefault_pages() const noexcept;

    const uint8_t* data() const noexcept { return data_; }
    size_t size() const noexcept { return size_; }
    bool is_open() const noexcept { return data_ != nullptr; }

    // Returns nullptr if closed or [offset, offset + len) overflows or exceeds size().
    const uint8_t* slice(uint64_t offset, uint64_t len) const noexcept;

private:
    const uint8_t* data_ = nullptr;
    size_t size_ = 0;
#if defined(_WIN32)
    void* file_handle_ = nullptr;
    void* mapping_handle_ = nullptr;
#else
    int fd_ = -1;
#endif
};

} // namespace ditch::memory
