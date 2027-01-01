---
title: "Nguồn dữ liệu của Origa"
slug: /docs/data-sources
locale: vi
meta_title: "Nguồn dữ liệu Origa — từ điển, hán tự, mô hình"
meta_description: "Dữ liệu mở và mô hình đứng sau Origa: từ điển JMdict, animation KanjiVG, OCR NDLOCR-Lite, Whisper, SudachiDict, và bộ từ Irodori, kèm giấy phép."
target_keywords: ["giấy phép jmdict", "giấy phép kanjivg", "ndlocr lite", "whisper mit tiếng nhật", "sudachidict apache"]
lastmod: 2026-09-23
status: ready
---

<!-- markdownlint-disable-file MD025 — frontmatter `title` is metadata, not a rendered H1; the body has a single H1 by design. -->

# Nguồn dữ liệu

Origa dựng trên dữ liệu mở và các mô hình. Trang này liệt kê ứng dụng dùng gì và điều kiện phân phối cho từng sản phẩm phái sinh.

## Từ điển và âm đọc

Mục từ điển, bản dịch và furigana đến từ [JMdict / EDRDG](https://www.edrdg.org/jmdict/edrdg_license.html) theo CC BY-SA 4.0. Dự án từ điển do Electronic Dictionary Research and Development Group duy trì.

## Từ đếm

Bộ dữ liệu từ đếm (cách đọc, kết hợp số, mức JLPT) được duy trì như tệp dữ liệu và phân phối cùng tài nguyên ứng dụng qua CDN của dự án, đối chiếu với dữ liệu tham chiếu mở [josuushi](https://github.com/naclsn/josuushi) và các danh sách từ đếm công khai của Tofugu và Wikipedia. Chú giải được duy trì bằng tiếng Anh, tiếng Nga, tiếng Hàn và tiếng Việt.

## Animation hán tự

Dữ liệu thứ tự nét, animation và dữ liệu phân giải Hán tự thành bộ phận (thẻ nét) đến từ [KanjiVG](https://kanjivg.tagaini.es/) theo CC BY-SA 3.0.

## Phân đoạn văn bản

Phân đoạn văn bản dùng [SudachiDict](https://github.com/WorksApplications/SudachiDict) theo giấy phép Apache-2.0.

## OCR

Nhận dạng văn bản hình ảnh dùng NDLOCR-Lite của Thư viện Quốc hội Nhật Bản theo CC BY 4.0.

## Nhận dạng giọng nói

Chép âm thanh dùng [Whisper](https://github.com/openai/whisper) theo giấy phép MIT.

## Âm thanh câu

Các bản ghi luyện nghe đến từ kho ngữ liệu người bản xứ, gồm cả tư liệu NHK.

## Bộ từ

Bộ từ soạn sẵn để nhập đến từ [Irodori](https://www.irodori.jpf.go.jp/) của Quỹ Giao lưu Quốc tế Nhật Bản.

## Câu ví dụ

Câu ví dụ giáo khoa cho các từ thông dụng — [Tanaka Corpus / WWWJDIC](https://www.edrdg.org/wiki/Tanaka_Corpus.html) và [Tatoeba](https://tatoeba.org), giấy phép CC BY 2.0 FR. Bản dịch tiếng Nga, tiếng Hàn và tiếng Việt được tạo bởi mô hình và kiểm định qua pipeline nội dung.

## Phông chữ

- Cormorant Garamond: SIL Open Font License
- IBM Plex Mono: SIL Open Font License
- Noto Sans: SIL Open Font License
- Noto Sans KR: SIL Open Font License
- Noto Sans JP: SIL Open Font License
