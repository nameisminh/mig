# Rust Dynamic Island (alpha)

> ⚠️ **Bản alpha để test.** Có thể còn lỗi, giao diện và tính năng sẽ còn thay đổi.

Một "Dynamic Island" kiểu iPhone cho **Windows**, viết bằng Rust. Nằm ở giữa mép trên màn hình, nhẹ (~18 MB RAM, ~0% CPU khi nghỉ).

## Tính năng

- **Thu gọn:** viên thuốc màu đen hiện đồng hồ. Khi đang phát nhạc thì có thêm thanh sóng nhạc.
- **Bấm vào:** nở ra thành hình vuông bo góc, có giờ, thứ/ngày, % pin (nếu là laptop), tên bài, ca sĩ và các nút ⏮ ⏯ ⏭.
- **Bấm lần nữa** hoặc bấm ra ngoài: thu lại.
- Nhận nhạc từ mọi app hỗ trợ điều khiển media của Windows: Spotify, YouTube trên trình duyệt, VLC…
- Animation lò xo chạy theo tần số quét của màn hình.
- Phần ngoài island trong suốt và click xuyên qua được.

## Cài đặt

1. Tải `DynamicIsland-Setup.exe` ở trang [Releases](../../releases).
2. Chạy file setup. Không cần quyền admin.
   - File chưa được ký số nên Windows có thể hiện **"Windows protected your PC"**. Bấm **More info → Run anyway**.
3. Tùy chọn trong bộ cài: tự chạy khi mở máy (bật sẵn), tạo shortcut ngoài Desktop.

Gỡ cài đặt: **Settings → Apps → Dynamic Island → Uninstall**.

## Yêu cầu

- Windows 10/11, 64-bit.

## Build từ mã nguồn

Cần [Rust](https://rustup.rs) và, nếu muốn build bộ cài, [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
cargo build --release
# chạy thử
.\target\release\rust-dynamic-island.exe
# build bộ cài -> installer\Output\DynamicIsland-Setup.exe
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\setup.iss
```

## Cách hoạt động

- Cửa sổ Win32 layered (`UpdateLayeredWindow`): trong suốt theo từng pixel, click xuyên qua vùng trống.
- Vẽ bằng CPU với [`tiny-skia`](https://github.com/RazrFalcon/tiny-skia), chữ vẽ bằng [`ab_glyph`](https://github.com/alexheretic/ab-glyph). Không dùng GPU hay thư viện giao diện.
- Thông tin nhạc lấy từ Global System Media Transport Controls của Windows, qua crate [`windows`](https://github.com/microsoft/windows-rs).

| File | Nội dung |
|---|---|
| `src/main.rs` | Cửa sổ, vòng lặp khung hình, animation, layout |
| `src/draw.rs` | Canvas: hình, chữ |
| `src/sys.rs` | Giờ, pin, nhạc, chuột |
| `installer/setup.iss` | Script bộ cài Inno Setup |

## Góp ý / báo lỗi

Mở [Issue](../../issues) kèm ảnh chụp màn hình, phiên bản Windows và độ phân giải / scale màn hình.
