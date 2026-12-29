//! ME-only update channel. The signing private key never belongs in this repository.
use hbb_common::{
    anyhow::anyhow, bail, log, tokio,
    sodiumoxide::{self, crypto::sign::{verify_detached, PublicKey, Signature}},
    ResultType,
};
use serde_derive::Deserialize;
use std::{io::Read, path::PathBuf, sync::Mutex, time::Duration};

const API: &str = "https://api.github.com/repos/Xcorpiao/MERemote/releases/latest";
const BASE: &str = "https://github.com/Xcorpiao/MERemote/releases/download";
pub const VERSION: &str = "0.7.0";
const MAX_METADATA: u64 = 128 * 1024;
const MAX_INSTALLER: u64 = 512 * 1024 * 1024;
static OPERATION: Mutex<()> = Mutex::new(());

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

#[derive(Deserialize)]
struct Manifest {
    schema: u32,
    version: String,
    notes: String,
    artifacts: Vec<Artifact>,
}

#[derive(Deserialize)]
struct Artifact {
    name: String,
    size: u64,
    sha256: String,
}

fn version(value: &str) -> ResultType<[u32; 3]> {
    let parts: Vec<_> = value.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) || (p.len() > 1 && p.starts_with('0'))) {
        bail!("Invalid ME version");
    }
    Ok([parts[0].parse()?, parts[1].parse()?, parts[2].parse()?])
}

fn signing_key() -> ResultType<PublicKey> {
    let encoded = option_env!("ME_UPDATE_PUBLIC_KEY").unwrap_or_default();
    let bytes = hex::decode(encoded).map_err(|_| anyhow!("Invalid ME update public key"))?;
    PublicKey::from_slice(&bytes).ok_or_else(|| anyhow!("ME update signing key is not configured"))
}

fn get_bytes(url: &str, limit: u64) -> ResultType<Vec<u8>> {
    let client = crate::hbbs_http::create_http_client_with_url_strict(url)?;
    let mut response = client.get(url).header("User-Agent", "ME-Remote-Update").timeout(Duration::from_secs(30)).send()?;
    if !response.status().is_success() {
        bail!("Update service: HTTP {}", response.status());
    }
    let mut bytes = Vec::new();
    response.by_ref().take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        bail!("Update metadata exceeds size limit");
    }
    Ok(bytes)
}

fn verified_manifest(bytes: &[u8], signature: &[u8], key: &PublicKey, expected: &str) -> ResultType<Manifest> {
    sodiumoxide::init().map_err(|_| anyhow!("Unable to initialize signature verification"))?;
    let raw: [u8; 64] = hex::decode(std::str::from_utf8(signature)?.trim())?.try_into().map_err(|_| anyhow!("Invalid ME signature length"))?;
    let sig = Signature::from_bytes(&raw).map_err(|_| anyhow!("Invalid ME signature"))?;
    if !verify_detached(&sig, bytes, key) {
        bail!("ME update signature verification failed");
    }
    let manifest: Manifest = serde_json::from_slice(bytes)?;
    if manifest.schema != 1 || manifest.version != expected || version(&manifest.version)? <= version(VERSION)? || manifest.notes.len() > 8000 {
        bail!("Invalid or outdated ME update manifest");
    }
    Ok(manifest)
}

fn latest() -> ResultType<Option<Manifest>> {
    let client = crate::hbbs_http::create_http_client_with_url_strict(API)?;
    let response = client.get(API).header("User-Agent", "ME-Remote-Update").timeout(Duration::from_secs(30)).send()?;
    if response.status().as_u16() == 404 {
        return Ok(None);
    }
    if !response.status().is_success() {
        bail!("ME release service: HTTP {}", response.status());
    }
    let mut bytes = Vec::new();
    response.take(MAX_METADATA + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_METADATA {
        bail!("ME release response exceeds size limit");
    }
    let release: Release = serde_json::from_slice(&bytes)?;
    if release.draft || release.prerelease {
        bail!("Not a stable ME release");
    }
    let tag = release.tag_name;
    let v = tag.strip_prefix('v').ok_or_else(|| anyhow!("Invalid ME tag"))?;
    if version(v)? <= version(VERSION)? {
        return Ok(None);
    }
    // No ME key means no update can ever be accepted.
    let key = signing_key()?;
    let prefix = format!("{BASE}/{tag}");
    let bytes = get_bytes(&format!("{prefix}/me-update.json"), MAX_METADATA)?;
    let sig = get_bytes(&format!("{prefix}/me-update.json.sig"), 1024)?;
    Ok(Some(verified_manifest(&bytes, &sig, &key, v)?))
}

fn selection(manifest: &Manifest, extension: &str) -> ResultType<(String, u64, String)> {
    let name = format!("ME-Remote-v{}-x86_64.{extension}", manifest.version);
    let mut matches = manifest.artifacts.iter().filter(|a| a.name == name);
    let a = matches.next().ok_or_else(|| anyhow!("ME installer missing from manifest"))?;
    if matches.next().is_some() || a.size == 0 || a.size > MAX_INSTALLER ||
        a.sha256.len() != 64 || !a.sha256.bytes().all(|c| c.is_ascii_hexdigit()) {
        bail!("Invalid ME installer metadata");
    }
    Ok((format!("{BASE}/v{}/{}", manifest.version, name), a.size, a.sha256.clone()))
}

#[tokio::main(flavor = "current_thread")]
async fn incoming_idle() -> ResultType<bool> {
    use crate::ipc::{connect, Data};
    let mut conn = connect(1000, "").await?;
    conn.send(&Data::HasNoActiveConns(None)).await?;
    match conn.next_timeout(1000).await? {
        Some(Data::HasNoActiveConns(Some(idle))) => Ok(idle),
        _ => bail!("Unable to confirm active connection state"),
    }
}

fn ensure_idle() -> ResultType<()> {
    if !super::has_no_active_conns() || !incoming_idle()? {
        bail!("Remote session active; wait until all sessions end");
    }
    Ok(())
}

fn download_path(name: &str) -> ResultType<PathBuf> {
    // A random private staging directory avoids replacing an existing executable.
    let directory = std::env::temp_dir().join(format!("ME-Update-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory)?;
    Ok(directory.join(name))
}

fn update_msi() -> ResultType<bool> {
    if !crate::platform::is_cur_exe_the_installed() { return Ok(false); }
    if !crate::platform::is_msi_installed()? { bail!("Non-MSI installations must be updated manually"); }
    Ok(true)
}

fn check() -> ResultType<serde_json::Value> {
    if let Some(m) = latest()? {
        let extension = if update_msi()? { "msi" } else { "exe" };
        selection(&m, extension)?;
        Ok(serde_json::json!({"status":"available", "version":m.version, "notes":m.notes, "format":extension}))
    } else {
        Ok(serde_json::json!({"status":"current"}))
    }
}

fn apply(approved_version: &str, mode: &str) -> ResultType<serde_json::Value> {
    ensure_idle()?;
    let m = latest()?.ok_or_else(|| anyhow!("No newer ME version"))?;
    if m.version != approved_version {
        bail!("The available version changed; please check again");
    }
    let installed = update_msi()?;
    let extension = if installed { "msi" } else { "exe" };
    if mode != extension {
        bail!("Installation type changed; please check again");
    }
    let (url, size, hash) = selection(&m, extension)?;
    let name = format!("ME-Remote-v{}-x86_64.{extension}", m.version);
    let path = download_path(&name)?;
    if let Err(err) = super::download::ensure_verified_update_artifact(&url, &path, size, &hash) {
        super::remove_update_file(&path);
        return Err(err);
    }
    ensure_idle()?;
    if installed {
        let file = path.to_str().ok_or_else(|| anyhow!("Invalid installer path"))?;
        let result = crate::platform::update_to_verified(file, &hash, size);
        super::remove_update_file(&path);
        result?;
        Ok(serde_json::json!({"status":"installed"}))
    } else {
        // The self-extracting wrapper may still be running. Never overwrite it
        // or start another server; offer the verified replacement to the user.
        Ok(serde_json::json!({"status":"portable", "path":path}))
    }
}

pub fn request(key: &str) -> String {
    let result = (|| -> ResultType<serde_json::Value> {
        let _guard = OPERATION.try_lock().map_err(|_| anyhow!("ME update already running"))?;
        if key == "me-update-check" {
            check()
        } else if let Some(args) = key.strip_prefix("me-update-apply:") {
            let (version, mode): (String, String) = serde_json::from_str(args)?;
            apply(&version, &mode)
        } else {
            bail!("Unsupported ME update request");
        }
    })();
    match result {
        Ok(value) => value.to_string(),
        Err(error) => {
            log::warn!("ME Update: {error}");
            serde_json::json!({"status":"error", "message":error.to_string()}).to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hbb_common::sodiumoxide::crypto::sign::{gen_keypair, sign_detached};

    #[test]
    fn version_order_and_validation() {
        assert!(version("0.10.0").unwrap() > version("0.7.0").unwrap());
        assert!(version("0.07.0").is_err());
        assert!(version("0.7.1-beta").is_err());
    }

    #[test]
    fn signed_manifest_rejects_tampering_and_downgrade() {
        sodiumoxide::init().unwrap();
        let (public, private) = gen_keypair();
        let bytes = br#"{"schema":1,"version":"0.8.0","notes":"teste","artifacts":[]}"#;
        let sig = hex::encode(sign_detached(bytes, &private).to_bytes());
        assert!(verified_manifest(bytes, sig.as_bytes(), &public, "0.8.0").is_ok());
        assert!(verified_manifest(bytes, sig.as_bytes(), &public, "0.7.0").is_err());
        assert!(verified_manifest(b"{}", sig.as_bytes(), &public, "0.8.0").is_err());
    }
}
