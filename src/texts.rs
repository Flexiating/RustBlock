//! Every text of the interface. A text without both languages does not compile.

use rustblock_core::settings::UiLanguage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    vi: &'static str,
    en: &'static str,
}

impl Text {
    pub fn get(self, language: UiLanguage) -> &'static str {
        match language {
            UiLanguage::Vietnamese => self.vi,
            UiLanguage::English => self.en,
        }
    }
}

/// Puts `values` in place of each `{}`.
pub fn fill(text: &str, values: &[&str]) -> String {
    let mut out = String::new();
    let mut values = values.iter();
    for (i, part) in text.split("{}").enumerate() {
        if i > 0 {
            out.push_str(values.next().unwrap_or(&""));
        }
        out.push_str(part);
    }
    out
}

macro_rules! texts {
    ($($name:ident: $vi:literal, $en:literal;)*) => {
        $(pub const $name: Text = Text { vi: $vi, en: $en };)*
        #[cfg(test)]
        const ALL: &[Text] = &[$($name),*];
    };
}

texts! {
    // Commands
    NEW_FILE: "Tệp mới", "New file";
    OPEN_FILE: "Mở tệp", "Open file";
    OPEN_FOLDER: "Mở thư mục", "Open folder";
    SAVE: "Lưu", "Save";
    SAVE_AS: "Lưu thành", "Save as";
    CLOSE_TAB: "Đóng tệp", "Close file";
    NEXT_TAB: "Tệp kế tiếp", "Next file";
    PREVIOUS_TAB: "Tệp trước", "Previous file";
    QUICK_OPEN: "Mở tệp theo tên", "Open file by name";
    GO_TO_LINE: "Đi tới dòng", "Go to line";
    FIND: "Tìm", "Find";
    REPLACE: "Thay thế", "Replace";
    FIND_NEXT: "Kết quả kế tiếp", "Next match";
    FIND_PREVIOUS: "Kết quả trước", "Previous match";
    COMMENT: "Bật hoặc tắt chú thích", "Toggle comment";
    RUN: "Chạy", "Run";
    BUILD: "Chỉ biên dịch", "Compile only";
    STOP: "Dừng", "Stop";
    TEST_ALL: "Chạy mọi test", "Run all tests";
    TESTS: "Test mẫu", "Sample tests";
    DEBUG_GO: "Gỡ lỗi, chạy tiếp", "Debug, continue";
    STEP_OVER: "Dòng kế tiếp", "Next line";
    STEP_INTO: "Vào trong hàm", "Step into";
    STEP_OUT: "Ra khỏi hàm", "Step out";
    BREAKPOINT: "Đặt hoặc bỏ điểm dừng", "Toggle breakpoint";
    SIDEBAR: "Danh sách tệp", "File list";
    PANEL: "Bảng kết quả", "Results panel";
    SETTINGS: "Cài đặt", "Settings";
    ZOOM_IN: "Phóng to chữ", "Larger text";
    ZOOM_OUT: "Thu nhỏ chữ", "Smaller text";
    QUIT: "Thoát RustBlock", "Quit RustBlock";
    MENU_FILE: "Tệp", "File";
    MENU_EDIT: "Sửa", "Edit";
    MENU_VIEW: "Hiển thị", "View";
    MENU_RUN: "Chạy", "Run";

    // Files
    FILES: "Tệp", "Files";
    NO_FOLDER: "Mở một thư mục để thấy các tệp trong đó", "Open a folder to see its files";
    UNTITLED: "Chưa đặt tên {}", "Untitled {}";
    CLOSE: "Đóng", "Close";
    CANCEL: "Hủy", "Cancel";
    DONT_SAVE: "Không lưu", "Don’t save";
    OVERWRITE: "Ghi đè", "Overwrite";
    RELOAD: "Lấy bản trên đĩa", "Use the one on disk";
    UNSAVED_TITLE: "Lưu thay đổi của {}?", "Save the changes to {}?";
    UNSAVED_BODY: "Nếu không lưu, các thay đổi sẽ mất", "Your changes are lost if you don’t save them";
    CHANGED_TITLE: "{} đã bị chương trình khác thay đổi", "Another program changed {}";
    CHANGED_BODY: "Ghi đè sẽ xóa thay đổi đó. Lấy bản trên đĩa sẽ bỏ những gì bạn vừa sửa.", "Overwriting removes that change. Using the one on disk drops your edits.";
    SAVE_FAILED: "Không lưu được {}", "Could not save {}";
    OPEN_FAILED: "Không mở được {}", "Could not open {}";
    NOT_TEXT: "Tệp này không phải văn bản UTF-8, nên lưu lại sẽ làm hỏng tệp", "This file is not UTF-8 text, so saving it would damage it";
    TOO_LARGE: "Tệp lớn hơn 5 MB", "The file is larger than 5 MB";
    RECOVERED: "Đã khôi phục các thay đổi chưa lưu", "Unsaved changes were restored";

    // Welcome
    TAGLINE: "Viết và chạy C++, Python", "Write and run C++ and Python";

    // Quick open
    QUICK_OPEN_HINT: "Tên tệp, hoặc : và số dòng", "File name, or : and a line number";
    NO_FILE_FOUND: "Không có tệp nào khớp", "No file matches";

    // Find
    NO_MATCH: "Không thấy", "No match";
    MATCHES: "{} trên {}", "{} of {}";
    MATCH_CASE: "Phân biệt chữ hoa", "Match case";
    REPLACE_WITH: "Thay bằng", "Replace with";
    REPLACE_ONE: "Thay", "Replace";
    REPLACE_ALL: "Thay tất cả", "Replace all";

    // Results
    PROBLEMS: "Lỗi", "Problems";
    OUTPUT: "Kết quả chạy", "Output";
    NO_PROBLEMS: "Không có lỗi nào", "No problems";
    COPY: "Chép", "Copy";
    BUILDING: "Đang biên dịch", "Compiling";
    RUNNING: "Đang chạy, có thể gõ dữ liệu vào đây", "Running, you can type input here";
    BUILT: "Biên dịch xong", "Compiled";
    BUILD_FAILED: "Biên dịch lỗi", "Did not compile";
    STOPPED: "Đã dừng sau {} giây", "Stopped after {} s";
    FINISHED: "Chạy xong sau {} giây, mã thoát {}", "Finished in {} s, exit code {}";
    CRASHED_AFTER: "{} ({} giây)", "{} ({} s)";
    CRASH_MEMORY: "Truy cập sai vùng nhớ, hoặc đệ quy quá sâu", "Wrong memory access, or recursion too deep";
    CRASH_STACK: "Tràn stack, thường do đệ quy quá sâu", "Stack overflow, usually from deep recursion";
    CRASH_DIVISION: "Chia cho 0", "Division by zero";
    CRASH_ABORT: "Chương trình tự hủy, thường do exception hoặc assert", "Program aborted, usually an exception or assert";
    CRASH_TRAP: "Chia cho 0, hoặc một hàm thiếu return", "Division by zero, or a function without its return";
    CRASH_LIBRARY: "Thiếu thư viện của trình biên dịch", "A library of the compiler is missing";
    OUTPUT_CUT: "(chỉ giữ 5000 dòng cuối)", "(only the last 5000 lines are kept)";
    PB_DS: "Trình biên dịch của Apple không có ext/pb_ds", "Apple’s compiler does not have ext/pb_ds";

    TESTING: "Đang chạy test", "Running tests";
    TESTED: "Đúng {} trên {} test", "{} of {} tests passed";
    PAUSED: "Tạm dừng", "Paused";

    // Tests
    ADD_TEST: "Thêm test", "Add test";
    NO_TESTS: "Thêm dữ liệu vào và đáp án mẫu của đề, rồi chạy tất cả cùng lúc", "Add the sample inputs and answers of a problem, then run them all at once";
    TEST_NAME: "Test {}", "Test {}";
    KEYBOARD: "Bàn phím", "Keyboard";
    USE_FILES: "Tệp", "Files";
    BAD_NAMES: "Hai tên phải khác nhau và không có dấu / hay \\", "The two names must differ and have no / or \\";
    TEST_INPUT: "Dữ liệu vào", "Input";
    TEST_ANSWER: "Đáp án", "Expected answer";
    TEST_OUTPUT: "Chương trình in ra", "Program output";
    TEST_ERRORS: "Thông báo lỗi", "Error messages";
    RUN_TEST: "Chạy test này", "Run this test";
    DEBUG_TEST: "Gỡ lỗi với test này", "Debug with this test";
    DELETE: "Xóa", "Delete";
    DELETE_TEST_TITLE: "Xóa test {}?", "Delete test {}?";
    DELETE_TEST_BODY: "Dữ liệu vào và đáp án của test này sẽ mất", "Its input and expected answer are lost";
    TESTS_NOT_SAVED: "Không lưu được test", "Could not save the tests";
    WAITING: "Đang chờ", "Waiting";
    TEST_RUNS: "Đang chạy", "Running";
    PASSED: "Đúng", "Passed";
    WRONG: "Sai kết quả", "Wrong answer";
    RAN: "Đã chạy", "Ran";
    NO_FILE: "Không có tệp ra", "No output file";
    NO_FILE_NAMED: "Chương trình không tạo tệp {}", "The program did not write {}";
    TOO_SLOW: "Quá thời gian", "Too slow";
    CRASHED: "Lỗi khi chạy", "Crashed";
    BAD_EXIT: "Mã thoát {}", "Exit code {}";
    TOO_MUCH: "In ra quá nhiều", "Too much output";
    TEST_STOPPED: "Đã dừng", "Stopped";
    TEST_FAILED: "Không chạy được", "Could not run";
    DIFFERENT: "Từ thứ {}: cần {}, nhận được {}", "Word {}: expected {}, got {}";
    MISSING_WORD: "Thiếu từ thứ {}: {}", "Word {} is missing: {}";
    EXTRA_WORD: "Thừa từ thứ {}: {}", "Word {} is too much: {}";
    CUT: "(chỉ hiện phần đầu)", "(only the start is shown)";

    // Debugger
    DEBUG: "Gỡ lỗi", "Debug";
    DEBUG_HINT: "Bấm vào lề trái của một dòng để đặt điểm dừng, rồi nhấn F8", "Click left of a line to set a breakpoint, then press F8";
    DEBUG_RUNNING: "Chương trình đang chạy", "The program is running";
    LOCALS: "Biến trong hàm", "Local variables";
    GLOBALS: "Biến toàn cục", "Global variables";
    NO_VARIABLES: "Không có biến nào ở đây", "No variables here";
    CALLS: "Các hàm đang gọi", "Calls";
    DEBUG_CPP_TITLE: "Chỉ gỡ lỗi được C++", "Only C++ can be debugged";
    DEBUG_CPP_BODY: "Với Python, hãy dùng print để xem giá trị của biến", "With Python, use print to see the values of variables";
    DEBUG_FAILED: "Trình gỡ lỗi không chạy được", "The debugger did not work";
    NO_DEBUGGER_TITLE: "Không tìm thấy trình gỡ lỗi", "No debugger found";
    NO_DEBUGGER_BODY: "Trình biên dịch đang dùng không có GDB đi kèm", "The compiler in use comes without GDB";
    NO_DEBUGGER_APPLE: "Cập nhật bộ công cụ dòng lệnh của Apple trong Cài đặt phần mềm", "Update Apple’s command line tools in Software Update";

    // Problems before running
    CANT_RUN_TITLE: "Không chạy được loại tệp này", "This kind of file can’t run";
    CANT_RUN_BODY: "Lưu tệp với đuôi .cpp hoặc .py", "Save the file with a name that ends in .cpp or .py";
    START_FAILED: "Không chạy được chương trình", "Could not start the program";
    NO_COMPILER_TITLE: "Chưa có trình biên dịch C++", "No C++ compiler found";
    NO_COMPILER_BODY: "Chọn trình biên dịch trong Cài đặt", "Choose a compiler in Settings";
    NO_COMPILER_APPLE: "Mac cần bộ công cụ dòng lệnh miễn phí của Apple để chạy C++", "C++ on Mac needs Apple’s free command line tools";
    INSTALL: "Cài đặt công cụ", "Install the tools";
    NO_PYTHON_TITLE: "Chưa có Python 3", "Python 3 not found";
    NO_PYTHON_BODY: "Tải Python 3 từ python.org rồi chạy lại", "Download Python 3 from python.org, then run again";
    DOWNLOAD: "Mở trang tải", "Open the download page";

    // Settings
    SET_CPP: "Biên dịch C++", "Compiling C++";
    SET_STANDARD: "Phiên bản C++", "C++ version";
    SET_OPTIMISATION: "Tối ưu", "Optimisation";
    SET_WARNINGS: "Cảnh báo", "Warnings";
    SET_STACK: "Bộ nhớ stack (MB)", "Stack memory (MB)";
    SET_LIMIT: "Giới hạn mỗi test (giây)", "Limit for a test (seconds)";
    SET_EXTRA: "Tùy chọn thêm", "Extra options";
    SET_COMPILER: "Trình biên dịch", "Compiler";
    SET_COMPILER_DEFAULT: "Tự chọn", "Automatic";
    SET_COMPILER_OTHER: "Chọn tệp khác", "Choose another";
    SET_COMMAND: "Lệnh biên dịch", "Compile command";
    SET_DEFAULTS: "Về mặc định", "Restore defaults";
    SET_LOOK: "Giao diện", "Appearance";
    SET_THEME: "Nền", "Theme";
    DARK: "Tối", "Dark";
    LIGHT: "Sáng", "Light";
    SET_LANGUAGE: "Ngôn ngữ", "Language";
    SET_FONT_SIZE: "Cỡ chữ của code", "Code text size";

    // Status bar
    POSITION: "Dòng {}, cột {}", "Ln {}, Col {}";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_say_something_with_the_same_blanks() {
        for text in ALL {
            assert!(!text.vi.trim().is_empty() && !text.en.trim().is_empty(), "{text:?}");
            assert_eq!(text.vi.matches("{}").count(), text.en.matches("{}").count(), "{text:?}");
        }
    }

    #[test]
    fn fills_blanks_in_order() {
        assert_eq!(fill("{} trên {}", &["1", "2"]), "1 trên 2");
        assert_eq!(fill("a", &["1"]), "a");
    }
}
