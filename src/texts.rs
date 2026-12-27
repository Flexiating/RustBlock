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
    M_NEW: "New", "New";
    M_NEW_CPP: "C/C++ source", "C/C++ source";
    M_NEW_HEADER: "C/C++ header", "C/C++ header";
    M_NEW_PYTHON: "Python source", "Python source";
    M_NEW_EMPTY: "Empty file", "Empty file";
    M_NEW_TEMPLATE: "From template...", "From template...";
    M_ABBREVIATION: "Auto-complete", "Auto-complete";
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
    M_COMPLETE: "Complete code", "Complete code";
    M_DUPLICATE: "Duplicate line", "Duplicate line";
    M_MANAGEMENT: "Management", "Management";
    M_LOGS: "Logs", "Logs";
    M_FIND: "Find...", "Find...";
    M_REPLACE: "Replace...", "Replace...";
    M_FIND_IN_FILES: "Find in files...", "Find in files...";
    M_FIND_NEXT: "Find next", "Find next";
    M_FIND_PREVIOUS: "Find previous", "Find previous";
    M_CUT_LINE: "Cut line", "Cut line";
    M_DELETE_LINE: "Delete line", "Delete line";
    M_UPPERCASE: "Make uppercase", "Make uppercase";
    M_LOWERCASE: "Make lowercase", "Make lowercase";
    M_CLOSE_ALL: "Close all files", "Close all files";
    M_BRACE: "Goto matching brace", "Goto matching brace";
    M_NEXT_ERROR: "Next error", "Next error";
    M_PREVIOUS_ERROR: "Previous error", "Previous error";
    M_BOOKMARK: "Toggle bookmark", "Toggle bookmark";
    M_NEXT_BOOKMARK: "Goto next bookmark", "Goto next bookmark";
    M_PREVIOUS_BOOKMARK: "Goto previous bookmark", "Goto previous bookmark";
    CUT_LINE: "Cắt dòng", "Cut the line";
    DELETE_LINE: "Xóa dòng", "Delete the line";
    UPPERCASE: "Đổi thành chữ hoa", "Change to capital letters";
    LOWERCASE: "Đổi thành chữ thường", "Change to small letters";
    CLOSE_ALL: "Đóng mọi tệp", "Close all files";
    BRACE: "Đi tới dấu ngoặc đi cùng", "Go to the matching brace";
    NEXT_ERROR: "Đi tới lỗi sau", "Go to the next error";
    PREVIOUS_ERROR: "Đi tới lỗi trước", "Go to the previous error";
    BOOKMARK: "Đánh dấu dòng", "Mark the line";
    NEXT_BOOKMARK: "Đi tới dòng đánh dấu sau", "Go to the next marked line";
    PREVIOUS_BOOKMARK: "Đi tới dòng đánh dấu trước", "Go to the previous marked line";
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
    ABBREVIATION: "Thay từ viết tắt bằng đoạn mã của nó", "Put in the code of an abbreviation";
    KIND_CPP: "C++", "C++";
    KIND_HEADER: "Header", "Header";
    KIND_PYTHON: "Python", "Python";
    NO_NAME: "(chưa có tên)", "(no name)";
    NEW_TITLE: "New from template", "New from template";
    NEW_CREATE: "Tạo tệp", "Create the file";
    NEW_EDIT: "Sửa template...", "Edit the templates...";
    NEW_BLANK: "Tệp trống", "An empty file";
    BLANKS_TITLE: "Điền vào từ viết tắt “{}”", "Fill in the abbreviation “{}”";
    INSERT: "Chèn", "Insert";
    DEFAULT_CODE: "Default code", "Default code";
    ABBREVIATIONS: "Abbreviations", "Abbreviations";
    GENERAL_SETTINGS: "General settings", "General settings";
    H_DEFAULT_CODE: "Mỗi tệp mới thuộc loại này bắt đầu bằng đoạn mã ở đây", "Every new file of this kind starts with the code here";
    H_TEMPLATE: "Nằm trong File > New. Con trỏ bắt đầu ở dòng đầu tiên chỉ có khoảng trắng", "It is in File > New. The cursor starts in the first line with only spaces";
    H_ABBREVIATION: "Gõ từ viết tắt rồi nhấn {}. Con trỏ đến chỗ dấu |, còn $(tên) sẽ được hỏi khi chèn", "Type the word, then press {}. The cursor goes to the |, and you are asked for each $(name)";
    TEMPLATES: "Template của bạn", "Your templates";
    S_NAME: "Tên", "Name";
    S_WORD: "Từ viết tắt", "Word";
    S_KIND: "Loại", "Kind";
    ADD: "Thêm", "Add";
    NONE_YET: "Chưa có từ viết tắt nào", "There are no abbreviations yet";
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
    COMPLETE: "Gợi ý tên biến, hàm và từ khóa", "Suggest names and keywords";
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
    SEARCH_DIRECTORIES: "Search directories", "Search directories";
    OTHER_SETTINGS: "Other settings", "Other settings";
    T_COMPILER_FOLDERS: "Compiler", "Compiler";
    T_LINKER_FOLDERS: "Linker", "Linker";
    FOLDERS_HINT: "Các thư mục cách nhau bằng dấu cách. Thư mục có dấu cách trong tên thì đặt trong ngoặc kép.", "Folders with spaces between them. Put a folder with a space in its name in quotes.";
    COMPILER_LOGGING: "Compiler logging", "Compiler logging";
    LOG_FULL_COMMAND: "Full command line", "Full command line";
    LOG_TASK: "Task description", "Task description";
    MAX_ERRORS: "Max nr. of errors", "Max nr. of errors";
    MAX_ERRORS_HINT: "Trình biên dịch dừng sau chừng này lỗi, 0 là không giới hạn", "The compiler ends after this many errors, 0 is no limit";
    G_PROGRAM: "Executable", "Executable";
    D_ARGUMENTS: "Watch function arguments", "Watch function arguments";
    D_LOCALS: "Watch local variables", "Watch local variables";
    D_CATCH: "Catch C++ exceptions", "Catch C++ exceptions";
    D_COMMANDS: "Debugger initialization commands", "Debugger initialization commands";
    H_ARGUMENTS: "Hiện tham số của hàm trong Watches", "Shows the arguments of the function in Watches";
    H_LOCALS: "Hiện biến cục bộ trong Watches", "Shows the local variables in Watches";
    H_CATCH: "Dừng ở chỗ exception được ném ra", "Stops where an exception is thrown";
    COMMANDS_HINT: "Lệnh của GDB, mỗi dòng một lệnh, chạy trước khi chương trình bắt đầu", "Commands for GDB, one in each line, before the program starts";
    S_CANCEL: "Cancel", "Cancel";
    DONT_SAVE: "Không lưu", "Don’t save";
    OVERWRITE: "Ghi đè", "Overwrite";
    RELOAD: "Lấy bản trên đĩa", "Use the one on disk";
    UNSAVED_TITLE: "Lưu thay đổi của {}?", "Save the changes to {}?";
    UNSAVED_BODY: "Nếu không lưu, các thay đổi sẽ mất", "Your changes are lost if you don’t save them";
    CHANGED_TITLE: "{} đã bị chương trình khác thay đổi", "Another program changed {}";
    CHANGED_BODY: "Ghi đè sẽ xóa thay đổi đó. Lấy bản trên đĩa sẽ bỏ những gì bạn vừa sửa.", "Overwriting removes that change. Using the one on disk drops your edits.";
    OPEN_ELSEWHERE: "Tệp này đang mở ở một thẻ khác. Đóng thẻ đó trước, hoặc chọn tên khác.", "This file is open in another tab. Close that one first, or choose another name.";
    SAVE_FAILED: "Không lưu được {}", "Could not save {}";
    OPEN_FAILED: "Không mở được {}", "Could not open {}";
    NOT_TEXT: "Tệp này không phải văn bản UTF-8, nên lưu lại sẽ làm hỏng tệp", "This file is not UTF-8 text, so saving it would damage it";
    TOO_LARGE: "Tệp lớn hơn 5 MB", "The file is larger than 5 MB";
    RECOVERED: "Đã khôi phục các thay đổi chưa lưu", "Unsaved changes were restored";

    // Start page
    START_HERE: "Start here", "Start here";
    START_NEW: "Create a new file", "Create a new file";
    START_TEMPLATE: "New from template", "New from template";
    START_OPEN: "Open an existing file", "Open an existing file";
    TAGLINE: "Trình soạn thảo C++ của Minhfxb CP", "The C++ editor of Minhfxb CP";

    // Quick open
    QUICK_OPEN_HINT: "Tên tệp, hoặc : và số dòng", "File name, or : and a line number";
    NO_FILE_FOUND: "Không có tệp nào khớp", "No file matches";

    // Find
    NO_MATCH: "Không thấy", "No match";
    MATCHES: "{} trên {}", "{} of {}";
    WHOLE_WORD: "Nguyên từ", "Whole word";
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
    WRONG: "Sai", "Wrong answer";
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
    F_OS: "Optimize generated code (for size)", "Optimize generated code (for size)";
    F_GENERATION: "Code generation", "Code generation";
    F_WFATAL_ERRORS: "Stop compiling after first error", "Stop compiling after first error";
    F_W: "Inhibit all warning messages", "Inhibit all warning messages";
    F_PEDANTIC: "Enable warnings demanded by strict ISO C and ISO C++", "Enable warnings demanded by strict ISO C and ISO C++";
    F_PEDANTIC_ERRORS: "Treat as errors the warnings demanded by strict ISO C and ISO C++", "Treat as errors the warnings demanded by strict ISO C and ISO C++";
    F_WMAIN: "Warn if main() is not conformant", "Warn if main() is not conformant";
    F_WZERO_AS_NULL_POINTER_CONSTANT: "Warn if '0' is used as a null pointer constant", "Warn if '0' is used as a null pointer constant";
    F_WEFFCPP: "Enable Effective-C++ warnings", "Enable Effective-C++ warnings";
    F_WSWITCH_DEFAULT: "Warn whenever a switch statement does not have a default case", "Warn whenever a switch statement does not have a default case";
    F_WSWITCH_ENUM: "Warn whenever a switch over an enum lacks one of its values", "Warn whenever a switch over an enum lacks one of its values";
    F_WMISSING_DECLARATIONS: "Warn if a global function is defined without a previous declaration", "Warn if a global function is defined without a previous declaration";
    F_WUNREACHABLE_CODE: "Warn if code will never be executed", "Warn if code will never be executed";
    F_WINLINE: "Warn if a function declared as inline can not be inlined", "Warn if a function declared as inline can not be inlined";
    F_WFLOAT_EQUAL: "Warn if floating point values are used in equality comparisons", "Warn if floating point values are used in equality comparisons";
    F_WUNDEF: "Warn if an undefined identifier is evaluated in an '#if' directive", "Warn if an undefined identifier is evaluated in an '#if' directive";
    F_WCAST_ALIGN: "Warn whenever a cast increases the alignment that a pointer needs", "Warn whenever a cast increases the alignment that a pointer needs";
    F_WREDUNDANT_DECLS: "Warn if anything is declared more than once in the same scope", "Warn if anything is declared more than once in the same scope";
    F_WINIT_SELF: "Warn about variables which are initialized with themselves", "Warn about variables which are initialized with themselves";
    F_WNON_VIRTUAL_DTOR: "Warn if a class has virtual functions but no virtual destructor", "Warn if a class has virtual functions but no virtual destructor";
    F_FLTO: "Link-Time-Optimization", "Link-Time-Optimization";
    F_FEXPENSIVE_OPTIMIZATIONS: "Expensive optimizations", "Expensive optimizations";
    F_FOMIT_FRAME_POINTER: "Don't keep the frame pointer in a register", "Don't keep the frame pointer in a register";
    F_G: "Produce debugging symbols", "Produce debugging symbols";
    F_S: "Strip all symbols from binary (minimizes size)", "Strip all symbols from binary (minimizes size)";
    F_STATIC: "Static linking", "Static linking";
    F_STATIC_LIBGCC: "Static libgcc", "Static libgcc";
    F_STATIC_LIBSTDCPP: "Static libstdc++", "Static libstdc++";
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
    CLASSIC: "Cổ điển", "Classic";
    SET_LANGUAGE: "Ngôn ngữ", "Language";
    G_FONT: "Font", "Font";
    G_TAB: "TAB options", "TAB options";
    G_EOL: "End-of-line options", "End-of-line options";
    G_OTHER: "Other options", "Other options";
    G_LEFT: "Left margin", "Left margin";
    G_RIGHT: "Right margin", "Right margin";
    G_CARET: "Caret", "Caret";
    MARGINS: "Margins and caret", "Margins and caret";
    SET_FONT: "Phông chữ", "Font";
    SET_FONT_EXAMPLE: "IBM Plex Mono, hoặc tên một phông trên máy", "IBM Plex Mono, or the name of a font on this computer";
    E_TAB_SIZE: "TAB size in spaces", "TAB size in spaces";
    E_USE_TAB: "Use TAB character", "Use TAB character";
    E_DETECT: "Detect indent style", "Detect indent style";
    E_STRIP: "Strip trailing blanks", "Strip trailing blanks";
    E_FINAL: "End files with blank line", "End files with blank line";
    E_EOL_MODE: "End-of-line mode", "End-of-line mode";
    E_GUIDES: "Show indentation guides", "Show indentation guides";
    E_WRAP: "Word wrap", "Word wrap";
    E_HOME: "Simple Home key", "Simple Home key";
    E_SPACES: "Show spaces in editor", "Show spaces in editor";
    E_NUMBERS: "Show line numbers", "Show line numbers";
    E_CLICK: "Add breakpoints by clicking", "Add breakpoints by clicking";
    E_MARGIN: "Right margin hint", "Right margin hint";
    E_COLUMN: "Hint column", "Hint column";
    E_CARET_LINE: "Highlight line under caret", "Highlight line under caret";
    E_SAME_WORD: "Highlight occurrences", "Highlight occurrences";
    E_GLIDE: "Smooth caret", "Smooth caret";
    H_GLIDE: "Con trỏ lướt tới chỗ mới khi gõ, tắt để nhẹ máy hơn", "It glides while you type, off spares a slow computer";
    E_PERIOD: "Caret blink rate (ms)", "Caret blink rate (ms)";
    E_CARET_WIDTH: "Caret width", "Caret width";
    E_BRACES: "Highlight braces", "Highlight braces";
    H_BRACES: "Tô dấu ngoặc ở con trỏ và dấu ngoặc đi cùng", "Marks the brace at the caret and its partner";
    E_PAST_END: "Scroll beyond last line", "Scroll beyond last line";
    H_PAST_END: "Cuộn được dòng cuối lên đầu khung", "The last line can go up to the top";
    E_BLINK: "Blinking caret", "Blinking caret";
    H_USE_TAB: "Thụt vào bằng ký tự TAB thay cho dấu cách", "Goes in with TAB characters, not spaces";
    H_DETECT: "Tệp đang thụt bằng TAB hay dấu cách thì giữ nguyên", "A file keeps the TABs or spaces that it has";
    H_STRIP: "Khi lưu, xóa dấu cách thừa ở cuối dòng", "Saving takes away spaces at the end of a line";
    H_FINAL: "Khi lưu, thêm dòng trống ở cuối tệp", "Saving adds an empty line at the end";
    H_GUIDES: "Kẻ đường dọc theo từng bậc thụt", "Draws a line for each step of indentation";
    H_WRAP: "Dòng dài xuống hàng thay vì cuộn ngang", "Long lines go on in the next row";
    H_HOME: "Home luôn về cột đầu tiên", "Home always goes to the first column";
    H_NUMBERS: "Số dòng ở bên trái", "The numbers left of the code";
    H_CLICK: "Nhấp vào lề trái để đặt hoặc bỏ breakpoint", "A click left of the code sets or removes one";
    H_MARGIN: "Kẻ một đường dọc ở cột bên dưới", "Draws a line at the column below";
    H_CARET_LINE: "Tô nền dòng đang gõ", "Marks the line that you are in";
    H_SAME_WORD: "Chọn một từ thì tô những chỗ khác có từ đó", "Marks the other places of a word that is chosen";
    H_BLINK: "Con trỏ nhấp nháy, tắt để nhẹ máy hơn", "Switch it off to spare a slow computer";
    EOL_SYSTEM: "Theo máy", "As the computer";
    EOL_CRLF: "CR LF", "CR LF";
    EOL_LF: "LF", "LF";
    SPACES_NO: "Không", "No";
    SPACES_ENDS: "Đầu và cuối dòng", "Around the code";
    SPACES_ALWAYS: "Luôn luôn", "Always";
    G_LOOK: "View", "View";
    G_START: "On application start-up", "On application start-up";
    G_FILES: "Files", "Files";
    G_LOGS: "Auto show/hide message pane", "Auto show/hide message pane";
    V_REOPEN: "Reopen files", "Reopen files";
    V_WATCH: "Check for modified files", "Check for modified files";
    V_LOG_SIZE: "Message logs' font size", "Message logs' font size";
    V_LOGS: "Show logs when building", "Show logs when building";
    V_FOCUS: "Focus first error", "Focus first error";
    V_CONSOLE: "Run in a console window", "Run in a console window";
    V_AUTOSAVE: "Autosave every # minutes", "Autosave every # minutes";
    H_REOPEN: "Mở lại các tệp của lần trước", "Opens the files of the last time";
    H_WATCH: "Tải lại tệp khi chương trình khác sửa nó", "Loads a file again when another program changes it";
    H_LOGS: "Tự mở Logs & others khi biên dịch", "Opens Logs & others by itself";
    H_FOCUS: "Biên dịch lỗi thì nhảy tới lỗi đầu tiên", "Goes to the first error after a failed build";
    H_CONSOLE: "F9 mở cửa sổ riêng để nhập và xuất, như Code::Blocks", "F9 opens a window for input and output, as Code::Blocks does";
    OFF: "Tắt", "Off";
    INDENT_OPTIONS: "Indent options", "Indent options";
    E_AUTO_INDENT: "Auto indent", "Auto indent";
    E_SMART_INDENT: "Smart indent", "Smart indent";
    E_BRACE: "Brace completion", "Brace completion";
    E_BACKSPACE: "Backspace unindents", "Backspace unindents";
    E_SELECTION: "Selection brace completion", "Selection brace completion";
    H_AUTO_INDENT: "Dòng mới thụt vào như dòng trước", "A new line starts like the one before";
    H_SMART_INDENT: "Tự thụt vào sau {, if, for và lùi ra ở }", "Goes in after {, if and for, and back out at }";
    H_BRACE: "Tự thêm ) ] } \" ' và ; sau struct, class", "Adds ) ] } \" ' and the ; after struct and class";
    H_BACKSPACE: "Backspace xóa cả một bậc thụt đầu dòng", "Backspace takes away a whole step of indentation";
    H_SELECTION: "Chọn code rồi gõ ( [ { \" để bao quanh nó", "Choose code and type ( [ { \" to put them around it";
    CODE_COMPLETION: "Code completion", "Code completion";
    E_COMPLETION: "Code completion", "Code completion";
    E_SINGLE: "Autoselect single match", "Autoselect single match";
    H_SINGLE: "Ctrl+Space điền luôn khi chỉ có một tên phù hợp", "Ctrl+Space puts in the only name that fits";
    E_CASE: "Case sensitive", "Case sensitive";
    E_LETTERS: "Autolaunch after typing # letters", "Autolaunch after typing # letters";
    H_COMPLETION: "Hiện danh sách tên trong lúc gõ", "Shows a list of names while typing";
    H_CASE: "Phân biệt chữ hoa và chữ thường", "Capital and small letters are different";
    LESS: "Giảm", "Less";
    MORE: "Tăng", "More";
    SET_FONT_SIZE: "Cỡ chữ của code", "Code text size";

    // Status bar
    POSITION: "Line {}, Col {}", "Line {}, Col {}";
    WELCOME: "Welcome to RustBlock", "Welcome to RustBlock";

    // The graph editor. Most of these are the words of the site.
    M_STRESS: "Stress test...", "Stress test...";
    STRESS_TITLE: "So test 2 file", "Compare two programs";
    STRESS_ABOUT: "Mỗi lượt, trình sinh tạo một test rồi hai bài cùng chạy. Dừng ở test đầu tiên có kết quả khác nhau.", "Each round, the generator makes a test and both programs run on it. It ends at the first test where they differ.";
    STRESS_CHECKED: "Bài cần kiểm tra", "Program to check";
    STRESS_GENERATOR: "Trình sinh test", "Generator";
    STRESS_BRUTE: "Bài trâu", "Slow, right program";
    STRESS_TESTS: "Số test", "Number of tests";
    STRESS_CHOOSE: "Chọn tệp", "Choose a file";
    STRESS_OTHER: "Tệp khác...", "Another file...";
    STRESS_NEW: "Tạo mới", "New";
    STRESS_ARTICLE: "Cách sinh test (VNOI Wiki)", "How to make tests (VNOI Wiki)";
    STRESS_START: "Bắt đầu", "Start";
    STRESS_MISSING: "Chọn trình sinh test và bài trâu trước", "Choose the generator and the slow program first";
    STRESS_SAME_FILE: "Ba chương trình phải là ba tệp khác nhau", "The three programs have to be three different files";
    STRESS_BUILDING: "Đang biên dịch ba chương trình", "Compiling the three programs";
    STRESSING: "Đang so test {} trên {}", "Comparing test {} of {}";
    STRESS_SAME: "So test: kết quả giống nhau", "Stress test: the outputs are the same";
    STRESS_FOUND: "So test: đã dừng, xem kết quả trong Tools, Stress test", "Stress test: it ended, see Tools, Stress test";
    STRESS_ALL: "Giống nhau trên cả {} test", "The same on all {} tests";
    STRESS_BAD: "Test {}: {}", "Test {}: {}";
    STRESS_GENERATOR_BAD: "Trình sinh lỗi ở test {}: {}", "The generator failed at test {}: {}";
    STRESS_BRUTE_BAD: "Bài trâu lỗi ở test {}: {}", "The slow program failed at test {}: {}";
    STRESS_NOT_RANDOM: "Trình sinh tạo ra 5 test giống hệt nhau. Nó cần dùng số thứ tự test trong argv[1] làm seed.", "The generator made the same test 5 times. It has to use the number of the test in argv[1] as its seed.";
    STRESS_ANSWER: "Bài trâu in ra", "Output of the slow program";
    STRESS_KEEP: "Thêm vào sample tests", "Add to the sample tests";
    GEN_RANDOM: "Số ngẫu nhiên trong đoạn [l, r]", "A random number from l to r";
    GEN_SEED: "RustBlock truyền số thứ tự test vào argv[1], nên mỗi test khác nhau và chạy lại vẫn ra test cũ", "RustBlock gives the number of the test in argv[1], so each test differs and comes out the same again";
    GEN_SMALL: "Để n nhỏ thì bài trâu chạy kịp và dễ tìm chỗ sai", "With a small n the slow program is in time and the mistake is easy to find";
    GEN_TREE: "Sinh cây: nối đỉnh i với một đỉnh trước nó", "A tree: connects node i to one before it";
    GRAPH_EDITOR: "Graph editor", "Graph editor";
    OPEN_GRAPH: "Vẽ đồ thị và xem thuật toán chạy từng bước", "Draw a graph and watch an algorithm run step by step";
    G_COUNTS: "{} đỉnh, {} cạnh", "{} nodes, {} edges";
    G_EMPTY: "Chưa có đỉnh nào. Dán danh sách cạnh, hoặc chọn Thêm đỉnh rồi bấm vào đây.", "No nodes yet. Paste an edge list, or choose Add node and click here.";
    G_MOVE: "Di chuyển", "Move";
    G_NODE: "Thêm đỉnh", "Add node";
    G_EDGE: "Nối cạnh", "Connect";
    G_COLOUR: "Tô màu", "Colour";
    G_ERASE: "Xoá", "Erase";
    G_MOVE_HINT: "Kéo đỉnh để dời, kéo nền để di chuyển khung, bấm để chọn. Bấm đúp vào nền để thêm đỉnh.", "Drag a node to move it, drag the background to pan, click to select. Double-click the background to add a node.";
    G_NODE_HINT: "Bấm vào chỗ trống để thêm đỉnh", "Click an empty spot to add a node";
    G_EDGE_HINT: "Kéo từ đỉnh này sang đỉnh kia, hoặc bấm lần lượt hai đỉnh", "Drag from one node to another, or click two nodes in turn";
    G_EDGE_FROM: "Đang nối từ {}. Bấm đỉnh thứ hai.", "Connecting from {}. Click the second node.";
    G_COLOUR_HINT: "Bấm hoặc kéo qua các đỉnh để tô. Bấm lại đỉnh cùng màu để bỏ màu.", "Click or drag across nodes to colour them. Click a node of the same colour to clear it.";
    G_ERASE_HINT: "Bấm vào đỉnh hoặc cạnh để xoá", "Click a node or an edge to erase it";
    G_FIT: "Vừa khung", "Fit to view";
    G_ZOOM_IN: "Phóng to", "Zoom in";
    G_ZOOM_OUT: "Thu nhỏ", "Zoom out";
    G_CLEAR: "Xoá hết", "Clear";
    G_LAYOUT: "Sắp xếp", "Layout";
    G_L_SPRINGS: "Tự động", "Automatic";
    G_L_TREE: "Dạng cây", "Tree";
    G_L_FIXED: "Giữ nguyên", "Keep as is";
    G_DIRECTED: "Có hướng", "Directed";
    G_HEADER: "Dòng đầu là n m", "First line is n m";
    G_LIST: "Danh sách cạnh", "Edge list";
    G_LIST_HELP: "Mỗi dòng một cạnh: u v hoặc u v w. Dòng chỉ có một tên là đỉnh đứng riêng.", "One edge per line: u v or u v w. A line with one name is a node on its own.";
    G_I_LINE: "Dòng {}: {}", "Line {}: {}";
    G_I_MORE: "và {} dòng khác", "and {} more lines";
    G_I_TOKENS: "chỉ nhận tối đa 3 mục (u v w)", "at most 3 items (u v w)";
    G_I_NAME: "tên dài quá 12 ký tự", "the name is longer than 12 characters";
    G_I_HEADER: "phải là hai số n m", "must be two numbers, n m";
    G_I_NODES: "vượt giới hạn 200 đỉnh", "over the limit of 200 nodes";
    G_I_EDGES: "vượt giới hạn 1.000 cạnh", "over the limit of 1,000 edges";
    G_I_COUNT: "ghi {} cạnh nhưng có {} cạnh", "says {} edges but there are {}";
    G_WEIGHTS: "Trọng số đỉnh", "Node weights";
    G_WEIGHTS_HELP: "Theo thứ tự đỉnh: {}. Dấu - là đỉnh không có trọng số. Thuật toán chỉ dùng trọng số cạnh.", "In node order: {}. A - is a node without a weight. Algorithms use edge weights only.";
    G_WEIGHTS_MANY: "Có {} số nhưng chỉ có {} đỉnh", "There are {} numbers for {} nodes";
    G_WEIGHTS_NAME: "Mỗi trọng số dài tối đa 12 ký tự", "Each weight has at most 12 characters";
    G_NO_COLOUR: "Không màu", "No colour";
    G_CLEAR_COLOURS: "Bỏ hết màu", "Clear colours";
    G_COLOURS_HIDDEN: "Màu bạn tô hiện lại khi chọn Không chạy", "Your colours come back when you choose None";
    G_RED: "Đỏ", "Red";
    G_YELLOW: "Vàng", "Yellow";
    G_GREEN: "Lục", "Green";
    G_BLUE: "Lam", "Blue";
    G_PURPLE: "Tím", "Purple";
    G_PINK: "Hồng", "Pink";
    G_SELECTED_EDGE: "Cạnh {} {}", "Edge {} {}";
    G_NAME: "Tên", "Name";
    G_WEIGHT: "Trọng số", "Weight";
    G_REVERSE: "Đảo chiều", "Reverse";
    G_REMOVE: "Xoá", "Delete";
    G_NAME_ERROR: "Tên phải khác các đỉnh khác, tối đa 12 ký tự, không có dấu cách", "The name must differ from other nodes, up to 12 characters, no spaces";
    G_RANDOM: "Tạo ngẫu nhiên", "Random graph";
    G_K_TREE: "Cây", "Tree";
    G_K_CONNECTED: "Liên thông", "Connected";
    G_K_DAG: "DAG", "DAG";
    G_K_ANY: "Bất kỳ", "Any";
    G_N: "Số đỉnh", "Nodes";
    G_M: "Số cạnh", "Edges";
    G_MAX_WEIGHT: "Trọng số tới", "Weights up to";
    G_WITH_WEIGHTS: "Trọng số cạnh", "Edge weights";
    G_WITH_NODE_WEIGHTS: "Trọng số đỉnh", "Node weights";
    G_GENERATE: "Tạo đồ thị", "Generate";
    G_SHARE: "Chia sẻ", "Share";
    G_COPY_LIST: "Chép danh sách cạnh", "Copy edge list";
    G_COPIED: "Đã chép", "Copied";
    G_OPENED: "Đã mở đồ thị từ liên kết. Bấm Hoàn tác để quay lại bản vẽ trước của bạn.", "Opened the graph from the link. Undo brings back your previous drawing.";
    G_KEPT: "Bản vẽ được lưu trên máy này. Liên kết chứa toàn bộ đồ thị và không gửi gì lên máy chủ.", "The drawing is kept on this device. A link holds the whole graph and sends nothing to a server.";
    G_ALGORITHM: "Thuật toán", "Algorithm";
    G_A_NONE: "Không chạy", "None";
    G_A_BFS: "BFS", "BFS";
    G_A_DFS: "DFS", "DFS";
    G_A_DIJKSTRA: "Dijkstra", "Dijkstra";
    G_A_KRUSKAL: "Cây khung (Kruskal)", "Spanning tree (Kruskal)";
    G_A_TOPO: "Sắp xếp topo", "Topological sort";
    G_A_BRIDGES: "Khớp và cầu", "Bridges and cut vertices";
    G_START_AT: "Bắt đầu từ", "Start at";
    G_STEP: "Bước {}/{}", "Step {}/{}";
    G_PLAY: "Chạy từng bước", "Play the steps";
    G_PAUSE: "Dừng", "Pause";
    G_BACK: "Bước trước", "Previous step";
    G_ON: "Bước sau", "Next step";
    G_SPEED: "Tốc độ", "Speed";
    G_COST: "Độ phức tạp", "Complexity";
    G_QUEUE: "Hàng đợi", "Queue";
    G_STACK: "Ngăn xếp", "Stack";
    G_LINE_EMPTY: "trống", "empty";
    G_WAITING: "Đang chờ", "Waiting";
    G_ACTIVE: "Đang xét", "Current";
    G_DONE: "Đã xong", "Done";
    G_CUT: "Đỉnh khớp", "Cut vertex";
    G_TREE_EDGE: "Cạnh được chọn", "Chosen edge";
    G_SKIPPED: "Cạnh bỏ qua", "Skipped edge";
    G_E_EMPTY: "Thêm ít nhất một đỉnh để chạy", "Add at least one node to run";
    G_E_START: "Chọn đỉnh bắt đầu", "Choose a start node";
    G_E_WEIGHT: "Trọng số phải là số. Kiểm tra cạnh: {}", "Weights must be numbers. Check the edge: {}";
    G_E_NEGATIVE: "Dijkstra không dùng được với trọng số âm. Kiểm tra cạnh: {}", "Dijkstra does not work with negative weights. Check the edge: {}";
    G_E_DIRECTED: "Thuật toán này cần đồ thị có hướng. Bật Có hướng.", "This algorithm needs a directed graph. Turn on Directed.";
    G_E_UNDIRECTED: "Thuật toán này cần đồ thị vô hướng. Tắt Có hướng.", "This algorithm needs an undirected graph. Turn off Directed.";
    G_E_CYCLE: "Đồ thị có chu trình nên không sắp xếp topo được", "The graph has a cycle, so there is no topological order";
    G_N_START: "Bắt đầu từ {}", "Start at {}";
    G_N_VISIT: "Lấy {} ra khỏi hàng đợi, khoảng cách {}", "Take {} from the queue, distance {}";
    G_N_DISCOVER: "Từ {} tới {}, đánh số {}", "From {} to {}, labelled {}";
    G_N_SEEN: "{} đã được thăm, bỏ qua cạnh {} {}", "{} was visited already, skip edge {} {}";
    G_N_FINISH: "Xong {}, quay lui", "{} is done, go back";
    G_N_RELAX: "Cập nhật {} qua {}: khoảng cách {}", "Update {} through {}: distance {}";
    G_N_NO_RELAX: "Tới {} qua {} mất {}, không tốt hơn {}", "Reaching {} through {} costs {}, no better than {}";
    G_N_TAKE: "Chọn cạnh {} {} (trọng số {}). Tổng {}.", "Take edge {} {} (weight {}). Total {}.";
    G_N_REJECT: "Bỏ cạnh {} {} vì tạo chu trình", "Leave edge {} {}: it would close a cycle";
    G_N_FREE: "Các đỉnh không còn cạnh vào: {}", "Nodes with no incoming edges left: {}";
    G_N_REMOVE: "Đưa {} vào vị trí {} và gỡ các cạnh đi ra", "Put {} at position {} and remove its outgoing edges";
    G_N_END_REACH: "Xong. Từ {} tới được {} đỉnh, tính cả nó.", "Done. {} reaches {} nodes, itself included.";
    G_N_END_DIJKSTRA: "Xong. Có đường đi từ {} tới {} đỉnh, tính cả nó.", "Done. There is a path from {} to {} nodes, itself included.";
    G_N_END_KRUSKAL: "Xong. Cây khung nhỏ nhất có tổng {}.", "Done. The minimum spanning tree weighs {}.";
    G_N_END_FOREST: "Đồ thị không liên thông: rừng khung gồm {} cây, tổng {}", "The graph is not connected: a spanning forest of {} trees, total {}";
    G_N_END_TOPO: "Thứ tự topo: {}", "Topological order: {}";
    G_N_END_BRIDGES: "{} cầu, {} đỉnh khớp, {} thành phần liên thông (số dưới mỗi đỉnh)", "{} bridges, {} cut vertices, {} connected components (the number under each node)";
    G_FROM_TEST: "Lấy từ test mẫu", "From a sample test";
    G_NO_TEST: "Chưa có test mẫu nào trong các tệp đang mở", "No sample tests in the open files";
    G_TO_TEST: "Thêm thành test mẫu", "Add as a sample test";
    G_COPY_LINK: "Chép liên kết Minhfxb CP", "Copy Minhfxb CP link";
    G_PASTE_LINK: "Mở liên kết đã chép", "Open the copied link";
    G_PNG: "Lưu ảnh PNG", "Save as PNG";
    G_SVG: "Lưu ảnh SVG", "Save as SVG";
    G_NOT_COPIED: "Không chép được. Hãy thử lại.", "Could not copy. Try again.";
    G_SAVED: "Đã lưu ảnh", "Picture saved";
    G_NOT_SAVED: "Không lưu được ảnh. Hãy thử thư mục khác.", "Could not save the picture. Try another folder.";
    G_BAD_LINK: "Không có liên kết đồ thị nào ở đó, hoặc liên kết bị hỏng hay quá lớn. Bản vẽ vẫn như cũ.", "There is no graph link there, or it is damaged or too large. The drawing is as it was.";
    G_NOT_A_GRAPH: "Dữ liệu vào của test này không phải danh sách cạnh. Bản vẽ vẫn như cũ.", "The input of this test is not an edge list. The drawing is as it was.";
    G_TOO_LARGE: "Đồ thị của test này quá lớn (tối đa 200 đỉnh, 1.000 cạnh). Bản vẽ vẫn như cũ.", "The graph of this test is too large (at most 200 nodes, 1,000 edges). The drawing is as it was.";
    G_NO_FILE: "Hãy mở một tệp C++ hoặc Python để thêm test vào đó", "Open a C++ or Python file to add the test to it";
    G_TEST_ADDED: "Đã thêm Test {} vào {}", "Added Test {} to {}";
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
