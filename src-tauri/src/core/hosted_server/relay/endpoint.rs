use sha2::{Digest, Sha256};
use std::{io::Read, path::PathBuf};
use tokio::process::Command;

const NAME: &str = "relay.hikyou.net";
const PIN: Option<&str> = option_env!("HIKYOU_BUNDLED_RELAY_SHA256");

pub(super) struct Endpoint {
    binary: PathBuf,
    identity: PathBuf,
    bundled: bool,
}

impl Endpoint {
    pub(super) fn resolve(role: &str) -> Option<Self> {
        if !matches!(role, "host" | "guest") {
            return None;
        }
        #[cfg(debug_assertions)]
        if let Some(binary) = std::env::var_os("HIKYOU_RELAY_BIN") {
            let key = format!("HIKYOU_RELAY_{}_CERTS", role.to_ascii_uppercase());
            let identity = std::env::var_os(key)?;
            return Self::checked(binary.into(), identity.into(), role, false);
        }
        PIN?;
        if !cfg!(windows) {
            return None;
        }
        let binary = std::env::current_exe()
            .ok()?
            .with_file_name("hikyou-relay.exe");
        let identity = dirs::data_local_dir()?
            .join("Hikyou/Relay/identity")
            .join(role);
        Self::checked(binary, identity, role, true)
    }

    fn checked(binary: PathBuf, identity: PathBuf, role: &str, bundled: bool) -> Option<Self> {
        if !binary.is_absolute() || !identity.is_absolute() || !binary.is_file() {
            return None;
        }
        let ext = if cfg!(windows) { "sealed" } else { "key" };
        for name in ["ca.crt", "host.crt", "guest.crt", &format!("{role}.{ext}")] {
            if !identity.join(name).is_file() {
                return None;
            }
        }
        Some(Self {
            binary,
            identity,
            bundled,
        })
    }

    pub(super) async fn command(role: &'static str) -> Result<Command, String> {
        let endpoint = Self::resolve(role).ok_or("relay_not_configured")?;
        let mut cmd = Command::new(&endpoint.binary);
        if endpoint.bundled {
            let pin = PIN.ok_or("relay_not_configured")?;
            let binary = endpoint.binary;
            tokio::task::spawn_blocking(move || verify(&binary, pin))
                .await
                .map_err(|_| "relay_verification_failed")??;
            cmd.env("HIKYOU_RELAY_NAME", NAME)
                .env("HIKYOU_RELAY_ADDR", format!("{NAME}:18443"))
                .env("HIKYOU_RELAY_TRANSPORT", "auto");
        }
        cmd.arg(format!("{role}-game")).arg(endpoint.identity);
        Ok(cmd)
    }
}

fn verify(path: &std::path::Path, expected: &str) -> Result<(), String> {
    let mut file = std::fs::File::open(path).map_err(|_| "relay_binary_missing")?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 32768];
    loop {
        let n = file.read(&mut buffer).map_err(|_| "relay_read_failed")?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    if hex::encode(hash.finalize()) != expected {
        return Err("relay_binary_mismatch".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_identity_and_replaced_binary_are_rejected() -> Result<(), Box<dyn std::error::Error>>
    {
        let tmp = tempfile::tempdir()?;
        let binary = tmp.path().join("relay.exe");
        std::fs::write(&binary, b"test")?;
        let pin = hex::encode(Sha256::digest(b"test"));
        verify(&binary, &pin)?;
        assert!(Endpoint::checked(binary.clone(), tmp.path().into(), "host", true).is_none());
        std::fs::write(&binary, b"replacement")?;
        assert!(verify(&binary, &pin).is_err());
        Ok(())
    }
}
