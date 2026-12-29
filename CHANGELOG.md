# Có gì mới

Từng phiên bản của mig cho Windows. Bản mới nhất ở trên cùng.

Mỗi thay đổi có một nhãn:

- **Mới:** tính năng mới.
- **Cải thiện:** tính năng cũ dùng tốt hơn.
- **Sửa lỗi:** sửa một lỗi.

---

## Phiên bản 1.7.1 · Mới nhất

**29 tháng 12, 2026**

- **Sửa lỗi** — Giây của bài hát chạy đúng với trình phát. Trước đây, nghe bằng Aeri (ytm-rs) mà tạm dừng hoặc tua thì mig và lời bài hát lệch hẳn. Giờ mig lấy giây thật từ Aeri khi bật Stream Deck trong Aeri; với trình phát khác, mig chỉ đếm lúc nhạc đang phát.
- **Sửa lỗi** — Thanh giây trên thẻ Discord không còn nhảy lùi mỗi khi đổi câu hát.
- **Sửa lỗi** — Tự bấm mig-Setup.exe để cập nhật khi mig đang chạy quyền admin: bộ cài giờ tự nhờ mig thoát, không còn báo mig.exe đang được dùng.
- **Sửa lỗi** — Tự cập nhật mà không mở được bộ cài thì mig mở bộ cài lên để bạn bấm tiếp. Lý do lỗi được ghi lại để gửi kèm Báo lỗi.
- **Sửa lỗi** — Mất mạng lúc bài bắt đầu thì lần phát sau mig tìm lại lời, không coi là bài không có lời nữa. Khớp lời của bài vừa chỉnh không còn bị quên khi đã chỉnh hơn 100 bài.
- **Cải thiện** — App Android: mất mạng lúc kiểm tra bản mới thì lần mở sau kiểm tra lại, không đợi 12 tiếng. Từ Android 12, sau lần đầu cập nhật trong app, các lần sau có thể tự cài mà không hỏi lại.

## Phiên bản 1.7.0

**28 tháng 12, 2026**

- **Mới** — Gửi bài đang nghe cho người ấy: trang Ngày yêu có nút Gửi bài. Xem lại tên bài rồi bấm Gửi, bên kia bấm Nghe là mở trên YouTube. Trên điện thoại, dán link YouTube vào ô nhắn tin cũng có nút Nghe.
- **Mới** — Gửi ảnh cho người ấy, từ máy tính hoặc điện thoại: bấm nút máy ảnh, chọn ảnh, xem trước rồi gửi. Bên kia xem ngay trong mig, lưu lại được. Ảnh được thu nhỏ, mã hoá giữa hai người, máy chủ giữ 20 ảnh mới nhất. Cả hai bên cần bản 1.7.0.
- **Mới** — Gửi cho người ấy hình bằng chữ biết chuyển động: con bướm, hoa nở, hoa hồng, cái cây, con mắt. Bấm Hình ở trang Ngày yêu, chọn một hình để xem trước rồi gửi. Hình có sẵn trong mig nên cả hai bên không phải tải hay cài gì. Hình của Edward Jones và She Codes MX (giấy phép MIT).
- **Mới** — Lời bài hát trên Discord: câu đang hát hiện ngay dưới tên bạn và chạy theo bài. Không cần token hay đăng nhập gì. Bật ở Cài đặt → Discord → Lời bài hát dưới tên bạn (mặc định tắt). Bài hát nhanh sẽ bỏ qua vài câu vì Discord chỉ nhận khoảng 4 giây một câu. Khi game toàn màn hình che mig, bài hát và lời trên Discord vẫn chạy tiếp.
- **Mới** — Nhiều bài có lời hơn: khi LRCLIB không có, mig tìm tiếp ở NetEase Music rồi QQ Music. Chỉ lấy khi đúng tên bài và ca sĩ.
- **Mới** — Khớp lời bằng một lần bấm: ở bảng nhạc, bấm chữ Khớp lời đúng lúc ca sĩ vào câu tiếp theo, cả bài sẽ khớp và được nhớ cho lần sau. Độ lệch ghi sẵn trong file lời cũng được áp dụng.
- **Mới** — Icon mig hiện cạnh tên bạn trong phòng thoại Discord, như khi chơi game, mà thẻ nhạc vẫn còn. Bật ở Cài đặt → Discord → Icon mig trong phòng thoại (mặc định tắt). Bạn bè sẽ thấy “Đang chơi mig”; khi có game đang chạy thì mig tự ẩn để nhường icon game.
- **Mới** — Tâm trạng hôm nay: chọn Vui, Mệt, Nhớ, Bận, Buồn hoặc Dỗi, người ấy thấy ngay cạnh tên bạn. Qua ngày thì tự hết. Cả hai bên cần bản 1.7.0.
- **Mới** — Ngày yêu còn hai ngăn: Có tình yêu và Độc thân, mỗi lúc chỉ dùng một. Bấm nút dưới trái tim để chọn hai người là gì của nhau: Người yêu, Vợ chồng, hoặc tự gõ. Ở đó cũng tự gõ được cách xưng hô riêng (gấu – bé iu…), lời yêu dùng theo, và máy người ấy tự đổi ngược lại. Ai đang để đếm cả hai cùng lúc thì chuyển về Có tình yêu, ngày độc thân vẫn còn.
- **Mới** — Thêm ngày quan trọng ngay trên một tờ lịch: bấm vào ngày rồi gõ tên. Ngày của hai người hiện trong Lịch của mig và ngược lại.
- **Mới** — Nhắn cho nhau: tự viết tin, trả lời, xem lại tin nhắn của hai người, và luôn thấy tên người gửi. Bí ý thì có Ăn gì (chọn món giúp) và Hỏi nhau (một câu để hiểu nhau hơn).
- **Cải thiện** — Lời yêu và gợi ý hẹn hò viết lại cho tự nhiên, hợp với giờ trong ngày và tâm trạng người ấy. Tự chọn cách xưng hô: mình – bạn, anh – em, em – anh, chồng – vợ, vợ – chồng, hoặc tự gõ.
- **Mới** — Đúng ngày kỷ niệm thì có tim bay và lời chúc sẵn. Tạo được Ảnh kỷ niệm để đăng hay gửi. Bấm vào số ngày để xem ra tuần, tháng, giờ.
- **Mới** — Xoá đếm ngày yêu: có cảnh báo và phải nhập đúng mật khẩu. Bên người ấy vẫn giữ ngày của họ.
- **Mới** — App điện thoại có chế độ sáng và tối, đổi được tiếng Việt và English ngay trên màn hình chính. Chưa chọn thì app tự theo mạng: ở Việt Nam là tiếng Việt, nơi khác là tiếng Anh.
- **Mới** — Báo thức reo: chọn Chữ chạy hoặc Chữ hiện (đứng yên giữa màn hình) cho từng báo thức, chữ thì bạn tự gõ. Dải chữ trượt vào và trượt ra mượt hơn.
- **Sửa lỗi** — Gõ được biểu tượng cảm xúc (Win + dấu chấm) trong các ô của mig.
- **Mới** — 16 bộ màu cho icon trên thanh tab: Cài đặt → Giao diện → Icon màu. Dễ nhìn có Pastel, Dịu, Biển, Rừng, Cà phê, Anh đào, Một màu; màu mè có Cầu vồng, Hoàng hôn, Cực quang, Neon, Kẹo ngọt, Cyber, Lửa, Đá quý. Vẫn đổi được màu từng icon, mỗi bộ nhớ riêng.
- **Cải thiện** — Ngày yêu nhắc rõ hơn ở chỗ có mã khôi phục 20 số, trên máy tính và điện thoại: mất mã này mà quên mật khẩu là mất luôn tài khoản.
- **Cải thiện** — Trên máy tính, mã khôi phục được cất trong một file ẩn, mã hoá theo tài khoản Windows của bạn, không còn nằm dạng chữ thường trong `settings.ini`. Quên mật khẩu trên máy này thì để trống ô mã, mig tự điền.
- **Cải thiện** — mig nhẹ và mượt hơn: các trang vẽ nhanh hơn 20 đến 45%, trang Home lúc phát nhạc tốn chưa tới một nửa CPU so với trước, bộ nhớ lúc thu gọn giảm khoảng một phần tư. Khi không ai dùng máy, mig cũng hỏi Windows về thông báo mới thưa hơn.
- **Mới** — Đăng xuất Ngày yêu trên máy người khác: bấm Đăng xuất rồi bấm Xoá cả mã, mã khôi phục không còn trên máy đó.

## Phiên bản 1.6.0

**25 tháng 12, 2026**

- **Mới** — Ngày yêu có tài khoản riêng: mỗi người một tên đăng nhập và mật khẩu, đăng nhập được trên mọi điện thoại và máy tính của mình. Cài lại máy hay đổi điện thoại thì đăng nhập là có lại hết. Mật khẩu không gửi đi đâu.
- **Mới** — Quên mật khẩu vẫn lấy lại được: máy nào còn đăng nhập thì đặt mật khẩu mới ngay trong mục Tài khoản, hoặc dùng mã khôi phục 20 số mà mig đưa lúc tạo tài khoản, hoặc nhờ người ấy bấm “Người ấy quên mật khẩu?” để lấy cho bạn một mã dùng một lần. Đổi mật khẩu thì các máy khác phải đăng nhập lại.
- **Mới** — Nối với người ấy không cần máy nào bật sẵn: điện thoại với điện thoại, máy tính với máy tính, hoặc lẫn lộn. Một bên tạo link mời, bên kia mở link là nối. Link dùng một lần, trong một tuần.
- **Mới** — Ngày yêu nằm trong app mig trên Android: mở được cả khi mất mạng, quét mã QR để nối. Khi app đang đóng, mig thỉnh thoảng ghé xem và báo nếu người ấy hôn hay nhắn (sớm nhất khoảng 15 phút, điện thoại để yên lâu thì chậm hơn).
- **Mới** — Xoá được tài khoản Ngày yêu: vào Tài khoản, bấm Xoá tài khoản hai lần. Hai bên ngắt kết nối và tên đăng nhập trống trở lại; ngày yêu vẫn còn trong mig trên máy tính.
- **Cải thiện** — Trang trên điện thoại đổi được ngày yêu, thêm bớt được các ngày quan trọng, và tự tính các ngày sắp tới.
- **Cải thiện** — Cách nối bằng link của bản 1.5.0 được thay bằng tài khoản. Nếu bạn đã nối bằng 1.5.0, cả hai bên cập nhật rồi nối lại một lần. Ngày yêu và các ngày quan trọng vẫn còn.
- **Sửa lỗi** — mig không còn tự ẩn vô cớ: ShareX, Wallpaper Engine và các công cụ khác cài qua Steam, cửa sổ khách League of Legends và Roblox Studio không còn bị coi là game; Alt + Tab và Task View không làm mig ẩn; khi thanh taskbar tự ẩn, cửa sổ phóng to không còn bị coi là toàn màn hình.
- **Sửa lỗi** — Khi tắt "Hiện trên game cửa sổ", mig chỉ ẩn nếu cửa sổ game che chỗ của mig. Game chạy ở màn hình khác hay không chạm tới thanh taskbar thì mig vẫn hiện.
- **Sửa lỗi** — Ở thanh taskbar, mig trở lại nhanh hơn khi bị thanh taskbar che, và về đúng chỗ sau khi game đổi độ phân giải.
- **Sửa lỗi** — Tìm video cho trạng thái Discord với bài hát có dấu có thể làm mig sập rồi tự mở lại. Lời bài hát toàn màn hình bị mig nằm đè lên.
- **Cải thiện** — Mỗi lần mig ẩn vì game hay app toàn màn hình, tên app được ghi vào `hide.log` cạnh file cài đặt (chỉ trên máy này), để biết vì sao mig ẩn.

## Phiên bản 1.5.0

**24 tháng 12, 2026**

- **Mới** — Trang Ngày yêu, độc thân: đếm số ngày đang yêu, số ngày độc thân hoặc cả hai, mỗi bên một ngày riêng. Chọn cả hai thì bên bắt đầu trước dừng lại đúng ngày bên kia bắt đầu. Ngày chưa tới thì đếm ngược. Có tên và ảnh hai người, các mốc sắp tới (100 ngày, tròn năm, Valentine, 20/10, 11/11) và mig nhắc trước 7 ngày, trước 1 ngày, đúng ngày. Bật "Hiện trên island" để số ngày nằm cạnh đồng hồ.
- **Mới** — Ngày quan trọng của hai người: gõ `Nụ hôn đầu 20/3/2023` hoặc `Sinh nhật người ấy 12/1/2003` là có. Năm nào cũng nhắc, kèm số năm hoặc số tuổi.
- **Mới** — Tương tác trên trang Ngày yêu: hôn, ôm, nhớ, thả tim, một câu nói ngọt để gửi đi và gợi ý việc làm cùng nhau. Trang cũng có bản widget và ô ở Trang chính.
- **Mới** — Nối với người ấy: bấm nút mắt xích ở trang Ngày yêu, tạo link mời rồi gửi đi. Người ấy mở link (hoặc quét mã QR) bằng điện thoại, không cần cài gì, hay dán link vào mig trên máy tính khác. Bấm hôn, ôm, nhớ hay gửi lời yêu bên này thì bên kia hiện lên; bên kia đang tắt thì hiện khi mở lại. Trên điện thoại nhắn được câu tự gõ. Ngày yêu và các ngày quan trọng giống nhau ở hai bên. Nội dung được mã hoá giữa hai người, ảnh không gửi đi. Chưa nối thì mọi thứ chỉ nằm trên máy bạn. Máy tính bên kia cần bản 1.5.0.
- **Mới** — Sắp xếp nút ngay trên bảng: tab Điều khiển có nút Sắp xếp nút. Kéo để đổi chỗ, bấm để ẩn hoặc hiện. Mục Các trang chỉnh cả hàng tab phía trên.
- **Mới** — Nhắc việc bằng một câu: trong Hỏi nhanh, gõ `nhắc 20p lấy đồ`, `nhắc mai 8h họp` hoặc `nhắc thứ sáu 14h30 gửi báo cáo` rồi Enter. Tới giờ thẻ nhắc hiện lên và chờ đến khi bạn quay lại máy. Lời nhắc nằm trong Việc cần làm.
- **Mới** — Nhắc lặp lại: `nhắc mỗi ngày 21h uống thuốc`, `nhắc thứ hai hằng tuần 8h họp`, `nhắc ngày 5 hằng tháng đóng tiền nhà`. Thẻ nhắc có nút 10 phút nữa và Xong.
- **Mới** — Chép mã OTP: thông báo có mã xác nhận thì hiện nút Chép. Mã không nằm lại trong lịch sử clipboard.
- **Mới** — Báo sắp mưa: trước tối đa 90 phút, mỗi trận một lần. Tắt được ở Cài đặt → Chung.
- **Mới** — Giới hạn giờ dùng app: ở trang Thống kê, bấm vào một app để chọn mỗi ngày dùng tối đa từ 30 phút tới 3 giờ. Hết giờ mig nhắc, dùng tiếp thì cứ 15 phút nhắc lại. mig không chặn app.
- **Mới** — Tiếng nền để tập trung hoặc dễ ngủ: tiếng mưa, sóng biển, ồn nâu, ở Cài đặt → Báo thức. Hẹn giờ dừng nhạc cũng tắt luôn tiếng nền.
- **Mới** — Hỏi nhanh trả lời thêm: `bao nhiêu ngày đến tết`, `100 ngày nữa là ngày mấy`, `15/8 âm là ngày nào`, `2027 là năm con gì`, `giờ tokyo`, `mật khẩu mới`, `tung xúc xắc`.
- **Mới** — Nén ảnh JPG, WEBP xuống dưới 1 MB hoặc 200 KB để nộp hồ sơ, gửi email.
- **Mới** — Dùng được với trình đọc màn hình (Narrator, NVDA): đọc tên và trạng thái từng nút trong bảng và cửa sổ Cài đặt, bấm được nút, tự đọc thẻ thông báo khi hiện lên.
- **Mới** — Ngày lặp hằng năm: đặt tên cho một ngày trong lịch rồi bấm nút bên cạnh để chọn Một lần, Hằng năm (sinh nhật) hoặc Âm lịch, hằng năm (giỗ). mig nhắc trước 3 ngày, trước 1 ngày và đúng ngày. Những ngày này cũng hiện ở trang Hôm nay.
- **Mới** — Ghim cửa sổ: nút Ghim app ở tab Điều khiển giữ cửa sổ bạn vừa dùng luôn nằm trên các cửa sổ khác. Bấm lần nữa để bỏ. Đặt được phím tắt.
- **Mới** — Nén video vừa 10, 25 hoặc 50 MB để gửi Discord, email: chọn ở bảng đổi định dạng, dòng Nén vừa. Video quá dài thì mig báo thay vì nén ra hình không xem nổi.
- **Mới** — Nút Vào họp: sự kiện có link Google Meet, Zoom, Teams hoặc Webex thì thẻ nhắc và trang Hôm nay có nút mở thẳng cuộc họp. Tới đúng giờ thẻ hiện thêm một lần.
- **Mới** — Hẹn giờ dừng nhạc: ở trang Tắt máy trong tab Điều khiển, chọn Dừng nhạc. Hết giờ mig tạm dừng nhạc và video, máy vẫn chạy.
- **Cải thiện** — App Android tìm được máy tính cả khi máy tính bắt Wi-Fi phát từ chính điện thoại, hoặc nối qua dây USB.
- **Cải thiện** — App Android hỏi lại trước khi ghép với một máy tính khác từ link bên ngoài.
- **Sửa lỗi** — Gửi file từ điện thoại lúc mạng chập chờn có thể làm hỏng file. Gửi nhiều file qua mạng chậm thì bị từ chối giữa chừng.
- **Sửa lỗi** — Xoay điện thoại lúc đang chia sẻ thì file bị gửi hai lần.
- **Sửa lỗi** — Đặt lại cài đặt làm mất các mẫu câu đã lưu. Giờ mẫu câu được giữ lại.
- **Sửa lỗi** — Ở bảng gọn, chữ "Định dạng" bị nút MP4 đè lên khi đổi định dạng video.

---

## Phiên bản 1.4.0

**24 tháng 12, 2026**

- **Mới** — Cắt video: quay xong bấm nút kéo trên thẻ, kéo hai đầu dải hình để bỏ phần thừa rồi Lưu. Lăn chuột để chỉnh từng 0,1 giây. Video khác trong Kệ file cũng cắt được, ở bảng đổi định dạng. Bản cắt là file mới, video gốc giữ nguyên.
- **Mới** — Giữ máy không ngủ: nút Không ngủ ở tab Điều khiển. Bấm liên tiếp để chọn 30 phút, 1 giờ, 2 giờ hoặc đến khi tắt; để một lúc rồi bấm thì tắt. Màn hình vẫn có thể tự tắt.
- **Mới** — Rút USB an toàn: nút Rút hiện ngay khi cắm ổ USB, và có trong tab Điều khiển. Ổ đang bận thì mig báo.
- **Mới** — Mẫu câu: trong Hỏi nhanh, gõ `/mẫu stk = nội dung` để lưu, sau đó gõ `stk` rồi Enter là copy. Gõ `/mẫu tên` để lưu chữ vừa copy, `/mẫu tên =` để xoá. Đừng lưu mật khẩu: mẫu câu nằm trong file cài đặt, không mã hoá.
- **Mới** — Mã QR Wi-Fi: bấm biểu tượng QR trên nút Wi-Fi, người khác quét là vào mạng. Mật khẩu chỉ nằm trong mã trên màn hình, mig không lưu và không gửi đi đâu.
- **Mới** — Báo ổ đĩa sắp đầy: khi còn dưới 10% và dưới 20 GB, mỗi ổ nhiều nhất một lần một tuần. Có nút đổ Thùng rác (hỏi lại trước khi xoá) và nút mở trang dọn dẹp của Windows. Tắt được ở Cài đặt → Chung.
- **Sửa lỗi** — Đang chơi game hay xem phim toàn màn hình: báo thức không kêu, câu hỏi trước khi tắt máy không hiện và video đang quay không được lưu trước khi tắt. Giờ cả ba vẫn chạy đúng giờ, dù mig đang ẩn.
- **Sửa lỗi** — Máy ngủ khi đang hẹn giờ tắt: thức dậy thì lịch được đặt lại, luôn còn ít nhất một phút để huỷ. Đã quá giờ thì huỷ luôn, máy không tự tắt lúc bạn vừa mở lên.
- **Sửa lỗi** — Khi mig nằm trong taskbar, thẻ "Đã quay xong" bị khuất mất nửa dưới. Giờ thẻ nổi lên phía trên taskbar.
- **Sửa lỗi** — Tắt máy sớm rồi bật lại, island vẫn đếm ngược cho lịch tắt máy mà Windows đã bỏ.

---

## Phiên bản 1.3.0

**23 tháng 12, 2026**

- **Mới** — Tạm dừng khi quay video: nút tạm dừng ở cuối viên "Đang quay", bấm lại để quay tiếp. Đoạn tạm dừng không có trong video. Đặt được phím tắt ở Cài đặt → Phím tắt.
- **Mới** — Hẹn giờ tắt máy: nút Tắt máy ở tab Điều khiển. Chọn tắt sau 15 phút tới 3 giờ, hoặc đúng một giờ như 23:00. Trước khi tắt một phút, mig hỏi lại; bấm vào là huỷ.
- **Cải thiện** — Hẹn giờ, Nghỉ sau đó và Tắt máy sau chuyển từ trang Quay màn hình sang trang Báo thức.
- **Cải thiện** — Đang quay mà tới giờ tắt máy: câu hỏi huỷ không bị che nữa, và video được lưu lại 10 giây trước khi tắt.
- **Sửa lỗi** — Mở lại mig thì lịch tắt máy đã đặt biến mất khỏi island dù Windows vẫn sẽ tắt, nên không huỷ được.

---

## Phiên bản 1.2.0

**23 tháng 12, 2026**

- **Mới** — App Android làm lại màn hình chính: trạng thái máy tính, bài đang phát với nút lùi, phát, tiến, và thanh âm lượng của máy tính. Bốn ô để gửi tệp, nhận tệp, gửi clipboard và khoá máy (bấm hai lần). Cần mig 1.2.0 trên máy tính.
- **Mới** — App Android: danh sách nhận tệp có nút tải tất cả, nhấn giữ biểu tượng app để gửi, nhận hoặc điều khiển ngay, biểu tượng mới, và mục Kiểm tra bản mới.
- **Mới** — Nhắc khi quay lâu: mỗi 10 phút, mig báo video đã dài bao lâu, có nút Quay tiếp và Dừng. Hiện cả khi đang chơi toàn màn hình và không lọt vào video. Đổi số phút hoặc tắt ở Cài đặt → Quay màn hình.
- **Sửa lỗi** — Kéo tệp vào mig không nhận khi mig ở taskbar và chạy quyền quản trị viên.
- **Sửa lỗi** — Đang quay video thì không thấy câu hỏi nhận tệp từ điện thoại, nên gửi tệp luôn thất bại.
- **Sửa lỗi** — Phím tắt quay video không chạy khi game toàn màn hình đang che mig.
- **Sửa lỗi** — App Android cứ mời cập nhật dù vừa cài bản mới, và tự nhận mở cả những link không phải của mig.

## Phiên bản 1.1.0

**22 tháng 12, 2026**

- **Mới** — Trang Hôm nay: sự kiện, việc cần làm và thông báo gần đây ở cùng một chỗ. Lịch sử thông báo hiện icon, giờ và cả thông báo từ điện thoại; chỉ giữ trong bộ nhớ, tắt mig là hết.
- **Mới** — Thẻ nhắc hiện lên trước khi sự kiện trong lịch bắt đầu.
- **Mới** — Xem trước tài liệu Word, Excel, PowerPoint, OpenDocument, EPUB và RTF, không cần cài Office. Ảnh trong tài liệu cũng hiện (trừ RTF, chỉ có chữ).
- **Mới** — Lời bài hát toàn màn hình, nền lấy màu từ ảnh bìa.
- **Mới** — Thời tiết chọn được thành phố: bấm tên nơi trên thẻ thời tiết rồi gõ tên. Bảng rộng có thêm dự báo 4 ngày tới.
- **Cải thiện** — Widget, thời tiết và nền bảng vẽ lại: thẻ có màu, vòng tròn, ly nước gợn sóng, đồng hồ kim, ánh sáng nhẹ phía sau.
- **Cải thiện** — Lăn chuột trong Widget đi qua từng trang bên trong, hết trang mới sang tab kế.

## Phiên bản 1.0.0

**22 tháng 12, 2026**

**Bản chính thức đầu tiên của mig.** Cảm ơn bạn đã dùng từ những bản đầu. Bản này tập trung làm cho mọi thứ chắc chắn hơn.

- **Mới** — Lịch Google và Outlook hiện đủ sự kiện: cả ngày, nhiều ngày, lặp hằng tháng, hằng năm và theo số lần. Giờ ở múi giờ khác được đổi đúng về giờ của bạn.
- **Mới** — Chỉnh độ sáng màn hình laptop ngay trong Điều khiển.
- **Mới** — Gương có nút Xoá ảnh để bỏ ảnh nền đang dùng. File ảnh của bạn vẫn còn.
- **Mới** — Bộ cài có tiếng Việt.
- **Sửa lỗi** — File xuất cài đặt không còn kèm link lịch riêng tư. Nếu bạn từng chia sẻ file xuất từ bản 0.27.19 sau khi dán link lịch, hãy đặt lại địa chỉ bí mật trong Google hoặc Outlook.

## Phiên bản 0.27.19

**22 tháng 12, 2026**

- **Mới** — Hỏi nhanh tìm được mọi thứ: gõ để tìm app, hành động của mig, trang, cài đặt và file theo tên. ↑ ↓ để chọn, Enter để chạy. Việc tìm file chỉ diễn ra trên máy bạn.
- **Mới** — Âm lượng từng app: Điều khiển → Âm thanh, kéo để chỉnh hoặc tắt tiếng riêng một app. Hàng đầu tiên để đổi nhanh giữa loa, tai nghe và màn hình.
- **Mới** — Chụp cuộn trang dài: trong Chụp & chú thích (Alt+Shift+A), kéo chọn vùng rồi bấm ↓ hoặc phím L. mig tự cuộn và ghép thành một ảnh.
- **Mới** — Chế độ tự đổi khi chơi game, làm việc, xem phim: bớt hiệu ứng và im thông báo. Bật ở Cài đặt → Chung.
- **Mới** — Lịch Google hoặc Outlook qua link iCal: sự kiện hiện trong lịch, mig nhắc trước 5 phút. Dán link ở Cài đặt → Báo thức.
- **Mới** — Clipboard lọc theo Chữ, Link, Ảnh, File; ô tìm nhận các từ theo thứ tự bất kỳ.
- **Mới** — Giữ và kéo thẻ ở trang Công cụ và Hiệu năng của Widget để đổi chỗ.
- **Mới** — Chọn cách tiết kiệm pin: khi dùng pin, luôn bật hoặc tắt.
- **Mới** — Quay màn hình xong có nút tạo GIF. Ảnh đã ghim: Ctrl + lăn chuột để làm trong suốt, phím T để bật tắt luôn ở trên.
- **Cải thiện** — Biểu đồ hiệu năng chạy liên tục, sóng nhạc theo tần số quét của màn hình, cuộn Cài đặt mượt hơn và tốn ít CPU hơn.
- **Sửa lỗi** — Bấm vào taskbar không còn che mất sóng nhạc.
- **Sửa lỗi** — Thoát mig khi đang ghim ảnh không còn làm mig tự mở lại.

## Phiên bản 0.27.18

**20 tháng 12, 2026**

- **Mới** — Chụp & chú thích (Alt+Shift+A): kéo chọn vùng (có kính lúp và kích thước), rồi vẽ mũi tên, số bước, khung, làm mờ, làm nổi bật. Enter để sao chép và lưu; có thể ghim ảnh lên màn hình hoặc đọc chữ trong ảnh.
- **Mới** — Hút màu (Alt+Shift+C): kính lúp 11 × 11 điểm ảnh, bấm để sao chép mã HEX, kèm lớp Tailwind gần nhất và độ tương phản WCAG.
- **Mới** — Icon màu: mỗi icon ở thanh tab và mỗi ô công cụ ở Home có màu riêng. Cài đặt → Giao diện → Thanh tab có công tắc bật tắt, nút Mặc định và chấm màu để đổi màu từng icon.
- **Sửa lỗi** — Bảng Cài đặt ở chế độ kính mờ bo đủ 4 góc: mig tự vẽ kính mờ thay cho kính của Windows (vốn phủ kín cả khung chữ nhật).
- **Sửa lỗi** — Thẻ TikTok trên Discord lại có ảnh đại diện: mig thử lần lượt nhiều nguồn ảnh, nguồn này hết lượt thì dùng nguồn sau.
- **Sửa lỗi** — Nhạc nền của Riot Client và Liên Minh Huyền Thoại không còn bị coi là bài đang phát.

## Phiên bản 0.27.17

**18 tháng 12, 2026**

- **Mới** — Cài đặt có trang Discord riêng: một công tắc chung và công tắc cho từng nguồn (app nghe nhạc, YouTube Music, SoundCloud, YouTube, TikTok, Reels Facebook, Reels Instagram). Tắt công tắc chung là tắt hết.
- **Mới** — Nhận diện SoundCloud và Reels Facebook, Instagram trên trình duyệt. Thẻ Reels Facebook hiện mô tả, tên trang và mở đúng reel.
- **Mới** — Hỗ trợ trình duyệt Cốc Cốc.

## Phiên bản 0.27.16

**18 tháng 12, 2026**

- **Cải thiện** — Discord cập nhật nhanh hơn khi bạn skip hoặc tua: mig gom các thay đổi và gửi một lần, nên không bị Discord làm chậm.
- **Cải thiện** — Đọc link YouTube và YouTube Music trên web ngay từ thanh địa chỉ, kể cả khi trình duyệt không ở trên cùng. Nút trên Discord mở đúng bài.
- **Cải thiện** — Lướt TikTok sang video mới được nhận gần như ngay.

## Phiên bản 0.27.15

**18 tháng 12, 2026**

- **Mới** — Mở Hỏi nhanh bằng Alt + Space để tìm ứng dụng, tính toán và chạy lệnh. Bấm /download để tải trực tiếp qua HTTPS, tạm dừng, tiếp tục hoặc huỷ.
- **Mới** — Chỉnh văn bản, chọn ngôn ngữ, dán để dịch và đọc bằng giọng Windows. Kéo tệp vào mig để nén ZIP, lưu vào Kệ hoặc gửi sang điện thoại.
- **Mới** — Lọc và ghim lịch sử cục bộ trong 48 giờ. Bản sao giới hạn 64 MB mỗi tệp và 512 MB tổng cộng. Có thể tạm dừng trong Lịch sử.
- **Cải thiện** — Chỉnh độ bo góc, tốc độ hiệu ứng và thứ tự tab. Tự ẩn thông báo khi nhận diện trình chiếu và sao lưu cấu hình trước khi nhập.
- **Sửa lỗi** — Tải tiếp bản cập nhật khi mạng chập chờn, kiểm tra tệp cài đặt và mở lại mig. Bộ cài thử khôi phục bản cũ khi khởi chạy thất bại.
- **Sửa lỗi** — Khung chụp vùng bám sát bảng trên taskbar. Giảm vẽ lại khi ẩn và sửa quản lý bộ nhớ khi chuyển giữa các màn hình có DPI khác nhau.

---

## Phiên bản 0.27.14

**17 tháng 12, 2026**

- **Cải thiện: TikTok trên trình duyệt** — Xem TikTok trên Edge, island và Discord giờ hiện đúng video đang xem: mô tả video, tên tài khoản và ảnh đại diện, thay cho tiêu đề trang "… | TikTok".
- **Cải thiện: Thẻ TikTok trên Discord** — Bấm vào thẻ (tiêu đề, ảnh hay dòng TikTok) mở đúng video đang xem, có thanh thời gian giây đang xem và độ dài video như bài nhạc.

---

## Phiên bản 0.27.13

**17 tháng 12, 2026**

- **Mới: Làm nét ảnh** — Copy một ảnh, mở nó trong lịch sử copy rồi bấm Làm nét: ảnh rõ cạnh hơn được copy lại, dán là dùng được. Làm ngay trên máy, không gửi ảnh đi đâu.
- **Sửa lỗi: Đọc chữ** — Khi đã tải gói tiếng Việt, Chữ từ màn hình, Dịch chữ trên màn hình và Lấy chữ từ ảnh có thể ra trống dù ảnh có chữ. Giờ đọc đúng.

---

## Phiên bản 0.27.12

**17 tháng 12, 2026**

- **Mới: Nhắc uống nước và đứng dậy** — Trong Cài đặt › Báo thức, chọn nhắc sau mỗi 30, 45, 60 hoặc 90 phút dùng máy. Rời máy tính hơn 5 phút được tính là đã nghỉ.
- **Mới: Lấy chữ từ ảnh vừa copy** — Copy một ảnh có chữ, island tự đọc chữ và hiện nút Lấy chữ để copy ngay. Chữ được đọc ngay trên máy, không gửi đi đâu.
- **Mới: Bảng màu đã lấy** — Màu lấy bằng công cụ Lấy màu được lưu ở mục Đã lưu trên Trang chủ (trước là mục QR), cạnh các mã QR đã quét. Bấm để copy, rê chuột hiện nút xoá.
- **Mới: Đo tốc độ mạng** — Gõ "đo mạng" trong Hỏi nhanh để xem tốc độ tải xuống và ping (dùng máy chủ đo của Cloudflare, tải tối đa 100 MB).
- **Mới: Xem màn hình máy tính trên điện thoại** — Nút "Xem màn hình máy tính" trong trang Chuột của app điện thoại, chạy khoảng 20 khung hình/giây, xoay ngang được. Chỉ dùng được khi cùng Wi-Fi.
- **Cải thiện** — Khôi phục cài đặt mặc định giữ lại các mã QR và màu đã lưu.

---

## Phiên bản 0.27.11

**17 tháng 12, 2026**

- **Dịch** — Tab Dịch riêng như trang dịch: chọn ngôn ngữ từ danh sách, gõ và sửa chữ thoải mái (Ctrl+A, C, V, X, Z), bản dịch hiện gần như ngay khi gõ. Dùng Google Dịch miễn phí.
- **Dịch chữ trên màn hình** — Kéo khung quanh chữ ở bất kỳ đâu để đọc và dịch. Chữ quét ra giữ đúng đoạn, danh sách, cột và bảng.
- **Mã QR** — Bấm ô Mã QR để chọn Quét hoặc Tạo. Quét xong hiện ảnh và nội dung mã, bạn chọn Mở, Copy hoặc Đóng. Mục QR ở Trang chủ lưu các mã vừa quét, có nút xoá. Tạo mã từ chữ bạn gõ.
- **Đổi đơn vị** — Hỏi nhanh hiểu "5 km sang dặm", "100 độ C sang F": độ dài, khối lượng, thể tích, tốc độ, diện tích, dung lượng và nhiệt độ.
- **Báo thức** — Thêm đến 5 báo thức, mỗi cái có tên, giờ, lặp và chuông riêng; xoá từng cái. Có Pomodoro 4 vòng 25 phút.
- **Lịch** — Lịch tháng trong tab Thời tiết, đặt tên ngày và được nhắc trước một ngày.
- **Giao diện Cài đặt** — Nút đổi tiếng Việt / tiếng Anh và sáng / tối ngay trên cùng, có hiệu ứng chuyển.
- **Điện thoại** — Thông báo từ điện thoại hiện trên island, bấm để trả lời khi cùng Wi-Fi.
- **Sửa lỗi** — Bố cục Trang chủ không còn quay về mặc định khi có ô Dịch.

---

## Phiên bản 0.27.10

**17 tháng 12, 2026**

- **Cập nhật Windows** — Xem nguyên nhân khi cập nhật thất bại, thử lại hoặc mở trang tải thủ công.
- **Thanh tab và Trang chủ** — Kéo để đổi thứ tự, ẩn từng nút và chọn đến tám tiện ích, gồm CPU, RAM và pin điện thoại. Có thể lưu bố cục theo ứng dụng.
- **Cá nhân hóa** — Chọn màu theo hình nền và đặt lời chào riêng. Mặc định mig hiện khi chụp hoặc quay màn hình và không giới hạn ở ứng dụng nghe nhạc.
- **Quyền riêng tư** — Mỗi lần vào Gương, camera chờ bạn bật. Chia sẻ camera ảo và đồng bộ bộ nhớ tạm hai chiều có công tắc riêng.
- **Kệ và lịch sử sao chép** — Xóa từng mục và hoàn tác trong 5 giây.
- **Điện thoại** — Xác nhận khi quét mã QR, xem pin và kéo tệp để gửi sang điện thoại.

---

## Phiên bản 0.27.9

**16 tháng 12, 2026**

- **Điện thoại** — Quét mã một lần để lưu PC. Chọn gửi tệp, nhận tệp từ Kệ hoặc điều khiển PC ngay trên màn hình ghép đôi.
- **Kết nối** — Khi dùng 4G, mig đi thẳng qua Internet nếu mã ghép đôi hỗ trợ. Gửi và nhận tệp hoạt động độc lập với màn hình điều khiển. Bấm mã QR trên PC để phóng to.
- **Windows** — Sửa lỗi bộ cài có thể bị đóng cùng mig. Kiểm tra tệp tải về, thử lại khi lỗi và hoãn tự cập nhật khi đang ghi hoặc truyền tệp.
- **Khởi động** — mig viết một trong 13 lời chào ở giữa mép trên màn hình rồi trở về vị trí đã lưu. Bấm để bỏ qua. Khi Windows tắt hiệu ứng chuyển động, mig bỏ qua lời chào.

---

## Phiên bản 0.27.8

**16 tháng 12, 2026**

- **Phím tắt** — Quay màn hình và Ghi âm nằm đầu danh sách Thêm phím tắt. Nhấn một lần để bắt đầu, nhấn lại để dừng. Mặc định chưa gán phím.
- **Quay màn hình** — Dùng vùng quay đã chọn trong cài đặt. Nhấn lại khi đang chọn vùng hoặc chờ bắt đầu để hủy.
- **Lưu tệp** — Các bản ghi tạo trong cùng một giây có tên riêng. mig dọn tệp đang ghi nếu mã hóa thất bại.
- **Điều khiển** — Có nhãn Chế độ nguồn Windows. Có thể ẩn hàng này trong Cài đặt → Nút điều khiển mà vẫn giữ chế độ nguồn của máy.
- **Android** — Dùng lại APK đã ký v0.27.7 vì ứng dụng điện thoại không thay đổi.

---

## Phiên bản 0.27.7

**16 tháng 12, 2026**

- **Mới** — 22 thao tác có thể gán phím tắt, gồm chỉnh âm lượng, tua 5 giây, trộn bài và mở nhanh các bảng. Các phím mới mặc định để trống.
- **Mới** — Cuối mục Cài đặt → Chung có nút mở thư mục chứa settings.ini và đặt lại mặc định. mig sao lưu tùy chỉnh trước khi đặt lại.
- **Cải thiện** — Thêm tùy chọn kính mờ cho bảng mig, cửa sổ cài đặt và taskbar Windows. Khi thu gọn trên taskbar, mig giữ viền sóng phía trên.
- **Sửa lỗi** — Ẩn lời bài hát vẫn giữ thông tin bài đang phát. Shuffle hỗ trợ ytm-rs khi bật Stream Deck và các trình phát tương thích.
- **Android** — Cập nhật số phiên bản lên 0.27.7, giữ nguyên chức năng ứng dụng đồng hành.

---

## Phiên bản 0.27.6

**15 tháng 12, 2026**

- **Chọn nhanh trong Kệ file** — Bấm Chọn để đánh dấu nhiều tệp. Chọn tất cả chỉ áp dụng cho bộ lọc hiện tại và bỏ qua tệp đang sao chép.
- **Mở tệp và thư mục** — Mỗi thẻ có nút Mở và biểu tượng thư mục để tìm tệp trong File Explorer. Video quay bằng mig hiện giờ và ngày quay để dễ phân biệt.
- **Xác nhận trước khi xóa hàng loạt** — mig hiển thị số tệp sẽ chuyển vào Thùng rác và số mục chỉ gỡ khỏi Kệ. Tệp bên ngoài các thư mục lưu trữ của mig được giữ nguyên.

---

## Phiên bản 0.27.5

**15 tháng 12, 2026**

- **Phím tắt** — Mở Cài đặt → Phím tắt → Thêm phím tắt để chọn một trong 9 thao tác. Bạn có thể gán F10 để bật hoặc tắt mic, đổi phím hay xóa từng mục. mig giữ các phím bạn đã gán và không gán sẵn phím mới.
- **Mic** — Sau khi đổi trạng thái, mig hiển thị kết quả Windows trả về.
- **YouTube trên Edge** — Nhận diện thêm tiêu đề cửa sổ có nhiều tab và kiểm tra lại khi tiêu đề cập nhật chậm. Ưu tiên phiên đang phát nếu Windows còn chọn phiên đã tạm dừng.
- **Discord** — Giữ hai công tắc riêng cho YouTube và TikTok. mig gửi tiêu đề trước, bổ sung liên kết khi xác định được video và hiển thị tình trạng kết nối trong Cài đặt → Nhạc. Tự kết nối lại khi Discord khởi động lại.

---

## Phiên bản 0.27.4

**15 tháng 12, 2026**

- **Điện thoại** — Ưu tiên kết nối qua Internet khi dùng 4G. PC phát hiện đường truyền bị treo và tự kết nối lại. Android thử lại lâu hơn khi mạng yếu.
- **Discord** — Bật hoặc tắt riêng việc chia sẻ YouTube và TikTok, kèm tiêu đề và liên kết video.
- **Giao diện** — Thêm kiểu mắt, màu tùy chỉnh, tốc độ chớp mắt và tùy chọn tắt chớp. Thêm gợi ý khi rê chuột và tùy chọn đĩa nhạc.
- **Hiển thị** — Sửa viền sóng nhạc và biểu tượng ứng dụng trong tab Thời gian sử dụng.

---

## Phiên bản 0.27.3

**14 tháng 12, 2026**

- **Mới · Nút Kiểm tra cập nhật**
  Đầu Cài đặt → Chung có dòng ghi bản đang dùng, lần kiểm tra gần nhất và nút "Kiểm tra cập nhật". Mở Cài đặt là mig tự hỏi GitHub ngay (nếu lần trước đã quá 5 phút), nên bản mới hiện ra mà không phải đợi tới lần kiểm tra 6 giờ.

## Phiên bản 0.27.2

**14 tháng 12, 2026**

- **Mới · Vạch nhỏ cả khi chơi game**
  Game toàn màn hình cũng thu island thành vạch nhỏ thay vì ẩn hẳn. Tắt ở Cài đặt → Chung → "Vạch nhỏ cả khi chơi game".

- **Mới · Chỉ mở khi thấy chuột**
  Game đang giấu hay giữ con trỏ (lúc ngắm bắn) thì kéo chuột lên vạch nhỏ hay viên mắt nhỏ, hoặc bấm vào đó, đều không mở island.

- **Mới · Độ đậm kính mờ**
  Cài đặt → Chung có thêm "Độ đậm kính mờ" (20–90 %) khi chọn nền kính mờ.

- **Cải thiện · Thu nhỏ gọn hơn**
  Viên thu nhỏ chỉ còn đôi mắt, bỏ hai bàn tay. Đang phát nhạc thì island không thu nhỏ.

- **Cải thiện · Tự cập nhật chắc hơn**
  Vẫn kiểm tra mỗi 6 giờ, nay tính theo đồng hồ thật (cả lúc máy ngủ); lỗi mạng thì 30 phút sau thử lại. Không tự cập nhật khi đang xem video hay chơi game toàn màn hình.

## Phiên bản 0.27.1

**14 tháng 12, 2026**

- **Mới · Thống kê 30 ngày**
  Tab Thống kê có thêm nút "30 ngày": cộng thời gian dùng từng app trong 30 ngày qua, biểu đồ 30 cột có mốc ngày. Dòng "Mỗi ngày" chia cho số ngày đã đếm thật, nên máy mới cài không bị kéo trung bình xuống.

- **Sửa lỗi · Icon trang web lúc có lúc không (như Claude)**
  Khi dịch vụ icon của Google lỗi với một trang, mig lấy icon của chính trang đó rồi tới bản của DuckDuckGo. File icon tải về chỉ được giữ khi đọc được thành ảnh.

## Phiên bản 0.27.0

**14 tháng 12, 2026**

- **Mới · Tự thu nhỏ khi không dùng**
  Để yên island một lúc, nó co lại thành đôi mắt nhỏ và hai bàn tay bám ở mép trên. Chỉ chuột vào hoặc bấm là island hiện ra, bấm thêm lần nữa mới mở bảng. Tắt ở Cài đặt → Chung → "Tự thu nhỏ khi không dùng".

- **Mới · Mạng xã hội trong tab AI**
  Thêm Facebook, Messenger, Instagram, TikTok, YouTube, X, Threads, Zalo, Discord, Telegram, Reddit, LinkedIn, Pinterest, Twitch, mỗi trang một ô có icon.

- **Cải thiện · Icon thật cho từng app**
  Tab Thống kê và widget Hiệu năng hiện icon và tên thật của app ("Path of Exile", "Microsoft Edge") thay cho chữ cái và ô màu, kể cả với app đã đếm từ bản cũ.

- **Cải thiện · Cài đặt nền kính mờ mặc định**
  Cửa sổ Cài đặt dùng nền kính mờ nếu bạn chưa chọn nền nào. Đổi sang nền đặc ở Cài đặt → Chung.

- **Sửa lỗi · Nút đóng cửa sổ Cài đặt không chạy**
  Bấm nút × giờ đóng được cửa sổ (phím Esc vẫn đóng như trước).

- **Sửa lỗi · Tìm kiếm trong Cài đặt mở thêm cửa sổ thứ hai**
  Bấm một kết quả tìm kiếm giờ chuyển ngay sang trang đó trong cùng cửa sổ.

- **Sửa lỗi · Vạch nhỏ lem nhem khi đang phát nhạc**
  Lúc thu thành vạch, island không còn vẽ viền sóng nhạc và hiệu ứng lấp lánh quanh vạch. Video toàn màn hình trong Cốc Cốc, Zen và các trình duyệt khác cũng được thu thành vạch thay vì ẩn hẳn.

- **Sửa lỗi · Icon trang web không hiện sau một lần mất mạng**
  Icon tải lỗi sẽ được thử tải lại sau nửa phút, không phải chờ mở lại mig.

## Phiên bản 0.26.0

**14 tháng 12, 2026**

- **Mới · Cửa sổ Cài đặt mới**
  Kiểu Windows 11: thanh bên trái với icon từng trang, tiêu đề lớn kèm một dòng mô tả, mỗi cài đặt một thẻ có dòng giải thích bên dưới. Công tắc ghi rõ Bật / Tắt, nút chọn có gạch màu nhấn dưới lựa chọn đang dùng.

- **Mới · Cài đặt là một cửa sổ riêng**
  Mở ở giữa màn hình thay vì sát island. Kéo ở dải tiêu đề để đưa đi đâu cũng được, lần sau mở lại đúng chỗ đó. Có nút thu nhỏ xuống taskbar và nút đóng ở góc phải. Cửa sổ không còn đè lên mọi cửa sổ khác.

- **Mới · Vạch nhỏ khi toàn màn hình hoặc lướt web**
  Xem video toàn màn hình, hoặc trình duyệt đang phóng to, thì island thu thành một vạch mảnh ở mép. Rê chuột lên vạch là island mở xuống. Bật tắt ở Cài đặt → Chung; bấm vào tên app ở hàng "Vạch nhỏ cho app" để tắt riêng cho app đó. Game toàn màn hình vẫn ẩn hẳn như trước.

- **Mới · Tab Thống kê**
  Nút mới cạnh Widget. Xem hôm nay hoặc 7 ngày: tổng thời gian, cột theo từng ngày, các app dùng nhiều nhất kèm icon và thời gian chạy nền (nhạc, video phát phía sau). Bấm thùng rác hai lần để xoá số liệu đang xem.

- **Mới · Tab AI**
  Nút mới cạnh Hỏi nhanh: ChatGPT, Claude, Gemini, Perplexity, Copilot, Grok, DeepSeek, Meta AI, Mistral, Qwen, Kimi, NotebookLM, Poe, HuggingChat. Bấm ô nào là mở trang đó trong trình duyệt.

- **Cải thiện · File cài nhỏ hơn nhiều**
  Từ 22,5 MB xuống khoảng 4 MB. Gói đọc chữ tiếng Việt cho Copy chữ không còn nằm trong file cài: lần đầu copy chữ mig tự tải về, hoặc bấm "Tải tiếng Việt" ở Cài đặt → Quay màn hình. Máy đã có gói từ bản cũ thì dùng tiếp như trước.

- **Cải thiện · Gỡ cài đặt dễ tìm**
  Thư mục cài mig có sẵn lối tắt "Uninstall mig".

## Phiên bản 0.25.19

**14 tháng 12, 2026**

- **Mới · Chủ đề Tự chỉnh**
  Chủ đề thứ 10 ở Cài đặt → Giao diện. Kéo chọn màu bên trái, màu bên phải và độ sáng; nền chuyển dần từ màu này sang màu kia. Kéo độ sáng quá nửa thì thành chủ đề sáng, chữ tối.

- **Mới · Lưu tới 6 ảnh nền của bạn**
  Lưới Nền giữ các ảnh bạn đã chọn, mỗi ảnh một ô, bấm để đổi qua lại; ô "+" để thêm ảnh. mig giữ bản sao trong %APPDATA%\mig\backgrounds nên xoá hay chuyển ảnh gốc vẫn không mất. Rê chuột vào ảnh rồi bấm × để bỏ.

- **Cải thiện · Màu chủ đề mới**
  9 chủ đề được pha lại màu, nền bảng chuyển màu từ hai bên thay cho vầng sáng ở góc. Cửa sổ Cài đặt và bảng mọc lên từ taskbar cũng theo màu chủ đề (Cổ điển vẫn hoà vào taskbar như cũ).

---

## Phiên bản 0.25.18

**14 tháng 12, 2026**

- **Mới · Điện thoại qua internet không cần cài gì**
  Remote điện thoại giờ dùng được cả khi điện thoại ở mạng khác (4G, Wi-Fi khác) ngay khi bật, không phải tự dựng relay Cloudflare hay copy địa chỉ nữa. mig nối sẵn tới một relay chung; mỗi máy có phòng và mã khoá riêng, máy tính vẫn kiểm tra mã như cũ. Dòng "Qua internet" ở tab Điện thoại chỉ còn là công tắc bật/tắt. Vẫn dùng được relay riêng bằng dòng `RelayUrl=` trong settings.ini.

- **Cải thiện · Sóng nhạc, Hiệu ứng, Màu và Nền ở trang Giao diện**
  Bốn mục này chuyển từ trang Nhạc sang Cài đặt → Giao diện. Nền giờ là lưới ảnh thu nhỏ, bấm thẳng vào ảnh để chọn, ảnh đang dùng có viền màu nhấn; ô cuối là ảnh của bạn.

- **Sửa lỗi · Mất chữ trong Cài đặt ở chủ đề sáng**
  Ở chủ đề Sáng và Anh đào, khi island đang dùng ảnh nền, chữ trong cửa sổ Cài đặt bị trắng trên nền trắng. Giờ chữ luôn tối và dễ đọc.

- **Sửa lỗi · Hộp chọn file bị cửa sổ Cài đặt che**
  Chọn ảnh nền, ảnh gương, nhập/xuất cài đặt, ghim app, chọn file cho Kệ, gửi file sang điện thoại hay chuyển đổi file: hộp chọn file giờ luôn hiện trên cửa sổ Cài đặt và island, không còn bị che phía sau.

---

## Phiên bản 0.25.17

**13 tháng 12, 2026**

- **Mới · 3 chủ đề màu mới**
  Đại dương (xanh biển sâu), Than chì (xám trung tính) và Anh đào (chủ đề sáng thứ hai, nền trắng hồng). Giờ có 9 chủ đề ở Cài đặt → Giao diện.

- **Cải thiện · Chủ đề đẹp hơn**
  Khi mở island, nền mỗi chủ đề có hai vầng sáng màu mềm, một ở góc trên phải, một ở góc dưới trái. Màu các chủ đề cũ đậm và sạch hơn; chủ đề Sáng có thẻ trắng và màu nhấn xanh dương. Cổ điển vẫn đen tuyền như tai thỏ camera. Cửa sổ Cài đặt cũng đổi nền theo chủ đề, và thẻ xem trước chủ đề có vầng sáng như thật.

- **Cải thiện · Nút chuyển trang Widget gọn hơn**
  ‹ và › nằm ở hai đầu một viên thuốc, mỗi trang một chấm, trang đang xem là vạch dài màu nhấn. Không còn bị đè lên nhau.

- **Sửa lỗi · Thẻ xem trước lệch với lựa chọn**
  Rê chuột lên ‹ hoặc › ở các hàng chọn (ví dụ Nhạc → Nền) giờ thẻ xem trước khớp với tên đang hiện, không nhảy sang lựa chọn kế tiếp.

---

## Phiên bản 0.25.16

**13 tháng 12, 2026**

- **Sửa lỗi · Giao diện Sáng không thấy chữ trong Cài đặt**
  Cửa sổ Cài đặt giữ nền tối trong khi chữ đã chuyển sang màu đen. Giờ nền theo màu sáng của giao diện, mọi trang đọc rõ.

- **Sửa lỗi · Kéo island sang ngang bị lưu hình**
  Nhấn giữ rồi kéo island sang trái phải không còn để lại hình cũ chồng lên hình mới.

- **Sửa lỗi · Nền kính mờ ở giao diện Sáng**
  Kính mờ phía sau bảng của island giờ là lớp trắng đục, chữ đen nằm trên đó vẫn rõ dù màn hình phía sau tối.

---

## Phiên bản 0.25.15

**13 tháng 12, 2026**

- **Mới · Trang Hiệu năng giống Task Manager**
  Trang đầu của tab Widget có 5 ô CPU, RAM, GPU, Ổ đĩa và Mạng, mỗi ô có số và đường biểu đồ. Bên dưới là danh sách app đang chạy với cột CPU và Bộ nhớ, sắp xếp được theo từng cột. Nút × tắt app: mig xin app đóng trước để còn lưu, 3 giây sau còn chạy mới buộc tắt.

- **Mới · Thời gian dùng máy**
  Trang mới trong tab Widget: máy bật bao lâu, bạn dùng bao lâu, mỗi app mở bao lâu. Xem theo hôm nay, 7 ngày hoặc 30 ngày, có biểu đồ từng ngày. Dữ liệu chỉ lưu trên máy bạn. Nút "Xuất file tổng kết" ghi bản tổng kết ra file chữ rồi mở ra.

- **Mới · Ghim và nhắc việc nhanh**
  Rê chuột lên một việc trong tab Nhắc việc sẽ có nút ghim (việc hiện trên island khi đóng) và nút chuông (nhắc sau 15 phút, 1 giờ hoặc 3 giờ). Đến giờ chỉ hiện một thông báo ngắn, không đổ chuông như báo thức.

- **Mới · Hiện bài đang nghe lên Discord**
  Hồ sơ Discord hiện bài đang nghe với ảnh bìa, tên ca sĩ và thanh thời gian. Bấm vào tên bài hoặc ảnh bìa là mở đúng video trên YouTube. Bật tắt ở Cài đặt → Nhạc hoặc menu khay.

- **Mới · Chọn chủ đề có xem trước**
  Cài đặt → Giao diện có 6 thẻ, mỗi thẻ là bản thu nhỏ của island theo màu chủ đề đó.

- **Mới · Nút lùi trong Cài đặt**
  Nút lùi ở góc trái cửa sổ Cài đặt đưa bạn về bảng của island.

- **Mới · Đổi thêm định dạng**
  Ảnh sang TIFF và BMP, nhạc sang WAV và FLAC, PDF sang ảnh PNG / JPG từng trang hoặc sang chữ.

- **Cải thiện · Giao diện mới**
  Thanh tab chỉ còn biểu tượng, nền kính mờ khi mở island (tắt được ở menu khay), thẻ nhạc mới với thanh thời gian dạng sóng, Kệ file xếp thành ô. Widget lên ô thứ 3, Mặt trời gộp vào tab Widget.

- **Cải thiện · Chuyển tab mượt hơn**
  Mọi tab cao bằng nhau nên khung không co giãn khi chuyển tab. Nền kính mờ không còn làm island khựng hai lần mỗi giây.

- **Cải thiện · Trang Chung gọn hơn**
  Các công tắc xếp 2 cột, cả trang vừa một màn, không phải lăn chuột.

- **Cải thiện · Kéo file vào island khi mig chạy quyền admin**
  Kéo file từ Explorer vào island giờ được cả khi mig chạy bằng quyền admin.

- **Sửa lỗi · Quay màn hình dừng ngay và báo lỗi**
  Bấm Quay rồi bấm lại ngay không còn dừng luôn. Dừng quá sớm vẫn lưu được video thay vì báo "Lỗi".

- **Sửa lỗi · Island không còn mờ và bấm xuyên qua khi giữ Ctrl**
  Cửa sổ Cài đặt cũng không còn tự mờ khi chuột rời đi.

- **Sửa lỗi · Kéo chỉ thư mục vào island làm mig tắt**

---

## Phiên bản 0.25.14

**12 tháng 12, 2026**

- **Mới · Thả file gần island là nhận**
  Không cần nhắm trúng island nữa: kéo file từ Explorer, Desktop hay trình duyệt rồi thả trong khoảng 90 px quanh island, island tự mở Kệ file và cất file vào. Vùng nhận file chỉ có khi bạn đang kéo, nên bấm chuột bình thường vào cửa sổ bên dưới không bị ảnh hưởng.

- **Mới · Nút "Thêm file" ở Kệ file**
  Chọn file từ máy để đưa vào Kệ file, không cần kéo thả. Chọn được nhiều file một lúc.

- **Mới · Nút "Gửi điện thoại" ở Kệ file**
  Chọn file rồi gửi thẳng sang mig trên điện thoại. Chưa kết nối điện thoại thì island chỉ cách kết nối, file chờ sẵn trên kệ.

- **Cải thiện · Nút gửi điện thoại trên từng file luôn hiện**
  Rê chuột lên một file trên kệ là có nút xanh hình điện thoại, kể cả khi chưa kết nối điện thoại.

---

## Phiên bản 0.25.13

**12 tháng 12, 2026**

- **Mới · Hiện kiểu dynamic khi toàn màn hình**
  Khi chơi game hay xem phim toàn màn hình, island vẫn ẩn, nhưng có gì mới (thông báo, chỉnh âm lượng, báo thức, tải xong file) thì nó trượt xuống hiện một lát rồi tự ẩn lại. Bấm chuột lúc đó vẫn vào game. Mặc định tắt: bật ở Cài đặt → Chung → "Game & toàn màn hình", hoặc chuột phải icon mig ở khay → "Game & toàn màn hình".

- **Mới · Island vẫn hiện khi game ở dạng cửa sổ**
  Trước đây cứ mở game là island ẩn, kể cả khi game chạy trong cửa sổ. Giờ game ở dạng cửa sổ thì island vẫn hiện; game toàn màn hình thì vẫn ẩn như cũ. Muốn ẩn như trước thì tắt "Hiện khi game ở dạng cửa sổ" ở cùng chỗ trên.

- **Cải thiện · Gom tuỳ chọn game vào một chỗ**
  Mục "Hiện trên app toàn màn hình" trong menu khay đổi thành "Game & toàn màn hình", gồm hai công tắc mới và danh sách app luôn hiện island.

---

## Phiên bản 0.25.12

**11 tháng 12, 2026**

- **Mới · Chọn app toàn màn hình vẫn hiện island**
  Game và app toàn màn hình vẫn tự ẩn island như trước, nhưng giờ bạn chọn được app nào thì island vẫn hiện. Chuột phải icon mig ở khay → "Hiện trên app toàn màn hình" → tick app đó. Danh sách gồm các app toàn màn hình bạn mở gần đây.

- **Sửa lỗi · Island mất khi thoát game bằng phím Win**
  Đang chơi game mà bấm phím Win để ra ngoài thì island hiện lên, nhưng đóng menu Start là island lại mất dù game đã thu nhỏ. Giờ island chỉ ẩn khi cửa sổ game thật sự đang hiện trên màn hình.

---

## Phiên bản 0.25.11

**11 tháng 12, 2026**

- **Sửa lỗi · Tải file hiện "Chưa xác nhận 638640"**
  Khi Chrome hay Edge đang tải file trên Windows tiếng Việt (hay ngôn ngữ khác ngoài tiếng Anh), island hiện tên file tạm "Chưa xác nhận …" thay vì "Đang tải…". Giờ island nhận ra tên tạm này ở mọi ngôn ngữ, và hiện đúng tên file khi tải xong.

---

## Phiên bản 0.25.10

**11 tháng 12, 2026**

- **Sửa lỗi · Lời bài hát tiếng Hàn, Nhật, Trung hiện ô vuông**
  Tên bài, ca sĩ và lời bài hát bằng tiếng Hàn, Nhật, Trung, Thái hay Ấn Độ trước đây hiện thành ô vuông. Giờ island dùng phông có sẵn trong Windows cho các chữ này.

---

## Phiên bản 0.25.9

**11 tháng 12, 2026**

- **Mới · Xem có gì mới ngay trên island**
  Bấm thông báo "Đã cập nhật mig" giờ mở danh sách thay đổi ngay trên island, cuộn xem được, không cần mở trình duyệt. Nếu bỏ qua vài bản, danh sách gồm hết các bản đó.
- **Cải thiện · Bấm "Đã chép xong" để mở thư mục**
  Chép hay di chuyển file trong File Explorer xong, island ghi thư mục đích ("Đã chép xong · vào Tài liệu"). Bấm vào là mở thư mục đó.
- **Cải thiện · Kính mờ không mất khi bảng mờ đi**
  Với nền Kính mờ, bảng Cài đặt mờ đi khi chuột ra ngoài vẫn giữ lớp nhoè, chỉ nhạt bớt, nhìn liền mạch hơn.

---

## Phiên bản 0.25.8

**11 tháng 12, 2026**

- **Mới · Báo đã cập nhật**
  Sau khi mig lên bản mới (tự cập nhật hay bạn bấm), lần mở đầu tiên island báo "Đã cập nhật mig · v…". Bấm vào là mở trang xem bản mới có gì.
- **Cải thiện · Chép, xoá file có thời gian còn lại**
  Khi File Explorer chép, di chuyển hay xoá file, island hiện thêm thời gian còn lại cạnh số phần trăm, ví dụ "57% · còn 1:45".

---

## Phiên bản 0.25.7

**11 tháng 12, 2026**

- **Sửa lỗi · Xoá file không còn bị báo là chép file**
  Xoá file trong File Explorer trước đây cũng hiện "Đang chép file" rồi "Đã chép xong". Giờ island đọc xem Explorer đang làm gì: xoá thì hiện thùng rác với "Đang xoá file" / "Đã xoá xong", di chuyển thì "Đang di chuyển file", chép thì vẫn là "Đang chép file".

---

## Phiên bản 0.25.6

**11 tháng 12, 2026**

- **Mới · Hướng dẫn ở trang Điện thoại**
  Cài đặt → Điện thoại giờ có thẻ **Cách dùng** gọn bên cạnh các công tắc: 5 bước ngắn từ bật điều khiển, quét mã QR, chung Wi-Fi và tường lửa, tới dùng qua internet khi ra ngoài.

---

## Phiên bản 0.25.5

**11 tháng 12, 2026**

- **Mới · Tự cập nhật**
  Có bản mig mới thì mig tự tải và cài lúc bạn không dùng máy (rời máy khoảng 3 phút), rồi tự mở lại. Nó không cài khi bạn đang chơi game toàn màn hình, đang gọi, đang quay màn hình, đang hẹn giờ hay đang mở bảng. Tắt được ở Cài đặt → Chung → **Tự cập nhật**.
- **Mới · Nút Cập nhật ngay**
  Có bản mới thì đầu trang Cài đặt → Chung hiện thẻ "Có bản mới" với nút **Cập nhật ngay**. Thông báo bản mới trên island giờ cũng bấm được: bấm là cập nhật luôn.
- **Cải thiện · Kiểm tra bản mới thường hơn**
  mig hỏi GitHub mỗi 6 giờ (trước là 12 giờ), và tự dọn file cài đã tải sau khi cập nhật xong.

---

## Phiên bản 0.25.4

**11 tháng 12, 2026**

- **Mới · Hiệu ứng ở trang Cài đặt → Widget**
  Trang Widget giờ chuyển động mượt như các trang khác: nút Trái / Phải có viên sáng trượt qua; bấm ghim một thẻ thì thẻ loé lên, viền màu sáng dần, huy hiệu T / P nảy ra và chip icon / số mọc ra; bấm con mắt thì mắt mở / nhắm dần và thẻ mờ đi hay sáng lại.
- **Cải thiện · Trang Widget hết giật**
  Các thẻ widget giờ đứng yên, chỉ thẻ bạn đang chỉ chuột vào mới chạy số liệu sống. Số trên các thẻ khác vẫn được cập nhật, khoảng 10 giây một lần. Nhờ vậy trang vẽ nhanh gấp 2–3 lần, ngang các trang khác.
- **Cải thiện · Mọi trang Cài đặt nhẹ hơn**
  Phần nằm ngoài khung nhìn (đã cuộn qua) không còn bị vẽ thừa.

---

## Phiên bản 0.25.3

**11 tháng 12, 2026**

- **Sửa lỗi · Bảng Cài đặt không còn biến mất khi đổi "Tự mở lại khi lỗi"**
  Bật hoặc tắt công tắc này (hoặc nhập cài đặt từ file) thì mig phải khởi động lại, và trước đây bảng Cài đặt biến mất luôn, trông như bị lỗi. Giờ mig mở lại xong thì bảng Cài đặt hiện lại đúng trang bạn đang xem.
- **Sửa lỗi · Ctrl + lăn chuột chắc chắn hơn**
  Phóng to, thu nhỏ bảng Cài đặt bằng Ctrl + lăn chuột giờ đọc phím Ctrl ngay từ cú lăn, nên không bị trượt.
- **Cải thiện · Rê chuột không mở island đè lên bảng Cài đặt**
  Với kiểu mở "Rê chuột", trong lúc bảng Cài đặt đang mở, rê qua island sẽ không mở island ra nữa.
- **Cải thiện · Bỏ kiểu nền Trong suốt**
  Nền bảng Cài đặt giờ chỉ còn Đặc và Kính mờ. Nếu bạn đang dùng Trong suốt, bảng tự về Đặc.

---

## Phiên bản 0.25.2

**10 tháng 12, 2026**

- **Cải thiện · Bảng liền với taskbar trong suốt**
  Bảng mở ra lại đứng trên taskbar như trước (không kéo xuống tận mép màn hình nữa). Đáy bảng và hai chân cong giờ chuyển dần sang đúng màu taskbar ngay bên dưới, nên chỗ giáp nhau không còn vạch.
- **Sửa lỗi · Sọc nhỏ ở đáy bảng**
  Ở chế độ Taskbar, dải chuyển màu dưới đáy bảng có những sọc dọc rất mảnh. Giờ đã mịn.

---

## Phiên bản 0.25.1

**10 tháng 12, 2026**

- **Sửa lỗi · Hết vạch dưới bảng khi taskbar trong suốt**
  Dùng taskbar trong suốt (TranslucentTB) với island ở chế độ Taskbar: bảng mở ra giờ kéo liền xuống tận mép màn hình, không còn một dải hình nền lộ ra giữa bảng và taskbar.

---

## Phiên bản 0.25.0

**10 tháng 12, 2026**

- **Mới · Nền bảng Cài đặt trong suốt**
  Vào **Chung → Nền bảng Cài đặt** chọn một trong ba kiểu, giống TranslucentTB:
  - **Đặc:** như trước.
  - **Kính mờ:** thấy màu phía sau nhưng làm mờ đi, chữ vẫn dễ đọc.
  - **Trong suốt:** thấy rõ những gì phía sau qua một lớp nền tối mỏng.
- **Cải thiện · Chỉ nền mờ đi, chữ vẫn rõ**
  Khi chuột ra khỏi bảng, giờ chỉ có nền mờ đi. Chữ, công tắc và các nút vẫn sắc nét như cũ.

---

## Phiên bản 0.24.5

**10 tháng 12, 2026**

- **Cải thiện · Cỡ bảng Cài đặt theo %**
  **Chung → Cỡ bảng Cài đặt** giờ là một con số từ 60 % đến 160 %: bấm − / + để đổi 10 %, bấm vào con số để gõ đúng % bạn muốn. Ctrl + lăn chuột trên bảng cũng đổi 10 % mỗi nấc. Cỡ đã chọn ở bản trước được giữ nguyên.

---

## Phiên bản 0.24.4

**10 tháng 12, 2026**

- **Mới · Chọn cỡ bảng Cài đặt**
  Bảng Cài đặt to quá? Vào **Chung → Cỡ bảng Cài đặt** chọn Nhỏ, Vừa hoặc Lớn. Hoặc giữ Ctrl rồi lăn chuột trên bảng để thu nhỏ, phóng to. Bảng đổi cỡ ngay và nhớ cho lần sau.

---

## Phiên bản 0.24.3

**10 tháng 12, 2026**

- **Mới · Bấm xuyên qua Cài đặt**
  Đưa chuột ra khỏi bảng Cài đặt: bảng mờ đi, còn thấy app phía sau, và bạn bấm, gõ trong app đó bình thường. Bảng vẫn nằm trên cùng, chỉnh đến đâu thấy đến đó. Đưa chuột vào lại là bảng rõ lên.
- **Cải thiện · Bảng không tự đóng nữa**
  Bấm sang app khác không còn làm bảng Cài đặt thu lại. Muốn đóng: bấm vào island, hoặc bấm vào bảng rồi nhấn Esc.

---

## Phiên bản 0.24.2

**10 tháng 12, 2026**

- **Cải thiện · Công tắc trượt**
  Bật/tắt một mục trong Cài đặt: nút tròn trượt sang, hơi kéo dài ra trên đường đi, nền xanh hiện dần thay vì đổi ngay.
- **Cải thiện · Lựa chọn trượt theo**
  Chọn ngôn ngữ, vị trí, thông báo, nhắc nghỉ mắt…: viên sáng trượt từ lựa chọn cũ sang lựa chọn mới, đổi cả bề rộng, chữ đổi màu theo.
- **Cải thiện · Chuyển trang mượt**
  Khung sáng ở thanh bên trái trượt tới trang bạn chọn, trang mới trượt vào và hiện dần. Kết quả tìm kiếm cũng hiện dần.
- **Cải thiện · Nút phồng khi bấm**
  Xuất, Nhập, Chọn ảnh, các nút − / +, mũi tên ‹ › và nút giờ báo thức phồng nhẹ một nhịp khi bấm.

Tất cả chạy cùng nhịp với island và tắt theo **Hiệu ứng hoạt hình** của Windows.

---

## Phiên bản 0.24.1

**10 tháng 12, 2026**

- **Mới · Bấm là thấy**
  Bấm một ô ở tab Điều khiển: ô lóe sáng và một vòng sáng tỏa ra từ viền, icon phồng lên một nhịp. Nút phát/dừng, bài trước/sau và các ô công cụ ở tab Chính cũng phồng nhẹ khi bấm.
- **Mới · Theo cài đặt hiệu ứng của Windows**
  Nếu bạn tắt **Hiệu ứng hoạt hình** trong Cài đặt Windows (Trợ năng → Hiệu ứng hình ảnh), island mở, đóng và đổi tab ngay lập tức, không nảy, không mờ dần. Bật lại là có hiệu ứng ngay, không cần khởi động lại mig.
- **Sửa lỗi · App ghim nảy đủ**
  Bấm app ghim sau một lúc không đụng tới island: icon giờ nảy đủ rồi bảng mới thu lại.

---

## Phiên bản 0.24.0

**10 tháng 12, 2026**

- **Cải thiện · Nội dung hiện ra khi island đang mở**
  Nội dung bảng nằm sẵn ở chỗ của nó và lộ ra dần khi island lớn lên, thay vì chờ island gần đủ to mới hiện. Mở bảng thấy nhanh và liền hơn.
- **Cải thiện · Đóng là một động tác liền**
  Khi island thu lại, nội dung bảng đứng yên và bị thu dần; giờ, mắt và nhạc của island thu gọn hiện ra ngay trong lúc đó.
- **Cải thiện · Cài đặt cùng nhịp với island**
  Bảng Cài đặt mở và đóng theo cùng đường cong với island: bật đi ngay, êm vào chỗ.
- **Mới · Ô nảy lần lượt**
  Mở bảng hoặc đổi tab: các ô công cụ ở tab Chính, các ô và thanh trượt ở tab Điều khiển, hàng app ghim lần lượt trồi lên và hiện dần, ô sau chậm hơn ô trước một chút.
- **Mới · Hàng app ghim kiểu Dock**
  Rê chuột trên hàng app ghim: icon gần chuột phóng to, icon bên cạnh to vừa. Bấm mở app: icon nảy lên hai nhịp rồi bảng mới thu lại.

---

## Phiên bản 0.23.3

**10 tháng 12, 2026**

- **Cải thiện · Island chuyển động như notch**
  Island mở, đóng và đổi kích thước theo đường cong mượt kiểu notch: bật đi ngay từ khung đầu tiên thay vì chậm rãi lấy đà, vượt nhẹ khoảng 2% rồi êm vào chỗ, xong trong khoảng nửa giây. Đổi ý giữa chừng (mở rồi đóng ngay) vẫn liền mạch.

---

## Phiên bản 0.23.2

**10 tháng 12, 2026**

- **Sửa lỗi · Đóng Cài đặt không còn giật**
  Bấm ra ngoài để đóng Cài đặt: island không còn mở ra rồi tự thu lại ngay (cú bấm đó trước đây bị island coi là bấm ra ngoài island).
- **Cải thiện · Một chuyển động liền**
  Bảng Cài đặt thu nhỏ và mờ dần vào island trong khi island mở lại đúng tab bạn đang xem, thay vì chờ bảng Cài đặt biến mất rồi island mới mở.
- **Sửa lỗi · Bấm vào island khi Cài đặt đang mở**
  Bấm vào island lúc bảng Cài đặt đang mở chỉ đóng Cài đặt và quay về tab cũ, không nhảy sang tab Chính. Bảng Cài đặt cũng luôn nằm trên island.

---

## Phiên bản 0.23.1

**10 tháng 12, 2026**

- **Cải thiện · Đóng Cài đặt là về lại island**
  Mở Cài đặt từ một tab của island (bánh răng) rồi bấm ra ngoài hoặc nhấn Esc: bảng Cài đặt thu lại và island mở lại đúng tab bạn đang xem trước đó, thay vì đóng hẳn.

---

## Phiên bản 0.23.0

**10 tháng 12, 2026**

- **Mới · Cài đặt mở ra từ island**
  Bấm bánh răng (hoặc Cài đặt ở menu khay) thì island phình ra thành bảng Cài đặt lớn, nền tối, bo góc tròn, ngay cạnh island: phía trên khi island nằm trên taskbar, phía dưới khi island ở mép trên màn hình. Không còn cửa sổ Windows riêng có thanh tiêu đề.
- **Mới · Đóng gọn**
  Nhấn **Esc** hoặc bấm ra ngoài là bảng thu lại vào island. Hộp thoại do mig mở (như Xuất / Nhập cài đặt) không làm bảng đóng.

---

## Phiên bản 0.22.1

**10 tháng 12, 2026**

- **Cải thiện · Cuộn Cài đặt mượt hẳn**
  Nền cửa sổ Cài đặt trước có các vầng sáng màu vẽ lại mỗi khung, tốn khoảng 20 ms, nên cuộn chỉ được ~25 khung/giây và thấy giật rõ ở trang Widget. Giờ nền là một màu tối phẳng, trang Widget vẽ trong ~5 ms và trang Chung trong ~2,3 ms.
- **Cải thiện · Bảng island nhẹ hơn**
  Bóng quanh bảng chỉ còn một lớp thay vì 3–5 lớp, viền sáng quanh thẻ widget đang ghim cũng gọn lại. Mọi tab giờ vẽ trong 1,6–3,3 ms, vừa trong một khung của màn 180 Hz (trước là 3–7 ms).

---

## Phiên bản 0.22.0

**10 tháng 12, 2026**

- **Mới · Kệ file thành kho cất file lâu dài**
  Kệ file không còn là chỗ để tạm nữa. File thả vào được island chép sang **Documents\mig**, nên file gốc có bị xoá hay chuyển chỗ thì bản trong kho vẫn còn. Tắt island hay tắt máy cũng không mất, và không còn giới hạn 8 file.
- **Mới · Chia theo loại**
  Hàng chip phía trên lọc theo Nhạc, Ghi âm, Tài liệu, Ảnh, Video, Khác, cùng hai mục **Chưa xem** và **Để lâu**. Danh sách dài thì lăn chuột để cuộn mượt.
- **Mới · Tự vào kho**
  Video quay màn hình, bản ghi âm và file nhận từ điện thoại tự hiện trong kho (vẫn nằm ở thư mục cũ, không chép thêm). Thanh dưới của kho có nút **Ghi âm** để ghi ngay.
- **Mới · Nhắc file**
  File chưa mở sau một ngày có chấm màu cạnh tên, và island nhắc "N file trong kho chưa xem". File một tháng không dùng hiện chữ cam "N ngày chưa dùng", island nhắc "N file để lâu không dùng". Bấm vào lời nhắc là mở kho đúng mục đó. Mỗi loại nhắc nhiều nhất một lần mỗi ngày; tắt ở Cài đặt → Chung → **Nhắc file trong Kệ file**.
- **Cải thiện · Mở và xoá**
  Bấm vào file là mở bằng app mặc định. Nút ✕ đưa file vào **Thùng rác** (lấy lại được); file chỉ đi qua kho (như file gửi sang điện thoại từ menu khay) thì chỉ bỏ khỏi kho, file gốc giữ nguyên. Mục Để lâu có nút **Xoá hết** để dọn một lần.

---

## Phiên bản 0.21.6

**10 tháng 12, 2026**

- **Mới · Ghim Âm lịch lên island**
  Thẻ Âm lịch giờ ghim được như các widget khác: bấm thẻ trong Cài đặt → Widget, hoặc bấm nút ghim trên thẻ ở tab Widget. Dạng số hiện ngày âm (ví dụ "🌙 2/11"), dạng biểu tượng chỉ hiện vầng trăng. Rê chuột vào để xem đủ: ngày âm, năm can chi và còn mấy ngày tới Rằm.

---

## Phiên bản 0.21.5

**10 tháng 12, 2026**

- **Sửa · Tìm cài đặt ra cả widget**
  Trước đây ô Tìm cài đặt không thấy các thẻ trên trang Widget (gõ "codex", "ping", "pin"… không ra gì). Giờ tìm được, bấm vào là trang tự cuộn xuống tới thẻ đó.

---

## Phiên bản 0.21.4

**10 tháng 12, 2026**

- **Mới · Tìm cài đặt**
  Cửa sổ Cài đặt có ô **Tìm cài đặt** ở góc trên bên phải (hoặc bấm **Ctrl+F**). Gõ vài chữ, có dấu hay không dấu đều được (ví dụ "mau mat"), là hiện các cài đặt khớp kèm trang chứa nó. Bấm một kết quả hoặc nhấn Enter là tới đúng trang, cuộn tới dòng đó, và dòng đó sáng lên một lúc. Esc để xoá.

---

## Phiên bản 0.21.3

**10 tháng 12, 2026**

Phóng ảnh và cuộn Clipboard giờ trượt mượt, viên thuốc lúc phát nhạc vẽ nhẹ hơn.

- **Cải thiện · Phóng ảnh mượt**
  Lăn chuột để phóng to, thu nhỏ ảnh trong tấm xem trước giờ trượt êm thay vì nhảy 1,25 lần mỗi nấc. Chỗ dưới con trỏ vẫn đứng yên suốt lúc phóng. Lăn liên tục thì các nấc nối nhau liền mạch, đang trượt mà kéo ảnh thì ảnh dừng ngay chỗ đang hiện.

- **Cải thiện · Cuộn Clipboard mượt**
  Danh sách Clipboard giờ trượt từng dòng thay vì nhảy cóc. Dòng đang trượt qua mép bị cắt gọn ở đó, không đè lên ô tìm kiếm.

- **Cải thiện · Viên thuốc lúc phát nhạc vẽ nhanh hơn ~10 %**
  Viền sáng của sóng nhạc vẽ một nét liền thay vì 36 đoạn nhỏ (phần sóng nhanh hơn ~30 %, và hết những chấm sáng li ti ở chỗ nối các đoạn). Ảnh bìa không còn bị chép lại mỗi khung hình.

---

## Phiên bản 0.21.2

**10 tháng 12, 2026**

Vẫn mượt như 0.21.1 nhưng nhẹ hơn: ít RAM hơn, bớt việc thừa mỗi khung hình.

- **Cải thiện · Ít RAM hơn**
  Font chữ giờ đọc thẳng từ file của Windows, dùng chung với mọi app khác, thay vì mỗi phần của mig (island, cửa sổ Cài đặt, thông báo lớn) tự chép một bản riêng. RAM riêng của mig giảm khoảng 2,3 MB. Khi có emoji trong thông báo hay lời bài hát còn giảm thêm khoảng 13 MB mỗi phần (font emoji của Windows nặng gần 13 MB).

- **Cải thiện · Bớt vẽ thừa**
  Khung hình nào giống hệt khung trước thì không gửi lại cho Windows nữa. Đôi mắt chỉ vẽ lại khi con ngươi dịch từ khoảng 1/16 điểm ảnh trở lên, thay vì cả những bước nhỏ hơn mức mắt người thấy được.

- **Cải thiện · Hiện thông báo lớn nhanh hơn**
  Mỗi lần hiện thông báo lớn ngang màn hình, mig không còn phải đọc lại font từ ổ đĩa.

---

## Phiên bản 0.21.1

**10 tháng 12, 2026**

Mọi chuyển động mượt hơn, nhất là trên màn hình tần số quét cao.

- **Cải thiện · Chuyển động khớp từng nhịp màn hình**
  Island mở ra, thu lại, đổi tab, hiện thông báo giờ đi đúng một bước cho mỗi lần màn hình làm mới. Trước đây máy thỉnh thoảng vẽ trễ hay sớm một chút, làm chuyển động hơi run nhẹ.

- **Cải thiện · Không còn giật ở khung đầu**
  Mỗi animation bắt đầu êm từ chỗ đứng yên. Trước đây khung hình đầu tiên có thể nhảy một đoạn, nhất là khi island vừa nghỉ.

- **Cải thiện · Sóng nhạc, viền chất lỏng và đôi mắt chạy theo tần số quét của máy**
  Trước đây chạy 30 hình mỗi giây. Giờ mig tự hỏi Windows màn hình đang chạy bao nhiêu Hz và vẽ đúng bấy nhiêu: màn 60 Hz là 60 hình mỗi giây, màn 144 Hz là 144, màn 180 Hz là 180. Lời bài hát cuộn và lớp sáng khi rê chuột trong cửa sổ Cài đặt cũng vậy. Đổi tần số quét trong Windows thì mig tự theo trong vòng 2 giây. Lúc chạy pin hoặc bật Battery saver vẫn tiết kiệm như cũ.

- **Cải thiện · Cuộn mượt**
  Lăn chuột trong cửa sổ Cài đặt và trong tấm xem trước file giờ trượt êm tới chỗ mới thay vì nhảy cóc.

---

## Phiên bản 0.21.0

**10 tháng 12, 2026**

Gương thành webcam: dùng nền mờ hay ảnh nền của mig ngay trong Meet, Zoom, Discord.

- **Mới · Camera ảo "mig Camera"**
  Trên trang Gương có công tắc **Camera ảo**. Bật lên là Windows có thêm một webcam tên "mig Camera": chọn nó trong Meet, Zoom, Discord, Teams hay app Camera, người bên kia thấy đúng hình trong Gương, với nền đang chọn (Gốc, Mờ hoặc Ảnh) và không bị lật ngược như gương. Hình 1280×720, 30 hình mỗi giây.
  Lần đầu bật, Windows hỏi quyền admin một lần để cài camera cho cả máy; tắt công tắc thì Windows hỏi lại để gỡ camera đi. Cần Windows 11, trên Windows 10 không có công tắc này.
  Khi có app đang dùng "mig Camera", mig tự mở camera thật kể cả lúc bạn không mở trang Gương, và tắt camera vài giây sau khi cuộc gọi kết thúc. Lúc mig không chạy, app chỉ thấy một khung tối có hình island.

- **Cải thiện · Gỡ mig gỡ luôn camera ảo**
  Gỡ cài đặt mig thì "mig Camera" cũng được gỡ khỏi máy (Windows hỏi quyền admin).

---

## Phiên bản 0.20.4

**10 tháng 12, 2026**

Mọi tab cùng một cỡ: rộng như trang Chính, hoặc gọn như tab Điều khiển.

- **Mới · Cỡ bảng: Gọn hay Rộng**
  Trước đây chỉ trang Chính mở rộng, các tab khác vẫn nhỏ nên bảng co giãn mỗi khi đổi tab. Giờ Cài đặt → Giao diện có dòng **Cỡ bảng**: **Rộng** cho mọi tab to bằng trang Chính, **Gọn** cho mọi tab nhỏ như tab Điều khiển. Đổi tab không còn bị giật kích thước. Công tắc "Bảng rộng" ở trang Nhạc là cùng một lựa chọn.

---

## Phiên bản 0.20.3

**10 tháng 12, 2026**

Đếm ngược tắt máy ngay trên island, lăn chuột để chỉnh số, Gương AI nhẹ máy hơn.

- **Mới · Đếm ngược tắt máy trên island**
  Khi đã hẹn giờ tắt máy, island thu gọn hiện số phút giây còn lại bằng chữ đỏ, thay cho đồng hồ. Còn 1 phút thì island hiện "Tắt máy sau 60s · Bấm để huỷ" và đếm từng giây: bấm vào là huỷ, không lỡ tắt máy khi đang làm dở.

- **Mới · Lăn chuột trên ô số**
  Rê chuột lên một con số (giờ báo thức, âm lượng, độ sáng, số phút hẹn giờ, kích thước, cốc nước…) rồi lăn chuột để tăng giảm. Dòng có nút − + thì mỗi nấc lăn bằng một lần bấm nút; phần trăm đi 5% một nấc, giờ báo thức 5 phút, vị trí bài hát 5 giây.

- **Cải thiện · Gương AI nhẹ máy hơn**
  Bước nắn viền theo ảnh giờ tính ở nửa kích thước rồi phóng lên (nhẹ hơn khoảng một nửa, viền vẫn như cũ). Lúc bạn ngồi yên, mô hình AI chỉ chạy cách một khung hình; vừa cử động là chạy lại mỗi khung.

- **Cải thiện · Thêm gợi ý**
  Gợi ý tính năng có thêm Gương làm mờ nền, Điều khiển bằng điện thoại và Hẹn giờ tắt máy, mỗi cái chỉ khi bạn chưa từng dùng.

---

## Phiên bản 0.20.2

**10 tháng 12, 2026**

Island gợi ý tính năng bạn chưa bật, và số trong các ô gõ số không còn bị cắt.

- **Mới · Gợi ý tính năng**
  Thỉnh thoảng island gợi ý một tính năng bạn chưa bật: Nhắc nghỉ mắt, Widget, Báo thức, Mở cùng Windows, Tự mở lại khi lỗi. Bấm vào gợi ý là mở đúng trang Cài đặt để bật. Mỗi ngày nhiều nhất một gợi ý, mỗi gợi ý chỉ hiện một lần, không hiện trong 15 phút đầu sau khi mở mig, lúc bạn đang mở bảng hay đang rời máy. Không muốn thì tắt **Gợi ý tính năng** trong Cài đặt → Chung.

- **Sửa lỗi · Số bị cắt thành "23:..."**
  Giờ báo thức ở trang Nhắc việc và các ô số khác (âm lượng, độ sáng…) bị cắt mất đuôi vì ô hẹp hơn chữ vài điểm ảnh. Giờ ô luôn đủ rộng, kể cả lúc đang gõ.

---

## Phiên bản 0.20.1

**10 tháng 12, 2026**

Viền người trong Gương sắc nét hơn.

- **Cải thiện · Viền AI chi tiết hơn**
  Mô hình AI nhìn khung hình ở cỡ nhỏ nên viền trước đây hơi nhoè. Giờ mig dùng chính khung hình đủ cỡ để nắn viền theo đúng mép thật của tóc, vai và tay, rồi thu gọn dải chuyển tiếp, nên người hiện rõ, nền mờ sát tới mép thay vì một quầng mờ quanh người.

---

## Phiên bản 0.20.0

**10 tháng 12, 2026**

Gương tách người bằng AI, hẹn giờ tắt máy, và cửa sổ Cài đặt không còn bị taskbar che.

- **Mới · Gương tách người bằng AI**
  Nền **Mờ** và **Ảnh** của Gương giờ dùng một mô hình AI nhỏ (MediaPipe Selfie Segmentation của Google, loại Google Meet dùng để làm mờ nền) để biết từng điểm ảnh có phải là bạn không. Tóc, tay, vai và cả đồ bạn cầm đều được giữ lại, không còn phải đoán theo khuôn mặt. Mô hình nằm sẵn trong mig (462 KB), chạy bằng Windows ML có sẵn trong Windows, mọi thứ ở trên máy bạn. Máy nào không chạy được mô hình thì Gương tự quay về cách cũ.

- **Mới · Hẹn giờ tắt máy**
  Trong Cài đặt, thẻ Hẹn giờ có thêm dòng **Tắt máy sau**: bấm − + để chọn 15, 30, 45 phút… hoặc bấm vào số để gõ số phút bất kỳ. Windows sẽ báo trước khi tắt. Đưa về **Tắt** (hoặc gõ 0) để huỷ.

- **Sửa lỗi · Cửa sổ Cài đặt bị taskbar che**
  Trên màn hình nhỏ hoặc phóng to chữ nhiều, phần dưới cửa sổ Cài đặt chui xuống dưới taskbar nên không đọc được, ví dụ giờ báo thức. Giờ cửa sổ tự thu nhỏ cho vừa phần màn hình phía trên taskbar.

---

## Phiên bản 0.19.8

**9 tháng 12, 2026**

Gõ giờ báo thức thay vì bấm − + từng nấc.

- **Mới · Gõ giờ báo thức**
  Ở trang Nhắc việc, bấm vào giờ báo thức rồi gõ, ví dụ **7:30**, **0730**, **730** hoặc chỉ **6** cho 6 giờ đúng, nhấn **Enter** là xong. Gõ giờ xong báo thức tự bật. Giờ không hợp lệ (như 25:00) thì mig báo và giữ giờ cũ.

---

## Phiên bản 0.19.7

**9 tháng 12, 2026**

Mọi thứ chỉnh bằng số giờ gõ số trực tiếp được.

- **Mới · Gõ số**
  Bấm vào con số cạnh thanh trượt hoặc giữa hai nút − + rồi gõ số mới, nhấn **Enter** (hoặc bấm ra chỗ khác) là xong, **Esc** để bỏ. Dùng được cho: âm lượng, độ sáng, âm lượng mic và tiếng máy khi ghi màn hình, độ mờ của Gương, kích thước island, thời lượng hẹn giờ và giờ nghỉ, số cốc nước mỗi ngày. Ở thẻ nhạc, bấm vào thời gian đang phát và gõ kiểu **1:30** để nhảy tới đúng chỗ đó.

- **Cải thiện · Hẹn giờ và nước uống không bị giới hạn theo danh sách**
  **Hẹn giờ**, **Nghỉ sau đó** và **Uống nước mỗi ngày** giờ là hàng − số +: hai nút nhảy qua các mốc quen thuộc, còn gõ thì đặt được bất kỳ số nào (hẹn giờ tới 600 phút, nước tới 40 cốc).

---

## Phiên bản 0.19.6

**9 tháng 12, 2026**

Lăn chuột không còn bị kẹt ở trang Clipboard.

- **Sửa lỗi · Kẹt ở trang Clipboard**
  Ở trang Clipboard, con lăn chỉ cuộn danh sách nên không lăn sang trang khác được. Giờ cuộn tới đầu hoặc cuối danh sách rồi, lăn tiếp (sau một nhịp ngắn) là sang trang như các trang khác. Cuộn nhanh xuống cuối sẽ dừng ở cuối danh sách chứ không nhảy trang luôn.

- **Sửa lỗi · Chuyển file qua chuột phải khi chạy bằng quyền admin**
  Khi mig chạy bằng quyền admin, Windows chặn lệnh **Chuyển đổi** từ menu chuột phải trong Explorer gửi file sang mig. Giờ mig cho phép riêng lệnh đó đi qua. Thêm lệnh `mig.exe --quit` để thoát mig từ bên ngoài (kể cả khi đang chạy quyền admin), giúp cài bản mới mà không phải tự tay thoát.

---

## Phiên bản 0.19.5

**9 tháng 12, 2026**

Nền gương bám theo bạn khi cử động: quay đầu, nghiêng người hay giơ tay đều không bị nền nuốt mất.

- **Cải thiện · Bắt chuyển động**
  mig để ý chỗ nào trong khung đang chuyển động: tay giơ lên cạnh đầu, tóc vung, vai xoay, nếu ở gần bạn thì được tính là bạn chứ không bị làm mờ. Người đi lại phía sau xa bạn vẫn là nền.

- **Cải thiện · Theo kịp khi di chuyển nhanh**
  Khi bạn di chuyển, vùng người nhảy thẳng tới chỗ mới thay vì trôi theo sau; chỉ khi bạn ngồi yên viền mới được làm mượt để khỏi rung. Lúc chuyển động nhanh làm mặt bị nhoè và mất nhận diện trong giây lát, vùng người vẫn trượt tiếp theo hướng bạn đang đi. Viền ở chỗ đang chuyển động không còn để lại vệt mờ phía sau.

- **Cải thiện · Ổn định hơn**
  mig nhớ màu của bạn và màu căn phòng qua nhiều khung, nên một khung tối hay nhoè không làm viền chập chờn. Camera luôn đưa khung mới nhất thay vì khung đang xếp hàng, nên hình trong gương ít trễ hơn.

---

## Phiên bản 0.19.4

**9 tháng 12, 2026**

Nền gương mờ đục, chỉnh được độ mờ, bắt người sát hơn và theo kịp khi bạn cử động.

- **Cải thiện · Mờ đục, chỉnh được**
  Chế độ **Mờ** giờ như kính mờ: nhoè hơn, hơi trắng sữa và nhạt màu, nên phía sau bạn gọn gàng hẳn. Thanh **Độ mờ** ngay dưới ba nút chỉnh từ mờ nhẹ tới kính đục dày; mig nhớ mức bạn chọn.

- **Cải thiện · Bắt người tốt hơn**
  Viền không còn là một hình đoán cố định quanh khuôn mặt: mig học màu của bạn (phần chắc chắn là người) và màu căn phòng (phần chắc chắn là nền), rồi theo đó cắt dọc tóc và vai thật. Viền được làm mềm và nối êm giữa các khung nên không nhấp nháy. Áo hoặc tóc cùng màu với tường thì vẫn có thể lẫn một chút.

- **Sửa lỗi · Mờ chạy chậm**
  Khuôn mặt được tìm ở mọi khung thay vì cách 3 khung và bám sát hơn, nên vùng người không còn trễ theo sau khi bạn cử động; khung camera được trả lại trước khi xử lý nền.

---

## Phiên bản 0.19.3

**9 tháng 12, 2026**

Gương camera làm mờ hoặc thay hậu cảnh, chỉ giữ lại bạn.

- **Mới · Nền cho Gương camera**
  Góc trên trang Gương có ba nút **Gốc / Mờ / Ảnh**. **Mờ** làm nhoè mọi thứ phía sau bạn, **Ảnh** đặt một ảnh bạn chọn ra sau lưng (nút **Đổi ảnh** để chọn ảnh khác). mig tìm khuôn mặt bằng bộ nhận diện có sẵn của Windows rồi đoán phần đầu, tóc, cổ và vai quanh đó, viền làm mềm để không lộ đường cắt; vì là đoán theo khuôn mặt nên tay giơ cao hoặc tóc dài xoã rộng có thể bị lẫn vào nền. Không thấy mặt trong khung thì hình giữ nguyên. Tất cả chạy trên máy bạn, không lưu, không gửi đi.

---

## Phiên bản 0.19.2

**9 tháng 12, 2026**

mig chạy được bằng quyền admin.

- **Mới · Chạy bằng quyền admin**
  Cài đặt → Chung có công tắc **Chạy bằng quyền admin**. Bật lên thì Windows hỏi một lần, mig mở lại với quyền admin, nên phím tắt và island dùng được cả trên các app chạy bằng quyền admin (Task Manager, một số game và launcher). Từ đó về sau mig tự chạy admin mà không hỏi lại, kể cả khi mở cùng Windows (mig dùng một tác vụ trong Task Scheduler tên "mig (admin)"). Tắt công tắc thì tác vụ bị xoá và mig mở lại như app thường. Lưu ý: khi chạy admin, Windows không cho kéo thả file từ File Explorer vào island.

- **Cải thiện · Mở lại mig không bị lỡ**
  Khi mig khởi động lại (đổi cài đặt, cập nhật, bật tắt quyền admin), bản mới chờ bản cũ đóng xong thay vì tự thoát vì tưởng đã có mig đang chạy.

---

## Phiên bản 0.19.1

- **Cải thiện · Island bật lên và tắt xuống mượt hơn:** khi mig mở hoặc hiện lại sau lúc ẩn từ khay, island mờ dần hiện ra và trượt nhẹ vào chỗ (từ taskbar lên, hoặc từ mép trên xuống) thay vì bật cái rụp. Khi ẩn từ khay, khi Thoát, khi mig tự khởi động lại hay cập nhật, nó mờ và trượt ra trong khoảng 0,2 giây rồi mới đóng. Giữ Ctrl để nhìn xuyên island cũng mờ dần thay vì nhảy. Chỉ dời và làm mờ hình đã vẽ, không vẽ lại, nên gần như không tốn thêm. Game toàn màn hình và lúc chụp màn hình vẫn giấu island ngay lập tức.

---

## Phiên bản 0.19.0

- **Mới · Chuyển đổi tệp:** ngoài PNG, JPG, WEBP, ảnh còn chuyển được sang **PDF** (nhiều ảnh gộp thành một file, mỗi ảnh một trang) và **TXT** (đọc chữ trong ảnh ra file .txt). Video và nhạc (MP4, MOV, MKV, AVI, WMV, MP3, WAV, FLAC…) chuyển sang **MP4** (1080p / 720p / 480p, giữ khung hình gốc, không phóng to), **MP3** hoặc **M4A** (chỉ lấy tiếng), bằng bộ chuyển mã có sẵn của Windows. Mở từ ô Chuyển đổi ở trang Lối tắt, nút Đổi trên kệ file, hoặc thả file vào island. File mới nằm cạnh file gốc.
- **Mới · Gương camera** (trang mới cạnh Điều khiển và Lối tắt): hình camera lật như soi gương để chỉnh tóc, xem ánh sáng trước khi gọi video. Camera chỉ bật khi đang xem trang này và tắt sau khoảng 1,5 giây khi rời trang; không lưu, không gửi đi. Không có camera hoặc Windows chặn thì có nút mở quyền camera.
- **Mới · Gửi file sang điện thoại từ khay:** chuột phải icon mig ở khay → "Gửi file sang điện thoại…", chọn một hay nhiều file. Điện thoại đang mở mig thì file được gửi ngay; chưa có thì file chờ trên kệ và island mở trang Điện thoại để kết nối.
- **Mới · Bấm ảnh bìa để phóng to nhạc:** ở trang Chính kiểu rộng, bấm ảnh bìa hoặc tên bài để về giao diện nhạc rộng có lời bài hát như trước. Các công cụ và app ghim thu vào nút nhỏ ở góc trên bên phải (bấm nút đó hoặc bấm lại ảnh bìa để mở lại).
- **Mới · Trang Mặt trời** (cạnh Chính và Thời tiết): đường đi của mặt trời hôm nay là một vòng cung trên đường chân trời, mặt trời nằm đúng chỗ của nó lúc này (ban đêm thì hiện mặt trăng). Ở trên là mốc tiếp theo (Mọc, Giữa trưa, Giờ vàng, Lặn) với giờ và đồng hồ đếm ngược, cạnh đó là độ dài ban ngày; ở dưới là bốn mốc của ngày, mốc sắp tới được tô sáng. Giờ mọc và lặn lấy cùng lúc với thời tiết.
- **Mới · Nút ‹ › và hàng chấm trang:** hai bên bảng có nút ‹ › để sang trang trước / sau, dưới đáy có một chấm cho mỗi trang (trang đang xem là vạch dài hơn). Đi qua mọi trang của các tab đang hiện, giống lăn chuột.
- **Mới · Trang Chính kiểu rộng** (bảng rộng 500 px khi mở trang Chính): bên trái chọn hiện **Nhạc** (ảnh bìa, tên bài, dòng lời đang hát, nút phát), **Vừa copy** (4 mục mới nhất, bấm để copy lại) hoặc **Âm lượng** (âm lượng và độ sáng). Bên phải 8 ô công cụ: Chụp vùng, Cả màn hình, Chữ từ màn hình, Mã QR (của đoạn chữ vừa copy), Lấy màu (bấm một điểm trên màn hình, mã màu được copy), Chữ trơn (bỏ định dạng chữ trong clipboard), Quay màn hình, Hỏi nhanh. Dưới cùng là hàng **app ghim**: bấm để mở, "+" để ghim thêm (tối đa 8), rê chuột lên app để thấy tên và nút × bỏ ghim. Muốn kiểu cũ: Cài đặt → Nhạc → tắt "Trang Chính kiểu rộng".
- **Cải thiện · Tab Điều khiển kiểu trung tâm điều khiển điện thoại:** âm lượng và độ sáng là hai thanh dọc to bên trái (kéo lên xuống, bấm icon loa để tắt tiếng), các nút thành ô bên phải có tên và trạng thái. Thêm ô **Wi-Fi** và **Bluetooth** bấm để bật / tắt, và hàng **Chế độ nguồn** ở đáy: Tiết kiệm, Cân bằng, Hiệu năng (đổi chế độ nguồn của Windows).
- **Mới · Trang Lối tắt** (cạnh Điều khiển): ba nút to Chụp, Cắt vùng (Snipping Tool), Quay; lưới ô mở nhanh Ghi chú, Ảnh, Lịch, Thư mục, Paint, Máy tính, Cài đặt Windows và **Chuyển ảnh**: đổi ảnh vừa copy (không cần file), chưa copy ảnh nào thì mở hộp chọn file.
- **Mới · Lăn chuột đổi trang:** khi island đang mở (cả chế độ taskbar), lăn chuột để chuyển qua từng trang của mọi tab đang hiện.
- **Mới · Widget trang 3 "AI & mạng":** số token Claude Code trong phiên 5 giờ hiện tại, giờ đặt lại, hôm nay và biểu đồ 7 ngày; giới hạn 5 giờ và tuần của Codex (khi có cài Codex); ping tới 1.1.1.1 kèm biểu đồ nhỏ; âm lịch hôm nay, năm can chi, còn mấy ngày tới Rằm và Mùng 1. Claude Code, Codex và ping ghim ra island được. Số liệu đọc từ file của các app trên máy, không gửi đi đâu và không cần đăng nhập.
- **Cải thiện · nhẹ hơn:** khi nhạc phát mà island đóng, island không còn vẽ lại theo tần số màn hình (khoảng 150 lần/giây trên màn 144 Hz) chỉ để cho đôi mắt đang bị ẩn: giờ chỉ khoảng 30–60 lần/giây, CPU giảm khoảng một nửa. Đôi mắt chạy 30 fps, chữ lời bài hát cuộn tối đa 60 fps.
- **Cải thiện:** phân tích nhạc cho sóng nhạc nhẹ hơn (tính sẵn bảng, 30 lần/giây thay vì 60); hiệu ứng phát sáng theo nhạc vẽ nhanh hơn nhiều.
- **Cải thiện:** mỗi trang Widget chỉ đo thứ nó hiện: trang 2 và 3 không còn đo CPU, RAM, GPU.
- **Mới · Tuỳ chỉnh widget** (nút bánh răng ở tab Widget): ẩn trang không dùng, ẩn từng tiện ích ở trang 2 (các ô còn lại tự xếp lại), đặt số cốc nước mỗi ngày (4–15).
- **Mới · Ping:** chọn ping tới modem / router (xem Wi-Fi hay dây mạng có vấn đề), 1.1.1.1, 8.8.8.8 hoặc tự nhập địa chỉ (vd. máy chủ game). Bật "Báo khi ping cao" (≥ 100, 150 hoặc 200 ms) thì island báo khi ping cao hoặc mất mạng khoảng 6 giây liền, báo một lần cho tới khi ping ổn lại. Không có Codex trên máy thì thẻ Ping chiếm cả hàng.
- **Mới · Cửa sổ Cài đặt riêng**: cài đặt không còn nằm trong island mà mở thành một cửa sổ Windows bình thường (bánh răng trên thanh tab, chuột phải icon khay → Cài đặt). Thanh bên trái 8 mục: Chung, Giao diện, Mắt, Nhạc, Nút & phím tắt, Quay màn hình, Widget, Điện thoại. Chữ và nút to hơn, cuộn bằng con lăn, Esc để đóng; có ở taskbar và Alt+Tab. Mọi lựa chọn là nút bấm hiện sẵn (danh sách dài thì có nút ‹ › để chuyển), không còn danh sách thả xuống. Có trang **Báo thức** riêng: bật / tắt, giờ, tên, nhắc nghỉ mắt.
- **Mới · Chọn widget bằng thẻ xem trước** (Cài đặt → Widget): mỗi widget là một thẻ có hình thu nhỏ với số liệu thật. Chọn **Trái** hoặc **Phải** rồi bấm thẻ để ghim lên island thu gọn bên đó (chữ T / P ở góc thẻ), bấm lại để bỏ ghim; chip "123" đổi giữa hiện số và hiện biểu tượng; con mắt bật / tắt thẻ đó trong tab Widget (các thẻ còn lại tự dồn chỗ). Cũng ở đây: bật / tắt tab Widget, giờ thế giới, số cốc nước, ping.
- **Mới · 3 widget**: Tuần này (số tuần, 7 ngày với hôm nay được tô, số việc còn lại ở Nhắc việc), Mặt trăng (pha trăng, % sáng, còn mấy ngày tới trăng tròn), Pin (% và đang sạc). Nằm ở trang mới **Hôm nay** của tab Widget và ghim được lên island.
- **Mới · Ghi âm** (tab Điều khiển, nút mới cuối hàng): bấm để ghi âm, island hiện chấm mic đỏ, cột sóng theo giọng và thời gian; bấm vào island hoặc bấm lại nút để dừng (tối đa 15 phút). File .m4a lưu ở Nhạcmig, tự copy vào clipboard: mở Zalo, Messenger, Discord… dán là gửi được; file cũng nằm trên kệ để gửi sang điện thoại.
- **Sửa lỗi · điều khiển bằng điện thoại khi máy tính mạng yếu:** máy tính mạng yếu hay mạng lạ (hotspot điện thoại, mạng 10.x) không còn báo "Không có mạng" khi bật: mig dò địa chỉ theo nhiều cách, không thấy Wi-Fi vẫn bật được để dùng "Qua internet"; app tự thử lại mãi (trước đây bỏ sau 1 phút); đường relay chết được phát hiện sau khoảng 25 giây thay vì 60 và nối lại nhanh hơn (chờ tối đa 10 giây thay vì 30); app điện thoại chờ relay lâu hơn và thử lại 4 lần trước khi báo không kết nối được (cần cài lại app điện thoại bản mới).
- **Sửa lỗi:** island dạng thanh tác vụ có ảnh nền tự chọn không còn nháy khi bảng thu xuống thanh tác vụ.
- **Cải thiện · bộ cài nhẹ hơn nhiều:** bỏ phần dữ liệu gỡ lỗi trong Tesseract (dùng cho Copy chữ), 101 MB → 3 MB; Copy chữ vẫn đọc tiếng Việt như cũ.

## Phiên bản 0.18.0

- **Mới · Spotify, YouTube Music:** thẻ nhạc hiện đang phát từ đâu (Spotify, YouTube Music, bản app hay trên web trong Chrome, Edge…), kèm chấm màu. Mở nhiều trình phát cùng lúc thì bấm nhãn ⇄ để chuyển sang trình phát khác, mọi nút điều khiển đi theo trình phát đó. Có nút trộn bài và lặp lại khi trình phát cho phép. Trang điện thoại cũng hiện nhãn này và bấm để chuyển được.
- **Cải thiện:** "Chỉ app nghe nhạc" (Cài đặt → Nhạc) nhận cả Spotify và YouTube Music mở trên trình duyệt (tab video thường vẫn bị bỏ qua).
- **Sửa lỗi:** sóng nhạc trên island dạng thanh tác vụ không còn dải đen: phần sóng trong suốt, hoà màu với thanh tác vụ bên dưới, chỉ còn đường viền màu bìa album.
- **Mới · Widget trang 2** (nút < >): bấm giờ, uống nước (8 cốc/ngày), ổ đĩa còn trống, nguồn điện và thời gian đã bật máy, tiến độ ngày/năm, địa chỉ IP (bấm để copy). Bấm giờ và uống nước ghim ra island được.
- **Mới:** rê chuột lên mục đã ghim ở island thu gọn thì hiện tên và số liệu đầy đủ (ví dụ "RAM · 44% · 15.1/34 GB", "Tai nghe · 30%").
- **Cải thiện:** số liệu ghim chỉ cập nhật tối đa 2 lần mỗi giây, tiết kiệm CPU và bộ nhớ.
- **Mới · Tab Widget:** tải CPU (biểu đồ cột), RAM, GPU, tốc độ mạng; đếm ngược tới ngày bạn đặt; giờ ở 3 thành phố tự chọn; ghi chú nhanh; pin tai nghe, chuột Bluetooth. Mỗi mục có nút ghim để hiện ra ngoài island thu gọn dạng biểu tượng hoặc số, kiểu icon ở góc thanh tác vụ (🎧 30%, 🖱 93%). Số liệu máy chỉ đo khi đang xem hoặc đang ghim.
- **Cải thiện:** menu chọn trong Cài đặt kiểu Windows 11: giá trị nằm trong nút có mũi tên, danh sách có bóng đổ, mục đang chọn được tô nền.
- **Sửa lỗi:** nút phát, bài trước, bài sau trên trang điện thoại điều khiển thẳng trình phát nhạc của Windows (trước đây gửi phím đa phương tiện, một số máy không nhận).
- **Mới:** quay màn hình xong, island hiện khay video: ảnh thu nhỏ của video, bấm để xem, nút mở thư mục, hoặc kéo thẳng video ra để gửi vào chat hay app khác. Video cũng được đưa vào Kệ file. Khay đợi khi đang rê chuột lên.
- **Mới:** nút Pomodoro đổi tên thành **Hẹn giờ** và chỉnh được thời gian: chọn từ 1 đến 90 phút, nghỉ sau đó 5 đến 20 phút hoặc không nghỉ (Cài đặt → Quay → Hẹn giờ).
- **Sửa lỗi:** nút thư mục (khay video, tải xong) mở đúng thư mục và chọn sẵn file, kể cả khi tên file có dấu cách.
- **Cải thiện:** trang Cài đặt → Quay gọn hơn: tiếng máy và mic mỗi cái một dòng, có thanh âm lượng ngay cạnh công tắc.

## Phiên bản 0.17.1

- **Mới:** khi báo thức reo, một dải chữ chạy ngang cả màn hình (giờ và tên báo thức) cùng tiếng chuông, hiện cả trên game và video toàn màn hình. Chữ chạy mượt theo tần số màn hình mà tốn rất ít CPU. Bấm vào dải chữ để tắt.
- **Sửa lỗi:** thẻ báo thức trên island không còn hai biểu tượng đồng hồ chồng lên nhau khi rung.

## Phiên bản 0.17.0

- **Mới:** điện thoại xem được video và ảnh trong Kệ file ngay trên trang, tua được (kể cả qua internet).
- **Mới:** trang điện thoại hiện độ trễ (ping) tới máy tính, đổi màu khi mạng chậm.
- **Cải thiện:** làm lại giao diện bảng mở rộng: tab con dạng nút gọn, chữ to và rõ hơn, màn hình trống có biểu tượng và hướng dẫn, thời tiết có thẻ riêng, lịch đánh dấu hôm nay rõ hơn, tab Điện thoại xếp lại với mã QR lớn và các công tắc trong thẻ, các tab ngoài Nhạc không còn viền sóng tím.
- **Cải thiện:** sóng nhạc giờ liền với đảo, cùng màu nền, uốn mượt; chỉ còn một nét viền mảnh theo màu bìa album, chạy vòng qua cả hai góc bo (trên mép màn hình lẫn trên thanh tác vụ). Bỏ lớp ánh tím bên trong.
- **Cải thiện:** tab Điều khiển xếp lại như trung tâm điều khiển của điện thoại: âm lượng và độ sáng là hai thanh trượt lớn kéo trực tiếp, nút Mic và Tối nằm cạnh, các nút còn lại thành một hàng đều.
- **Mới:** khi có lời bài hát, island chỉ hiện lời (không còn giờ, nhiệt độ, mắt). Muốn hiện lại thì chọn ở Cài đặt → Nhạc → Hiện cạnh lời hát. Trang Cài đặt → Nhạc được sắp lại theo nhóm.
- **Mới:** kéo island xa khỏi mép để chuyển chỗ, không cần ấn giữ: kéo xuống thì về thanh tác vụ, kéo lên thì về mép trên. Thả tay mới quyết định, island hiện gợi ý "Thả để…" kèm thanh tiến độ; kéo chưa đủ xa thì chỉ mở bảng.
- **Mới:** lời bài hát chạy kiểu karaoke: phần đã hát sáng lên dần theo nhạc, phần chưa hát mờ hơn (trên island, bảng Nhạc và cột lời). Lời có sẵn chỉ có giờ bắt đầu từng dòng nên tốc độ được ước theo số chữ.
- **Mới:** thông báo hiện kèm icon của app gửi (Discord, Zalo, Mail…) thay cho chữ cái đầu; app nào Windows không có icon thì vẫn dùng chữ cái như cũ.
- **Mới:** kích thước tuỳ chỉnh từ 80 % tới 150 %, mỗi bước 5 %.
- **Mới:** chọn được màu nhấn (9 màu) và tông nền (đen, than chì, xanh đêm, tím mận, xanh rừng) đè lên chủ đề.
- **Cải thiện:** hiệu ứng nhạc mới thay cho đèn chạy, nhịp thở, nhịp tim, đèn neon: Ánh nền, Cực quang, Cột EQ, Lấp lánh. Không còn hiệu ứng chạy quanh viền.
- **Cải thiện:** nền island vẽ lại kiểu dải màu mềm hiện đại (Hoàng hôn, Đại dương, Ngọc lục bảo, Tinh vân, Cực quang), và sóng nhạc giờ phủ cùng nền nên liền một khối.
- **Cải thiện:** Cài đặt gọn hơn, ít chữ hơn: tách thành Chung, Giao diện, Mắt, Nhạc, Nút, Quay; tên các mục ngắn lại.
- **Cải thiện:** báo thức dễ để ý hơn: thẻ lớn với đồng hồ rung và nhấp nháy, giờ chữ to, nút Báo lại 5 phút và Tắt, chuông báo thức to hơn thay cho tiếng ting nhẹ và chữ chạy.
- **Mới:** bấm vào thông báo để mở app gửi; nút chuông trên thẻ thông báo tắt riêng app đó (bật lại ở Cài đặt → Chung → Thông báo). Có chế độ **Ẩn nội dung** chỉ hiện tên app. Nhiều tin liền nhau từ cùng một người gộp thành một thẻ có số đếm.
- **Mới:** chỉnh lời bài hát sớm hoặc trễ từng nửa giây ngay trong bảng nhạc rộng (nút − Khớp lời +), nhớ riêng cho từng bài. Lời có giờ từng chữ (LRC mở rộng) thì karaoke chạy đúng theo từng chữ.
- **Mới:** island hiện tiến độ tải file của trình duyệt (tên file, dung lượng, tốc độ) và tiến độ chép file của Explorer; tải xong bấm vào là mở thư mục chứa file.
- **Mới:** cắm tai nghe Bluetooth là island báo luôn pin còn bao nhiêu (khi tai nghe có báo pin cho Windows).
- **Mới:** tìm cài đặt trong ô Hỏi nhanh: gõ "kích thước", "thông báo"… (có dấu hay không đều được) rồi bấm để mở đúng trang.
- **Mới:** xuất cài đặt ra file và nhập lại trên máy khác (Cài đặt → Chung, nút Xuất / Nhập). Khoá ghép điện thoại không bị xuất ra.
- **Cải thiện:** trang điện thoại chia 3 tab ở dưới như một app: **Chuột** (touchpad, gõ chữ, phím), **Nhạc** (bài đang phát trên máy, nút điều khiển lớn) và **File** (gửi file, kệ file, clipboard máy tính, có chấm đỏ khi máy gửi file sang).
- **Cải thiện · App Android:** nút Back đóng video đang xem hoặc quay về tab Chuột thay vì thoát app; chạm có rung nhẹ; cỡ chữ hệ thống không còn làm vỡ bố cục; mở nhanh hơn một chút nhờ khởi động WebView trong lúc tìm máy.
- **Lưu ý:** muốn tua video qua internet, hãy deploy lại relay Cloudflare của bạn (`npx wrangler deploy` trong thư mục relay).

---

## Phiên bản 0.16.3

- **Mới · Điện thoại dùng được ở mọi mạng, chỉ cần quét QR**
  Trước đây điện thoại phải chung Wi-Fi với máy. Giờ bật **Dùng qua internet** trong tab Điện thoại là quét QR một lần, đi đâu (4G, Wi-Fi khác) cũng điều khiển, gửi và nhận file được. Ở nhà thì app vẫn đi thẳng qua Wi-Fi cho nhanh, ra ngoài tự chuyển sang internet. Đường nối qua một relay nhỏ chạy trên Cloudflare của chính bạn (miễn phí, cách cài trong README); máy tính vẫn kiểm tra mã như cũ.

- **Mới · Clipboard máy tính hiện trên điện thoại**
  Trang điện thoại có thẻ **Clipboard máy tính**: chữ vừa copy trên máy hiện ngay, bấm **Chép** là có trên điện thoại. Chiều ngược lại vẫn là nút chép trong ô gõ chữ. Mục mà trình quản lý mật khẩu đánh dấu riêng tư thì không gửi.

- **Cải thiện · Mạng yếu vẫn dùng được**
  Di chuột gửi gộp (tối đa khoảng 40 lần mỗi giây), nên mạng chậm không còn bị trễ dồn. Mất mạng thì tự nối lại, chờ lâu dần; mỗi 15 giây kiểm tra đường còn sống không. File gửi lên máy chia thành từng phần, rớt mạng giữa chừng thì gửi tiếp từ chỗ đã tới chứ không gửi lại từ đầu (cả trang web lẫn app).

- **Mới · Đọc chữ trong ảnh đã copy**
  Xem trước một ảnh đã copy có nút **Đọc chữ**: chữ trong ảnh (cả tiếng Việt) được copy luôn.

- **Mới · Sửa nhanh chữ đã copy**
  Xem trước một đoạn chữ có hàng nút: **Chữ trơn** (bỏ định dạng), **HOA**, **thường**, **Bỏ dấu**, **Nối dòng** (gộp chữ copy từ PDF bị xuống dòng lung tung). Bấm là copy luôn bản đã sửa.

- **Mới · Mã QR cho chữ và link**
  Nút **QR** trong xem trước hiện mã QR của link hay đoạn chữ, quét bằng điện thoại là có.

- **Cải thiện · Lịch sử clipboard dài hơn, có ô tìm**
  Giữ 30 mục (trước là 7), cuộn được, và có ô tìm ở trên: gõ "viet" là ra cả "Tiếng Việt".

- **Cải thiện · Copy lại giữ nguyên như lúc copy**
  Trước đây mig chỉ giữ chữ trơn: copy từ Word hay trang web rồi copy lại qua mig thì mất in đậm, link, bảng. Giờ mig giữ cả bản có định dạng (HTML, RTF) và trả lại đủ khi bạn copy lại, nhấn giữ để dán hay kéo ra. Copy file trong Explorer giờ cũng vào lịch sử (biểu tượng file màu vàng, ví dụ "2 file · a.pdf, b.zip"), copy lại là dán được cả file vào Explorer, Zalo, Discord, mail; ghim file thì tắt máy mở lại vẫn còn. Chữ dài tới khoảng 4 triệu ký tự (trước là 200.000). Mục nào mà trình quản lý mật khẩu đánh dấu "không lưu vào lịch sử clipboard" thì mig cũng bỏ qua như Windows.

- **Mới · Nhận ra loại nội dung đã copy**
  Mã màu (#3B82F6, rgb(…)) có chấm màu trên dòng, xem trước hiện ô màu lớn kèm HEX, RGB, HSL. Link có nút **Mở link**, email có nút **Gửi mail**, số điện thoại có nút **Gọi**. Đoạn code được tô màu (từ khoá, chuỗi, số, chú thích).

- **Mới · Xem trước PDF, video, Word, Excel…**
  File không đọc được trực tiếp giờ hiện ảnh thu nhỏ y như Explorer (trang đầu PDF, khung hình video, trang tài liệu), lấy từ chính Windows nên không tốn thêm gì.

- **Mới · Xem file bên trong file nén**
  Trong danh sách file nén, bấm vào một file để xem luôn (chữ, ảnh, code…) mà không phải giải nén; nút ← để quay lại danh sách, **Mở file** mở bản lấy ra. File đã copy trong Explorer cũng bấm vào từng file để xem được. Tên tiếng Việt trong 7Z, TAR, GZ giờ cũng hiện đúng (đọc qua Windows thay vì tar.exe).

- **Mới · Phóng to ảnh khi xem trước**
  Cuộn chuột trên ảnh để phóng to tới 800 % ngay chỗ con trỏ, kéo để di chuyển, bấm một lần để phóng to / về vừa khung.

- **Mới · Xem trước nội dung đã copy**
  Di chuột lên một dòng trong tab Clipboard sẽ hiện nút con mắt. Bấm vào thì một tấm lớn phủ lên bảng, hiện toàn bộ chữ đã copy (xuống dòng đầy đủ, cuộn chuột để đọc tiếp, tối đa 30.000 ký tự) hoặc ảnh ở cỡ lớn. Có nút **Copy** để copy lại, bấm ✕ hoặc bấm ra ngoài tấm để đóng.

- **Mới · Xem trước file trên kệ, kể cả file nén**
  File trên Kệ file cũng có nút con mắt (góc dưới bên phải biểu tượng). File nén ZIP, RAR, 7Z, TAR, GZ, CAB, ISO hiện cả cây thư mục bên trong: thư mục trước, file sau, kèm dung lượng từng file, tổng số file và dung lượng sau khi giải nén; tên tiếng Việt hiện đúng, RAR có mật khẩu thì báo "File nén này có mật khẩu". Ảnh hiện cỡ lớn kèm kích thước thật, file chữ và code hiện nội dung, loại khác hiện loại file, dung lượng và ngày sửa. Nút **Mở file** mở bằng app mặc định. File được đọc ngầm nên bảng không bị khựng, file lớn cũng không sao.

---

## Phiên bản 0.16.2

**6 tháng 12, 2026**

Sóng nhạc giờ chạy theo cao độ của bài hát, và mig tự cập nhật trên cả máy tính lẫn điện thoại.

- **Mới · Tự cập nhật trên máy tính**
  Có bản mới thì nút trong Cài đặt đổi thành **Cập nhật lên vX**. Bấm vào là mig tự tải bộ cài, island hiện "Đang cập nhật mig" kèm phần trăm, tải xong mig tự đóng, cài bản mới mà không hiện cửa sổ nào (giữ thư mục và lựa chọn của lần cài trước), rồi tự mở lại. Tải không được thì island báo "Không tải được" và mở trang tải về như trước.

- **Cải thiện · Tự cập nhật app Android**
  Bấm **Cập nhật** trong thông báo bản mới thì app tải APK ngay trong app với thanh tiến độ, rồi tự cài đè lên bản cũ (vẫn giữ ghép đôi với máy tính) thay vì mở trình tải của hệ thống. Lần đầu Android hỏi xác nhận như mọi app cài ngoài; từ Android 12 trở đi, sau lần cập nhật đầu tiên theo cách này, các lần sau cài luôn không cần bấm gì.

- **Cải thiện · Sóng nhạc theo cao độ**
  Trước đây sóng chỉ to lên nhỏ xuống theo độ lớn của tiếng. Giờ mig nghe âm thanh máy đang phát và tách ra từ trầm tới bổng: bên trái sóng là tiếng trầm (trống, bass), bên phải là tiếng bổng (giọng cao, cymbal), chỗ nào đang vang thì sóng nhô lên ở đúng chỗ đó. Bài nhỏ tiếng cũng thấy rõ như bài to vì mig tự chỉnh độ nhạy. Chỉ nghe khi sóng đang hiện (đang phát nhạc và bật Sóng nhạc), tắt sóng là thôi nghe; đổi loa hay tai nghe thì tự nghe theo thiết bị mới.

---

## Phiên bản 0.16.1

**6 tháng 12, 2026**

App mig cho Android mở nhanh hơn hẳn.

- **Cải thiện · App Android mở nhanh**
  Mở app là thấy ngay màn "Đang kết nối tới máy tính…" (đôi mắt và vòng quay) thay cho màn trống. App hỏi máy tính trong tối đa 1,2 giây: máy trả lời thì trang remote tải ngầm phía sau rồi hiện lên khi đã vẽ xong; không trả lời (máy tính đổi địa chỉ Wi-Fi, mig chưa chạy, tường lửa chặn) thì đi tìm máy ngay, thay vì chờ trình duyệt bên trong app tự bỏ cuộc sau 20 giây trở lên như trước. Việc tìm lại máy cũng nhanh hơn: thử 128 địa chỉ cùng lúc thay vì 48, chờ mỗi địa chỉ ngắn hơn, bỏ cuộc sau 10 giây thay vì 15. Nút **Thử lại** cũng đi theo đường nhanh này.

---

## Phiên bản 0.16.0

**6 tháng 12, 2026**

Viền chất lỏng gợn theo nhạc, trình phát nhạc rộng hai cột với lời bài hát bấm để tua, trang cài đặt Nhạc mới với hiệu ứng nhạc và nền island (cảnh vẽ sẵn, ảnh bìa hoặc ảnh của bạn), chỉ hiện nhạc từ app nghe nhạc, xem trước từng cài đặt, mắt biết vẫy tay, và đổi định dạng ảnh ngay trong mig (WEBP sang PNG hay JPG và ngược lại, thu nhỏ ảnh). Nhẹ máy hơn khi nghe nhạc.

- **Mới · Đổi định dạng ảnh**
  Chọn **PNG, JPG hoặc WEBP**, kích thước (Gốc, 50%, tối đa 1920px hoặc 1280px) và chất lượng cho JPG / WEBP (Cao, Vừa, Nhỏ). File mới nằm **cạnh file gốc**, file gốc giữ nguyên; trùng tên thì thành `ảnh (2).png`. Ảnh xoay đúng chiều như khi chụp, ảnh nền trong suốt đổi sang JPG thì được lót trắng. Đọc được WEBP, PNG, JPG, BMP, GIF, TIFF, HEIC, AVIF (HEIC / AVIF cần codec của Windows). mig nhớ lựa chọn lần trước. Đổi xong, file mới lên kệ và island báo "Đã đổi → PNG".
  Có bốn cách mở:
  - Kệ file: nút **Đổi** trên ảnh.
  - Thả một hay nhiều ảnh vào island: bảng đổi định dạng tự mở (bấm Huỷ thì ảnh vẫn nằm trên kệ như trước).
  - Explorer: chuột phải vào ảnh → **Đổi định dạng với mig** (Windows 11: nằm trong "Show more options"). Chọn nhiều ảnh cùng lúc thì chúng gộp vào một bảng. mig chưa chạy thì tự mở.
  - Tab Clipboard: nút **Lưu** trên ảnh đã copy, ảnh lưu vào `Downloads\mig`.

- **Mới · Viền chất lỏng khi nghe nhạc**
  Khi đang phát nhạc, mép dưới island thành một dải chất lỏng gợn sóng suốt chiều ngang, có vài giọt nhọn trôi dọc theo, nhạc càng to gợn càng sâu. Đưa chuột lại gần thì một giọt lớn kéo ra ngay dưới con trỏ và chạy theo nó. Có ở viên thuốc thu gọn và ở bảng mở (mọi tab), cả ở mép trên lẫn taskbar (viên thuốc nằm trong taskbar thì sóng dâng lên ở mép trên, thẻ mở từ taskbar thì nhỏ giọt ở mép dưới). Lúc chỉ gợn theo nhạc island vẽ 30 khung hình mỗi giây cho nhẹ máy; khi chuột kéo giọt thì vẽ theo tần số màn hình. Chỉnh ở Cài đặt → Nhạc → **Sóng nhạc**: **Tắt**, **Ít** (gợn nhẹ, thưa), **Vừa** (mặc định) hoặc **Nhiều** (nhiều sóng nhỏ và giọt, nhạc to thì gợn sâu). Viền, ánh màu ở đáy island và các thanh sóng nhạc lấy màu từ bìa album của bài đang phát (không có bìa thì màu tím).
  Viên thuốc nhạc xếp lại giống trình phát mini: bìa · lời bài hát · **giờ · icon thời tiết · nhiệt độ** · mắt · sóng nhạc.

- **Mới · Bảng nhạc rộng hai cột**
  Mở tab Chính khi có nhạc, island giãn ngang thành trình phát hai cột như trình phát nhạc trên máy tính. Bên trái: bìa album, tên bài (chữ đậm) và ca sĩ; cạnh đó xếp chồng sóng nhạc màu bìa, giờ và thời tiết; thanh tiến trình màu bìa nằm giữa thời gian đã nghe và còn lại (kéo để tua), các nút tua 10 giây, bài trước / sau và nút phát tròn màu trắng ở giữa. Bên phải: lời bài hát, câu vừa hát mờ ở trên, câu đang hát to và sáng (tối đa hai dòng), câu tiếp theo mờ bên dưới; sang câu mới thì cả cột cuộn lên. Âm lượng nằm dưới cột lời, ngang hàng nút. Bấm vào ô thời tiết để mở trang Thời tiết. Sang tab khác thì island co lại thành bảng vuông như cũ. Trên taskbar, dải sóng chạy sát tới hai góc thẻ.

- **Cải thiện · Bảng dính liền taskbar trong suốt**
  Với TranslucentTB (taskbar trong suốt), bảng mở không còn là thẻ nổi cách taskbar một khoảng: nó đứng ngay trên mép taskbar, hai chân cong vào mép như notch ở mép trên, màu tối. Sóng nhạc khi đó nằm ở mép trên của bảng. Taskbar sáng (không trong suốt) vẫn dùng thẻ nổi. Đỉnh bảng vuông không còn bị cắt mất vài px ở chế độ taskbar.

- **Mới · Trang cài đặt Nhạc: hiệu ứng nhạc**
  Cài đặt có thêm trang **Nhạc**, gom mọi thứ về nhạc: Sóng nhạc (chuyển từ trang Giao diện sang), Hiệu ứng nhạc, Màu, Chỉ nhạc từ app nghe nhạc và Nền island. **Hiệu ứng nhạc** vẽ thêm lên island khi đang phát nhạc, theo độ to và nhịp của bài: **Viền neon** (viền sáng có quầng, nhạc to thì sáng hơn), **Nhịp thở** (ánh sáng dâng lên từ mép rồi dịu xuống), **Cột EQ** (các cột nhảy theo nhạc dọc mép), **Cực quang** (hai dải màu lượn), **Lấp lánh** (sao nhỏ lấp lánh), **Nhịp tim** (viền loé lên mỗi nhịp mạnh) và **Đèn chạy** (chấm sáng chạy quanh viền). Dùng cùng lúc với sóng nhạc được. **Màu sóng và hiệu ứng**: **Theo ảnh bìa** (mặc định) hoặc **Theo chủ đề**. Hiệu ứng vẽ 30 khung hình mỗi giây, mỗi khung tốn 0,05–0,5 ms.

- **Mới · Nền island**
  Cài đặt → Nhạc → **Nền island** thay màu đen của island bằng một nền: **Màu ảnh bìa** (dải màu từ bìa bài đang phát), **Ảnh bìa mờ** (chính bìa album phóng to và làm mờ), năm cảnh vẽ sẵn: **Hoàng hôn**, **Núi đêm**, **Biển chiều**, **Rừng sương**, **Cực quang**, hoặc **Ảnh của bạn** (nút **Chọn ảnh…** mở hộp chọn file; JPG, PNG, WEBP, HEIC…). Nền được làm tối đi một chút để chữ trắng vẫn dễ đọc, cả khi đang dùng chủ đề Sáng. Có ở viên thuốc và bảng mở, ở mép trên và trên taskbar. Các cảnh do mig tự vẽ, không dùng ảnh của ai. Khi island đứng yên, nền chỉ cần chép ra (dưới 0,1 ms mỗi khung).

- **Mới · Chỉ hiện nhạc từ app nghe nhạc**
  Bật sẵn ở Cài đặt → Nhạc. Video trong trình duyệt (Facebook, TikTok, YouTube trong tab Edge / Chrome / Firefox…) không còn chiếm island: island hiện bài của app nghe nhạc (Spotify, YouTube Music cài như app, ứng dụng nhạc khác), ưu tiên app đang phát. Các nút phát / dừng / bài sau cũng điều khiển đúng app đó. Web app cài từ Chrome / Edge (ví dụ YouTube Music) được tính là app nhạc. Tắt công tắc thì island theo bài Windows đang chọn như trước.

- **Mới · Bấm vào lời bài hát để tua**
  Trong bảng nhạc rộng, rê chuột lên một dòng lời thì dòng đó sáng nền; bấm vào câu vừa hát, câu đang hát hay câu tiếp theo để nhảy tới đúng lúc câu đó bắt đầu.

- **Cải thiện · Sóng nhạc trên chủ đề Sáng**
  Với chủ đề Sáng, giọt sóng nhạc pha màu nền sáng của island thay vì màu đen, nên dính liền island.

- **Cải thiện · Nhẹ máy hơn khi nghe nhạc**
  Mỗi khung hình chỉ xoá và chép ra những hàng điểm ảnh island có thể chạm tới (viên thuốc cao khoảng 50 px trong cửa sổ hơn 400 px). Viên thuốc đang phát nhạc tốn ít hơn khoảng 25 % CPU (thời gian chép ra màn hình từ khoảng 0,7 ms còn 0,25 ms mỗi khung).

- **Mới · Ẩn bài hát**
  Nút mắt gạch chéo ở góc dưới bên phải bảng nhạc ẩn bài đang phát khỏi island: viên thuốc trở về đôi mắt và đồng hồ, không còn lời bài hát, bìa hay sóng nhạc. Nhạc vẫn phát, phím media vẫn dùng được. Tab Chính khi đó ghi "Đang ẩn bài hát" với nút **Hiện bài hát** để bật lại. mig nhớ lựa chọn này cả khi mở lại.

- **Mới · Xem trước cài đặt**
  Rê chuột lên một dòng trong Cài đặt (hoặc lên một lựa chọn trong danh sách thả xuống, một ô màu chủ đề, màu mắt) là một thẻ nhỏ hiện bên cạnh bảng: hình island trông thế nào với lựa chọn đó (kiểu dáng, chủ đề, kích thước, mắt, sóng nhạc, vị trí trên màn hình, mở bằng bấm hay rê chuột…) và một câu nói nó làm gì. Các mục không vẽ được (khởi động cùng Windows, quay video, phím tắt, bấm chuột…) có icon và câu giải thích. Dòng công tắc nào cũng rê cả dòng được.

- **Mới · Biểu cảm của mắt**
  Mắt cười "^ ^" và **vẫy tay** chào khi mig mở, khi bạn quay lại máy, hoặc khi rê chuột lên island (tối đa mỗi phút một lần). **Nháy mắt** khi bật một công tắc, **tim đập** khi đánh dấu xong một việc cần làm.

- **Cải thiện · Giao diện gọn hơn**
  Bảng mở ra đỡ rối mắt: ít nút bấm chen nhau, chữ và khoảng cách đều một kiểu.
  - **Cài đặt** xếp thành các thẻ bo góc, mỗi dòng một việc. Dòng có nhiều lựa chọn (ngôn ngữ, vị trí, kích thước, kiểu dáng, mắt…) chỉ hiện lựa chọn đang dùng, bấm vào thì mở một danh sách nhỏ để chọn. Bấm vào cả dòng công tắc cũng được.
  - Ba dòng tốc độ của mắt gộp thành một dòng **Tính cách**: Điềm tĩnh, Bình thường, Lanh lợi. **Kích thước** và **Thu gọn khi nghỉ** chuyển sang trang Giao diện.
  - Bấm vào island: chọn việc trong danh sách thay vì bấm vòng quanh. Việc nào làm mất cú bấm mở bảng cuối cùng thì bị làm mờ.
  - Chuyển trang (Chính / Thời tiết, Clipboard / Kệ file, Hỏi nhanh / Nhắc việc, các trang Cài đặt) là chữ có gạch màu bên dưới, thay cho khung nút.
  - Tab **Chính**: đồng hồ, thời tiết và pin trên một dòng; nhạc nằm trong một thẻ; dòng lời chỉ có "♪" không hiện nữa.
  - Tab **Hỏi nhanh**: sáu câu mẫu thành nút bấm thử ngay (mấy giờ, 12*7, 100 usd sang vnd, dịch hello…), thay cho sáu dòng chữ mờ.
  - Tab **Nhắc việc**: báo thức và nhắc nghỉ mắt chung một thẻ.

- **Mới · Tắt được tự mở lại khi bị lỗi**
  Cài đặt → Chung có công tắc **Tự mở lại khi bị lỗi (2 tiến trình)**, bật sẵn. Bật thì Task Manager hiện hai mục mig.exe: một cái nhỏ (khoảng 10 MB) chỉ để mở lại island nếu nó tắt đột ngột. Tắt thì chỉ còn một tiến trình, đổi lại mig bị lỗi sẽ không tự mở lại. Bấm công tắc là mig tự khởi động lại theo cách mới, không cần làm gì thêm.

- **Sửa lỗi · Không bao giờ ghi đè file cài đặt**
  Nếu lúc mở mig không đọc được `settings.ini` (bị app khác khoá, hoặc được lưu bằng bảng mã khác), trước đây mig có thể chép cài đặt cũ của bản rất cũ đè lên. Giờ mig chỉ làm vậy khi file chưa có; đọc lỗi thì giữ nguyên file.

---

## Phiên bản 0.15.0

**6 tháng 12, 2026**

Đổi màu và kiểu dáng cho island, trình quay màn hình riêng có tiếng, copy chữ trên màn hình, app mig cho Android với gửi file hai chiều giữa điện thoại và máy (học từ LocalSend), thanh tab gọn hơn và tự sắp xếp được, báo thức nhẹ nhàng hơn, và mọi thứ mượt hơn.

- **Mới · App mig cho Android**
  Một app nhỏ (khoảng 0,2 MB) để dùng điện thoại với mig. Quét mã QR ở tab Điện thoại một lần là app nhớ máy, những lần sau mở ra là dùng được ngay: bàn di chuột, gõ chữ, phím, nút nhạc, tải file trên kệ về thư mục Download. Trong Thư viện ảnh, Zalo, Files… bấm **Chia sẻ → Gửi lên máy tính** để gửi ảnh, video hay file bất kỳ lên máy, gửi nhiều file cùng lúc được. Cách lấy app: quét QR bằng trình duyệt trên điện thoại, trang remote có link "Tải app mig cho Android" (bộ cài mig mang sẵn file `mig.apk`). Lần đầu cài, Android sẽ hỏi cho phép cài app từ trình duyệt. Chưa có bản cho iPhone.

- **Mới · Gửi file từ điện thoại lên máy**
  Trang remote trên điện thoại (cả trong trình duyệt lẫn trong app) có thêm nút **Chọn file…** ở mục "Gửi file lên máy", có hiện phần trăm. File lưu vào `Downloads\mig`, tự lên kệ của island, và island báo "Đã nhận từ điện thoại" kèm tên file. File trùng tên không ghi đè file cũ mà thành `ảnh (2).jpg`; tối đa 4 GB một file.

- **Mới · Hỏi trước khi nhận file**
  Giống LocalSend: khi điện thoại gửi file, island hiện tên file, số file và dung lượng kèm hai nút **Nhận** / **Từ chối**. Không bấm gì trong 1 phút thì coi như từ chối. Muốn nhận luôn không cần hỏi thì tắt công tắc "Hỏi trước khi nhận file" ở tab Điện thoại.

- **Mới · Gửi file từ máy sang điện thoại**
  Khi điện thoại đang mở mig, rê chuột lên một file trên kệ sẽ thấy nút điện thoại màu xanh. Bấm vào là file tự tải về điện thoại (trong thư mục Download) và hiện ở đầu trang remote.

- **Mới · Gửi chữ và link vào clipboard máy**
  Trong app, chọn một đoạn chữ hoặc một link rồi bấm **Chia sẻ → Gửi lên máy tính**: chữ vào thẳng clipboard của máy, island báo "Đã chép từ điện thoại". Ô gõ chữ trên trang remote cũng có thêm nút chép bên cạnh nút gửi, dùng khi muốn dán chứ không muốn gõ.

- **Mới · App tự tìm lại máy**
  Khi Wi-Fi cấp cho máy tính địa chỉ mới, app không bắt quét lại QR nữa mà tự tìm máy trong mạng (cách LocalSend làm), rồi nhớ địa chỉ mới. Máy nào không có đúng mã đã ghép thì không được nhận.

- **Mới · App báo khi có bản mới**
  Mỗi ngày app hỏi GitHub tối đa hai lần. Có bản mới thì hiện hộp báo kèm vài dòng có gì mới; bấm **Cập nhật** là app tải bản mới về và mở trình cài của Android. Cài đè lên bản cũ, không phải ghép máy lại. Lần đầu Android sẽ hỏi cho phép mig cài app.

- **Mới · Mắt mèo, và mắt ở khắp nơi**
  Thêm kiểu mắt **Mèo**: mắt hạnh nhân, khoé ngoài hơi xếch, con ngươi dọc đảo theo chuột và hẹp lại khi liếc sang bên. Đôi mắt giờ hiện cả lúc phát nhạc (cạnh đồng hồ, hoặc giữa lời bài hát và sóng nhạc ở taskbar), lúc đang dùng mic và lúc hẹn giờ, không chỉ lúc nghỉ. Cài đặt → Giao diện có ba hàng mới: **Tốc độ chớp** (chậm / vừa / nhanh), **Hay chớp** (ít / vừa / nhiều) và **Nhìn theo chuột** (chậm / vừa / nhanh). Ai đang để mắt "Tắt" thì vẫn tắt.

- **Sửa lỗi · ShareX bắt đúng khung island**
  Cửa sổ của island trước đây là một khung trong suốt to hơn nhiều so với phần nhìn thấy, nên công cụ chụp màn hình (ShareX, Snipping Tool…) bắt nhầm khung đó. Giờ cửa sổ luôn vừa khít phần đang hiện: viên thuốc lúc thu gọn, cả bảng lúc mở.

- **Cải thiện · Giao diện điện thoại mới**
  Trang remote (trong app lẫn trình duyệt) được làm lại: thẻ tối bo tròn, logo đôi mắt biết chớp, chấm xanh báo đã kết nối, bàn di chuột có lưới chấm và vệt sáng theo ngón tay, hai nút chuột như touchpad laptop, nút nhạc lớn ở giữa, thẻ gửi file có thanh tiến độ, file trên kệ có icon theo loại. Chạm vào nút thì điện thoại rung nhẹ. Trong app, màn ghép máy có hướng dẫn 3 bước, màn "Không tới được máy" và hộp "Gửi lên máy tính" cùng một kiểu.

- **Sửa lỗi · App điện thoại**
  Quét mã QR không còn văng ra. Đưa camera lại gần cũng quét được (trước chỉ quét được khi để xa). Chọn file trong app để gửi lên máy giờ gửi thật (trước đó chọn xong thì không có gì xảy ra).

- **Cải thiện · Remote điện thoại nhớ mã và tự bật lại**
  Mã trong QR không còn đổi mỗi lần bật remote, nên app trên điện thoại ghép một lần là xong. Nếu lúc tắt máy remote đang bật thì lần sau mig tự bật lại. Muốn ngắt mọi điện thoại đã ghép (kể cả link đã mở trong trình duyệt), bấm **Mã mới** ở tab Điện thoại rồi quét lại.

- **Mới · Quay màn hình có tiếng, không cần Snipping Tool**
  Nút Quay ở tab Điều khiển giờ dùng trình quay của chính mig, ghi ra file MP4 (H.264 + AAC) trong `Videos\mig`. Thu được tiếng máy và tiếng mic, mỗi nguồn bật tắt và chỉnh âm lượng riêng (chỉnh được cả lúc đang quay). Quay cả màn hình hoặc kéo chọn một vùng, chọn trước trong Cài đặt → Màn hình, cùng với tốc độ khung hình 15 / 24 / 30 / 60 fps. Lúc quay, island hiện chấm đỏ và thời gian; bấm vào island để dừng. Island không lọt vào video.

- **Mới · Copy chữ trên màn hình**
  Bấm Ctrl + Alt + T ở bất cứ đâu (hoặc nút Copy chữ ở tab Điều khiển), kéo chọn một vùng có chữ: chữ trong đó được copy vào clipboard, island báo dòng đầu và số dòng còn lại. Đọc **tiếng Việt có dấu đầy đủ** và cả tiếng Anh, chạy trên máy, không cần mạng (bộ cài kèm Tesseract với gói tiếng Việt, nên nặng thêm khoảng 35 MB). Chữ sáng trên nền tối cũng đọc được.

- **Cải thiện · Thanh tab gọn còn 6 nút**
  Các tab gần nhau được gộp lại, chuyển qua lại bằng nút trên đầu trang: Chính + Thời tiết, Clipboard + Kệ file, Hỏi nhanh + Nhắc việc. Mỗi nút nhớ trang bạn xem lần cuối.

- **Cải thiện · Lời bài hát cuộn như app nghe nhạc**
  Khi sang câu mới, lời bài hát cuộn lên mượt như Spotify hay YouTube Music: câu vừa hát trôi lên và mờ đi, câu kế tiếp lên thay, to dần và chuyển sang màu xanh, câu sau đó hiện dần từ dưới. Trên viên thuốc cũng vậy, câu cũ trôi lên và câu mới trồi lên thay vì đổi chữ cái rụp.

- **Cải thiện · Hợp với TranslucentTB**
  Khi taskbar trong suốt hoặc làm mờ (TranslucentTB và các app tương tự), bảng mở ở chế độ taskbar là một thẻ nổi tối gọn gàng, không còn dải màu nhuốm theo hình nền và hai góc lơ lửng ở đáy. Viên thuốc lúc đóng vẫn trong suốt trên hình nền. Taskbar đặc màu thì bảng vẫn mọc ra từ taskbar như cũ; mig tự nhận ra loại taskbar mỗi 2 giây.

- **Mới · Ẩn và sắp xếp tab**
  Cài đặt → Giao diện → Thanh tab: bấm một nút để ẩn hoặc hiện nó, kéo sang ngang để đổi chỗ.

- **Cải thiện · Viên thuốc gọn hơn**
  Rê chuột lên island không còn bật ra gì nữa, ở cả mép trên lẫn taskbar (bỏ các nút ⏮ ⏯ ⏭ và lớp sáng khi rê chuột ở chế độ taskbar). Trong bảng cũng vậy: phải bấm vào icon tab mới chuyển trang, rê chuột lên icon không tự chuyển nữa. Muốn điều khiển nhạc thì bấm vào island để mở bảng, nút nhạc và nút tua nằm ở trang Chính.

- **Mới · Chọn bấm hay rê chuột**
  Cài đặt → Chung → "Mở bảng, đổi tab": **Bấm** (mặc định) thì phải bấm vào island mới mở bảng, bấm icon mới đổi tab. **Rê chuột** thì để chuột yên trên island là bảng mở, đưa chuột ra là tự thu lại (đã bấm vào bảng thì nó ở lại), và rê lên icon tab là đổi tab. Áp dụng cho cả mép trên lẫn taskbar.

- **Mới · Nút tua 10 giây**
  Trang Chính có thêm nút lùi và tiến 10 giây hai bên nút ⏮ ⏯ ⏭.

- **Cải thiện · Báo thức nhẹ nhàng hơn**
  Thay vì chuông dồn dập, báo thức kêu một tiếng chuông nhỏ mỗi 6 giây, và lời nhắc chạy ngang trên island cho tới khi bạn bấm tắt. Bấm vào tên báo thức ở tab Nhắc việc để đổi tên. Với người mới cài, báo thức tắt sẵn (07:00, tên "Báo thức").

- **Cải thiện · Cài đặt nằm trong một file**
  Mọi cài đặt của mig giờ nằm trong `%APPDATA%\mig\settings.ini`, dễ tìm, dễ sao lưu, xoá file là về mặc định. Lần chạy đầu tự chép cài đặt cũ từ registry sang, không mất gì.

- **Mới · Dịch nhanh trong ô Hỏi**
  Gõ "dịch" rồi câu cần dịch (hoặc "translate …"): chữ tiếng Việt dịch sang tiếng Anh, chữ khác dịch sang tiếng Việt, gõ không dấu cũng được. Chỉ gõ "dịch" thì mig dịch chữ đang có trong clipboard, tiện ngay sau Copy chữ. Bản dịch tự vào clipboard, câu dài tự xuống dòng. Dùng Google Dịch nên chữ cần dịch được gửi tới Google.

- **Mới · Kéo mục clipboard ra ngoài**
  Nhấn vào một dòng trong Clipboard rồi kéo đi: thả vào Discord, Word, trình duyệt hay bất cứ chỗ nào dán được, cả chữ lẫn ảnh.

- **Mới · Tự mở lại khi bị lỗi**
  Nếu island bị lỗi và tắt đột ngột, mig tự mở lại sau 1 giây và ghi lý do vào `%APPDATA%\mig\crash.log`. Lỗi lặp lại hơn 3 lần trong một phút thì mig dừng hẳn để không chạy vòng vòng. Trong Task Manager bạn sẽ thấy hai mục mig.exe: một cái nhỏ chỉ để trông chừng cái kia.

- **Mới · Tự chọn nút và phím tắt**
  Cài đặt có trang mới **Nút**:
  - **Đổi phím tắt** Hỏi nhanh và Copy chữ: bấm vào phím tắt rồi nhấn tổ hợp mới (Ctrl / Alt / Win + một phím, hoặc một phím F). Esc để huỷ, Delete để tắt hẳn. Tổ hợp nào app khác đang giữ thì mig báo ngay và giữ phím cũ.
  - **Bấm vào island làm gì**: chọn riêng cho bấm, bấm chuột giữa và bấm chuột phải lúc island thu gọn: mở bảng, phát / dừng nhạc, bài tiếp, Hỏi nhanh, Copy chữ, chụp màn hình, tắt / bật mic, hoặc không làm gì. Mặc định bấm là mở bảng như cũ. Luôn phải có ít nhất một cú bấm mở bảng: muốn đổi "Bấm" thì đặt chuột giữa hoặc chuột phải là "Mở bảng" trước.
  - **Nút ở tab Điều khiển**: bấm một nút để ẩn / hiện, kéo để đổi chỗ, "Mặc định" để trả lại như cũ.
  Menu khay có thêm mục **Cài đặt…**, để luôn mở được bảng kể cả khi bạn đổi việc của cú bấm.

- **Cải thiện · Tiết kiệm pin**
  Khi laptop chạy pin hoặc bật Battery saver, animation chạy khoảng 60 khung hình mỗi giây thay vì theo tần số quét màn hình (120–180 Hz), sóng nhạc và lúc nghỉ cũng thức dậy ít hơn. Cắm sạc là mượt như cũ.

- **Cải thiện · Mượt hơn**
  Lớp sáng khi rê chuột lên nút, tab, công tắc, dòng clipboard… giờ hiện dần và tắt dần thay vì bật tắt tức thì.

- **Mới · Chủ đề màu**
  Trang Cài đặt có thêm mục **Giao diện** với 6 chủ đề: Cổ điển (đen trắng như cũ), Đêm xanh, Tím nho, Rừng, Hoàng hôn và Sáng. Chủ đề đổi màu nền, chữ, thẻ và màu nhấn ở mọi tab. Khi island nằm trong taskbar tối và hoà vào taskbar, nó giữ màu của taskbar, chỉ màu nhấn theo chủ đề.

- **Mới · Kiểu dáng island**
  4 kiểu khi island ở mép trên: Notch (như cũ), Đảo nổi (viên thuốc lơ lửng cách mép trên một chút), Thẻ (góc vuông hơn, không loe ở hai bên) và Viền sáng (notch có viền mảnh phát sáng theo màu nhấn).

- **Cải thiện · Trang Cài đặt chia hai**
  "Chung" gồm ngôn ngữ, kích thước, vị trí, các công tắc và phiên bản. "Giao diện" gồm chủ đề, kiểu dáng, kiểu mắt và màu mắt. Ở chủ đề Sáng, mắt màu nhạt được tô đậm hơn để không bị chìm vào nền.

- **Mới · Phím tắt Ctrl + Alt + M**
  Đang ở app nào cũng được: bấm Ctrl + Alt + M là island mở ra ở tab Hỏi nhanh, gõ được ngay. Bấm lần nữa để thu lại. Khi đang chơi game thì phím tắt không làm gì, để không cướp bàn phím của game.

---

## Phiên bản 0.14.0

**5 tháng 12, 2026**

Mượt hơn hẳn, bảng mở liền với taskbar, clipboard giữ được ảnh và mục ghim.

- **Mới · Ghim trong clipboard**
  Rê chuột lên một mục rồi bấm icon ghim: mục đó nằm trên cùng, không bị "Xoá hết", và vẫn còn sau khi tắt máy (tối đa 5 mục).

- **Mới · Nhấn giữ để dán ngay**
  Nhấn giữ một mục trong clipboard: dòng đó đầy dần, buông tay ra là chữ hoặc ảnh được dán thẳng vào app bạn đang dùng.

- **Mới · Clipboard giữ cả ảnh**
  Ảnh chụp màn hình và ảnh bạn copy hiện kèm hình nhỏ và kích thước, bấm để copy lại. Mỗi loại có vạch màu riêng: chữ xanh dương, ảnh xanh lá, mục ghim hồng.

- **Mới · Chọn vị trí trái, giữa, phải**
  Trang Cài đặt có nút Trái / Giữa / Phải cạnh Mép trên / Taskbar. Island trượt mượt tới chỗ mới.

- **Mới · Khoá vị trí**
  Bật "Khoá vị trí" để island không bị kéo lệch khi bấm vội. Kéo xuống để mở vẫn dùng được.

- **Cải thiện · Bảng mở liền với taskbar**
  Ở chế độ taskbar, bảng mở phủ qua vạch sáng trên đầu taskbar nên bảng và taskbar thành một khối, không còn đường ngang ngăn giữa.

- **Cải thiện · Animation mượt hơn**
  Đổi tab thì vệt sáng trượt sang tab mới và trang mới lướt vào từ phía đó. Mỗi khung hình khi mở bảng nhanh gấp khoảng 2,5 lần, nên trên màn hình tần số quét cao (144–180 Hz) gần như không còn khung hình bị trễ.

---

## Phiên bản 0.13.1

**5 tháng 12, 2026**

Thời tiết giờ đúng chỗ bạn đang ở.

- **Cải thiện · Thời tiết theo vị trí của máy**
  Island lấy vị trí từ dịch vụ định vị của Windows (Wi-Fi, GPS), chính xác tới phường, xã thay vì chỉ đoán thành phố theo địa chỉ IP. Tên nơi bạn ở hiện ở tab Thời tiết, ví dụ "Ba Đình". Nếu bạn tắt định vị trong Windows, island quay về đoán theo IP như trước.

---

## Phiên bản 0.13.0

**5 tháng 12, 2026**

Island giờ nhắc bạn việc cần làm: báo thức đánh răng lúc 23:00, nhắc nghỉ mắt và danh sách việc ngay trong island.

- **Mới · Báo thức đánh răng lúc 23:00**
  Bật sẵn: đúng 23:00 mỗi ngày island hiện "Đánh răng" và đổ chuông. Bấm vào island để tắt, không bấm thì chuông tự dừng sau 1 phút. Đổi giờ bằng nút − / + (mỗi lần 5 phút) hoặc tắt hẳn ở tab Nhắc việc mới.

- **Mới · Nhắc nghỉ mắt**
  Chọn 30, 45 hoặc 60 phút: dùng máy liền chừng đó thời gian thì island nhắc nghỉ mắt, uống nước. Rời máy quá 5 phút thì tính lại từ đầu. Tắt sẵn.

- **Mới · Danh sách việc cần làm**
  Tab Nhắc việc có ô gõ việc rồi Enter. Bấm vào một việc để đánh dấu xong (đôi mắt cười), bấm × để xoá. Danh sách được giữ lại khi tắt máy.

- **Mới · Tua bài hát**
  Kéo hoặc bấm vào thanh tiến độ ở tab Chính để tua tới đoạn bạn muốn. Thanh dày lên và hiện nút tròn khi rê chuột.

- **Mới · Báo khi có bản mới**
  Island tự kiểm tra bản mới trên GitHub (lúc mở và mỗi 12 giờ). Có bản mới thì island báo một lần, và trang Cài đặt có nút "Tải bản vX" mở trang tải về.

- **Mới · Icon riêng cho mig**
  App, icon khay và bộ cài có icon mới: island đen với đôi mắt xanh trên nền chàm. File chạy giờ tên là `mig.exe`. Bộ cài tự xoá file cũ và chuyển mục khởi động cùng Windows sang file mới.

- **Cải thiện · Nhẹ và mượt hơn**
  Đo độ rộng chữ được nhớ lại thay vì tính lại mỗi khung hình, font emoji và ký hiệu chỉ nạp khi cần, nên tốn ít CPU và RAM hơn khi mở bảng.

---

## Phiên bản 0.12.1

**5 tháng 12, 2026**

App có tên mới: **mig**.

- **Cải thiện · Đổi tên thành mig**
  Icon khay, tên cửa sổ, bộ cài (`mig-Setup.exe`) và tài liệu giờ dùng tên mig. Cài đặt của bạn và mục khởi động cùng Windows được giữ nguyên, tự chuyển sang tên mới.

- **Cải thiện · Gọn chữ trong giao diện**
  Nút chuyển chế độ ghi "Mép trên" thay cho "Dynamic", tuỳ chọn "Notch gọn khi nghỉ" đổi thành "Thu gọn khi nghỉ".

---

## Phiên bản 0.12.0

**5 tháng 12, 2026**

Island to hơn, chữ dễ đọc hơn, và chỉnh được kích thước theo ý bạn.

- **Mới · Chỉnh kích thước**
  Trang Cài đặt có mục Kích thước: 100 %, 115 %, 130 %, 150 %. Mặc định giờ là 115 % nên chữ và các nút to hơn trước. Đổi là thấy ngay, không cần khởi động lại. Ở chế độ taskbar, island tự giới hạn để vẫn nằm gọn trong taskbar.

- **Mới · Lời bài hát co giãn theo từng dòng**
  Khi đang phát nhạc có lời, viên thuốc hiện dòng lời đang hát và dài ra hay ngắn lại vừa đúng từng dòng, cả ở mép trên lẫn taskbar.

- **Mới · Âm lượng ngay trong trang nhạc**
  Tab Chính có thanh âm lượng cạnh nút ⏮ ⏯ ⏭. Kéo để chỉnh, bấm icon loa để tắt tiếng.

- **Mới · Rê chuột để chuyển trang**
  Trong bảng mở, để chuột lên một icon tab chốc lát là chuyển sang trang đó, không cần bấm.

- **Mới · Xoá hết kệ file**
  Kệ file có nút "Xoá hết" để dọn mọi file một lần.

- **Mới · Notch gọn khi nghỉ**
  Bật trong Cài đặt: lúc không phát nhạc, island thu nhỏ chỉ còn đôi mắt, không hiện đồng hồ.

---

## Phiên bản 0.11.0

**5 tháng 12, 2026**

Mọi tuỳ chọn giờ nằm ngay trong island, sau nút bánh răng.

- **Mới · Trang Cài đặt**
  Cuối thanh tab của bảng mở có nút bánh răng ⚙. Bấm vào để đổi ngôn ngữ (English / Tiếng Việt), chuyển island giữa mép trên và taskbar, bật tắt thông báo, khởi động cùng Windows, hiện khi chụp / quay màn hình, chọn kiểu mắt và màu mắt. Không cần mở menu khay nữa, menu khay vẫn dùng được như cũ.

---

## Phiên bản 0.10.2

**5 tháng 12, 2026**

Sửa lỗi viên thuốc cứ to ra nhỏ lại khi rê chuột.

- **Sửa lỗi · Viên thuốc tự phóng to thu nhỏ liên tục**
  Để chuột ở đầu viên thuốc nhạc (chỗ ảnh bìa), viên thuốc thu hẹp lại để hiện nút nhạc, chuột rơi ra ngoài, viên thuốc lại giãn ra, cứ thế lặp mãi. Giờ khi hiện nút nhạc, viên thuốc giữ nguyên bề rộng (chỉ có thể rộng thêm), ảnh bìa vẫn ở bên trái, và nút chỉ ẩn khi chuột đã ra hẳn khỏi island.

---

## Phiên bản 0.10.1

**5 tháng 12, 2026**

Quay màn hình giờ quay được cả island, và emoji trong tên bài hát hiện đúng.

- **Mới · Hiện island trong ảnh chụp và video quay**
  Mặc định island vẫn được giấu khỏi ảnh chụp, video quay và chia sẻ màn hình. Muốn quay lại island để khoe hay báo lỗi thì bật menu khay → "Hiện trong ảnh chụp và quay màn hình".

- **Sửa lỗi · Emoji thành ô vuông**
  Emoji và biểu tượng trong tên bài hát, thông báo (ví dụ 👋, ♪) trước hiện thành ô vuông. Giờ island lấy chúng từ font biểu tượng và emoji của Windows.

---

## Phiên bản 0.10.0

**5 tháng 12, 2026**

Đôi mắt chớp mượt hơn và tuỳ chỉnh được. Island có thêm ô Hỏi nhanh, hẹn giờ Pomodoro, ảnh bìa album, và điều khiển nhạc ngay trên viên thuốc.

- **Mới · Tuỳ chỉnh đôi mắt**
  Menu khay có mục "Mắt": chọn kiểu (viên nhộng, tròn, vuông, hoặc tắt hẳn) và màu (xanh băng, trắng, xanh lá, hồng, vàng).

- **Mới · Mắt có tâm trạng**
  Mắt nhắm ngủ kèm chữ "z" khi bạn rời máy hơn 3 phút, hoặc khuya từ 0 đến 5 giờ sáng. Pin dưới 20 % mà chưa cắm sạc thì mắt lim dim. Đang sạc thì mắt toả sáng xanh lá.

- **Mới · Ô Hỏi nhanh**
  Bảng mở có thêm tab Hỏi. Gõ câu hỏi rồi Enter: hỏi giờ, hỏi ngày, tính nhẩm như "(3+4)^2 * 15%" hay "15% của 200", đổi tiền như "100 usd" hay "50k vnd sang yên". Câu khác thì mở tìm kiếm Google trong trình duyệt.

- **Mới · Hẹn giờ Pomodoro**
  Tab Điều khiển nhanh có nút Pomodoro: 25 phút tập trung rồi 5 phút nghỉ. Viên thuốc hiện thời gian còn lại, island báo khi hết mỗi phiên. Bấm lần nữa để dừng.

- **Mới · Ảnh bìa album**
  Tab Chính hiện ảnh bìa của bài đang phát cạnh tên bài. Trên taskbar, viên thuốc nhạc cũng hiện ảnh bìa.

- **Mới · Lời bài hát ngay trên taskbar**
  Ở chế độ taskbar, khi đang phát nhạc, viên thuốc giãn ra và chạy dòng lời bài hát hiện tại. Bài không có lời thì hiện tên bài và ca sĩ.

- **Mới · Cuộn chuột trên island**
  Cuộn chuột trên island để chỉnh âm lượng. Giữ Shift khi cuộn để chuyển bài.

- **Mới · Nút nhạc khi rê chuột**
  Rê chuột lên viên thuốc khi đang có nhạc thì hiện nút ⏮ ⏯ ⏭, bấm luôn không cần mở bảng.

- **Mới · Kéo để mở**
  Kéo island ra khỏi mép (kéo xuống khi ở mép trên, kéo lên khi ở taskbar) là bảng mở ra.

- **Cải thiện · Chớp mắt mượt hơn**
  Cú chớp giờ nhắm nhanh rồi mở chậm hơn, có độ êm ở hai đầu như mắt thật, và vẽ ở tần số quét màn hình thay vì giật theo khung hình nghỉ.

- **Cải thiện · Taskbar sáng**
  Trên taskbar màu sáng, chữ và icon của island chuyển sang màu tối cho dễ đọc.

---

## Phiên bản 0.9.0

**5 tháng 12, 2026**

Island ở mép trên giờ là một chiếc notch dính liền mép màn hình, và có đôi mắt biết chớp, biết nhìn theo chuột.

- **Mới · Dạng notch ở mép trên**
  Island không còn lơ lửng cách mép trên nữa mà dính liền vào mép màn hình, hai góc trên cong lõm vào mép như notch của laptop. Thông báo và bảng mở nở ra từ chính notch đó, góc dưới bo tròn dần khi mở.

- **Mới · Đôi mắt lúc nghỉ**
  Khi không phát nhạc, island hiện đôi mắt phát sáng cạnh đồng hồ. Mắt thỉnh thoảng chớp, liếc theo con trỏ chuột, và cười "^ ^" một lúc sau mỗi thông báo hay hoạt động.

- **Cải thiện · Nhạc tạm dừng thì island về lúc nghỉ**
  Sóng nhạc chỉ hiện khi đang phát. Tạm dừng nhạc thì island thu về cỡ nhỏ với đôi mắt và đồng hồ.

---

## Phiên bản 0.8.2

**5 tháng 12, 2026**

Island ở taskbar giờ hoà hẳn vào taskbar, kể cả khi taskbar đổi màu theo hình nền.

- **Cải thiện · Trong suốt trên taskbar**
  Viên thuốc và thông báo không còn tô một màu chung nữa. Nền của chúng trong suốt, nên bạn thấy chính taskbar thật phía sau, có hiệu ứng mờ và sắc màu theo hình nền. Chỉ còn chữ, icon và sóng nhạc như in trên taskbar. Vẫn bấm vào được như cũ.

- **Cải thiện · Mép bảng mở tự nhận màu bên cạnh**
  Island đọc màu taskbar dọc theo cả màn hình. Phần đáy của bảng mở lấy đúng màu taskbar ngay bên dưới từng cột, nên chỗ nối liền mạch cả khi taskbar đậm nhạt khác nhau từ trái sang phải.

- **Cải thiện · Chuyển chế độ vẫn thấy chấm trượt**
  Khi chuyển giữa taskbar và mép trên, chấm tròn dần chuyển sang đen lúc trượt đi, nên vẫn nhìn thấy nó chạy.

---

## Phiên bản 0.8.1

**5 tháng 12, 2026**

Bảng mở ở chế độ taskbar đẹp hơn, tan dần vào taskbar thay vì là một khối phẳng.

- **Cải thiện · Bảng mở tan dần vào taskbar**
  Bảng sáng nhẹ ở trên rồi nhạt dần đúng về màu taskbar ở chỗ nối, nên không còn đường ranh. Viền mảnh và bóng mờ cũng nhạt dần theo, bảng tách khỏi cửa sổ phía sau mà vẫn liền với taskbar.

- **Mới · Sáng lên khi rê chuột**
  Rê chuột lên island ở taskbar thì nó sáng nhẹ giống nút trên taskbar, để biết là bấm được.

---

## Phiên bản 0.8.0

**5 tháng 12, 2026**

Ở chế độ taskbar, island giờ hoà vào taskbar: không còn viên thuốc đen, bảng mở mọc thẳng lên từ taskbar.

- **Mới · Hoà vào taskbar**
  Island tự lấy màu của taskbar và vẽ bằng đúng màu đó. Đồng hồ, sóng nhạc và thông báo trông như nằm sẵn trên taskbar. Đổi hình nền làm taskbar đổi sắc thì island đổi theo sau vài giây.

- **Mới · Bảng mở liền với taskbar**
  Bấm vào island thì bảng 6 tab mọc lên từ taskbar thành một khối liền, chỗ nối bo cong vào taskbar, không còn khe hở hay bóng đổ.

- **Cải thiện · Bảng mở cũng tránh icon taskbar**
  Giống thông báo, bảng mở tự dịch sang bên nếu sắp che nút Start hay icon app.

Taskbar sáng (chế độ Light) vẫn dùng viên thuốc đen như cũ, vì chữ trên island là chữ trắng.

---

## Phiên bản 0.7.0

**5 tháng 12, 2026**

Ở chế độ taskbar, thông báo giãn sang ngang ngay trong taskbar và tự tránh các icon. Chuyển chế độ giờ có animation.

- **Cải thiện · Thông báo giãn sang ngang trong taskbar**
  Âm lượng, đổi tai nghe, sạc, tin nhắn… không bay lên nữa. Chúng giãn sang hai bên ngay trong taskbar, cao bằng viên thuốc, tin nhắn gọn trong một dòng, kèm vạch đếm ngược mảnh ở đáy.

- **Mới · Thông báo tự tránh icon taskbar**
  Khi thông báo rộng ra sắp đè lên nút Start, ô tìm kiếm, icon app hay khay hệ thống, island tự trượt sang khoảng trống bên cạnh, xong thì trượt về chỗ cũ.

- **Mới · Animation khi chuyển chế độ**
  Island co lại thành một chấm, trượt ra khỏi mép màn hình hiện tại rồi bật ra ở mép bên kia và nở lại thành viên thuốc.

- **Cải thiện · Nút chuyển ghi đúng nơi sẽ đến**
  Ở mép trên, nút trong tab Điều khiển nhanh ghi "Taskbar"; ở taskbar, nó ghi "Dynamic". Icon là một màn hình nhỏ vẽ sẵn chế độ đích.

---

## Phiên bản 0.6.0

**5 tháng 12, 2026**

Ở chế độ taskbar, thông báo giờ bay lên thành thẻ nổi phía trên taskbar, có đếm ngược.

- **Cải thiện · Thông báo dạng thẻ nổi**
  Ở chế độ taskbar, âm lượng, đổi tai nghe, thông báo tin nhắn… không còn phình ra đè lên taskbar. Chúng bật lên thành một thẻ nổi phía trên taskbar với góc bo, viền mảnh và bóng đổ nhẹ, rồi hạ về lại viên thuốc.

- **Mới · Vạch đếm ngược trên thẻ**
  Thẻ thông báo có một vạch mảnh ở đáy chạy dần về 0, cho biết khi nào thẻ tự tắt.

- **Cải thiện · Bảng mở nổi trên taskbar**
  Bấm vào island ở chế độ taskbar thì bảng 6 tab cũng nổi lên phía trên taskbar, không che các icon nữa.

---

## Phiên bản 0.5.0

**5 tháng 12, 2026**

Island giờ có thể nằm gọn trong taskbar và mở lên trên, chuyển qua lại với mép trên chỉ bằng một nút.

- **Mới · Chế độ taskbar**
  Island nằm trong khoảng trống của taskbar ở đáy màn hình, bấm vào thì bảng mở lên trên. Mọi thứ vẫn như cũ: nhạc, hoạt động, kéo sang ngang, giữ Ctrl để bấm xuyên qua.

- **Mới · Chuyển giữa mép trên và taskbar**
  Bấm nút Taskbar trong tab Điều khiển nhanh, hoặc chọn "Đặt island trong taskbar" trong menu khay. Mỗi chế độ nhớ vị trí riêng của nó.

---

## Phiên bản 0.4.0

**5 tháng 12, 2026**

Pin tai nghe, chuột, bàn phím Bluetooth ngay trên island, chọn màn hình cho island, và bỏ thanh thông số khi chơi game.

- **Mới · Pin thiết bị Bluetooth**
  Tab Chính hiện pin của tai nghe, chuột, bàn phím Bluetooth đang kết nối, máy yếu nhất đứng đầu. Dưới 20 % thì island nhắc một lần, sạc lại rồi mới nhắc tiếp.

- **Mới · Chọn màn hình cho island**
  Dùng nhiều màn hình thì vào menu khay → Màn hình để chọn island nằm ở đâu. Thanh độ sáng và việc tự ẩn khi có app toàn màn hình đi theo đúng màn hình đó. Rút màn hình ra thì island về màn hình chính.

- **Cải thiện · Bỏ thanh thông số khi chơi game**
  Thanh % CPU, GPU, RAM đã được gỡ bỏ. Khi chơi game, island chỉ đơn giản là ẩn hẳn, app nhẹ hơn vì không còn đo thông số chạy nền.

---

## Phiên bản 0.3.0

**5 tháng 12, 2026**

Island tự ẩn khi bạn chơi game, kể cả game chạy dạng cửa sổ.

- **Mới · Tự ẩn khi chơi game**
  Khi bạn đang chơi game, island ẩn hẳn để không che màn hình và không hiện thông báo giữa trận. Alt+Tab ra ngoài là island hiện lại.

- **Mới · Nhận ra game chạy dạng cửa sổ**
  Island biết bạn đang chơi game cả khi game không toàn màn hình, dựa vào danh sách game Windows Game Bar đã ghi nhận và thư viện Steam.

- **Cải thiện · Thanh CPU/GPU thành tuỳ chọn**
  Thanh % CPU, GPU, RAM khi chơi game giờ tắt sẵn. Muốn xem thì bật "Hiện thanh CPU/GPU khi chơi game" trong menu khay.

---

## Phiên bản 0.2.0

**5 tháng 12, 2026**

Kéo island sang ngang, giữ Ctrl để bấm xuyên qua, ẩn khỏi ảnh chụp, tab Điều khiển nhanh gọn hơn, và chỉnh độ sáng không còn bị rớt lệnh.

- **Mới · Kéo island sang ngang**
  Nhấn giữ viên thuốc rồi kéo dọc mép trên nếu nó che tab hay nút của ứng dụng khác. Vị trí được nhớ sau khi khởi động lại; thả gần giữa sẽ tự về giữa.

- **Mới · Giữ Ctrl để bấm xuyên qua**
  Đưa chuột lên island rồi giữ Ctrl: island mờ đi và mọi cú bấm đi xuống cửa sổ phía sau, như tab trình duyệt hay nút đóng. Đưa chuột ra chỗ khác thì island hiện lại.

- **Mới · Không lọt vào ảnh chụp và chia sẻ màn hình**
  Island bị loại khỏi ảnh chụp màn hình, video quay và buổi chia sẻ màn hình (Windows 10 2004 trở lên). Thứ bạn gửi đi chỉ có nội dung của bạn.

- **Cải thiện · Tab Điều khiển nhanh gọn hơn**
  Âm lượng và Độ sáng giờ là nút tròn, xếp chung lưới với Mic, Tối, Chụp, Quay. Bấm vào nút thì thanh kéo mới hiện ra, bấm lại thì ẩn. Lưới còn chỗ trống cho các nút sau này.

- **Sửa lỗi · Màn hình tối đi sau khi kéo thanh độ sáng**
  Kéo nhanh thanh độ sáng có thể làm màn hình bỏ lỡ lệnh cuối, nên màn hình tối hơn số % đang hiện. Giờ các lệnh được gửi cách nhau và island kiểm tra lại giá trị sau khi bạn thả chuột.

- **Sửa lỗi · Thanh độ sáng biến mất**
  Một lần đọc độ sáng lỗi không còn làm thanh độ sáng đổi thành dòng "Màn hình không hỗ trợ chỉnh sáng".

---

## Phiên bản 0.1.0

**5 tháng 12, 2026**

Bấm vào island để mở bảng 6 tab: nhạc có lời, thời tiết và lịch, điều khiển nhanh, clipboard, kệ file, điện thoại làm remote.

- **Mới · Bảng 6 tab**
  Bấm vào island để mở bảng có các tab Chính, Thời tiết, Điều khiển nhanh, Clipboard, Kệ file và Điện thoại. Bấm ra ngoài thì thu lại.

- **Mới · Lời bài hát**
  Lời bài hát đồng bộ chạy theo nhạc ở tab Chính, lấy từ LRCLIB.

- **Mới · Thời tiết và lịch**
  Nhiệt độ, trời, cao và thấp trong ngày theo thành phố của bạn, cùng lịch tháng bắt đầu từ thứ hai.

- **Mới · Điều khiển nhanh**
  Âm lượng, độ sáng màn hình rời (DDC/CI), tắt mic, chế độ tối, chụp màn hình và quay màn hình.

- **Mới · Lịch sử clipboard**
  7 đoạn chữ copy gần nhất, bấm để copy lại. Chỉ giữ trong RAM và bỏ qua nội dung của trình quản lý mật khẩu.

- **Mới · Kệ file**
  Thả file vào island để giữ tạm, rồi kéo ra Explorer, Discord hay trình duyệt.

- **Mới · Điện thoại làm remote**
  Quét QR khi chung Wi‑Fi: bàn di chuột, ô gõ chữ có tiếng Việt, phím tắt, nút nhạc, và tải file trên kệ.

- **Mới · Viên thuốc cuộc gọi**
  Khi có app dùng mic, island hiện nút tắt mic và thời gian đã gọi.

- **Mới · Thanh thông số khi chơi game**
  Khi chơi game toàn màn hình, island thu thành thanh nhỏ hiện % CPU, GPU, RAM, chuột bấm xuyên qua được.

- **Mới · Tiếng Anh và tiếng Việt**
  Mặc định theo ngôn ngữ Windows, đổi trong menu khay.

---

## Phiên bản 0.1.0-alpha.1

**5 tháng 12, 2026**

Phiên bản đầu tiên cho Windows.

- **Mới · Island ở mép trên màn hình**
  Viên thuốc đen hiện đồng hồ và sóng nhạc, giãn ra bằng chuyển động lò xo.

- **Mới · Tự giãn ra khi có hoạt động**
  Âm lượng, đổi loa hoặc tai nghe, USB, sạc, Caps Lock, đổi bàn phím, thông báo Windows, và V/E của MingKey.

- **Mới · Icon khay và bộ cài**
  Bấm trái để ẩn hoặc hiện island, bấm phải để mở menu. Bộ cài không cần quyền admin.
