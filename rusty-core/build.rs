use std::env;
use std::path::Path;
use std::process::Command;

fn lib_exists_in_dir(dir: &str, libname: &str, target: &str) -> bool {
    if dir.is_empty() {
        return false;
    }
    let p = Path::new(dir);
    if !p.exists() {
        return false;
    }
    if target.contains("windows") {
        p.join(format!("{}.lib", libname)).exists()
    } else if target.contains("apple") {
        p.join(format!("lib{}.dylib", libname)).exists()
            || p.join(format!("lib{}.a", libname)).exists()
            || p.join(format!("lib{}.tbd", libname)).exists()
    } else {
        p.join(format!("lib{}.so", libname)).exists()
            || p.join(format!("lib{}.a", libname)).exists()
    }
}

fn try_python_config(bin: &str, target: &str) -> bool {
    let Ok(output) = Command::new(bin).args(["--embed", "--ldflags"]).output() else {
        return false;
    };
    if !output.status.success() {
        return false;
    }

    let flags = String::from_utf8_lossy(&output.stdout);
    let mut dirs = Vec::new();
    let mut libs = Vec::new();
    for flag in flags.split_whitespace() {
        if let Some(lib_path) = flag.strip_prefix("-L") {
            dirs.push(lib_path.to_string());
        } else if let Some(lib) = flag.strip_prefix("-l") {
            libs.push(lib.to_string());
        }
    }

    // Ensure at least one python library actually exists in the reported -L dirs
    let has_py_lib = libs.iter().any(|lib| {
        lib.starts_with("python") && dirs.iter().any(|d| lib_exists_in_dir(d, lib, target))
    });
    if !has_py_lib {
        return false;
    }

    for d in &dirs {
        println!("cargo:rustc-link-search=native={}", d);
    }
    for l in &libs {
        println!("cargo:rustc-link-lib={}", l);
    }
    true
}

fn try_python_sysconfig(py_bin: &str, target: &str) -> bool {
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

    if libname.is_empty() || !lib_exists_in_dir(&libdir, &libname, target) {
        return false;
    }

    println!("cargo:rustc-link-search=native={}", libdir);
    println!("cargo:rustc-link-lib={}", libname);
    true
}

fn main() {
    let mut linked = false;
    let target = env::var("TARGET").unwrap_or_default();

    // 1. Prefer python*-config on Unix hosts when not targeting Windows
    if !target.contains("windows") {
        for cfg_bin in [
            "python3-config",
            "python3.13-config",
            "python3.12-config",
            "python3.11-config",
        ] {
            if try_python_config(cfg_bin, &target) {
                linked = true;
                break;
            }
        }
    }

    // 2. Cross-platform fallback via Python sysconfig (checking actual library existence)
    if !linked {
        let py_exec = env::var("PYTHON_SYS_EXECUTABLE").ok();
        let candidates: Vec<&str> = if target.contains("windows") {
            vec![py_exec.as_deref().unwrap_or(""), "python", "python3"]
        } else {
            vec![
                py_exec.as_deref().unwrap_or(""),
                "python3.13",
                "python3.12",
                "python3.11",
                "python3",
                "python",
            ]
        };

        for bin in candidates {
            if !bin.is_empty() && try_python_sysconfig(bin, &target) {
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
