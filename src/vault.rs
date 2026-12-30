use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

use crate::crypto::{self, Key, NONCE_LEN, SALT_LEN, TAG_LEN};
use crate::seed::{self, Secret};
use crate::stego::Image;
use crate::{password, Result};

const SLOTS: usize = 70; // C(8,4), o máximo possível
const SLOT: usize = 32 + TAG_LEN;
const SEED_AT: usize = SALT_LEN + SLOTS * SLOT;
const PAYLOAD: usize = SEED_AT + NONCE_LEN + seed::ENCODED_LEN + TAG_LEN;
pub const MIN_N: usize = 3;
pub const MAX_N: usize = 32;
pub const MAX_PASSWORDS: usize = 8;

fn aad(n: usize) -> Vec<u8> {
    [&b"rustegano-v3"[..], &[n as u8]].concat()
}

fn group_key(passwords: &[&str], salt: &[u8]) -> Result<Key> {
    let mut list: Vec<_> = passwords.iter().map(|p| seed::normalize(p)).collect();
    list.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    let size = list.iter().map(|p| 4 + p.len()).sum();
    let mut input = Zeroizing::new(Vec::with_capacity(size));
    for p in &list {
        input.extend_from_slice(&(p.len() as u32).to_le_bytes());
        input.extend_from_slice(p.as_bytes());
    }
    crypto::derive(&input, salt)
}

fn groups(p: usize, m: usize) -> Vec<u32> {
    (0..1u32 << p).filter(|g| g.count_ones() as usize == m).collect()
}

fn seal_payloads(
    plain: &[u8],
    passwords: &[Zeroizing<String>],
    m: usize,
    n: usize,
) -> Result<Vec<Vec<u8>>> {
    let p = passwords.len();
    if !(2..=MAX_PASSWORDS).contains(&p) || !(2..=p).contains(&m) {
        return Err(format!("usa 2 a {MAX_PASSWORDS} passwords e um quórum de pelo menos 2"));
    }
    for pw in passwords {
        password::check(pw)?;
    }
    let normalized: Vec<_> = passwords.iter().map(|x| seed::normalize(x)).collect();
    if normalized.iter().map(|x| x.as_str()).collect::<HashSet<_>>().len() != p {
        return Err("as passwords têm de ser todas diferentes".into());
    }
    let mut block = vec![0u8; PAYLOAD];
    getrandom::getrandom(&mut block).map_err(|e| e.to_string())?;
    let salt = block[..SALT_LEN].to_vec();
    let dek = Zeroizing::new(crypto::random::<32>()?);
    let groups = groups(p, m);
    // Posições aleatórias, para não revelar quantos grupos existem.
    let mut positions: Vec<usize> = (0..SLOTS).collect();
    for i in (1..SLOTS).rev() {
        let r = u64::from_le_bytes(crypto::random::<8>()?);
        positions.swap(i, (r % (i as u64 + 1)) as usize);
    }
    for (group, slot) in groups.iter().zip(positions) {
        let members: Vec<&str> = (0..p)
            .filter(|i| group & (1 << i) != 0)
            .map(|i| passwords[i].as_str())
            .collect();
        let key = group_key(&members, &salt)?;
        // Nonce fixo é seguro: cada chave de grupo cifra uma única vez.
        let ct = crypto::seal(&key, &[0; NONCE_LEN], &*dek, &aad(n))?;
        let at = SALT_LEN + slot * SLOT;
        block[at..at + SLOT].copy_from_slice(&ct);
    }
    let nonce = crypto::random::<NONCE_LEN>()?;
    let ct = crypto::seal(&dek, &nonce, plain, &aad(n))?;
    block[SEED_AT..SEED_AT + NONCE_LEN].copy_from_slice(&nonce);
    block[SEED_AT + NONCE_LEN..].copy_from_slice(&ct);

    let mut shares = Vec::with_capacity(n);
    for _ in 1..n {
        let mut share = vec![0u8; PAYLOAD];
        getrandom::getrandom(&mut share).map_err(|e| e.to_string())?;
        crypto::xor(&mut block, &share);
        shares.push(share);
    }
    shares.push(block);
    Ok(shares)
}

fn open_payloads(payloads: &[Vec<u8>], passwords: &[Zeroizing<String>]) -> Result<Secret> {
    let n = payloads.len();
    if !(MIN_N..=MAX_N).contains(&n) || !(2..=MAX_PASSWORDS).contains(&passwords.len()) {
        return Err("faltam imagens ou passwords".into());
    }
    let mut block = vec![0u8; PAYLOAD];
    for p in payloads {
        crypto::xor(&mut block, p);
    }
    let members: Vec<&str> = passwords.iter().map(|p| p.as_str()).collect();
    let key = group_key(&members, &block[..SALT_LEN])?;
    let aad = aad(n);
    let dek = block[SALT_LEN..SEED_AT]
        .chunks(SLOT)
        .find_map(|c| crypto::open(&key, &[0; NONCE_LEN], c, &aad).ok())
        .ok_or("falhou: passwords erradas ou em número errado, ou imagens incompletas/alteradas")?;
    let dek: Key = Zeroizing::new(dek.as_slice().try_into().map_err(|_| "formato inválido")?);
    let (nonce, ct) = block[SEED_AT..].split_at(NONCE_LEN);
    seed::decode(&crypto::open(&dek, nonce, ct, &aad)?)
}

pub fn create(
    words: &str,
    passphrase: &str,
    inputs: &[PathBuf],
    passwords: &[Zeroizing<String>],
    quorum: usize,
    out_dir: &Path,
) -> Result<Vec<PathBuf>> {
    let n = inputs.len();
    if !(MIN_N..=MAX_N).contains(&n) {
        return Err(format!("são necessárias entre {MIN_N} e {MAX_N} imagens"));
    }
    let plain = seed::encode(words, passphrase)?;

    let mut outputs = Vec::new();
    for p in inputs {
        let out = out_dir.join(p.file_name().ok_or("caminho sem nome de ficheiro")?);
        if out.exists() || outputs.contains(&out) {
            return Err(format!("{} já existe ou está repetido", out.display()));
        }
        outputs.push(out);
    }

    let mut images = inputs.iter().map(|p| Image::load(p)).collect::<Result<Vec<_>>>()?;

    let payloads = seal_payloads(&plain, passwords, quorum, n)?;
    for (img, payload) in images.iter_mut().zip(&payloads) {
        img.embed(payload)?;
    }

    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut written = Vec::new();
    let result = (|| {
        for (img, out) in images.iter().zip(&outputs) {
            img.save(out)?;
            written.push(out.clone());
        }
        // Teste de recuperação a partir do disco, só em memória.
        let back = recover(&outputs, &passwords[passwords.len() - quorum..])?;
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
    if images.len() < MIN_N || images.len() > MAX_N {
        return Err("conjunto de imagens incompleto".into());
    }
    let payloads = images
        .iter()
        .map(|p| Image::load(p)?.extract(PAYLOAD))
        .collect::<Result<Vec<_>>>()?;
    open_payloads(&payloads, passwords)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    fn passwords(n: usize) -> Vec<Zeroizing<String>> {
        (0..n).map(|_| password::generate().unwrap()).collect()
    }

    fn flat_png(path: &Path) {
        let mut enc = png::Encoder::new(fs::File::create(path).unwrap(), 128, 128);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&[100; 128 * 128 * 4]).unwrap();
    }

    #[test]
    fn ciclo_em_disco() {
        let dir = std::env::temp_dir().join(format!("rustegano-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let inputs: Vec<PathBuf> = (0..3).map(|i| dir.join(format!("{i}.png"))).collect();
        inputs.iter().for_each(|p| flat_png(p));

        for quorum in [2usize, 3] {
            let pw = passwords(4);
            let out = create(WORDS, "x", &inputs, &pw, quorum, &dir.join(format!("out-{quorum}"))).unwrap();
            for a in 0..pw.len() {
                for b in (a + 1)..pw.len() {
                    if quorum == 2 {
                        let rev: Vec<_> = out.iter().rev().cloned().collect();
                        let s = recover(&rev, &[pw[a].clone(), pw[b].clone()]).unwrap();
                        assert_eq!(s.words.as_str(), WORDS);
                        assert_eq!(s.passphrase.as_str(), "x");
                    }
                    for c in (b + 1)..pw.len() {
                        if quorum == 3 {
                            let s = recover(&out, &[pw[a].clone(), pw[c].clone(), pw[b].clone()]).unwrap();
                            assert_eq!(s.words.as_str(), WORDS);
                            assert_eq!(s.passphrase.as_str(), "x");
                        }
                    }
                }
            }

            assert!(recover(&out, &pw[..1]).is_err());
            assert!(recover(&out, &pw[..quorum - 1]).is_err());
            if quorum == 2 {
                assert!(recover(&out, &pw).is_err(), "exige exatamente o quórum");
            }
        }

        assert!(recover(&inputs, &passwords(2)).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn falhas() {
        let plain = seed::encode(WORDS, "").unwrap();
        let pw = passwords(3);
        let a = seal_payloads(&plain, &pw, 2, 3).unwrap();
        let two = &pw[..2];
        assert!(open_payloads(&a, two).is_ok());
        let wrong = vec![pw[0].clone(), password::generate().unwrap()];
        assert!(open_payloads(&a, &wrong).is_err());
        let b = seal_payloads(&plain, &pw, 2, 3).unwrap();
        let mix = vec![a[0].clone(), b[1].clone(), a[2].clone()];
        assert!(open_payloads(&mix, two).is_err());
        let dup = vec![a[0].clone(), a[1].clone(), a[1].clone()];
        assert!(open_payloads(&dup, two).is_err());
        for i in [0, SEED_AT, PAYLOAD - 1] {
            let mut t = a.clone();
            t[1][i] ^= 1;
            assert!(open_payloads(&t, two).is_err(), "byte {i}");
        }
        assert!(seal_payloads(&plain, &pw, 1, 3).is_err());
        assert!(seal_payloads(&plain, &pw, 4, 3).is_err());
        assert_eq!(groups(8, 4).len(), SLOTS);
    }

    #[test]
    fn passwords_e_unicode() {
        for weak in ["aaaaaaaaaaaa", "password1234", "123456789012", "curta"] {
            assert!(password::check(weak).is_err(), "{weak}");
        }
        for _ in 0..50 {
            password::check(&password::generate().unwrap()).unwrap();
        }
        // "ã" composto e decomposto dão a mesma chave.
        assert_eq!(seed::normalize("\u{e3}").as_str(), seed::normalize("a\u{303}").as_str());
    }

    #[test]
    fn bip39_propriedades() {
        for i in 0..200 {
            let mut e = vec![0u8; if i % 2 == 0 { 16 } else { 32 }];
            getrandom::getrandom(&mut e).unwrap();
            let words = bip39::Mnemonic::from_entropy(&e).unwrap().to_string();
            let got = seed::decode(&seed::encode(&words, "x").unwrap()).unwrap();
            assert_eq!(got.words.as_str(), words);
        }
    }

    #[test]
    fn png_corrompido_nao_rebenta() {
        let dir = std::env::temp_dir().join(format!("rustegano-fz-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("f.png");
        flat_png(&p);
        let base = fs::read(&p).unwrap();
        for _ in 0..2000 {
            let r = crypto::random::<4>().unwrap();
            let mut m = base.clone();
            let i = u16::from_le_bytes([r[0], r[1]]) as usize % m.len();
            m[i] ^= r[2] | 1;
            m.truncate(m.len() - (r[3] as usize % 8));
            fs::write(&p, &m).unwrap();
            if let Ok(img) = Image::load(&p) {
                let _ = img.extract(PAYLOAD);
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }
}