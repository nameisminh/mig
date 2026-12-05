# Có gì mới

Từng phiên bản của mig cho Windows. Bản mới nhất ở trên cùng.

Mỗi thay đổi có một nhãn:

- **Mới:** tính năng mới.
- **Cải thiện:** tính năng cũ dùng tốt hơn.
- **Sửa lỗi:** sửa một lỗi.

---

## Phiên bản 0.14.0 · Mới nhất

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
  Island lấy vị trí từ dịch vụ định vị của Windows (Wi-Fi, GPS), chính xác tới phường, xã thay vì chỉ đoán thành phố theo địa chỉ IP. Tên nơi bạn ở hiện ở tab Thời tiết, ví dụ "Phù Liễn". Nếu bạn tắt định vị trong Windows, island quay về đoán theo IP như trước.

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
