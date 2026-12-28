//! Validação BIP39 e codificação em tamanho fixo (não revela 12/24 palavras).
use bip39::{Language, Mnemonic};
use zeroize::Zeroizing;

use crate::Result;

pub const MAX_PASSPHRASE: usize = 128;
pub const ENCODED_LEN: usize = 1 + 32 + 1 + MAX_PASSPHRASE;

pub struct Secret {
    pub words: Zeroizing<String>,
    pub passphrase: Zeroizing<String>,
}

pub fn encode(words: &str, passphrase: &str) -> Result<Zeroizing<Vec<u8>>> {
    let clean = Zeroizing::new(words.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase());
    let m = Mnemonic::parse_in(Language::English, clean.as_str())
        .map_err(|_| "seed BIP39 inválida (palavras, checksum ou comprimento)")?;
    let entropy = Zeroizing::new(m.to_entropy());
    if entropy.len() != 16 && entropy.len() != 32 {
        return Err("a seed tem de ter 12 ou 24 palavras".into());
    }
    if passphrase.len() > MAX_PASSPHRASE {
        return Err(format!("passphrase com mais de {MAX_PASSPHRASE} bytes"));
    }
    let mut out = Zeroizing::new(vec![0u8; ENCODED_LEN]);
    out[0] = entropy.len() as u8;
    out[1..1 + entropy.len()].copy_from_slice(&entropy);
    out[33] = passphrase.len() as u8;
    out[34..34 + passphrase.len()].copy_from_slice(passphrase.as_bytes());
    Ok(out)
}

pub fn decode(data: &[u8]) -> Result<Secret> {
    let bad = || "conteúdo da seed inválido".to_string();
    if data.len() != ENCODED_LEN {
        return Err(bad());
    }
    let (elen, plen) = (data[0] as usize, data[33] as usize);
    if (elen != 16 && elen != 32) || plen > MAX_PASSPHRASE {
        return Err(bad());
    }
    let m = Mnemonic::from_entropy(&data[1..1 + elen]).map_err(|_| bad())?;
    let pass = std::str::from_utf8(&data[34..34 + plen]).map_err(|_| bad())?;
    Ok(Secret {
        words: Zeroizing::new(m.to_string()),
        passphrase: Zeroizing::new(pass.to_owned()),
    })
}
