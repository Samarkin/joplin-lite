use super::JoplinDatabase;
use crate::decoder::DecodedMasterKey;
use crate::encrypted_cell::EncryptedCell;
use crate::encryption::{ENCRYPTION_METHOD_KEY_V1, EncryptedKeyV1};
use crate::error::JoplinError;
use crate::password::JoplinPasswordProvider;
use std::fmt::Write;

struct EncryptedMasterKey {
    encryption_method: u32,
    content: String,
}

pub struct JoplinMasterKey {
    id: String,
    contents: EncryptedCell<EncryptedMasterKey, String>,
}

impl JoplinMasterKey {
    pub fn from_decoded(d: DecodedMasterKey) -> JoplinMasterKey {
        JoplinMasterKey {
            id: d.id,
            contents: EncryptedCell::encrypted(EncryptedMasterKey {
                encryption_method: d.encryption_method,
                content: d.content,
            }),
        }
    }

    pub async fn get_key<P: JoplinPasswordProvider>(
        &self,
        db: &JoplinDatabase<P>,
    ) -> Result<&str, JoplinError> {
        self.contents
            .get_or_decrypt(async |encrypted| {
                if encrypted.encryption_method != ENCRYPTION_METHOD_KEY_V1 {
                    return Err(JoplinError::Encryption(format!(
                        "unsupported encryption type {}",
                        encrypted.encryption_method
                    )));
                }
                let key = EncryptedKeyV1::from_json(&encrypted.content)?;
                let password = db.password_provider.lock().await.get_password(&self.id)?;
                let decrypted = db
                    .run_decryption(move || key.decrypt(password.as_bytes()))
                    .await?;
                let mut decoded = String::with_capacity(decrypted.len() * 2);
                for byte in decrypted {
                    write!(decoded, "{byte:02x}").unwrap();
                }
                Ok(decoded)
            })
            .await
            .map(String::as_str)
    }
}
