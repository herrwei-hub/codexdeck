//! Shared AES-256-GCM account detail envelope and local key handling.

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{engine::general_purpose, Engine as _};
use rand::RngCore;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

pub const KEY_FILE: &str = "secure-account-storage.key";
const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecureAccountEnvelope {
    version: u32,
    pub kind: String,
    algorithm: String,
    key_id: String,
    nonce: String,
    ciphertext: String,
    pub encrypted_at: i64,
}

pub fn lock_account_file(path: &Path) -> Result<fs::File, String> {
    acquire_account_file_lock(path, Duration::ZERO)
}

pub fn lock_account_file_for_write(path: &Path) -> Result<fs::File, String> {
    // A foreground edit may arrive just after a background replacement starts.
    // Bound the wait so a slow filesystem never turns contention into a hang.
    acquire_account_file_lock(path, Duration::from_millis(40))
}

fn acquire_account_file_lock(path: &Path, budget: Duration) -> Result<fs::File, String> {
    let mut lock_path = path.as_os_str().to_owned();
    lock_path.push(".lock");
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|error| format!("打开账号详情写入锁失败: {error}"))?;
    let deadline = Instant::now() + budget;
    let contended = fs2::lock_contended_error().raw_os_error();
    loop {
        match fs2::FileExt::try_lock_exclusive(&lock) {
            Ok(()) => return Ok(lock),
            Err(error) if error.raw_os_error() == contended && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(error) => return Err(format!("获取账号详情写入锁失败: {error}")),
        }
    }
}

pub fn read_key(path: &Path) -> Result<[u8; 32], String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("读取账号详情加密密钥失败: {}", e))?;
    let bytes = general_purpose::STANDARD
        .decode(raw.trim())
        .map_err(|e| format!("解析账号详情加密密钥失败: {}", e))?;
    bytes
        .try_into()
        .map_err(|_| "账号详情加密密钥长度无效".to_string())
}

pub fn read_or_create_key_at(path: &Path) -> Result<[u8; 32], String> {
    if path.exists() {
        return read_key(path);
    }
    // Account saves and zero-account proxy imports share this key. Serialize
    // first creation across threads/processes without blocking the caller.
    let lock_path = path.with_extension("key.lock");
    if lock_path.is_symlink() {
        return Err("账号详情加密密钥锁无效".into());
    }
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|e| format!("创建账号详情加密密钥锁失败: {}", e))?;
    fs2::FileExt::try_lock_exclusive(&lock)
        .map_err(|_| "账号详情加密密钥正在初始化，请重试".to_string())?;
    if path.exists() {
        return read_key(path);
    }

    let key: [u8; 32] = rand::random();
    let encoded = general_purpose::STANDARD.encode(key);
    crate::modules::atomic_write::write_secret_string_atomic(path, &encoded)
        .map_err(|e| format!("写入账号详情加密密钥失败: {}", e))?;
    Ok(key)
}

pub fn decrypt_envelope<T: DeserializeOwned>(
    envelope: &SecureAccountEnvelope,
    cipher: Aes256Gcm,
) -> Result<T, String> {
    if envelope.version != VERSION || envelope.algorithm != "AES-256-GCM" {
        return Err("账号详情加密版本不受支持".to_string());
    }
    decrypt_payload(cipher, &envelope.nonce, &envelope.ciphertext)
}

fn decrypt_payload<T: DeserializeOwned>(
    cipher: Aes256Gcm,
    nonce: &str,
    ciphertext: &str,
) -> Result<T, String> {
    let nonce = general_purpose::STANDARD
        .decode(nonce.trim())
        .map_err(|e| format!("解析账号详情 nonce 失败: {}", e))?;
    if nonce.len() != 12 {
        return Err("账号详情 nonce 长度无效".to_string());
    }
    let ciphertext = general_purpose::STANDARD
        .decode(ciphertext.trim())
        .map_err(|e| format!("解析账号详情密文失败: {}", e))?;
    let plaintext = cipher
        .decrypt(Nonce::from_slice(&nonce), ciphertext.as_ref())
        .map_err(|e| format!("解密账号详情失败: {:?}", e))?;
    serde_json::from_slice(&plaintext).map_err(|e| format!("解析账号详情明文失败: {}", e))
}

pub fn serialize_with_cipher(
    kind: &str,
    plaintext: &[u8],
    cipher: Aes256Gcm,
) -> Result<String, String> {
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plaintext)
        .map_err(|e| format!("加密账号详情失败: {:?}", e))?;
    let envelope = SecureAccountEnvelope {
        version: VERSION,
        kind: kind.to_string(),
        algorithm: "AES-256-GCM".to_string(),
        key_id: "local-secure-account-storage-v1".to_string(),
        nonce: general_purpose::STANDARD.encode(nonce_bytes),
        ciphertext: general_purpose::STANDARD.encode(ciphertext),
        encrypted_at: chrono::Utc::now().timestamp(),
    };
    serde_json::to_string_pretty(&envelope).map_err(|e| format!("序列化账号详情密文失败: {}", e))
}
