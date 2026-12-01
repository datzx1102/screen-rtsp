use std::{
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};

pub fn cpu_seconds() -> f64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
    ts.tv_sec as f64 + ts.tv_nsec as f64 / 1e9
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
