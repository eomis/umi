#import <Carbon/Carbon.h>
#import <UserNotifications/UserNotifications.h>

// Only numeric routing metadata crosses this boundary.
extern void umi_activate(int64_t id, int64_t due);

static EventHotKeyRef hotKey;
static EventHandlerRef handler;
static const EventHotKeyID shortcutID = {0x554D4921, 1};

static OSStatus pressed(EventHandlerCallRef next, EventRef event, void *context) {
    (void)next; (void)context;
    EventHotKeyID key;
    if (GetEventParameter(event, kEventParamDirectObject, typeEventHotKeyID,
                          NULL, sizeof(key), NULL, &key) != noErr ||
        key.signature != shortcutID.signature || key.id != shortcutID.id)
        return eventNotHandledErr;
    umi_activate(-1, 0);
    return noErr;
}

// Called on the Tauri event loop. No global keystroke monitor or accessibility grant.
bool umi_shortcut(void *window, bool enabled) {
    (void)window;
    if (enabled == (hotKey != NULL)) return true;
    if (!enabled) {
        if (UnregisterEventHotKey(hotKey) != noErr) return false;
        hotKey = NULL;
        return true;
    }
    if (!handler) {
        EventTypeSpec event = {kEventClassKeyboard, kEventHotKeyPressed};
        if (InstallApplicationEventHandler(pressed, 1, &event, NULL, &handler) != noErr)
            return false;
    }
    return RegisterEventHotKey(kVK_ANSI_U, cmdKey | shiftKey, shortcutID,
                               GetApplicationEventTarget(), 0, &hotKey) == noErr;
}

@interface UMINotifications : NSObject <UNUserNotificationCenterDelegate>
@end
@implementation UMINotifications
- (void)userNotificationCenter:(UNUserNotificationCenter *)center
       willPresentNotification:(UNNotification *)notification
         withCompletionHandler:(void (^)(UNNotificationPresentationOptions))finish {
    finish(UNNotificationPresentationOptionBanner | UNNotificationPresentationOptionList);
}
- (void)userNotificationCenter:(UNUserNotificationCenter *)center
didReceiveNotificationResponse:(UNNotificationResponse *)response
         withCompletionHandler:(void (^)(void))finish {
    if ([response.actionIdentifier isEqual:UNNotificationDefaultActionIdentifier]) {
        NSDictionary *info = response.notification.request.content.userInfo;
        umi_activate([info[@"date"] longLongValue], [info[@"due"] longLongValue]);
    }
    finish();
}
@end

static UNUserNotificationCenter *center(void) {
    // currentNotificationCenter can raise when run as an unbundled CLI.
    if (!NSBundle.mainBundle.bundleIdentifier ||
        ![NSBundle.mainBundle.bundlePath.pathExtension isEqualToString:@"app"]) return nil;
    static UMINotifications *delegate;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        delegate = [UMINotifications new];
        UNUserNotificationCenter.currentNotificationCenter.delegate = delegate;
    });
    return UNUserNotificationCenter.currentNotificationCenter;
}

// Both operations run on background threads. Never ask for access on launch.
bool umi_permission(bool request) {
    @autoreleasepool {
        UNUserNotificationCenter *notifications = center();
        if (!notifications) return false;
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        __block BOOL allowed = NO;
        if (request) {
            [notifications requestAuthorizationWithOptions:UNAuthorizationOptionAlert
                                        completionHandler:^(BOOL granted, NSError *error) {
                allowed = granted && !error;
                dispatch_semaphore_signal(done);
            }];
        } else {
            [notifications getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *settings) {
                allowed = settings.authorizationStatus == UNAuthorizationStatusAuthorized ||
                          settings.authorizationStatus == UNAuthorizationStatusProvisional;
                dispatch_semaphore_signal(done);
            }];
        }
        return dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 30 * NSEC_PER_SEC)) == 0 && allowed;
    }
}

bool umi_notify(int64_t id, int64_t due, bool chinese) {
    @autoreleasepool {
        if (!umi_permission(false)) return false;
        UNMutableNotificationContent *content = [UNMutableNotificationContent new];
        content.title = @"UMI";
        content.body = id ? (chinese ? @"有一条提醒到期了。" : @"A reminder is due.")
                          : (chinese ? @"多条提醒已到期，打开查看。" : @"Several reminders are due.");
        content.userInfo = @{@"date": @(id), @"due": @(due)};
        NSString *key = [NSString stringWithFormat:@"umi-%lld-%lld", id, due];
        UNNotificationRequest *note = [UNNotificationRequest requestWithIdentifier:key
                                                                           content:content trigger:nil];
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        __block BOOL accepted = NO;
        [center() addNotificationRequest:note withCompletionHandler:^(NSError *error) {
            accepted = !error;
            dispatch_semaphore_signal(done);
        }];
        return dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 10 * NSEC_PER_SEC)) == 0 && accepted;
    }
}
