use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use sysinfo::{Components, System};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TelemetrySnapshot {
    pub captured_at_unix_ms: u128,
    pub cpu_usage_percent: Option<f32>,
    pub cpu_cores: usize,
    pub memory_used_mib: u64,
    pub memory_total_mib: u64,
    pub swap_used_mib: u64,
    pub swap_total_mib: u64,
    pub battery_percent: Option<u8>,
    pub on_ac_power: Option<bool>,
    pub max_temp_celsius: Option<f32>,
    pub inference_endpoint: String,
    pub inference_reachable: bool,
    pub active_model: Option<String>,
}

pub struct TelemetryCollector {
    system: System,
    components: Components,
}

impl Default for TelemetryCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryCollector {
    pub fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_all();
        system.refresh_memory();
        let components = Components::new_with_refreshed_list();
        Self { system, components }
    }

    pub fn snapshot(
        &mut self,
        inference_endpoint: &str,
        inference_reachable: bool,
        active_model: Option<String>,
    ) -> TelemetrySnapshot {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.components.refresh(false);

        let cpus = self.system.cpus();
        let cpu_usage_percent = if cpus.is_empty() {
            None
        } else {
            let sum: f32 = cpus.iter().map(|c| c.cpu_usage()).sum();
            Some(sum / cpus.len() as f32)
        };

        let max_temp_celsius = self
            .components
            .iter()
            .filter_map(|c| c.temperature())
            .filter(|t| *t > 0.0 && *t < 150.0)
            .fold(None::<f32>, |acc, t| Some(acc.map_or(t, |cur| cur.max(t))));

        let (battery_percent, on_ac_power) = read_power_supply();

        TelemetrySnapshot {
            captured_at_unix_ms: crate::session::now_ms(),
            cpu_usage_percent,
            cpu_cores: cpus.len(),
            memory_used_mib: self.system.used_memory() / (1024 * 1024),
            memory_total_mib: self.system.total_memory() / (1024 * 1024),
            swap_used_mib: self.system.used_swap() / (1024 * 1024),
            swap_total_mib: self.system.total_swap() / (1024 * 1024),
            battery_percent,
            on_ac_power,
            max_temp_celsius,
            inference_endpoint: inference_endpoint.to_owned(),
            inference_reachable,
            active_model,
        }
    }
}

// Reads Linux sysfs directly; returns None on platforms/hosts without sensors.
fn read_power_supply() -> (Option<u8>, Option<bool>) {
    let root = Path::new("/sys/class/power_supply");
    let Ok(entries) = fs::read_dir(root) else {
        return (None, None);
    };
    let mut battery = None;
    let mut ac = None;
    for entry in entries.flatten() {
        let dir = entry.path();
        let kind = fs::read_to_string(dir.join("type")).unwrap_or_default();
        match kind.trim() {
            "Battery" if battery.is_none() => {
                if let Ok(cap) = fs::read_to_string(dir.join("capacity")) {
                    battery = cap.trim().parse::<u8>().ok();
                }
            }
            "Mains" if ac.is_none() => {
                if let Ok(online) = fs::read_to_string(dir.join("online")) {
                    ac = match online.trim() {
                        "1" => Some(true),
                        "0" => Some(false),
                        _ => None,
                    };
                }
            }
            _ => {}
        }
    }
    (battery, ac)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collector_reports_nonzero_system_memory() {
        let mut c = TelemetryCollector::new();
        let snap = c.snapshot("http://127.0.0.1:8080/v1", false, None);
        assert!(snap.memory_total_mib > 0);
        assert!(!snap.inference_reachable);
    }
}
