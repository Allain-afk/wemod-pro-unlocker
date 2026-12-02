use std::process::Command;
use std::{thread, time::Duration};

const TARGET_PROCESSES: &[&str] = &[
    "Wand.exe",
    "WeMod.exe",
    "WandAuxiliaryService.exe",
    "WeModAuxiliaryService.exe",
    "GameLauncher.exe",
];

/// Kill every WeMod/Wand related process and wait until they are actually
/// gone (and Windows has released their file handles) before returning.
pub fn kill_wemod_processes() {
    for _attempt in 0..10 {
        let mut any_running = false;

        for name in TARGET_PROCESSES {
            if is_running(name) {
                any_running = true;
                let _ = Command::new("taskkill")
                    .args(["/F", "/T", "/IM", name])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
        }

        if !any_running {
            break;
        }

        thread::sleep(Duration::from_millis(500));
    }

    // Give Windows a moment to fully release file handles after termination,
    // otherwise repacking can fail with EBUSY on loaded DLLs/EXEs.
    thread::sleep(Duration::from_millis(500));
}

fn is_running(name: &str) -> bool {
    let output = Command::new("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {}", name), "/NH"])
        .output();

    let output = match output {
        Ok(o) => o,
        Err(_) => return false,
    };

    // Success is indicated by the image name being present in the listing
    // ("INFO: No tasks ..." / localized equivalents do not contain it).
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{}{}", stdout, stderr).to_lowercase();

    combined.contains(&name.to_lowercase())
}
