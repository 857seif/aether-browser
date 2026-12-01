// SPDX-License-Identifier: GPL-3.0-or-later
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::path::Path;
use zeroize::Zeroizing;

pub const KEY_LEN: usize = 32;
const SALT_LEN: usize = 16;
const FORMAT_VERSION: u8 = 1;

const DEFAULT_M_COST: u32 = 19 * 1024;
const DEFAULT_T_COST: u32 = 2;
const DEFAULT_P_COST: u32 = 1;

pub type Key = Zeroizing<[u8; KEY_LEN]>;

#[derive(Debug)]
pub enum VaultError {
    Kdf(String),
    Encrypt,

    Decrypt,
    Format(String),
    Io(std::io::Error),
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VaultError::Kdf(e) => write!(f, "key derivation failed: {e}"),
            VaultError::Encrypt => write!(f, "encryption failed"),
            VaultError::Decrypt => write!(f, "wrong passphrase or recovery key, or the vault was modified"),
            VaultError::Format(e) => write!(f, "invalid vault file: {e}"),
            VaultError::Io(e) => write!(f, "file error: {e}"),
        }
    }
}

impl std::error::Error for VaultError {}

impl From<std::io::Error> for VaultError {
    fn from(e: std::io::Error) -> Self {
        VaultError::Io(e)
    }
}

impl From<serde_json::Error> for VaultError {
    fn from(e: serde_json::Error) -> Self {
        VaultError::Format(e.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cipher {
    XChaCha20Poly1305,
    Aes256Gcm,
}

impl Cipher {
    fn nonce_len(self) -> usize {
        match self {
            Cipher::XChaCha20Poly1305 => 24,
            Cipher::Aes256Gcm => 12,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum KeySource {
    Passphrase {
        salt: String,
        m_cost: u32,
        t_cost: u32,
        p_cost: u32,
    },
    RandomKey,
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    version: u8,
    cipher: Cipher,
    key: KeySource,
    nonce: String,
    ciphertext: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    pub notes: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Vault {
    pub entries: Vec<Entry>,
}

impl Vault {
    pub fn add(&mut self, mut entry: Entry) -> u64 {
        let id = self.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        entry.id = id;
        self.entries.push(entry);
        id
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() != before
    }

    #[allow(dead_code)]
    pub fn search(&self, query: &str) -> Vec<&Entry> {
        let q = query.to_lowercase();
        self.entries
            .iter()
            .filter(|e| {
                e.title.to_lowercase().contains(&q)
                    || e.username.to_lowercase().contains(&q)
                    || e.url.to_lowercase().contains(&q)
            })
            .collect()
    }
}

pub struct Session {
    pub vault: Vault,
    key: Key,
    cipher: Cipher,
    source: KeySource,
}

impl Session {

    pub fn save(&self, path: &Path) -> Result<(), VaultError> {
        let plaintext = Zeroizing::new(serde_json::to_vec(&self.vault)?);
        let (nonce, ct) = seal(self.cipher, &self.key, &plaintext)?;
        let envelope = Envelope {
            version: FORMAT_VERSION,
            cipher: self.cipher,
            key: self.source.clone(),
            nonce: hex::encode(nonce),
            ciphertext: hex::encode(ct),
        };
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&envelope)?)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn cipher(&self) -> Cipher {
        self.cipher
    }
}

pub fn create_with_passphrase(path: &Path, passphrase: &str, cipher: Cipher) -> Result<Session, VaultError> {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    let source = KeySource::Passphrase {
        salt: hex::encode(salt),
        m_cost: DEFAULT_M_COST,
        t_cost: DEFAULT_T_COST,
        p_cost: DEFAULT_P_COST,
    };
    let key = derive_passphrase_key(passphrase, &salt, DEFAULT_M_COST, DEFAULT_T_COST, DEFAULT_P_COST)?;
    let session = Session { vault: Vault::default(), key, cipher, source };
    session.save(path)?;
    Ok(session)
}

pub fn create_with_random_key(path: &Path, cipher: Cipher) -> Result<(Session, String), VaultError> {
    let key = generate_random_key();
    let recovery = format_recovery_key(&key);
    let session = Session { vault: Vault::default(), key, cipher, source: KeySource::RandomKey };
    session.save(path)?;
    Ok((session, recovery))
}

pub fn unlock_with_passphrase(path: &Path, passphrase: &str) -> Result<Session, VaultError> {
    let envelope = read_envelope(path)?;
    let (m, t, p, salt) = match &envelope.key {
        KeySource::Passphrase { salt, m_cost, t_cost, p_cost } => {
            (*m_cost, *t_cost, *p_cost, hex::decode(salt).map_err(|e| VaultError::Format(e.to_string()))?)
        }
        KeySource::RandomKey => {
            return Err(VaultError::Format("this vault uses a recovery key, not a passphrase".into()))
        }
    };
    let key = derive_passphrase_key(passphrase, &salt, m, t, p)?;
    open(envelope, key)
}

pub fn unlock_with_recovery_key(path: &Path, recovery: &str) -> Result<Session, VaultError> {
    let envelope = read_envelope(path)?;
    if envelope.key != KeySource::RandomKey {
        return Err(VaultError::Format("this vault uses a passphrase, not a recovery key".into()));
    }
    let key = parse_recovery_key(recovery)?;
    open(envelope, key)
}

fn open(envelope: Envelope, key: Key) -> Result<Session, VaultError> {
    if envelope.version != FORMAT_VERSION {
        return Err(VaultError::Format(format!("unsupported version {}", envelope.version)));
    }
    let nonce = hex::decode(&envelope.nonce).map_err(|e| VaultError::Format(e.to_string()))?;
    let ct = hex::decode(&envelope.ciphertext).map_err(|e| VaultError::Format(e.to_string()))?;
    if nonce.len() != envelope.cipher.nonce_len() {
        return Err(VaultError::Format("nonce length does not match cipher".into()));
    }
    let plaintext = Zeroizing::new(unseal(envelope.cipher, &key, &nonce, &ct)?);
    let vault: Vault = serde_json::from_slice(&plaintext)?;
    Ok(Session { vault, key, cipher: envelope.cipher, source: envelope.key })
}

fn read_envelope(path: &Path) -> Result<Envelope, VaultError> {
    let bytes = fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn derive_passphrase_key(passphrase: &str, salt: &[u8], m: u32, t: u32, p: u32) -> Result<Key, VaultError> {
    let params = Params::new(m, t, p, Some(KEY_LEN)).map_err(|e| VaultError::Kdf(e.to_string()))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out: Key = Zeroizing::new([0u8; KEY_LEN]);
    argon
        .hash_password_into(passphrase.as_bytes(), salt, out.as_mut_slice())
        .map_err(|e| VaultError::Kdf(e.to_string()))?;
    Ok(out)
}

pub fn generate_random_key() -> Key {
    let mut key: Key = Zeroizing::new([0u8; KEY_LEN]);
    OsRng.fill_bytes(key.as_mut_slice());
    key
}

pub fn format_recovery_key(key: &[u8; KEY_LEN]) -> String {
    B64.encode(key)
        .chars()
        .collect::<Vec<char>>()
        .chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-")
}

pub fn parse_recovery_key(input: &str) -> Result<Key, VaultError> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    let bytes = B64
        .decode(&cleaned)
        .map_err(|_| VaultError::Format("recovery key is not valid base64".into()))?;
    if bytes.len() != KEY_LEN {
        return Err(VaultError::Format("recovery key has the wrong length".into()));
    }
    let mut key: Key = Zeroizing::new([0u8; KEY_LEN]);
    key.copy_from_slice(&bytes);
    Ok(key)
}

fn seal(cipher: Cipher, key: &[u8; KEY_LEN], plaintext: &[u8]) -> Result<(Vec<u8>, Vec<u8>), VaultError> {
    let mut nonce = vec![0u8; cipher.nonce_len()];
    OsRng.fill_bytes(&mut nonce);
    let ct = match cipher {
        Cipher::XChaCha20Poly1305 => XChaCha20Poly1305::new_from_slice(key)
            .map_err(|_| VaultError::Encrypt)?
            .encrypt(XNonce::from_slice(&nonce), plaintext)
            .map_err(|_| VaultError::Encrypt)?,
        Cipher::Aes256Gcm => Aes256Gcm::new_from_slice(key)
            .map_err(|_| VaultError::Encrypt)?
            .encrypt(Nonce::from_slice(&nonce), plaintext)
            .map_err(|_| VaultError::Encrypt)?,
    };
    Ok((nonce, ct))
}

fn unseal(cipher: Cipher, key: &[u8; KEY_LEN], nonce: &[u8], ct: &[u8]) -> Result<Vec<u8>, VaultError> {
    let pt = match cipher {
        Cipher::XChaCha20Poly1305 => XChaCha20Poly1305::new_from_slice(key)
            .map_err(|_| VaultError::Decrypt)?
            .decrypt(XNonce::from_slice(nonce), ct),
        Cipher::Aes256Gcm => Aes256Gcm::new_from_slice(key)
            .map_err(|_| VaultError::Decrypt)?
            .decrypt(Nonce::from_slice(nonce), ct),
    };
    pt.map_err(|_| VaultError::Decrypt)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("fw-vault-test-{}-{name}.json", std::process::id()));
        let _ = fs::remove_file(&p);
        p
    }

    fn sample() -> Entry {
        Entry {
            title: "Example".into(),
            username: "me@example.com".into(),
            password: "correct horse battery staple".into(),
            url: "https://example.com".into(),
            ..Default::default()
        }
    }

    #[test]
    fn passphrase_roundtrip_both_ciphers() {
        for cipher in [Cipher::XChaCha20Poly1305, Cipher::Aes256Gcm] {
            let path = temp_path(&format!("pp-{cipher:?}"));
            let mut s = create_with_passphrase(&path, "pass-123", cipher).unwrap();
            s.vault.add(sample());
            s.save(&path).unwrap();

            let reopened = unlock_with_passphrase(&path, "pass-123").unwrap();
            assert_eq!(reopened.vault.entries.len(), 1);
            assert_eq!(reopened.vault.entries[0].password, "correct horse battery staple");
            assert_eq!(reopened.cipher(), cipher);
            let _ = fs::remove_file(&path);
        }
    }

    #[test]
    fn wrong_passphrase_is_rejected() {
        let path = temp_path("wrong-pp");
        create_with_passphrase(&path, "right", Cipher::XChaCha20Poly1305).unwrap();
        assert!(matches!(unlock_with_passphrase(&path, "wrong"), Err(VaultError::Decrypt)));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn random_key_roundtrip_and_wrong_key_rejected() {
        let path = temp_path("rk");
        let (mut s, recovery) = create_with_random_key(&path, Cipher::Aes256Gcm).unwrap();
        s.vault.add(sample());
        s.save(&path).unwrap();

        let reopened = unlock_with_recovery_key(&path, &recovery).unwrap();
        assert_eq!(reopened.vault.entries.len(), 1);

        let other = format_recovery_key(&generate_random_key());
        assert!(matches!(unlock_with_recovery_key(&path, &other), Err(VaultError::Decrypt)));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn tampered_file_is_rejected() {
        let path = temp_path("tamper");
        let mut s = create_with_passphrase(&path, "pw", Cipher::XChaCha20Poly1305).unwrap();
        s.vault.add(sample());
        s.save(&path).unwrap();

        let mut env: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let ct = env["ciphertext"].as_str().unwrap().to_string();
        let mut bytes = hex::decode(&ct).unwrap();
        bytes[0] ^= 0x01;
        env["ciphertext"] = serde_json::Value::String(hex::encode(bytes));
        fs::write(&path, serde_json::to_vec(&env).unwrap()).unwrap();

        assert!(matches!(unlock_with_passphrase(&path, "pw"), Err(VaultError::Decrypt)));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn nonce_changes_on_every_save() {
        let path = temp_path("nonce");
        let s = create_with_passphrase(&path, "pw", Cipher::XChaCha20Poly1305).unwrap();
        let n1 = read_envelope(&path).unwrap().nonce;
        s.save(&path).unwrap();
        let n2 = read_envelope(&path).unwrap().nonce;
        assert_ne!(n1, n2);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn wrong_unlock_method_is_reported() {
        let path = temp_path("method");
        create_with_passphrase(&path, "pw", Cipher::Aes256Gcm).unwrap();
        assert!(matches!(
            unlock_with_recovery_key(&path, &format_recovery_key(&generate_random_key())),
            Err(VaultError::Format(_))
        ));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn recovery_key_format_roundtrips() {
        let key = generate_random_key();
        let text = format_recovery_key(&key);
        let parsed = parse_recovery_key(&text).unwrap();
        assert_eq!(*parsed, *key);
    }

    #[test]
    fn vault_add_remove_search() {
        let mut v = Vault::default();
        let id = v.add(sample());
        assert_eq!(v.search("EXAMPLE").len(), 1);
        assert!(v.remove(id));
        assert!(v.entries.is_empty());
    }
}
