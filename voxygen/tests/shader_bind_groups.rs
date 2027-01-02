//! Guard test: no shader or render layout may use bind group 4 or higher.
//!
//! The client must run on GPUs with `max_bind_groups = 4` (the WebGPU minimum,
//! e.g. Radeon integrated graphics). A bind group 4 makes shader module
//! creation fail at startup.

use std::{
    fs,
    path::{Path, PathBuf},
};

fn collect_files(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()));
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, extension, out);
        } else if path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
}

fn check_layout_arrays(text: &str, file: &Path, bad: &mut Vec<String>) {
    // Count entries in `bind_group_layouts: &[ ... ]` lists.
    let needle = "bind_group_layouts: &[";
    let mut rest = text;
    let mut offset = 0usize;
    while let Some(pos) = rest.find(needle) {
        let start = offset + pos + needle.len();
        let after = &text[start..];
        let Some(end) = after.find(']') else {
            break;
        };
        let segment = &after[..end];
        let entries = segment
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join(" ");
        let count = entries
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .count();
        if count > 4 {
            let line = text[..start].lines().count();
            bad.push(format!(
                "{}:{line}: bind_group_layouts has {count} entries (max 4)",
                file.display()
            ));
        }
        offset = start + end;
        rest = &text[offset..];
    }
}

#[test]
fn no_shader_or_render_binding_uses_group_4_or_higher() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest
        .parent()
        .expect("workspace root")
        .to_path_buf();
    let shaders_dir = root.join("assets/voxygen/shaders");
    let render_dir = manifest.join("src/render");

    let mut shader_files = Vec::new();
    collect_files(&shaders_dir, "glsl", &mut shader_files);
    let mut render_files = Vec::new();
    collect_files(&render_dir, "rs", &mut render_files);
    assert!(
        shader_files.len() > 40,
        "expected to scan all shaders, found {}",
        shader_files.len()
    );
    assert!(
        render_files.len() > 20,
        "expected to scan render sources, found {}",
        render_files.len()
    );

    let set_re = regex::Regex::new(r"set\s*=\s*(\d+)").unwrap();
    let group_re = regex::Regex::new(r"@group\s*\(\s*(\d+)\s*\)").unwrap();
    let bind_re = regex::Regex::new(r"set_bind_group\s*\(\s*(\d+)").unwrap();

    let mut bad = Vec::new();
    for file in shader_files.iter().chain(render_files.iter()) {
        let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
        for (i, line) in text.lines().enumerate() {
            let line_no = i + 1;
            for cap in set_re.captures_iter(line) {
                let n: u32 = cap[1].parse().unwrap_or(0);
                if n >= 4 {
                    bad.push(format!(
                        "{}:{line_no}: shader set = {n} (max 3)",
                        file.display()
                    ));
                }
            }
            for cap in group_re.captures_iter(line) {
                let n: u32 = cap[1].parse().unwrap_or(0);
                if n >= 4 {
                    bad.push(format!(
                        "{}:{line_no}: shader @group({n}) (max 3)",
                        file.display()
                    ));
                }
            }
            for cap in bind_re.captures_iter(line) {
                let n: u32 = cap[1].parse().unwrap_or(0);
                if n >= 4 {
                    bad.push(format!(
                        "{}:{line_no}: set_bind_group({n}) (max 3)",
                        file.display()
                    ));
                }
            }
        }
        if file.extension().is_some_and(|e| e == "rs") {
            check_layout_arrays(&text, file, &mut bad);
        }
    }

    assert!(
        bad.is_empty(),
        "Found bind groups at index 4 or higher. GPUs with max_bind_groups = 4 cannot create these shaders or pipelines:\n{}",
        bad.join("\n")
    );
}

#[test]
fn terrain_pbr_bindings_are_in_group_2() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.parent().expect("workspace root");
    let shader = fs::read_to_string(root.join("assets/voxygen/shaders/terrain-frag.glsl"))
        .expect("read terrain-frag.glsl");
    for binding in 4..=9 {
        let expected = format!("layout(set = 2, binding = {binding})");
        assert!(
            shader.contains(&expected),
            "terrain-frag.glsl must bind PBR resources at {expected}"
        );
    }
    assert!(
        !shader.contains("set = 4"),
        "terrain-frag.glsl still uses bind group 4"
    );

    let layout_src = fs::read_to_string(manifest.join("src/render/pipelines/mod.rs"))
        .expect("read pipelines/mod.rs");
    assert!(
        layout_src.contains("bind_terrain_atlas_textures"),
        "terrain atlas bind group must also bind the PBR textures"
    );
}
