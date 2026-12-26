#include "memory/mmap_file.hpp"

#include <utility>

#if defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#else
#include <fcntl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>
#endif

namespace ditch::memory {

MmapFile::~MmapFile() noexcept {
    close();
}

MmapFile::MmapFile(MmapFile&& other) noexcept
    : data_(std::exchange(other.data_, nullptr)),
      size_(std::exchange(other.size_, 0))
#if defined(_WIN32)
      , file_handle_(std::exchange(other.file_handle_, nullptr)),
      mapping_handle_(std::exchange(other.mapping_handle_, nullptr))
#else
      , fd_(std::exchange(other.fd_, -1))
#endif
{}

MmapFile& MmapFile::operator=(MmapFile&& other) noexcept {
    if (this != &other) {
        close();
        data_ = std::exchange(other.data_, nullptr);
        size_ = std::exchange(other.size_, 0);
#if defined(_WIN32)
        file_handle_ = std::exchange(other.file_handle_, nullptr);
        mapping_handle_ = std::exchange(other.mapping_handle_, nullptr);
#else
        fd_ = std::exchange(other.fd_, -1);
#endif
    }
    return *this;
}

ditch_status_t MmapFile::open(const std::string& path, bool sequential) noexcept {
    close();
    if (path.empty()) {
        return DITCH_ERR_INVALID_ARG;
    }

#if defined(_WIN32)
    int wlen = MultiByteToWideChar(CP_UTF8, 0, path.c_str(), -1, nullptr, 0);
    if (wlen <= 0) {
        return DITCH_ERR_IO;
    }
    std::wstring wpath(static_cast<size_t>(wlen), L'\0');
    MultiByteToWideChar(CP_UTF8, 0, path.c_str(), -1, wpath.data(), wlen);
    HANDLE fh = CreateFileW(
        wpath.c_str(),
        GENERIC_READ,
        FILE_SHARE_READ,
        nullptr,
        OPEN_EXISTING,
        FILE_ATTRIBUTE_NORMAL | (sequential ? FILE_FLAG_SEQUENTIAL_SCAN : 0),
        nullptr
    );
    if (fh == INVALID_HANDLE_VALUE) {
        return DITCH_ERR_IO;
    }
    LARGE_INTEGER li{};
    if (!GetFileSizeEx(fh, &li) || li.QuadPart <= 0) {
        CloseHandle(fh);
        return DITCH_ERR_IO;
    }
    HANDLE mh = CreateFileMappingA(fh, nullptr, PAGE_READONLY, 0, 0, nullptr);
    if (!mh) {
        CloseHandle(fh);
        return DITCH_ERR_IO;
    }
    void* view = MapViewOfFile(mh, FILE_MAP_READ, 0, 0, 0);
    if (!view) {
        CloseHandle(mh);
        CloseHandle(fh);
        return DITCH_ERR_IO;
    }
    file_handle_ = fh;
    mapping_handle_ = mh;
    data_ = static_cast<const uint8_t*>(view);
    size_ = static_cast<size_t>(li.QuadPart);
    return DITCH_OK;
#else
    (void)sequential;
    int fd = ::open(path.c_str(), O_RDONLY);
    if (fd < 0) {
        return DITCH_ERR_IO;
    }
    struct stat st{};
    if (::fstat(fd, &st) != 0 || !S_ISREG(st.st_mode) || st.st_size <= 0) {
        ::close(fd);
        return DITCH_ERR_IO;
    }
    const size_t sz = static_cast<size_t>(st.st_size);
    void* addr = ::mmap(nullptr, sz, PROT_READ, MAP_PRIVATE, fd, 0);
    if (addr == MAP_FAILED) {
        ::close(fd);
        return DITCH_ERR_IO;
    }
#if defined(MADV_SEQUENTIAL)
    if (sequential) {
        ::madvise(addr, sz, MADV_SEQUENTIAL);
    }
#endif
    fd_ = fd;
    data_ = static_cast<const uint8_t*>(addr);
    size_ = sz;
    return DITCH_OK;
#endif
}

void MmapFile::close() noexcept {
#if defined(_WIN32)
    if (data_) {
        UnmapViewOfFile(data_);
        data_ = nullptr;
    }
    if (mapping_handle_) {
        CloseHandle(static_cast<HANDLE>(mapping_handle_));
        mapping_handle_ = nullptr;
    }
    if (file_handle_) {
        CloseHandle(static_cast<HANDLE>(file_handle_));
        file_handle_ = nullptr;
    }
#else
    if (data_ && size_ > 0) {
        ::munmap(const_cast<uint8_t*>(data_), size_);
        data_ = nullptr;
    }
    if (fd_ >= 0) {
        ::close(fd_);
        fd_ = -1;
    }
#endif
    size_ = 0;
}

void MmapFile::advise_willneed() const noexcept {
#if !defined(_WIN32) && defined(MADV_WILLNEED)
    if (data_ && size_ > 0) {
        ::madvise(const_cast<uint8_t*>(data_), size_, MADV_WILLNEED);
    }
#endif
}

void MmapFile::prefault_pages() const noexcept {
    if (!data_ || size_ == 0) {
        return;
    }
    advise_willneed();
    size_t step = 4096;
#if !defined(_WIN32)
    long ps = ::sysconf(_SC_PAGESIZE);
    if (ps > 0) {
        step = static_cast<size_t>(ps);
    }
#endif
    volatile uint8_t sink = 0;
    for (size_t off = 0; off < size_; off += step) {
        sink ^= data_[off];
    }
    sink ^= data_[size_ - 1];
    (void)sink;
}

const uint8_t* MmapFile::slice(uint64_t offset, uint64_t len) const noexcept {
    if (!data_ || offset > static_cast<uint64_t>(size_) || len > static_cast<uint64_t>(size_) - offset) {
        return nullptr;
    }
    return data_ + static_cast<size_t>(offset);
}

} // namespace ditch::memory
