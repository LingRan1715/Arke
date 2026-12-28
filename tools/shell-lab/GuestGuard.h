// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

#pragma once
#include <windows.h>
#include <wtsapi32.h>
#include <string>
#include <iterator>

namespace lab_guest {
constexpr wchar_t account[] = L"LimenLabUser";

inline bool hyperV() {
    auto matches = [](const wchar_t *name, const wchar_t *expected) {
        wchar_t value[256]{};
        DWORD size = sizeof(value);
        return RegGetValueW(HKEY_LOCAL_MACHINE, L"HARDWARE\\DESCRIPTION\\System\\BIOS", name,
                RRF_RT_REG_SZ, nullptr, value, &size) == ERROR_SUCCESS && !_wcsicmp(value, expected);
    };
    return matches(L"SystemManufacturer", L"Microsoft Corporation")
        && matches(L"SystemProductName", L"Virtual Machine");
}

inline std::wstring sessionField(DWORD session, WTS_INFO_CLASS fieldName) {
    LPWSTR text{};
    DWORD bytes = 0;
    if (!WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, session, fieldName, &text, &bytes))
        return {};
    std::wstring value = text && bytes >= sizeof(wchar_t) ? text : L"";
    WTSFreeMemory(text);
    return value;
}

// A filtered administrator can appear unelevated. The guest must use a separate
// standard account, and never the administrator kept available for recovery.
constexpr bool standardToken(TOKEN_ELEVATION_TYPE kind, bool elevated, bool administrator) {
    return kind == TokenElevationTypeDefault && !elevated && !administrator;
}
static_assert(standardToken(TokenElevationTypeDefault, false, false));
static_assert(!standardToken(TokenElevationTypeLimited, false, false));
static_assert(!standardToken(TokenElevationTypeFull, true, true));
static_assert(!standardToken(TokenElevationTypeDefault, false, true));
static_assert(!standardToken(TokenElevationTypeDefault, true, false));

inline bool ordinaryTestSubject() {
    if (!hyperV()) return false;
    DWORD session{};
    wchar_t machine[MAX_COMPUTERNAME_LENGTH + 1]{};
    DWORD size = static_cast<DWORD>(std::size(machine));
    if (!ProcessIdToSessionId(GetCurrentProcessId(), &session) || !session
            || !GetComputerNameW(machine, &size)
            || _wcsicmp(sessionField(session, WTSUserName).c_str(), account)
            || _wcsicmp(sessionField(session, WTSDomainName).c_str(), machine)) return false;
    wchar_t user[257]{};
    size = static_cast<DWORD>(std::size(user));
    if (!GetUserNameW(user, &size) || _wcsicmp(user, account)) return false;
    HANDLE token{};
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &token)) return false;
    TOKEN_ELEVATION elevation{};
    TOKEN_ELEVATION_TYPE kind{};
    DWORD bytes{};
    const auto ok = GetTokenInformation(token, TokenElevation, &elevation, sizeof(elevation), &bytes)
        && GetTokenInformation(token, TokenElevationType, &kind, sizeof(kind), &bytes);
    CloseHandle(token);
    if (!ok) return false;
    alignas(SID) BYTE admins[SECURITY_MAX_SID_SIZE]{};
    bytes = sizeof(admins);
    BOOL administrator{};
    return CreateWellKnownSid(WinBuiltinAdministratorsSid, nullptr, admins, &bytes)
        && CheckTokenMembership(nullptr, admins, &administrator)
        && standardToken(kind, elevation.TokenIsElevated != 0, administrator != FALSE);
}
} // namespace lab_guest
