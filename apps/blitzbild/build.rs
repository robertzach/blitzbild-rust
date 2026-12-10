// Unter Windows: App-Icon und Versionsinfo in die EXE einbetten.
fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/blitzbild.ico");
        res.set("FileDescription", "Blitzbild – der schnelle Kontaktbogen");
        res.set("ProductName", "Blitzbild");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Icon konnte nicht eingebettet werden: {e}");
        }
    }
    println!("cargo:rerun-if-changed=../../assets/blitzbild.ico");
}
