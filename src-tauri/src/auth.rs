//! Microsoft login for Minecraft (stage 6).
//!
//! The chain every launcher has to walk, because Minecraft accounts live behind Xbox Live:
//!
//! 1. **Microsoft** (device code flow): Kubiq shows a short code, the player types it on
//!    microsoft.com/link and signs in there. Kubiq never sees the password.
//!    Result: a Microsoft access token + a long-lived *refresh token*.
//! 2. **Xbox Live**: trade the Microsoft token for an Xbox token (+ "user hash").
//! 3. **XSTS**: trade that for a token meant for Minecraft's servers.
//! 4. **Minecraft**: trade XSTS for the Minecraft access token the game is started with.
//! 5. **Profile**: name + UUID. A 404 here means the account doesn't own Java Edition.
//!
//! What is stored where:
//! - The refresh token is the only real secret. It goes into the **Windows Credential Manager**
//!   (via the `keyring` crate), never into a plain file.
//! - `account.json` only holds the public name + UUID, so the UI can show who is signed in.
//! - Minecraft access tokens live only in memory; every launch walks the chain again with the
//!   refresh token (a few requests, about a second).
//!
//! Step 4 only works after Mojang approved our Azure app (form: aka.ms/mce-reviewappid).
//! Until then it answers 403, which we explain in plain words.

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use tauri::{AppHandle, State};
use tokio::sync::Mutex;

/// Kubiq's Azure app ("Application (client) ID"). Public on purpose: device code apps have no
/// secret, the ID only says *which app* asks for the login.
pub const CLIENT_ID: &str = "2a994858-ba4f-4c97-9c6c-f5e9bb2262a3";
/// "consumers" = personal Microsoft accounts, which is what Minecraft uses.
const MS_BASE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const SCOPE: &str = "XboxLive.signin offline_access";
/// Name of the entry in the Windows Credential Manager.
const KEYRING_SERVICE: &str = "Kubiq Microsoft-Login";
const KEYRING_USER: &str = "refresh-token";

/// Who is signed in. Public data only.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    pub name: String,
    /// Minecraft UUID without dashes.
    pub uuid: String,
}

/// What the game needs to start: AccountInfo + a fresh access token.
pub struct GameAccount {
    pub info: AccountInfo,
    pub access_token: String,
}

/// Shown in the sign-in dialog.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
}

/// The sign-in that is currently waiting for the player (only one at a time).
#[derive(Default)]
pub struct PendingLogin(Mutex<Option<Pending>>);

struct Pending {
    device_code: String,
    interval: u64,
    /// Set by "Abbrechen"; the polling loop stops at its next round.
    cancelled: bool,
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("Kubiq/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(30))
        .build()
        .expect("http client")
}

// ---------- storage ----------

fn keyring_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| tr!("Windows-Anmeldeinformationen nicht erreichbar: {e}", "Windows Credential Manager not reachable: {e}"))
}

fn save_refresh_token(token: &str) -> Result<(), String> {
    keyring_entry()?.set_password(token).map_err(|e| tr!("Konnte die Anmeldung nicht sicher speichern: {e}", "Could not store the sign-in securely: {e}"))
}

fn load_refresh_token() -> Option<String> {
    keyring_entry().ok()?.get_password().ok()
}

fn account_file(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(crate::paths::data_dir(app)?.join("account.json"))
}

pub fn load_account(app: &AppHandle) -> Option<AccountInfo> {
    let text = std::fs::read_to_string(account_file(app).ok()?).ok()?;
    let info: AccountInfo = serde_json::from_str(&text).ok()?;
    // Without the refresh token the account can't be used, so it doesn't count.
    load_refresh_token().map(|_| info)
}

fn save_account(app: &AppHandle, info: &AccountInfo) -> Result<(), String> {
    let file = account_file(app)?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(file, serde_json::to_string_pretty(info).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

// ---------- step 1: Microsoft ----------

#[derive(Deserialize)]
struct DeviceCodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: Option<u64>,
}

#[derive(Deserialize)]
struct MsToken {
    access_token: String,
    refresh_token: String,
}

#[derive(Deserialize)]
struct MsError {
    error: String,
}

async fn ms_refresh(refresh_token: &str) -> Result<MsToken, String> {
    let res = http()
        .post(format!("{MS_BASE}/token"))
        .form(&[("client_id", CLIENT_ID), ("grant_type", "refresh_token"), ("refresh_token", refresh_token), ("scope", SCOPE)])
        .send()
        .await
        .map_err(|e| tr!("Microsoft nicht erreichbar: {e}", "Microsoft not reachable: {e}"))?;
    if !res.status().is_success() {
        // Usually: the player changed their password or removed Kubiq's access.
        return Err(tr!("Die Microsoft-Anmeldung ist abgelaufen. Bitte in den Einstellungen neu anmelden.", "Your Microsoft sign-in has expired. Please sign in again in the settings."));
    }
    res.json().await.map_err(|e| e.to_string())
}

// ---------- steps 2–5: Xbox, XSTS, Minecraft, profile ----------

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XboxToken {
    token: String,
    display_claims: XboxClaims,
}
#[derive(Deserialize)]
struct XboxClaims {
    xui: Vec<XboxUser>,
}
#[derive(Deserialize)]
struct XboxUser {
    uhs: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XstsError {
    x_err: Option<u64>,
}

/// XSTS refusals in plain German (codes are documented by the community, see the Minecraft wiki).
fn xsts_message(code: Option<u64>) -> String {
    match code {
        Some(2148916233) => tr!("Dieses Microsoft-Konto hat noch kein Xbox-Profil. Einmal auf xbox.com anmelden, dann klappt es.", "This Microsoft account has no Xbox profile yet. Sign in once on xbox.com, then it works."),
        Some(2148916235) => tr!("Xbox Live ist in deinem Land nicht verfügbar.", "Xbox Live is not available in your country."),
        Some(2148916236) | Some(2148916237) => tr!("Für dieses Konto muss erst eine Altersbestätigung auf xbox.com gemacht werden.", "This account needs an age verification on xbox.com first."),
        Some(2148916238) => tr!("Das ist ein Kinderkonto. Ein Erwachsener muss es erst in einer Microsoft-Familie freigeben.", "This is a child account. An adult has to allow it in a Microsoft family first."),
        _ => tr!("Xbox Live hat die Anmeldung abgelehnt.", "Xbox Live refused the sign-in."),
    }
}

#[derive(Deserialize)]
struct McLogin {
    access_token: String,
}

#[derive(Deserialize)]
struct McProfile {
    id: String,
    name: String,
}

/// Steps 2–5: from a Microsoft access token to a ready-to-play Minecraft account.
async fn minecraft_from_ms(ms_access: &str) -> Result<GameAccount, String> {
    let client = http();

    let xbl: XboxToken = client
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&json!({
            "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}") },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|e| tr!("Xbox Live nicht erreichbar: {e}", "Xbox Live not reachable: {e}"))?
        .error_for_status()
        .map_err(|_| tr!("Xbox Live hat die Anmeldung abgelehnt.", "Xbox Live refused the sign-in."))?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let uhs = xbl.display_claims.xui.first().map(|u| u.uhs.clone()).ok_or_else(|| tr!("Xbox Live hat keine Benutzerkennung geschickt.", "Xbox Live sent no user id."))?;

    let res = client
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl.token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|e| tr!("Xbox Live nicht erreichbar: {e}", "Xbox Live not reachable: {e}"))?;
    if !res.status().is_success() {
        let code = res.json::<XstsError>().await.ok().and_then(|e| e.x_err);
        return Err(xsts_message(code));
    }
    let xsts: XboxToken = res.json().await.map_err(|e| e.to_string())?;

    let res = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&json!({ "identityToken": format!("XBL3.0 x={uhs};{}", xsts.token) }))
        .send()
        .await
        .map_err(|e| tr!("Minecraft-Server nicht erreichbar: {e}", "Minecraft servers not reachable: {e}"))?;
    if res.status() == reqwest::StatusCode::FORBIDDEN {
        // Our Azure app isn't approved by Mojang yet (or the approval was withdrawn).
        return Err(tr!("Kubiq ist von Mojang noch nicht für Minecraft-Anmeldungen freigeschaltet. Das dauert nach dem Antrag ein paar Tage bis Wochen.", "Mojang has not approved Kubiq for Minecraft sign-ins yet. After applying this takes a few days to weeks."));
    }
    let mc: McLogin = res
        .error_for_status()
        .map_err(|e| format!("Minecraft-Anmeldung fehlgeschlagen: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let res = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc.access_token)
        .send()
        .await
        .map_err(|e| tr!("Minecraft-Server nicht erreichbar: {e}", "Minecraft servers not reachable: {e}"))?;
    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(tr!("Mit diesem Konto wurde Minecraft: Java Edition nicht gekauft (oder es gibt noch keinen Spielernamen). Kubiq startet nur gekaufte Spiele.", "Minecraft: Java Edition was not bought with this account (or it has no player name yet). Kubiq only starts bought games."));
    }
    let profile: McProfile = res
        .error_for_status()
        .map_err(|e| tr!("Profil konnte nicht geladen werden: {e}", "Could not load the profile: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    Ok(GameAccount { info: AccountInfo { name: profile.name, uuid: profile.id }, access_token: mc.access_token })
}

/// Called before every launch: refresh token → fresh Minecraft token.
/// Microsoft hands out a new refresh token each time; the old one is replaced.
pub async fn game_account(app: &AppHandle) -> Result<GameAccount, String> {
    let refresh = load_refresh_token().ok_or_else(|| tr!("Bitte zuerst in den Einstellungen mit Microsoft anmelden.", "Please sign in with Microsoft in the settings first."))?;
    let ms = ms_refresh(&refresh).await?;
    save_refresh_token(&ms.refresh_token)?;
    let account = minecraft_from_ms(&ms.access_token).await?;
    save_account(app, &account.info)?; // the player may have changed their name
    Ok(account)
}

// ---------- commands ----------

#[tauri::command]
pub fn get_account(app: AppHandle) -> Option<AccountInfo> {
    load_account(&app)
}

/// Step 1a: ask Microsoft for a code the player types on microsoft.com/link.
#[tauri::command]
pub async fn login_start(pending: State<'_, PendingLogin>) -> Result<DeviceCode, String> {
    let res = http()
        .post(format!("{MS_BASE}/devicecode"))
        .form(&[("client_id", CLIENT_ID), ("scope", SCOPE)])
        .send()
        .await
        .map_err(|e| tr!("Microsoft nicht erreichbar: {e}", "Microsoft not reachable: {e}"))?;
    if !res.status().is_success() {
        let body = res.text().await.unwrap_or_default();
        // AADSTS700016 = the Azure app doesn't accept personal accounts (wrong account type
        // in the app registration) or the change hasn't reached Microsoft's servers yet.
        if body.contains("AADSTS700016") {
            return Err(tr!("Microsoft kennt die Kubiq-App für private Konten nicht. In Azure muss bei der App \"Personal Microsoft accounts only\" eingestellt sein (nach dem Umstellen ein paar Minuten warten).", "Microsoft does not know the Kubiq app for personal accounts. In Azure the app must be set to \"Personal Microsoft accounts only\" (wait a few minutes after changing it)."));
        }
        let desc = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v["error_description"].as_str().map(|s| s.lines().next().unwrap_or(s).to_string()))
            .unwrap_or(body);
        return Err(tr!("Microsoft hat die Anmeldung abgelehnt: {desc}", "Microsoft refused the sign-in: {desc}"));
    }
    let res: DeviceCodeResponse = res.json().await.map_err(|e| e.to_string())?;
    *pending.0.lock().await = Some(Pending { device_code: res.device_code, interval: res.interval.unwrap_or(5), cancelled: false });
    Ok(DeviceCode { user_code: res.user_code, verification_uri: res.verification_uri, expires_in: res.expires_in })
}

/// Step 1b + 2–5: wait until the player has entered the code, then finish the whole chain.
/// Returns None if the player pressed "Abbrechen".
#[tauri::command]
pub async fn login_finish(app: AppHandle, pending: State<'_, PendingLogin>) -> Result<Option<AccountInfo>, String> {
    let (device_code, mut interval) = {
        let p = pending.0.lock().await;
        let p = p.as_ref().ok_or("Keine Anmeldung gestartet.")?;
        (p.device_code.clone(), p.interval)
    };
    let client = http();
    let ms: MsToken = loop {
        tokio::time::sleep(Duration::from_secs(interval)).await;
        if pending.0.lock().await.as_ref().is_none_or(|p| p.cancelled || p.device_code != device_code) {
            return Ok(None);
        }
        let res = client
            .post(format!("{MS_BASE}/token"))
            .form(&[
                ("client_id", CLIENT_ID),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", device_code.as_str()),
            ])
            .send()
            .await
            .map_err(|e| tr!("Microsoft nicht erreichbar: {e}", "Microsoft not reachable: {e}"))?;
        if res.status().is_success() {
            break res.json().await.map_err(|e| e.to_string())?;
        }
        let err = res.json::<MsError>().await.map(|e| e.error).unwrap_or_default();
        match err.as_str() {
            "authorization_pending" => continue, // player hasn't finished yet
            "slow_down" => interval += 5,
            "authorization_declined" => return Err(tr!("Die Anmeldung wurde auf der Microsoft-Seite abgelehnt.", "The sign-in was declined on the Microsoft page.")),
            "expired_token" => return Err(tr!("Der Code ist abgelaufen. Bitte noch einmal anmelden.", "The code has expired. Please sign in again.")),
            other => return Err(format!("Microsoft-Anmeldung fehlgeschlagen ({other}).")),
        }
    };
    *pending.0.lock().await = None;

    let account = minecraft_from_ms(&ms.access_token).await?;
    // Only keep the login once we know it really works for Minecraft.
    save_refresh_token(&ms.refresh_token)?;
    save_account(&app, &account.info)?;
    Ok(Some(account.info))
}

#[tauri::command]
pub async fn login_cancel(pending: State<'_, PendingLogin>) -> Result<(), String> {
    if let Some(p) = pending.0.lock().await.as_mut() {
        p.cancelled = true;
    }
    Ok(())
}

/// Forget the account: removes the refresh token from the Credential Manager and account.json.
#[tauri::command]
pub fn logout(app: AppHandle) -> Result<(), String> {
    if let Ok(entry) = keyring_entry() {
        let _ = entry.delete_credential();
    }
    crate::social::on_logout(); // the friends/chat session belongs to this account too
    let file = account_file(&app)?;
    if file.exists() {
        std::fs::remove_file(file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xsts_codes_have_explanations() {
        crate::i18n::set_language("de".into());
        assert!(xsts_message(Some(2148916233)).contains("Xbox-Profil"));
        assert!(xsts_message(Some(2148916238)).contains("Kinderkonto"));
        assert!(xsts_message(None).contains("abgelehnt"));
    }

    #[test]
    fn parses_xbox_response() {
        let t: XboxToken = serde_json::from_str(r#"{"IssueInstant":"x","NotAfter":"y","Token":"abc","DisplayClaims":{"xui":[{"uhs":"123"}]}}"#).unwrap();
        assert_eq!(t.token, "abc");
        assert_eq!(t.display_claims.xui[0].uhs, "123");
    }
}


