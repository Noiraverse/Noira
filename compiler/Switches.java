// What the bar at the top of a phone shows, and its switches, for an app with `switches_phone` in its app.txt. Android leaves some switches to
// itself, such as the ones for Wi-Fi and Bluetooth, and for these an app can only open the page where the person finds them.
package noira;

import android.content.BroadcastReceiver;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.database.ContentObserver;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraManager;
import android.media.AudioManager;
import android.net.ConnectivityManager;
import android.net.NetworkCapabilities;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.os.BatteryManager;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.PowerManager;
import android.provider.Settings;
import android.telephony.PhoneStateListener;
import android.telephony.SignalStrength;
import android.telephony.TelephonyManager;
import android.util.Log;

// Everything but `show` and `turn` runs on a thread of its own, because some answers of Android take a while.
class Switches {
    final Phone phone;
    final Handler here;
    final AudioManager sound;
    final CameraManager cameras;
    final int brightest;
    // The camera with a light, or none.
    String light;
    boolean lit;
    int bars;
    String told = "";
    final Runnable tell = new Runnable() {
        @Override
        public void run() {
            // Nobody sees the app, so it shouldn't wake up.
            if (phone.stopped) {
                return;
            }
            String now = state();
            if (!now.equals(told)) {
                told = now;
                phone.saySwitches(now);
            }
        }
    };

    Switches(Phone phone) {
        this.phone = phone;
        HandlerThread thread = new HandlerThread("switches");
        thread.start();
        here = new Handler(thread.getLooper());
        sound = (AudioManager) phone.getSystemService(Context.AUDIO_SERVICE);
        cameras = (CameraManager) phone.getSystemService(Context.CAMERA_SERVICE);
        brightest = brightest();
        here.post(new Runnable() {
            @Override
            public void run() {
                listen();
            }
        });
    }

    // Says what changed, once when several things do at the same time.
    void show() {
        here.removeCallbacks(tell);
        here.postDelayed(tell, 40);
    }

    void listen() {
        BroadcastReceiver hears = new BroadcastReceiver() {
            @Override
            public void onReceive(Context context, Intent news) {
                show();
            }
        };
        // Only Android itself can send these.
        IntentFilter news = new IntentFilter(Intent.ACTION_BATTERY_CHANGED);
        for (String each : new String[] {Intent.ACTION_AIRPLANE_MODE_CHANGED, AudioManager.RINGER_MODE_CHANGED_ACTION,
                PowerManager.ACTION_POWER_SAVE_MODE_CHANGED, ConnectivityManager.CONNECTIVITY_ACTION, WifiManager.RSSI_CHANGED_ACTION,
                WifiManager.WIFI_STATE_CHANGED_ACTION, "android.media.VOLUME_CHANGED_ACTION"}) {
            news.addAction(each);
        }
        phone.getApplicationContext().registerReceiver(hears, news);
        ContentObserver sees = new ContentObserver(here) {
            @Override
            public void onChange(boolean own) {
                show();
            }
        };
        ContentResolver all = phone.getContentResolver();
        all.registerContentObserver(Settings.System.getUriFor(Settings.System.ACCELEROMETER_ROTATION), false, sees);
        all.registerContentObserver(Settings.System.getUriFor(Settings.System.SCREEN_BRIGHTNESS), false, sees);
        all.registerContentObserver(Settings.Global.getUriFor(Settings.Global.BLUETOOTH_ON), false, sees);
        try {
            for (String each : cameras.getCameraIdList()) {
                CameraCharacteristics about = cameras.getCameraCharacteristics(each);
                Integer side = about.get(CameraCharacteristics.LENS_FACING);
                if (light == null && Boolean.TRUE.equals(about.get(CameraCharacteristics.FLASH_INFO_AVAILABLE))
                        && side != null && side == CameraCharacteristics.LENS_FACING_BACK) {
                    light = each;
                }
            }
            cameras.registerTorchCallback(new CameraManager.TorchCallback() {
                @Override
                public void onTorchModeChanged(String camera, boolean on) {
                    if (camera.equals(light)) {
                        lit = on;
                        show();
                    }
                }
            }, here);
        } catch (Exception e) {
            Log.w("Noira", "Can't ask for the light of the camera", e);
        }
        try {
            // Needs no permission. It calls the thread that it is made on.
            ((TelephonyManager) phone.getSystemService(Context.TELEPHONY_SERVICE)).listen(new PhoneStateListener() {
                @Override
                public void onSignalStrengthsChanged(SignalStrength now) {
                    bars = now.getLevel();
                    show();
                }
            }, PhoneStateListener.LISTEN_SIGNAL_STRENGTHS);
        } catch (Exception e) {
            // A tablet can have no such thing.
        }
        show();
    }

    // One thing in each line: a word and what it is. Yes is 1 and no is 0. Parts of a whole go from 0 to 1000.
    String state() {
        StringBuilder out = new StringBuilder();
        ContentResolver all = phone.getContentResolver();
        Intent battery = phone.getApplicationContext().registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        if (battery != null) {
            int most = Math.max(battery.getIntExtra(BatteryManager.EXTRA_SCALE, 100), 1);
            put(out, "battery", battery.getIntExtra(BatteryManager.EXTRA_LEVEL, 0) * 100 / most);
            put(out, "charging", battery.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0 ? 1 : 0);
        }
        put(out, "saver", ((PowerManager) phone.getSystemService(Context.POWER_SERVICE)).isPowerSaveMode() ? 1 : 0);
        put(out, "airplane", Settings.Global.getInt(all, Settings.Global.AIRPLANE_MODE_ON, 0));
        put(out, "bluetooth", Settings.Global.getInt(all, Settings.Global.BLUETOOTH_ON, 0) != 0 ? 1 : 0);
        put(out, "turns", Settings.System.getInt(all, Settings.System.ACCELEROMETER_ROTATION, 0));
        try {
            WifiManager wifi = (WifiManager) phone.getApplicationContext().getSystemService(Context.WIFI_SERVICE);
            put(out, "wifi", wifi.isWifiEnabled() ? 1 : 0);
            ConnectivityManager nets = (ConnectivityManager) phone.getSystemService(Context.CONNECTIVITY_SERVICE);
            NetworkCapabilities now = nets.getNetworkCapabilities(nets.getActiveNetwork());
            boolean byWifi = now != null && now.hasTransport(NetworkCapabilities.TRANSPORT_WIFI);
            put(out, "by_wifi", byWifi ? 1 : 0);
            put(out, "by_mobile", now != null && !byWifi && now.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) ? 1 : 0);
            if (byWifi) {
                put(out, "wifi_bars", WifiManager.calculateSignalLevel(wifi.getConnectionInfo().getRssi(), 5));
            }
        } catch (Exception e) {
            Log.w("Noira", "Can't ask for the network", e);
        }
        TelephonyManager calls = (TelephonyManager) phone.getSystemService(Context.TELEPHONY_SERVICE);
        put(out, "mobile_bars", calls != null && calls.getSimState() == TelephonyManager.SIM_STATE_READY ? bars : -1);
        put(out, "torch", light == null ? -1 : lit ? 1 : 0);
        put(out, "sound", sound.getRingerMode());
        put(out, "volume", sound.getStreamVolume(AudioManager.STREAM_MUSIC) * 1000
                / Math.max(sound.getStreamMaxVolume(AudioManager.STREAM_MUSIC), 1));
        int bright = Settings.System.getInt(all, Settings.System.SCREEN_BRIGHTNESS, 0);
        put(out, "brightness", (int) Math.round(Math.sqrt(Math.min(bright / (double) brightest, 1)) * 1000));
        put(out, "may_change", Settings.System.canWrite(phone) ? 1 : 0);
        return out.toString();
    }

    static void put(StringBuilder out, String word, int what) {
        out.append(word).append(' ').append(what).append('\n');
    }

    // Phones count the brightness up to different numbers. ColorOS has its own, and Android says 255 there all the same.
    int brightest() {
        try {
            String own = (String) Class.forName("android.os.SystemProperties").getMethod("get", String.class)
                    .invoke(null, "sys.oplus.multibrightness");
            if (own != null && !own.isEmpty() && Integer.parseInt(own) > 0) {
                return Integer.parseInt(own);
            }
        } catch (Exception e) {
            // Another phone.
        }
        int id = phone.getResources().getIdentifier("config_screenBrightnessSettingMaximum", "integer", "android");
        return id == 0 ? 255 : Math.max(phone.getResources().getInteger(id), 1);
    }

    // `asked` is a word and what it should be, as in `state`. False when Android needs a permission for it first, or doesn't have it.
    // The rest comes later, so that a finger on a slider waits for nothing.
    boolean turn(String asked) {
        final String word = asked.split(" ")[0];
        final int what = Integer.parseInt(asked.split(" ")[1]);
        if ((word.equals("brightness") || word.equals("turns")) && !Settings.System.canWrite(phone) || word.equals("torch") && light == null) {
            return false;
        }
        if (!word.equals("brightness") && !word.equals("turns") && !word.equals("torch") && !word.equals("volume") && !word.equals("sound")) {
            return false;
        }
        here.post(new Runnable() {
            @Override
            public void run() {
                try {
                    set(word, what);
                } catch (Exception e) {
                    Log.w("Noira", "Can't change " + word, e);
                }
                // Also when nothing changed, because the program may show what it asked for.
                told = "";
                show();
            }
        });
        return true;
    }

    void set(String word, int what) throws Exception {
        if (word.equals("torch")) {
            cameras.setTorchMode(light, what != 0);
        } else if (word.equals("sound")) {
            // Silence belongs to "Do not disturb", which needs a permission of its own.
            sound.setRingerMode(what);
        } else if (word.equals("volume")) {
            sound.setStreamVolume(AudioManager.STREAM_MUSIC, Math.round(what * sound.getStreamMaxVolume(AudioManager.STREAM_MUSIC) / 1000f), 0);
        } else if (word.equals("turns")) {
            Settings.System.putInt(phone.getContentResolver(), Settings.System.ACCELEROMETER_ROTATION, what);
        } else {
            // Eyes see a step in the dark more than one in the light. A screen that is all dark would leave no way back.
            double much = Math.max(what, 60) / 1000.0;
            Settings.System.putInt(phone.getContentResolver(), Settings.System.SCREEN_BRIGHTNESS,
                    Math.max((int) Math.round(much * much * brightest), 1));
        }
    }

    // Opens a page of the settings. False when this phone has none of them.
    static boolean open(Phone phone, String page) {
        String[] pages;
        if (page.equals("internet")) {
            // A sheet from below, since Android 10.
            pages = new String[] {"android.settings.panel.action.INTERNET_CONNECTIVITY", Settings.ACTION_WIFI_SETTINGS};
        } else if (page.equals("bluetooth")) {
            pages = new String[] {Settings.ACTION_BLUETOOTH_SETTINGS};
        } else if (page.equals("airplane")) {
            pages = new String[] {Settings.ACTION_AIRPLANE_MODE_SETTINGS, Settings.ACTION_WIRELESS_SETTINGS};
        } else if (page.equals("battery")) {
            pages = new String[] {Settings.ACTION_BATTERY_SAVER_SETTINGS, Intent.ACTION_POWER_USAGE_SUMMARY};
        } else if (page.equals("change")) {
            pages = new String[] {Settings.ACTION_MANAGE_WRITE_SETTINGS};
        } else {
            pages = new String[] {Settings.ACTION_SETTINGS};
        }
        for (String each : pages) {
            Intent opens = new Intent(each).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            if (page.equals("change")) {
                opens.setData(Uri.parse("package:" + phone.getPackageName()));
            }
            try {
                phone.startActivity(opens);
                return true;
            } catch (Exception e) {
                // The next one is older, and more phones have it.
            }
        }
        return false;
    }
}
