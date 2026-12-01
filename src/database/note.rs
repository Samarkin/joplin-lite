use super::JoplinDatabase;
use crate::decoder::{DecodedMd, DecodedMdContents, DecodedMdType};
use crate::encrypted_cell::EncryptedCell;
use crate::error::JoplinError;
use crate::password::JoplinPasswordProvider;
use std::str::FromStr;
use std::sync::Arc;

struct Contents {
    body: String,
    order: u64,
}

impl Contents {
    fn get_body(&self) -> &str {
        &self.body
    }
}

pub struct JoplinNote {
    contents: EncryptedCell<String, Contents>,
}

impl JoplinNote {
    pub(crate) fn from_md(d: &DecodedMd) -> Option<Arc<JoplinNote>> {
        if d.tp == DecodedMdType::Note && d.deleted_time.is_none() {
            let contents = match &d.contents {
                DecodedMdContents::Unencrypted(body) => EncryptedCell::decrypted(Contents {
                    order: d.order,
                    body: body.clone(),
                }),
                DecodedMdContents::Encrypted(data) => EncryptedCell::encrypted(data.clone()),
            };
            Some(Arc::new(JoplinNote { contents }))
        } else {
            None
        }
    }

    pub fn try_get_body(&self) -> Option<&str> {
        self.contents.try_get().map(Contents::get_body)
    }

    fn get_contents(decrypted: &str) -> Result<Contents, JoplinError> {
        let lines = decrypted.lines();
        let mut it = lines.rev();
        let mut body = vec![];
        let mut order = 0u64;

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
                order = u64::from_str(value).unwrap_or_default();
            }
        }
        Ok(Contents {
            body: body.join("\n"),
            order,
        })
    }

    pub async fn get_body<P: JoplinPasswordProvider>(
        &self,
        db: &JoplinDatabase<P>,
    ) -> Result<&str, JoplinError> {
        self.contents
            .get_or_decrypt(async |data| Self::get_contents(&db.decrypt_item(data).await?))
            .await
            .map(Contents::get_body)
    }
}
