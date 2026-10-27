use age::x25519;
use secrecy::SecretString;
use zeroize::Zeroizing;

use crate::error::{Error, Result};

/// Generates a new X25519 identity and its public recipient.
pub fn generate_identity() -> (x25519::Identity, x25519::Recipient) {
    let identity = x25519::Identity::generate();
    let recipient = identity.to_public();
    (identity, recipient)
}

/// Parses an identity file, ignoring comments and blank lines.
pub fn parse_identity(contents: &[u8]) -> Result<x25519::Identity> {
    let text = std::str::from_utf8(contents)
        .map_err(|_| Error::Crypto("identity file is not valid UTF-8".to_owned()))?;

    let secret = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .ok_or_else(|| Error::Crypto("identity file contains no secret key".to_owned()))?;

    secret
        .parse::<x25519::Identity>()
        .map_err(|reason| Error::Crypto(format!("invalid identity: {reason}")))
}

/// Parses an age recipient.
pub fn parse_recipient(value: &str) -> Result<x25519::Recipient> {
    value
        .trim()
        .parse::<x25519::Recipient>()
        .map_err(|reason| Error::Crypto(format!("invalid recipient: {reason}")))
}

/// Encrypts profile bytes for a recipient.
pub fn encrypt_profile(recipient: &x25519::Recipient, plaintext: &[u8]) -> Result<Vec<u8>> {
    age::encrypt(recipient, plaintext)
        .map_err(|err| Error::Crypto(format!("could not encrypt profile: {err}")))
}

/// Decrypts profile bytes with an identity.
pub fn decrypt_profile(
    identity: &x25519::Identity,
    ciphertext: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    age::decrypt(identity, ciphertext)
        .map(Zeroizing::new)
        .map_err(|err| Error::Crypto(format!("could not decrypt profile: {err}")))
}

/// Encrypts identity bytes with a passphrase.
pub fn encrypt_identity(passphrase: SecretString, plaintext: &[u8]) -> Result<Vec<u8>> {
    let recipient = age::scrypt::Recipient::new(passphrase);

    age::encrypt(&recipient, plaintext)
        .map_err(|err| Error::Crypto(format!("could not encrypt identity: {err}")))
}

/// Decrypts identity bytes with a passphrase.
pub fn decrypt_identity(passphrase: SecretString, ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let identity = age::scrypt::Identity::new(passphrase);

    age::decrypt(&identity, ciphertext)
        .map(Zeroizing::new)
        .map_err(|err| Error::Crypto(format!("could not decrypt identity: {err}")))
}

/// Returns the public recipient for an identity.
pub fn recipient_for(identity: &x25519::Identity) -> x25519::Recipient {
    identity.to_public()
}

/// Serializes an identity as an age secret key.
pub fn identity_secret(identity: &x25519::Identity) -> SecretString {
    identity.to_string()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;
    use secrecy::ExposeSecret;

    #[test]
    fn encrypts_and_decrypts_profiles() {
        let (identity, recipient) = generate_identity();
        let plaintext = b"FOO=bar\n";

        let ciphertext = encrypt_profile(&recipient, plaintext).expect("encrypt");
        let decrypted = decrypt_profile(&identity, &ciphertext).expect("decrypt");

        assert_eq!(decrypted.as_slice(), plaintext);
    }

    #[test]
    fn rejects_tampered_ciphertext() {
        let (identity, recipient) = generate_identity();
        let mut ciphertext = encrypt_profile(&recipient, b"FOO=bar\n").expect("encrypt");
        let last = ciphertext.len() - 1;
        ciphertext[last] ^= 0x01;

        assert!(decrypt_profile(&identity, &ciphertext).is_err());
    }

    #[test]
    fn parses_identity_files_and_recipients() {
        let (identity, recipient) = generate_identity();
        let secret = identity_secret(&identity);
        let contents = format!("# comment\n{}\n", secret.expose_secret());

        let parsed = parse_identity(contents.as_bytes()).expect("identity");
        assert_eq!(parsed.to_public().to_string(), recipient.to_string());

        let parsed_recipient = parse_recipient(&recipient.to_string()).expect("recipient");
        assert_eq!(parsed_recipient.to_string(), recipient.to_string());
    }
}
