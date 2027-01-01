# Dùng Origa trong trợ lý AI của bạn

Kết nối Origa với ChatGPT, Gemini, Claude hoặc bất kỳ chatbot nào hỗ trợ máy chủ MCP từ xa. Chatbot đọc dữ liệu học tập của bạn và làm việc với nó ngay trong cuộc trò chuyện, dưới cùng tài khoản bạn dùng trong ứng dụng.

## Cách kết nối

1. Mở phần cài đặt kết nối hoặc MCP của chatbot và thêm một máy chủ MCP từ xa với địa chỉ bên dưới.
2. Chatbot mở trang đăng nhập Origa. Đăng nhập bằng Google, Apple, Yandex hoặc email và mật khẩu. Tài khoản mới được tạo ngay trên trang đó.
3. Chấp thuận quyền truy cập mà chatbot yêu cầu rồi quay lại cuộc trò chuyện. Kết nối đã sẵn sàng.

## Địa chỉ máy chủ

```text
https://api.origa.jp/mcp
```

Câu để dán vào chatbot:

> Kết nối Origa (https://api.origa.jp/mcp) làm máy chủ MCP, rồi cho tôi xem thống kê và những gì tôi nên học hôm nay.

## Chatbot có thể làm gì

- Báo cáo thống kê, điểm yếu kèm lý do, hàng ôn tập hôm nay và độ phủ JLPT từ N5 đến N1, kèm dự đoán ngày sẵn sàng.
- Chạy buổi ôn tập hôm nay trong cuộc trò chuyện và ghi lại từng đánh giá vào ứng dụng.
- Thêm từ, kanji, ngữ pháp, lượng từ, một bài trong giáo trình hoặc cả bộ JLPT.
- Tìm những từ bạn chưa biết trong bất kỳ văn bản nào bạn dán vào.
- Kiểm tra một câu chuyện hoặc kịch bản nghe theo vốn từ bạn đã biết.
- Kiểm tra bài viết của bạn và biến những từ chưa biết thành thẻ.
- Tạo bài thi thử từ điểm yếu và ghi lại kết quả.
- Lên kế hoạch khối lượng hằng ngày theo số phút mỗi ngày và ngày mục tiêu của bạn.
- Thu thập từ vựng cho một tình huống: phỏng vấn, khám bệnh, ủy ban nhân dân phường, chuyến đi.

## Chatbot được truy cập gì

Chatbot chỉ nhận những gì bạn chấp thuận trên trang đồng ý: đọc dữ liệu học tập, ghi lại bài ôn, hoặc thay đổi tài liệu và cài đặt. Chatbot không bao giờ thấy mật khẩu của bạn. Mỗi lần gọi được ghi vào nhật ký kiểm toán.

## Thu hồi quyền truy cập

[Trang kết nối](https://api.origa.jp/oauth/connections) liệt kê mọi ứng dụng đã kết nối. Thu hồi kết nối yêu cầu xác nhận; sau khi xác nhận, token của chatbot ngừng hoạt động ngay lập tức.
