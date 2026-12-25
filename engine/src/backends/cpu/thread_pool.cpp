#include "backends/cpu/thread_pool.hpp"
#include <algorithm>

namespace ditch::backends::cpu {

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
        stop_ = true;
        ++generation_;
    }
    cv_work_.notify_all();
    for (auto& w : workers_) {
        if (w.joinable()) w.join();
    }
}

void ThreadPool::worker_loop(size_t worker_idx) {
    size_t seen_gen = 0;
    while (true) {
        std::function<void(size_t, size_t)> fn;
        size_t b = 0, e = 0;
        {
            std::unique_lock<std::mutex> lock(mu_);
            cv_work_.wait(lock, [&]() { return stop_ || generation_ != seen_gen; });
            if (stop_) return;
            seen_gen = generation_;
            size_t total = workers_.size() + 1;
            size_t n = current_end_ - current_begin_;
            size_t chunk = (n + total - 1) / total;
            b = current_begin_ + worker_idx * chunk;
            e = std::min(current_end_, b + chunk);
            fn = current_fn_;
        }
        if (b < e && fn) {
            fn(b, e);
        }
        {
            std::lock_guard<std::mutex> lock(mu_);
            if (--pending_ == 0) {
                cv_done_.notify_one();
            }
        }
    }
}

void ThreadPool::parallel_for(size_t begin, size_t end, const std::function<void(size_t, size_t)>& fn) {
    if (begin >= end) return;
    if (workers_.empty() || (end - begin) < 4) {
        fn(begin, end);
        return;
    }
    size_t total = workers_.size() + 1;
    size_t n = end - begin;
    size_t chunk = (n + total - 1) / total;
    {
        std::lock_guard<std::mutex> lock(mu_);
        current_fn_ = fn;
        current_begin_ = begin;
        current_end_ = end;
        pending_ = workers_.size();
        ++generation_;
    }
    cv_work_.notify_all();

    size_t my_end = std::min(end, begin + chunk);
    if (begin < my_end) {
        fn(begin, my_end);
    }
    std::unique_lock<std::mutex> lock(mu_);
    cv_done_.wait(lock, [&]() { return pending_ == 0; });
}

} // namespace ditch::backends::cpu
