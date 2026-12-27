fn main() {
    println!("cargo:rerun-if-changed=assets/power-tray.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let version = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/power-tray.ico")
        .set_language(0x0409)
        .set("FileDescription", "Power Tray")
        .set("ProductName", "Power Tray")
        .set("CompanyName", "Nicolas Canon")
        .set("LegalCopyright", "Copyright (c) 2026 Nicolas Canon")
        .set("OriginalFilename", "power-tray.exe")
        .set("FileVersion", &numeric_version(&version))
        .set("ProductVersion", &version);
    resource.compile().expect("compile Windows resources");
}

fn numeric_version(version: &str) -> String {
    let mut parts: Vec<u16> = version
        .split('.')
        .map(|part| part.split('-').next().unwrap_or("0").parse().unwrap_or(0))
        .collect();
    parts.truncate(4);
    while parts.len() < 4 {
        parts.push(0);
    }
    parts
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(".")
}
