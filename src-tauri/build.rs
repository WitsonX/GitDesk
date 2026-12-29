fn main() {
    // 平台配置文件由 tauri-build 读取后会自行声明监听；这里显式再声明一次，
    // 避免首次新增该文件时 Cargo 沿用旧 fingerprint 而不重跑构建脚本。
    println!("cargo:rerun-if-changed=tauri.windows.conf.json");
    tauri_build::build()
}
