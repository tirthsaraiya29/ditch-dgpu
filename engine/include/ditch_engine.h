#ifndef DITCH_ENGINE_H
#define DITCH_ENGINE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define DITCH_ABI_MAJOR 0
#define DITCH_ABI_MINOR 2

typedef enum ditch_status {
    DITCH_OK = 0,
    DITCH_ERR_INVALID_ARG = 1,
    DITCH_ERR_OUT_OF_MEMORY = 2,
    DITCH_ERR_IO = 3,
    DITCH_ERR_PARSE = 4,
    DITCH_ERR_UNSUPPORTED = 5,
    DITCH_ERR_CANCELLED = 6,
    DITCH_ERR_BACKEND = 7,
    DITCH_ERR_CACHE_MISMATCH = 8
} ditch_status_t;

typedef enum ditch_backend_kind {
    DITCH_BACKEND_AUTO = 0,
    DITCH_BACKEND_CPU = 1,
    DITCH_BACKEND_VULKAN = 2,
    DITCH_BACKEND_MLX = 3,
    DITCH_BACKEND_NPU = 4
} ditch_backend_kind_t;

typedef enum ditch_power_mode {
    DITCH_POWER_PERFORMANCE = 0,
    DITCH_POWER_BALANCED = 1,
    DITCH_POWER_BATTERY = 2,
    DITCH_POWER_QUIET = 3
} ditch_power_mode_t;

typedef struct ditch_engine_config {
    ditch_backend_kind_t backend;
    ditch_power_mode_t power_mode;
    uint32_t max_threads;
    uint64_t memory_reserve_bytes;
    uint64_t kv_cache_budget_bytes;
    uint8_t dory_loop_count; /* 1..4 for Dory 2.0 */
    uint8_t allow_ssd_stream;
    uint8_t reserved[6];
} ditch_engine_config_t;

typedef struct ditch_capabilities {
    uint32_t abi_major;
    uint32_t abi_minor;
    uint32_t logical_cores;
    uint64_t total_ram_bytes;
    uint64_t available_ram_bytes;
    uint8_t has_sse2;
    uint8_t has_avx2;
    uint8_t has_avx512;
    uint8_t has_neon;
    uint8_t has_vulkan;
    uint8_t has_mlx;
    uint8_t has_npu;
    uint8_t reserved;
} ditch_capabilities_t;

typedef struct ditch_memory_stats {
    uint64_t budget_bytes;
    uint64_t weights_bytes;
    uint64_t kv_cache_bytes;
    uint64_t recurrent_state_bytes;
    uint64_t scratch_bytes;
    uint64_t reserve_bytes;
    uint64_t peak_bytes;
    uint64_t active_allocations;
} ditch_memory_stats_t;

typedef struct ditch_engine_telemetry {
    ditch_backend_kind_t active_backend;
    ditch_power_mode_t power_mode;
    uint32_t worker_threads;
    uint8_t dory_loop_count;
    uint8_t ssd_stream_enabled;
    uint8_t reserved[6];
    uint64_t io_ns;
    uint64_t cpu_ns;
    uint64_t vk_ns;
    uint64_t npu_ns;
    uint64_t sync_ns;
    const char* bottleneck;
} ditch_engine_telemetry_t;

typedef struct ditch_engine ditch_engine_t;
typedef struct ditch_session ditch_session_t;

ditch_engine_config_t ditch_default_config(void);
ditch_status_t ditch_probe_capabilities(ditch_capabilities_t* out);
ditch_status_t ditch_engine_create(const ditch_engine_config_t* cfg, ditch_engine_t** out);
void ditch_engine_destroy(ditch_engine_t* engine);
ditch_status_t ditch_engine_memory_stats(const ditch_engine_t* engine, ditch_memory_stats_t* out);
ditch_status_t ditch_engine_get_telemetry(const ditch_engine_t* engine, ditch_engine_telemetry_t* out);
ditch_status_t ditch_engine_set_telemetry_sample(
    ditch_engine_t* engine,
    uint64_t io_ns,
    uint64_t cpu_ns,
    uint64_t vk_ns,
    uint64_t npu_ns,
    uint64_t sync_ns
);
ditch_status_t ditch_engine_set_power_mode(ditch_engine_t* engine, ditch_power_mode_t mode);

ditch_status_t ditch_session_create(ditch_engine_t* engine, uint64_t session_id, uint8_t dory_loops, ditch_session_t** out);
void ditch_session_destroy(ditch_session_t* session);
ditch_status_t ditch_session_set_dory_loops(ditch_session_t* session, uint8_t loops);
ditch_status_t ditch_session_clear_cache(ditch_session_t* session);
ditch_status_t ditch_session_cancel(ditch_session_t* session);
uint64_t ditch_session_committed_tokens(const ditch_session_t* session);

const char* ditch_status_str(ditch_status_t status);

/* Harness-only header probe and detailed hardware info (ABI 0.1 additive). */
typedef struct ditch_model_probe {
    uint32_t gguf_version;
    uint32_t context_length;
    uint32_t layer_count;
    uint32_t embedding_dim;
    uint32_t head_count;
    uint32_t kv_head_count;
    uint32_t expert_count;
    uint32_t expert_used_count;
    uint32_t sliding_window;
    uint32_t ssm_state_size;
    uint32_t vocab_size;
    uint32_t family;
    uint32_t residency_policy;
    uint32_t fits_in_ram;
    uint64_t file_size_bytes;
    uint64_t weights_bytes;
    uint64_t kv_bytes_estimate;
    uint64_t recurrent_bytes_estimate;
    uint64_t reserve_bytes;
    char architecture[64];
    char name[128];
    char family_name[32];
} ditch_model_probe_t;

ditch_status_t ditch_engine_probe_gguf_header(
    const uint8_t* data,
    size_t size,
    uint64_t file_size_bytes,
    uint64_t avail_ram_bytes,
    uint64_t reserve_bytes,
    ditch_model_probe_t* out
);

typedef struct ditch_hw_details {
    uint32_t physical_cores;
    uint32_t logical_cores;
    uint8_t has_f16c;
    uint8_t has_avx2;
    uint8_t has_avx512;
    uint8_t has_neon;
    uint8_t has_vulkan;
    uint8_t reserved[3];
    uint64_t vulkan_memory_bytes;
    char vulkan_device[128];
} ditch_hw_details_t;

ditch_status_t ditch_engine_get_hardware_details(ditch_hw_details_t* out);

/* Model lifecycle and streaming generation (ABI 0.2 additive). */
typedef void (*ditch_token_cb_t)(const char* text_utf8, size_t len, void* user_data);

typedef struct ditch_model_status {
    uint8_t loaded;
    uint8_t reserved[7];
    ditch_backend_kind_t active_backend;
    uint32_t vocab_size;
    uint32_t context_limit;
    char model_path[512];
    char last_error[256];
} ditch_model_status_t;

typedef struct ditch_gen_stats {
    uint32_t prompt_tokens;
    uint32_t completion_tokens;
    uint64_t duration_ns;
    uint64_t reused_prefix_tokens;
} ditch_gen_stats_t;

ditch_status_t ditch_engine_load_model(
    ditch_engine_t* engine,
    const char* model_path,
    uint32_t max_context,
    const char* kv_quant,
    char* err_buf,
    size_t err_cap
);
ditch_status_t ditch_engine_unload_model(ditch_engine_t* engine);
ditch_status_t ditch_engine_model_status(const ditch_engine_t* engine, ditch_model_status_t* out);
typedef struct ditch_gen_params {
    float temperature;
    uint32_t top_k;
    float top_p;
    float min_p;
    float repeat_penalty;
    uint64_t seed;
} ditch_gen_params_t;

ditch_status_t ditch_session_generate(
    ditch_session_t* session,
    const char* prompt_utf8,
    uint32_t max_tokens,
    ditch_token_cb_t on_token,
    void* user_data,
    ditch_gen_stats_t* out_stats
);
ditch_status_t ditch_session_generate_ex(
    ditch_session_t* session,
    const char* prompt_utf8,
    uint32_t max_tokens,
    const ditch_gen_params_t* params,
    ditch_token_cb_t on_token,
    void* user_data,
    ditch_gen_stats_t* out_stats
);

#ifdef __cplusplus
}
#endif

#endif /* DITCH_ENGINE_H */
