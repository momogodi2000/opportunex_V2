use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum VaultError {
    #[error("mot de passe trop court")]
    Weak,
    #[error("mot de passe, phrase ou données incorrects")]
    Denied,
}
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct Key([u8; 32]);
impl Key {
    pub fn hex(&self) -> zeroize::Zeroizing<String> {
        hex::encode(self.0).into()
    }
}
/// Fichier public du coffre : la clé de données y figure deux fois, toujours chiffrée.
#[derive(Serialize, Deserialize, Clone)]
pub struct Header {
    version: u8,
    salt: [u8; 16],
    by_password: Vec<u8>,
    salt_phrase: [u8; 16],
    by_phrase: Vec<u8>,
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    OsRng.fill_bytes(&mut b);
    b
}
/// Argon2id : 64 Mio, 3 passages, 1 voie.
fn derive(secret: &str, salt: &[u8]) -> Key {
    let mut k = Key([0; 32]);
    Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(64 * 1024, 3, 1, Some(32)).expect("paramètres fixes"),
    )
    .hash_password_into(secret.as_bytes(), salt, &mut k.0)
    .expect("tailles fixes");
    k
}
pub fn seal(key: &Key, data: &[u8], context: &[u8]) -> Vec<u8> {
    let nonce = random::<24>();
    let c = XChaCha20Poly1305::new((&key.0).into());
    let mut out = nonce.to_vec();
    out.extend(
        c.encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: data,
                aad: context,
            },
        )
        .expect("chiffrement"),
    );
    out
}
pub fn open(key: &Key, sealed: &[u8], context: &[u8]) -> Result<Vec<u8>, VaultError> {
    if sealed.len() < 40 {
        return Err(VaultError::Denied);
    }
    let (n, c) = sealed.split_at(24);
    XChaCha20Poly1305::new((&key.0).into())
        .decrypt(
            XNonce::from_slice(n),
            Payload {
                msg: c,
                aad: context,
            },
        )
        .map_err(|_| VaultError::Denied)
}
fn unwrap(secret: &str, salt: &[u8], sealed: &[u8], ctx: &[u8]) -> Result<Key, VaultError> {
    let mut v = open(&derive(secret, salt), sealed, ctx)?;
    let k = <[u8; 32]>::try_from(v.as_slice())
        .map(Key)
        .map_err(|_| VaultError::Denied);
    v.zeroize();
    k
}
/// Crée le coffre et renvoie la phrase de secours de 12 mots, montrée une seule fois.
pub fn create(password: &str) -> Result<(Header, Key, String), VaultError> {
    if password.chars().count() < 12 {
        return Err(VaultError::Weak);
    }
    let data = Key(random());
    let phrase = bip39::Mnemonic::from_entropy(&random::<16>())
        .expect("128 bits")
        .to_string();
    let (salt, salt_phrase) = (random(), random());
    let h = Header {
        version: 1,
        salt,
        by_password: seal(
            &derive(password, &salt),
            &data.0,
            b"opportunex:motdepasse:1",
        ),
        salt_phrase,
        by_phrase: seal(
            &derive(&phrase, &salt_phrase),
            &data.0,
            b"opportunex:phrase:1",
        ),
    };
    Ok((h, data, phrase))
}
pub fn unlock(h: &Header, password: &str) -> Result<Key, VaultError> {
    unwrap(
        password,
        &h.salt,
        &h.by_password,
        b"opportunex:motdepasse:1",
    )
}
/// La phrase rend l'accès et impose un nouveau mot de passe.
pub fn recover(h: &Header, phrase: &str, new_password: &str) -> Result<(Header, Key), VaultError> {
    let clean = phrase
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let k = unwrap(&clean, &h.salt_phrase, &h.by_phrase, b"opportunex:phrase:1")?;
    Ok((set_password(h, &k, new_password)?, k))
}
pub fn set_password(h: &Header, key: &Key, new_password: &str) -> Result<Header, VaultError> {
    if new_password.chars().count() < 12 {
        return Err(VaultError::Weak);
    }
    let mut n = h.clone();
    n.salt = random();
    n.by_password = seal(
        &derive(new_password, &n.salt),
        &key.0,
        b"opportunex:motdepasse:1",
    );
    Ok(n)
}
/// Attente après des échecs répétés : 5 essais libres, puis 30 s, 1 min, 2 min… jusqu'à 1 h.
pub fn wait_seconds(failures: u32) -> u64 {
    if failures < 5 {
        0
    } else {
        (30u64 << (failures - 5).min(7)).min(3600)
    }
}
