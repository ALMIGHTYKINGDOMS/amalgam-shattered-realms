#[cfg(windows)]
fn main() {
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

#[cfg(not(windows))]
fn main() {}
