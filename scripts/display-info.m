@import Foundation;
@import CoreGraphics;
@import IOKit;

#include <dlfcn.h>
#include <math.h>

typedef CFDictionaryRef (*DisplayInfoQuery)(CGDirectDisplayID);
typedef bool (*HDRQuery)(CGDirectDisplayID);

static id registryProperty(io_registry_entry_t entry, CFStringRef key) {
    return CFBridgingRelease(IORegistryEntrySearchCFProperty(
        entry, kIOServicePlane, key, kCFAllocatorDefault, kIORegistryIterateRecursively));
}

static void readDisplay(CGDirectDisplayID display, NSDictionary *info, NSMutableDictionary *status,
                        void *coreDisplay) {
    NSNumber *width = info[@"kCGDisplayPixelWidth"];
    NSNumber *height = info[@"kCGDisplayPixelHeight"];
    if (width.unsignedIntValue > 0 && height.unsignedIntValue > 0) {
        status[@"width"] = width;
        status[@"height"] = height;
    }

    CGDisplayModeRef mode = CGDisplayCopyDisplayMode(display);
    if (mode) {
        double hz = CGDisplayModeGetRefreshRate(mode);
        if (isfinite(hz) && hz > 0) status[@"refresh_hz"] = @(hz);
        CGDisplayModeRelease(mode);
    }

    HDRQuery hdr = (HDRQuery)dlsym(coreDisplay, "CoreDisplay_Display_IsHDRModeEnabled");
    if (hdr) status[@"hdr_enabled"] = @(hdr(display));

    NSString *location = info[@"IODisplayLocation"];
    if (![location isKindOfClass:NSString.class]) return;
    io_registry_entry_t entry = IORegistryEntryCopyFromPath(kIOMainPortDefault, (__bridge CFStringRef)location);
    if (!entry) return;
    NSDictionary *attrs = registryProperty(entry, CFSTR("DisplayAttributes"));
    IOObjectRelease(entry);
    if (![attrs isKindOfClass:NSDictionary.class]) return;
    NSNumber *vrr = attrs[@"SupportsVariableRefreshRate"];
    if ([vrr isKindOfClass:NSNumber.class]) status[@"freesync_enabled"] = @(vrr.boolValue);
}

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        if (argc != 2) return 1;
        NSString *uuid = [NSString stringWithUTF8String:argv[1]];
        NSMutableDictionary *status = [NSMutableDictionary dictionary];
        void *coreDisplay = dlopen("/System/Library/Frameworks/CoreDisplay.framework/CoreDisplay", RTLD_LAZY);
        DisplayInfoQuery query = coreDisplay
            ? (DisplayInfoQuery)dlsym(coreDisplay, "CoreDisplay_DisplayCreateInfoDictionary")
            : NULL;
        if (query && uuid.length > 0) {
            uint32_t count = 0;
            if (CGGetOnlineDisplayList(0, NULL, &count) == kCGErrorSuccess && count > 0) {
                CGDirectDisplayID *displays = calloc(count, sizeof(CGDirectDisplayID));
                if (displays && CGGetOnlineDisplayList(count, displays, &count) == kCGErrorSuccess) {
                    for (uint32_t i = 0; i < count; i++) {
                        NSDictionary *info = CFBridgingRelease(query(displays[i]));
                        if (![info isKindOfClass:NSDictionary.class]) continue;
                        if (![info[@"kCGDisplayUUID"] isEqual:uuid]) continue;
                        readDisplay(displays[i], info, status, coreDisplay);
                        break;
                    }
                }
                free(displays);
            }
        }
        NSData *json = [NSJSONSerialization dataWithJSONObject:status options:0 error:NULL];
        if (json) fwrite(json.bytes, 1, json.length, stdout);
        putchar('\n');
        if (coreDisplay) dlclose(coreDisplay);
    }
    return 0;
}
