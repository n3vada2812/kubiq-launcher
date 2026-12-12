//! The player's skin for the little profile picture (the head, like in the game's player list).
//! Mojang's public session server says where the skin lies; we download the PNG once, keep a
//! copy in <data>\skins\<uuid>.png (works offline, refreshed in the background next time) and
//! hand it to the UI as a data URL. The UI cuts out the face + hat layer on a canvas.

use base64::Engine;
use serde::Deserialize;
use tauri::AppHandle;

#[derive(Deserialize)]
struct SessionProfile {
    properties: Vec<Property>,
}

#[derive(Deserialize)]
struct Property {
    name: String,
    value: String,
}

/// Where the skin PNG lives (textures.minecraft.net). None = player uses a default skin.
async fn skin_url(uuid: &str) -> Result<Option<String>, String> {
    let url = format!("https://sessionserver.mojang.com/session/minecraft/profile/{uuid}");
    let profile: SessionProfile =
        crate::download::client().get(url).send().await.map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let Some(textures) = profile.properties.into_iter().find(|p| p.name == "textures") else { return Ok(None) };
    let json = base64::engine::general_purpose::STANDARD.decode(textures.value).map_err(|e| e.to_string())?;
    let value: serde_json::Value = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
    let url = value["textures"]["SKIN"]["url"].as_str().map(str::to_string);
    // Only Mojang's own texture server, never whatever else might stand there.
    Ok(url.filter(|u| u.starts_with("http://textures.minecraft.net/") || u.starts_with("https://textures.minecraft.net/")))
}

/// The skin as "data:image/png;base64,…", or None (default skin / offline without a copy).
#[tauri::command]
pub async fn get_skin(app: AppHandle, uuid: String) -> Result<Option<String>, String> {
    // A UUID is 32 hex characters; anything else could escape the skins folder.
    if uuid.len() != 32 || !uuid.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(tr!("Ungültige UUID.", "Invalid UUID."));
    }
    let dir = crate::paths::data_dir(&app)?.join("skins");
    let file = dir.join(format!("{uuid}.png"));

    let fresh = async {
        let Some(url) = skin_url(&uuid).await? else { return Ok::<_, String>(None) };
        // Mojang hands out http:// links; the same file is served over https.
        let url = url.replacen("http://", "https://", 1);
        let bytes = crate::download::client().get(url).send().await.map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?;
        if !bytes.starts_with(b"\x89PNG") {
            return Err(tr!("Skin ist kein PNG.", "Skin is not a PNG."));
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(&file, &bytes).map_err(|e| e.to_string())?;
        Ok(Some(bytes.to_vec()))
    };
    let bytes = match fresh.await {
        Ok(b) => b,
        // Offline or Mojang down: use the copy from last time, if there is one.
        Err(_) => std::fs::read(&file).ok(),
    };
    Ok(bytes.map(|b| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b))))
}
