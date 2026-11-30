use super::JoplinDatabase;
use crate::decoder::{DecodedMd, DecodedMdContents, DecodedMdType};
use crate::encryption::{ENCRYPTION_METHOD_STRING_V1, EncryptedStringV1};
use crate::error::JoplinError;
use crate::password::JoplinPasswordProvider;
use std::sync::Arc;
use tokio::sync::{Mutex, OnceCell};

struct EncryptedData {
    key_id: String,
    cipher_text: Vec<EncryptedStringV1>,
}

pub struct JoplinNote {
    encrypted: Mutex<Option<String>>,
    decrypted: OnceCell<String>,
}

impl JoplinNote {
    fn parse_encrypted(data: &str) -> Result<EncryptedData, JoplinError> {
        if data.get(0..3) != Some("JED") {
            return Err(JoplinError::Encryption(String::from(
                "malformed encryption header",
            )));
        }
        if data.get(3..5) == Some("01") {
            let Some(length) = data.get(5..11) else {
                return Err(JoplinError::Encryption(String::from(
                    "malformed encryption metadata: too short",
                )));
            };
            let Ok(length) = u32::from_str_radix(length, 16) else {
                return Err(JoplinError::Encryption(String::from(
                    "malformed encryption metadata: failed to parse length",
                )));
            };
            if length < 3 {
                return Err(JoplinError::Encryption(String::from(
                    "malformed encryption metadata: parsed length is too small",
                )));
            }
            let Some(encryption_method) = data.get(11..13) else {
                return Err(JoplinError::Encryption(String::from(
                    "malformed encryption metadata: too short",
                )));
            };
            let Ok(encryption_method) = u32::from_str_radix(encryption_method, 16) else {
                return Err(JoplinError::Encryption(String::from(
                    "malformed encryption metadata: failed to parse encryption method",
                )));
            };
            if encryption_method != ENCRYPTION_METHOD_STRING_V1 {
                return Err(JoplinError::Encryption(format!(
                    "unsupported encryption method: {}",
                    encryption_method
                )));
            }
            let key_id_length = length as usize - 2;
            let Some(key_id) = data.get(13..13 + key_id_length) else {
                return Err(JoplinError::Encryption(String::from(
                    "malformed encryption metadata: too short",
                )));
            };
            let key_id = String::from(key_id);
            let mut cipher_text = Vec::new();
            let mut cursor = 13 + key_id_length;
            while let Some(chunk_length) = data.get(cursor..cursor + 6) {
                let Ok(chunk_length) = u32::from_str_radix(chunk_length, 16) else {
                    return Err(JoplinError::Encryption(String::from(
                        "malformed encryption chunk: failed to parse length",
                    )));
                };
                cursor += 6;
                let Some(chunk_cipher_text) = data.get(cursor..cursor + chunk_length as usize)
                else {
                    return Err(JoplinError::Encryption(String::from(
                        "malformed encryption ciphertext: failed to parse length",
                    )));
                };
                cipher_text.push(EncryptedStringV1::from_json(chunk_cipher_text)?);
                cursor += chunk_length as usize;
            }
            Ok(EncryptedData {
                key_id,
                cipher_text,
            })
        } else {
            Err(JoplinError::Encryption(String::from(
                "unsupported encryption version",
            )))
        }
    }

    pub(crate) fn from_md(d: &DecodedMd) -> Option<Arc<JoplinNote>> {
        if d.tp == DecodedMdType::Note && d.deleted_time.is_none() {
            let note = match &d.contents {
                DecodedMdContents::Unencrypted(body) => JoplinNote {
                    encrypted: Mutex::new(None),
                    decrypted: OnceCell::from(String::from(body)),
                },
                DecodedMdContents::Encrypted(data) => JoplinNote {
                    encrypted: Mutex::new(Some(String::from(data))),
                    decrypted: OnceCell::new(),
                },
            };
            Some(Arc::new(note))
        } else {
            None
        }
    }

    fn decrypt(cipher_text: &Vec<EncryptedStringV1>, key: &str) -> Result<String, JoplinError> {
        let mut bytes = Vec::new();
        for cipher_text in cipher_text {
            bytes.extend_from_slice(&cipher_text.decrypt(key.as_bytes())?);
        }
        String::from_utf16le(&bytes).map_err(|_| {
            JoplinError::Encryption(String::from(
                "malformed encryption: data is not a valid UTF-16 string",
            ))
        })
    }

    pub fn try_get_contents(&self) -> Option<&str> {
        self.decrypted.get().map(|d| d.as_str())
    }

    pub async fn get_contents<P: JoplinPasswordProvider>(
        &self,
        db: &JoplinDatabase<P>,
    ) -> Result<&str, JoplinError> {
        let s = self
            .decrypted
            .get_or_try_init(|| async {
                let mut encrypted_guard = self.encrypted.lock().await;
                let encrypted = encrypted_guard
                    .as_deref()
                    .expect("encrypted data must be set until decrypted");
                let encrypted = Self::parse_encrypted(encrypted)?;
                let cipher_text = encrypted.cipher_text;
                let key = db.get_master_key(&encrypted.key_id).await?;
                let permit = Arc::clone(&db.decryption_permits)
                    .acquire_owned()
                    .await
                    .expect("semaphore stays open during the database lifetime");
                let decrypted = tokio::task::spawn_blocking(move || {
                    let _permit = permit; // transfer ownership
                    Self::decrypt(&cipher_text, &key)
                })
                .await
                .unwrap()?;
                *encrypted_guard = None; // release memory
                Result::<String, JoplinError>::Ok(decrypted)
            })
            .await?;

        Ok(s)
    }
}
