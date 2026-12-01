use std::{
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};

fn cpu_seconds() -> Option<f64> {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let status = unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
    (status == 0).then(|| ts.tv_sec as f64 + ts.tv_nsec as f64 / 1e9)
}

pub struct ProcessCpu {
    previous: Option<f64>,
}

impl ProcessCpu {
    pub fn new() -> Self {
        Self {
            previous: cpu_seconds(),
        }
    }

    pub fn sample(&mut self, elapsed: Duration) -> Option<f64> {
        let now = cpu_seconds();
        let previous = std::mem::replace(&mut self.previous, now);
        let online = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
        cpu_share(now? - previous?, elapsed, online)
    }
}

fn cpu_share(used: f64, elapsed: Duration, online: libc::c_long) -> Option<f64> {
    if online < 1 || elapsed.is_zero() || used < 0.0 {
        return None;
    }
    Some((100.0 * used / (elapsed.as_secs_f64() * online as f64)).clamp(0.0, 100.0))
}

pub fn gpu_load() -> Arc<Mutex<String>> {
    let value = Arc::new(Mutex::new(String::from("—")));
    let target = Arc::downgrade(&value);
    std::thread::spawn(move || {
        while target.strong_count() > 0 {
            let output = Command::new("timeout")
                .args([
                    "2",
                    "nvidia-smi",
                    "--query-gpu=index,utilization.encoder",
                    "--format=csv,noheader,nounits",
                ])
                .output();
            let Ok(out) = output else { break };
            let Some(target) = target.upgrade() else {
                break;
            };
            if !out.status.success() {
                *target.lock().unwrap() = "—".into();
                if out.status.code() == Some(127) {
                    break;
                }
            } else {
                let rows = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter_map(|s| {
                        let (id, n) = s.split_once(',')?;
                        Some(format!(
                            "GPU {}: {}%",
                            id.trim().parse::<u32>().ok()?,
                            n.trim().parse::<u32>().ok()?
                        ))
                    })
                    .collect::<Vec<_>>();
                *target.lock().unwrap() = if rows.is_empty() {
                    "—".into()
                } else {
                    rows.join(", ")
                };
            }
            drop(target);
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_share_uses_whole_machine_capacity() {
        let interval = Duration::from_secs(2);
        assert_eq!(cpu_share(4.0, interval, 8), Some(25.0));
        assert_eq!(cpu_share(16.001, interval, 8), Some(100.0));
        assert_eq!(cpu_share(0.0, interval, 8), Some(0.0));
        assert_eq!(cpu_share(1.0, interval, -1), None);
    }
}
