#pragma once

#include "ditch_engine.h"
#include <memory>
#include <stdexcept>
#include <string>

namespace ditch {

struct EngineDeleter {
    void operator()(ditch_engine_t* p) const noexcept { ditch_engine_destroy(p); }
};

struct SessionDeleter {
    void operator()(ditch_session_t* p) const noexcept { ditch_session_destroy(p); }
};

using EngineHandle = std::unique_ptr<ditch_engine_t, EngineDeleter>;
using SessionHandle = std::unique_ptr<ditch_session_t, SessionDeleter>;

inline EngineHandle create_engine(const ditch_engine_config_t& cfg) {
    ditch_engine_t* raw = nullptr;
    ditch_status_t st = ditch_engine_create(&cfg, &raw);
    if (st != DITCH_OK) {
        throw std::runtime_error(std::string("ditch_engine_create failed: ") + ditch_status_str(st));
    }
    return EngineHandle(raw);
}

inline SessionHandle create_session(ditch_engine_t* engine, uint64_t id, uint8_t dory_loops = 1) {
    ditch_session_t* raw = nullptr;
    ditch_status_t st = ditch_session_create(engine, id, dory_loops, &raw);
    if (st != DITCH_OK) {
        throw std::runtime_error(std::string("ditch_session_create failed: ") + ditch_status_str(st));
    }
    return SessionHandle(raw);
}

} // namespace ditch
