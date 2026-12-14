fn main() {
    println!("cargo:rustc-check-cfg=cfg(devnet_program_id)");
    println!("cargo:rerun-if-env-changed=TEST_SWAP_PROGRAM_ID");
    if let Some(id) = std::env::var_os("TEST_SWAP_PROGRAM_ID") {
        println!("cargo:rustc-cfg=devnet_program_id");
        println!(
            "cargo:rustc-env=TEST_SWAP_PROGRAM_ID={}",
            id.to_str().expect("ASCII program ID")
        );
    }
}
