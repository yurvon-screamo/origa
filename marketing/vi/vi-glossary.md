# VI глоссарий блога Origa (единые термины для tier 2)

Из вычитки 2026-10-12 (см. `2026-10-12-vi-blog-review.md`). Tier 1 (смысл-слой) уже применён в ветке `blog/vi-native-pass-2026-10-12`; здесь — конвенции для tier 2 (стиль-слой) и всех будущих VI-текстов.

## Термин → единственная VI-форма

| EN | VI (пишем) | Не пишем (встречено в MT) |
| --- | --- | --- |
| radicals | bộ thủ | gốc |
| capture (words) | ghi lại / rút từ | ghi bắt, bắt từ |
| tracing | tô theo mẫu | viết mạo, vẽ (в значении trace) |
| spaced repetition | lặp lại ngắt quãng | — (ок) |
| pipeline | đường ống | pipeline |
| end-to-end | từ đầu đến cuối | đầu cuối |
| speech-to-text / STT | STT (первое вхождение: STT — chuyển giọng nói thành văn bản) | speech-to-text, phiên âm (для транскрибации) |
| transcript (speech→text) | chuyển thành văn bản / bản chép | phiên âm |
| recognition (слух/чтение) | khả năng nhận ra | nhận dạng (только для ASR/OCR-технологии) |
| plateau | chững lại | cao nguyên, đạt mức cao nguyên |
| isolation (learning) | học rời rạc / học cô lập | học cách ly |
| trade-off | sự đánh đổi / cái giá đánh đổi | đánh giá đổi lấy, đổi lấy X cho Y |
| worth it | là đáng | là toàn bộ điểm |
| successor | bản kế thừa | hậu nhiệm |
| drudgery | cực hình | vác tả |
| punchy | ngắn gọn, đắt | ngắn, đập |
| output drift | rò sang câu của bạn | trôi đầu ra |
| conversation partner | đối tác trò chuyện | đối thoại đàm thoại |
| deliberate choice | lựa chọn có chủ đích | lựa chọn cố ý |
| learning path | lộ trình học | đường học |
| source-available | source-available (mã nguồn xem được công khai, không phải mã nguồn mở) — первая форма с пояснением, дальше просто source-available | nguồn công khai (читается как open source; BSL 1.1 — запрещено) |
| open source | только при описании ЧУЖИХ продуктов (Anki); про Origa — никогда | — |
| offline-first | ngoại tuyến ưu tiên (фиксируем этот порядок) | ưu tiên ngoại tuyến (второй порядок в том же тексте) |
| training wheels | bánh xe tập | bánh tập |
| the ceiling (metaphor) | chạm trần | trần nhà đến, đập vào trần |
| across the board | trong mọi trường hợp | trên bảng tổng thể |
| budget for (corrections) | tính trước phần sửa tay | dự toán sửa tay |
| server call | yêu cầu tới máy chủ | cuộc gọi máy chủ |
| ship (features/dictionary) | đi kèm / cung cấp | gửi, xuất |
| frontend framework | khung (tên riêng оставляем: framework Apple Vision → khung Apple Vision) | khuôn khổ |
| lock-in | bị khóa chặt (в заголовках допускается «khóa vào hệ sinh thái») | lock-in |
| fallback | phương án dự phòng | fallback |
| casual learner | người học giải trí | người học casual |
| heavy lifting | phần việc nặng | — |
| bulletproof | vững chắc | chống đạn |
| serves the market poorly | thị trường chưa được phục vụ đầy đủ | — |

## Raw-EN, допустимое без перевода (норма сообщества)

app, OCR, SRS, FSRS, i+1, flashcard (лучше «thẻ»), visual novel, JRPG, slice of life, fandom-жанры (fantasy — допустимо, «giả tưởng» предпочтительно в новых текстах), on/kun readings (âm on / âm kun).

## Raw-EN, недопустимое (чинить всегда)

unusually, overseas, Mnemonic, Parity, Lettering, log (в значении «запись»), routine, tracker, zero (kết nối zero), cache, copy-paste (лучше «sao chép và dán», в заголовках допустим copy-paste), render, pop-up, format (лучше «dạng đề/cấu trúc đề»), stack (лучше «bộ công cụ»).

## Стиль-конвенции для tier 2 (из отчёта, §«Поперечные паттерны»)

1. Не начинать предложение с «Cho X, …» как кальку «For X, …» → «Với X, …».
2. Непространственное «where» не переводить «nơi» → перестраивать фразу.
3. «Không phải.» отдельным предложением (It isn't.) → «Thực tế không phải vậy.»
4. «đẻ ra» → «sinh ra / tạo ra» (регистр).
5. «Cái bẫy là» (the catch) → «Vấn đề là / Cái khó là».
6. Пропуск классификаторов («một sách» → «một cuốn sách») — чинить.
7. Числа: разделитель тысяч — точка по всему тексту (2.136, 1.135; диапазоны ~700–1.000).
8. Интерпункт «·» между вьетнамскими словами не использовать (только в японских списках は·が допустимо заменить на «、» или «,»).
9. Голос автора: единый «chúng tôi» в сервисных оборотах; «tôi» — только там, где EN использует first person о разработке (I work on / I build).
10. «Vài cái nghĩa là…» → «Một số ít thì nghĩa là…» (параллелизм перечислений).

## Статус применения

- Tier 1 (P0 + смысл) — применён: ветка `blog/vi-native-pass-2026-10-12`, коммит `ca091583` (15 файлов, 99 строк).
- Tier 2 (стиль, ≈76 мест) — по этому глоссарию, следующим проходом.
