//! Gives the Windows program its icon and the details that Explorer shows.

fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon/rustblock.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/app-icon/rustblock.ico")
        .set("ProductName", "RustBlock")
        // The name in "Open with" and in the Task Manager.
        .set("FileDescription", "RustBlock");
    resource.compile().expect("the icon and version of the Windows program");
}
