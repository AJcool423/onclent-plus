//! Bedrock is managed by Windows/Minecraft, independently of Java instances.
//! Native catalog access uses the official CurseForge API and a local user key.
mod installed;
pub use installed::{InstalledPack, installed_packs};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Duration,
};

use futures_util::StreamExt;
use serde::{Deserialize, de::DeserializeOwned};
use sha1::{Digest, Sha1};

const API_ORIGIN: &str = "https://api.curseforge.com";
const PAGE_SIZE: usize = 12;
const MAX_DOWNLOAD: usize = 100 * 1024 * 1024;
const MAX_JSON: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Addon {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub is_bedrock: bool,
    pub file_id: u64,
    pub file_name: String,
    pub allow_distribution: bool,
    pub project_url: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct CatalogPage {
    pub hits: Vec<Addon>,
    #[serde(rename = "totalHits")]
    pub total: usize,
    pub offset: usize,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
    #[serde(default)]
    pagination: Option<Pagination>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pagination {
    total_count: usize,
}

#[derive(Deserialize)]
struct Game {
    id: u64,
    name: String,
    slug: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Category {
    id: u64,
    slug: String,
    #[serde(default)]
    is_class: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    id: u64,
    game_id: u64,
    #[serde(default)]
    class_id: Option<u64>,
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    download_count: f64,
    #[serde(default)]
    authors: Vec<Author>,
    #[serde(default)]
    latest_files: Vec<PackFile>,
    #[serde(default)]
    allow_mod_distribution: Option<bool>,
    #[serde(default)]
    links: Links,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Links {
    #[serde(default)]
    website_url: String,
}

#[derive(Deserialize)]
struct Author {
    name: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PackFile {
    id: u64,
    mod_id: u64,
    file_name: String,
    #[serde(default)]
    is_available: bool,
    file_length: u64,
    #[serde(default)]
    hashes: Vec<FileHash>,
}

#[derive(Clone, Deserialize)]
struct FileHash {
    value: String,
    algo: u8,
}

fn api_key(value: Option<&str>) -> Result<reqwest::header::HeaderValue, String> {
    let key = value.map(str::trim).filter(|s| !s.is_empty()).ok_or(
        "Enter an approved CurseForge third-party API key to browse Bedrock add-ons. It is stored in local OneClient settings and sent only to api.curseforge.com.",
    )?;
    let mut header = reqwest::header::HeaderValue::from_str(key)
        .map_err(|_| "The API key contains unsupported characters.")?;
    header.set_sensitive(true);
    Ok(header)
}

fn api_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("Onclent-Plus/0.1 (Bedrock add-on integration)")
        .timeout(Duration::from_secs(60))
        // A key is attached only to individual requests to this exact origin.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Could not initialize the CurseForge API connection.".into())
}

fn allowed_download_url(url: &reqwest::Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && (host == "forgecdn.net" || host.ends_with(".forgecdn.net"))
}

fn download_client() -> Result<reqwest::Client, String> {
    // This independent client has no API key, cookies or authorization headers.
    reqwest::Client::builder()
        .user_agent("Onclent-Plus/0.1 (Bedrock add-on integration)")
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                attempt.error("Too many download redirects")
            } else if allowed_download_url(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("Provider redirected to an unsupported download host")
            }
        }))
        .build()
        .map_err(|_| "Could not initialize the add-on download connection.".into())
}

async fn request<T: DeserializeOwned>(
    client: &reqwest::Client,
    key: &reqwest::header::HeaderValue,
    path: &str,
    query: &[(&str, String)],
) -> Result<Envelope<T>, String> {
    let response = client
        .get(format!("{API_ORIGIN}/v1/{path}"))
        .header("x-api-key", key.clone())
        .query(query)
        .send()
        .await
        .map_err(|_| "Could not contact CurseForge. Check your connection and try again.")?;
    let bytes = bounded_body(response, MAX_JSON).await?;
    parse_response(&bytes)
}

fn parse_response<T: DeserializeOwned>(bytes: &[u8]) -> Result<Envelope<T>, String> {
    serde_json::from_slice(bytes).map_err(|_| {
        "CurseForge returned an unsupported API response. No file was imported.".into()
    })
}

fn bedrock_game(games: &[Game]) -> Option<u64> {
    games
        .iter()
        .find(|game| {
            game.id > 0
                && (game.slug.eq_ignore_ascii_case("minecraft-bedrock")
                    || game.name.eq_ignore_ascii_case("Minecraft Bedrock"))
        })
        .map(|game| game.id)
}

async fn game_id(
    client: &reqwest::Client,
    key: &reqwest::header::HeaderValue,
) -> Result<u64, String> {
    for index in (0..1000).step_by(50) {
        let response: Envelope<Vec<Game>> = request(
            client,
            key,
            "games",
            &[("index", index.to_string()), ("pageSize", "50".into())],
        )
        .await?;
        if let Some(id) = bedrock_game(&response.data) {
            return Ok(id);
        }
        if response.data.len() < 50
            || response
                .pagination
                .is_some_and(|p| index + 50 >= p.total_count)
        {
            break;
        }
    }
    Err("This API key does not expose Minecraft Bedrock. CurseForge must approve Bedrock access for this third-party integration.".into())
}

fn supported_classes(categories: &[Category]) -> HashSet<u64> {
    categories
        .iter()
        .filter(|category| {
            category.is_class
                && matches!(
                    category.slug.as_str(),
                    "addons"
                        | "add-ons"
                        | "resource-packs"
                        | "texture-packs"
                        | "behavior-packs"
                        | "behaviour-packs"
                )
        })
        .map(|category| category.id)
        .collect()
}

async fn classes(
    client: &reqwest::Client,
    key: &reqwest::header::HeaderValue,
    game: u64,
) -> Result<HashSet<u64>, String> {
    let response: Envelope<Vec<Category>> =
        request(client, key, "categories", &[("gameId", game.to_string())]).await?;
    let classes = supported_classes(&response.data);
    if classes.is_empty() {
        return Err(
            "CurseForge did not expose supported Bedrock add-on categories for this key.".into(),
        );
    }
    Ok(classes)
}

fn pack_extension(name: &str) -> Option<&'static str> {
    match Path::new(name)
        .extension()?
        .to_str()?
        .to_ascii_lowercase()
        .as_str()
    {
        "mcpack" => Some("mcpack"),
        "mcaddon" => Some("mcaddon"),
        _ => None,
    }
}

fn supported_file(file: &PackFile, project: u64) -> bool {
    file.id > 0
        && file.mod_id == project
        && file.is_available
        && file.file_length > 0
        && file.file_length <= MAX_DOWNLOAD as u64
        && pack_extension(&file.file_name).is_some()
}

fn project_page(address: &str) -> String {
    if let Ok(url) = reqwest::Url::parse(address) {
        if url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && matches!(
                url.host_str(),
                Some("www.curseforge.com" | "curseforge.com")
            )
            && url.port_or_known_default() == Some(443)
            && url.path().starts_with("/minecraft-bedrock/")
        {
            return url.to_string();
        }
    }
    "https://www.curseforge.com/minecraft-bedrock".into()
}

fn project_to_addon(project: Project, game: u64, classes: &HashSet<u64>) -> Option<Addon> {
    if project.game_id != game || !project.class_id.is_some_and(|id| classes.contains(&id)) {
        return None;
    }
    let file = project
        .latest_files
        .iter()
        .filter(|file| supported_file(file, project.id))
        .max_by_key(|file| file.id)?;
    Some(Addon {
        id: project.id.to_string(),
        title: project.name,
        description: project.summary,
        author: project
            .authors
            .into_iter()
            .map(|author| author.name)
            .collect::<Vec<_>>()
            .join(", "),
        downloads: project.download_count.max(0.0) as u64,
        is_bedrock: true,
        file_id: file.id,
        file_name: file.file_name.clone(),
        allow_distribution: project.allow_mod_distribution != Some(false),
        project_url: project_page(&project.links.website_url),
    })
}

/// Search only the official Bedrock catalog. The key is never persisted here.
pub async fn search(query: &str, page: usize, key: Option<&str>) -> Result<CatalogPage, String> {
    let key = api_key(key)?;
    let offset = page
        .checked_mul(PAGE_SIZE)
        .filter(|index| *index <= 10000 - PAGE_SIZE)
        .ok_or("The CurseForge search pagination limit has been reached.")?;
    let client = api_client()?;
    let game = game_id(&client, &key).await?;
    let classes = classes(&client, &key, game).await?;
    let response: Envelope<Vec<Project>> = request(
        &client,
        &key,
        "mods/search",
        &[
            ("gameId", game.to_string()),
            ("searchFilter", query.trim().chars().take(256).collect()),
            ("index", offset.to_string()),
            ("pageSize", PAGE_SIZE.to_string()),
            ("sortField", "6".into()),
            ("sortOrder", "desc".into()),
        ],
    )
    .await?;
    let total = response
        .pagination
        .map_or(offset + response.data.len(), |page| page.total_count);
    let hits = response
        .data
        .into_iter()
        .filter_map(|project| project_to_addon(project, game, &classes))
        .take(PAGE_SIZE)
        .collect();
    // Total/offset describe the provider page; unsupported files are filtered locally.
    Ok(CatalogPage {
        hits,
        total,
        offset,
    })
}

async fn bounded_body(response: reqwest::Response, limit: usize) -> Result<Vec<u8>, String> {
    let status = response.status();
    if !status.is_success() {
        return Err(match status.as_u16() {
            401 | 403 => "CurseForge rejected this key or its permissions. Use an approved third-party API key with Bedrock access; a studios console key may not have that permission.".into(),
            429 => "CurseForge is rate limiting requests. Please try again later.".into(),
            _ => format!("The provider request failed (HTTP {}). No file was imported.", status.as_u16()),
        });
    }
    if response
        .content_length()
        .is_some_and(|len| len > limit as u64)
    {
        return Err("The provider response exceeds the download size limit.".into());
    }
    let mut bytes = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk =
            chunk.map_err(|_| "The provider response was interrupted. Please try again.")?;
        if bytes.len().saturating_add(chunk.len()) > limit {
            return Err("The provider response exceeds the download size limit.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Download only on an explicit click. Minecraft owns the final import/activation.
pub async fn download(addon: &Addon, key: Option<&str>) -> Result<PathBuf, String> {
    let id = validate_addon(addon)?;
    let key = api_key(key)?;
    let client = api_client()?;
    let game = game_id(&client, &key).await?;
    let classes = classes(&client, &key, game).await?;
    // Re-read provider metadata; stale UI state cannot override distribution policy.
    let project: Project = request(&client, &key, &format!("mods/{id}"), &[])
        .await?
        .data;
    if project.id != id
        || project.game_id != game
        || !project.class_id.is_some_and(|id| classes.contains(&id))
    {
        return Err("CurseForge did not confirm this as a supported Bedrock add-on.".into());
    }
    if project.allow_mod_distribution == Some(false) {
        return Err("The author has disabled third-party distribution. Open the project on CurseForge to download it manually.".into());
    }
    let file: PackFile = request(
        &client,
        &key,
        &format!("mods/{id}/files/{}", addon.file_id),
        &[],
    )
    .await?
    .data;
    if file.id != addon.file_id || !supported_file(&file, id) {
        return Err(
            "This file is unavailable or is not a supported .mcpack/.mcaddon add-on.".into(),
        );
    }
    let url: Option<String> = request(
        &client,
        &key,
        &format!("mods/{id}/files/{}/download-url", file.id),
        &[],
    )
    .await?
    .data;
    let url = url.ok_or("CurseForge did not permit this file's download. Open the project page to download it manually.")?;
    let url = reqwest::Url::parse(&url)
        .map_err(|_| "CurseForge returned an invalid download address.")?;
    if !allowed_download_url(&url) {
        return Err(
            "CurseForge returned an unsupported download host. No file was imported.".into(),
        );
    }
    let response = download_client()?
        .get(url)
        .send()
        .await
        .map_err(|_| "The add-on download failed or redirected to an unsupported host.")?;
    let bytes = bounded_body(response, MAX_DOWNLOAD).await?;
    if bytes.len() as u64 != file.file_length {
        return Err("The downloaded add-on size does not match CurseForge's file metadata.".into());
    }
    for hash in file.hashes.iter().filter(|hash| hash.algo == 1) {
        let actual: String = Sha1::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if !actual.eq_ignore_ascii_case(&hash.value) {
            return Err("The downloaded add-on failed CurseForge's SHA-1 integrity check.".into());
        }
    }
    save_pack(
        &bytes,
        pack_extension(&file.file_name).ok_or("Unsupported Bedrock file extension.")?,
    )
    .await
}

fn validate_addon(addon: &Addon) -> Result<u64, String> {
    if !addon.allow_distribution {
        return Err("The author has disabled third-party distribution. Open the project on CurseForge to download it manually.".into());
    }
    let id = addon.id.parse::<u64>().ok().filter(|id| *id > 0);
    if !addon.is_bedrock
        || addon.file_id == 0
        || pack_extension(&addon.file_name).is_none()
        || id.is_none()
    {
        return Err("This item is not a valid Bedrock .mcpack/.mcaddon add-on.".into());
    }
    Ok(id.unwrap())
}

/// Stage a local pack in managed storage after validation. Never execute the raw path.
/// Call `import_pack` with the returned path to hand it to Minecraft explicitly.
pub async fn import_local(path: &Path) -> Result<PathBuf, String> {
    let extension = pack_extension(
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default(),
    )
    .ok_or(
        "Choose a .mcpack or .mcaddon file. Worlds, ZIPs and executable files are not supported.",
    )?;
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|_| "Could not open the selected add-on file.")?;
    let metadata = file
        .metadata()
        .await
        .map_err(|_| "Could not read the selected file's metadata.")?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_DOWNLOAD as u64 {
        return Err("Choose a regular add-on file smaller than 100 MiB.".into());
    }
    use tokio::io::AsyncReadExt;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    (&mut file)
        .take(MAX_DOWNLOAD as u64 + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| "Could not read the selected add-on file.")?;
    if bytes.len() > MAX_DOWNLOAD {
        return Err("The selected file exceeds the 100 MiB download size limit.".into());
    }
    save_pack(&bytes, extension).await
}

fn downloads_folder() -> Result<PathBuf, String> {
    let base = directories::BaseDirs::new().ok_or("Could not find local application storage.")?;
    Ok(base
        .data_local_dir()
        .join("OneClient")
        .join("bedrock-downloads"))
}

async fn save_pack(bytes: &[u8], extension: &str) -> Result<PathBuf, String> {
    if !matches!(extension, "mcpack" | "mcaddon") || bytes.len() > MAX_DOWNLOAD {
        return Err("Unsupported Bedrock file format or size.".into());
    }
    validate_pack(&bytes).await?;
    let folder = downloads_folder()?;
    tokio::fs::create_dir_all(&folder)
        .await
        .map_err(|e| e.to_string())?;
    // Never trust a remote filename or overwrite an existing user file.
    let path = folder.join(format!("{}.{}", uuid::Uuid::new_v4(), extension));
    use tokio::io::AsyncWriteExt;
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .await
        .map_err(|e| e.to_string())?;
    let write_result = async {
        file.write_all(&bytes).await?;
        file.flush().await
    }
    .await;
    if let Err(err) = write_result {
        drop(file);
        let _ = tokio::fs::remove_file(&path).await;
        return Err(err.to_string());
    }
    drop(file);
    Ok(path)
}

/// Apply the same validation and staging rules to bundled packs as user imports.
pub async fn stage_embedded_pack(bytes: &[u8], extension: &str) -> Result<PathBuf, String> {
    save_pack(bytes, extension).await
}

async fn validate_pack(bytes: &[u8]) -> Result<(), String> {
    let reader =
        async_zip::base::read::seek::ZipFileReader::new(futures_lite::io::Cursor::new(bytes))
            .await
            .map_err(|_| "The download is not a valid Bedrock ZIP archive.")?;
    let entries = reader.file().entries();
    if entries.len() > 10000 {
        return Err("Pack contains too many files.".into());
    }
    let mut size = 0u64;
    let mut has_pack = false;
    for entry in entries {
        let name = entry
            .filename()
            .as_str()
            .map_err(|_| "Invalid pack filename.")?;
        if !safe_entry(name) {
            return Err("Pack contains an unsafe file path.".into());
        }
        size = size.saturating_add(entry.uncompressed_size());
        let name = name.to_ascii_lowercase();
        has_pack |= name == "manifest.json"
            || name.ends_with("/manifest.json")
            || name.ends_with(".mcpack");
    }
    if !has_pack || size > 512 * 1024 * 1024 {
        return Err("Pack is missing its manifest or exceeds the unpacked size limit.".into());
    }
    Ok(())
}

fn safe_entry(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['/', '\\'])
        && !name.contains(':')
        && !name.split(['/', '\\']).any(|part| part == "..")
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Installation {
    pub name: String,
    pub aumid: String,
}

/// Shared by the native tab and the local integration check.
pub fn launch(installation: &Installation) -> Result<(), String> {
    open::that_detached(format!("shell:AppsFolder\\{}", installation.aumid))
        .map_err(|error| error.to_string())
}

/// Send the validated pack to release Minecraft (or Preview if it is the only edition).
/// A successful handoff is not proof that Minecraft accepted the pack.
pub fn import_pack(path: &std::path::Path) -> Result<(), String> {
    if pack_extension(
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default(),
    )
    .is_none()
    {
        return Err("Only a validated .mcpack/.mcaddon file can be imported.".into());
    }
    let path = path
        .canonicalize()
        .map_err(|_| "The staged add-on file no longer exists.")?;
    let folder = downloads_folder()?
        .canonicalize()
        .map_err(|_| "The add-on staging folder does not exist.")?;
    if path.parent() != Some(folder.as_path())
        || !path.is_file()
        || pack_extension(
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default(),
        )
        .is_none()
    {
        return Err("Choose a local file with Import first so it can be validated before opening Minecraft.".into());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // Cold application activation targets release explicitly when both editions exist.
        // Pass the path as data: no user-controlled string is evaluated as PowerShell.
        let output = std::process::Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("bedrock_import.ps1"),
            ])
            .env("ONCLENT_BEDROCK_IMPORT_PATH", &path)
            .output()
            .map_err(|error| format!("Could not start Minecraft pack import: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "Minecraft could not accept the pack: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Bedrock pack importing requires Windows.".into())
    }
}

/// Read Windows package registration, including current GDK installations.
pub async fn installations() -> Result<Vec<Installation>, String> {
    #[cfg(target_os = "windows")]
    {
        let output = tokio::process::Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-Command", r#"
$ErrorActionPreference='Stop'
$items=@(Get-AppxPackage | Where-Object { $_.Name -in @('Microsoft.MinecraftUWP','Microsoft.MinecraftWindowsBeta') } | ForEach-Object {
  $package=$_; $manifest=Get-AppxPackageManifest $package
  foreach($app in $manifest.Package.Applications.Application) {
    [pscustomobject]@{name=$(if($package.Name -eq 'Microsoft.MinecraftWindowsBeta'){'Minecraft Preview'}else{'Minecraft for Windows'});aumid=($package.PackageFamilyName+'!'+$app.Id)}
  }
})
ConvertTo-Json -InputObject $items -Compress
"#]).output().await.map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err("Could not read installed Minecraft packages.".into());
        }
        serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Bedrock launching and pack import currently require Windows.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture_project(game: u64, class: u64, extension: &str, allowed: bool) -> Project {
        serde_json::from_value(json!({
            "id": 123, "gameId": game, "classId": class,
            "name": "Fixture add-on", "summary": "A Bedrock pack", "downloadCount": 42,
            "authors": [{"name": "Example author"}], "allowModDistribution": allowed,
            "links": {"websiteUrl": "https://www.curseforge.com/minecraft-bedrock/addons/example"},
            "latestFiles": [{"id": 456, "modId": 123, "fileName": format!("example.{extension}"),
                "isAvailable": true, "fileLength": 120, "hashes": []}]
        }))
        .unwrap()
    }

    #[test]
    fn parses_official_envelopes_and_identifies_only_bedrock() {
        let response: Envelope<Vec<Game>> = parse_response(br#"{"data":[{"id":432,"name":"Minecraft","slug":"minecraft"},{"id":99,"name":"Minecraft Bedrock","slug":"minecraft-bedrock"}],"pagination":{"totalCount":2}}"#).unwrap();
        assert_eq!(bedrock_game(&response.data), Some(99));
        assert_eq!(bedrock_game(&response.data[..1]), None);
        let wrong: Envelope<Vec<Game>> = parse_response(br#"{"data":[{"id":1,"name":"Minecraft Bedrock Tools","slug":"minecraft-bedrock-tools"}]}"#).unwrap();
        assert_eq!(bedrock_game(&wrong.data), None);
        assert!(parse_response::<Vec<Game>>(br#"{"result":{"data":[]}}"#).is_err());
    }

    #[test]
    fn filters_java_maps_unavailable_files_and_unsupported_formats() {
        let classes = HashSet::from([10]);
        assert!(project_to_addon(fixture_project(99, 10, "mcaddon", true), 99, &classes).is_some());
        assert!(project_to_addon(fixture_project(99, 10, "MCPACK", true), 99, &classes).is_some());
        assert!(
            project_to_addon(fixture_project(432, 10, "mcaddon", true), 99, &classes).is_none()
        );
        assert!(project_to_addon(fixture_project(99, 20, "mcaddon", true), 99, &classes).is_none());
        for extension in ["jar", "exe", "zip", "mcworld", "mctemplate", "mcaddon.exe"] {
            assert!(
                project_to_addon(fixture_project(99, 10, extension, true), 99, &classes).is_none()
            );
        }
        let mut unavailable = fixture_project(99, 10, "mcaddon", true);
        unavailable.latest_files[0].is_available = false;
        assert!(project_to_addon(unavailable, 99, &classes).is_none());
        let mut oversized = fixture_project(99, 10, "mcaddon", true);
        oversized.latest_files[0].file_length = MAX_DOWNLOAD as u64 + 1;
        assert!(project_to_addon(oversized, 99, &classes).is_none());
    }

    #[test]
    fn discovers_supported_classes_without_assuming_java_category_ids() {
        let categories: Vec<Category> = serde_json::from_value(json!([
            {"id": 100, "slug": "addons", "isClass": true},
            {"id": 101, "slug": "maps", "isClass": true},
            {"id": 102, "slug": "addons", "isClass": false},
            {"id": 103, "slug": "resource-packs", "isClass": true}
        ]))
        .unwrap();
        assert_eq!(supported_classes(&categories), HashSet::from([100, 103]));
    }

    #[tokio::test]
    async fn blocks_distribution_before_key_or_network_access() {
        let addon = project_to_addon(
            fixture_project(99, 10, "mcaddon", false),
            99,
            &HashSet::from([10]),
        )
        .unwrap();
        assert!(!addon.allow_distribution);
        let error = download(&addon, None).await.unwrap_err();
        assert!(error.contains("disabled third-party distribution"));
        assert!(
            search("fixture", 0, None)
                .await
                .unwrap_err()
                .contains("approved CurseForge")
        );
        assert!(
            import_local(Path::new("anything.exe"))
                .await
                .unwrap_err()
                .contains(".mcpack")
        );
    }

    #[test]
    fn accepts_only_https_forgecdn_without_credentials() {
        for address in [
            "https://edge.forgecdn.net/files/1/2/a.mcpack",
            "https://mediafilez.forgecdn.net/files/1/2/a.mcaddon",
        ] {
            assert!(allowed_download_url(&reqwest::Url::parse(address).unwrap()));
        }
        for address in [
            "http://edge.forgecdn.net/a",
            "https://forgecdn.net.evil.example/a",
            "https://evilforgecdn.net/a",
            "https://user:secret@edge.forgecdn.net/a",
            "https://edge.forgecdn.net:8443/a",
            "https://api.curseforge.com/a",
            "file:///C:/pack.mcaddon",
        ] {
            assert!(
                !allowed_download_url(&reqwest::Url::parse(address).unwrap()),
                "{address}"
            );
        }
        let error = api_key(Some("secret\nvalue")).unwrap_err();
        assert!(!error.contains("secret"));
    }

    // A tiny uncompressed ZIP fixture avoids network access or test-side installers.
    fn pack_fixture(name: &str, body: &[u8]) -> Vec<u8> {
        let mut crc = !0u32;
        for byte in body {
            crc ^= *byte as u32;
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb88320u32 & 0u32.wrapping_sub(crc & 1));
            }
        }
        let crc = !crc;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0x04034b50u32.to_le_bytes());
        for value in [20u16, 0, 0, 0, 0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for value in [crc, body.len() as u32, body.len() as u32] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(name.as_bytes());
        bytes.extend_from_slice(body);
        let central_start = bytes.len() as u32;
        bytes.extend_from_slice(&0x02014b50u32.to_le_bytes());
        for value in [20u16, 20, 0, 0, 0, 0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for value in [crc, body.len() as u32, body.len() as u32] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for value in [name.len() as u16, 0, 0, 0, 0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(name.as_bytes());
        let central_size = bytes.len() as u32 - central_start;
        bytes.extend_from_slice(&0x06054b50u32.to_le_bytes());
        for value in [0u16, 0, 1, 1] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&central_size.to_le_bytes());
        bytes.extend_from_slice(&central_start.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes
    }

    #[tokio::test]
    async fn validates_offline_sample_and_rejects_unsafe_or_missing_manifest() {
        let manifest = br#"{"format_version":2,"header":{"name":"Offline sample","description":"Test fixture","uuid":"f79b692e-adc7-4a2a-a110-e1e9ca85c5aa","version":[1,0,0],"min_engine_version":[1,21,0]},"modules":[{"type":"resources","uuid":"933878b0-42b4-4dfe-b425-e2f9fb318933","version":[1,0,0]}]}"#;
        assert!(
            validate_pack(&pack_fixture("manifest.json", manifest))
                .await
                .is_ok()
        );
        assert!(
            validate_pack(&pack_fixture("../manifest.json", manifest))
                .await
                .is_err()
        );
        assert!(
            validate_pack(&pack_fixture("README.txt", b"not a pack"))
                .await
                .is_err()
        );
    }
    #[test]
    fn rejects_archive_traversal_and_drive_paths() {
        for name in [
            "../manifest.json",
            "a/../../b",
            "C:\\pack.json",
            "/pack.json",
            "\\\\server\\pack",
        ] {
            assert!(!safe_entry(name), "{name}");
        }
        assert!(safe_entry("behavior_pack/manifest.json"));
    }
    #[tokio::test]
    async fn rejects_html_downloads() {
        assert!(validate_pack(b"<html>Sign in</html>").await.is_err());
    }

    #[tokio::test]
    async fn rejects_corrupted_embedded_pack_before_staging() {
        assert!(
            stage_embedded_pack(b"corrupted bundled pack", "mcpack")
                .await
                .is_err()
        );
        assert!(
            stage_embedded_pack(b"not an executable", "exe")
                .await
                .is_err()
        );
    }
}
