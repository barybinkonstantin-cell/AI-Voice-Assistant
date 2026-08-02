use crate::settings::LocalModelId;

pub struct WhisperModelSpec {
    pub id: LocalModelId,
    pub file_name: &'static str,
    pub download_url: &'static str,
    pub expected_bytes: u64,
    pub sha256: &'static str,
}

pub fn model_spec(id: LocalModelId) -> WhisperModelSpec {
    match id {
        LocalModelId::Small => WhisperModelSpec {
            id,
            file_name: "ggml-small.bin",
            download_url:
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
            expected_bytes: 487_601_967,
            sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        },
        LocalModelId::Medium => WhisperModelSpec {
            id,
            file_name: "ggml-medium.bin",
            download_url:
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
            expected_bytes: 1_533_763_059,
            sha256: "6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208",
        },
    }
}

pub fn local_whisper_supported() -> bool {
    cfg!(all(target_os = "macos", target_arch = "aarch64"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_multilingual_small_and_medium() {
        let small = model_spec(LocalModelId::Small);
        let medium = model_spec(LocalModelId::Medium);

        assert_eq!(small.id, LocalModelId::Small);
        assert_eq!(small.file_name, "ggml-small.bin");
        assert_eq!(
            small.download_url,
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin"
        );
        assert_eq!(small.expected_bytes, 487_601_967);
        assert_eq!(
            small.sha256,
            "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b"
        );
        assert_eq!(medium.id, LocalModelId::Medium);
        assert_eq!(medium.file_name, "ggml-medium.bin");
        assert_eq!(
            medium.download_url,
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin"
        );
        assert_eq!(medium.expected_bytes, 1_533_763_059);
        assert_eq!(
            medium.sha256,
            "6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208"
        );
        assert!(!small.file_name.contains(".en"));
        assert!(!medium.file_name.contains(".en"));

        for sha256 in [small.sha256, medium.sha256] {
            assert_eq!(sha256.len(), 64);
            assert!(sha256
                .chars()
                .all(|character| character.is_ascii_hexdigit()));
        }
    }
}
