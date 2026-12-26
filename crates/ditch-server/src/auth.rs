use anyhow::Result;
use ditch_core::{DeviceInfo, PairingCompleteResponse, PairingStartResponse};
use qrcode::{render::svg, render::unicode, QrCode};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    net::UdpSocket,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const PAIRING_TTL_MS: u128 = 300_000;
const MAX_ACTIVE_PAIRINGS: usize = 5;
const PAIR_MAX_FAILS: u32 = 5;
const PAIR_LOCKOUT_MS: u128 = 60_000;
const LAST_SEEN_PERSIST_INTERVAL_MS: u128 = 60_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredDevice {
    id: Uuid,
    name: String,
    token_sha256: String,
    created_at_unix_ms: u128,
    last_seen_unix_ms: u128,
}

#[derive(Clone, Debug)]
struct ActivePairing {
    code: String,
    expires_at_unix_ms: u128,
}

pub struct AuthStore {
    path: PathBuf,
    devices: Vec<StoredDevice>,
    pending_pairs: Vec<ActivePairing>,
    failed_pair_attempts: u32,
    pair_lockout_until_ms: u128,
    last_fail_ms: u128,
    last_seen_persisted_ms: u128,
}

impl AuthStore {
    pub fn open(path: PathBuf) -> Result<Self> {
        let devices = if path.exists() {
            let raw = fs::read_to_string(&path)?;
            match serde_json::from_str(&raw) {
                Ok(parsed) => parsed,
                Err(err) => {
                    let bak = path.with_extension("json.bak");
                    if let Err(copy_err) = fs::copy(&path, &bak) {
                        eprintln!(
                            "ditchd: failed backing up corrupt {} to {}: {copy_err}",
                            path.display(),
                            bak.display()
                        );
                    } else {
                        eprintln!(
                            "ditchd: backed up corrupt {} to {}",
                            path.display(),
                            bak.display()
                        );
                    }
                    anyhow::bail!("corrupt devices store {}: {err}", path.display());
                }
            }
        } else {
            Vec::new()
        };
        Ok(Self {
            path,
            devices,
            pending_pairs: Vec::new(),
            failed_pair_attempts: 0,
            pair_lockout_until_ms: 0,
            last_fail_ms: 0,
            last_seen_persisted_ms: 0,
        })
    }

    pub fn start_pairing(
        &mut self,
        listen_addr: &str,
        public_url_override: Option<&str>,
    ) -> PairingStartResponse {
        let now = now_ms();
        self.pending_pairs.retain(|p| p.expires_at_unix_ms > now);

        let code = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000u32));
        let expires_at_unix_ms = now + PAIRING_TTL_MS;
        self.pending_pairs.push(ActivePairing {
            code: code.clone(),
            expires_at_unix_ms,
        });
        if self.pending_pairs.len() > MAX_ACTIVE_PAIRINGS {
            let drop_count = self.pending_pairs.len() - MAX_ACTIVE_PAIRINGS;
            self.pending_pairs.drain(0..drop_count);
        }

        let suggested_url = public_url_override
            .map(str::trim)
            .map(|s| s.trim_end_matches('/'))
            .filter(|s| !s.is_empty() && (s.starts_with("https://") || s.starts_with("http://")))
            .map(str::to_owned)
            .unwrap_or_else(|| advertised_url(listen_addr));
        let host_name = read_hostname();
        let qr_payload = format!(
            "ditchpair://pair?url={}&code={}&host={}",
            percent_encode(&suggested_url),
            code,
            percent_encode(&host_name),
        );
        let (qr_terminal, qr_svg) = render_qr(&qr_payload);

        PairingStartResponse {
            code,
            expires_at_unix_ms,
            suggested_url,
            host_name,
            qr_payload,
            qr_terminal,
            qr_svg,
        }
    }

    pub fn complete_pairing(
        &mut self,
        code: &str,
        device_name: &str,
    ) -> Result<PairingCompleteResponse> {
        let now = now_ms();
        if now < self.pair_lockout_until_ms {
            let secs = (self.pair_lockout_until_ms - now).div_ceil(1000);
            anyhow::bail!("too many failed pairing attempts; retry in {secs}s");
        }
        if self.last_fail_ms > 0 && now.saturating_sub(self.last_fail_ms) >= PAIR_LOCKOUT_MS {
            self.failed_pair_attempts = 0;
        }
        self.pending_pairs.retain(|p| p.expires_at_unix_ms > now);
        if self.pending_pairs.is_empty() {
            anyhow::bail!("no active pairing code (generate a fresh QR with `ditch pair` or Desktop Settings)");
        }
        let cleaned = code.trim();
        let Some(pos) = self
            .pending_pairs
            .iter()
            .position(|p| constant_time_eq(p.code.as_bytes(), cleaned.as_bytes()))
        else {
            self.failed_pair_attempts = self.failed_pair_attempts.saturating_add(1);
            self.last_fail_ms = now;
            if self.failed_pair_attempts >= PAIR_MAX_FAILS {
                self.pair_lockout_until_ms = now + PAIR_LOCKOUT_MS;
                self.failed_pair_attempts = 0;
                anyhow::bail!("too many failed pairing attempts; locked for 60s");
            }
            anyhow::bail!("invalid or already used pairing code");
        };
        self.failed_pair_attempts = 0;
        self.pair_lockout_until_ms = 0;
        self.pending_pairs.remove(pos);

        let mut raw_token = [0u8; 32];
        rand::thread_rng().fill(&mut raw_token);
        let token = hex::encode(raw_token);
        let now = now_ms();
        let name = if device_name.trim().is_empty() {
            "Paired device".to_owned()
        } else {
            device_name.trim().chars().take(64).collect()
        };
        let device = StoredDevice {
            id: Uuid::new_v4(),
            name: name.clone(),
            token_sha256: sha256_hex(&token),
            created_at_unix_ms: now,
            last_seen_unix_ms: now,
        };
        let id = device.id;
        self.devices.push(device);
        self.persist()?;
        Ok(PairingCompleteResponse {
            device_id: id,
            token,
            device_name: name,
        })
    }

    pub fn verify_token(&mut self, bearer: &str) -> bool {
        let digest = sha256_hex(bearer.trim());
        let now = now_ms();
        let mut matched = false;
        for d in &mut self.devices {
            if constant_time_eq(d.token_sha256.as_bytes(), digest.as_bytes()) {
                d.last_seen_unix_ms = now;
                matched = true;
                break;
            }
        }
        if matched
            && now.saturating_sub(self.last_seen_persisted_ms) >= LAST_SEEN_PERSIST_INTERVAL_MS
        {
            self.last_seen_persisted_ms = now;
            let _ = self.persist();
        }
        matched
    }

    pub fn list_devices(&self) -> Vec<DeviceInfo> {
        self.devices
            .iter()
            .map(|d| DeviceInfo {
                id: d.id,
                name: d.name.clone(),
                created_at_unix_ms: d.created_at_unix_ms,
                last_seen_unix_ms: d.last_seen_unix_ms,
            })
            .collect()
    }

    pub fn revoke(&mut self, id: Uuid) -> Result<bool> {
        let before = self.devices.len();
        self.devices.retain(|d| d.id != id);
        let removed = self.devices.len() != before;
        if removed {
            self.persist()?;
        }
        Ok(removed)
    }

    fn persist(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&self.devices)?;
        let tmp = self.path.with_extension(format!("{}.tmp", Uuid::new_v4()));
        if let Err(err) = fs::write(&tmp, &json) {
            let _ = fs::remove_file(&tmp);
            return Err(err.into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        }
        if let Err(err) = fs::rename(&tmp, &self.path) {
            let _ = fs::remove_file(&tmp);
            return Err(err.into());
        }
        Ok(())
    }
}

fn advertised_url(listen_addr: &str) -> String {
    if let Ok(public_url) = std::env::var("DITCH_PUBLIC_URL") {
        let trimmed = public_url.trim().trim_end_matches('/');
        if !trimmed.is_empty()
            && (trimmed.starts_with("https://") || trimmed.starts_with("http://"))
        {
            return trimmed.to_owned();
        }
    }
    if let Ok(addr) = listen_addr.parse::<std::net::SocketAddr>() {
        let port = addr.port();
        let ip = addr.ip();
        if ip.is_unspecified() || ip.is_loopback() {
            let host = detect_lan_ipv4().unwrap_or_else(|| {
                if ip.is_ipv6() {
                    format!("[{ip}]")
                } else {
                    "127.0.0.1".into()
                }
            });
            return format!("http://{host}:{port}");
        }
        return if ip.is_ipv6() {
            format!("http://[{ip}]:{port}")
        } else {
            format!("http://{ip}:{port}")
        };
    }
    let port = listen_addr.rsplit(':').next().unwrap_or("4190");
    let host = if let Some(rest) = listen_addr.strip_prefix('[') {
        let ipv6 = rest.split(']').next().unwrap_or("::1");
        format!("[{ipv6}]")
    } else if listen_addr.starts_with("localhost:") {
        detect_lan_ipv4().unwrap_or_else(|| "127.0.0.1".into())
    } else {
        listen_addr
            .split(':')
            .next()
            .unwrap_or("127.0.0.1")
            .to_owned()
    };
    format!("http://{host}:{port}")
}

// UDP connect selects the active outbound interface without sending any packet.
fn detect_lan_ipv4() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    if ip.is_loopback() || ip.is_unspecified() {
        None
    } else {
        Some(ip.to_string())
    }
}

fn read_hostname() -> String {
    std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .or_else(|_| fs::read_to_string("/etc/hostname"))
        .map(|s| s.trim().to_owned())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "ditch-host".into())
}

fn render_qr(payload: &str) -> (String, String) {
    let Ok(code) = QrCode::new(payload.as_bytes()) else {
        return (String::new(), String::new());
    };
    let terminal = code
        .render::<unicode::Dense1x2>()
        .dark_color(unicode::Dense1x2::Light)
        .light_color(unicode::Dense1x2::Dark)
        .quiet_zone(true)
        .build();
    let svg_str = code
        .render::<svg::Color>()
        .min_dimensions(220, 220)
        .dark_color(svg::Color("#121212"))
        .light_color(svg::Color("#ffffff"))
        .build();
    (terminal, svg_str)
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn sha256_hex(input: &str) -> String {
    let mut h = Sha256::new();
    h.update(input.as_bytes());
    hex::encode(h.finalize())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_lifecycle_qr_and_revocation() {
        let path = std::env::temp_dir().join(format!("ditch-auth-{}.json", Uuid::new_v4()));
        let mut auth = AuthStore::open(path.clone()).unwrap();
        let first = auth.start_pairing("0.0.0.0:4190", None);
        let second = auth.start_pairing("0.0.0.0:4190", None);
        assert!(first.qr_payload.starts_with("ditchpair://pair?url="));
        assert!(first.qr_svg.contains("<svg"));
        assert!(!first.qr_terminal.is_empty());
        // Generating a newer code must not invalidate an already-displayed QR.
        let paired_first = auth.complete_pairing(&first.code, "Phone1").unwrap();
        assert!(auth.complete_pairing(&first.code, "Replay").is_err());
        let paired_second = auth.complete_pairing(&second.code, "Phone2").unwrap();
        assert!(auth.verify_token(&paired_first.token));
        assert!(auth.verify_token(&paired_second.token));
        assert!(!auth.verify_token("wrong"));
        assert!(auth.revoke(paired_first.device_id).unwrap());
        assert!(!auth.verify_token(&paired_first.token));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn pairing_locks_out_after_repeated_bad_codes() {
        let path = std::env::temp_dir().join(format!("ditch-auth-lock-{}.json", Uuid::new_v4()));
        let mut auth = AuthStore::open(path.clone()).unwrap();
        let pair = auth.start_pairing("127.0.0.1:4190", None);
        for _ in 0..PAIR_MAX_FAILS {
            assert!(auth.complete_pairing("000000", "Bad").is_err());
        }
        let err = auth
            .complete_pairing(&pair.code, "Legit")
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("too many failed"),
            "expected lockout error, got: {err}"
        );
        let _ = fs::remove_file(path);
    }
}
