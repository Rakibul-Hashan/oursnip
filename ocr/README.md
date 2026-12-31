# Text reader files

OurSnip downloads these files once, when text capture is first used, and checks each one against the SHA-256 in `manifest.json`. They are not part of the installer.

| File | What it is |
|---|---|
| `engine.wasm.gz` | [Tesseract](https://github.com/tesseract-ocr/tesseract) 5 as WebAssembly, unchanged, from [`tesseract.js-core`](https://github.com/naptha/tesseract.js-core) 7.0.0 |
| `bn`, `hi`, `ur`, `ar` `.traineddata.gz` | Tesseract models for Bangla, Hindi, Urdu and Arabic, unchanged (`tessdata_best`, integer version) |
| `la.traineddata.gz` | The English model, trained further for OurSnip: Spanish letters, Greek letters, and about 130 math, science and currency signs |
| `un.traineddata.gz` | The Urdu model, trained further for OurSnip on the Nastaliq style |

All of them are under the Apache License 2.0, see [`LICENSE-APACHE.txt`](LICENSE-APACHE.txt).

## Changing a file

Installed copies read these files from the release tag in `manifest.json` (`ref`). After changing a file, update its `size` and `sha256`, and set `ref` to the version you are about to release.
