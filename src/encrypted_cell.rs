use crate::error::JoplinError;
use tokio::sync::{Mutex, OnceCell};

/// A value that is stored encrypted until first requested, then kept only in decrypted form.
pub(crate) struct EncryptedCell<E, D> {
    encrypted: Mutex<Option<E>>,
    decrypted: OnceCell<D>,
}

impl<E, D> EncryptedCell<E, D> {
    pub fn encrypted(encrypted: E) -> Self {
        EncryptedCell {
            encrypted: Mutex::new(Some(encrypted)),
            decrypted: OnceCell::new(),
        }
    }

    pub fn decrypted(decrypted: D) -> Self {
        EncryptedCell {
            encrypted: Mutex::new(None),
            decrypted: OnceCell::from(decrypted),
        }
    }

    /// Returns the decrypted value if it is already available.
    pub fn try_get(&self) -> Option<&D> {
        self.decrypted.get()
    }

    /// Returns the decrypted value, running `decrypt` on the encrypted one if needed.
    pub async fn get_or_decrypt(
        &self,
        decrypt: impl AsyncFnOnce(&E) -> Result<D, JoplinError>,
    ) -> Result<&D, JoplinError> {
        self.decrypted
            .get_or_try_init(|| async move {
                let mut guard = self.encrypted.lock().await;
                let encrypted = guard
                    .as_ref()
                    .expect("encrypted data must be set until decrypted");
                let decrypted = decrypt(encrypted).await?;
                *guard = None;
                Ok(decrypted)
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn test_decrypted_is_available_immediately() {
        let cell = EncryptedCell::<String, String>::decrypted(String::from("plain"));
        assert_eq!(cell.try_get().map(String::as_str), Some("plain"));
    }

    #[tokio::test]
    async fn test_decrypts_once() {
        let cell = EncryptedCell::<String, String>::encrypted(String::from("secret"));
        assert!(cell.try_get().is_none());

        let calls = AtomicUsize::new(0);
        let decrypt = || {
            async |e: &String| {
                calls.fetch_add(1, Ordering::SeqCst);
                tokio::task::yield_now().await;
                Ok(e.to_uppercase())
            }
        };
        let (a, b) = tokio::join!(
            cell.get_or_decrypt(decrypt()),
            cell.get_or_decrypt(decrypt())
        );

        assert_eq!(a.unwrap(), "SECRET");
        assert_eq!(b.unwrap(), "SECRET");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(cell.try_get().map(String::as_str), Some("SECRET"));
    }

    #[tokio::test]
    async fn test_failure_is_retryable() {
        let cell = EncryptedCell::<String, String>::encrypted(String::from("secret"));

        let result = cell
            .get_or_decrypt(async |_| Err(JoplinError::Encryption(String::from("wrong key"))))
            .await;
        assert!(result.is_err());
        assert!(cell.try_get().is_none());

        let result = cell.get_or_decrypt(async |e| Ok(e.clone())).await;
        assert_eq!(result.unwrap(), "secret");
    }
}
