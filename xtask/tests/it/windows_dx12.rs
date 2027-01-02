//! The D3D12 backend passes Windows types directly to gpu-allocator. Two different
//! package IDs here break the Windows build even if the Linux build passes (#105).

use std::process::Command;

use serde_json::{Value, json};

fn dependency<'a>(node: &'a Value, name: &str) -> Result<&'a str, String> {
    let id = &node["id"];
    let deps = node["deps"].as_array().ok_or_else(|| format!("no dependencies for {id}"))?;
    deps.iter().find(|dep| dep["name"] == name).and_then(|dep| dep["pkg"].as_str()).ok_or_else(|| format!("{id} has no {name} dependency for Windows x64"))
}

fn check_bindings(metadata: &Value) -> Result<(), String> {
    let packages = metadata["packages"].as_array().ok_or("missing packages")?;
    let nodes = metadata["resolve"]["nodes"].as_array().ok_or("missing resolved nodes")?;
    let mut checked = false;
    for package in packages.iter().filter(|p| p["name"] == "wgpu-hal") {
        let hal = package["id"].as_str().ok_or("missing wgpu-hal package ID")?;
        let backend = nodes.iter().find(|n| n["id"] == hal).ok_or_else(|| format!("missing node for {hal}"))?;
        if !backend["features"].as_array().is_some_and(|features| features.iter().any(|f| f == "dx12")) {
            continue;
        }
        let allocator = dependency(backend, "gpu_allocator")?;
        let alloc = nodes.iter().find(|n| n["id"] == allocator).ok_or_else(|| format!("missing node for {allocator}"))?;
        let graphics = dependency(backend, "windows")?;
        let memory = dependency(alloc, "windows")?;
        if graphics != memory {
            return Err(format!("D3D12 bindings differ in Cargo.lock: {hal} uses {graphics}, {allocator} uses {memory}. Align their windows dependencies."));
        }
        checked = true;
    }
    if checked { Ok(()) } else { Err("missing wgpu-hal with dx12 for Windows x64".into()) }
}

#[test]
fn windows_graph_shares_direct3d_bindings() -> Result<(), String> {
    let output = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"])
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata: {}", String::from_utf8_lossy(&output.stderr)));
    }
    check_bindings(&serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?)
}

#[test]
fn checks_only_the_allocator_used_by_the_backend() {
    let mut graph = json!({
        "packages": [{"name": "wgpu-hal", "id": "hal"}, {"name": "wgpu-hal", "id": "other"}],
        "resolve": {"nodes": [
            {"id": "other", "features": ["vulkan"], "deps": [{"name": "windows", "pkg": "windows@0.61.3"}]},
            {"id": "hal", "features": ["dx12"], "deps": [{"name": "gpu_allocator", "pkg": "gpu"}, {"name": "windows", "pkg": "windows@0.62.2"}]},
            {"id": "gpu", "deps": [{"name": "windows", "pkg": "windows@0.62.2"}]}
        ]}
    });
    assert_eq!(check_bindings(&graph), Ok(()));
    graph["resolve"]["nodes"][2]["deps"][0]["pkg"] = json!("windows@0.61.3");
    let error = check_bindings(&graph).unwrap_err();
    assert!(error.contains("windows@0.61.3") && error.contains("windows@0.62.2"));
    graph["resolve"]["nodes"][2]["deps"] = json!([]);
    assert!(check_bindings(&graph).is_err());
    graph["resolve"]["nodes"][1]["features"] = json!([]);
    assert!(check_bindings(&graph).unwrap_err().contains("missing wgpu-hal"));
}
