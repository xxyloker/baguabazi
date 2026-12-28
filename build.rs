fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        println!("cargo:rerun-if-changed=assets/baguabazi.rc");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        embed_resource::compile("assets/baguabazi.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
