//! Argon2id, AES-256-GCM e partilha N-of-N por XOR.
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use zeroize::Zeroizing;

use crate::Result;

pub type Key = Zeroizing<[u8; 32]>;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;
pub const TAG_LEN: usize = 16;

// Parâmetros fixos da versão 1 do formato. Mudá-los torna cofres antigos ilegíveis.
const M_KIB: u32 = 128 * 1024;
const T_COST: u32 = 3;
const P_COST: u32 = 1;

pub fn random<const L: usize>() -> Result<[u8; L]> {
    let mut b = [0u8; L];
    getrandom::getrandom(&mut b).map_err(|e| format!("CSPRNG falhou: {e}"))?;
    Ok(b)
}

pub fn derive(password: &[u8], salt: &[u8]) -> Result<Key> {
    let params = Params::new(M_KIB, T_COST, P_COST, Some(32)).map_err(|e| e.to_string())?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password, salt, &mut *key)
        .map_err(|e| e.to_string())?;
    Ok(key)
}

pub fn seal(key: &[u8; 32], nonce: &[u8], msg: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    let c = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
    c.encrypt(Nonce::from_slice(nonce), Payload { msg, aad })
        .map_err(|_| "falha ao cifrar".into())
}

pub fn open(key: &[u8; 32], nonce: &[u8], ct: &[u8], aad: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let c = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
    c.decrypt(Nonce::from_slice(nonce), Payload { msg: ct, aad })
        .map(Zeroizing::new)
        .map_err(|_| "autenticação falhou".into())
}

pub fn split(secret: &[u8; 32], n: usize) -> Result<Vec<Key>> {
    let mut last = Zeroizing::new(*secret);
    let mut shares = Vec::with_capacity(n);
    for _ in 1..n {
        let s = Zeroizing::new(random::<32>()?);
        last.iter_mut().zip(s.iter()).for_each(|(a, b)| *a ^= b);
        shares.push(s);
    }
    shares.push(last);
    Ok(shares)
}

pub fn combine(shares: &[Key]) -> Key {
    let mut out = Zeroizing::new([0u8; 32]);
    for s in shares {
        out.iter_mut().zip(s.iter()).for_each(|(a, b)| *a ^= b);
    }
    out
}
