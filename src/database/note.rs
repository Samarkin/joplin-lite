use super::JoplinDatabase;
use crate::decoder::{DecodedMd, DecodedMdContents, DecodedMdType};
use crate::encrypted_cell::EncryptedCell;
use crate::error::JoplinError;
use crate::password::JoplinPasswordProvider;
use std::sync::Arc;

pub struct JoplinNote {
    contents: EncryptedCell<String, String>,
}

impl JoplinNote {
    pub(crate) fn from_md(d: &DecodedMd) -> Option<Arc<JoplinNote>> {
        if d.tp == DecodedMdType::Note && d.deleted_time.is_none() {
            let contents = match &d.contents {
                DecodedMdContents::Unencrypted(body) => EncryptedCell::decrypted(body.clone()),
                DecodedMdContents::Encrypted(data) => EncryptedCell::encrypted(data.clone()),
            };
            Some(Arc::new(JoplinNote { contents }))
        } else {
            None
        }
    }

    pub fn try_get_contents(&self) -> Option<&str> {
        self.contents.try_get().map(String::as_str)
    }

    pub async fn get_contents<P: JoplinPasswordProvider>(
        &self,
        db: &JoplinDatabase<P>,
    ) -> Result<&str, JoplinError> {
        self.contents
            .get_or_decrypt(async |data| db.decrypt_item(data).await)
            .await
            .map(String::as_str)
    }
}
