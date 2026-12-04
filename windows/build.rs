fn main() {
    println!("cargo:rerun-if-changed=assets/Govorun.ico");
    println!("cargo:rerun-if-changed=assets/govorun.manifest");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/Govorun.ico");
        res.set_manifest_file("assets/govorun.manifest");
        res.set("ProductName", "Govorun");
        res.set("FileDescription", "Говорун — локальная голосовая диктовка");
        res.set("CompanyName", "SinitsaDA");
        res.set("OriginalFilename", "Govorun.exe");
        res.set("InternalName", "Govorun");
        if let Err(e) = res.compile() {
            panic!("Failed to compile Windows resources: {e}");
        }
    }
}
