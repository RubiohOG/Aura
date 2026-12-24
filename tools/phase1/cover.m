#import <Cocoa/Cocoa.h>
#include <unistd.h>
// Cover a muted test instance only when macOS left it almost entirely off the left edge.
// Never focus these windows, display them on top of other apps or intercept clicks.
int main(int argc, char **argv) {
    if (argc != 3) return 2;
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        [NSApp finishLaunching];
        int target=0;
        CGRect rect=CGRectZero;
        NSArray *items = CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly, kCGNullWindowID));
        int matches=0;
        for (NSDictionary *info in items) {
            int pid = [info[(id)kCGWindowOwnerPID] intValue];
            if (pid != atoi(argv[1])) continue;
            CGRect frame;
            if (!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(id)kCGWindowBounds],&frame)) continue;
            if (!CGSizeEqualToSize(frame.size, CGSizeMake(1240,780)) &&
                !CGSizeEqualToSize(frame.size, CGSizeMake(400,112)) &&
                !CGSizeEqualToSize(frame.size, CGSizeMake(292,58))) continue;
            if (matches) return 3;
            target=[info[(id)kCGWindowNumber] intValue];
            rect=frame;
            matches++;
        }
        if(!target || matches!=1) return 4;
        rect.origin.y=NSMaxY(NSScreen.screens.firstObject.frame)-CGRectGetMaxY(rect);
        for (NSScreen *s in NSScreen.screens) {
            if(NSWidth(NSIntersectionRect(s.frame,rect)) > 42) return 5;
        }
        NSWindow *win=[[NSWindow alloc] initWithContentRect:rect styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        win.opaque=YES;
        win.hasShadow=NO;
        win.ignoresMouseEvents=YES;
        win.backgroundColor=[NSColor colorWithRed:0.045 green:0.066 blue:0.09 alpha:1];
        [win setFrame:rect display:YES];
        if(!NSEqualRects(win.frame,rect)) return 6;
        [win orderWindow:NSWindowAbove relativeTo:target];
        printf("Cover %.0f %.0f %.0f %.0f\n",rect.origin.x,rect.origin.y,rect.size.width,rect.size.height);
        fflush(stdout);
        [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:atof(argv[2])]];
        [win orderOut:nil];
    }
}
