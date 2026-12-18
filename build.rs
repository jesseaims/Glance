fn main() {
    slint_build::compile("ui/settings.slint").expect("compilazione UI Slint fallita");
    println!("cargo:rerun-if-changed=resources/glance.rc");
    println!("cargo:rerun-if-changed=resources/glance.manifest");
    println!("cargo:rerun-if-changed=resources/glance.ico");
    embed_resource::compile("resources/glance.rc", embed_resource::NONE)
        .manifest_required()
        .expect("risorse Windows non compilate");
}
