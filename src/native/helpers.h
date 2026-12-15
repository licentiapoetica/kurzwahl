#pragma once
#include "rust/cxx.h"

// Application setup that cxx-qt-lib does not expose.
void kwSetupApplication(rust::Str desktopFileName);

// Development aid: saves every visible Qt Quick window as `<prefix>-w<n>.png`.
void kwGrabWindows(rust::Str prefix);
