//! Locate runtime data beside a portable executable or in the source tree.
use std::path::{Path, PathBuf};

fn is_root(path: &Path) -> bool {
    path.join("maps/three_player.json").is_file()
        && path
            .join("assets/source/asyncti4/src/main/resources")
            .is_dir()
}

pub fn project_root() -> PathBuf {
    if let Some(path) = std::env::var_os("TI4_ROOT") {
        return PathBuf::from(path);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if is_root(parent) {
                return parent.to_owned();
            }
        }
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    if is_root(source) {
        return source.to_owned();
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}
