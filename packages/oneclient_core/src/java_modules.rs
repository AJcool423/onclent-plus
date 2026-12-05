//! Curated, pinned Java mods staged for the normal local-file import flow.
//! This module never changes an instance, enables modules, or writes its mods folder.
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use oneclient_common::domain::{ContentType, GameLoader};
use oneclient_common::paths;
use oneclient_content::packages::PackageStore;
use oneclient_content::packages::store::artifact_absolute_path;
use oneclient_db::dao::{artifact, cluster_bisect};
use sha2::{Digest, Sha256};

use crate::LauncherState;
use crate::clusters::{Cluster, ClusterKind, DirTarget};

const MAX_DOWNLOAD: usize = 16 * 1024 * 1024;
const MAX_LOCAL_JAR: u64 = 128 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModulePack {
    Baritone,
    Meteor,
}

#[derive(Clone, Copy, Debug)]
pub struct ModuleMetadata {
    pub name: &'static str,
    pub version: &'static str,
    pub minecraft_version: &'static str,
    pub minimum_fabric_loader: &'static str,
    pub sha256: &'static str,
    pub source_url: &'static str,
    pub file_name: &'static str,
    pub size_bytes: usize,
    pub mod_id: &'static str,
}

impl ModulePack {
    pub const ALL: [Self; 2] = [Self::Baritone, Self::Meteor];

    pub const fn metadata(self) -> ModuleMetadata {
        match self {
            Self::Baritone => ModuleMetadata {
                name: "Baritone",
                version: "1.20.0",
                minecraft_version: "26.3",
                minimum_fabric_loader: "0.19.5",
                sha256: "49adfc063cfbfd0b6f08e9d814359807baa2d1768c0d39d6c5968268547cbca6",
                source_url: "https://github.com/cabaletta/baritone/releases/download/v1.20.0/baritone-api-fabric-1.20.0.jar",
                file_name: "baritone-api-fabric-1.20.0.jar",
                size_bytes: 4_821_430,
                mod_id: "baritone",
            },
            Self::Meteor => ModuleMetadata {
                name: "Meteor",
                version: "26.3-46",
                minecraft_version: "26.3",
                minimum_fabric_loader: "0.19.5",
                // Pinned from this exact build fetched over official HTTPS, not a publisher checksum.
                sha256: "2e063c99c71784ab5c477c97c4acaa172cedb8bfc57a249c8d3f719313e5a11e",
                source_url: "https://meteorclient.com/api/download?version=26.3",
                file_name: "meteor-client-26.3-46.jar",
                size_bytes: 5_087_734,
                mod_id: "meteor-client",
            },
        }
    }
}

/// Fast UI guard. The download entry point resolves the real cluster and repeats it.
pub fn compatibility(cluster: &Cluster, running: bool) -> Result<(), String> {
    if running {
        return Err("Close this instance before adding modules.".into());
    }
    if cluster.stage.is_busy() {
        return Err("Wait for this instance's installation or repair to finish.".into());
    }
    if cluster.kind != ClusterKind::Modded
        || !cluster.is_isolated()
        || cluster.dir_target != DirTarget::Dedicated
        || cluster.uses_bundles()
    {
        return Err(
            "Use an isolated Custom instance without OneClient bundles for these modules.".into(),
        );
    }
    if cluster.linked_modpack_hash.is_some() {
        return Err("Use a Custom instance rather than a managed modpack.".into());
    }
    if cluster.mc_version != "26.3" || cluster.mc_loader != GameLoader::Fabric {
        return Err("These pinned modules support Minecraft 26.3 with Fabric only.".into());
    }
    if !cluster
        .mc_loader_version
        .as_deref()
        .is_some_and(|v| version_at_least(v, [0, 19, 5]))
    {
        return Err("Choose Fabric Loader 0.19.5 or newer for these modules.".into());
    }
    Ok(())
}

fn version_at_least(value: &str, minimum: [u64; 3]) -> bool {
    // Reject prerelease/unknown versions; they are not verified by this curated entry.
    let core = value.split('+').next().unwrap_or(value);
    let mut parts = core.split('.');
    let parsed: Option<Vec<u64>> = parts
        .by_ref()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok();
    parsed.is_some_and(|v| v.len() == 3 && [v[0], v[1], v[2]] >= minimum)
}

/// Recheck just before requesting import. No files are installed by this function.
pub async fn validate_target(
    state: &LauncherState,
    cluster_id: i64,
    pack: ModulePack,
) -> Result<(), String> {
    let cluster = state
        .clusters
        .get(cluster_id)
        .await
        .map_err(|e| e.to_string())?;
    compatibility(&cluster, state.games.is_active(cluster_id))?;
    if cluster_bisect::get_session(&state.services.db, cluster_id)
        .await
        .map_err(|e| e.to_string())?
        .is_some()
    {
        return Err("Finish the problem-mod search before adding modules.".into());
    }
    let mut jars = HashSet::new();
    for linked in PackageStore::list_linked_artifacts(cluster_id, &state.services.content())
        .await
        .map_err(|e| e.to_string())?
    {
        if linked.enabled && linked.content_type == ContentType::Mod {
            let cached = artifact::get_artifact_by_hash(&state.services.db, &linked.hash)
                .await
                .map_err(|e| e.to_string())?
                .ok_or("An enabled mod is missing from the cache. Repair this instance first.")?;
            jars.insert(artifact_absolute_path(&cached.path).map_err(|e| e.to_string())?);
        }
    }
    // Include manually copied mods, not only package-manager records.
    let mods = cluster.game_dir().map_err(|e| e.to_string())?.join("mods");
    match tokio::fs::read_dir(&mods).await {
        Ok(mut entries) => {
            let mut count = 0;
            while let Some(entry) = entries.next_entry().await.map_err(|e| e.to_string())? {
                count += 1;
                if count > 2048 {
                    return Err("Too many mod files to check safely.".into());
                }
                if entry
                    .path()
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("jar"))
                {
                    jars.insert(entry.path());
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Could not inspect this instance's mods: {e}")),
    }
    if jars.len() > 2048 {
        return Err("Too many mods to check safely.".into());
    }
    let mut identities = Vec::new();
    for jar in jars {
        let meta = tokio::fs::metadata(&jar)
            .await
            .map_err(|_| "An enabled mod cannot be read. Repair this instance first.")?;
        if !meta.is_file() || meta.len() > MAX_LOCAL_JAR {
            return Err("An enabled mod exceeds the inspection size limit.".into());
        }
        use tokio::io::AsyncReadExt;
        let file = tokio::fs::File::open(&jar)
            .await
            .map_err(|_| "An enabled mod cannot be read.")?;
        let mut bytes = Vec::new();
        file.take(MAX_LOCAL_JAR + 1)
            .read_to_end(&mut bytes)
            .await
            .map_err(|_| "An enabled mod cannot be read.")?;
        if bytes.len() > MAX_LOCAL_JAR as usize {
            return Err("An enabled mod exceeds the inspection size limit.".into());
        }
        identities.extend(inspect_archive(bytes).await?);
    }
    let meteor_rules =
        pack == ModulePack::Meteor || identities.iter().any(|(id, _)| id == "meteor-client");
    for (id, version) in identities {
        check_mod(&id, Some(&version), pack, meteor_rules)?;
    }
    Ok(())
}

// Every declared Fabric nested jar is inspected, including deeper nesting.
// Unknown/unreadable manifests or exhausted limits fail closed rather than silently skip.
async fn inspect_archive(bytes: Vec<u8>) -> Result<Vec<(String, String)>, String> {
    let mut expanded_bytes = bytes.len();
    let mut pending = vec![(bytes, 0usize)];
    let mut identities = Vec::new();
    let mut archive_count = 0usize;
    while let Some((bytes, depth)) = pending.pop() {
        archive_count += 1;
        if archive_count > 128 || expanded_bytes > MAX_LOCAL_JAR as usize || depth > 4 {
            return Err(
                "Nested mod inspection exceeds its safety limit. Check these mods manually.".into(),
            );
        }
        let manifest = polyio::try_read_zip_entry_bytes(std::io::Cursor::new(&bytes), "fabric.mod.json").await
            .map_err(|_| "An enabled or nested mod has no readable Fabric manifest. Check it before adding modules.")?;
        let manifest = parse_manifest(&manifest)?;
        identities.push((
            manifest["id"].as_str().unwrap().into(),
            manifest["version"].as_str().unwrap().into(),
        ));
        for name in declared_jars(&manifest)? {
            let nested = polyio::try_read_zip_entry_bytes(std::io::Cursor::new(&bytes), &name).await
                .map_err(|_| "A declared nested mod is unreadable or too large. Check it before adding modules.")?;
            expanded_bytes = expanded_bytes.saturating_add(nested.len());
            if expanded_bytes > MAX_LOCAL_JAR as usize {
                return Err("Nested mod data exceeds its inspection limit.".into());
            }
            pending.push((nested, depth + 1));
            if pending.len() + archive_count > 128 {
                return Err("Too many nested mods to inspect safely.".into());
            }
        }
    }
    Ok(identities)
}

fn declared_jars(manifest: &serde_json::Value) -> Result<Vec<String>, String> {
    let Some(value) = manifest.get("jars") else {
        return Ok(Vec::new());
    };
    let jars = value.as_array().ok_or("Invalid nested mod declarations.")?;
    if jars.len() > 128 {
        return Err("Too many nested mod declarations.".into());
    }
    jars.iter()
        .map(|jar| {
            let name = jar
                .get("file")
                .and_then(|v| v.as_str())
                .ok_or("Invalid nested mod path.")?;
            // Paths are used only as archive entry names, never extracted to disk.
            if name.is_empty()
                || name.starts_with('/')
                || name.contains('\\')
                || name.split('/').any(|p| p == ".." || p == ".")
                || !name.ends_with(".jar")
            {
                return Err("Invalid nested mod path.".into());
            }
            Ok(name.to_owned())
        })
        .collect()
}

fn parse_manifest(bytes: &[u8]) -> Result<serde_json::Value, String> {
    if bytes.len() > 1024 * 1024 {
        return Err("The mod manifest is too large.".into());
    }
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| "The Fabric mod manifest is invalid.")?;
    if value
        .get("id")
        .and_then(|v| v.as_str())
        .is_none_or(str::is_empty)
        || value
            .get("version")
            .and_then(|v| v.as_str())
            .is_none_or(str::is_empty)
    {
        return Err("The Fabric mod identity is missing.".into());
    }
    Ok(value)
}

fn check_mod(
    id: &str,
    version: Option<&str>,
    pack: ModulePack,
    meteor_rules: bool,
) -> Result<(), String> {
    if id == pack.metadata().mod_id {
        return Err(format!(
            "{} is already present. Manage the existing file in Mods.",
            pack.metadata().name
        ));
    }
    if !meteor_rules {
        return Ok(());
    }
    if matches!(id, "feather" | "optifabric" | "origins" | "morechathistory") {
        return Err(format!(
            "{id} conflicts with this module setup. Use a separate Custom instance."
        ));
    }
    let minimum = match id {
        "sodium" => Some([0, 9, 1]),
        "lithium" => Some([0, 22, 1]),
        _ => None,
    };
    if let Some(minimum) = minimum {
        if !version.is_some_and(|v| version_at_least(v.split("-mc").next().unwrap_or(v), minimum)) {
            return Err(format!("Update {id} before adding these modules."));
        }
    }
    Ok(())
}

fn allowed_url(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && matches!(
            url.host_str(),
            Some("github.com" | "release-assets.githubusercontent.com" | "meteorclient.com")
        )
}

fn verify_hash(bytes: &[u8], expected: &str) -> Result<(), String> {
    let actual: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if actual != expected {
        return Err(
            "The official file changed or failed its pinned SHA-256 check. Nothing was imported."
                .into(),
        );
    }
    Ok(())
}

/// Downloads only the curated official artifact into persistent launcher staging.
/// The caller must use the ordinary local import action and must not auto-enable modules.
pub async fn stage_download(
    state: &LauncherState,
    cluster_id: i64,
    pack: ModulePack,
) -> Result<PathBuf, String> {
    validate_target(state, cluster_id, pack).await?;
    let metadata = pack.metadata();
    let url = reqwest::Url::parse(metadata.source_url).map_err(|_| "Invalid curated URL.")?;
    if !allowed_url(&url) {
        return Err("Unsupported curated download origin.".into());
    }
    let client = reqwest::Client::builder()
        .user_agent("OnclentPlus/JavaModules")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 4 {
                attempt.error("Too many redirects")
            } else if allowed_url(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("Unsupported download redirect")
            }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|_| "The official download could not be reached.")?
        .error_for_status()
        .map_err(|_| "The official download is currently unavailable.")?;
    if response
        .content_length()
        .is_some_and(|len| len > MAX_DOWNLOAD as u64 || len != metadata.size_bytes as u64)
    {
        return Err("The official artifact size changed. Nothing was imported.".into());
    }
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::with_capacity(metadata.size_bytes);
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| "The download was interrupted. Try again.")?;
        if bytes.len().saturating_add(chunk.len()) > MAX_DOWNLOAD {
            return Err("Module download exceeds its size limit.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    if bytes.len() != metadata.size_bytes {
        return Err("The downloaded artifact size is incorrect.".into());
    }
    verify_hash(&bytes, metadata.sha256)?;
    let manifest =
        polyio::try_read_zip_entry_bytes(std::io::Cursor::new(&bytes), "fabric.mod.json")
            .await
            .map_err(|_| "The official file has no readable Fabric manifest.")?;
    let manifest = parse_manifest(&manifest)?;
    if manifest["id"].as_str() != Some(metadata.mod_id)
        || manifest["version"].as_str() != Some(metadata.version)
    {
        return Err("The downloaded module identity does not match the curated build.".into());
    }
    validate_target(state, cluster_id, pack).await?;
    let base = staging_root()?;
    // An uncancellable task owns create/write/flush and cleans failed writes.
    // Cancellation can leave only a complete verified artifact, never a partial jar.
    tokio::task::spawn_blocking(move || write_staged(&base, metadata.file_name, &bytes))
        .await
        .map_err(|e| e.to_string())?
}

fn staging_root() -> Result<PathBuf, String> {
    Ok(paths::caches_dir()
        .map_err(|e| e.to_string())?
        .join("java-module-downloads"))
}

fn write_staged(base: &Path, file_name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    use std::io::Write;
    let folder = base.join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(base).map_err(|e| e.to_string())?;
    std::fs::create_dir(&folder).map_err(|e| e.to_string())?;
    let path = folder.join(file_name);
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&folder);
        return Err(error.to_string());
    }
    Ok(path)
}

fn staged_directory(base: &Path, path: &Path) -> Result<PathBuf, String> {
    let directory = path.parent().ok_or("Invalid staged path.")?;
    let valid_name = ModulePack::ALL.iter().any(|p| {
        path.file_name()
            .is_some_and(|name| name == p.metadata().file_name)
    });
    if directory.parent() != Some(base)
        || !valid_name
        || !directory
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| uuid::Uuid::parse_str(n).is_ok())
    {
        return Err("Refusing to remove a file outside module staging.".into());
    }
    Ok(directory.to_owned())
}

/// Remove a staged artifact after the ordinary import callback has finished.
/// Only a generated UUID directory and known canonical jar name are accepted.
pub async fn cleanup_staged(path: &Path) -> Result<(), String> {
    let base = staging_root()?;
    let directory = staged_directory(&base, path)?;
    if let Ok(meta) = tokio::fs::symlink_metadata(&directory).await {
        if meta.file_type().is_symlink() {
            return Err("The staging directory changed unexpectedly.".into());
        }
    }
    match tokio::fs::remove_file(path).await {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    let _ = tokio::fs::remove_dir(directory).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom() -> Cluster {
        Cluster {
            id: 1,
            name: "Fixture".into(),
            folder_name: "fixture".into(),
            setting_profile_name: None,
            mc_version: "26.3".into(),
            mc_loader: GameLoader::Fabric,
            mc_loader_version: Some("0.19.5".into()),
            stage: crate::clusters::ClusterStage::Ready,
            created_at: None,
            last_played: None,
            overall_played: Duration::ZERO,
            linked_modpack_hash: None,
            kind: ClusterKind::Modded,
            user_created: true,
            description: None,
            tags: vec![],
            cover_path: None,
            dir_target: DirTarget::Dedicated,
            takes_bundles: false,
        }
    }
    #[test]
    fn compatibility_requires_exact_custom_setup() {
        let base = custom();
        assert!(compatibility(&base, false).is_ok());
        assert!(compatibility(&base, true).is_err());
        let changes: [fn(&mut Cluster); 10] = [
            |c: &mut Cluster| c.kind = ClusterKind::OneClient,
            |c: &mut Cluster| c.kind = ClusterKind::Vanilla,
            |c: &mut Cluster| c.takes_bundles = true,
            |c: &mut Cluster| c.mc_version = "26.2".into(),
            |c: &mut Cluster| c.mc_loader = GameLoader::Vanilla,
            |c: &mut Cluster| c.mc_loader_version = Some("0.19.4".into()),
            |c: &mut Cluster| c.mc_loader_version = None,
            |c: &mut Cluster| c.stage = crate::clusters::ClusterStage::Downloading,
            |c: &mut Cluster| c.linked_modpack_hash = Some("managed".into()),
            |c: &mut Cluster| c.dir_target = DirTarget::Shared(None),
        ];
        for modify in changes {
            let mut c = base.clone();
            modify(&mut c);
            assert!(compatibility(&c, false).is_err());
        }
    }
    #[test]
    fn pinned_hash_rejects_corruption() {
        assert!(
            verify_hash(
                b"abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            )
            .is_ok()
        );
        assert!(
            verify_hash(
                b"abd",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            )
            .is_err()
        );
    }
    #[test]
    fn official_origins_only() {
        for url in [
            "http://meteorclient.com/api/download",
            "https://meteorclient.com.evil.test/a",
            "https://user@github.com/a",
            "https://github.com:444/a",
            "file:///tmp/a",
        ] {
            assert!(!allowed_url(&url.parse().unwrap()), "{url}");
        }
        for pack in ModulePack::ALL {
            assert!(allowed_url(&pack.metadata().source_url.parse().unwrap()));
        }
    }
    #[test]
    fn manifest_conflicts_and_duplicate_variants() {
        let meteor = ModulePack::Meteor;
        for id in [
            "feather",
            "optifabric",
            "origins",
            "morechathistory",
            "meteor-client",
        ] {
            assert!(check_mod(id, Some("1.0.0"), meteor, true).is_err());
        }
        assert!(check_mod("baritone", Some("1.20.0"), ModulePack::Baritone, false).is_err());
        assert!(check_mod("baritone", Some("1.20.0"), meteor, true).is_ok());
        assert!(check_mod("sodium", Some("0.9.0"), meteor, true).is_err());
        assert!(check_mod("sodium", Some("0.9.1"), meteor, true).is_ok());
        assert!(check_mod("sodium", Some("0.9.1-rc.1"), meteor, true).is_err());
        assert!(check_mod("origins", Some("1.0.0"), ModulePack::Baritone, false).is_ok());
        assert!(check_mod("lithium", Some("0.22.1+mc26.3"), meteor, true).is_ok());
        assert!(check_mod("fabric-api", Some("1.0.0"), meteor, true).is_ok());
        assert!(parse_manifest(b"{}").is_err());
        assert!(parse_manifest(br#"{"id":"baritone","version":"1.20.0"}"#).is_ok());
    }
    #[test]
    fn staging_keeps_names_and_never_overwrites() {
        let scratch = polyio::testing::ScratchDir::new("java-module-stage");
        let name = ModulePack::Baritone.metadata().file_name;
        let first = write_staged(scratch.path(), name, b"first").unwrap();
        let second = write_staged(scratch.path(), name, b"second").unwrap();
        assert_ne!(first, second);
        assert_eq!(first.file_name().unwrap(), name);
        assert_eq!(std::fs::read(&first).unwrap(), b"first");
        assert_eq!(std::fs::read(&second).unwrap(), b"second");
        assert!(staged_directory(scratch.path(), &first).is_ok());
        assert!(staged_directory(scratch.path(), &scratch.join(name)).is_err());
        assert!(staged_directory(scratch.path(), &first.with_file_name("unrelated.jar")).is_err());
    }

    async fn jar(entries: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
        let mut writer =
            async_zip::base::write::ZipFileWriter::new(futures_lite::io::Cursor::new(Vec::new()));
        for (name, bytes) in entries {
            writer
                .write_entry_whole(
                    async_zip::ZipEntryBuilder::new(
                        name.to_owned().into(),
                        async_zip::Compression::Stored,
                    ),
                    &bytes,
                )
                .await
                .unwrap();
        }
        writer.close().await.unwrap().into_inner()
    }

    #[tokio::test]
    async fn recursive_manifests_fail_closed_and_find_deep_conflicts() {
        let nested = jar(vec![(
            "fabric.mod.json",
            br#"{"id":"feather","version":"1.0.0"}"#.to_vec(),
        )])
        .await;
        let middle = jar(vec![
            (
                "fabric.mod.json",
                br#"{"id":"middle","version":"1.0.0","jars":[{"file":"deep.jar"}]}"#.to_vec(),
            ),
            ("deep.jar", nested),
        ])
        .await;
        let outer_manifest =
            br#"{"id":"outer","version":"1.0.0","jars":[{"file":"nested.jar"}]}"#.to_vec();
        let outer = jar(vec![
            ("fabric.mod.json", outer_manifest.clone()),
            ("nested.jar", middle),
        ])
        .await;
        let identities = inspect_archive(outer).await.unwrap();
        assert_eq!(identities.len(), 3);
        assert!(
            identities.iter().any(|(id, version)| check_mod(
                id,
                Some(version),
                ModulePack::Meteor,
                true
            )
            .is_err())
        );
        let missing = jar(vec![("fabric.mod.json", outer_manifest.clone())]).await;
        assert!(inspect_archive(missing).await.is_err());
        let corrupt = jar(vec![
            ("fabric.mod.json", outer_manifest),
            ("nested.jar", b"not a jar".to_vec()),
        ])
        .await;
        assert!(inspect_archive(corrupt).await.is_err());
        assert!(declared_jars(&serde_json::json!({"jars":[{"file":"../escape.jar"}]})).is_err());
        assert!(declared_jars(&serde_json::json!({"jars":[{}]})).is_err());
        assert!(declared_jars(&serde_json::json!({"jars":[]})).is_ok());
    }
}
