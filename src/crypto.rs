use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use flate2::read::GzDecoder;
use rand::{Rng, RngCore};
use sha1::{Digest, Sha1};
use sha2::Sha256;
use std::io::Read;

/// RC4 with an explicit keystream state, so we can discard bytes and keep going.
pub struct Rc4 {
    s: [u8; 256],
    i: usize,
    j: usize,
}

impl Rc4 {
    pub fn new(key: &[u8]) -> Rc4 {
        assert!(!key.is_empty(), "rc4 key must not be empty");
        let mut s = [0u8; 256];
        for (i, v) in s.iter_mut().enumerate() {
            *v = i as u8;
        }
        let mut j = 0usize;
        for i in 0..256 {
            j = (j + s[i] as usize + key[i % key.len()] as usize) & 0xff;
            s.swap(i, j);
        }
        Rc4 { s, i: 0, j: 0 }
    }

    pub fn apply(&mut self, data: &mut [u8]) {
        for b in data.iter_mut() {
            self.i = (self.i + 1) & 0xff;
            self.j = (self.j + self.s[self.i] as usize) & 0xff;
            self.s.swap(self.i, self.j);
            let k = self.s[(self.s[self.i] as usize + self.s[self.j] as usize) & 0xff];
            *b ^= k;
        }
    }
}

pub fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    B64.decode(s).map_err(|e| format!("base64 decode: {e}"))
}

pub fn gen_nonce() -> String {
    let mut rng = rand::thread_rng();
    let rand64 = rng.next_u64() as i64;
    let millis = chrono::Utc::now().timestamp_millis();
    let part2 = (millis / 60000) as u64;

    let mut bytes = rand64.to_be_bytes().to_vec();
    let bits = 64 - part2.leading_zeros() as usize;
    let n = if part2 == 0 { 0 } else { bits.div_ceil(8) };
    let raw = part2.to_be_bytes();
    bytes.extend_from_slice(&raw[8 - n..]);
    B64.encode(bytes)
}

pub fn signed_nonce(ssecurity: &str, nonce: &str) -> Result<String, String> {
    let mut h = Sha256::new();
    h.update(b64_decode(ssecurity)?);
    h.update(b64_decode(nonce)?);
    Ok(B64.encode(h.finalize()))
}

pub fn sign(uri: &str, method: &str, signed_nonce: &str, params: &[(String, String)]) -> String {
    let mut s = format!("{}&{}", method.to_uppercase(), uri);
    for (k, v) in params {
        s.push('&');
        s.push_str(k);
        s.push('=');
        s.push_str(v);
    }
    s.push('&');
    s.push_str(signed_nonce);
    B64.encode(Sha1::digest(s.as_bytes()))
}

fn rc4_b64(password: &str, payload: &str) -> Result<String, String> {
    let key = b64_decode(password)?;
    let mut cipher = Rc4::new(&key);
    let mut skip = vec![0u8; 1024];
    cipher.apply(&mut skip);
    let mut buf = payload.as_bytes().to_vec();
    cipher.apply(&mut buf);
    Ok(B64.encode(buf))
}

/// Matches mijiaAPI.miutils.generate_enc_params, including parameter order.
pub fn enc_params(
    uri: &str,
    method: &str,
    signed_nonce: &str,
    nonce: &str,
    mut params: Vec<(String, String)>,
    ssecurity: &str,
) -> Result<Vec<(String, String)>, String> {
    let hash = sign(uri, method, signed_nonce, &params);
    params.push(("rc4_hash__".to_string(), hash));

    for item in params.iter_mut() {
        item.1 = rc4_b64(signed_nonce, &item.1)?;
    }

    let signature = sign(uri, method, signed_nonce, &params);
    params.push(("signature".to_string(), signature));
    params.push(("ssecurity".to_string(), ssecurity.to_string()));
    params.push(("_nonce".to_string(), nonce.to_string()));
    Ok(params)
}

pub fn decrypt(ssecurity: &str, nonce: &str, payload: &str) -> Result<String, String> {
    let sn = signed_nonce(ssecurity, nonce)?;
    let key = b64_decode(&sn)?;
    let mut cipher = Rc4::new(&key);
    let mut skip = vec![0u8; 1024];
    cipher.apply(&mut skip);

    let mut data = b64_decode(payload)?;
    cipher.apply(&mut data);

    if let Ok(text) = String::from_utf8(data.clone()) {
        return Ok(text);
    }

    let mut out = String::new();
    GzDecoder::new(&data[..])
        .read_to_string(&mut out)
        .map_err(|e| format!("gzip: {e}"))?;
    Ok(out)
}

pub fn quote_plus(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn form_encode(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", quote_plus(k), quote_plus(v)))
        .collect::<Vec<_>>()
        .join("&")
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn random_chars(chars: &[u8], n: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..n)
        .map(|_| chars[rng.gen_range(0..chars.len())] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_vector_matches_python() {
        let ssecurity = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";
        let nonce = "AAECAwQFBgcICQoLDA0ODw==";

        let sn = signed_nonce(ssecurity, nonce).unwrap();
        assert_eq!(sn, "orKmTfXSmjxH5buzmMmekQvAJQRKO8dv97WJHL8u8bU=");

        let params = vec![(
            "data".to_string(),
            "{\"fg\":true,\"limit\":300}".to_string(),
        )];
        let out = enc_params(
            "/v2/homeroom/gethome_merged",
            "POST",
            &sn,
            nonce,
            params,
            ssecurity,
        )
        .unwrap();
        let map: std::collections::HashMap<_, _> = out.iter().cloned().collect();

        assert_eq!(map["data"], "A+oqW7bAAdh9trMRBkKMoPAM1oS7TO4=");
        assert_eq!(
            map["rc4_hash__"],
            "PKZ9Dvi9DNB+h/1WAUnKs8tvhfDTHtbpEQU4MQ=="
        );
        assert_eq!(map["signature"], "0X2j1IUoH8cFXuC0ZBimrz+Nwn4=");
        assert_eq!(map["ssecurity"], ssecurity);
        assert_eq!(map["_nonce"], nonce);
    }
}
