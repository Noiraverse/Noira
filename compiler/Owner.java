// Lets Android make an app with `owner` in its app.txt the owner of the phone, which can pause other apps and forbid some things. Android
// only takes a class of this kind for it, and `Phone.java` does the rest.
package noira;

import android.app.admin.DeviceAdminReceiver;

public class Owner extends DeviceAdminReceiver {
}
