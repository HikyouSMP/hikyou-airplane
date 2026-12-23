//! セキュアストレージのプラットフォーム抽象レイヤー
//!
//! Backend availability alone never authorizes persistence. Only a measured
//! TPM with an additional user-bound protection layer can opt in.
//!
//! `SecureStorage` トレイトで実装を隠蔽しているため、
//! 将来のプラットフォーム対応時も呼び出し側コードを変えずに乗り換えられる。

use std::sync::OnceLock;
use zeroize::Zeroizing;

pub use diagnostics::SecureStorageDiagnostics;

mod diagnostics;

// Keep the legacy codecs available only for format/compatibility tests.
#[cfg(all(test, target_os = "linux"))]
mod linux;
#[cfg(all(test, target_os = "macos"))]
mod macos;

#[cfg(target_os = "windows")]
pub mod dpapi;
#[cfg(target_os = "windows")]
pub mod tpm;

// ── トレイト ─────────────────────────────────────────────────────────────────

/// プラットフォーム固有の暗号化バックエンド
///
/// - `label` : エントリを識別する文字列。
///     * Windows / Linux : 無視（ファイルパスで区別）
///     * macOS Keychain  : Keychain エントリ名として使用
///       呼び出し規約: デフォルト認証 = `"default"`、アカウント別 = UUID 文字列
///
/// - `decrypt` の戻り値 `Zeroizing<Vec<u8>>` は Drop 時に自動ゼロ化される。
///   呼び出し元は必要以上に長くメモリに保持しないこと。
pub trait SecureStorage: Send + Sync {
    fn permits_persistence(&self) -> bool {
        false
    }
    fn encrypt(&self, label: &str, plaintext: &[u8]) -> Result<Vec<u8>, String>;
    fn decrypt(&self, label: &str, ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>, String>;
    fn backend_name(&self) -> String;
    fn diagnostics(&self) -> SecureStorageDiagnostics {
        SecureStorageDiagnostics::generic(self.backend_name())
    }
}

// ── シングルトン ──────────────────────────────────────────────────────────────

static BACKEND: OnceLock<Box<dyn SecureStorage>> = OnceLock::new();

/// アプリ全体で使用するバックエンドを返す（初回呼び出し時に初期化）。
pub fn backend() -> &'static dyn SecureStorage {
    BACKEND.get_or_init(create_backend).as_ref()
}

pub fn diagnostics() -> SecureStorageDiagnostics {
    let mut info = backend().diagnostics();
    info.session_only = session_only();
    if info.session_only {
        info.backend = "Session only".into();
    }
    info
}

pub(crate) fn session_only() -> bool {
    !backend().permits_persistence()
}

fn create_backend() -> Box<dyn SecureStorage> {
    #[cfg(target_os = "windows")]
    {
        match tpm::TpmStorage::new() {
            Ok(b) => {
                log::info!("[SecureStorage] Backend: {}", b.backend_name());
                log_diagnostics(&b.diagnostics());
                return Box::new(b);
            }
            Err(e) => {
                log::warn!(
                    "[SecureStorage] TPM unavailable; using session-only authentication: {}",
                    e
                );
            }
        }
        log::info!("[SecureStorage] DPAPI alone does not authorize persistence");
        let backend = dpapi::DpapiStorage;
        log_diagnostics(&backend.diagnostics());
        Box::new(backend)
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        log::info!("[SecureStorage] Session only; no approved persistent key backend");
        Box::new(SessionOnly)
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    compile_error!("Secure storage supports Windows, macOS and Linux only");
}

#[cfg(not(target_os = "windows"))]
struct SessionOnly;

#[cfg(not(target_os = "windows"))]
impl SecureStorage for SessionOnly {
    fn encrypt(&self, _: &str, _: &[u8]) -> Result<Vec<u8>, String> {
        Err("Session-only mode forbids disk storage".into())
    }
    fn decrypt(&self, _: &str, _: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
        Err("Session-only mode forbids credential restore".into())
    }
    fn backend_name(&self) -> String {
        "Session only".into()
    }
}

#[cfg(target_os = "windows")]
fn log_diagnostics(diagnostics: &SecureStorageDiagnostics) {
    match serde_json::to_string(diagnostics) {
        Ok(serialized) => log::info!("[SecureStorage] Diagnostics: {}", serialized),
        Err(error) => log::warn!(
            "[SecureStorage] Diagnostics serialization failed: {}",
            error
        ),
    }
}

#[cfg(test)]
mod tests {
    use zeroize::ZeroizeOnDrop;

    #[test]
    fn legacy_backends_do_not_authorize_persistence() {
        use super::SecureStorage;
        #[cfg(target_os = "windows")]
        assert!(!super::dpapi::DpapiStorage.permits_persistence());
        #[cfg(target_os = "linux")]
        assert!(!super::linux::LinuxAesStorage.permits_persistence());
        #[cfg(target_os = "macos")]
        {
            assert!(!super::macos::MacOsAesStorage.permits_persistence());
            assert!(!super::macos::SecureEnclaveStorage.permits_persistence());
        }
    }

    #[test]
    fn aes_gcm_internal_key_state_zeroizes_on_drop() {
        fn assert_zeroize_on_drop<T: ZeroizeOnDrop>() {}

        // Check the exact AES implementation re-exported by aes-gcm.
        assert_zeroize_on_drop::<aes_gcm::aes::Aes256>();
    }
}
