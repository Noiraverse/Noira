// Locks the phone for an app with `locks_phone` in its app.txt. Android lets only a service of this kind do that and still open the phone with
// a finger or a face afterwards, and the person has to allow it in the settings. It hears nothing and can't read the screen.
package noira;

import android.accessibilityservice.AccessibilityService;
import android.view.accessibility.AccessibilityEvent;

public class Locker extends AccessibilityService {
    // From the class AccessibilityService of Android 9.
    static final int LOCK_SCREEN = 8;

    // The one that Android started, while it is allowed.
    static volatile Locker here;

    static boolean lock() {
        Locker one = here;
        return one != null && one.performGlobalAction(LOCK_SCREEN);
    }

    @Override
    protected void onServiceConnected() {
        here = this;
    }

    @Override
    public void onDestroy() {
        here = null;
        super.onDestroy();
    }

    @Override
    public void onAccessibilityEvent(AccessibilityEvent event) {
    }

    @Override
    public void onInterrupt() {
    }
}
