// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// A lab-only model of the public NOTIFYICONDATA contract. Windows does not
// expose a receiver here. Never register a system tray, intercept messages
// or broadcast to the user's desktop. Both endpoints belong to this process.
namespace tray_sample {
constexpr UINT callback = WM_APP + 83;
constexpr int anchorX = -37;
constexpr int anchorY = 216;
constexpr size_t visibleSlots = 1;

struct Record {
    NOTIFYICONDATAW data{};
    bool modern = false;
    bool hidden = false;
};

bool sameKey(const NOTIFYICONDATAW &a, const NOTIFYICONDATAW &b) {
    if ((a.uFlags ^ b.uFlags) & NIF_GUID) return false;
    if (a.uFlags & NIF_GUID) return IsEqualGUID(a.guidItem, b.guidItem) != FALSE;
    return a.hWnd == b.hWnd && a.uID == b.uID;
}

bool ours(HWND hwnd) {
    DWORD pid = 0;
    return GetWindowThreadProcessId(hwnd, &pid) == GetCurrentThreadId()
        && pid == GetCurrentProcessId();
}

struct Host {
    std::vector<Record> entries;

    auto lookup(const NOTIFYICONDATAW &item) {
        return std::find_if(entries.begin(), entries.end(), [&](const auto &row) {
            return sameKey(row.data, item);
        });
    }
    bool receive(DWORD action, const NOTIFYICONDATAW &item) {
        if (item.cbSize != sizeof(item) || !ours(item.hWnd)) return false;
        auto found = lookup(item);
        if (action == NIM_ADD) {
            if (found != entries.end() || !item.hIcon || !(item.uFlags & NIF_MESSAGE)
                    || item.uCallbackMessage != callback) return false;
            entries.push_back(Record{item, false, (item.dwState & item.dwStateMask & NIS_HIDDEN) != 0});
            return true;
        }
        if (found == entries.end() || item.hWnd != found->data.hWnd) return false;
        switch (action) {
        case NIM_SETVERSION:
            if (item.uVersion != NOTIFYICON_VERSION_4 || item.uID > 0xffff) return false;
            found->modern = true;
            break;
        case NIM_MODIFY:
            if (item.uFlags & NIF_TIP) {
                if (wcscpy_s(found->data.szTip, item.szTip) != 0) return false;
            }
            if ((item.uFlags & NIF_STATE) && (item.dwStateMask & NIS_HIDDEN)) {
                found->hidden = (item.dwState & NIS_HIDDEN) != 0;
            }
            break;
        case NIM_DELETE:
            entries.erase(found);
            break;
        default: return false;
        }
        return true;
    }
    void reap() {
        entries.erase(std::remove_if(entries.begin(), entries.end(),
            [](const auto &row) { return !ours(row.data.hWnd); }), entries.end());
    }
    size_t overflow() const {
        const auto count = static_cast<size_t>(std::count_if(entries.begin(), entries.end(),
            [](const auto &row) { return !row.hidden; }));
        return count > visibleSlots ? count - visibleSlots : 0;
    }
    bool invoke(const NOTIFYICONDATAW &item, UINT event) {
        auto found = lookup(item);
        if (found == entries.end() || found->hidden || !ours(found->data.hWnd)) return false;
        const auto &icon = found->data;
        // Version 4 packs the signed screen position in wParam and
        // the notification code + 16-bit id in lParam.
        const WPARAM wp = found->modern ? MAKEWPARAM(anchorX, anchorY) : icon.uID;
        const LPARAM lp = found->modern ? MAKELPARAM(event, icon.uID) : static_cast<LPARAM>(event);
        return SendMessageW(icon.hWnd, icon.uCallbackMessage, wp, lp) == 1;
    }
};

struct Client {
    NOTIFYICONDATAW icon{};
    bool modern = false;
    bool restore = true;
    UINT recreated = 0;
    Host *host = nullptr;
    unsigned rebuilds = 0;
    std::vector<UINT> calls;

    bool add() const {
        return host->receive(NIM_ADD, icon) && (!modern || host->receive(NIM_SETVERSION, icon));
    }
    static LRESULT CALLBACK procedure(HWND hwnd, UINT message, WPARAM wp, LPARAM lp) {
        auto *self = reinterpret_cast<Client *>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
        if (self && message == callback) {
            if (self->modern) {
                if (HIWORD(lp) != self->icon.uID || static_cast<short>(LOWORD(wp)) != anchorX
                        || static_cast<short>(HIWORD(wp)) != anchorY) return 0;
                self->calls.push_back(LOWORD(lp));
            } else {
                if (wp != self->icon.uID) return 0;
                self->calls.push_back(static_cast<UINT>(lp));
            }
            return 1;
        }
        if (self && message == self->recreated) {
            ++self->rebuilds;
            return self->restore && self->add();
        }
        return DefWindowProcW(hwnd, message, wp, lp);
    }
    void init(Host &owner, Window &win, UINT id, bool guid) {
        host = &owner;
        modern = guid;
        recreated = RegisterWindowMessageW(L"TaskbarCreated");
        require(recreated != 0, "tray-private-rebuild-id");
        win.hwnd = CreateWindowExW(0, L"LimenLabTrayClient", L"", 0, 0, 0, 0, 0, HWND_MESSAGE,
            nullptr, GetModuleHandleW(nullptr), nullptr);
        require(ours(win.hwnd), "tray-private-client");
        SetWindowLongPtrW(win.hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(this));
        icon.cbSize = sizeof(icon);
        icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        icon.uCallbackMessage = callback;
        icon.uID = id;
        icon.hWnd = win.hwnd;
        icon.hIcon = LoadIconW(nullptr, IDI_APPLICATION);
        require(wcscpy_s(icon.szTip, L"Limen 测试") == 0, "tray-tip");
        if (modern) {
            icon.uFlags |= NIF_GUID;
            require(SUCCEEDED(CoCreateGuid(&icon.guidItem)), "tray-guid");
            icon.uVersion = NOTIFYICON_VERSION_4;
        }
        require(add() && !add(), "tray-add-or-duplicate");
    }
};

void run() {
    const auto module = GetModuleHandleW(nullptr);
    WNDCLASSW cls{};
    cls.lpfnWndProc = Client::procedure;
    cls.hInstance = module;
    cls.lpszClassName = L"LimenLabTrayClient";
    require(RegisterClassW(&cls) != 0, "tray-client-class");
    Host host;
    Client legacy, modern, idle;
    Window a, b, c;
    legacy.init(host, a, 0x12340017, false);
    modern.init(host, b, 23, true);
    idle.init(host, c, legacy.icon.uID, false);
    idle.restore = false;
    require(host.overflow() == 2, "tray-overflow");
    auto change = modern.icon;
    // GUID identity survives a different numeric id. A separate client
    // cannot change the registration by presenting the same GUID.
    change.uID = 42;
    change.uFlags = NIF_GUID | NIF_STATE | NIF_TIP;
    change.dwStateMask = change.dwState = NIS_HIDDEN;
    require(wcscpy_s(change.szTip, L"已更新 · 1") == 0 && host.receive(NIM_MODIFY, change)
        && wstring(host.lookup(modern.icon)->data.szTip) == L"已更新 · 1"
        && !host.invoke(modern.icon, WM_LBUTTONUP) && modern.calls.empty()
        && host.overflow() == 1, "tray-visibility");
    change.hWnd = a.hwnd;
    change.dwState = 0;
    require(!host.receive(NIM_MODIFY, change), "tray-owner");
    change.hWnd = b.hwnd;
    require(host.receive(NIM_MODIFY, change) && host.overflow() == 2, "tray-show");
    const std::vector<UINT> traditional{WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK,
        WM_RBUTTONDOWN, WM_RBUTTONUP};
    const std::vector<UINT> recent{WM_LBUTTONUP, WM_LBUTTONDBLCLK, WM_CONTEXTMENU,
        NIN_SELECT, NIN_KEYSELECT, NIN_POPUPOPEN, NIN_POPUPCLOSE};
    for (auto code : traditional) require(host.invoke(legacy.icon, code), "tray-id-callback");
    for (auto code : recent) require(host.invoke(modern.icon, code), "tray-guid-callback");
    require(legacy.calls == traditional && modern.calls == recent && idle.calls.empty(),
            "tray-callback-order");
    host.entries.clear();
    for (Client *app : {&legacy, &modern, &idle}) {
        // Directed, never HWND_BROADCAST.
        SendMessageW(app->icon.hWnd, app->recreated, 0, 0);
        require(app->rebuilds == 1, "tray-rebuild-count");
    }
    require(host.entries.size() == 2 && host.lookup(idle.icon) == host.entries.end()
        && host.invoke(modern.icon, NIN_KEYSELECT) && modern.calls.size() == recent.size() + 1
        && !modern.add(), "tray-rebuild");
    require(host.receive(NIM_DELETE, modern.icon) && !host.receive(NIM_DELETE, modern.icon)
        && !host.invoke(modern.icon, WM_LBUTTONUP), "tray-delete");
    a.close();
    host.reap();
    require(host.entries.empty(), "tray-stale-entry");
    b.close();
    c.close();
    require(UnregisterClassW(cls.lpszClassName, module) != 0, "tray-unregister");
    std::cout << "synthetic_tray=id+guid events=ok visibility=ok rebuild=2/3 "
                 "non_registering_client=unavailable real_shell_receiver=untested\n";
}
} // namespace tray_sample
