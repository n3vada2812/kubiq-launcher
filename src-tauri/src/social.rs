//! Kubiq social (friends, chat): the parts of the sign-in that need the Microsoft/Minecraft
//! login, plus storing our session in the Windows Credential Manager.
//!
//! How we prove "this player owns this account" without sending any login token to our
//! server: every Minecraft account can get a key pair from Mojang (the one the game uses to
//! sign chat messages). Mojang signs the public half. The launcher signs a one-time challenge
//! from our server with the private half; the server checks Mojang's signature on the public
//! key and our signature on the challenge. The private key never leaves this PC.
//! (Mojang's usual "hasJoined" check doesn't work: Mojang blocks Cloudflare, where our server runs.)
//!
//! The signing itself happens in the UI with WebCrypto (social.svelte.ts), so no extra crypto
//! crate is needed here.

use serde::Serialize;
use std::time::Duration;
use tauri::AppHandle;

/// Our social server (social/ folder). Also used by the website and the game client.
pub const API: &str = "https://kubiq-social.fluke7uk3.workers.dev";

const KEYRING_SERVICE: &str = "Kubiq Social";
const KEYRING_USER: &str = "session";

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
        .map_err(|e| tr!("Windows-Anmeldeinformationen nicht erreichbar: {e}", "Windows Credential Manager not reachable: {e}"))
}

/// Mojang's player certificate, as the UI needs it to sign in at our server.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Certificate {
    pub api: String,
    pub uuid: String,
    pub name: String,
    /// PKCS#8 private key, PEM. Only used in memory to sign the challenge.
    pub private_key: String,
    /// X.509 public key, PEM.
    pub public_key: String,
    /// Mojang's signature over uuid + expiry + public key (base64).
    pub signature: String,
    /// Expiry exactly as Mojang sent it (ISO time); the server turns it into milliseconds.
    pub expires_at: String,
}

/// Fresh Minecraft token → player certificate from Mojang.
#[tauri::command]
pub async fn social_certificate(app: AppHandle) -> Result<Certificate, String> {
    let account = crate::auth::game_account(&app).await?;
    let client = reqwest::Client::builder()
        .user_agent(concat!("Kubiq/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let r = client
        .post("https://api.minecraftservices.com/player/certificates")
        .bearer_auth(&account.access_token)
        .send()
        .await
        .map_err(|e| tr!("Mojang nicht erreichbar: {e}", "Can't reach Mojang: {e}"))?;
    if !r.status().is_success() {
        return Err(tr!("Mojang hat kein Zertifikat geschickt ({}).", "Mojang didn't send a certificate ({}).", r.status()));
    }
    let v: serde_json::Value = r.json().await.map_err(|e| e.to_string())?;
    let s = |p: &str| v.pointer(p).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    let cert = Certificate {
        api: API.to_string(),
        uuid: account.info.uuid,
        name: account.info.name,
        private_key: s("/keyPair/privateKey"),
        public_key: s("/keyPair/publicKey"),
        signature: s("/publicKeySignatureV2"),
        expires_at: s("/expiresAt"),
    };
    if cert.private_key.is_empty() || cert.signature.is_empty() {
        return Err(tr!("Mojang-Zertifikat ist unvollständig.", "The Mojang certificate is incomplete."));
    }
    Ok(cert)
}

/// Stored session token, if there is one.
#[tauri::command]
pub fn social_token() -> Option<String> {
    entry().ok()?.get_password().ok()
}

#[tauri::command]
pub fn social_store(token: String) -> Result<(), String> {
    entry()?.set_password(&token).map_err(|e| tr!("Konnte die Anmeldung nicht sicher speichern: {e}", "Could not store the sign-in securely: {e}"))
}

/// Forget the session on this PC (the account on the server stays).
#[tauri::command]
pub fn social_forget() -> Result<(), String> {
    if let Ok(e) = entry() {
        let _ = e.delete_credential();
    }
    Ok(())
}

/// Called by auth::logout: a different Microsoft account must not keep the old social session.
pub fn on_logout() {
    let _ = social_forget();
}

/// The server address for the UI.
#[tauri::command]
pub fn social_api() -> String {
    API.to_string()
}
