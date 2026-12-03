use super::JoplinDatabase;
use crate::decoder::{DecodedMd, DecodedMdContents, DecodedMdType, DeserializedItem};
use crate::encrypted_cell::EncryptedCell;
use crate::error::JoplinError;
use crate::password::JoplinPasswordProvider;
use std::str::FromStr;
use std::sync::Arc;

pub struct JoplinNoteContents {
    title: String,
    body: String,
    order: f64,
}

impl JoplinNoteContents {
    pub fn get_title(&self) -> &str {
        &self.title
    }

    pub fn get_body(&self) -> &str {
        &self.body
    }

    pub fn get_order(&self) -> f64 {
        self.order
    }
}

pub struct JoplinNote {
    contents: EncryptedCell<String, JoplinNoteContents>,
}

impl JoplinNote {
    pub(crate) fn from_md(d: &DecodedMd) -> Option<Arc<JoplinNote>> {
        if d.tp == DecodedMdType::Note && d.deleted_time.is_none() {
            let contents = match &d.contents {
                DecodedMdContents::Unencrypted { title, body, order } => {
                    EncryptedCell::decrypted(JoplinNoteContents {
                        title: title.clone(),
                        body: body.clone(),
                        order: *order,
                    })
                }
                DecodedMdContents::Encrypted(data) => EncryptedCell::encrypted(data.clone()),
            };
            Some(Arc::new(JoplinNote { contents }))
        } else {
            None
        }
    }

    fn get_decrypted_contents(decrypted: &str) -> Result<JoplinNoteContents, JoplinError> {
        let item = DeserializedItem::from_serialized(decrypted)?;
        let order = item
            .properties
            .get("order")
            .and_then(|value| f64::from_str(value).ok())
            .unwrap_or_default();
        Ok(JoplinNoteContents {
            title: item.title.to_string(),
            body: item.body.to_string(),
            order,
        })
    }

    pub async fn get_contents<P: JoplinPasswordProvider>(
        &self,
        db: &JoplinDatabase<P>,
    ) -> Result<&JoplinNoteContents, JoplinError> {
        self.contents
            .get_or_decrypt(async |data| {
                Self::get_decrypted_contents(&db.decrypt_item(data).await?)
            })
            .await
    }
}
