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

enum DitchEngineOpaque {}

extern "C" {
    fn ditch_default_config() -> DitchEngineConfigC;
    fn ditch_probe_capabilities(out: *mut DitchCapabilitiesC) -> c_int;
    fn ditch_engine_create(cfg: *const DitchEngineConfigC, out: *mut *mut DitchEngineOpaque) -> c_int;
    fn ditch_engine_destroy(engine: *mut DitchEngineOpaque);
    fn ditch_engine_memory_stats(engine: *const DitchEngineOpaque, out: *mut DitchMemoryStatsC) -> c_int;
    fn ditch_engine_get_telemetry(engine: *const DitchEngineOpaque, out: *mut DitchEngineTelemetryC) -> c_int;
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

    pub fn new(dory_loops: u8, power_mode: &str, backend: &str, memory_reserve_mb: Option<u64>) -> Result<Self> {
        let mut cfg = unsafe { ditch_default_config() };
        cfg.dory_loop_count = dory_loops;
        cfg.power_mode = match power_mode {
            "performance" => 0,
            "balanced" => 1,
            "battery" => 2,
            "quiet" => 3,
            other => bail!("invalid power_mode: {other}"),
        };
        cfg.backend = match backend {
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
            unsafe { CStr::from_ptr(raw.bottleneck) }.to_string_lossy().into_owned()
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
}
