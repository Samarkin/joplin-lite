use crate::JoplinError;
use std::collections::HashMap;

#[derive(Debug)]
pub struct DeserializedItem<'storage> {
    pub title: &'storage str,
    pub body: &'storage str,
    pub properties: HashMap<&'storage str, &'storage str>,
}

struct Line<'storage> {
    start: usize,
    content: &'storage str,
}

impl<'storage> DeserializedItem<'storage> {
    pub fn from_serialized(text: &'storage str) -> Result<Self, JoplinError> {
        let lines: Vec<Line> = text
            .split_inclusive('\n')
            .scan(0, |start, raw| {
                let line = Line {
                    start: *start,
                    content: raw
                        .strip_suffix('\n')
                        .map(|s| s.strip_suffix('\r').unwrap_or(s))
                        .unwrap_or(raw),
                };
                *start += raw.len();
                Some(line)
            })
            .collect();

        // Parse properties
        let separator = lines.iter().rposition(|line| line.content.is_empty());
        let property_lines = &lines[separator.map_or(0, |idx| idx + 1)..];
        let mut properties = HashMap::with_capacity(property_lines.len());
        for line in property_lines {
            let Some((key, value)) = line.content.split_once(':') else {
                return Err(JoplinError::Decode(format!(
                    "invalid property format: {}",
                    line.content
                )));
            };
            properties.insert(key.trim(), value.trim());
        }

        // Parse title and body
        let head = separator.map_or(&lines[..0], |idx| &lines[..idx]);
        let title = head.first().map_or("", |line| line.content);
        let body = match head {
            [] | [_] => "",
            [_, gap, ..] if !gap.content.is_empty() => {
                return Err(JoplinError::Decode(String::from(
                    "missing empty line after title",
                )));
            }
            [_, _, body @ ..] => match (body.first(), body.last()) {
                (Some(first), Some(last)) => &text[first.start..last.start + last.content.len()],
                _ => "",
            },
        };

        Ok(DeserializedItem {
            title,
            body,
            properties,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::assert_matches;

    #[test]
    fn test_note() {
        let item = DeserializedItem::from_serialized(
            "My note\n\nHello, world!\nThis is my note\n\nid: 51751e55e0f1be9c63b15aff2b3ee9f9\nparent_id: ff2b800a09d1268748273a24017b99e6\ntype_: 1",
        )
        .unwrap();

        assert_eq!(item.title, "My note");
        assert_eq!(item.body, "Hello, world!\nThis is my note");
        assert_eq!(item.properties.len(), 3);
        assert_eq!(item.properties["id"], "51751e55e0f1be9c63b15aff2b3ee9f9");
        assert_eq!(
            item.properties["parent_id"],
            "ff2b800a09d1268748273a24017b99e6"
        );
        assert_eq!(item.properties["type_"], "1");
    }

    #[test]
    fn test_body_with_empty_lines() {
        let item = DeserializedItem::from_serialized(
            "Title\n\nFirst paragraph\n\n\nSecond paragraph\n\n\n\ntype_: 1",
        )
        .unwrap();

        assert_eq!(item.title, "Title");
        assert_eq!(item.body, "First paragraph\n\n\nSecond paragraph\n\n");
    }

    #[test]
    fn test_single_line_body() {
        let item = DeserializedItem::from_serialized("Title\n\nBody\n\ntype_: 1").unwrap();

        assert_eq!(item.title, "Title");
        assert_eq!(item.body, "Body");
    }

    #[test]
    fn test_title_without_body() {
        let item = DeserializedItem::from_serialized("My notebook\n\nid: abc\ntype_: 2").unwrap();

        assert_eq!(item.title, "My notebook");
        assert_eq!(item.body, "");
        assert_eq!(item.properties["id"], "abc");
        assert_eq!(item.properties["type_"], "2");
    }

    #[test]
    fn test_empty_title_with_body() {
        let item = DeserializedItem::from_serialized("\n\nBody\n\ntype_: 1").unwrap();

        assert_eq!(item.title, "");
        assert_eq!(item.body, "Body");
    }

    #[test]
    fn test_properties_only() {
        let item = DeserializedItem::from_serialized(
            "id: abc\nencryption_cipher_text: JED_ENCRYPTED_BYTES\nencryption_applied: 1",
        )
        .unwrap();

        assert_eq!(item.title, "");
        assert_eq!(item.body, "");
        assert_eq!(item.properties.len(), 3);
        assert_eq!(
            item.properties["encryption_cipher_text"],
            "JED_ENCRYPTED_BYTES"
        );
    }

    #[test]
    fn test_empty_input() {
        let item = DeserializedItem::from_serialized("").unwrap();

        assert_eq!(item.title, "");
        assert_eq!(item.body, "");
        assert!(item.properties.is_empty());
    }

    #[test]
    fn test_property_values() {
        let item = DeserializedItem::from_serialized(
            "Title\n\nparent_id:\nsource_url: https://example.com:8080/path\n  order :  42  ",
        )
        .unwrap();

        assert_eq!(item.properties["parent_id"], "");
        assert_eq!(
            item.properties["source_url"],
            "https://example.com:8080/path"
        );
        assert_eq!(item.properties["order"], "42");
    }

    #[test]
    fn test_trailing_newline() {
        let item = DeserializedItem::from_serialized("Title\n\nBody\n\ntype_: 1\n").unwrap();

        assert_eq!(item.body, "Body");
        assert_eq!(item.properties["type_"], "1");
    }

    #[test]
    fn test_crlf_line_endings() {
        let item =
            DeserializedItem::from_serialized("Title\r\n\r\nLine 1\r\nLine 2\r\n\r\ntype_: 1\r\n")
                .unwrap();

        assert_eq!(item.title, "Title");
        assert_eq!(item.body, "Line 1\r\nLine 2");
        assert_eq!(item.properties["type_"], "1");
    }

    #[test]
    fn test_invalid_property() {
        let result = DeserializedItem::from_serialized("Title\n\nid: abc\nnot a property");

        assert_matches!(result, Err(JoplinError::Decode(_)));
    }

    #[test]
    fn test_missing_gap_after_title() {
        let result = DeserializedItem::from_serialized("Title\nBody\n\ntype_: 1");

        assert_matches!(result, Err(JoplinError::Decode(_)));
    }
}
