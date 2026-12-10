# Hinweise zu Drittanbietern

## Blitzbild für macOS

Diese Windows-Version ist eine Neuumsetzung von Blitzbild für macOS
(https://github.com/cmagnussen/blitzbild-app). Teile der Logik (Geometrie-Score,
Ranking, Export-Format, Bewertungsschema und Prompts) wurden aus dem Swift-Code
übertragen. Der Quellcode steht unter der MIT-Lizenz:

```
MIT License

Copyright (c) 2026 Blitzbild contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

Icon und Erscheinungsbild der macOS-Version werden nicht verwendet; das Icon
dieser Version ist neu gestaltet (`assets/`).

## Rust-Crates

Alle verwendeten Crates stammen von crates.io und stehen unter MIT- oder
Apache-2.0-kompatiblen Lizenzen (u. a. egui/eframe, wgpu, image, rawler,
fast_image_resize, rfd, opener, directories, serde). Die vollständige Liste
liefert `cargo tree`.

## Schriften

egui bettet Ubuntu Light (Ubuntu Font Licence), Hack (MIT/Bitstream Vera),
Noto Emoji (SIL OFL) und emoji-icon-font (MIT) ein.

## Modelle der lokalen Bewertung

Die Modelle sind nicht im Installer enthalten. Blitzbild lädt sie beim ersten Start von
den Quellen der jeweiligen Projekte und prüft sie per SHA-256.

| Modell | Quelle | Lizenz |
|---|---|---|
| YuNet (face_detection_yunet_2023mar) | OpenCV Zoo / ShiqiYu libfacedetection.train | MIT |
| open-closed-eye-0001 | OpenVINO Open Model Zoo | Apache-2.0 |
| YOLOX-Nano | Megvii-BaseDetection/YOLOX | Apache-2.0 |
| U²-Netp | xuebinqin/U-2-Net (ONNX-Export: danielgatis/rembg) | Apache-2.0 |
| CLIP ViT-B/32 (Bildteil, quantisiert) | OpenAI CLIP (ONNX-Export: Xenova/clip-vit-base-patch32) | MIT |
| LAION Aesthetic Predictor (sa_0_4_vit_b_32_linear) | LAION-AI/aesthetic-predictor | MIT |

Die Modelle laufen mit [rten](https://github.com/robertknight/rten) (MIT oder Apache-2.0).
