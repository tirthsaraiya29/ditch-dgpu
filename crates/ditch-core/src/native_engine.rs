//! Safe in-process Rust wrapper around the C11 ditch_engine.h ABI.
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::ffi::CStr;
use std::os::raw::{c_char, c_int};
use std::ptr;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct DitchEngineConfigC {
    backend: c_int,
    power_mode: c_int,
    max_threads: u32,
    memory_reserve_bytes: u64,
    kv_cache_budget_bytes: u64,
    dory_loop_count: u8,
    allow_ssd_stream: u8,
    reserved: [u8; 6],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct DitchCapabilitiesC {
    abi_major: u32,
    abi_minor: u32,
    logical_cores: u32,
    total_ram_bytes: u64,
    available_ram_bytes: u64,
    has_sse2: u8,
    has_avx2: u8,
    has_avx512: u8,
    has_neon: u8,
    has_vulkan: u8,
    has_mlx: u8,
    has_npu: u8,
    reserved: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct DitchMemoryStatsC {
    budget_bytes: u64,
    weights_bytes: u64,
    kv_cache_bytes: u64,
    recurrent_state_bytes: u64,
    scratch_bytes: u64,
    reserve_bytes: u64,
    peak_bytes: u64,
    active_allocations: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct DitchEngineTelemetryC {
    active_backend: c_int,
    power_mode: c_int,
    worker_threads: u32,
    dory_loop_count: u8,
    ssd_stream_enabled: u8,
    reserved: [u8; 6],
    io_ns: u64,
    cpu_ns: u64,
    vk_ns: u64,
    npu_ns: u64,
    sync_ns: u64,
    bottleneck: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct DitchModelProbeC {
    gguf_version: u32,
    context_length: u32,
    layer_count: u32,
    embedding_dim: u32,
    head_count: u32,
    kv_head_count: u32,
    expert_count: u32,
    expert_used_count: u32,
    sliding_window: u32,
    ssm_state_size: u32,
    vocab_size: u32,
    family: u32,
    residency_policy: u32,
    fits_in_ram: u32,
    file_size_bytes: u64,
    weights_bytes: u64,
    kv_bytes_estimate: u64,
    recurrent_bytes_estimate: u64,
    reserve_bytes: u64,
    architecture: [c_char; 64],
    name: [c_char; 128],
    family_name: [c_char; 32],
}

impl Default for DitchModelProbeC {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct DitchHwDetailsC {
    physical_cores: u32,
    logical_cores: u32,
    has_f16c: u8,
    has_avx2: u8,
    has_avx512: u8,
    has_neon: u8,
    has_vulkan: u8,
    reserved: [u8; 3],
    vulkan_memory_bytes: u64,
    vulkan_device: [c_char; 128],
}

impl Default for DitchHwDetailsC {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct DitchModelStatusC {
    loaded: u8,
    reserved: [u8; 7],
    active_backend: c_int,
    vocab_size: u32,
    context_limit: u32,
    model_path: [c_char; 512],
    last_error: [c_char; 256],
}

impl Default for DitchModelStatusC {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct DitchGenStatsC {
    prompt_tokens: u32,
    completion_tokens: u32,
    duration_ns: u64,
    reused_prefix_tokens: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct DitchGenParamsC {
    temperature: f32,
    top_k: u32,
    top_p: f32,
    min_p: f32,
    repeat_penalty: f32,
    seed: u64,
}

type DitchTokenCb = extern "C" fn(*const c_char, usize, *mut std::ffi::c_void);

enum DitchEngineOpaque {}
enum DitchSessionOpaque {}

extern "C" {
    fn ditch_default_config() -> DitchEngineConfigC;
    fn ditch_probe_capabilities(out: *mut DitchCapabilitiesC) -> c_int;
    fn ditch_engine_create(
        cfg: *const DitchEngineConfigC,
        out: *mut *mut DitchEngineOpaque,
    ) -> c_int;
    fn ditch_engine_destroy(engine: *mut DitchEngineOpaque);
    fn ditch_engine_memory_stats(
        engine: *const DitchEngineOpaque,
        out: *mut DitchMemoryStatsC,
    ) -> c_int;
    fn ditch_engine_get_telemetry(
        engine: *const DitchEngineOpaque,
        out: *mut DitchEngineTelemetryC,
    ) -> c_int;
    fn ditch_engine_set_power_mode(engine: *mut DitchEngineOpaque, mode: c_int) -> c_int;
    fn ditch_engine_load_model(
        engine: *mut DitchEngineOpaque,
        model_path: *const c_char,
        max_context: u32,
        kv_quant: *const c_char,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn ditch_engine_unload_model(engine: *mut DitchEngineOpaque) -> c_int;
    fn ditch_engine_model_status(
        engine: *const DitchEngineOpaque,
        out: *mut DitchModelStatusC,
    ) -> c_int;
    fn ditch_session_create(
        engine: *mut DitchEngineOpaque,
        session_id: u64,
        dory_loops: u8,
        out: *mut *mut DitchSessionOpaque,
    ) -> c_int;
    fn ditch_session_destroy(session: *mut DitchSessionOpaque);
    fn ditch_session_clear_cache(session: *mut DitchSessionOpaque) -> c_int;
    fn ditch_session_cancel(session: *mut DitchSessionOpaque) -> c_int;
    fn ditch_session_generate_ex(
        session: *mut DitchSessionOpaque,
        prompt_utf8: *const c_char,
        max_tokens: u32,
        params: *const DitchGenParamsC,
        on_token: Option<DitchTokenCb>,
        user_data: *mut std::ffi::c_void,
        out_stats: *mut DitchGenStatsC,
    ) -> c_int;
    fn ditch_engine_probe_gguf_header(
        data: *const u8,
        size: usize,
        file_size_bytes: u64,
        avail_ram_bytes: u64,
        reserve_bytes: u64,
        out: *mut DitchModelProbeC,
    ) -> c_int;
    fn ditch_engine_get_hardware_details(out: *mut DitchHwDetailsC) -> c_int;
    fn ditch_status_str(status: c_int) -> *const c_char;
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeCapabilities {
    pub abi_version: String,
    pub logical_cores: u32,
    pub total_ram_bytes: u64,
    pub available_ram_bytes: u64,
    pub has_sse2: bool,
    pub has_avx2: bool,
    pub has_avx512: bool,
    pub has_neon: bool,
    pub has_vulkan: bool,
    pub has_mlx: bool,
    pub has_npu: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeMemoryStats {
    pub budget_bytes: u64,
    pub weights_bytes: u64,
    pub kv_cache_bytes: u64,
    pub recurrent_state_bytes: u64,
    pub scratch_bytes: u64,
    pub reserve_bytes: u64,
    pub peak_bytes: u64,
    pub active_allocations: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeTelemetry {
    pub active_backend: String,
    pub power_mode: String,
    pub worker_threads: u32,
    pub dory_loop_count: u8,
    pub ssd_stream_enabled: bool,
    pub io_ns: u64,
    pub cpu_ns: u64,
    pub vk_ns: u64,
    pub npu_ns: u64,
    pub sync_ns: u64,
    pub bottleneck: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeHwDetails {
    pub physical_cores: u32,
    pub logical_cores: u32,
    pub has_f16c: bool,
    pub has_avx2: bool,
    pub has_avx512: bool,
    pub has_neon: bool,
    pub has_vulkan: bool,
    pub vulkan_memory_bytes: u64,
    pub vulkan_device: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeModelProbe {
    pub gguf_version: u32,
    pub context_length: u32,
    pub layer_count: u32,
    pub embedding_dim: u32,
    pub head_count: u32,
    pub kv_head_count: u32,
    pub expert_count: u32,
    pub expert_used_count: u32,
    pub sliding_window: u32,
    pub ssm_state_size: u32,
    pub vocab_size: u32,
    pub family: u32,
    pub residency_policy: u32,
    pub fits_in_ram: bool,
    pub file_size_bytes: u64,
    pub weights_bytes: u64,
    pub kv_bytes_estimate: u64,
    pub recurrent_bytes_estimate: u64,
    pub reserve_bytes: u64,
    pub architecture: String,
    pub name: String,
    pub family_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeModelStatus {
    pub loaded: bool,
    pub active_backend: String,
    pub vocab_size: u32,
    pub context_limit: u32,
    pub model_path: String,
    pub last_error: String,
}

#[derive(Clone, Debug, Default)]
pub struct NativeGenStats {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub duration_ns: u64,
    pub reused_prefix_tokens: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct NativeGenParams {
    pub temperature: f32,
    pub top_k: u32,
    pub top_p: f32,
    pub min_p: f32,
    pub repeat_penalty: f32,
    pub seed: u64,
}

impl Default for NativeGenParams {
    fn default() -> Self {
        Self {
            temperature: 0.0,
            top_k: 0,
            top_p: 1.0,
            min_p: 0.0,
            repeat_penalty: 1.0,
            seed: 42,
        }
    }
}

pub struct NativeEngine {
    ptr: *mut DitchEngineOpaque,
}

// Engine internals synchronize shared state (MemoryBudget mutex) and are safe to share.
unsafe impl Send for NativeEngine {}
unsafe impl Sync for NativeEngine {}

impl Drop for NativeEngine {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe { ditch_engine_destroy(self.ptr) };
            self.ptr = ptr::null_mut();
        }
    }
}

fn status_message(code: c_int) -> String {
    unsafe {
        let p = ditch_status_str(code);
        if p.is_null() {
            format!("error code {code}")
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

fn backend_name(code: c_int) -> &'static str {
    match code {
        0 => "auto",
        1 => "cpu",
        2 => "vulkan",
        3 => "mlx",
        4 => "npu",
        _ => "unknown",
    }
}

fn power_mode_name(code: c_int) -> &'static str {
    match code {
        0 => "performance",
        1 => "balanced",
        2 => "battery",
        3 => "quiet",
        _ => "unknown",
    }
}

fn parse_power_mode(power_mode: &str) -> Result<c_int> {
    match power_mode.trim().to_ascii_lowercase().as_str() {
        "performance" => Ok(0),
        "balanced" => Ok(1),
        "battery" => Ok(2),
        "quiet" => Ok(3),
        other => bail!("invalid power_mode: {other}"),
    }
}

fn fixed_cstr(buf: &[c_char]) -> String {
    // C API guarantees NUL-termination via copy_cstr.
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

fn to_cstring_lossy(input: &str) -> std::ffi::CString {
    if !input.as_bytes().contains(&0) {
        if let Ok(c) = std::ffi::CString::new(input) {
            return c;
        }
    }
    let sanitized: Vec<u8> = input
        .bytes()
        .map(|b| if b == 0 { b' ' } else { b })
        .collect();
    // All NUL bytes have been replaced above.
    unsafe { std::ffi::CString::from_vec_unchecked(sanitized) }
}

impl NativeEngine {
    pub fn probe_capabilities() -> Result<NativeCapabilities> {
        let mut raw = DitchCapabilitiesC::default();
        let st = unsafe { ditch_probe_capabilities(&mut raw) };
        if st != 0 {
            bail!("ditch_probe_capabilities failed: {}", status_message(st));
        }
        Ok(NativeCapabilities {
            abi_version: format!("{}.{}", raw.abi_major, raw.abi_minor),
            logical_cores: raw.logical_cores,
            total_ram_bytes: raw.total_ram_bytes,
            available_ram_bytes: raw.available_ram_bytes,
            has_sse2: raw.has_sse2 != 0,
            has_avx2: raw.has_avx2 != 0,
            has_avx512: raw.has_avx512 != 0,
            has_neon: raw.has_neon != 0,
            has_vulkan: raw.has_vulkan != 0,
            has_mlx: raw.has_mlx != 0,
            has_npu: raw.has_npu != 0,
        })
    }

    pub fn hardware_details() -> Result<NativeHwDetails> {
        let mut raw = DitchHwDetailsC::default();
        let st = unsafe { ditch_engine_get_hardware_details(&mut raw) };
        if st != 0 {
            bail!(
                "ditch_engine_get_hardware_details failed: {}",
                status_message(st)
            );
        }
        Ok(NativeHwDetails {
            physical_cores: raw.physical_cores,
            logical_cores: raw.logical_cores,
            has_f16c: raw.has_f16c != 0,
            has_avx2: raw.has_avx2 != 0,
            has_avx512: raw.has_avx512 != 0,
            has_neon: raw.has_neon != 0,
            has_vulkan: raw.has_vulkan != 0,
            vulkan_memory_bytes: raw.vulkan_memory_bytes,
            vulkan_device: fixed_cstr(&raw.vulkan_device),
        })
    }

    pub fn probe_gguf_header(
        data: &[u8],
        file_size_bytes: u64,
        avail_ram_bytes: u64,
        reserve_bytes: u64,
    ) -> Result<NativeModelProbe> {
        let mut raw = DitchModelProbeC::default();
        let st = unsafe {
            ditch_engine_probe_gguf_header(
                data.as_ptr(),
                data.len(),
                file_size_bytes,
                avail_ram_bytes,
                reserve_bytes,
                &mut raw,
            )
        };
        if st != 0 {
            bail!(
                "ditch_engine_probe_gguf_header failed: {}",
                status_message(st)
            );
        }
        Ok(NativeModelProbe {
            gguf_version: raw.gguf_version,
            context_length: raw.context_length,
            layer_count: raw.layer_count,
            embedding_dim: raw.embedding_dim,
            head_count: raw.head_count,
            kv_head_count: raw.kv_head_count,
            expert_count: raw.expert_count,
            expert_used_count: raw.expert_used_count,
            sliding_window: raw.sliding_window,
            ssm_state_size: raw.ssm_state_size,
            vocab_size: raw.vocab_size,
            family: raw.family,
            residency_policy: raw.residency_policy,
            fits_in_ram: raw.fits_in_ram != 0,
            file_size_bytes: raw.file_size_bytes,
            weights_bytes: raw.weights_bytes,
            kv_bytes_estimate: raw.kv_bytes_estimate,
            recurrent_bytes_estimate: raw.recurrent_bytes_estimate,
            reserve_bytes: raw.reserve_bytes,
            architecture: fixed_cstr(&raw.architecture),
            name: fixed_cstr(&raw.name),
            family_name: fixed_cstr(&raw.family_name),
        })
    }

    pub fn new(
        dory_loops: u8,
        power_mode: &str,
        backend: &str,
        memory_reserve_mb: Option<u64>,
    ) -> Result<Self> {
        Self::new_with_options(dory_loops, power_mode, backend, memory_reserve_mb, false)
    }

    pub fn new_with_options(
        dory_loops: u8,
        power_mode: &str,
        backend: &str,
        memory_reserve_mb: Option<u64>,
        ssd_offload: bool,
    ) -> Result<Self> {
        let mut cfg = unsafe { ditch_default_config() };
        cfg.dory_loop_count = dory_loops;
        cfg.power_mode = parse_power_mode(power_mode)?;
        cfg.allow_ssd_stream = if ssd_offload { 1 } else { 0 };
        cfg.backend = match backend.trim().to_ascii_lowercase().as_str() {
            "auto" => 0,
            "cpu" => 1,
            "vulkan" => 2,
            "mlx" => 3,
            "npu" => 4,
            other => bail!("unsupported backend: {other}"),
        };
        if let Some(mb) = memory_reserve_mb {
            cfg.memory_reserve_bytes = mb.saturating_mul(1024 * 1024);
        }
        let mut raw: *mut DitchEngineOpaque = ptr::null_mut();
        let st = unsafe { ditch_engine_create(&cfg, &mut raw) };
        if st != 0 || raw.is_null() {
            bail!("ditch_engine_create failed: {}", status_message(st));
        }
        Ok(Self { ptr: raw })
    }

    pub fn load_model(&self, model_path: &str, max_context: u32, kv_quant: &str) -> Result<()> {
        let c_path = to_cstring_lossy(model_path);
        let c_kv = to_cstring_lossy(kv_quant);
        let mut err_buf = vec![0 as c_char; 512];
        let st = unsafe {
            ditch_engine_load_model(
                self.ptr,
                c_path.as_ptr(),
                max_context,
                c_kv.as_ptr(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if st != 0 {
            let detail = fixed_cstr(&err_buf);
            if detail.is_empty() {
                bail!("load_model failed: {}", status_message(st));
            }
            bail!("{detail}");
        }
        Ok(())
    }

    pub fn unload_model(&self) -> Result<()> {
        let st = unsafe { ditch_engine_unload_model(self.ptr) };
        if st != 0 {
            bail!("unload_model failed: {}", status_message(st));
        }
        Ok(())
    }

    pub fn model_status(&self) -> Result<NativeModelStatus> {
        let mut raw = DitchModelStatusC::default();
        let st = unsafe { ditch_engine_model_status(self.ptr, &mut raw) };
        if st != 0 {
            bail!("model_status failed: {}", status_message(st));
        }
        Ok(NativeModelStatus {
            loaded: raw.loaded != 0,
            active_backend: backend_name(raw.active_backend).to_owned(),
            vocab_size: raw.vocab_size,
            context_limit: raw.context_limit,
            model_path: fixed_cstr(&raw.model_path),
            last_error: fixed_cstr(&raw.last_error),
        })
    }

    pub fn generate(
        &self,
        prompt: &str,
        max_tokens: u32,
        dory_loops: u8,
        on_token: &mut dyn FnMut(&str),
    ) -> Result<NativeGenStats> {
        self.generate_with_cancel(
            1,
            prompt,
            max_tokens,
            dory_loops,
            None,
            &tokio_util::sync::CancellationToken::new(),
            on_token,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn generate_with_cancel(
        &self,
        session_id: u64,
        prompt: &str,
        max_tokens: u32,
        dory_loops: u8,
        params: Option<&NativeGenParams>,
        cancel: &tokio_util::sync::CancellationToken,
        on_token: &mut dyn FnMut(&str),
    ) -> Result<NativeGenStats> {
        struct TrampolineState<'a> {
            cb: &'a mut dyn FnMut(&str),
            pending: Vec<u8>,
        }

        extern "C" fn trampoline(ptr: *const c_char, len: usize, user_data: *mut std::ffi::c_void) {
            if ptr.is_null() || len == 0 || user_data.is_null() {
                return;
            }
            let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len) };
            let state = unsafe { &mut *(user_data as *mut TrampolineState<'_>) };
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                state.pending.extend_from_slice(bytes);
                let mut offset = 0usize;
                while offset < state.pending.len() {
                    match std::str::from_utf8(&state.pending[offset..]) {
                        Ok(valid) => {
                            if !valid.is_empty() {
                                (state.cb)(valid);
                            }
                            offset = state.pending.len();
                            break;
                        }
                        Err(err) => {
                            let valid_up_to = err.valid_up_to();
                            if valid_up_to > 0 {
                                let valid = std::str::from_utf8(
                                    &state.pending[offset..offset + valid_up_to],
                                )
                                .unwrap_or("");
                                if !valid.is_empty() {
                                    (state.cb)(valid);
                                }
                                offset += valid_up_to;
                            }
                            if let Some(error_len) = err.error_len() {
                                let lossy = String::from_utf8_lossy(
                                    &state.pending[offset..offset + error_len],
                                );
                                (state.cb)(&lossy);
                                offset += error_len;
                            } else {
                                // Incomplete trailing UTF-8 sequence; wait for the next token.
                                break;
                            }
                        }
                    }
                }
                if offset > 0 {
                    state.pending.drain(..offset);
                }
            }));
        }

        let mut sess: *mut DitchSessionOpaque = ptr::null_mut();
        let st = unsafe {
            ditch_session_create(self.ptr, session_id, dory_loops.clamp(1, 4), &mut sess)
        };
        if st != 0 || sess.is_null() {
            bail!("ditch_session_create failed: {}", status_message(st));
        }

        let live_sess = std::sync::Arc::new(std::sync::Mutex::new(Some(sess as usize)));
        let done_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_handle = if !cancel.is_cancelled() {
            let live = std::sync::Arc::clone(&live_sess);
            let done = std::sync::Arc::clone(&done_flag);
            let tok = cancel.clone();
            Some(std::thread::spawn(move || {
                while !done.load(std::sync::atomic::Ordering::Acquire) {
                    if tok.is_cancelled() {
                        if let Ok(guard) = live.lock() {
                            if let Some(addr) = *guard {
                                unsafe { ditch_session_cancel(addr as *mut DitchSessionOpaque) };
                            }
                        }
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }))
        } else {
            unsafe { ditch_session_cancel(sess) };
            None
        };

        struct SessGuard {
            live: std::sync::Arc<std::sync::Mutex<Option<usize>>>,
            done: std::sync::Arc<std::sync::atomic::AtomicBool>,
            watcher: Option<std::thread::JoinHandle<()>>,
        }
        impl Drop for SessGuard {
            fn drop(&mut self) {
                self.done.store(true, std::sync::atomic::Ordering::Release);
                let ptr = self.live.lock().ok().and_then(|mut g| g.take());
                if let Some(h) = self.watcher.take() {
                    let _ = h.join();
                }
                if let Some(addr) = ptr {
                    unsafe {
                        let _ = ditch_session_clear_cache(addr as *mut DitchSessionOpaque);
                        ditch_session_destroy(addr as *mut DitchSessionOpaque);
                    }
                }
            }
        }
        let _guard = SessGuard {
            live: live_sess,
            done: done_flag,
            watcher: cancel_handle,
        };

        let c_prompt = to_cstring_lossy(prompt);
        let mut stats = DitchGenStatsC::default();
        let c_params = params.map(|p| DitchGenParamsC {
            temperature: p.temperature,
            top_k: p.top_k,
            top_p: p.top_p,
            min_p: p.min_p,
            repeat_penalty: p.repeat_penalty,
            seed: p.seed,
        });
        let params_ptr = c_params
            .as_ref()
            .map_or(ptr::null(), |p| p as *const DitchGenParamsC);
        let mut state = TrampolineState {
            cb: on_token,
            pending: Vec::new(),
        };
        let user_data = (&mut state as *mut TrampolineState<'_>) as *mut std::ffi::c_void;
        let st = unsafe {
            ditch_session_generate_ex(
                sess,
                c_prompt.as_ptr(),
                max_tokens,
                params_ptr,
                Some(trampoline),
                user_data,
                &mut stats,
            )
        };
        if !state.pending.is_empty() {
            let tail = String::from_utf8_lossy(&state.pending);
            (state.cb)(&tail);
            state.pending.clear();
        }
        if st != 0 {
            bail!("generate failed: {}", status_message(st));
        }
        Ok(NativeGenStats {
            prompt_tokens: stats.prompt_tokens,
            completion_tokens: stats.completion_tokens,
            duration_ns: stats.duration_ns,
            reused_prefix_tokens: stats.reused_prefix_tokens,
        })
    }

    pub fn memory_stats(&self) -> Result<NativeMemoryStats> {
        let mut raw = DitchMemoryStatsC::default();
        let st = unsafe { ditch_engine_memory_stats(self.ptr, &mut raw) };
        if st != 0 {
            bail!("ditch_engine_memory_stats failed: {}", status_message(st));
        }
        Ok(NativeMemoryStats {
            budget_bytes: raw.budget_bytes,
            weights_bytes: raw.weights_bytes,
            kv_cache_bytes: raw.kv_cache_bytes,
            recurrent_state_bytes: raw.recurrent_state_bytes,
            scratch_bytes: raw.scratch_bytes,
            reserve_bytes: raw.reserve_bytes,
            peak_bytes: raw.peak_bytes,
            active_allocations: raw.active_allocations,
        })
    }

    pub fn set_power_mode(&mut self, power_mode: &str) -> Result<()> {
        let mode = parse_power_mode(power_mode)?;
        let st = unsafe { ditch_engine_set_power_mode(self.ptr, mode) };
        if st != 0 {
            bail!("ditch_engine_set_power_mode failed: {}", status_message(st));
        }
        Ok(())
    }

    pub fn telemetry(&self) -> Result<NativeTelemetry> {
        let mut raw = DitchEngineTelemetryC {
            active_backend: 0,
            power_mode: 0,
            worker_threads: 0,
            dory_loop_count: 1,
            ssd_stream_enabled: 0,
            reserved: [0; 6],
            io_ns: 0,
            cpu_ns: 0,
            vk_ns: 0,
            npu_ns: 0,
            sync_ns: 0,
            bottleneck: ptr::null(),
        };
        let st = unsafe { ditch_engine_get_telemetry(self.ptr, &mut raw) };
        if st != 0 {
            bail!("ditch_engine_get_telemetry failed: {}", status_message(st));
        }
        let bottleneck = if raw.bottleneck.is_null() {
            "unknown".into()
        } else {
            unsafe { CStr::from_ptr(raw.bottleneck) }
                .to_string_lossy()
                .into_owned()
        };
        Ok(NativeTelemetry {
            active_backend: backend_name(raw.active_backend).into(),
            power_mode: power_mode_name(raw.power_mode).into(),
            worker_threads: raw.worker_threads,
            dory_loop_count: raw.dory_loop_count,
            ssd_stream_enabled: raw.ssd_stream_enabled != 0,
            io_ns: raw.io_ns,
            cpu_ns: raw.cpu_ns,
            vk_ns: raw.vk_ns,
            npu_ns: raw.npu_ns,
            sync_ns: raw.sync_ns,
            bottleneck,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_engine_probe_and_lifecycle_zero_leaks() {
        let caps = NativeEngine::probe_capabilities().unwrap();
        assert!(caps.logical_cores >= 1);
        let engine = NativeEngine::new(2, "balanced", "auto", Some(512)).unwrap();
        let mem = engine.memory_stats().unwrap();
        assert_eq!(mem.active_allocations, 0);
        let tm = engine.telemetry().unwrap();
        assert_eq!(tm.dory_loop_count, 2);
        assert_eq!(tm.power_mode, "balanced");
        assert_eq!(tm.io_ns + tm.cpu_ns + tm.vk_ns + tm.npu_ns + tm.sync_ns, 0);
    }

    #[test]
    fn native_engine_rejects_invalid_dory_loops() {
        assert!(NativeEngine::new(0, "balanced", "auto", None).is_err());
        assert!(NativeEngine::new(5, "balanced", "auto", None).is_err());
        assert!(NativeEngine::new(1, "balanced", "cuda", None).is_err());
    }

    #[test]
    fn v2_abi_struct_layouts_match_c_header() {
        assert_eq!(std::mem::size_of::<DitchModelProbeC>(), 320);
        assert_eq!(std::mem::align_of::<DitchModelProbeC>(), 8);
        assert_eq!(std::mem::offset_of!(DitchModelProbeC, file_size_bytes), 56);
        assert_eq!(std::mem::offset_of!(DitchModelProbeC, architecture), 96);
        assert_eq!(std::mem::offset_of!(DitchModelProbeC, name), 160);
        assert_eq!(std::mem::offset_of!(DitchModelProbeC, family_name), 288);

        assert_eq!(std::mem::size_of::<DitchHwDetailsC>(), 152);
        assert_eq!(std::mem::align_of::<DitchHwDetailsC>(), 8);
        assert_eq!(std::mem::offset_of!(DitchHwDetailsC, has_f16c), 8);
        assert_eq!(
            std::mem::offset_of!(DitchHwDetailsC, vulkan_memory_bytes),
            16
        );
        assert_eq!(std::mem::offset_of!(DitchHwDetailsC, vulkan_device), 24);
    }

    #[test]
    fn v2_hardware_details_power_mode_and_gguf_probe() {
        let hw = NativeEngine::hardware_details().unwrap();
        assert!(hw.physical_cores >= 1);
        assert!(hw.logical_cores >= hw.physical_cores);

        let mut engine = NativeEngine::new(1, "balanced", "auto", Some(256)).unwrap();
        engine.set_power_mode("quiet").unwrap();
        assert_eq!(engine.telemetry().unwrap().power_mode, "quiet");
        assert!(engine.set_power_mode("turbo").is_err());

        let mut gguf = Vec::new();
        let push_str = |b: &mut Vec<u8>, s: &str| {
            b.extend_from_slice(&(s.len() as u64).to_le_bytes());
            b.extend_from_slice(s.as_bytes());
        };
        gguf.extend_from_slice(&0x4655_4747u32.to_le_bytes());
        gguf.extend_from_slice(&3u32.to_le_bytes());
        gguf.extend_from_slice(&0u64.to_le_bytes());
        gguf.extend_from_slice(&2u64.to_le_bytes());
        push_str(&mut gguf, "general.architecture");
        gguf.extend_from_slice(&8u32.to_le_bytes());
        push_str(&mut gguf, "qwen3");
        push_str(&mut gguf, "general.name");
        gguf.extend_from_slice(&8u32.to_le_bytes());
        push_str(&mut gguf, "qwen3-probe");

        let probe = NativeEngine::probe_gguf_header(
            &gguf,
            gguf.len() as u64,
            16 * 1024 * 1024 * 1024,
            512 * 1024 * 1024,
        )
        .unwrap();
        assert_eq!(probe.gguf_version, 3);
        assert_eq!(probe.architecture, "qwen3");
        assert_eq!(probe.name, "qwen3-probe");
        assert!(probe.fits_in_ram);
    }
}
