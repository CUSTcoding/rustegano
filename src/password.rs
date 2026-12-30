use zeroize::Zeroizing;

use crate::{crypto, seed, Result};

const ALPHABET: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";

pub fn generate() -> Result<Zeroizing<String>> {
    let bytes = Zeroizing::new(crypto::random::<16>()?);
    let mut out = Zeroizing::new(String::with_capacity(19));
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push('-');
        }
        out.push(ALPHABET[(b & 31) as usize] as char);
    }
    Ok(out)
}

pub fn check(password: &str) -> Result<()> {
    let p = seed::normalize(password);
    if p.chars().count() < 12 || u8::from(zxcvbn::zxcvbn(&p, &[]).score()) < 4 {
        return Err("password fraca: usa `rustegano password` para gerar uma".into());
    }
    Ok(())
}