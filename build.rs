use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let nums: Vec<u16> = version
        .split('.')
        .take(3)
        .map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u16>()
                .unwrap_or(0)
        })
        .collect();
    let (maj, min, pat) = (
        nums.first().copied().unwrap_or(0),
        nums.get(1).copied().unwrap_or(0),
        nums.get(2).copied().unwrap_or(0),
    );

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("assets").join("icon.ico");
    let icon_rc = icon.to_string_lossy().replace('\\', "/");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("spiredmsecure.rc");

    // The exe icon and Windows file properties (version info) are generated
    // from the Cargo package version so they never drift out of sync.
    let rc = format!(
        r#"1 ICON "{icon_rc}"
1 VERSIONINFO
FILEVERSION {maj},{min},{pat},0
PRODUCTVERSION {maj},{min},{pat},0
FILEFLAGSMASK 0x3f
FILEFLAGS 0x0
FILEOS 0x40004
FILETYPE 0x1
FILESUBTYPE 0x0
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "SpiredmSecure"
            VALUE "FileDescription", "SpiredmSecure Security Monitor"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "spiredmsecure"
            VALUE "OriginalFilename", "spiredmsecure.exe"
            VALUE "ProductName", "SpiredmSecure"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );
    fs::write(&rc_path, rc).expect("write resource file");
    // A Git-Bash/MSYS shell may export MINGW_CHOST=i686-w64-mingw32; embed-resource
    // would pass that to windres and emit a 32-bit resource object that fails to
    // link into our 64-bit exe. Clear it so it targets x86_64 instead.
    if std::env::var("TARGET").map(|t| t.starts_with("x86_64")).unwrap_or(false) {
        std::env::remove_var("MINGW_CHOST");
    }
    embed_resource::compile(&rc_path, embed_resource::NONE);
}
