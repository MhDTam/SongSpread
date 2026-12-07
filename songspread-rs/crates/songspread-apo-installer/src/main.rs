mod acl;
mod policy;
mod registry;

use std::env;
use std::path::PathBuf;

use registry::{
    attach_to_capture_device, detach_from_capture_device, install_and_register_com,
    query_device_status, uninstall_all, ApoStage,
};

fn print_usage() {
    eprintln!("SongSpread APO Installer v2.0");
    eprintln!("Commands:");
    eprintln!("  install-and-attach --dll <path> --device-id <id> [--stage efx|mfx|sfx]");
    eprintln!("  detach --device-id <id>");
    eprintln!("  status --device-id <id>");
    eprintln!("  uninstall");
}

fn find_arg(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
}

fn default_dll_sibling() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("songspread_apo.dll")))
        .unwrap_or_else(|| PathBuf::from("songspread_apo.dll"))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        std::process::exit(1);
    }

    match args[1].as_str() {
        "install-and-attach" => {
            let dll_path = find_arg(&args, "--dll")
                .map(PathBuf::from)
                .unwrap_or_else(default_dll_sibling);
            let device_id = match find_arg(&args, "--device-id") {
                Some(id) => id,
                None => {
                    eprintln!("Missing --device-id");
                    std::process::exit(2);
                }
            };
            let stage = find_arg(&args, "--stage")
                .map(|s| ApoStage::from_str(&s))
                .unwrap_or(ApoStage::Auto);

            let outcome = match install_and_register_com(&dll_path) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("COM/DLL install failed: {e}");
                    std::process::exit(3);
                }
            };
            if let Err(e) = attach_to_capture_device(
                &device_id,
                stage,
                outcome.needs_audiosrv_restart,
                outcome.dll_updated,
            ) {
                eprintln!("Attach failed: {e}");
                std::process::exit(4);
            }
            let status = query_device_status(&device_id);
            println!("{}", serde_json::to_string_pretty(&status).unwrap());
        }
        "detach" => {
            let device_id = match find_arg(&args, "--device-id") {
                Some(id) => id,
                None => {
                    eprintln!("Missing --device-id");
                    std::process::exit(2);
                }
            };
            if let Err(e) = detach_from_capture_device(&device_id) {
                eprintln!("Detach failed: {e}");
                std::process::exit(4);
            }
            let status = query_device_status(&device_id);
            println!("{}", serde_json::to_string_pretty(&status).unwrap());
        }
        "status" => {
            let device_id = find_arg(&args, "--device-id").unwrap_or_default();
            let status = query_device_status(&device_id);
            println!("{}", serde_json::to_string_pretty(&status).unwrap());
        }
        "uninstall" => {
            if let Err(e) = uninstall_all() {
                eprintln!("Uninstall failed: {e}");
                std::process::exit(5);
            }
            println!("{{\"uninstalled\": true}}");
        }
        "restart-audio" => {
            registry::restart_audio_engine();
            println!("{{\"restarted\": true}}");
        }
        "probe-policy" => {
            let device_id = find_arg(&args, "--device-id").unwrap_or_default();
            match policy::probe_disable_sysfx(&device_id) {
                Ok(val) => println!("{{\"disable_sysfx\": {val}}}"),
                Err(e) => {
                    eprintln!("probe-policy failed: {e}");
                    std::process::exit(6);
                }
            }
        }
        _ => {
            print_usage();
            std::process::exit(1);
        }
    }
}
