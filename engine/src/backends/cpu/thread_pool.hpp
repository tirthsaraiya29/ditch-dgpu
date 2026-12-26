#pragma once

#include <atomic>
#include <condition_variable>
#include <cstddef>
#include <functional>
#include <mutex>
#include <thread>
#include <vector>

namespace ditch::backends::cpu {

// Reusable worker pool: never spawns threads per token or per operator.
class ThreadPool {
public:
    explicit ThreadPool(size_t num_threads = 1);
    ~ThreadPool() noexcept;

    ThreadPool(const ThreadPool&) = delete;
    ThreadPool& operator=(const ThreadPool&) = delete;

    size_t size() const noexcept { return workers_.size() + 1; }
    void parallel_for(size_t begin, size_t end, const std::function<void(size_t, size_t)>& fn);

private:
    std::mutex call_mu_;
    std::mutex mu_;
    std::condition_variable cv_work_;
    std::condition_variable cv_done_;
    std::vector<std::thread> workers_;
    const std::function<void(size_t, size_t)>* current_fn_ = nullptr;
    size_t current_begin_ = 0;
    size_t current_end_ = 0;
    std::atomic<size_t> generation_{0};
    std::atomic<size_t> pending_{0};
    std::atomic<bool> stop_{false};

    void worker_loop(size_t worker_idx);
};

} // namespace ditch::backends::cpu
