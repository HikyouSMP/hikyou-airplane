//! Shared HTTPS trust policy: OS verification on Windows/macOS, system CA bundle on Linux.

use std::sync::{Arc, OnceLock};

use reqwest::{Client, ClientBuilder};
use rustls::ClientConfig;
use rustls_platform_verifier::BuilderVerifierExt;

fn tls_provider() -> Result<rustls::crypto::CryptoProvider, String> {
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    // Never silently lose the hybrid first offer on a dependency or feature change.
    if provider.kx_groups.first().map(|group| group.name())
        != Some(rustls::NamedGroup::X25519MLKEM768)
    {
        return Err("TLS configuration failed: X25519MLKEM768 is not preferred".into());
    }
    Ok(provider)
}

fn tls_config() -> Result<ClientConfig, String> {
    static CONFIG: OnceLock<ClientConfig> = OnceLock::new();
    if let Some(config) = CONFIG.get() {
        return Ok(config.clone());
    }
    let config = ClientConfig::builder_with_provider(Arc::new(tls_provider()?))
        .with_safe_default_protocol_versions()
        .map_err(|error| format!("TLS configuration failed: {error}"))?
        .with_platform_verifier()
        .map_err(|error| format!("System certificate verifier initialization failed: {error}"))?
        .with_no_client_auth();
    Ok(CONFIG.get_or_init(|| config).clone())
}

pub(crate) fn builder() -> Result<ClientBuilder, String> {
    Ok(Client::builder()
        .use_preconfigured_tls(tls_config()?)
        .https_only(true))
}

pub(crate) fn client() -> Result<Client, String> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }
    let client = builder()?
        .build()
        .map_err(|error| format!("HTTPS client initialization failed: {error}"))?;
    Ok(CLIENT.get_or_init(|| client).clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use rustls::client::danger::ServerCertVerifier;
    use rustls::{ClientConnection, NamedGroup, server::Acceptor};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn hybrid_group_is_offered_first_and_completes_key_agreement() -> TestResult {
        let config = tls_config()?;
        let group = *config
            .crypto_provider()
            .kx_groups
            .first()
            .ok_or("missing group")?;
        let mut client = ClientConnection::new(Arc::new(config), "test.invalid".try_into()?)?;
        let mut wire = Vec::new();
        client.write_tls(&mut wire)?;
        let mut acceptor = Acceptor::default();
        acceptor.read_tls(&mut wire.as_slice())?;
        let accepted = acceptor
            .accept()
            .map_err(|(error, _)| error)?
            .ok_or("missing hello")?;
        let hello = accepted.client_hello();
        let groups = hello.named_groups().ok_or("no supported groups")?;
        assert_eq!(groups.first(), Some(&NamedGroup::X25519MLKEM768));
        assert!(
            groups.contains(&NamedGroup::X25519),
            "lost classical interoperability"
        );

        let initiator = group.start()?;
        let responder = group.start_and_complete(initiator.pub_key())?;
        assert_eq!(responder.group, NamedGroup::X25519MLKEM768);
        let secret = initiator.complete(&responder.pub_key)?;
        assert!(!secret.secret_bytes().is_empty());
        assert!(secret.secret_bytes() == responder.secret.secret_bytes());
        Ok(())
    }

    #[test]
    #[ignore = "connects to Cloudflare for a TLS handshake only; no HTTP request or credentials"]
    fn cloudflare_negotiates_hybrid_tls() -> TestResult {
        let host = "www.cloudflare.com";
        let mut client = ClientConnection::new(Arc::new(tls_config()?), host.try_into()?)?;
        let timeout = std::time::Duration::from_secs(10);
        let mut socket = std::net::TcpStream::connect((host, 443))?;
        socket.set_read_timeout(Some(timeout))?;
        socket.set_write_timeout(Some(timeout))?;
        client.complete_io(&mut socket)?;
        assert!(!client.is_handshaking());
        assert_eq!(
            client.protocol_version(),
            Some(rustls::ProtocolVersion::TLSv1_3)
        );
        assert_eq!(
            client
                .negotiated_key_exchange_group()
                .map(|group| group.name()),
            Some(NamedGroup::X25519MLKEM768)
        );
        Ok(())
    }

    #[test]
    fn clients_initialize_with_the_system_verifier() -> TestResult {
        builder()?.build()?;
        client()?;
        Ok(())
    }

    #[tokio::test]
    async fn plaintext_requests_are_rejected_without_connecting() -> TestResult {
        for client in [client()?, builder()?.build()?] {
            let error = client
                .get("http://127.0.0.1:1/")
                .send()
                .await
                .err()
                .ok_or("HTTP accepted")?;
            assert!(error.is_builder(), "unexpected request error: {error}");
        }
        Ok(())
    }

    #[test]
    fn untrusted_self_signed_certificate_is_rejected() -> TestResult {
        // Public test certificate only; its private key was discarded, never installed.
        let der = base64::engine::general_purpose::STANDARD.decode(concat!(
            "MIIC6TCCAdGgAwIBAgIJAKM2cMZk+kYeMA0GCSqGSIb3DQEBCwUAMCAxHjAcBgNVBAMTFWhpa3lvdS11bnRydXN0ZWQudGVzdDAgFw0yNTAxMDEwMDAwMDBaGA8yMTI1MDEwMTAwMDAwMFowIDEeMBwGA1UEAxMVaGlreW91LXVudHJ1c3RlZC50ZXN0",
            "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAlWU9ha4JdRCn9DA2p+/tigrR8wXqAj2w5Ezg3d2GrrcNnsUsRu1+zZWVwPyKK105hznHYCS9axUB3D68aYBTT4Dc1eGT4YzMRG3+KqjloHReyD4unWnEPMeM6HUkbRY4R6momBEw68874ADsFB7T3FgnnLkW2prJEESWtIV6siYpB5VdsryVNCkpoaT7RqGb5aQYsC7qzCflpMos9ZRPylX4iaPM88V47xOVDamkb/rq+7+qhLBG8AnWbmSlWocf6/XfUlX/nXYZFF0OOqeetHzxpSNvaSH1lF+dRDbrxtYruGm5dCbxMSNX1th4iTrBGBZ3h8tz40kroX9kt2bvsQIDAQAB",
            "oyQwIjAgBgNVHREEGTAXghVoaWt5b3UtdW50cnVzdGVkLnRlc3QwDQYJKoZIhvcNAQELBQADggEBAAp2HS0hw99y/5lqe3k78sGNTY7fTZ+gtvrE1gVKL0YSQBIPWAuNTRJKW6o4WN//h1jB9dTExro1iztpcsfKlV84ji4sIWGdVFCPci8pl0rGKmC09Mbn3ui6K9FJta6rLbtHCAAcSuk39IpZA0gTc5PIppj3UBeNLxm/ww/GQPIFLko0jqYI8MoZGKNcUDh15fvc1N72khEtWK4IgoKrAbQB3vQSaV+Im0DNSVWjsDMiWM4wLxEd2mAD6yHgta607x3gzGiJVmG/IwUsWR5m8yGQgLqRQLsR1qATZh7B9RhtwUqSNuAwQetMMViIDEIywbriCt1jY1u5ptCb099Tg5U="
        ))?;
        let verifier =
            rustls_platform_verifier::Verifier::new(Arc::clone(tls_config()?.crypto_provider()))?;
        let result = verifier.verify_server_cert(
            &rustls::pki_types::CertificateDer::from(der),
            &[],
            &rustls::pki_types::ServerName::try_from("hikyou-untrusted.test")?,
            &[],
            rustls::pki_types::UnixTime::now(),
        );
        assert!(result.is_err(), "untrusted certificate was accepted");
        Ok(())
    }

    #[test]
    fn application_clients_cannot_bypass_the_shared_policy() -> TestResult {
        fn check(directory: &std::path::Path) -> TestResult {
            for entry in std::fs::read_dir(directory)? {
                let path = entry?.path();
                if path.is_dir() {
                    check(&path)?;
                } else if path.extension().is_some_and(|extension| extension == "rs")
                    && path != std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/http.rs")
                {
                    let source = std::fs::read_to_string(&path)?;
                    for bypass in [
                        "Client::new(",
                        "Client::builder(",
                        "ClientBuilder::new(",
                        "reqwest::get(",
                        ".use_preconfigured_tls(",
                        ".danger_accept_invalid_certs(",
                        ".danger_accept_invalid_hostnames(",
                        "rustls::crypto::ring::",
                    ] {
                        assert!(
                            !source.contains(bypass),
                            "TLS policy bypass {bypass} in {}",
                            path.display()
                        );
                    }
                }
            }
            Ok(())
        }
        check(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"))
    }

    #[tokio::test]
    #[ignore = "requires public network access; no credentials or account data are sent"]
    async fn public_https_and_certificate_rejection() -> TestResult {
        let client = builder()?
            .no_proxy()
            .timeout(std::time::Duration::from_secs(15))
            .build()?;
        for url in [
            "https://api.minecraftservices.com/",
            "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json",
            "https://api.modrinth.com/v2/tag/game_version",
        ] {
            client.head(url).send().await?;
        }
        for url in [
            "https://self-signed.badssl.com/",
            "https://expired.badssl.com/",
            "https://wrong.host.badssl.com/",
        ] {
            let error = client
                .head(url)
                .send()
                .await
                .err()
                .ok_or("invalid certificate accepted")?;
            assert!(
                error.is_connect() && !error.is_timeout(),
                "unexpected TLS error for {url}: {error}"
            );
            fn rejected_certificate(error: &(dyn std::error::Error + 'static)) -> bool {
                matches!(
                    error.downcast_ref::<rustls::Error>(),
                    Some(rustls::Error::InvalidCertificate(_))
                ) || error
                    .downcast_ref::<std::io::Error>()
                    .and_then(std::io::Error::get_ref)
                    .is_some_and(|inner| rejected_certificate(inner))
                    || error.source().is_some_and(rejected_certificate)
            }
            assert!(
                rejected_certificate(&error),
                "connection failed without proof of certificate rejection: {error:?}"
            );
        }
        Ok(())
    }
}
