use bip39::{Language, Mnemonic};
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

use crate::Result;

pub const MAX_PASSPHRASE: usize = 128;
pub const ENCODED_LEN: usize = 1 + 32 + 1 + MAX_PASSPHRASE;

pub struct Secret {
    pub words: Zeroizing<String>,
    pub passphrase: Zeroizing<String>,
}

pub fn normalize(text: &str) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity(text.len() * 18));
    text.nfkd().for_each(|c| out.push(c));
    out
}

pub fn encode(words: &str, passphrase: &str) -> Result<Zeroizing<Vec<u8>>> {
    let mut clean = Zeroizing::new(String::with_capacity(words.len() * 2));
    for word in words.split_whitespace() {
        if !clean.is_empty() {
            clean.push(' ');
        }
        word.chars().for_each(|c| clean.push(c.to_ascii_lowercase()));
    }
    let passphrase = normalize(passphrase);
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