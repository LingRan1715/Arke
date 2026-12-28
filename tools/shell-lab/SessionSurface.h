// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

#pragma once
#include <windows.h>
#include <filesystem>
#include <array>

// These controls run both in the non-input smoke test and in the guest
// prototype. Only the sibling fixture directory can be enumerated.
namespace lab_surface {
class Desktop {
    static constexpr wchar_t kind[] = L"LimenLabSessionSurface";
    enum Id { Open = 101, Locate, Help, Return, Back, Field, List };
    HWND main{}, files{}, status{}, open{}, locate{}, help{}, field{}, list{}, back{}, home{};
    HINSTANCE module = GetModuleHandleW(nullptr);
    int dpi = static_cast<int>(GetDpiForSystem());
    HFONT font{};
    bool registered = false;
    bool testing = false;
    bool loaded = false;
    int px(int unit) const { return MulDiv(unit, dpi, 96); }
    static LRESULT CALLBACK proc(HWND window, UINT message, WPARAM key, LPARAM arg) {
        if (message == WM_NCCREATE) {
            auto *params = reinterpret_cast<CREATESTRUCTW *>(arg);
            SetWindowLongPtrW(window, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(params->lpCreateParams));
        }
        auto *self = reinterpret_cast<Desktop *>(GetWindowLongPtrW(window, GWLP_USERDATA));
        if (!self) return DefWindowProcW(window, message, key, arg);
        if (message == WM_COMMAND && HIWORD(key) == BN_CLICKED) {
            return self->click(static_cast<Id>(LOWORD(key)));
        }
        if (message == WM_CLOSE && window == self->files) {
            self->returnHome();
            return 0;
        }
        if (message == WM_CLOSE && window == self->main) {
            if (!self->testing && MessageBoxW(window,
                L"这只会关闭实验窗口，不能还原登录配置。请先通过备用账户或检查点准备好恢复。仍要关闭吗？",
                L"退出隔离实验", MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) == IDYES) {
                PostQuitMessage(0);
            } else {
                self->showHelp();
            }
            return 0;
        }
        if (message == WM_QUERYENDSESSION) return TRUE;
        if (message == WM_ENDSESSION && key && !self->testing) PostQuitMessage(0);
        return DefWindowProcW(window, message, key, arg);
    }
    HWND top(const wchar_t *title, int left, int y) {
        return CreateWindowExW(WS_EX_CONTROLPARENT, kind, title,
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            px(left), px(y), px(486), px(332), nullptr, nullptr, module, this);
    }
    HWND control(HWND parent, const wchar_t *type, const wchar_t *label,
                 int id, int x, int y, int w, int h, DWORD style) {
        const auto child = CreateWindowExW(0, type, label, WS_CHILD | WS_VISIBLE | style,
            px(x), px(y), px(w), px(h), parent, reinterpret_cast<HMENU>(static_cast<INT_PTR>(id)),
            module, nullptr);
        if (child) SendMessageW(child, WM_SETFONT, reinterpret_cast<WPARAM>(font), FALSE);
        return child;
    }
    HWND button(HWND parent, int id, const wchar_t *text, int x, int y, int width) {
        return control(parent, L"BUTTON", text, id, x, y, width, 36, WS_TABSTOP | BS_PUSHBUTTON);
    }
    bool fill(const std::filesystem::path &directory) {
        if (!directory.is_absolute() || directory.filename() != L"Limen-Sample") return false;
        const DWORD attributes = GetFileAttributesW(directory.c_str());
        if (attributes == INVALID_FILE_ATTRIBUTES || !(attributes & FILE_ATTRIBUTE_DIRECTORY)
            || (attributes & FILE_ATTRIBUTE_REPARSE_POINT)) return false;
        WIN32_FIND_DATAW item{};
        HANDLE cursor = FindFirstFileW((directory / L"*").c_str(), &item);
        if (cursor == INVALID_HANDLE_VALUE) return false;
        int count = 0;
        bool okay = true;
        do {
            if (!wcscmp(item.cFileName, L".") || !wcscmp(item.cFileName, L"..")) continue;
            if ((item.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) || ++count > 64 ||
                SendMessageW(list, LB_ADDSTRING, 0, reinterpret_cast<LPARAM>(item.cFileName)) < 0) {
                okay = false;
                break;
            }
        } while (FindNextFileW(cursor, &item));
        const DWORD error = GetLastError();
        FindClose(cursor);
        return okay && count == 2 && error == ERROR_NO_MORE_FILES && find() >= 0;
    }
    LRESULT find() const {
        return SendMessageW(list, LB_FINDSTRINGEXACT, static_cast<WPARAM>(-1),
                            reinterpret_cast<LPARAM>(L"Limen-测试.txt"));
    }
    void activate(HWND window, HWND target) const {
        ShowWindow(window, testing ? SW_SHOWNOACTIVATE : SW_RESTORE);
        if (!testing) SetForegroundWindow(window);
        SetFocus(target);
    }
    void returnHome() {
        ShowWindow(files, SW_HIDE);
        activate(main, loaded ? open : help);
    }
    void showHelp() const {
        SetWindowTextW(status,
            L"安全返回\r\n通过虚拟机连接发送 Ctrl+Alt+Delete，选择注销。"
            L"使用未切换的备用账户还原设置，或在宿主机恢复已验证的检查点。关闭实验窗口不会更改登录设置。");
        activate(main, help);
    }
    LRESULT click(Id id) {
        if ((id == Open || id == Locate) && loaded) {
            if (id == Locate) {
                const auto index = find();
                if (index < 0 || SendMessageW(list, LB_SETCURSEL, static_cast<WPARAM>(index), 0) != index)
                    return 0;
            }
            activate(files, id == Locate ? list : field);
        } else if (id == Help) showHelp();
        else if (id == Return) returnHome();
        else if (id == Back) activate(main, help);
        return 0;
    }
public:
    Desktop() = default;
    Desktop(const Desktop &) = delete;
    Desktop &operator=(const Desktop &) = delete;
    ~Desktop() { close(); }
    bool close() {
        // Verify each top-level window before unregistering the class.
        // Releasing a focused edit can synchronously reactivate its peer.
        bool ok = true;
        for (auto slot : {&files, &main}) {
            if (!*slot) continue;
            if (IsWindow(*slot)) {
                SetWindowLongPtrW(*slot, GWLP_USERDATA, 0);
                ShowWindow(*slot, SW_HIDE);
                if (!DestroyWindow(*slot) || IsWindow(*slot)) {
                    ok = false;
                    continue;
                }
            }
            *slot = nullptr;
        }
        if (font && DeleteObject(font)) font = nullptr;
        if (registered && UnregisterClassW(kind, module)) registered = false;
        return ok && !registered && !font;
    }
    bool start(const std::filesystem::path &sample, bool test) {
        testing = test;
        WNDCLASSW cls{};
        cls.hInstance = module;
        cls.lpfnWndProc = proc;
        cls.lpszClassName = kind;
        cls.hCursor = LoadCursorW(nullptr, IDC_ARROW);
        cls.hbrBackground = GetSysColorBrush(COLOR_WINDOW);
        registered = RegisterClassW(&cls) != 0;
        if (!registered) return false;
        font = CreateFontW(-px(16), 0, 0, 0, FW_NORMAL, FALSE, FALSE, FALSE, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH, L"Microsoft YaHei UI");
        main = top(L"Limen · 独立会话实验", 22, 28);
        files = top(L"Limen · 测试目录（只读）", 120, 128);
        if (!main || !files) return false;
        open = button(main, Open, L"打开测试目录(&O)", 18, 24, 148);
        locate = button(main, Locate, L"定位样本(&L)", 176, 24, 124);
        help = button(main, Help, L"返回与恢复(&R)", 310, 24, 136);
        status = control(main, L"STATIC", L"只读实验\r\n可打开样本、输入中文、定位文件或在两个窗口间切换。"
            L"登录和注销请通过隔离虚拟机操作。此程序不会修改系统登录设置。",
            10, 18, 85, 425, 184, SS_LEFT);
        field = control(files, L"EDIT", L"", Field, 18, 16, 426, 32, WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL);
        list = control(files, L"LISTBOX", L"", List, 18, 58, 426, 140, WS_TABSTOP | WS_BORDER | LBS_NOTIFY);
        back = button(files, Back, L"切回主窗口(&B)", 18, 218, 168);
        home = button(files, Return, L"关闭目录(&C)", 196, 218, 156);
        if (!status || !field || !list || !open || !locate || !back || !home || !help) return false;
        loaded = fill(sample);
        EnableWindow(open, loaded);
        EnableWindow(locate, loaded);
        if (!loaded) SetWindowTextW(status, L"测试目录缺失或无效。请使用返回与恢复。");
        activate(main, loaded ? open : help);
        return true;
    }
    bool check(bool expected) const {
        if (!testing || !IsWindowVisible(main) || loaded != expected || !IsWindowEnabled(help)) return false;
        if (loaded) {
            SendMessageW(open, BM_CLICK, 0, 0);
            if (GetFocus() != field || !IsWindowVisible(files) || !SetWindowTextW(field, L"中文输入控件")) return false;
            SendMessageW(back, BM_CLICK, 0, 0);
            if (GetFocus() != help || !IsWindowVisible(files)) return false;
            SendMessageW(locate, BM_CLICK, 0, 0);
            if (GetFocus() != list || SendMessageW(list, LB_GETCURSEL, 0, 0) != find()) return false;
            SendMessageW(files, WM_CLOSE, 0, 0);
            if (IsWindowVisible(files) || GetFocus() != open) return false;
            SendMessageW(open, BM_CLICK, 0, 0);
            SendMessageW(home, BM_CLICK, 0, 0);
        } else if (IsWindowEnabled(open) || IsWindowEnabled(locate)) return false;
        SendMessageW(help, BM_CLICK, 0, 0);
        std::array<wchar_t, 256> text{};
        GetWindowTextW(status, text.data(), static_cast<int>(text.size()));
        return GetFocus() == help && !IsWindowVisible(files) && wcsstr(text.data(), L"检查点");
    }
    int dispatch(bool textServices) {
        if (testing || !main) return 1;
        constexpr int openKey = 1;
        const bool hotkey = loaded && RegisterHotKey(nullptr, openKey, MOD_WIN | MOD_NOREPEAT, 'E');
        if (loaded) {
            std::wstring note = L"只读实验\r\n";
            note += hotkey ? L"Win+E 已登记，可打开测试目录。\r\n" : L"Win+E 不可用，请用打开按钮。\r\n";
            note += textServices ? L"文字服务已启动，请在目录内试输中文。" : L"文字服务未能启动，请检查中文输入。";
            note += L"\r\n注销和恢复请查看“返回与恢复”。";
            SetWindowTextW(status, note.c_str());
        }
        MSG msg{};
        for (;;) {
            const auto next = GetMessageW(&msg, nullptr, 0, 0);
            if (next <= 0) {
                if (hotkey && !UnregisterHotKey(nullptr, openKey)) return 1;
                return next < 0 ? 1 : 0;
            }
            if (hotkey && msg.message == WM_HOTKEY && msg.wParam == openKey) {
                click(Open);
                continue;
            }
            const auto owner = GetAncestor(msg.hwnd, GA_ROOT);
            if ((owner == main || owner == files) && IsDialogMessageW(owner, &msg)) continue;
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
};
} // namespace lab_surface
