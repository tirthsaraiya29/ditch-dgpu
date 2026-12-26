cmake_minimum_required(VERSION 3.20)
project(ditch_engine VERSION 0.1.0 LANGUAGES C CXX)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

option(DITCH_VULKAN "Enable Vulkan non-NVIDIA GPU backend" OFF)
option(DITCH_MLX "Enable Apple Silicon MLX backend (macOS ARM64 only)" OFF)
option(DITCH_NPU "Enable capability-gated NPU backend interface" ON)
option(DITCH_AVX2 "Enable AVX2/FMA CPU kernel compilation where supported" OFF)
option(DITCH_AVX512 "Enable AVX-512 CPU kernel compilation where supported" OFF)
option(DITCH_NEON "Enable ARM64 NEON CPU kernel compilation where supported" OFF)
option(DITCH_TESTS "Build engine unit, cache, Dory, and reliability tests" ON)
option(DITCH_SANITIZERS "Enable ASan/UBSan (and LSan on Linux)" OFF)
option(DITCH_FUZZ "Build libFuzzer parser targets (Clang required)" OFF)
option(DITCH_WERROR "Treat compiler warnings as errors" OFF)

# Strictly forbid NVIDIA backend options.
if(DEFINED DITCH_CUDA OR DEFINED GGML_CUDA OR DEFINED USE_CUDA)
  message(FATAL_ERROR "NVIDIA GPU backends are out of scope for Ditch dGPU.")
endif()

add_library(ditch_engine_warnings INTERFACE)
if(MSVC)
  target_compile_options(ditch_engine_warnings INTERFACE /W4 /permissive- $<$<BOOL:${DITCH_WERROR}>:/WX>)
else()
  target_compile_options(ditch_engine_warnings INTERFACE
    -Wall -Wextra -Wpedantic -Wshadow -Wconversion -Wno-sign-conversion
    $<$<BOOL:${DITCH_WERROR}>:-Werror>
  )
endif()

if(DITCH_SANITIZERS)
  if(MSVC)
    target_compile_options(ditch_engine_warnings INTERFACE /fsanitize=address)
  else()
    target_compile_options(ditch_engine_warnings INTERFACE -fsanitize=address,undefined -fno-omit-frame-pointer -g)
    target_link_options(ditch_engine_warnings INTERFACE -fsanitize=address,undefined)
  endif()
endif()

if(DITCH_AVX512 AND NOT MSVC)
  add_compile_definitions(DITCH_HAS_AVX512=1)
endif()
if(DITCH_AVX2 AND NOT MSVC)
  add_compile_definitions(DITCH_HAS_AVX2=1)
endif()

if(DITCH_NEON)
  add_compile_definitions(DITCH_HAS_NEON=1)
endif()

set(DITCH_ENGINE_SOURCES
  src/core/core.cpp
  src/core/c_api.cpp
  src/memory/memory.cpp
  src/memory/arena.cpp
  src/memory/mmap_file.cpp
  src/memory/ssd_streamer.cpp
  src/model/gguf_loader.cpp
  src/model/tokenizer.cpp
  src/quant/quant.cpp
  src/graph/graph.cpp
  src/arch/dense.cpp
  src/arch/dory2.cpp
  src/arch/registry.cpp
  src/cache/kv_cache.cpp
  src/cache/recurrent_state.cpp
  src/sampling/sampling.cpp
  src/backends/cpu/cpu_backend.cpp
  src/backends/cpu/thread_pool.cpp
  src/backends/vulkan/vulkan_backend.cpp
  src/backends/mlx/mlx_backend.cpp
  src/backends/npu/npu_backend.cpp
  src/runtime/runtime.cpp
  src/runtime/model_runner.cpp
  src/runtime/scheduler.cpp
  src/runtime/dory_speculative.cpp
  src/serving/http_server.cpp
)

add_library(ditch_engine STATIC ${DITCH_ENGINE_SOURCES})
target_include_directories(ditch_engine
  PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/include
  PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/src
)
target_link_libraries(ditch_engine PRIVATE ditch_engine_warnings)

find_package(Threads REQUIRED)
target_link_libraries(ditch_engine PUBLIC Threads::Threads)

if(DITCH_VULKAN)
  find_package(Vulkan QUIET)
  if(Vulkan_FOUND)
    message(STATUS "Vulkan backend enabled: ${Vulkan_INCLUDE_DIRS}")
    target_compile_definitions(ditch_engine PUBLIC DITCH_ENABLE_VULKAN=1)
    target_link_libraries(ditch_engine PUBLIC Vulkan::Vulkan)
  else()
    message(WARNING "DITCH_VULKAN=ON requested, but Vulkan SDK/headers not found. Falling back to CPU-only.")
  endif()
endif()

if(DITCH_MLX)
  if(APPLE AND CMAKE_SYSTEM_PROCESSOR MATCHES "arm64|aarch64")
    target_compile_definitions(ditch_engine PUBLIC DITCH_ENABLE_MLX=1)
    message(STATUS "MLX backend flag enabled (hardware validation requires Apple Silicon + MLX SDK).")
  else()
    message(WARNING "DITCH_MLX=ON ignored on non-Apple-Silicon target.")
  endif()
endif()

if(DITCH_NPU)
  target_compile_definitions(ditch_engine PUBLIC DITCH_ENABLE_NPU=1)
endif()

# Dedicated per-file SIMD flags keep the binary portable via runtime dispatch.
if(DITCH_AVX2 AND NOT MSVC)
  set_source_files_properties(src/backends/cpu/cpu_avx2.cpp PROPERTIES COMPILE_OPTIONS "-mavx2;-mfma")
  target_sources(ditch_engine PRIVATE src/backends/cpu/cpu_avx2.cpp)
endif()

add_executable(ditch-infer src/serving/cli_main.cpp)
target_include_directories(ditch-infer PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/src)
target_link_libraries(ditch-infer PRIVATE ditch_engine ditch_engine_warnings)

if(DITCH_TESTS)
  enable_testing()

  function(ditch_add_test name src)
    add_executable(${name} ${src})
    target_include_directories(${name} PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/src)
    if(MSVC)
      target_compile_options(${name} PRIVATE /UNDEBUG)
    else()
      target_compile_options(${name} PRIVATE -UNDEBUG)
    endif()
    target_link_libraries(${name} PRIVATE ditch_engine ditch_engine_warnings)
    add_test(NAME ${name} COMMAND ${name})
  endfunction()

  ditch_add_test(test_core_memory tests/unit/test_core_memory.cpp)
  ditch_add_test(test_model_tokenizer tests/unit/test_model_tokenizer.cpp)
  ditch_add_test(test_quant_cpu tests/unit/test_quant_cpu.cpp)
  ditch_add_test(test_sampling tests/unit/test_sampling.cpp)
  ditch_add_test(test_kv_prefix_cache tests/cache/test_kv_prefix_cache.cpp)
  ditch_add_test(test_dory2 tests/dory/test_dory2.cpp)
  ditch_add_test(test_reliability tests/reliability/test_reliability.cpp)
  ditch_add_test(test_backends_api tests/unit/test_backends_api.cpp)
  ditch_add_test(test_model_runner tests/unit/test_model_runner.cpp)
endif()

if(DITCH_FUZZ)
  if(CMAKE_CXX_COMPILER_ID MATCHES "Clang")
    add_executable(fuzz_gguf_parser fuzz/fuzz_gguf_parser.cpp)
    target_include_directories(fuzz_gguf_parser PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/src)
    target_compile_options(fuzz_gguf_parser PRIVATE -fsanitize=fuzzer,address,undefined)
    target_link_options(fuzz_gguf_parser PRIVATE -fsanitize=fuzzer,address,undefined)
    target_link_libraries(fuzz_gguf_parser PRIVATE ditch_engine)
  else()
    message(WARNING "DITCH_FUZZ requires Clang libFuzzer; skipping fuzz targets.")
  endif()
endif()
