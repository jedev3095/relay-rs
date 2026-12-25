//we need to go deeper
fn main() {
    println!("cargo:rerun-if-changed=relayico.ico");
    embed_resource::compile("relay.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
