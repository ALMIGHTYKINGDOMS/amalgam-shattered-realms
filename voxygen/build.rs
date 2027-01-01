fn main() {
    // Build scripts are compiled for the host, so `cfg(windows)` is true when
    // cross-compiling from Windows to another target (for example Android).
    // Only embed Windows resources when the target itself is Windows.
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Embed the Amalgam icon and executable metadata.
        let mut res = winres::WindowsResource::new();
        res.set_icon("../assets/voxygen/logo.ico");
        res.set("ProductName", "Amalgam: The Shattered Realms");
        res.set("FileDescription", "Amalgam: The Shattered Realms");
        res.set("CompanyName", "Amalgam contributors");
        res.set("LegalCopyright", "GPL-3.0-or-later; includes Veloren contributors");
        res.set("OriginalFilename", "amalgam.exe");
        res.set("InternalName", "amalgam");
        res.compile().expect("failed to build executable resources.");
    }
}
