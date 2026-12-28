// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include "GuestGuard.h"

// A short-lived process for the native logon control. It opens no window.
int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    return lab_guest::ordinaryTestSubject() ? 0 : 2;
}
