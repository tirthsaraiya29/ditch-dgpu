//! Header-only GGUF model catalog scanner and memory residency planner.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom};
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
    #[serde(default = "default_shard_count")]
    pub shard_count: u32,
    #[serde(default)]
    pub shard_paths: Vec<String>,
    #[serde(default)]
    pub shard_incomplete: bool,
    #[serde(default)]
    pub engine_supported: bool,
    #[serde(default)]
    pub unsupported_reason: Option<String>,
}

fn default_shard_count() -> u32 {
    1
}

#[derive(Default)]
struct ParsedHeader {
    architecture: String,
    model_name: String,
    chat_template: String,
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
        Some(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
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
        10 => "Q2_K",
        11 => "Q3_K",
        12 => "Q4_K",
        13 => "Q5_K",
        14 => "Q6_K",
        15 => "Q8_K",
        16 => "IQ2_XXS",
        17 => "IQ2_XS",
        18 => "IQ3_XXS",
        19 => "IQ1_S",
        20 => "IQ4_NL",
        21 => "IQ3_S",
        22 => "IQ2_S",
        23 => "IQ4_XS",
        24 => "I8",
        29 => "IQ1_M",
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
    FirstU32(u32),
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
            if capture && (elem_type == 4 || elem_type == 5) {
                let mut first = 0u32;
                for _ in 0..count {
                    let v = match read_kv_value(r, elem_type, true)? {
                        KvValue::U32(u) => u,
                        KvValue::I32(i) if i > 0 => i as u32,
                        _ => 0,
                    };
                    if first == 0 && v > 0 {
                        first = v;
                    }
                }
                if first > 0 {
                    return Some(KvValue::FirstU32(first));
                }
                return Some(KvValue::Array(count));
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

    let truncated_by_cap =
        file_size_bytes > HEADER_PREFIX_CAP as u64 && data.len() >= HEADER_PREFIX_CAP;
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
                } else if key == "tokenizer.chat_template" {
                    out.chat_template = s;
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
                if key.ends_with(".context_length") {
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
            KvValue::U64(u) => {
                if key == "tokenizer.ggml.vocab_size" || key == "general.vocab_size" {
                    out.vocab_size = u;
                }
            }
            KvValue::Array(count) if key == "tokenizer.ggml.tokens" => {
                out.vocab_size = count;
            }
            KvValue::FirstU32(val) => {
                if key.ends_with(".attention.head_count") {
                    out.head_count = val;
                } else if key.ends_with(".attention.head_count_kv") {
                    out.kv_head_count = val;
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

fn format_quant_summary(header: &ParsedHeader, file_name: &str) -> String {
    if let Some(ft) = header.file_type {
        let label = gguf_file_type_name(ft);
        if label != "UNKNOWN" {
            return label.to_owned();
        }
    }
    if !header.dtype_counts.is_empty() {
        let mut ranked: Vec<(&'static str, u32)> = header
            .dtype_counts
            .iter()
            .filter(|(k, _)| **k != "UNKNOWN")
            .map(|(k, v)| (*k, *v))
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        match ranked.as_slice() {
            [] => {}
            [(only, _)] => return (*only).to_owned(),
            [(first, _), (second, _), ..] => return format!("{first}/{second}"),
        }
    }
    if let Some(inferred) = infer_quant_from_filename(file_name) {
        return inferred.to_owned();
    }
    "unknown".to_owned()
}

fn infer_quant_from_filename(file_name: &str) -> Option<&'static str> {
    let upper = file_name.to_ascii_uppercase();
    const TOKENS: &[(&str, &str)] = &[
        ("UD-IQ4_XS", "UD-IQ4_XS"),
        ("UD-IQ4_NL", "UD-IQ4_NL"),
        ("UD-Q3_K_XL", "UD-Q3_K_XL"),
        ("IQ4_XS", "IQ4_XS"),
        ("IQ4_NL", "IQ4_NL"),
        ("IQ3_XXS", "IQ3_XXS"),
        ("IQ3_XS", "IQ3_XS"),
        ("IQ2_XXS", "IQ2_XXS"),
        ("Q3_K_XL", "Q3_K_XL"),
        ("Q3_K_M", "Q3_K_M"),
        ("Q4_K_M", "Q4_K_M"),
        ("Q4_K_S", "Q4_K_S"),
        ("Q5_K_M", "Q5_K_M"),
        ("Q5_K_S", "Q5_K_S"),
        ("Q6_K", "Q6_K"),
        ("Q8_0", "Q8_0"),
        ("Q4_0", "Q4_0"),
        ("BF16", "BF16"),
        ("F16", "F16"),
        ("F32", "F32"),
    ];
    for (needle, label) in TOKENS {
        if upper.contains(needle) {
            return Some(label);
        }
    }
    if upper.contains("MIX-") {
        return Some("mixed");
    }
    None
}

fn parse_shard_suffix(file_name: &str) -> Option<(String, u32, u32)> {
    let stem = file_name
        .strip_suffix(".gguf")
        .or_else(|| file_name.strip_suffix(".GGUF"))?;
    let bytes = stem.as_bytes();
    // Expect suffix "-DDDDD-of-DDDDD" (15 bytes).
    if bytes.len() <= 15 {
        return None;
    }
    let tail = &stem[stem.len() - 15..];
    if !tail.starts_with('-') || &tail[6..10] != "-of-" {
        return None;
    }
    let idx: u32 = tail[1..6].parse().ok()?;
    let total: u32 = tail[10..15].parse().ok()?;
    if idx == 0 || total < 2 || idx > total {
        return None;
    }
    Some((stem[..stem.len() - 15].to_owned(), idx, total))
}

fn assess_engine_support(
    header: &ParsedHeader,
    quant_summary: &str,
    shard_count: u32,
    shard_incomplete: bool,
) -> (bool, Option<String>) {
    if shard_incomplete {
        return (
            false,
            Some("multi-part GGUF shard set is incomplete".into()),
        );
    }
    if shard_count > 1 {
        return (
            false,
            Some(format!(
                "multi-part ({shard_count} shards) loading not yet supported"
            )),
        );
    }
    if header.ssm_state_size > 0 {
        return (
            false,
            Some(format!(
                "hybrid SSM architecture ('{}') not yet supported by ModelRunner",
                header.architecture
            )),
        );
    }
    if header.head_count == 0 {
        return (
            false,
            Some(format!(
                "non-attention architecture ('{}') not yet supported by ModelRunner",
                header.architecture
            )),
        );
    }
    let qu = quant_summary.to_ascii_uppercase();
    let has_iq_unsupported = |s: &str| {
        s.contains("IQ1") || s.contains("IQ2") || s.contains("IQ3")
    };
    let dtype_unsupported = header
        .dtype_counts
        .keys()
        .find(|k| has_iq_unsupported(k));
    if let Some(dt) = dtype_unsupported {
        return (
            false,
            Some(format!(
                "quantization '{dt}' not yet supported by ModelRunner"
            )),
        );
    }
    if has_iq_unsupported(&qu) || qu == "MIXED" {
        return (
            false,
            Some(format!(
                "quantization '{quant_summary}' not yet supported by ModelRunner"
            )),
        );
    }
    (true, None)
}

fn kv_bytes_per_element(kv_quant: &str) -> u64 {
    match kv_quant.trim().to_ascii_lowercase().as_str() {
        "q8_0" => 1,
        "f16" => 2,
        _ => 4,
    }
}

fn compute_memory_plan(
    h: &ParsedHeader,
    file_size_bytes: u64,
    available_ram_bytes: u64,
    reserve_bytes: u64,
    target_ctx: Option<u32>,
    kv_quant: &str,
) -> (u64, u64, &'static str, bool) {
    let kv_heads = if h.kv_head_count > 0 {
        h.kv_head_count
    } else {
        h.head_count
    };
    let head_dim = h.embedding_dim.checked_div(h.head_count).unwrap_or(0);
    let capped_ctx = match target_ctx {
        Some(limit) if limit > 0 && h.context_length > 0 => h.context_length.min(limit),
        Some(limit) if limit > 0 => limit,
        _ => h.context_length,
    };
    let eff_ctx = if h.sliding_window > 0 && capped_ctx > 0 {
        capped_ctx.min(h.sliding_window)
    } else {
        capped_ctx
    };
    let elem_bytes = kv_bytes_per_element(kv_quant);
    let kv_bytes_estimate = 2u64
        .saturating_mul(h.layer_count as u64)
        .saturating_mul(kv_heads as u64)
        .saturating_mul(head_dim as u64)
        .saturating_mul(eff_ctx as u64)
        .saturating_mul(elem_bytes);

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
    (
        kv_bytes_estimate,
        recurrent_bytes_estimate,
        residency_policy,
        fits_in_ram,
    )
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

fn read_u32_io<R: Read>(r: &mut R) -> Option<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

fn read_i32_io<R: Read>(r: &mut R) -> Option<i32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(i32::from_le_bytes(b))
}

fn read_u64_io<R: Read>(r: &mut R) -> Option<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).ok()?;
    Some(u64::from_le_bytes(b))
}

fn skip_io<R: Read + Seek>(r: &mut R, n: u64) -> bool {
    let Ok(offset) = i64::try_from(n) else {
        return false;
    };
    r.seek(SeekFrom::Current(offset)).is_ok()
}

fn read_string_io<R: Read + Seek>(r: &mut R, capture: bool) -> Option<Option<String>> {
    let len = read_u64_io(r)?;
    if len > MAX_STRING_LEN {
        return None;
    }
    if !capture {
        return skip_io(r, len).then_some(None);
    }
    let len = usize::try_from(len).ok()?;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    Some(Some(String::from_utf8_lossy(&buf).into_owned()))
}

fn read_kv_value_io<R: Read + Seek>(r: &mut R, vtype: u32, capture: bool) -> Option<KvValue> {
    match vtype {
        0 | 1 | 7 => skip_io(r, 1).then_some(KvValue::Skipped),
        2 | 3 => skip_io(r, 2).then_some(KvValue::Skipped),
        4 => read_u32_io(r).map(KvValue::U32),
        5 => read_i32_io(r).map(KvValue::I32),
        6 => skip_io(r, 4).then_some(KvValue::Skipped),
        8 => read_string_io(r, capture).map(|s| s.map_or(KvValue::Skipped, KvValue::Str)),
        9 => {
            let elem_type = read_u32_io(r)?;
            let count = read_u64_io(r)?;
            if count > MAX_ARRAY_LEN {
                return None;
            }
            if matches!(elem_type, 0 | 1 | 7) {
                return skip_io(r, count).then_some(KvValue::Array(count));
            }
            if matches!(elem_type, 2 | 3) {
                return skip_io(r, count.checked_mul(2)?).then_some(KvValue::Array(count));
            }
            if matches!(elem_type, 6) {
                return skip_io(r, count.checked_mul(4)?).then_some(KvValue::Array(count));
            }
            if matches!(elem_type, 10..=12) {
                return skip_io(r, count.checked_mul(8)?).then_some(KvValue::Array(count));
            }
            if capture && (elem_type == 4 || elem_type == 5) {
                let mut first = 0u32;
                for _ in 0..count {
                    let v = match read_kv_value_io(r, elem_type, true)? {
                        KvValue::U32(u) => u,
                        KvValue::I32(i) if i > 0 => i as u32,
                        _ => 0,
                    };
                    if first == 0 && v > 0 {
                        first = v;
                    }
                }
                if first > 0 {
                    return Some(KvValue::FirstU32(first));
                }
                return Some(KvValue::Array(count));
            }
            if !capture && (elem_type == 4 || elem_type == 5) {
                return skip_io(r, count.checked_mul(4)?).then_some(KvValue::Array(count));
            }
            for _ in 0..count {
                read_kv_value_io(r, elem_type, false)?;
            }
            Some(KvValue::Array(count))
        }
        10 => read_u64_io(r).map(KvValue::U64),
        11 | 12 => skip_io(r, 8).then_some(KvValue::Skipped),
        _ => None,
    }
}

fn apply_kv_entry(out: &mut ParsedHeader, key: &str, val: KvValue) {
    match val {
        KvValue::Str(s) => {
            if key == "general.architecture" {
                out.architecture = s;
            } else if key == "general.name" {
                out.model_name = s;
            } else if key == "tokenizer.chat_template" {
                out.chat_template = s;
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
            if key.ends_with(".context_length") {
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
        KvValue::U64(u) => {
            if key == "tokenizer.ggml.vocab_size" || key == "general.vocab_size" {
                out.vocab_size = u;
            }
        }
        KvValue::Array(count) if key == "tokenizer.ggml.tokens" => {
            out.vocab_size = count;
        }
        KvValue::FirstU32(val) => {
            if key.ends_with(".attention.head_count") {
                out.head_count = val;
            } else if key.ends_with(".attention.head_count_kv") {
                out.kv_head_count = val;
            }
        }
        _ => {}
    }
}

fn should_capture_kv(key: &str) -> bool {
    matches!(
        key,
        "general.architecture"
            | "general.name"
            | "general.file_type"
            | "tokenizer.chat_template"
            | "tokenizer.ggml.vocab_size"
            | "general.vocab_size"
    ) || key.ends_with(".context_length")
        || key.ends_with(".block_count")
        || key.ends_with(".embedding_length")
        || key.ends_with(".attention.head_count")
        || key.ends_with(".attention.head_count_kv")
        || key.ends_with(".attention.sliding_window")
        || key.ends_with(".expert_count")
        || key.ends_with(".expert_used_count")
        || key.ends_with(".ssm.conv_kernel")
        || key.ends_with(".ssm.state_size")
        || key.ends_with(".ssm.inner_size")
}

fn parse_gguf_header_streaming(path: &Path) -> Result<ParsedHeader> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut r = BufReader::with_capacity(64 * 1024, file);
    let magic = read_u32_io(&mut r).context("reading GGUF magic")?;
    if magic != GGUF_MAGIC {
        bail!("invalid GGUF magic");
    }
    let version = read_u32_io(&mut r).context("reading GGUF version")?;
    if !(2..=3).contains(&version) {
        bail!("unsupported GGUF version {version}");
    }
    let tensor_count = read_u64_io(&mut r).context("reading GGUF tensor count")?;
    let kv_count = read_u64_io(&mut r).context("reading GGUF kv count")?;
    if tensor_count > MAX_TENSORS || kv_count > MAX_KV_ENTRIES {
        bail!("GGUF header counts exceed safety limits");
    }

    let mut out = ParsedHeader::default();
    for _ in 0..kv_count {
        let Some(Some(key)) = read_string_io(&mut r, true) else {
            bail!("truncated GGUF metadata key");
        };
        let Some(vtype) = read_u32_io(&mut r) else {
            bail!("truncated GGUF metadata value type for key: {key}");
        };
        let capture = should_capture_kv(&key);
        let Some(val) = read_kv_value_io(&mut r, vtype, capture) else {
            bail!("invalid GGUF metadata value for key: {key}");
        };
        apply_kv_entry(&mut out, &key, val);
    }

    for _ in 0..tensor_count {
        let Some(_) = read_string_io(&mut r, false) else {
            break;
        };
        let Some(ndims) = read_u32_io(&mut r) else {
            break;
        };
        if ndims == 0 || ndims > MAX_DIMS {
            break;
        }
        if !skip_io(&mut r, (ndims as u64).saturating_mul(8)) {
            break;
        }
        let Some(raw_type) = read_u32_io(&mut r) else {
            break;
        };
        let Some(_offset) = read_u64_io(&mut r) else {
            break;
        };
        let label = ggml_type_name(raw_type);
        *out.dtype_counts.entry(label).or_insert(0) += 1;
    }

    Ok(out)
}

pub(crate) fn read_chat_template_hint(path: &Path) -> Option<(String, String)> {
    let (prefix, file_size_bytes) = read_header_prefix(path).ok()?;
    let header = parse_gguf_header_prefix(&prefix, file_size_bytes).ok()?;
    if header.dtype_counts.is_empty() && file_size_bytes > HEADER_PREFIX_CAP as u64 {
        if let Ok(full) = parse_gguf_header_streaming(path) {
            return Some((full.architecture, full.chat_template));
        }
    }
    Some((header.architecture, header.chat_template))
}

fn probe_with_relative(
    canonical_path: &Path,
    relative_path: String,
    available_ram_bytes: u64,
    reserve_bytes: u64,
    target_ctx: Option<u32>,
    kv_quant: &str,
) -> Result<DiscoveredModel> {
    let (prefix, file_size_bytes) = read_header_prefix(canonical_path)?;
    let mut header = parse_gguf_header_prefix(&prefix, file_size_bytes)?;
    if header.dtype_counts.is_empty() && file_size_bytes > HEADER_PREFIX_CAP as u64 {
        if let Ok(full) = parse_gguf_header_streaming(canonical_path) {
            header = full;
        }
    }
    let file_name = canonical_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let shard_info = parse_shard_suffix(&file_name);
    let shard_count = shard_info.as_ref().map(|(_, _, t)| *t).unwrap_or(1);
    let clean_stem = shard_info
        .as_ref()
        .map(|(s, _, _)| s.clone())
        .unwrap_or_else(|| {
            canonical_path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| file_name.clone())
        });
    let name = if header.model_name.trim().is_empty() {
        clean_stem
    } else {
        header.model_name.trim().to_owned()
    };
    let family = classify_family(&header.architecture, &header.model_name, &file_name).to_owned();
    let quant_summary = format_quant_summary(&header, &file_name);
    let (kv_bytes_estimate, recurrent_bytes_estimate, residency_policy, fits_in_ram) =
        compute_memory_plan(
            &header,
            file_size_bytes,
            available_ram_bytes,
            reserve_bytes,
            target_ctx,
            kv_quant,
        );
    let (engine_supported, unsupported_reason) =
        assess_engine_support(&header, &quant_summary, shard_count, false);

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
        shard_count,
        shard_paths: vec![canonical_path.display().to_string()],
        shard_incomplete: false,
        engine_supported,
        unsupported_reason,
    })
}

pub fn probe_gguf_file(
    path: &Path,
    available_ram_bytes: u64,
    reserve_bytes: u64,
) -> Result<DiscoveredModel> {
    let canonical =
        fs::canonicalize(path).with_context(|| format!("resolving {}", path.display()))?;
    if !canonical.is_file() {
        bail!("model path is not a file: {}", canonical.display());
    }
    let rel = canonical
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| canonical.display().to_string());
    probe_with_relative(
        &canonical,
        rel,
        available_ram_bytes,
        reserve_bytes,
        None,
        "f16",
    )
}

pub fn scan_models_dir(
    dir: &Path,
    available_ram_bytes: u64,
    reserve_bytes: u64,
) -> Result<Vec<DiscoveredModel>> {
    scan_models_dir_with_opts(dir, available_ram_bytes, reserve_bytes, None, "f16")
}

pub fn scan_models_dir_with_opts(
    dir: &Path,
    available_ram_bytes: u64,
    reserve_bytes: u64,
    target_ctx: Option<u32>,
    kv_quant: &str,
) -> Result<Vec<DiscoveredModel>> {
    let canonical_root =
        fs::canonicalize(dir).with_context(|| format!("resolving models dir {}", dir.display()))?;
    if !canonical_root.is_dir() {
        bail!(
            "models path is not a directory: {}",
            canonical_root.display()
        );
    }

    let mut seen_canonical = HashSet::new();
    let mut raw = Vec::new();
    walk_models(
        &canonical_root,
        &canonical_root,
        0,
        available_ram_bytes,
        reserve_bytes,
        target_ctx,
        kv_quant,
        &mut seen_canonical,
        &mut raw,
    );

    // Group multi-part shards into a single logical entry using the first shard.
    let mut shard_groups: BTreeMap<String, Vec<(u32, u32, DiscoveredModel)>> = BTreeMap::new();
    let mut out = Vec::new();
    for m in raw {
        let fname = Path::new(&m.relative_path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Some((stem, idx, total)) = parse_shard_suffix(&fname) {
            let parent = Path::new(&m.relative_path)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let key = format!("{parent}/{stem}|{total}");
            shard_groups.entry(key).or_default().push((idx, total, m));
        } else {
            out.push(m);
        }
    }

    for (_, mut parts) in shard_groups {
        parts.sort_by_key(|(idx, _, _)| *idx);
        let total = parts[0].1;
        let present = parts.len() as u32;
        let total_size: u64 = parts
            .iter()
            .fold(0u64, |acc, (_, _, m)| acc.saturating_add(m.file_size_bytes));
        let shard_paths: Vec<String> = parts.iter().map(|(_, _, m)| m.path.clone()).collect();
        let (_, _, mut primary) = parts.remove(0);
        primary.file_size_bytes = total_size;
        primary.shard_count = total;
        primary.shard_paths = shard_paths;
        primary.shard_incomplete = present < total;
        if primary.shard_incomplete {
            primary.engine_supported = false;
            primary.unsupported_reason = Some(format!(
                "multi-part GGUF incomplete ({present}/{total} shards present)"
            ));
        }
        // Recompute fit with combined shard size.
        let usable = available_ram_bytes.saturating_sub(reserve_bytes);
        let total_full = primary
            .file_size_bytes
            .saturating_add(primary.kv_bytes_estimate)
            .saturating_add(primary.recurrent_bytes_estimate);
        primary.fits_in_ram = total_full <= usable;
        primary.residency_policy = if primary.fits_in_ram {
            "full_ram".to_owned()
        } else if primary.expert_count > 0 && primary.file_size_bytes > usable {
            "ssd_stream_experts".to_owned()
        } else {
            "hybrid_kv_budget".to_owned()
        };
        out.push(primary);
    }

    // Disambiguate colliding internal GGUF names using the filename stem.
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for m in &out {
        *name_counts.entry(m.name.clone()).or_insert(0) += 1;
    }
    for m in &mut out {
        if name_counts.get(&m.name).copied().unwrap_or(0) > 1 {
            let fname = Path::new(&m.relative_path)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let stem = parse_shard_suffix(&fname)
                .map(|(s, _, _)| s)
                .unwrap_or_else(|| {
                    fname
                        .strip_suffix(".gguf")
                        .or_else(|| fname.strip_suffix(".GGUF"))
                        .unwrap_or(&fname)
                        .to_owned()
                });
            if !stem.is_empty() && stem != m.name {
                m.name = stem;
            }
        }
    }

    out.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn walk_models(
    root: &Path,
    current: &Path,
    depth: usize,
    available_ram_bytes: u64,
    reserve_bytes: u64,
    target_ctx: Option<u32>,
    kv_quant: &str,
    seen_canonical: &mut HashSet<PathBuf>,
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
                    target_ctx,
                    kv_quant,
                    seen_canonical,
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
        if !seen_canonical.insert(canonical.clone()) {
            continue;
        }
        let rel = canonical
            .strip_prefix(root)
            .unwrap_or(&canonical)
            .to_string_lossy()
            .replace('\\', "/");
        if let Ok(model) = probe_with_relative(
            &canonical,
            rel,
            available_ram_bytes,
            reserve_bytes,
            target_ctx,
            kv_quant,
        ) {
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

    #[allow(clippy::too_many_arguments)]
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
        push_kv_u32(
            &mut buf,
            &format!("{arch}.attention.head_count_kv"),
            kv_heads,
        );
        if experts > 0 {
            push_kv_u32(&mut buf, &format!("{arch}.expert_count"), experts);
            push_kv_u32(&mut buf, &format!("{arch}.expert_used_count"), experts_used);
        }
        if sliding_window > 0 {
            push_kv_u32(
                &mut buf,
                &format!("{arch}.attention.sliding_window"),
                sliding_window,
            );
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
            (
                "qwen3.8-27b.gguf",
                "qwen3",
                "qwen3.8-27b",
                32768,
                64,
                5120,
                40,
                8,
                0,
                0,
                0,
                0,
                12u32,
                "qwen3",
                "Q4_K",
            ),
            (
                "qwen4-35b.gguf",
                "qwen4_moe",
                "qwen4-35b",
                32768,
                40,
                2048,
                16,
                4,
                256,
                8,
                0,
                0,
                12u32,
                "qwen4",
                "Q4_K",
            ),
            (
                "gemma4.gguf",
                "gemma4",
                "gemma4-9b",
                8192,
                32,
                3584,
                16,
                8,
                0,
                0,
                1024,
                0,
                8u32,
                "gemma4",
                "Q8_0",
            ),
            (
                "mamba2.gguf",
                "mamba2",
                "mamba2-7b",
                16384,
                48,
                4096,
                1,
                1,
                0,
                0,
                0,
                128,
                1u32,
                "mamba",
                "F16",
            ),
            (
                "ornith.gguf",
                "ornith",
                "ornith-mini",
                4096,
                24,
                2048,
                16,
                4,
                0,
                0,
                0,
                0,
                12u32,
                "ornith",
                "Q4_K",
            ),
            (
                "inkling2-mini.gguf",
                "inkling2",
                "inkling2-mini",
                4096,
                16,
                1024,
                8,
                4,
                0,
                0,
                0,
                0,
                14u32,
                "inkling2",
                "Q6_K",
            ),
            (
                "mellum.gguf",
                "mellum",
                "mellum-4b",
                8192,
                32,
                3072,
                24,
                6,
                0,
                0,
                0,
                0,
                12u32,
                "mellum",
                "Q4_K",
            ),
            (
                "dory2.gguf",
                "nemotron_dory",
                "dory2-12b",
                16384,
                36,
                4096,
                32,
                8,
                0,
                0,
                0,
                0,
                12u32,
                "dory2",
                "Q4_K",
            ),
        ];

        for (
            file,
            arch,
            name,
            ctx,
            layers,
            dim,
            heads,
            kv_heads,
            exp,
            exp_used,
            sw,
            ssm,
            dtype,
            _,
            _,
        ) in cases
        {
            let bytes = build_synthetic_gguf(
                arch, name, ctx, layers, dim, heads, kv_heads, exp, exp_used, sw, ssm, dtype,
            );
            fs::write(dir.join(file), bytes).unwrap();
        }

        let found = scan_models_dir(&dir, 64 * 1024 * 1024 * 1024, 512 * 1024 * 1024).unwrap();
        assert_eq!(found.len(), cases.len());

        for (_, _, name, _, _, _, _, _, _, _, _, ssm, _, expected_family, expected_quant) in cases {
            let m = found
                .iter()
                .find(|m| m.name == name)
                .expect("model missing");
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
        let header = build_synthetic_gguf(
            "qwen4",
            "qwen4-sparse",
            8192,
            16,
            1024,
            8,
            4,
            64,
            4,
            0,
            0,
            12,
        );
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

        let valid_bytes =
            build_synthetic_gguf("qwen3", "outside-model", 4096, 8, 512, 8, 4, 0, 0, 0, 0, 12);
        let outside_model = outside.join("outside.gguf");
        fs::write(&outside_model, valid_bytes).unwrap();

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside_model, root.join("escape.gguf")).unwrap();
        }

        let found = scan_models_dir(&root, 1 << 30, 0).unwrap();
        assert!(
            found.is_empty(),
            "escaping symlink and corrupt file must not be returned"
        );

        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(outside);
    }

    #[test]
    fn infers_quant_and_parses_shard_suffix() {
        assert_eq!(
            infer_quant_from_filename("Cyber-Tiel-UD-IQ4_XS.gguf"),
            Some("UD-IQ4_XS")
        );
        assert_eq!(
            infer_quant_from_filename("North-UD-IQ4_NL.gguf"),
            Some("UD-IQ4_NL")
        );
        assert_eq!(
            infer_quant_from_filename("Qwen4-IQ3_XXS-00001-of-00002.gguf"),
            Some("IQ3_XXS")
        );
        assert_eq!(
            infer_quant_from_filename("Inkling-Mix-12G.gguf"),
            Some("mixed")
        );
        assert_eq!(
            parse_shard_suffix("Qwen4-35B-A3B-UD-Q3_K_XL-00001-of-00002.gguf"),
            Some(("Qwen4-35B-A3B-UD-Q3_K_XL".into(), 1, 2))
        );
        assert_eq!(parse_shard_suffix("single-model.gguf"), None);
    }

    #[test]
    fn deduplicates_symlinks_and_groups_shards() {
        let root = std::env::temp_dir().join(format!("ditch-shards-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let s1 = build_synthetic_gguf("llama", "ShardModel", 8192, 4, 256, 8, 8, 0, 0, 0, 0, 12);
        let s2 = build_synthetic_gguf("llama", "ShardModel", 8192, 4, 256, 8, 8, 0, 0, 0, 0, 12);
        let p1 = root.join("Demo-00001-of-00002.gguf");
        let p2 = root.join("Demo-00002-of-00002.gguf");
        fs::write(&p1, &s1).unwrap();
        fs::write(&p2, &s2).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&p2, root.join("Alias-00002-of-00002.gguf")).unwrap();

        let found = scan_models_dir_with_opts(&root, 1 << 32, 0, Some(2048), "q8_0").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].shard_count, 2);
        assert!(!found[0].shard_incomplete);
        assert_eq!(found[0].file_size_bytes, (s1.len() + s2.len()) as u64);
        assert!(!found[0].engine_supported);
        let _ = fs::remove_dir_all(&root);
    }
}
