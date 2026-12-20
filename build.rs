//! 把 `assets/lexicode.ico` 编译进 Windows 可执行文件（仅 MSVC 工具链）。
//!
//! 找不到 `rc.exe`（Windows SDK）或不是 Windows MSVC 目标时只打印 warning 并跳过，
//! 不影响构建；窗口图标与桌面快捷方式图标仍由 `assets/lexicode.ico` 提供。

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/lexicode.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        println!("cargo:warning=exe 图标资源仅支持 MSVC 工具链，已跳过");
        return;
    }
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ico = manifest_dir.join("assets").join("lexicode.ico");
    if !ico.is_file() {
        println!("cargo:warning=未找到 assets/lexicode.ico，跳过 exe 图标资源");
        return;
    }
    let Some(rc) = find_rc() else {
        println!("cargo:warning=未找到 Windows SDK 的 rc.exe，跳过 exe 图标资源");
        return;
    };
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let rc_file = out_dir.join("lexicode.rc");
    let res_file = out_dir.join("lexicode.res");
    let ico_for_rc = ico.to_string_lossy().replace('\\', "\\\\");
    let pkg_version = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let mut version_parts: Vec<u32> = pkg_version
        .split('.')
        .filter_map(|part| part.parse().ok())
        .collect();
    while version_parts.len() < 4 {
        version_parts.push(0);
    }
    let numeric_version = format!(
        "{},{},{},{}",
        version_parts[0], version_parts[1], version_parts[2], version_parts[3]
    );
    let rc_text = format!(
        "1 ICON \"{ico_for_rc}\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {numeric_version}\n\
         PRODUCTVERSION {numeric_version}\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         BEGIN\n\
           BLOCK \"StringFileInfo\"\n\
           BEGIN\n\
             BLOCK \"080404b0\"\n\
             BEGIN\n\
               VALUE \"FileDescription\", \"LexiCode - AI programming dictionary\"\n\
               VALUE \"ProductName\", \"LexiCode\"\n\
               VALUE \"OriginalFilename\", \"lexicode.exe\"\n\
               VALUE \"FileVersion\", \"{pkg_version}\"\n\
               VALUE \"ProductVersion\", \"{pkg_version}\"\n\
             END\n\
           END\n\
           BLOCK \"VarFileInfo\"\n\
           BEGIN\n\
             VALUE \"Translation\", 0x804, 1200\n\
           END\n\
         END\n"
    );
    if let Err(e) = std::fs::write(&rc_file, rc_text) {
        println!("cargo:warning=无法写入 rc 文件：{e}");
        return;
    }
    match Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status()
    {
        Ok(status) if status.success() => {
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
        Ok(status) => println!("cargo:warning=rc.exe 失败（{status}），跳过 exe 图标资源"),
        Err(e) => println!("cargo:warning=无法运行 rc.exe：{e}"),
    }
}

fn find_rc() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(kits)
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    versions.sort();
    for version in versions.iter().rev() {
        let candidate = version.join("x64").join("rc.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
