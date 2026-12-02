use colored::Colorize;
use simpleargs::SimpleArgs;
use std::{
    collections::HashMap, env, fs, path::PathBuf, process::exit, thread, time::Duration,
};

const ASAR_ATTEMPTS: u32 = 5;

fn run_asar_with_retry(dir: PathBuf, args: Vec<String>, step_name: &str) -> bool {
    for attempt in 1..=ASAR_ATTEMPTS {
        // WeMod/Wand can respawn (autostart/watchdog/game launcher) and grab
        // the DLLs we are about to overwrite; kill them before every attempt.
        processes::kill_wemod_processes();

        if asar::run(dir.clone(), args.clone()) {
            return true;
        }

        if attempt < ASAR_ATTEMPTS {
            println!(
                "{} failed (files may still be locked by another process); retrying... ({}/{})",
                step_name, attempt, ASAR_ATTEMPTS
            );
            thread::sleep(Duration::from_millis(1000));
        }
    }

    false
}

use crate::patches::patch_index_js;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

mod asar;
mod files;
mod folders;
mod fuse;
mod patches;
mod processes;
mod updates;
mod versions;

fn patch(extracted_resource_dir: PathBuf, opts: &HashMap<String, String>) -> std::io::Result<()> {
    println!("Enabling pro...");

    patches::patch_pro_mode(extracted_resource_dir.clone(), &opts);

    println!("Done.");

    if opts.contains_key("creator") {
        println!("Enabling creator mode...");
        patches::patch_creator_mode(extracted_resource_dir.clone());
        println!("Done.");
    }

    println!("Patching vendor bundle...");

    patches::patch_vendor_bundle(extracted_resource_dir.clone());

    println!("Done.");

    println!("Patching index.js...");

    patch_index_js(extracted_resource_dir.clone());

    println!("Done.");

    Ok(())
}


pub fn err(msg: String) {
    println!("{}", msg.red());
    exit(1);
}

fn main() -> std::io::Result<()> {
    if env::consts::OS != "windows" {
        err(format!("Your OS ({}) is not supported.", env::consts::OS))
    }

    let (_cmds, flags, opts) = SimpleArgs::new(env::args().collect()).parse();

    if flags.contains(&"v".to_string()) {
        println!("{}", VERSION);
        exit(0);
    }

    println!("WeMod Pro Unlocker v{}", VERSION);

    updates::check(&flags);

    let wemod_folder = if opts.contains_key("wemod-dir") {
        PathBuf::from(opts.get("wemod-dir").unwrap())
    } else {
        folders::get_wemod_folder()
    };

    if !wemod_folder.exists() {
        err(
            "WeMod is not installed/not found (specify custom install location with --wemod-dir)."
                .to_string(),
        );
    }

    let wemod_version_folder = if opts.contains_key("wemod-version") {
        let folder = wemod_folder.join(PathBuf::from(
            "app-".to_string()
                + PathBuf::from(opts.get("wemod-version").unwrap())
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap(),
        ));

        if !folder.exists() {
            err("WeMod version specified does not exist.".to_string())
        }

        wemod_folder.join(folder)
    } else {
        folders::get_latest_app_dir(wemod_folder).expect(
            "failed to find latest WeMod version. you can manually specify it with --wemod-version",
        )
    };

    let resource_dir = wemod_version_folder.join("resources");
    let wemod_version_folder_for_fuse = wemod_version_folder.clone();

    println!(
        "Attempting to patch WeMod v{}...",
        versions::get_version_from_path(wemod_version_folder)
    );

    println!("Stopping running WeMod/Wand processes...");
    processes::kill_wemod_processes();
    println!("Done.");

    println!("Extracting resources...");

    let unpacked_dir = resource_dir.join("app.asar.unpacked");
    let unpacked_old = resource_dir.join("app.asar.unpacked.old");

    if resource_dir.join("app.asar.old").exists() {
        fs::copy(
            resource_dir.join("app.asar.old"),
            resource_dir.join("app.asar"),
        )?;
        if unpacked_old.exists() {
            let _ = fs::remove_dir_all(&unpacked_dir);
            let _ = files::copy_dir_all(&unpacked_old, &unpacked_dir);
        }
    } else {
        fs::copy(
            resource_dir.join("app.asar"),
            resource_dir.join("app.asar.old"),
        )?;
        if unpacked_dir.exists() && !unpacked_old.exists() {
            let _ = files::copy_dir_all(&unpacked_dir, &unpacked_old);
        }
    }

    if !run_asar_with_retry(
        resource_dir.clone(),
        vec![
            "extract".to_string(),
            "app.asar".to_string(),
            "app".to_string(),
        ],
        "Extracting resources",
    ) {
        err("failed to extract resources: app.asar is locked by another process."
            .to_string());
    }

    println!("Done.");

    let extracted_resource_dir = resource_dir.join("app");

    // Copy original unpacked files into the extracted `app` directory so that
    // when `asar pack ... --unpack-dir static/unpacked` runs, the unpacked binaries
    // (such as WeModAuxiliaryService.exe and TrainerLib) exist in app/static/unpacked
    // and are repacked properly into app.asar.unpacked instead of being wiped out!
    if unpacked_dir.exists() {
        let _ = files::copy_dir_all(&unpacked_dir, &extracted_resource_dir);
    } else if unpacked_old.exists() {
        let _ = files::copy_dir_all(&unpacked_old, &extracted_resource_dir);
    } else {
        println!(
            "{}",
            "Notice: app.asar.unpacked not found. If game mod loading fails, reinstall WeMod from wand.com/wemod.com to restore auxiliary service binaries."
                .yellow()
        );
    }

    patch(extracted_resource_dir.clone(), &opts)?;

    println!("Repacking resources...");

    // Games injected with WeMod's trainer DLLs (e.g. Dying Light) keep files
    // inside app.asar.unpacked locked, so packing cannot overwrite them in place.
    // Renaming a directory works even while its contents are held open, so move
    // the current app.asar.unpacked aside and let `asar pack` recreate a fresh
    // one instead; delete the stale copy afterwards (best effort).
    let mut stale_unpack = resource_dir.join("app.asar.unpacked.locked");
    if stale_unpack.exists() {
        let _ = fs::remove_dir_all(&stale_unpack);
    }
    for n in 1..=9u32 {
        if !stale_unpack.exists() {
            break;
        }
        stale_unpack = resource_dir.join(format!("app.asar.unpacked.locked-{}", n));
    }

    let mut moved_aside = false;
    if unpacked_dir.exists() {
        match fs::rename(&unpacked_dir, &stale_unpack) {
            Ok(_) => moved_aside = true,
            Err(err) => println!(
                "could not set aside app.asar.unpacked ({}); packing in place.",
                err
            ),
        }
    }

    if !run_asar_with_retry(
        resource_dir.clone(),
        vec![
            "pack".to_string(),
            "app".to_string(),
            "app.asar".to_string(),
            "--unpack-dir".to_string(),
            "static/unpacked".to_string(),
        ],
        "Repacking resources",
    ) {
        // Restore the original layout before bailing out.
        let _ = fs::remove_dir_all(&unpacked_dir);
        if moved_aside && stale_unpack.exists() {
            let _ = fs::rename(&stale_unpack, &unpacked_dir);
        }
        err("failed to repack resources: WeMod/Wand files are still locked by another process. Close all WeMod/Wand windows and any games using WeMod mods, then run this tool again."
            .to_string());
    }

    println!("Done.");

    if moved_aside && stale_unpack.exists() {
        if fs::remove_dir_all(&stale_unpack).is_err() {
            println!(
                "{}",
                format!(
                    "Notice: '{}' is kept because its files are still in use (e.g. by a running game like Dying Light). Close the game and delete that folder, or simply run this tool again.",
                    stale_unpack.display()
                )
                .yellow()
            );
        }
    }

    println!("Done.");

    // Give Windows a moment to release handles before patching the binaries.
    processes::kill_wemod_processes();

    // Preserve any original unpacked files if missing after pack
    if unpacked_old.exists() && unpacked_dir.exists() {
        let _ = files::copy_dir_all(&unpacked_old, &unpacked_dir);
    }

    println!("Updating embedded asar integrity hash...");
    fuse::update_embedded_asar_hash(&wemod_version_folder_for_fuse, &resource_dir.join("app.asar"));
    println!("Done.");

    println!("Patching auxiliary service integrity checks...");
    fuse::patch_auxiliary_service(&resource_dir);
    println!("Done.");

    println!("Disabling asar integrity check...");
    fuse::disable_asar_integrity(wemod_version_folder_for_fuse);
    println!("Done.");

    println!("Cleaning up...");

    fs::remove_dir_all(extracted_resource_dir).expect("failed to remove extracted resources.");

    println!("Done.");

    Ok(())
}
