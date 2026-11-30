use super::JoplinDatabase;
use crate::database::Cache;
use crate::database::note::JoplinNote;
use crate::decoder::{DecodedMd, DecodedMdContents, DecodedMdType};
use crate::encrypted_cell::EncryptedCell;
use crate::{JoplinError, JoplinPasswordProvider};
use std::str::FromStr;
use std::sync::Arc;

struct Contents {
    title: String,
    order: u64,
}

pub struct JoplinNotebook {
    contents: EncryptedCell<String, Contents>,
    notebooks: Vec<JoplinNotebook>,
    notes: Vec<Arc<JoplinNote>>,
}

impl JoplinNotebook {
    pub(super) fn from_md(d: &DecodedMd, cache: &Cache) -> Option<JoplinNotebook> {
        if d.tp == DecodedMdType::Folder && d.deleted_time.is_none() {
            let mut notebooks = Vec::new();
            let mut notes = Vec::new();
            for c in cache.get_children(&Some(d.id.clone())) {
                if let Some(note) = JoplinNote::from_md(c) {
                    notes.push(note);
                }
                if let Some(note) = JoplinNotebook::from_md(c, cache) {
                    notebooks.push(note);
                }
            }
            let contents = match &d.contents {
                DecodedMdContents::Unencrypted(s) => EncryptedCell::decrypted(Contents {
                    title: s.clone(),
                    order: d.order,
                }),
                DecodedMdContents::Encrypted(s) => EncryptedCell::encrypted(s.clone()),
            };
            Some(JoplinNotebook {
                contents,
                notebooks,
                notes,
            })
        } else {
            None
        }
    }

    pub fn try_get_title(&self) -> Option<&str> {
        self.contents.try_get().map(|c| c.title.as_ref())
    }

    pub async fn get_title<P: JoplinPasswordProvider>(
        &self,
        db: &JoplinDatabase<P>,
    ) -> Result<&str, JoplinError> {
        self.contents
            .get_or_decrypt(async |data| {
                let decrypted = db.decrypt_item(data).await?;
                let lines = decrypted.lines();
                let mut title = None;
                let mut order = 0u64;

                for line in lines {
                    if title.is_none() {
                        title = Some(String::from(line));
                        continue;
                    } else if line.is_empty() {
                        continue;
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
                    title: title.unwrap_or_default(),
                    order,
                })
            })
            .await
            .map(|c| c.title.as_ref())
    }

    pub fn get_notebooks(&self) -> &Vec<JoplinNotebook> {
        &self.notebooks
    }

    pub fn get_notes(&self) -> &Vec<Arc<JoplinNote>> {
        &self.notes
    }
}
