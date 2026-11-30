use super::JoplinDatabase;
use crate::decoder::DecodedMasterKey;
use crate::encryption::{ENCRYPTION_METHOD_KEY_V1, EncryptedKeyV1};
use crate::error::JoplinError;
use crate::password::JoplinPasswordProvider;
use std::fmt::Write;
use std::sync::Arc;
use tokio::sync::Mutex;

enum KeyContents {
    Encrypted {
        encryption_method: u32,
        content: String,
    },
    Decrypted(String),
}

pub struct JoplinMasterKey {
    id: String,
    contents: Mutex<KeyContents>,
}

impl JoplinMasterKey {
    pub fn from_decoded(d: DecodedMasterKey) -> JoplinMasterKey {
        JoplinMasterKey {
            id: d.id,
            contents: Mutex::new(KeyContents::Encrypted {
                encryption_method: d.encryption_method,
                content: d.content,
            }),
        }
    }

    pub async fn get_key<P: JoplinPasswordProvider>(
        &self,
        db: &JoplinDatabase<P>,
    ) -> Result<String, JoplinError> {
        let mut contents = self.contents.lock().await;
        match &*contents {
            KeyContents::Encrypted {
                encryption_method,
                content,
            } => {
                if *encryption_method == ENCRYPTION_METHOD_KEY_V1 {
                    let key = EncryptedKeyV1::from_json(content)?;
                    let password = db.password_provider.lock().await.get_password(&self.id)?;
                    let permit = Arc::clone(&db.decryption_permits)
                        .acquire_owned()
                        .await
                        .expect("semaphore stays open during the database lifetime");
                    let decrypted = tokio::task::spawn_blocking(move || {
                        let _permit = permit; // transfer ownership
                        key.decrypt(password.as_bytes())
                    })
                    .await
                    .unwrap()?;
                    let mut decoded = String::with_capacity(decrypted.len() * 2);
                    for byte in decrypted {
                        write!(decoded, "{byte:02x}").unwrap();
                    }
                    *contents = KeyContents::Decrypted(decoded.clone());
                    Ok(decoded)
                } else {
                    Err(JoplinError::Encryption(format!(
                        "unsupported encryption type {}",
                        encryption_method
                    )))
                }
            }
            KeyContents::Decrypted(d) => Ok(d.clone()),
        }
    }
}
