---
title: "Capture: OCR and Speech Recognition in Origa"
slug: /docs/capture
locale: en
meta_title: "Capture in Origa — On-Device OCR and Speech Recognition"
meta_description: "How Origa's OCR and speech recognition work: on-device OCR and audio-file transcription, live mobile recognition through your operating system's service, model downloads, formats, and limits."
target_keywords: ["japanese ocr app", "japanese speech recognition", "japanese stt offline", "japanese text recognition", "ocr japanese learning"]
lastmod: 2026-12-04
status: ready
---

<!-- markdownlint-disable-file MD025 — frontmatter `title` is metadata, not a rendered H1; the body has a single H1 by design. -->

# Capture: OCR and speech recognition

Origa can read Japanese from images and transcribe it from audio. The OCR model and the audio-file transcription model run on your device and never send your photos or recordings to a server. Live microphone recognition on mobile devices is the exception: it uses your operating system's speech recognition service. This page covers how to use the features and what their limits are.

## Optical character recognition (OCR)

OCR extracts Japanese text from images. Use it when you have a photo of a menu, a page, a sign, a screenshot, or any other visual source of Japanese text.

**How to use:**

1. Open the words screen and choose the **Image** tab.
2. Drop or paste an image, or pick a file from your device.
3. Origa runs OCR and shows the recognized text.
4. Review the extracted words, pick the ones you want, and add them as cards.

**Supported formats:** PNG, JPEG, WebP. A maximum file size applies.

**When the model downloads:** The OCR model is not bundled with the installer. It downloads the first time you use the feature, with a progress indicator. After the first download, OCR works offline.

**What OCR handles well:** printed text, clean screenshots, typed Japanese.

**Where OCR struggles:** heavily stylized fonts, low-contrast photos, vertical text set in unusual layouts, very small characters. Handwritten text is not supported.

## Speech recognition (STT)

STT transcribes spoken Japanese from an audio file. Use it when you have a recording of speech: a podcast clip, a line from a show, a voice memo.

**How to use:**

1. Open the words screen and choose the **Audio** tab.
2. Upload an audio file.
3. Origa transcribes it on-device and shows the recognized text.
4. Review and add the words you want.

**Supported format:** WAV only. Other common formats (MP3, M4A, OGG) are not currently accepted. Convert your file before uploading.

**Live microphone:** on iOS, Android and macOS the words screen also offers live recording. It transcribes through the speech recognition service built into your operating system, so the recorded audio is processed by the platform provider. The Audio tab with a WAV file runs entirely on your device.

**When the model downloads:** As with OCR, the STT model is not bundled. It downloads on first use, then runs offline.

**What STT handles well:** clear single-speaker audio, slow to moderate pace.

**Where STT struggles:** overlapping speakers, heavy background noise, very fast speech, strong accents. Recognition is approximate; review the output before adding words.

## Privacy

The OCR model and the audio-file transcription model run entirely on your device. The image or audio file you supply is processed locally and never leaves your device. The only network traffic on this path is the one-time model download from Origa's CDN. Live microphone recognition on mobile devices works differently: the recorded audio is sent to the speech recognition service built into your operating system (Apple or Google), which processes it according to its own privacy policy.

## When to use capture

Capture is not the primary way to add vocabulary. Typing is faster for words you already know. Capture shines when:

- You are reading physical material (a book, a sign) and want to capture unknown words without typing.
- You have a screenshot from a manga reader or a subtitle and want to turn it into cards.
- You heard a word in audio content and want to look it up without typing what you (approximately) heard.

## Related

- [Vocabulary](/docs/vocabulary)
- [Getting started](/docs/getting-started)
- [Limitations](/docs/limitations)
