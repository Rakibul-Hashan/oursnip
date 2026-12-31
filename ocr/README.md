# Text reader files

OurSnip downloads these files once, when text capture is first used, and checks each one against the SHA-256 in `manifest.json`. They are not part of the installer.

| File | What it is |
|---|---|
| `engine.wasm.gz` | [Tesseract](https://github.com/tesseract-ocr/tesseract) 5 as WebAssembly, unchanged, from [`tesseract.js-core`](https://github.com/naptha/tesseract.js-core) 7.0.0 |
| `la.traineddata.gz` | English model, trained further: Spanish letters, Greek letters, and about 130 math, science and currency signs |
| `bn`, `hi`, `ar` `.traineddata.gz` | Bangla, Hindi and Arabic models, trained further: English letters, more signs (such as ৳), more fonts |
| `ur`, `un` `.traineddata.gz` | Urdu model, trained further, once for the Naskh and once for the Nastaliq style |

The models start from Tesseract's `tessdata_best` (integer version) and were trained for OurSnip on lines rendered the way a Windows screen shows them: ClearType, small sizes, dark and light, compressed pictures and video.

All of them are under the Apache License 2.0, see [`LICENSE-APACHE.txt`](LICENSE-APACHE.txt).

## Changing a file

Installed copies read these files from the release tag in `manifest.json` (`ref`). After changing a file, update its `size` and `sha256`, and set `ref` to the version you are about to release.
