//! Deployment-profile plumbing: bake the authorized bootstrap pubkey into the
//! program at SBF build time. The spec keeps this identity out of tracked
//! source; `BOOTSTRAP_AUTHORITY` is exported by the deployment/test setup.
//! A missing variable falls back to the system address so plain `cargo check`
//! still works, but instruction tests assert the ephemeral test keypair
//! matches the baked value and fail loudly otherwise.

fn main() {
    println!("cargo:rustc-check-cfg=cfg(devnet_program_id)");
    println!("cargo:rerun-if-env-changed=LENDING_PROGRAM_ID");
    if let Some(id) = std::env::var_os("LENDING_PROGRAM_ID") {
        println!("cargo:rustc-cfg=devnet_program_id");
        println!(
            "cargo:rustc-env=LENDING_PROGRAM_ID={}",
            id.to_str().expect("ASCII program ID")
        );
    }
    println!("cargo:rerun-if-env-changed=BOOTSTRAP_AUTHORITY");
    let bootstrap = std::env::var("BOOTSTRAP_AUTHORITY")
        .unwrap_or_else(|_| "11111111111111111111111111111111".to_string());
    println!("cargo:rustc-env=BOOTSTRAP_AUTHORITY={bootstrap}");
}
