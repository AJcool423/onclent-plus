//! Read-only inventory of packs imported into Minecraft's shared libraries.
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub struct InstalledPack {
    pub name: String,
    pub version: String,
    pub kind: &'static str,
    pub edition: &'static str,
    pub path: PathBuf,
}

/// World-local packs are deliberately excluded; Minecraft owns activation per world.
pub fn installed_packs() -> Result<Vec<InstalledPack>, String> {
    let base = directories::BaseDirs::new().ok_or("Could not locate Minecraft data folders.")?;
    let mut roots = Vec::new();
    for (folder, edition) in [
        ("Minecraft Bedrock", "Release"),
        ("Minecraft Bedrock Preview", "Preview"),
    ] {
        let users = base.data_dir().join(folder).join("Users");
        if users.is_dir() {
            let entries =
                fs::read_dir(&users).map_err(|_| "Could not read Minecraft's pack library.")?;
            for entry in entries.take(128).flatten() {
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    roots.push((entry.path().join("games/com.mojang"), edition));
                }
            }
        }
    }
    for (package, edition) in [
        ("Microsoft.MinecraftUWP_8wekyb3d8bbwe", "Release"),
        ("Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe", "Preview"),
    ] {
        roots.push((
            base.data_local_dir()
                .join("Packages")
                .join(package)
                .join("LocalState/games/com.mojang"),
            edition,
        ));
    }
    scan_roots(&roots)
}

fn scan_roots(roots: &[(PathBuf, &'static str)]) -> Result<Vec<InstalledPack>, String> {
    let mut packs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (root, edition) in roots {
        for (folder, kind) in [
            ("resource_packs", "Resource pack"),
            ("behavior_packs", "Behavior pack"),
        ] {
            let library = root.join(folder);
            if !library.exists() {
                continue;
            }
            let entries =
                fs::read_dir(&library).map_err(|_| "Could not read Minecraft's pack library.")?;
            for entry in entries.take(2000).flatten() {
                // Do not follow junctions/symlinks out of a pack library.
                if !entry.file_type().is_ok_and(|file_type| file_type.is_dir()) {
                    continue;
                }
                let path = entry.path();
                if !seen.insert(path.clone()) {
                    continue;
                }
                if let Some(pack) = read_pack(&path, kind, edition) {
                    packs.push(pack);
                }
            }
        }
    }
    packs.sort_by_key(|pack| (pack.name.to_lowercase(), pack.edition, pack.kind));
    Ok(packs)
}

fn read_pack(path: &Path, kind: &'static str, edition: &'static str) -> Option<InstalledPack> {
    use std::io::Read;
    let manifest = path.join("manifest.json");
    let metadata = fs::symlink_metadata(&manifest).ok()?;
    if !metadata.is_file() || metadata.len() > 256 * 1024 {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(manifest)
        .ok()?
        .take(256 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 256 * 1024 {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let header = value.get("header")?;
    uuid::Uuid::parse_str(header.get("uuid")?.as_str()?).ok()?;
    let name = header.get("name")?.as_str()?.trim();
    if name.is_empty() {
        return None;
    }
    let version = header.get("version")?.as_array()?;
    if version.len() != 3 {
        return None;
    }
    let version = version
        .iter()
        .map(|n| n.as_u64().map(|n| n.to_string()))
        .collect::<Option<Vec<_>>>()?
        .join(".");
    Some(InstalledPack {
        name: name.chars().take(160).collect(),
        version,
        kind,
        edition,
        path: path.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_reads_both_pack_types_and_skips_invalid_manifests() {
        let root = std::env::temp_dir().join(format!("onclent-inventory-{}", uuid::Uuid::new_v4()));
        for (folder, name) in [
            ("resource_packs/visuals", "Visuals"),
            ("behavior_packs/animals", "Animals"),
        ] {
            let pack = root.join(folder);
            fs::create_dir_all(&pack).unwrap();
            fs::write(pack.join("manifest.json"), serde_json::json!({"header": {"name": name, "uuid": uuid::Uuid::new_v4().to_string(), "version": [1, 2, 3]}}).to_string()).unwrap();
        }
        fs::create_dir_all(root.join("resource_packs/bad")).unwrap();
        fs::write(root.join("resource_packs/bad/manifest.json"), "broken").unwrap();
        let packs = scan_roots(&[(root.clone(), "Release"), (root.clone(), "Release")]).unwrap();
        assert_eq!(packs.len(), 2);
        assert_eq!(
            (&*packs[0].name, packs[0].kind),
            ("Animals", "Behavior pack")
        );
        assert_eq!(
            (&*packs[1].version, packs[1].kind),
            ("1.2.3", "Resource pack")
        );
        assert_eq!(packs[0].edition, "Release");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn inventory_rejects_oversized_and_incomplete_manifests() {
        let root = std::env::temp_dir().join(format!("onclent-inventory-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("manifest.json"), vec![b' '; 256 * 1024 + 1]).unwrap();
        assert!(read_pack(&root, "Resource pack", "Release").is_none());
        fs::write(
            root.join("manifest.json"),
            r#"{"header":{"name":"Missing UUID","version":[1,0,0]}}"#,
        )
        .unwrap();
        assert!(read_pack(&root, "Resource pack", "Release").is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
