fn main() {
    println!("cargo:rerun-if-changed=resources.rc");
    println!("cargo:rerun-if-changed=ExtensionChange.exe.manifest");
    println!("cargo:rerun-if-changed=ui/app.slint");
    let _ = embed_resource::compile("resources.rc", embed_resource::NONE);
    slint_build::compile("ui/app.slint").unwrap();
}
