//! Server ping for the server list on the Kubiq Client page: is it online, how many players,
//! how fast. Uses Minecraft's own "Server List Ping" (what the multiplayer screen does):
//!   1. handshake packet (protocol version, address, port, "next state = status")
//!   2. status request → server answers with JSON ({"players": {"online": 12, "max": 100}, ...})
//!   3. ping packet with a number → the server sends it back; the round trip = latency.
//! Every packet is: VarInt length, VarInt packet id, data.
//! Limits: no SRV DNS lookup (servers that only work through an SRV record show as offline
//! here, Minecraft itself still joins them), 3 s timeout, answers over 64 KB are refused.

use serde::Serialize;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingResult {
    pub online: u32,
    pub max: u32,
    pub latency_ms: u32,
}

fn write_varint(buf: &mut Vec<u8>, mut v: u32) {
    loop {
        if v & !0x7f == 0 {
            buf.push(v as u8);
            return;
        }
        buf.push((v as u8 & 0x7f) | 0x80);
        v >>= 7;
    }
}

async fn read_varint(s: &mut TcpStream) -> std::io::Result<u32> {
    let mut v: u32 = 0;
    for i in 0..5 {
        let b = s.read_u8().await?;
        v |= ((b & 0x7f) as u32) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(v);
        }
    }
    Err(std::io::Error::other("VarInt too long"))
}

/// Length-prefixed packet.
fn packet(id: u8, data: &[u8]) -> Vec<u8> {
    let mut body = vec![id];
    body.extend_from_slice(data);
    let mut out = Vec::new();
    write_varint(&mut out, body.len() as u32);
    out.extend(body);
    out
}

/// "host", "host:25566" or "[::1]:25565" → (host, port).
fn split_address(address: &str) -> (String, u16) {
    if let Some(rest) = address.strip_prefix('[') {
        if let Some((host, tail)) = rest.split_once(']') {
            let port = tail.strip_prefix(':').and_then(|p| p.parse().ok()).unwrap_or(25565);
            return (host.to_string(), port);
        }
    }
    match address.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') => (host.to_string(), port.parse().unwrap_or(25565)),
        _ => (address.to_string(), 25565),
    }
}

async fn ping(address: &str) -> std::io::Result<PingResult> {
    let (host, port) = split_address(address);
    let mut s = TcpStream::connect((host.as_str(), port)).await?;

    // 1. Handshake: protocol version 767 (any modern number works for status), next state 1.
    let mut hs = Vec::new();
    write_varint(&mut hs, 767);
    write_varint(&mut hs, host.len() as u32);
    hs.extend_from_slice(host.as_bytes());
    hs.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut hs, 1);
    s.write_all(&packet(0x00, &hs)).await?;
    // 2. Status request.
    s.write_all(&packet(0x00, &[])).await?;

    let _len = read_varint(&mut s).await?;
    let _id = read_varint(&mut s).await?;
    let json_len = read_varint(&mut s).await? as usize;
    if json_len > 64 * 1024 {
        return Err(std::io::Error::other("answer too big"));
    }
    let mut json = vec![0u8; json_len];
    s.read_exact(&mut json).await?;
    let status: serde_json::Value = serde_json::from_slice(&json).map_err(std::io::Error::other)?;
    let players = &status["players"];

    // 3. Ping/pong for the latency.
    let start = Instant::now();
    s.write_all(&packet(0x01, &42i64.to_be_bytes())).await?;
    let _ = read_varint(&mut s).await?;
    let _ = read_varint(&mut s).await?;
    let _ = s.read_i64().await?;
    let latency_ms = start.elapsed().as_millis().min(9999) as u32;

    Ok(PingResult {
        online: players["online"].as_u64().unwrap_or(0) as u32,
        max: players["max"].as_u64().unwrap_or(0) as u32,
        latency_ms,
    })
}

/// None = offline / not reachable in 3 s (never an error popup for that).
#[tauri::command]
pub async fn ping_server(address: String) -> Option<PingResult> {
    if !crate::worlds::valid_address(&address) {
        return None;
    }
    timeout(Duration::from_secs(3), ping(&address)).await.ok()?.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_addresses() {
        assert_eq!(split_address("play.example.net"), ("play.example.net".into(), 25565));
        assert_eq!(split_address("1.2.3.4:25566"), ("1.2.3.4".into(), 25566));
        assert_eq!(split_address("[::1]:25570"), ("::1".into(), 25570));
    }

    #[test]
    fn varint_matches_the_spec() {
        let mut b = Vec::new();
        write_varint(&mut b, 300);
        assert_eq!(b, [0xac, 0x02]);
    }
}
