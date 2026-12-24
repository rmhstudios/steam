//! Puts the icon and product details into the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icon/stearmh.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/icon/stearmh.ico")
            .set("ProductName", "STEArMh")
            .set("FileDescription", "STEArMh")
            .compile()
            .expect("failed to compile the Windows resources");
    }
}
