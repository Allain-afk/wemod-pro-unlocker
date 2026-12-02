use std::{path::PathBuf, process::Command};

use crate::files::extract_temp_file;

pub fn run(dir: PathBuf, args: Vec<String>) -> Result<(), String> {
    let action = args.first().cloned().unwrap_or_default();

    let asar = extract_temp_file("asar.exe", include_bytes!("../bin/asar.exe"))
        .map_err(|err| format!("failed to extract asar: {}", err))?;

    let status = Command::new(&asar)
        .current_dir(&dir)
        .args(&args)
        .status()
        .map_err(|err| {
            format!(
                "failed to run asar {} ({}): {}",
                action,
                asar.display(),
                err
            )
        })?;

    if !status.success() {
        let code = status
            .code()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "unknown".to_string());
        return Err(format!(
            "asar {} failed with exit code {} in {}. Make sure Wand/WeMod is closed and the files are not in use, then try again.",
            action,
            code,
            dir.display()
        ));
    }

    Ok(())
}
