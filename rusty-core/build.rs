use std::env;
use std::process::Command;

fn try_python_sysconfig(py_bin: &str) -> bool {
    let script = r#"
import os, sys, sysconfig
if os.name == 'nt':
    libdir = os.path.join(sys.base_prefix, 'libs')
    libname = f'python{sys.version_info.major}{sys.version_info.minor}'
else:
    libdir = sysconfig.get_config_var('LIBDIR') or ''
    ver = sysconfig.get_config_var('LDVERSION') or sysconfig.get_config_var('VERSION') or f'{sys.version_info.major}.{sys.version_info.minor}'
    libname = f'python{ver}'
print(f'LIBDIR={libdir}')
print(f'LIBNAME={libname}')
"#;

    let Ok(output) = Command::new(py_bin).args(["-c", script]).output() else {
        return false;
    };
    if !output.status.success() {
        return false;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut libdir = String::new();
    let mut libname = String::new();
    for line in stdout.lines() {
        if let Some(val) = line.strip_prefix("LIBDIR=") {
            libdir = val.trim().to_string();
        } else if let Some(val) = line.strip_prefix("LIBNAME=") {
            libname = val.trim().to_string();
        }
    }

    if libname.is_empty() {
        return false;
    }

    if !libdir.is_empty() {
        println!("cargo:rustc-link-search=native={}", libdir);
    }
    println!("cargo:rustc-link-lib={}", libname);
    true
}

fn main() {
    let mut linked = false;
    let target = env::var("TARGET").unwrap_or_default();

    // 1. Prefer python3-config on Unix hosts when not targeting Windows
    if !target.contains("windows") {
        if let Ok(output) = Command::new("python3-config").args(["--embed", "--ldflags"]).output() {
            if output.status.success() {
                let flags = String::from_utf8_lossy(&output.stdout);
                for flag in flags.split_whitespace() {
                    if let Some(lib_path) = flag.strip_prefix("-L") {
                        println!("cargo:rustc-link-search=native={}", lib_path);
                    } else if let Some(lib) = flag.strip_prefix("-l") {
                        println!("cargo:rustc-link-lib={}", lib);
                        linked = true;
                    }
                }
            }
        }
    }

    // 2. Cross-platform fallback via python3 / python sysconfig
    if !linked {
        let py_exec = env::var("PYTHON_SYS_EXECUTABLE").ok();
        let candidates = [
            py_exec.as_deref().unwrap_or(""),
            "python3",
            "python",
        ];
        for bin in candidates {
            if !bin.is_empty() && try_python_sysconfig(bin) {
                linked = true;
                break;
            }
        }
    }

    // 3. Final Linux fallback
    if !linked && target.contains("linux") {
        println!("cargo:rustc-link-search=native=/usr/lib/x86_64-linux-gnu");
        println!("cargo:rustc-link-search=native=/usr/lib/python3.13/config-3.13-x86_64-linux-gnu");
        println!("cargo:rustc-link-lib=python3.13");
    }

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=PYTHON_SYS_EXECUTABLE");
}
