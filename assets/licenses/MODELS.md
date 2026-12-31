# Model provenance and licenses

RustyTranslate runs OCR and translation locally. No text or images are uploaded for inference. Translation models are downloaded only after the user selects a specific pair in the Modelos offline dialog; the initial installation contains OCR weights, not the translation catalog weights.

Bundled OCR:
- PP-OCRv4 detector/Chinese recognizer, converted by [webnn/PP-OCRv4-ONNX](https://huggingface.co/webnn/PP-OCRv4-ONNX), revision `9b098707824ebc488d13371b9cb27c52c9364bcb`; Apache-2.0.
  - detector SHA256: `30a86f5731181461d08021402766601e4302a9b9b9666be8aff402696339cdff`
  - recognizer SHA256: `06b3e6af6c59a1ba5d53790ed8c2e4b2de389870b6cf5a97f349f3412cb269c0`
- Latin PP-OCRv5 recognizer from the official [PaddlePaddle model](https://huggingface.co/PaddlePaddle/latin_PP-OCRv5_mobile_rec_onnx), revision `89d3a50e2c27e2e7cceeab0e944c25c807d5db4f`; Apache-2.0.
  - recognizer SHA256: `7888113072263cb471b93f66dd5e2ad70548dc526fa1ace760d0d973dd121498`
  - the charset text is extracted from the same revision's `inference.yml` (SHA256 `0bbe984570f597af3638e50bdf2e8276f3ab26a61966096538b3b0d1849f5c84`), preserving its exact dictionary order. The CTC blank and space are appended by the recognizer.
  - Upstream source: [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR).
  - Spanish accents/ñ/ü are tested, but the Latin charset does not contain inverted exclamation mark (¡); OCR is not a guaranteed transcription.

Translation:
- Model architecture/weights from Helsinki-NLP OPUS-MT, quantized ONNX conversion by Xenova; `models/opus-catalog.json` pins exact source repo, revision, individual content SHA256, underlying model and license(s).
- Upstream models list Apache-2.0, with English→German, Russian→English and Chinese→English model cards also listing [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Each downloaded model records the exact source and permissions in its directory. The runtime installer does not redistribute these weights.
- Legacy tokenizer serialization is normalized for tokenizers-rs 0.20; the vocabulary is unchanged. Generated translations may be imperfect; not all language pairs are available directly.

Runtime: Microsoft [ONNX Runtime 1.23.2](https://github.com/microsoft/onnxruntime/releases/tag/v1.23.2), MIT with bundled third-party notices. See adjacent license files.
