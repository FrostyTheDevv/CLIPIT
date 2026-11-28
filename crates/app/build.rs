//! Windows: the app icon (Explorer, Start menu, the installer's shortcuts) and
//! version details, built into the .exe.
//!
//! `hw_decode`: the platform has an in-process video decoder
//! (`capture::decode`) for playback, scrubbing and the filmstrip: the
//! graphics card's on Windows and macOS, libavcodec's on Linux.

fn main() {
    println!("cargo:rerun-if-env-changed=GITHUB_REPOSITORY");
    let repository = std::env::var("GITHUB_REPOSITORY").unwrap_or_else(|_| "FrostyTheDevv/CLIPIT".into());
    let repo_url = format!("https://github.com/{repository}");
    println!("cargo:rustc-env=CLIPIT_REPO_URL={repo_url}");
    println!("cargo:rustc-env=GITHUB_REPOSITORY={repository}");
    println!("cargo::rustc-check-cfg=cfg(hw_decode)");
    if matches!(std::env::var("CARGO_CFG_TARGET_OS").as_deref(), Ok("windows" | "macos" | "linux")) {
        println!("cargo::rustc-cfg=hw_decode");
    }
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico").set("ProductName", "CLIPIT").set("FileDescription", "CLIPIT game clip recorder");
        res.compile().expect("embedding the Windows icon");
    }
}
