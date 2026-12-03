use super::JoplinDatabase;
use crate::decoder::{DecodedMd, DecodedMdContents, DecodedMdType};
use crate::encrypted_cell::EncryptedCell;
use crate::error::JoplinError;
use crate::password::JoplinPasswordProvider;
use std::str::FromStr;
use std::sync::Arc;

pub struct JoplinNoteContents {
    body: String,
    order: f64,
}

impl JoplinNoteContents {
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
                DecodedMdContents::Unencrypted(body) => {
                    EncryptedCell::decrypted(JoplinNoteContents {
                        order: d.order,
                        body: body.clone(),
                    })
                }
                DecodedMdContents::Encrypted(data) => EncryptedCell::encrypted(data.clone()),
            };
            Some(Arc::new(JoplinNote { contents }))
        } else {
            None
        }
    }

    pub async fn get_contents<P: JoplinPasswordProvider>(
        &self,
        db: &JoplinDatabase<P>,
    ) -> Result<&JoplinNoteContents, JoplinError> {
        self.contents
            .get_or_decrypt(async |data| {
                let decrypted = db.decrypt_item(data).await?;
                let lines = decrypted.lines();
                let mut it = lines.rev();
                let mut body = vec![];
                let mut order = 0f64;

                while let Some(line) = it.next() {
                    if line.is_empty() {
                        while let Some(line) = it.next() {
                            body.push(line);
                        }
                        body.reverse();
                        break;
                    }
                    let Some(idx) = line.find(":") else {
                        return Err(JoplinError::Decode(String::from("invalid property format")));
                    };
                    let key = line[..idx].trim();
                    let value = line[idx + 1..].trim();
                    if key == "order" {
                        order = f64::from_str(value).unwrap_or_default();
                    }
                }
                Ok(JoplinNoteContents {
                    body: body.join("\n"),
                    order,
                })
            })
            .await
    }
}
