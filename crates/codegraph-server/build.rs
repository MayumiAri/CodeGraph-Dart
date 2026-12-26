// Copyright 2025-2026 Andrey Vasilevsky <anvanster@gmail.com>
// SPDX-License-Identifier: Apache-2.0

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

fn main() {
    // On Windows, we use ort-load-dynamic (fastembed feature) to load
    // ONNX Runtime as a shared library at runtime. This avoids the
    // CRT mismatch between ort-sys (/MT) and rocksdb-sys (/MD).
    //
    // On macOS/Linux, ort-download-binaries statically links ONNX Runtime.

    // Generate build-time provenance constants
    let out_dir = env::var("OUT_DIR").unwrap();
    let dest_path = Path::new(&out_dir).join("build_info.rs");

    let git_hash = run_cmd("git", &["rev-parse", "HEAD"]);
    let git_hash_short = run_cmd("git", &["rev-parse", "--short", "HEAD"]);

    let git_dirty = Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| !o.stdout.is_empty())
        .unwrap_or(false);

    let dirty_suffix = if git_dirty { "-dirty" } else { "" };
    let rustc_version = run_cmd("rustc", &["--version"]);

    // Cross-platform timestamp (macOS date doesn't support --utc)
    let build_timestamp = env::var("CODEGRAPH_BUILD_TIMESTAMP")
        .unwrap_or_else(|_| run_cmd("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]));

    let contents = format!(
        r#"/// The full git commit hash at build time.
pub const GIT_HASH: &str = "{git_hash}";

/// The short git commit hash at build time.
pub const GIT_HASH_SHORT: &str = "{git_hash_short}{dirty_suffix}";

/// The rustc version used to compile this build.
pub const RUSTC_VERSION: &str = "{rustc_version}";

/// The UTC timestamp when this build was compiled.
pub const BUILD_TIMESTAMP: &str = "{build_timestamp}";
"#
    );

    fs::write(&dest_path, contents).unwrap();

    // Resolve Git paths from this crate, including when it lives in a worktree.
    println!("cargo:rerun-if-env-changed=CODEGRAPH_BUILD_TIMESTAMP");
    let head_ref = run_cmd("git", &["symbolic-ref", "-q", "HEAD"]);
    for name in ["HEAD", head_ref.as_str(), "packed-refs"] {
        let path = run_cmd(
            "git",
            &["rev-parse", "--path-format=absolute", "--git-path", name],
        );
        if Path::new(&path).is_file() {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}

fn run_cmd(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown".to_string())
}
