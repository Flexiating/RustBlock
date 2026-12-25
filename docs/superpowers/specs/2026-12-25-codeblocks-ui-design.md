# Thiết kế giao diện mới của RustBlock

> Bản nháp ngày 25/12/2026, chờ chủ dự án duyệt. Khi được duyệt, bản này thay phần bố cục, phím tắt và cài đặt trong [docs/design.md](../../design.md).

RustBlock đổi từ bố cục kiểu VS Code sang bố cục, tên gọi, phím tắt và cài đặt của Code::Blocks, nhưng mang màu, chữ và logo của Minhfxb CP. Hình các màn hình nằm trong [bản mẫu](https://claude.ai/artifact/HJhMGy7bZi2znkuZBKvd9b), kiểu C.

## Mục đích

Học sinh Việt Nam quen Code::Blocks vì kỳ thi VOI dùng phần mềm đó. Mở RustBlock lên, các em phải dùng được ngay, và luyện ở đây thì vào phòng thi không bỡ ngỡ.

**Cần đạt**

- Người quen Code::Blocks tìm được Build, Run, Debug và cài đặt trình biên dịch mà không cần hướng dẫn.
- Nhìn vào biết ngay đây là sản phẩm của Minhfxb, không phải bản sao của Code::Blocks.
- Giữ đủ những gì đang có: test mẫu, `.INP`/`.OUT`, debug, Python, nền tối và sáng, hai ngôn ngữ, khôi phục file chưa lưu.
- Thêm trình vẽ đồ thị giống trên site.
- Vẫn nhẹ như bản hiện tại trên máy yếu.

**Không làm lần này**

- Project và workspace (`.cbp`). RustBlock chỉ mở từng file.
- Kết nối với site: đăng nhập, nộp bài, thi.
- Kéo thả khung sang chỗ khác, plugin, và các menu Project, Fortran, wxSmith, DoxyBlocks.
- Cửa sổ đen riêng khi chạy chương trình.

**Coi như thất bại nếu** người quen Code::Blocks phải đi tìm nút Run, hoặc app khởi động và gõ chậm hơn bản 0.1.0.

## Cách làm đã chọn

| Cách | Được gì, mất gì | Kết quả |
| --- | --- | --- |
| A: màu Minhfxb, nút đơn sắc | Giống site nhất, nhưng khó nhận ra nút bằng màu | Không chọn |
| B: kiểu cổ điển | Gần Code::Blocks nhất, kể cả màu code, nhưng ít chất Minhfxb | Không chọn |
| C: màu Minhfxb, nút có màu | Tìm nút theo chỗ và màu như Code::Blocks, tổng thể vẫn là Minhfxb | Cropy chọn 25/12/2026 |

Phần xử lý bên dưới (biên dịch, chạy, test, debug) được giữ lại và chỉ thêm vài khả năng nêu ở dưới. Phần hiển thị được sắp xếp lại.

## Cửa sổ chính

| Khu vực | Có gì |
| --- | --- |
| Thanh menu | File, Edit, View, Search, Build, Debug, Tools, Settings, Help. Có cả trên Windows, nơi bản hiện tại chưa có |
| Thanh công cụ | File, sửa, tìm, rồi Build, Run, Build and run, Rebuild, Abort, ô chọn phiên bản C++ và mức tối ưu, rồi các nút debug, Test mẫu, Graph editor, đổi nền |
| Management, bên trái | Thẻ Files là thư mục đang mở. Thẻ Open files là các file đang mở |
| Giữa | Các thẻ file. Bấm cạnh số dòng để đặt breakpoint |
| Test mẫu, bên phải | Như hiện nay. Khi debug, chỗ này hiện Watches, debug xong thì trở lại |
| Logs & others, bên dưới | Build log, Build messages, Program, Search results, Debugger |
| Thanh trạng thái | Đường dẫn, loại file, kiểu xuống dòng, bảng mã, vị trí con trỏ, và logo Minhfxb CP |

- **Build log** in lệnh biên dịch và kết quả theo lối viết của Code::Blocks. **Build messages** liệt kê lỗi, bấm vào thì tới dòng lỗi.
- **Program** là nơi chương trình chạy và nhận dữ liệu gõ vào. Khi xong, nó in `Process returned 0 (0x0)   execution time : 0.012 s`.
- **Màu nút:** Build vàng, Run xanh lá, debug và Abort đỏ, các nút còn lại xanh dương hoặc màu chữ. Màu cam của Minhfxb dành cho thẻ đang chọn và nút chính trong mỗi khung.
- **Khung** đổi được độ rộng và ẩn được. RustBlock nhớ lại cho lần sau.
- **Trang Start here** hiện khi không có file nào mở: logo lớn, tạo file, mở file, vẽ đồ thị và các file gần đây.
- **Màn hình nhỏ:** ở 1366×768 mọi nút trên thanh công cụ vẫn phải thấy được. Hẹp hơn nữa thì các nút cuối vào một menu.

## Tên gọi và phím tắt

Menu, nút và cài đặt lấy từ Code::Blocks giữ tên tiếng Anh ở cả hai ngôn ngữ, để khớp với phòng thi. Lời giải thích khi rê chuột, thông báo và phần riêng của RustBlock theo ngôn ngữ đã chọn, mặc định là tiếng Việt.

| Việc | Hiện nay | Bản mới |
| --- | --- | --- |
| Build and run / Build | F9 / Ctrl+F9 | Giữ nguyên |
| Run, không biên dịch lại | Chưa có | Ctrl+F10 |
| Rebuild | Chưa có | Ctrl+F11 |
| Debug / dòng kế / vào hàm | F8 / F7 / Shift+F7 | Giữ nguyên |
| Ra khỏi hàm | Ctrl+F7 | Ctrl+Shift+F7 |
| Chạy tới con trỏ | Chưa có | F4 |
| Breakpoint | F5 | Giữ nguyên |
| Thay thế | Ctrl+H | Ctrl+R |
| Ghi chú dòng / bỏ ghi chú | Ctrl+/ | Ctrl+Shift+C / Ctrl+Shift+X, giữ thêm Ctrl+/ |
| Nhân đôi dòng | Chưa có | Ctrl+D |
| Tìm trong các file | Chưa có | Ctrl+Shift+F |
| Lưu tất cả | Chưa có | Ctrl+Shift+S |
| Save as | Ctrl+Shift+S | Chỉ có trong menu File |
| Ẩn hiện Logs / Management | Ctrl+J / Ctrl+B | F2 / Shift+F2 |
| Test mẫu / chạy hết test | Ctrl+T / Ctrl+Shift+T | Giữ nguyên |

Trên Mac, Cmd thay cho Ctrl. Phím nào macOS đã dùng thì giữ phím hiện nay. Bảng phím dựa trên [wiki của Code::Blocks](https://wiki.codeblocks.org/index.php/Keyboard_Shortcuts).

## Cài đặt

Menu Settings mở một hộp thoại có các mục bên trái. Thay đổi chỉ có hiệu lực khi bấm OK, Cancel thì bỏ hết, giống Code::Blocks. Cài đặt của bản 0.1.0 được giữ lại.

| Mục | Có gì |
| --- | --- |
| Compiler | Compiler Flags là các ô chọn `-std`, cảnh báo và tối ưu. Other compiler options và #defines để gõ thêm. Linker settings có bộ nhớ stack. Toolchain executables để chọn trình biên dịch. Luôn hiện cả lệnh biên dịch |
| Editor | Cỡ chữ của code |
| Debugger | Chọn chương trình debug, mặc định là tự tìm |
| Test mẫu | Giới hạn thời gian |
| Environment | Ngôn ngữ, nền tối hoặc sáng |

- Mỗi nhóm `-std` và tối ưu chỉ chọn được một ô. Chọn ô khác thì ô cũ tự bỏ.
- Mặc định giữ như hiện nay: C++17, `-O2`, `-Wall`, stack 128 MB, nền tối.

## Debug

- Các nút debug sáng lên trên thanh công cụ khi chương trình đang tạm dừng.
- Watches có ba nhóm: Function arguments, Locals, và Watches do người dùng gõ thêm, ví dụ `d[u]`. Biến toàn cục hiện nay vẫn xem được trong một nhóm riêng.
- Danh sách hàm đang gọi nằm ở thẻ Debugger bên dưới.
- Hai khả năng mới là chạy tới con trỏ và xem biểu thức tự gõ. Cả hai phải chạy được trên Windows và Mac.
- Khi debug lần đầu, app ghi một dòng trong thẻ Debugger: Code::Blocks thật cần tạo project mới debug được. Dòng này chỉ hiện một lần.

## Graph editor

Mở từ menu Tools hoặc thanh công cụ, thành một thẻ cạnh các file. Phần này được viết lại bằng Rust và chạy không cần mạng, vì app không nhúng trang web.

- **Giống trên site:** năm công cụ di chuyển, thêm đỉnh, nối cạnh, tô màu, xoá; danh sách cạnh sửa hai chiều; trọng số đỉnh và cạnh; có hướng; ba kiểu sắp xếp; tạo ngẫu nhiên; hoàn tác; xuất PNG và SVG.
- **Sáu thuật toán từng bước:** BFS, DFS, Dijkstra, Kruskal, sắp xếp topo, khớp và cầu.
- **Giới hạn như site:** 200 đỉnh, 1.000 cạnh, tên đỉnh 12 ký tự.
- **Riêng trong RustBlock:** lấy đồ thị từ dữ liệu vào của một test mẫu, và lưu đồ thị thành test mẫu mới.
- **Liên kết chia sẻ** dùng cùng định dạng với site, nên dán qua lại được. App chỉ chép và đọc liên kết, không gửi gì lên mạng.
- Bản vẽ cuối được lưu trên máy. Tự sắp xếp phải dừng hẳn khi đã ổn định, để máy yếu không chạy mãi.

## Dấu ấn Minhfxb

- Logo quả địa cầu ở thanh tiêu đề, trang Start here, biểu tượng app và góc phải thanh trạng thái.
- Màu và font IBM Plex lấy từ site, kể cả màu code.
- Không dùng tên, logo hay hình nút của Code::Blocks. Hình nút lấy từ bộ Lucide đang dùng, tô màu lại.
- Mục About ghi rõ RustBlock là của Minhfxb CP và không thuộc dự án Code::Blocks.

## Giới hạn phải giữ

- Đo trước và sau trên cùng máy, cùng file 5.000 dòng. Thời gian mở và gõ không được chậm hơn rõ rệt so với 0.1.0.
- Bộ nhớ mục tiêu vẫn dưới 150 MB. Trên Mac không dùng card đồ họa, bản cũ đã đo được 193 MB, nên bản mới không được tăng đáng kể.
- Biên dịch, tìm trong nhiều file và tính đồ thị không được làm đứng cửa sổ.
- Gõ tiếng Việt, file chưa lưu và test mẫu cũ phải còn nguyên.

## Thứ tự làm

1. **Khung mới:** menu, thanh công cụ, Management, Logs, thanh trạng thái, Start here, phím tắt. Xong bước này app dùng được hằng ngày.
2. **Cài đặt và debug:** hộp thoại Settings, Watches, chạy tới con trỏ, tìm trong các file.
3. **Graph editor.**
4. **Đóng gói bản 0.2.0** cho Windows và Mac, sau khi bạn dùng thử.

Mỗi bước có bản chạy thử trên Windows và ảnh chụp để bạn xem.

## Những chỗ mình tự quyết

Bạn chưa nói về các điểm này, nên hãy sửa nếu không hợp:

- Menu và cài đặt giữ tiếng Anh.
- Chương trình chạy trong thẻ Program, không mở cửa sổ đen.
- Nền tối là mặc định.
- Cài đặt cần bấm OK mới có hiệu lực, thay vì đổi ngay như hiện nay.
- Thêm tìm trong các file và dòng nhắc về project khi debug.

**Còn cần bạn cho biết:** địa chỉ chính thức của site để tạo liên kết đồ thị. Trong mã nguồn mình chỉ thấy địa chỉ bản thử. Chưa có địa chỉ thì các phần khác vẫn làm được.

Cấu trúc mã, cách vẽ menu và thư viện để người làm quyết định.
