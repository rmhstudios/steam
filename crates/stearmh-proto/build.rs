//! Compiles the vendored Steam protobuf definitions with a vendored `protoc`,
//! so contributors and CI need no system protobuf toolchain.

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proto_dir = PathBuf::from("proto");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&proto_dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "proto"))
        .collect();
    files.sort();

    for f in &files {
        println!("cargo:rerun-if-changed={}", f.display());
    }

    let protoc = protoc_bin_vendored::protoc_bin_path()?;
    let mut config = prost_build::Config::new();
    config.protoc_executable(protoc);
    // Steam's .proto files are proto2 with custom options; we only need messages + enums.
    config.compile_protos(&files, &[proto_dir])?;
    Ok(())
}
