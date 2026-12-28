//! Formato v1. Cada imagem leva: salt | nonce | AES-GCM(chave da password, corpo).
//! corpo = vault_id(16) | n(1) | índice(1) | share(32) | seed_nonce(12) | seed_cifrada
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

use crate::crypto::{self, Key, NONCE_LEN, SALT_LEN, TAG_LEN};
use crate::seed::{self, Secret};
use crate::stego::Image;
use crate::Result;

const AAD: &[u8] = b"rustegano-v1";
const SEED_CT: usize = seed::ENCODED_LEN + TAG_LEN;
const BODY: usize = 16 + 1 + 1 + 32 + NONCE_LEN + SEED_CT;
const PAYLOAD: usize = SALT_LEN + NONCE_LEN + BODY + TAG_LEN;
pub const MIN_N: usize = 3;
pub const MAX_N: usize = 32;
pub const MIN_PASSWORD: usize = 12;

fn seed_aad(id: &[u8], n: u8) -> Vec<u8> {
    [AAD, id, &[n]].concat()
}

pub fn create(
    words: &str,
    passphrase: &str,
    inputs: &[PathBuf],
    passwords: &[Zeroizing<String>],
    out_dir: &Path,
) -> Result<Vec<PathBuf>> {
    let n = inputs.len();
    if !(MIN_N..=MAX_N).contains(&n) || passwords.len() != n {
        return Err(format!("são necessárias entre {MIN_N} e {MAX_N} imagens, uma password por imagem"));
    }
    if passwords.iter().any(|p| p.chars().count() < MIN_PASSWORD) {
        return Err(format!("cada password precisa de pelo menos {MIN_PASSWORD} caracteres"));
    }
    if passwords.iter().map(|p| p.as_str()).collect::<HashSet<_>>().len() != n {
        return Err("as passwords têm de ser todas diferentes".into());
    }
    let plain = seed::encode(words, passphrase)?;

    let mut outputs = Vec::new();
    for p in inputs {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("imagem");
        let file_name = format!("{stem}.png");
        let out = out_dir.join(file_name);
        if out.exists() || outputs.contains(&out) {
            return Err(format!("{} já existe ou está repetido", out.display()));
        }
        outputs.push(out);
    }
    // Carrega tudo antes de escrever qualquer coisa.
    let mut images = inputs.iter().map(|p| Image::load(p)).collect::<Result<Vec<_>>>()?;

    let dek = Zeroizing::new(crypto::random::<32>()?);
    let id = crypto::random::<16>()?;
    let seed_nonce = crypto::random::<NONCE_LEN>()?;
    let seed_ct = crypto::seal(&dek, &seed_nonce, &plain, &seed_aad(&id, n as u8))?;
    let shares = crypto::split(&dek, n)?;

    for (i, img) in images.iter_mut().enumerate() {
        let salt = crypto::random::<SALT_LEN>()?;
        let nonce = crypto::random::<NONCE_LEN>()?;
        let key = crypto::derive(passwords[i].as_bytes(), &salt)?;
        let mut body = Zeroizing::new(Vec::with_capacity(BODY));
        body.extend_from_slice(&id);
        body.extend_from_slice(&[n as u8, i as u8]);
        body.extend_from_slice(&*shares[i]);
        body.extend_from_slice(&seed_nonce);
        body.extend_from_slice(&seed_ct);
        let ct = crypto::seal(&key, &nonce, &body, AAD)?;
        img.embed(&[&salt[..], &nonce[..], &ct[..]].concat())?;
    }

    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut written = Vec::new();
    let result = (|| {
        for (img, out) in images.iter().zip(&outputs) {
            img.save(out)?;
            written.push(out.clone());
        }
        // Teste de recuperação a partir do disco, só em memória.
        let back = recover(&outputs, passwords)?;
        if seed::encode(&back.words, &back.passphrase)? != plain {
            return Err("o teste de recuperação não coincide".to_string());
        }
        Ok(())
    })();
    if let Err(e) = result {
        for f in &written {
            let _ = fs::remove_file(f);
        }
        return Err(e);
    }
    Ok(outputs)
}

pub fn recover(images: &[PathBuf], passwords: &[Zeroizing<String>]) -> Result<Secret> {
    if images.len() < MIN_N || images.len() > MAX_N || passwords.len() != images.len() {
        return Err("conjunto de imagens incompleto".into());
    }
    let mut common: Option<(Vec<u8>, Vec<u8>)> = None; // (id|n, nonce|cifra)
    let mut seen = HashSet::new();
    let mut shares: Vec<Key> = Vec::new();

    for (path, password) in images.iter().zip(passwords) {
        let data = Image::load(path)?.extract(PAYLOAD)?;
        let (salt, rest) = data.split_at(SALT_LEN);
        let (nonce, ct) = rest.split_at(NONCE_LEN);
        let key = crypto::derive(password.as_bytes(), salt)?;
        let body = crypto::open(&key, nonce, ct, AAD).map_err(|_| {
            format!("{}: password errada, imagem alterada ou sem cofre", path.display())
        })?;
        if body.len() != BODY {
            return Err("formato inválido".into());
        }
        let head = (body[..17].to_vec(), body[50..].to_vec());
        if common.get_or_insert_with(|| head.clone()) != &head {
            return Err("as imagens pertencem a cofres diferentes".into());
        }
        if !seen.insert(body[17]) {
            return Err("há uma imagem repetida".into());
        }
        let mut share = Zeroizing::new([0u8; 32]);
        share.copy_from_slice(&body[18..50]);
        shares.push(share);
    }

    let (head, blob) = common.ok_or("sem imagens")?;
    let n = head[16];
    if n as usize != images.len() {
        return Err(format!("o cofre exige {n} imagens; recebidas {}", images.len()));
    }
    let dek = crypto::combine(&shares);
    let (nonce, ct) = blob.split_at(NONCE_LEN);
    let plain = crypto::open(&dek, nonce, ct, &seed_aad(&head[..16], n))?;
    seed::decode(&plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    #[test]
    fn ciclo_completo_e_falhas() {
        let dir = std::env::temp_dir().join(format!("rustegano-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let inputs: Vec<PathBuf> = (0..4)
            .map(|i| {
                let p = dir.join(format!("{i}.png"));
                let file = fs::File::create(&p).unwrap();
                let mut enc = png::Encoder::new(file, 64, 64);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header().unwrap().write_image_data(&vec![100; 64 * 64 * 4]).unwrap();
                p
            })
            .collect();
        let pw: Vec<_> = (0..4).map(|i| Zeroizing::new(format!("password-teste-{i}"))).collect();

        let out = create(WORDS, "extra", &inputs, &pw, &dir.join("out")).unwrap();
        let s = recover(&out, &pw).unwrap();
        assert_eq!((s.words.as_str(), s.passphrase.as_str()), (WORDS, "extra"));

        // Ordem trocada funciona.
        let rev: Vec<_> = out.iter().rev().cloned().collect();
        let rpw: Vec<_> = pw.iter().rev().cloned().collect();
        assert!(recover(&rev, &rpw).is_ok());
        // Falta uma imagem.
        assert!(recover(&out[..3], &pw[..3]).is_err());
        // Password errada.
        let mut bad = pw.clone();
        bad[2] = Zeroizing::new("password-errada-x".into());
        assert!(recover(&out, &bad).is_err());
        // Imagem repetida.
        let mut dup = out.clone();
        dup[3] = dup[0].clone();
        let mut dpw = pw.clone();
        dpw[3] = dpw[0].clone();
        assert!(recover(&dup, &dpw).is_err());
        // Mistura de cofres.
        let other = create(WORDS, "", &inputs, &pw, &dir.join("out2")).unwrap();
        let mut mix = out.clone();
        mix[1] = other[1].clone();
        assert!(recover(&mix, &pw).is_err());

        fs::remove_dir_all(dir).unwrap();
    }
}
