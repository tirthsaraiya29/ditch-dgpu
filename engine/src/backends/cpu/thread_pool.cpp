#include "backends/cpu/thread_pool.hpp"
#include <algorithm>

#if defined(__x86_64__) || defined(_M_X64)
#include <immintrin.h>
#define DITCH_CPU_PAUSE() _mm_pause()
#elif defined(__aarch64__) || defined(_M_ARM64)
#define DITCH_CPU_PAUSE() __asm__ __volatile__("yield")
#else
#define DITCH_CPU_PAUSE() std::this_thread::yield()
#endif

namespace ditch::backends::cpu {

namespace {
constexpr size_t kSpinIterations = 256;
} // namespace

ThreadPool::ThreadPool(size_t num_threads) {
    size_t total = num_threads == 0 ? 1 : num_threads;
    if (total <= 1) return;
    workers_.reserve(total - 1);
    for (size_t i = 0; i < total - 1; ++i) {
        workers_.emplace_back([this, i]() { worker_loop(i + 1); });
    }
}

ThreadPool::~ThreadPool() noexcept {
    {
        std::lock_guard<std::mutex> lock(mu_);
        stop_.store(true, std::memory_order_release);
        generation_.fetch_add(1, std::memory_order_release);
    }
    cv_work_.notify_all();
    for (auto& w : workers_) {
        if (w.joinable()) w.join();
    }
}

void ThreadPool::worker_loop(size_t worker_idx) {
    size_t seen_gen = 0;
    while (true) {
        // Short spin-wait avoids kernel wake latency between decode tokens.
        for (size_t s = 0; s < kSpinIterations; ++s) {
            if (stop_.load(std::memory_order_acquire) ||
                generation_.load(std::memory_order_acquire) != seen_gen) {
                break;
            }
            DITCH_CPU_PAUSE();
        }
        const std::function<void(size_t, size_t)>* fn = nullptr;
        size_t b = 0, e = 0;
        {
            std::unique_lock<std::mutex> lock(mu_);
            cv_work_.wait(lock, [&]() {
                return stop_.load(std::memory_order_acquire) ||
                       generation_.load(std::memory_order_acquire) != seen_gen;
            });
            if (stop_.load(std::memory_order_acquire)) return;
            seen_gen = generation_.load(std::memory_order_acquire);
            size_t total = workers_.size() + 1;
            size_t n = current_end_ - current_begin_;
            size_t chunk = (n + total - 1) / total;
            b = current_begin_ + worker_idx * chunk;
            e = std::min(current_end_, b + chunk);
            fn = current_fn_;
        }
        if (b < e && fn && *fn) {
            (*fn)(b, e);
        }
        if (pending_.fetch_sub(1, std::memory_order_acq_rel) == 1) {
            std::lock_guard<std::mutex> lock(mu_);
            cv_done_.notify_one();
        }
    }
}

void ThreadPool::parallel_for(size_t begin, size_t end, const std::function<void(size_t, size_t)>& fn) {
    if (begin >= end) return;
    if (workers_.empty() || (end - begin) < 4) {
        fn(begin, end);
        return;
    }
    std::lock_guard<std::mutex> call_lock(call_mu_);
    size_t total = workers_.size() + 1;
    size_t n = end - begin;
    size_t chunk = (n + total - 1) / total;
    {
        std::lock_guard<std::mutex> lock(mu_);
        current_fn_ = &fn;
        current_begin_ = begin;
        current_end_ = end;
        pending_.store(workers_.size(), std::memory_order_release);
        generation_.fetch_add(1, std::memory_order_release);
    }
    cv_work_.notify_all();

    size_t my_end = std::min(end, begin + chunk);
    if (begin < my_end) {
        fn(begin, my_end);
    }
    for (size_t s = 0; s < kSpinIterations; ++s) {
        if (pending_.load(std::memory_order_acquire) == 0) {
            current_fn_ = nullptr;
            return;
        }
        DITCH_CPU_PAUSE();
    }
    std::unique_lock<std::mutex> lock(mu_);
    cv_done_.wait(lock, [&]() { return pending_.load(std::memory_order_acquire) == 0; });
    current_fn_ = nullptr;
}

} // namespace ditch::backends::cpu
