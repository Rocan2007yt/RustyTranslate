//! Memory-only native editor mailbox protocol, shared with the Android bridge.
#[derive(Debug, PartialEq, Eq)]
pub enum EditorReply {
    Text(String),
    Cancelled,
    Invalid,
}

pub fn decode_editor_reply(value: &str) -> EditorReply {
    if let Some(text) = value.strip_prefix("OK:") {
        EditorReply::Text(text.to_owned())
    } else if value == "CANCEL" {
        EditorReply::Cancelled
    } else {
        EditorReply::Invalid
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_commit_preserves_unicode_multiline_and_empty() {
        for text in [
            "Pingüino, año y canción 4827",
            "Hola\n世界 🐧",
            "OK: texto",
            "",
        ] {
            assert_eq!(
                decode_editor_reply(&format!("OK:{text}")),
                EditorReply::Text(text.to_owned())
            );
        }
        assert_eq!(decode_editor_reply("CANCEL"), EditorReply::Cancelled);
        assert_eq!(decode_editor_reply(""), EditorReply::Invalid);
    }
}
