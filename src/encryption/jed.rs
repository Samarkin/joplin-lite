use super::{ENCRYPTION_METHOD_STRING_V1, EncryptedStringV1};
use crate::error::JoplinError;

/// Encrypted item contents in Joplin's `JED` envelope format.
pub struct JedData {
    key_id: String,
    cipher_text: Vec<EncryptedStringV1>,
}

impl JedData {
    pub fn parse(data: &str) -> Result<JedData, JoplinError> {
        if data.get(0..3) != Some("JED") {
            return Err(JoplinError::Encryption(String::from(
                "malformed encryption header",
            )));
        }
        if data.get(3..5) != Some("01") {
            return Err(JoplinError::Encryption(String::from(
                "unsupported encryption version",
            )));
        }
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
            let Some(chunk_cipher_text) = data.get(cursor..cursor + chunk_length as usize) else {
                return Err(JoplinError::Encryption(String::from(
                    "malformed encryption ciphertext: failed to parse length",
                )));
            };
            cipher_text.push(EncryptedStringV1::from_json(chunk_cipher_text)?);
            cursor += chunk_length as usize;
        }
        Ok(JedData {
            key_id,
            cipher_text,
        })
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn decrypt(&self, key: &str) -> Result<String, JoplinError> {
        let mut bytes = Vec::new();
        for cipher_text in &self.cipher_text {
            bytes.extend_from_slice(&cipher_text.decrypt(key.as_bytes())?);
        }
        String::from_utf16le(&bytes).map_err(|_| {
            JoplinError::Encryption(String::from(
                "malformed encryption: data is not a valid UTF-16 string",
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY_ID: &str = "0123456789abcdef0123456789abcdef";

    fn parse_error(data: &str) -> String {
        match JedData::parse(data) {
            Ok(_) => panic!("expected parse error for {data:?}"),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn test_parse_empty_payload() {
        let jed = JedData::parse(&format!("JED010000220a{KEY_ID}")).unwrap();
        assert_eq!(jed.key_id(), KEY_ID);
        assert_eq!(jed.decrypt("unused").unwrap(), "");
    }

    #[test]
    fn test_parse_errors() {
        assert!(parse_error("XYZ01").contains("malformed encryption header"));
        assert!(parse_error("JED02").contains("unsupported encryption version"));
        assert!(parse_error("JED0100").contains("too short"));
        assert!(parse_error("JED01zzzzzz").contains("failed to parse length"));
        assert!(parse_error("JED01000002").contains("parsed length is too small"));
        assert!(parse_error("JED01000022").contains("too short"));
        assert!(parse_error("JED010000220b").contains("unsupported encryption method: 11"));
        assert!(parse_error("JED010000220a0123").contains("too short"));
        assert!(parse_error(&format!("JED010000220a{KEY_ID}zzzzzz")).contains("chunk"));
        assert!(parse_error(&format!("JED010000220a{KEY_ID}000010{{}}")).contains("ciphertext"));
    }
}
