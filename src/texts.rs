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
    // Menus. What Code::Blocks has is called the same in both languages.
    MENU_APP: "RustBlock", "RustBlock";
    MENU_FILE: "File", "File";
    MENU_EDIT: "Edit", "Edit";
    MENU_VIEW: "View", "View";
    MENU_SEARCH: "Search", "Search";
    MENU_BUILD: "Build", "Build";
    MENU_DEBUG: "Debug", "Debug";
    MENU_TOOLS: "Tools", "Tools";
    MENU_SETTINGS: "Settings", "Settings";
    MENU_HELP: "Help", "Help";
    M_NEW: "New file", "New file";
    M_OPEN: "Open...", "Open...";
    M_OPEN_FOLDER: "Open folder...", "Open folder...";
    M_RECENT: "Recent files", "Recent files";
    M_SAVE: "Save file", "Save file";
    M_SAVE_AS: "Save file as...", "Save file as...";
    M_SAVE_ALL: "Save all files", "Save all files";
    M_CLOSE: "Close file", "Close file";
    M_QUIT: "Quit", "Quit";
    M_UNDO: "Undo", "Undo";
    M_REDO: "Redo", "Redo";
    M_CUT: "Cut", "Cut";
    M_COPY: "Copy", "Copy";
    M_PASTE: "Paste", "Paste";
    M_SELECT_ALL: "Select all", "Select all";
    M_COMMENT: "Comment", "Comment";
    M_UNCOMMENT: "Uncomment", "Uncomment";
    M_TOGGLE_COMMENT: "Toggle comment", "Toggle comment";
    M_DUPLICATE: "Duplicate line", "Duplicate line";
    M_MANAGEMENT: "Management", "Management";
    M_LOGS: "Logs", "Logs";
    M_FIND: "Find...", "Find...";
    M_REPLACE: "Replace...", "Replace...";
    M_FIND_IN_FILES: "Find in files...", "Find in files...";
    M_FIND_NEXT: "Find next", "Find next";
    M_FIND_PREVIOUS: "Find previous", "Find previous";
    M_GO_TO_LINE: "Goto line...", "Goto line...";
    M_BUILD: "Build", "Build";
    M_RUN: "Run", "Run";
    M_BUILD_RUN: "Build and run", "Build and run";
    M_REBUILD: "Rebuild", "Rebuild";
    M_ABORT: "Abort", "Abort";
    M_DEBUG: "Start / Continue", "Start / Continue";
    M_RUN_TO_CURSOR: "Run to cursor", "Run to cursor";
    M_STEP_OVER: "Next line", "Next line";
    M_STEP_INTO: "Step into", "Step into";
    M_STEP_OUT: "Step out", "Step out";
    M_BREAKPOINT: "Toggle breakpoint", "Toggle breakpoint";
    M_STOP_DEBUGGER: "Stop debugger", "Stop debugger";
    M_EDITOR: "Editor...", "Editor...";
    M_DEBUGGER: "Debugger...", "Debugger...";
    M_COMPILER: "Compiler...", "Compiler...";
    M_ENVIRONMENT: "Environment...", "Environment...";

    // Panes
    LOGS: "Logs & others", "Logs & others";
    BUILD_LOG: "Build log", "Build log";
    BUILD_MESSAGES: "Build messages", "Build messages";
    PROGRAM: "Program", "Program";
    DEBUGGER: "Debugger", "Debugger";
    CALL_STACK: "Call stack", "Call stack";
    COL_NUMBER: "Nr", "Nr";
    COL_FUNCTION: "Function", "Function";
    SEARCH_RESULTS: "Search results", "Search results";
    WATCHES: "Watches", "Watches";
    ARGUMENTS: "Function arguments", "Function arguments";
    LOCALS: "Locals", "Locals";
    GLOBALS: "Globals", "Globals";
    OPEN_FILES: "Open files", "Open files";
    COL_FILE: "File", "File";
    COL_LINE: "Line", "Line";
    COL_MESSAGE: "Message", "Message";

    // What the commands do
    NEW_FILE: "Tệp mới", "New file";
    OPEN_FILE: "Mở tệp", "Open file";
    OPEN_FOLDER: "Mở thư mục", "Open folder";
    SAVE_FILE: "Lưu tệp này", "Save this file";
    SAVE_AS: "Lưu thành", "Save as";
    SAVE_ALL: "Lưu mọi tệp", "Save every file";
    CLOSE_TAB: "Đóng tệp", "Close file";
    NEXT_TAB: "Tệp kế tiếp", "Next file";
    PREVIOUS_TAB: "Tệp trước", "Previous file";
    QUICK_OPEN: "Mở tệp theo tên", "Open file by name";
    GO_TO_LINE: "Đi tới dòng", "Go to line";
    UNDO: "Hoàn tác", "Undo";
    REDO: "Làm lại", "Redo";
    CUT: "Cắt", "Cut";
    COPY: "Chép", "Copy";
    PASTE: "Dán", "Paste";
    SELECT_ALL: "Chọn tất cả", "Select all";
    FIND: "Tìm", "Find";
    REPLACE: "Thay thế", "Replace";
    FIND_IN_FILES: "Tìm trong các tệp", "Find in files";
    FIND_NEXT: "Kết quả kế tiếp", "Next match";
    FIND_PREVIOUS: "Kết quả trước", "Previous match";
    COMMENT: "Ghi chú các dòng", "Comment the lines";
    UNCOMMENT: "Bỏ ghi chú các dòng", "Uncomment the lines";
    TOGGLE_COMMENT: "Bật hoặc tắt ghi chú", "Toggle comment";
    DUPLICATE: "Nhân đôi dòng", "Duplicate the line";
    BUILD_RUN: "Biên dịch rồi chạy", "Compile, then run";
    RUN_LAST: "Chạy bản đã biên dịch gần nhất", "Run what was compiled last";
    BUILD: "Biên dịch, không chạy", "Compile without running";
    REBUILD: "Biên dịch lại từ đầu", "Compile again from scratch";
    STOP: "Dừng", "Stop";
    TEST_ALL: "Chạy mọi test", "Run all tests";
    TEST_ALL_SHORT: "Chạy hết", "Run all";
    TESTS: "Test mẫu", "Sample tests";
    DEBUG_GO: "Gỡ lỗi, chạy tiếp", "Debug, continue";
    RUN_TO_CURSOR: "Chạy tới dòng có con trỏ", "Run to the line of the cursor";
    STEP_OVER: "Dòng kế tiếp", "Next line";
    STEP_INTO: "Vào trong hàm", "Step into the function";
    STEP_OUT: "Ra khỏi hàm", "Step out of the function";
    SHOW_WATCHES: "Hiện hoặc ẩn khung giá trị biến", "Show or hide the values";
    BREAKPOINT: "Đặt hoặc bỏ điểm dừng", "Toggle breakpoint";
    SIDEBAR: "Các tệp", "Files";
    PANEL: "Khung kết quả", "Results";
    THEME: "Đổi nền tối, sáng", "Dark or light theme";
    ZOOM_IN: "Phóng to chữ", "Larger text";
    ZOOM_OUT: "Thu nhỏ chữ", "Smaller text";
    ABOUT: "Về RustBlock", "About RustBlock";
    QUIT: "Thoát RustBlock", "Quit RustBlock";

    // About
    ABOUT_BODY: "Phiên bản {}\nTrình soạn thảo C++ và Python của Minhfxb CP, bố cục quen thuộc với người dùng Code::Blocks. RustBlock không thuộc dự án Code::Blocks.\nMã nguồn mở theo giấy phép GPL 3.", "Version {}\nThe C++ and Python editor of Minhfxb CP, laid out for people who know Code::Blocks. RustBlock is not part of the Code::Blocks project.\nOpen source under the GPL 3 licence.";

    // Files
    FILES: "Files", "Files";
    NO_FOLDER: "Mở một thư mục để thấy các tệp trong đó", "Open a folder to see its files";
    UNTITLED: "Chưa đặt tên {}", "Untitled {}";
    SAVE: "Lưu", "Save";
    CLOSE: "Đóng", "Close";
    CANCEL: "Hủy", "Cancel";
    S_CANCEL: "Cancel", "Cancel";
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

    // Start page
    START_HERE: "Start here", "Start here";
    START_NEW: "Create a new file", "Create a new file";
    START_OPEN: "Open an existing file", "Open an existing file";
    TAGLINE: "Trình soạn thảo C++ của Minhfxb CP", "The C++ editor of Minhfxb CP";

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

    // Find in files
    SEARCH_TITLE: "Find in files", "Find in files";
    WANTED: "Tìm gì", "Find what";
    SEARCH_FOLDER: "Tìm trong {} và các thư mục con", "Looks in {} and the folders in it";
    SEARCH_OPEN: "Chưa mở thư mục nào, nên chỉ tìm trong các tệp đang mở", "No folder is open, so this looks in the open files";
    SEARCHING: "Đang tìm", "Searching";
    SEARCH_HINT: "Kết quả của Find in files hiện ở đây", "What Find in files finds is shown here";
    SEARCH_NOTHING: "Không thấy “{}”", "“{}” was not found";
    SEARCH_FOUND: "{} dòng", "{} lines";
    SEARCH_MANY: "Chỉ hiện {} dòng đầu", "Only the first {} lines";

    // Results
    NO_PROBLEMS: "Không có lỗi nào", "No problems";
    BUILDING: "Đang biên dịch", "Compiling";
    RUNNING: "Đang chạy, có thể gõ dữ liệu vào đây", "Running, you can type input here";
    BUILD_FAILED: "Biên dịch lỗi", "Did not compile";
    STOPPED: "Đã dừng sau {} giây", "Stopped after {} s";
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
    READS_KEYBOARD: "Đọc từ bàn phím", "Reads the keyboard";
    READS_FILES: "Đọc {}, ghi {}", "Reads {}, writes {}";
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
    SHOWN_CUT: "(chỉ hiện phần đầu)", "(only the start is shown)";

    // Debugger
    DEBUG_HINT: "Bấm vào lề trái của một dòng để đặt điểm dừng, rồi nhấn F8", "Click left of a line to set a breakpoint, then press F8";
    DEBUG_RUNNING: "Chương trình đang chạy", "The program is running";
    ADD_WATCH: "Thêm biến cần xem", "Add a variable to watch";
    WATCH_EXAMPLE: "ví dụ d[u]", "such as d[u]";
    REMOVE_WATCH: "Bỏ biểu thức này", "Remove this expression";
    PROJECT_NOTE: "Trong Code::Blocks, chỉ debug được khi tệp nằm trong một project. Hãy tạo project trước khi viết bài: File, New, Project, Console application.", "Code::Blocks can only debug a file that is in a project. Make one before you start: File, New, Project, Console application.";
    NO_VARIABLES: "Không có biến nào ở đây", "No variables here";
    DEBUG_CPP_TITLE: "Chỉ gỡ lỗi được C++", "Only C++ can be debugged";
    DEBUG_CPP_BODY: "Với Python, hãy dùng print để xem giá trị của biến", "With Python, use print to see the values of variables";
    DEBUG_FAILED: "Trình gỡ lỗi không chạy được", "The debugger did not work";
    NO_DEBUGGER_TITLE: "Không tìm thấy trình gỡ lỗi", "No debugger found";
    NO_DEBUGGER_BODY: "Trình biên dịch đang dùng không có GDB đi kèm", "The compiler in use comes without GDB";
    NO_DEBUGGER_CHOSEN: "Tệp đã chọn trong Settings không còn ở đó", "The file chosen in Settings is no longer there";
    NO_DEBUGGER_APPLE: "Cập nhật bộ công cụ dòng lệnh của Apple trong Cài đặt phần mềm", "Update Apple’s command line tools in Software Update";

    // Problems before running
    NOT_BUILT_TITLE: "Tệp này chưa được biên dịch", "This file has not been built yet";
    NOT_BUILT_BODY: "Biên dịch ngay bây giờ rồi chạy?", "Build it now, then run it?";
    RECENT_GONE: "Tệp không còn ở {}", "The file is no longer at {}";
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
    SETTINGS: "Cài đặt", "Settings";
    SET_CPP: "Cài đặt biên dịch C++", "Settings for compiling C++";
    SET_LOOK: "Ngôn ngữ và nền", "Language and theme";
    SET_EDITOR: "Cỡ chữ của code", "Text size of the code";
    SET_DEBUGGER: "Chọn trình gỡ lỗi", "Choose the debugger";
    OK: "OK", "OK";
    T_COMPILER: "Compiler settings", "Compiler settings";
    T_EDITOR: "Editor settings", "Editor settings";
    T_DEBUGGER: "Debugger settings", "Debugger settings";
    T_ENVIRONMENT: "Environment settings", "Environment settings";
    GLOBAL_COMPILER: "Global compiler settings", "Global compiler settings";
    SELECTED_COMPILER: "Selected compiler", "Selected compiler";
    S_COMPILER: "Compiler", "Compiler";
    S_EDITOR: "Editor", "Editor";
    S_DEBUGGER: "Debugger", "Debugger";
    S_ENVIRONMENT: "Environment", "Environment";
    FLAGS: "Compiler Flags", "Compiler Flags";
    OTHER_OPTIONS: "Other compiler options", "Other compiler options";
    DEFINES: "#defines", "#defines";
    LINKER: "Linker settings", "Linker settings";
    TOOLCHAIN: "Toolchain executables", "Toolchain executables";
    F_GENERAL: "General", "General";
    F_WARNINGS: "Warnings", "Warnings";
    F_OPTIMISATION: "Optimization", "Optimization";
    F_FOLLOW: "Have g++ follow the {} ISO C++ language standard", "Have g++ follow the {} ISO C++ language standard";
    F_WALL: "Enable all common compiler warnings", "Enable all common compiler warnings";
    F_WEXTRA: "Enable extra compiler warnings", "Enable extra compiler warnings";
    F_WSHADOW: "Warn when a local variable shadows another one", "Warn when a local variable shadows another one";
    F_O0: "Do not optimize", "Do not optimize";
    F_O1: "Optimize generated code", "Optimize generated code";
    F_O2: "Optimize even more", "Optimize even more";
    F_O3: "Optimize fully", "Optimize fully";
    F_OFAST: "Optimize fully, less exact numbers", "Optimize fully, less exact numbers";
    SET_OTHER_HINT: "Các tùy chọn cách nhau bằng dấu cách, thêm vào trước tên tệp", "Options with spaces between them, put before the file name";
    SET_DEFINES_HINT: "Các tên cách nhau bằng dấu cách, có thể kèm giá trị, ví dụ LOCAL DEBUG=1", "Names with spaces between them, also with a value, such as LOCAL DEBUG=1";
    SET_LINKER: "Other linker options", "Other linker options";
    SET_STACK: "Bộ nhớ stack (MB)", "Stack memory (MB)";
    SET_LIMIT: "Giới hạn mỗi test (giây)", "Limit for a test (seconds)";
    SET_RANGE: "Từ {} đến {}", "From {} to {}";
    SET_COMPILER: "Trình biên dịch", "Compiler";
    SET_COMPILER_DEFAULT: "Tự chọn", "Automatic";
    SET_COMPILER_OTHER: "Chọn tệp khác", "Choose another";
    SET_COMMAND: "Lệnh biên dịch:", "Command:";
    SET_DEFAULTS: "Reset defaults", "Reset defaults";
    SET_DEBUGGER_HINT: "Tự chọn là trình gỡ lỗi đi cùng trình biên dịch. Tệp khác phải là gdb hoặc lldb-dap.", "Automatic is the debugger that belongs to the compiler. Another file has to be gdb or lldb-dap.";
    SET_THEME: "Nền", "Theme";
    DARK: "Tối", "Dark";
    LIGHT: "Sáng", "Light";
    SET_LANGUAGE: "Ngôn ngữ", "Language";
    SET_FONT_SIZE: "Cỡ chữ của code", "Code text size";

    // Status bar
    POSITION: "Line {}, Col {}", "Line {}, Col {}";
    WELCOME: "Welcome to RustBlock", "Welcome to RustBlock";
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
