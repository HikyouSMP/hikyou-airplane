//! Player skins for group icons. Only Mojang's session server and texture host are contacted,
//! so player UUIDs are not shared with third-party avatar services. Only projected graphics leave Rust.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

const MAX_PROFILE: usize = 64 * 1024;
const MAX_SKIN: usize = 64 * 1024;
const CACHE_LIMIT: usize = 256;

#[derive(Clone)]
struct Skin {
    head: String,
    png: std::sync::Arc<[u8]>,
}

fn cache() -> &'static Mutex<HashMap<String, Skin>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Skin>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Deserialize)]
struct Profile {
    properties: Vec<Property>,
}
#[derive(Deserialize)]
struct Property {
    name: String,
    value: String,
}
#[derive(Deserialize)]
struct Textures {
    textures: TextureSet,
}
#[derive(Deserialize)]
struct TextureSet {
    #[serde(rename = "SKIN")]
    skin: Option<Texture>,
}
#[derive(Deserialize)]
struct Texture {
    url: String,
}

async fn bytes(client: &reqwest::Client, url: &str, max: usize) -> Result<Vec<u8>, String> {
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("skin_unreachable: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("skin_http_{}", response.status().as_u16()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "skin_unreachable")? {
        if chunk.len() > max - body.len() {
            return Err("skin_too_large".into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Accepts only a PNG whose header declares a 64×64 or 64×32 skin. Decoding stays in the WebView.
fn check_skin_png(png: &[u8]) -> Result<(), String> {
    let header_ok = png.len() >= 24
        && png.starts_with(b"\x89PNG\r\n\x1a\n")
        && png.get(12..16) == Some(b"IHDR".as_slice());
    if !header_ok {
        return Err("skin_not_png".into());
    }
    let dim = |range: std::ops::Range<usize>| {
        png.get(range)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .map(u32::from_be_bytes)
            .ok_or_else(|| "skin_not_png".to_string())
    };
    let (width, height) = (dim(16..20)?, dim(20..24)?);
    if width == 64 && (height == 64 || height == 32) {
        Ok(())
    } else {
        Err("skin_unsupported_size".into())
    }
}

/// Returns a projected head as a PNG data URL, or `None` when the player
/// has no custom skin. Errors mean "could not check"; callers show initials either way.
pub async fn skin_data_url(uuid: &str) -> Result<Option<String>, String> {
    Ok(fetch(uuid).await?.map(|s| s.head))
}

pub async fn ticket(uuid: &str) -> Result<String, String> {
    let skin = fetch(uuid).await?.ok_or("skin_missing")?;
    crate::core::skin_head::ticket(&skin.png)
}

async fn fetch(uuid: &str) -> Result<Option<Skin>, String> {
    let compact = uuid::Uuid::parse_str(uuid)
        .map_err(|_| "invalid_player_uuid")?
        .simple()
        .to_string();
    if let Ok(cached) = cache().lock()
        && let Some(hit) = cached.get(&compact)
    {
        return Ok(Some(hit.clone()));
    }
    let client = crate::http::builder()?
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("http_client_failed: {e}"))?;
    let profile = bytes(
        &client,
        &format!("https://sessionserver.mojang.com/session/minecraft/profile/{compact}"),
        MAX_PROFILE,
    )
    .await?;
    let profile: Profile = serde_json::from_slice(&profile).map_err(|_| "skin_profile_invalid")?;
    let Some(encoded) = profile
        .properties
        .into_iter()
        .find(|p| p.name == "textures")
        .map(|p| p.value)
    else {
        return Ok(None);
    };
    let decoded = STANDARD
        .decode(encoded.as_bytes())
        .map_err(|_| "skin_profile_invalid")?;
    let textures: Textures =
        serde_json::from_slice(&decoded).map_err(|_| "skin_profile_invalid")?;
    let Some(skin) = textures.textures.skin else {
        return Ok(None);
    };
    // Mojang returns http:// texture URLs; only the official texture host is accepted, over HTTPS.
    let path = skin
        .url
        .strip_prefix("http://textures.minecraft.net/texture/")
        .or_else(|| {
            skin.url
                .strip_prefix("https://textures.minecraft.net/texture/")
        })
        .ok_or("skin_host_not_allowed")?;
    if path.is_empty() || !path.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("skin_host_not_allowed".into());
    }
    let png = bytes(
        &client,
        &format!("https://textures.minecraft.net/texture/{path}"),
        MAX_SKIN,
    )
    .await?;
    check_skin_png(&png)?;
    let head = crate::core::skin_head::render(&png)?;
    let url = Skin {
        head: format!("data:image/png;base64,{}", STANDARD.encode(head)),
        png: png.into(),
    };
    if let Ok(mut cached) = cache().lock() {
        if cached.len() >= CACHE_LIMIT {
            cached.clear();
        }
        cached.insert(compact, url.clone());
    }
    Ok(Some(url))
}
