//! Windows .exe dosyasına ikonu, yayıncı ve sürüm bilgisini gömer (MSVC ve GNU).
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ver = env::var("CARGO_PKG_VERSION").unwrap();
    let nums = format!("{},0", ver.replace('.', ","));
    let icon = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/icon.ico");
    let icon = icon.display().to_string().replace('\\', "/");
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {nums}
PRODUCTVERSION {nums}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "041F04B0"
    BEGIN
      VALUE "CompanyName", "Emrullah ALKAÇ"
      VALUE "FileDescription", "Ev Planı Tasarımcısı"
      VALUE "ProductName", "Ev Planı Tasarımcısı"
      VALUE "LegalCopyright", "Emrullah ALKAÇ"
      VALUE "FileVersion", "{ver}"
      VALUE "ProductVersion", "{ver}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x041F, 1200
  END
END
"#
    );
    let src = out.join("uygulama.rc");
    fs::write(&src, rc).unwrap();
    embed_resource::compile(&src, embed_resource::NONE).manifest_optional().unwrap();
}
