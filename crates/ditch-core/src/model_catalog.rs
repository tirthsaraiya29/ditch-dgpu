//! Header-only GGUF model catalog scanner and memory residency planner.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const GGUF_MAGIC: u32 = 0x4655_4747; // "GGUF" little-endian
const HEADER_PREFIX_CAP: usize = 4 * 1024 * 1024;
const MAX_STRING_LEN: u64 = 16 * 1024 * 1024;
const MAX_TENSORS: u64 = 65_536;
const MAX_KV_ENTRIES: u64 = 65_536;
const MAX_ARRAY_LEN: u64 = 1_000_000;
const MAX_DIMS: u32 = 8;
const MAX_SCAN_DEPTH: usize = 4;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiscoveredModel {
    pub path: String,
    pub relative_path: String,
    pub name: String,
    pub family: String,
    pub architecture: String,
    pub file_size_bytes: u64,
    pub context_length: u32,
    pub layer_count: u32,
    pub embedding_dim: u32,
    pub head_count: u32,
    pub kv_head_count: u32,
    pub expert_count: u32,
    pub expert_used_count: u32,
    pub sliding_window: u32,
    pub ssm_state_size: u32,
    pub vocab_size: u64,
    pub kv_bytes_estimate: u64,
    pub recurrent_bytes_estimate: u64,
    pub reserve_bytes: u64,
    pub residency_policy: String,
    pub fits_in_ram: bool,
    pub quant_summary: String,
}

#[derive(Default)]
struct ParsedHeader {
    architecture: String,
    model_name: String,
    context_length: u32,
    layer_count: u32,
    embedding_dim: u32,
    head_count: u32,
    kv_head_count: u32,
    sliding_window: u32,
    expert_count: u32,
    expert_used_count: u32,
    ssm_conv_kernel: u32,
    ssm_state_size: u32,
    ssm_inner_size: u32,
    vocab_size: u64,
    dtype_counts: BTreeMap<&'static str, u32>,
    file_type: Option<u32>,
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn read_bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.remaining() {
            return None;
        }
        let slice = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Some(slice)
    }

    fn skip(&mut self, n: u64) -> bool {
        let Ok(n) = usize::try_from(n) else {
            return false;
        };
        if n > self.remaining() {
            return false;
        }
        self.pos += n;
        true
    }

    fn read_u32(&mut self) -> Option<u32> {
        let b = self.read_bytes(4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i32(&mut self) -> Option<i32> {
        let b = self.read_bytes(4)?;
        Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u64(&mut self) -> Option<u64> {
        let b = self.read_bytes(8)?;
        Some(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    fn read_string(&mut self) -> Option<String> {
        let len = self.read_u64()?;
        if len > MAX_STRING_LEN {
            return None;
        }
        let len = usize::try_from(len).ok()?;
        let bytes = self.read_bytes(len)?;
        Some(String::from_utf8_lossy(bytes).into_owned())
    }
}

fn ggml_type_name(raw: u32) -> &'static str {
    match raw {
        0 => "F32",
        1 => "F16",
        2 => "Q4_0",
        3 => "Q4_1",
        6 => "Q5_0",
        7 => "Q5_1",
        8 => "Q8_0",
        12 => "Q4_K",
        13 => "Q5_K",
        14 => "Q6_K",
        15 => "Q8_K",
        16 => "IQ2_XXS",
        21 => "IQ3_S",
        23 => "IQ4_XS",
        24 => "I8",
        30 => "BF16",
        _ => "UNKNOWN",
    }
}

fn gguf_file_type_name(ft: u32) -> &'static str {
    match ft {
        0 => "F32",
        1 => "F16",
        2 => "Q4_0",
        3 => "Q4_1",
        7 => "Q8_0",
        8 => "Q5_0",
        9 => "Q5_1",
        10 => "Q2_K",
        11 => "Q3_K_S",
        12 => "Q3_K_M",
        13 => "Q3_K_L",
        14 => "Q4_K_S",
        15 => "Q4_K_M",
        16 => "Q5_K_S",
        17 => "Q5_K_M",
        18 => "Q6_K",
        19 => "IQ2_XXS",
        20 => "IQ2_XS",
        21 => "Q2_K_S",
        22 => "IQ3_XS",
        23 => "IQ3_XXS",
        24 => "IQ1_S",
        25 => "IQ4_NL",
        26 => "IQ3_S",
        27 => "IQ3_M",
        28 => "IQ2_S",
        29 => "IQ2_M",
        30 => "IQ4_XS",
        31 => "IQ1_M",
        32 => "BF16",
        _ => "UNKNOWN",
    }
}

enum KvValue {
    Skipped,
    U32(u32),
    I32(i32),
    U64(u64),
    Str(String),
    Array(u64),
}

fn read_kv_value(r: &mut Reader<'_>, vtype: u32, capture: bool) -> Option<KvValue> {
    match vtype {
        0 | 1 | 7 => r.skip(1).then_some(KvValue::Skipped),
        2 | 3 => r.skip(2).then_some(KvValue::Skipped),
        4 => r.read_u32().map(KvValue::U32),
        5 => r.read_i32().map(KvValue::I32),
        6 => r.skip(4).then_some(KvValue::Skipped),
        8 => {
            if capture {
                r.read_string().map(KvValue::Str)
            } else {
                let len = r.read_u64()?;
                if len > MAX_STRING_LEN {
                    return None;
                }
                r.skip(len).then_some(KvValue::Skipped)
            }
        }
        9 => {
            let elem_type = r.read_u32()?;
            let count = r.read_u64()?;
            if count > MAX_ARRAY_LEN {
                return None;
            }
            for _ in 0..count {
                read_kv_value(r, elem_type, false)?;
            }
            Some(KvValue::Array(count))
        }
        10 => r.read_u64().map(KvValue::U64),
        11 | 12 => r.skip(8).then_some(KvValue::Skipped),
        _ => None,
    }
}

fn classify_family(arch: &str, model_name: &str, file_name: &str) -> &'static str {
    let a = arch.to_ascii_lowercase();
    let n = model_name.to_ascii_lowercase();
    let f = file_name.to_ascii_lowercase();
    let has = |needle: &str| a.contains(needle) || n.contains(needle) || f.contains(needle);
    if has("dory") || has("nemotron_dory") {
        "dory2"
    } else if has("qwen4") {
        "qwen4"
    } else if has("qwen3") {
        "qwen3"
    } else if has("gemma4") {
        "gemma4"
    } else if has("mellum") {
        "mellum"
    } else if has("mamba") {
        "mamba"
    } else if has("ornith") {
        "ornith"
    } else if has("inkling2") || has("inkling") {
        "inkling2"
    } else {
        "dense"
    }
}

fn parse_gguf_header_prefix(data: &[u8], file_size_bytes: u64) -> Result<ParsedHeader> {
    if data.len() < 24 {
        bail!("buffer too small for GGUF header");
    }
    let mut r = Reader::new(data);
    let magic = r.read_u32().context("reading GGUF magic")?;
    if magic != GGUF_MAGIC {
        bail!("invalid GGUF magic");
    }
    let version = r.read_u32().context("reading GGUF version")?;
    if !(2..=3).contains(&version) {
        bail!("unsupported GGUF version {version}");
    }
    let tensor_count = r.read_u64().context("reading GGUF tensor count")?;
    let kv_count = r.read_u64().context("reading GGUF kv count")?;
    if tensor_count > MAX_TENSORS || kv_count > MAX_KV_ENTRIES {
        bail!("GGUF header counts exceed safety limits");
    }

    let truncated_by_cap = file_size_bytes > HEADER_PREFIX_CAP as u64 && data.len() >= HEADER_PREFIX_CAP;
    let mut out = ParsedHeader::default();

    for _ in 0..kv_count {
        let Some(key) = r.read_string() else {
            if truncated_by_cap {
                return Ok(out);
            }
            bail!("truncated GGUF metadata key");
        };
        let Some(vtype) = r.read_u32() else {
            if truncated_by_cap {
                return Ok(out);
            }
            bail!("truncated GGUF metadata value type for key: {key}");
        };
        let Some(val) = read_kv_value(&mut r, vtype, true) else {
            if truncated_by_cap {
                return Ok(out);
            }
            bail!("invalid GGUF metadata value for key: {key}");
        };
        match val {
            KvValue::Str(s) => {
                if key == "general.architecture" {
                    out.architecture = s;
                } else if key == "general.name" {
                    out.model_name = s;
                }
            }
            KvValue::U32(u) => {
                if key == "general.file_type" {
                    out.file_type = Some(u);
                } else if key.ends_with(".context_length") {
                    out.context_length = u;
                } else if key.ends_with(".block_count") {
                    out.layer_count = u;
                } else if key.ends_with(".embedding_length") {
                    out.embedding_dim = u;
                } else if key.ends_with(".attention.head_count") {
                    out.head_count = u;
                } else if key.ends_with(".attention.head_count_kv") {
                    out.kv_head_count = u;
                } else if key.ends_with(".attention.sliding_window") {
                    out.sliding_window = u;
                } else if key.ends_with(".expert_count") {
                    out.expert_count = u;
                } else if key.ends_with(".expert_used_count") {
                    out.expert_used_count = u;
                } else if key.ends_with(".ssm.conv_kernel") {
                    out.ssm_conv_kernel = u;
                } else if key.ends_with(".ssm.state_size") {
                    out.ssm_state_size = u;
                } else if key.ends_with(".ssm.inner_size") {
                    out.ssm_inner_size = u;
                }
            }
            KvValue::I32(i) if i > 0 => {
                let u = i as u32;
                if key.ends_with(".attention.sliding_window") {
                    out.sliding_window = u;
                } else if key.ends_with(".expert_count") {
                    out.expert_count = u;
                } else if key.ends_with(".expert_used_count") {
                    out.expert_used_count = u;
                } else if key.ends_with(".ssm.conv_kernel") {
                    out.ssm_conv_kernel = u;
                } else if key.ends_with(".ssm.state_size") {
                    out.ssm_state_size = u;
                } else if key.ends_with(".ssm.inner_size") {
                    out.ssm_inner_size = u;
                }
            }
            KvValue::U64(u) => {
                if key == "tokenizer.ggml.vocab_size" || key == "general.vocab_size" {
                    out.vocab_size = u;
                }
            }
            KvValue::Array(count) => {
                if key == "tokenizer.ggml.tokens" {
                    out.vocab_size = count;
                }
            }
            _ => {}
        }
    }

    for _ in 0..tensor_count {
        let Some(_name) = r.read_string() else {
            break;
        };
        let Some(ndims) = r.read_u32() else {
            break;
        };
        if ndims == 0 || ndims > MAX_DIMS {
            break;
        }
        if !r.skip((ndims as u64).saturating_mul(8)) {
            break;
        }
        let Some(raw_type) = r.read_u32() else {
            break;
        };
        let Some(_offset) = r.read_u64() else {
            break;
        };
        let label = ggml_type_name(raw_type);
        *out.dtype_counts.entry(label).or_insert(0) += 1;
    }

    Ok(out)
}

fn format_quant_summary(header: &ParsedHeader) -> String {
    if let Some(ft) = header.file_type {
        let label = gguf_file_type_name(ft);
        if label != "UNKNOWN" {
            return label.to_owned();
        }
    }
    if header.dtype_counts.is_empty() {
        return "unknown".to_owned();
    }
    let mut ranked: Vec<(&'static str, u32)> = header
        .dtype_counts
        .iter()
        .filter(|(k, _)| **k != "UNKNOWN")
        .map(|(k, v)| (*k, *v))
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    match ranked.as_slice() {
        [] => "unknown".to_owned(),
        [(only, _)] => (*only).to_owned(),
        [(first, _), (second, _), ..] => format!("{first}/{second}"),
    }
}

fn compute_memory_plan(
    h: &ParsedHeader,
    file_size_bytes: u64,
    available_ram_bytes: u64,
    reserve_bytes: u64,
) -> (u64, u64, &'static str, bool) {
    let kv_heads = if h.kv_head_count > 0 { h.kv_head_count } else { h.head_count };
    let head_dim = if h.head_count > 0 {
        h.embedding_dim / h.head_count
    } else {
        0
    };
    let eff_ctx = if h.sliding_window > 0 && h.context_length > 0 {
        h.context_length.min(h.sliding_window)
    } else {
        h.context_length
    };
    // f16 KV baseline estimate: 2 (K+V) * layers * kv_heads * head_dim * ctx * 2 bytes.
    let kv_bytes_estimate = 2u64
        .saturating_mul(h.layer_count as u64)
        .saturating_mul(kv_heads as u64)
        .saturating_mul(head_dim as u64)
        .saturating_mul(eff_ctx as u64)
        .saturating_mul(2);

    let recurrent_bytes_estimate = if h.ssm_state_size > 0 {
        let inner = h.ssm_inner_size.max(h.embedding_dim) as u64;
        let conv = h.ssm_conv_kernel.max(4) as u64;
        let state = (h.layer_count as u64)
            .saturating_mul(inner)
            .saturating_mul(h.ssm_state_size as u64)
            .saturating_mul(4);
        let conv_buf = (h.layer_count as u64)
            .saturating_mul(inner)
            .saturating_mul(conv)
            .saturating_mul(4);
        state.saturating_add(conv_buf)
    } else {
        0
    };

    let usable = available_ram_bytes.saturating_sub(reserve_bytes);
    let total_full = file_size_bytes
        .saturating_add(kv_bytes_estimate)
        .saturating_add(recurrent_bytes_estimate);
    let fits_in_ram = total_full <= usable;
    let residency_policy = if fits_in_ram {
        "full_ram"
    } else if h.expert_count > 0 && file_size_bytes > usable {
        "ssd_stream_experts"
    } else {
        "hybrid_kv_budget"
    };
    (kv_bytes_estimate, recurrent_bytes_estimate, residency_policy, fits_in_ram)
}

fn read_header_prefix(path: &Path) -> Result<(Vec<u8>, u64)> {
    let mut file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let file_size_bytes = file.metadata()?.len();
    let to_read = (file_size_bytes as usize).min(HEADER_PREFIX_CAP);
    let mut buf = vec![0u8; to_read];
    let mut filled = 0usize;
    while filled < to_read {
        let n = file.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    buf.truncate(filled);
    Ok((buf, file_size_bytes))
}

fn probe_with_relative(
    canonical_path: &Path,
    relative_path: String,
    available_ram_bytes: u64,
    reserve_bytes: u64,
) -> Result<DiscoveredModel> {
    let (prefix, file_size_bytes) = read_header_prefix(canonical_path)?;
    let header = parse_gguf_header_prefix(&prefix, file_size_bytes)?;
    let file_name = canonical_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = if header.model_name.trim().is_empty() {
        canonical_path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| file_name.clone())
    } else {
        header.model_name.clone()
    };
    let family = classify_family(&header.architecture, &header.model_name, &file_name).to_owned();
    let quant_summary = format_quant_summary(&header);
    let (kv_bytes_estimate, recurrent_bytes_estimate, residency_policy, fits_in_ram) =
        compute_memory_plan(&header, file_size_bytes, available_ram_bytes, reserve_bytes);

    Ok(DiscoveredModel {
        path: canonical_path.display().to_string(),
        relative_path,
        name,
        family,
        architecture: header.architecture,
        file_size_bytes,
        context_length: header.context_length,
        layer_count: header.layer_count,
        embedding_dim: header.embedding_dim,
        head_count: header.head_count,
        kv_head_count: header.kv_head_count,
        expert_count: header.expert_count,
        expert_used_count: header.expert_used_count,
        sliding_window: header.sliding_window,
        ssm_state_size: header.ssm_state_size,
        vocab_size: header.vocab_size,
        kv_bytes_estimate,
        recurrent_bytes_estimate,
        reserve_bytes,
        residency_policy: residency_policy.to_owned(),
        fits_in_ram,
        quant_summary,
    })
}

pub fn probe_gguf_file(
    path: &Path,
    available_ram_bytes: u64,
    reserve_bytes: u64,
) -> Result<DiscoveredModel> {
    let canonical = fs::canonicalize(path).with_context(|| format!("resolving {}", path.display()))?;
    if !canonical.is_file() {
        bail!("model path is not a file: {}", canonical.display());
    }
    let rel = canonical
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| canonical.display().to_string());
    probe_with_relative(&canonical, rel, available_ram_bytes, reserve_bytes)
}

pub fn scan_models_dir(
    dir: &Path,
    available_ram_bytes: u64,
    reserve_bytes: u64,
) -> Result<Vec<DiscoveredModel>> {
    let canonical_root =
        fs::canonicalize(dir).with_context(|| format!("resolving models dir {}", dir.display()))?;
    if !canonical_root.is_dir() {
        bail!("models path is not a directory: {}", canonical_root.display());
    }

    let mut out = Vec::new();
    walk_models(
        &canonical_root,
        &canonical_root,
        0,
        available_ram_bytes,
        reserve_bytes,
        &mut out,
    );
    out.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    Ok(out)
}

fn walk_models(
    root: &Path,
    current: &Path,
    depth: usize,
    available_ram_bytes: u64,
    reserve_bytes: u64,
    out: &mut Vec<DiscoveredModel>,
) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if file_name.starts_with('.') {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let is_symlink = meta.file_type().is_symlink();
        let Ok(canonical) = fs::canonicalize(&path) else {
            continue;
        };
        // Reject symlinks that resolve outside the configured models directory.
        if is_symlink && !canonical.starts_with(root) {
            continue;
        }
        if !canonical.starts_with(root) {
            continue;
        }
        if canonical.is_dir() {
            if depth < MAX_SCAN_DEPTH {
                walk_models(
                    root,
                    &canonical,
                    depth + 1,
                    available_ram_bytes,
                    reserve_bytes,
                    out,
                );
            }
            continue;
        }
        let is_gguf = canonical
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("gguf"))
            .unwrap_or(false);
        if !is_gguf {
            continue;
        }
        let rel = canonical
            .strip_prefix(root)
            .unwrap_or(&canonical)
            .to_string_lossy()
            .replace('\\', "/");
        if let Ok(model) = probe_with_relative(&canonical, rel, available_ram_bytes, reserve_bytes) {
            out.push(model);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn push_str(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    }

    fn push_kv_str(buf: &mut Vec<u8>, k: &str, v: &str) {
        push_str(buf, k);
        buf.extend_from_slice(&8u32.to_le_bytes());
        push_str(buf, v);
    }

    fn push_kv_u32(buf: &mut Vec<u8>, k: &str, v: u32) {
        push_str(buf, k);
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(&v.to_le_bytes());
    }

    fn build_synthetic_gguf(
        arch: &str,
        name: &str,
        ctx: u32,
        layers: u32,
        dim: u32,
        heads: u32,
        kv_heads: u32,
        experts: u32,
        experts_used: u32,
        sliding_window: u32,
        ssm_state: u32,
        dtype: u32,
    ) -> Vec<u8> {
        let mut kv_count = 7u64;
        if experts > 0 {
            kv_count += 2;
        }
        if sliding_window > 0 {
            kv_count += 1;
        }
        if ssm_state > 0 {
            kv_count += 1;
        }

        let mut buf = Vec::new();
        buf.extend_from_slice(&GGUF_MAGIC.to_le_bytes());
        buf.extend_from_slice(&3u32.to_le_bytes()); // v3
        buf.extend_from_slice(&1u64.to_le_bytes()); // 1 tensor header
        buf.extend_from_slice(&kv_count.to_le_bytes());

        push_kv_str(&mut buf, "general.architecture", arch);
        push_kv_str(&mut buf, "general.name", name);
        push_kv_u32(&mut buf, &format!("{arch}.context_length"), ctx);
        push_kv_u32(&mut buf, &format!("{arch}.block_count"), layers);
        push_kv_u32(&mut buf, &format!("{arch}.embedding_length"), dim);
        push_kv_u32(&mut buf, &format!("{arch}.attention.head_count"), heads);
        push_kv_u32(&mut buf, &format!("{arch}.attention.head_count_kv"), kv_heads);
        if experts > 0 {
            push_kv_u32(&mut buf, &format!("{arch}.expert_count"), experts);
            push_kv_u32(&mut buf, &format!("{arch}.expert_used_count"), experts_used);
        }
        if sliding_window > 0 {
            push_kv_u32(&mut buf, &format!("{arch}.attention.sliding_window"), sliding_window);
        }
        if ssm_state > 0 {
            push_kv_u32(&mut buf, &format!("{arch}.ssm.state_size"), ssm_state);
        }

        // Single tensor header without payload bytes.
        push_str(&mut buf, "blk.0.attn_q.weight");
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&(dim as u64).to_le_bytes());
        buf.extend_from_slice(&(dim as u64).to_le_bytes());
        buf.extend_from_slice(&dtype.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
        buf
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ditch-catalog-{tag}-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scans_all_supported_families_and_computes_residency_policies() {
        let dir = temp_dir("families");
        let cases = [
            ("qwen3.8-27b.gguf", "qwen3", "qwen3.8-27b", 32768, 64, 5120, 40, 8, 0, 0, 0, 0, 12u32, "qwen3", "Q4_K"),
            ("qwen4-35b.gguf", "qwen4_moe", "qwen4-35b", 32768, 40, 2048, 16, 4, 256, 8, 0, 0, 12u32, "qwen4", "Q4_K"),
            ("gemma4.gguf", "gemma4", "gemma4-9b", 8192, 32, 3584, 16, 8, 0, 0, 1024, 0, 8u32, "gemma4", "Q8_0"),
            ("mamba2.gguf", "mamba2", "mamba2-7b", 16384, 48, 4096, 1, 1, 0, 0, 0, 128, 1u32, "mamba", "F16"),
            ("ornith.gguf", "ornith", "ornith-mini", 4096, 24, 2048, 16, 4, 0, 0, 0, 0, 12u32, "ornith", "Q4_K"),
            ("inkling2-mini.gguf", "inkling2", "inkling2-mini", 4096, 16, 1024, 8, 4, 0, 0, 0, 0, 14u32, "inkling2", "Q6_K"),
            ("mellum.gguf", "mellum", "mellum-4b", 8192, 32, 3072, 24, 6, 0, 0, 0, 0, 12u32, "mellum", "Q4_K"),
            ("dory2.gguf", "nemotron_dory", "dory2-12b", 16384, 36, 4096, 32, 8, 0, 0, 0, 0, 12u32, "dory2", "Q4_K"),
        ];

        for (file, arch, name, ctx, layers, dim, heads, kv_heads, exp, exp_used, sw, ssm, dtype, _, _) in cases {
            let bytes = build_synthetic_gguf(arch, name, ctx, layers, dim, heads, kv_heads, exp, exp_used, sw, ssm, dtype);
            fs::write(dir.join(file), bytes).unwrap();
        }

        let found = scan_models_dir(&dir, 64 * 1024 * 1024 * 1024, 512 * 1024 * 1024).unwrap();
        assert_eq!(found.len(), cases.len());

        for (_, _, name, _, _, _, _, _, _, _, _, ssm, _, expected_family, expected_quant) in cases {
            let m = found.iter().find(|m| m.name == name).expect("model missing");
            assert_eq!(m.family, expected_family, "family mismatch for {name}");
            assert_eq!(m.quant_summary, expected_quant, "quant mismatch for {name}");
            assert!(m.fits_in_ram);
            assert_eq!(m.residency_policy, "full_ram");
            if ssm > 0 {
                assert!(m.recurrent_bytes_estimate > 0);
            }
        }

        // With tiny RAM budget, MoE with >usable size triggers ssd_stream_experts.
        let qwen4_path = dir.join("qwen4-35b.gguf");
        let small_ram = probe_gguf_file(&qwen4_path, 128, 64).unwrap();
        assert!(!small_ram.fits_in_ram);
        assert_eq!(small_ram.residency_policy, "ssd_stream_experts");

        // Dense model over RAM budget triggers hybrid_kv_budget.
        let gemma_path = dir.join("gemma4.gguf");
        let dense_tight = probe_gguf_file(&gemma_path, 1024 * 1024, 512 * 1024).unwrap();
        assert!(!dense_tight.fits_in_ram);
        assert_eq!(dense_tight.residency_policy, "hybrid_kv_budget");

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn header_only_read_skips_sparse_payload() {
        let dir = temp_dir("sparse");
        let path = dir.join("big-qwen4.gguf");
        let header = build_synthetic_gguf("qwen4", "qwen4-sparse", 8192, 16, 1024, 8, 4, 64, 4, 0, 0, 12);
        let f = File::create(&path).unwrap();
        // Set logical size to 64 MiB without allocating payload.
        f.set_len(64 * 1024 * 1024).unwrap();
        drop(f);
        let mut rw = fs::OpenOptions::new().write(true).open(&path).unwrap();
        use std::io::Write;
        rw.write_all(&header).unwrap();
        drop(rw);

        let (prefix, size) = read_header_prefix(&path).unwrap();
        assert_eq!(size, 64 * 1024 * 1024);
        assert_eq!(prefix.len(), HEADER_PREFIX_CAP);

        let info = probe_gguf_file(&path, 32 * 1024 * 1024, 4 * 1024 * 1024).unwrap();
        assert_eq!(info.family, "qwen4");
        assert_eq!(info.residency_policy, "ssd_stream_experts");

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_corrupt_magic_and_escaping_symlink() {
        let root = temp_dir("symlink-root");
        let outside = temp_dir("symlink-outside");

        let bad_file = root.join("corrupt.gguf");
        fs::write(&bad_file, b"NOT_A_GGUF_HEADER_AT_ALL_12345678").unwrap();
        assert!(probe_gguf_file(&bad_file, 1 << 30, 0).is_err());

        let valid_bytes = build_synthetic_gguf("qwen3", "outside-model", 4096, 8, 512, 8, 4, 0, 0, 0, 0, 12);
        let outside_model = outside.join("outside.gguf");
        fs::write(&outside_model, valid_bytes).unwrap();

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside_model, root.join("escape.gguf")).unwrap();
        }

        let found = scan_models_dir(&root, 1 << 30, 0).unwrap();
        assert!(found.is_empty(), "escaping symlink and corrupt file must not be returned");

        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(outside);
    }
}
