// The part of an app that Android only takes from Java: text from its keyboards, what is copied, the other apps, and sound, which needs a
// thread that is never late. Everything else is in Noira.
//
// The program gets one end of five sockets, whose numbers are in the variables NOIRA_KEYS, NOIRA_COPIES, NOIRA_APPS, NOIRA_SOUNDS and
// NOIRA_TURNS. In the first four, a message is a number for what it is, how many bytes follow, and those bytes. Numbers have 32 bits,
// with the lowest byte first. NOIRA_RATE is how many pictures a second the screen can show at most, times 1,000. NOIRA_WALLPAPER is 1 when
// the wallpaper of the phone shows through the window, wherever the program leaves it clear.
//
// Rebuild `phone.dex` after a change. CONTRIBUTING.md says how.
package noira;

import android.app.ActivityOptions;
import android.app.Application;
import android.app.Instrumentation;
import android.app.NativeActivity;
import android.app.WallpaperManager;
import android.app.admin.DevicePolicyManager;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.content.res.TypedArray;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.drawable.Drawable;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioTrack;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.os.ParcelFileDescriptor;
import android.provider.Settings;
import android.system.Os;
import android.system.OsConstants;
import android.text.Editable;
import android.text.InputType;
import android.text.Selection;
import android.util.Log;
import android.view.ActionMode;
import android.view.Choreographer;
import android.view.Display;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MenuItem;
import android.view.View;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import java.io.BufferedReader;
import java.io.DataInputStream;
import java.io.File;
import java.io.FileDescriptor;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.FileReader;
import java.io.InputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

public class Phone extends NativeActivity implements Runnable {
    // To the program: letters that are done, the word that isn't, how much to delete before and after the cursor, and a key.
    static final int TYPED = 1, WORD = 2, DELETE = 3, KEY = 4;
    // Also to it: there is a new picture of the widget with this number, and the number of one that a person added, or -1.
    static final int WIDGET_CHANGED = 5, WIDGET_ADDED = 6;
    // And what an app's own Java part says to it.
    static final int OWN_WORDS = 7;
    // An app came, went or changed, with its package. The program hears of these from when it asks for the apps for the first time.
    static final int APP_CHANGED = 8;
    // What the bar at the top of the phone shows, and how its switches are, as lines of `Switches.state`. It comes after HEAR_SWITCHES, and
    // then whenever something changes while the app can be seen.
    static final int SWITCHES = 9;
    // From the program: open the keyboard for a text or for a password, close it, and show the menu with "Copy" and "Paste" or take it
    // away. For the menu, two numbers follow: where the finger is, in dots from the left and the top of what the program draws.
    // AROUND is the text around the cursor, after four numbers: how many messages the program had by then, how many bytes are before the
    // selected part and how many are in it, and 1 when it begins with the whole text plus 2 when it ends with that.
    static final int TEXT = 1, SECRET = 2, CLOSE = 3, MENU = 4, NO_MENU = 5, AROUND = 6;
    // From the program, once: it wants to hear of the button for going back, as the key of Android for that. Then the button does nothing
    // else, and the program closes the app itself. Without this, the button leaves the app. The key for the home screen comes too, when the
    // person goes there while this app is the home screen and is open already.
    static final int BACK = 7;
    // And it wants the app to leave the screen, as the button does without that.
    static final int LEAVE = 8;
    // Android waits for the first picture on a new screen before it shows the app, such as the home screen behind an app that shrinks. With
    // TELLS_SHOWN, sent once, the program promises SHOWN for the first picture after each message that the screen is empty. Without that, or
    // when none comes in time, Android goes on.
    static final int TELLS_SHOWN = 9, SHOWN = 10;
    static final int LONGEST_WAIT = 500;
    // For the widgets of other apps, which are in `Widgets.java`. SHOW_WIDGET has its number, and how wide and how high it is. TOUCH_WIDGET has the
    // number, what the finger does in the numbers of the class MotionEvent, and where. ADD_WIDGET has the "package/class" of a kind, and
    // REMOVE_WIDGET a number.
    static final int SHOW_WIDGET = 11, TOUCH_WIDGET = 12, ADD_WIDGET = 13, REMOVE_WIDGET = 14;
    // OWN_BAR hides the bar of Android at the top while this app is in front, with a number that is 0 to bring it back. HEAR_SWITCHES is above.
    static final int OWN_BAR = 15, HEAR_SWITCHES = 16;
    // Through the other socket: copy this text, or say what was copied. Each gets one message back, with the same number. The
    // program waits for it, so it comes from a thread of its own.
    static final int COPY = 1, PASTE = 2;
    // Through the third one, with an answer in the same way: the apps that a person can open, each as "package/class", a zero, its name
    // and a zero. The icon of one, for how many dots a side has and "package/class", as red, green, blue and alpha of each dot. With
    // 65536 more, it comes without the shape that the phone gives to icons. And open
    // one, which gives a byte back when it worked. Android only shows the others to an app that asks for them in its manifest.
    // OPEN_FROM lets the other app come out of a place on the screen: left, top, width and height come before "package/class", and then
    // how: 0 shows more and more of it, 1 lets it grow, and 2 has no animation. Some phones have their own animation for all apps.
    // PLACES says where the icons of a home screen are, in place of those before: for each the same four numbers, "package/class" and a zero.
    // WALLPAPER makes a picture the wallpaper of the phone: 1 for the home screen, 2 for the locked one or 3 for both, how wide and how high
    // it is, and its dots as those of an icon. It needs `sets_wallpaper` in app.txt.
    static final int APPS = 1, ICON = 2, OPEN = 3, OPEN_FROM = 5, PLACES = 6, WALLPAPER = 7;
    // APPS_NOW is APPS with a third text for each app, which is "1" when it is paused.
    // These are for the owner of the phone, which only an app with `owner` in app.txt can be. OWNS gives a byte back when it is. PAUSE has a
    // number that is 0 to let apps go on, and then their "package/class", each with a zero. It answers with a byte and those that Android
    // didn't take, in the same way. FORBID has such a number too, and then what a person can't do, from the class UserManager of Android,
    // and gives a byte back when that holds now. After LEAVE_PHONE, the app isn't the owner any more.
    // OWNER_SAYS has two texts, each with a zero: what the locked screen says about the owner, and what a person reads who opens a paused app
    // or does something that is forbidden. An empty one gives the words of Android back.
    static final int APPS_NOW = 8, OWNS = 9, PAUSE = 10, FORBID = 11, LEAVE_PHONE = 12;
    // NOTIFICATIONS opens them, which needs `opens_notifications` in app.txt. LOCK locks the phone, MAY_LOCK says whether the person allowed that,
    // and ASK_TO_LOCK opens the page of the settings for it. These need `locks_phone`. Each gives a byte back when it worked.
    static final int NOTIFICATIONS = 13, LOCK = 14, MAY_LOCK = 15, ASK_TO_LOCK = 16, OWNER_SAYS = 17;
    // The kinds of widgets that there are, each with four texts and a zero after each of them. What one looks like, for the longest side and
    // its "package/class". And the last picture of a widget, for its number. Pictures begin with how wide and how high they are.
    static final int WIDGETS = 18, WIDGET_PREVIEW = 19, WIDGET_PICTURE = 20;
    // A question for an app's own Java part.
    static final int OWN_QUESTION = 21;
    // SWITCH has a word and a number, such as "torch 1", and SETTINGS_PAGE the name of a page. `Switches.java` knows them. Both need
    // `switches_phone` in app.txt, and give a byte back when it worked.
    static final int SWITCH = 22, SETTINGS_PAGE = 23;
    static final int SUSPENDED = 1 << 30;
    // Through the fourth one, with an answer too. A stream has any number, and begins when it is named first. It has 48,000 frames in
    // a second, each with a float for left and one for right. SOUND puts some at a place that is counted in frames from the start of the
    // stream, 8 bytes behind the number, and they can still be written over until they play. Where nothing is, there is silence. The
    // answer to SOUND and WHERE is the frame that plays next, in 8 bytes.
    static final int SOUND = 1, WHERE = 2, END = 3;
    // The fifth one has no messages. For each byte from the program, 12 come back at the next turn of the screen: when that began, in
    // microseconds of the clock that System.nanoTime reads, and how many turns there are now in 1,000 seconds.

    FileOutputStream to;
    DataInputStream from;
    ClipboardManager copies;
    Box box;
    Typing typing;
    ActionMode menu;
    // How many messages went to the program.
    int sent;
    // What the program said last of the text around the cursor.
    String around = "";
    int picksFrom, picksTo;
    int does;
    boolean hearsBack;
    boolean tellsShown;
    boolean hearsApps;
    // Lets Android go on, while it waits for a picture.
    Runnable goesOn;
    // Where icons are on the screen, by "package/class" and by the package alone.
    volatile HashMap<String, RectF> places = new HashMap<String, RectF>();
    float rate;
    final HashMap<Integer, Stream> streams = new HashMap<Integer, Stream>();
    boolean silent;
    // From when the program shows the first one.
    volatile Widgets widgets;
    // From when the program asks for them.
    volatile Switches switches;
    // What the program may still take, and the last number.
    final HashMap<Integer, Object> lent = new HashMap<Integer, Object>();
    int lastLent;
    Object given;
    // Whether the first picture was on the screen, and what waits for that. `stopped` says that nobody sees the app.
    boolean wasShown;
    volatile boolean stopped;
    final ArrayList<byte[]> later = new ArrayList<byte[]>();
    // For a program that lies over other apps: whether this one does, the window that it draws into now, and the one whose
    // fingers it gets.
    boolean over;
    Pane pane, hears;

    // Starts the program without a screen of its own, so that it can draw into a `Pane` over other apps. The app in front goes on, which it
    // wouldn't below an activity. `which` has to be in the manifest like any activity, and `c` is usually a service of the app. Android needs a
    // permission for such windows, and what it asks of a service that goes on without the person. Only call it once for each process, and in
    // its main thread. It waits until `use` of a pane gives the program its first window.
    public static <T extends Phone> T startOver(Context c, Class<T> which) throws Exception {
        ComponentName name = new ComponentName(c, which);
        ActivityInfo about = c.getPackageManager().getActivityInfo(name, 0);
        Instrumentation makes = new Instrumentation();
        // Android has this for tests of activities. The activity works, but nobody but us knows of it.
        T made = which.cast(makes.newActivity(which, c, null, (Application) c.getApplicationContext(), new Intent().setComponent(name), about, "",
                null, null, null));
        ((Phone) made).over = true;
        makes.callActivityOnCreate(made, null);
        makes.callActivityOnStart(made);
        return made;
    }

    @Override
    protected void onCreate(Bundle state) {
        try {
            FileDescriptor own = shared("NOIRA_KEYS");
            to = new FileOutputStream(own);
            from = new DataInputStream(new FileInputStream(own));
        } catch (Exception e) {
            // The program goes on without a keyboard.
            to = null;
        }
        copies = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        answer("NOIRA_COPIES");
        answer("NOIRA_APPS");
        answer("NOIRA_SOUNDS");
        hurry();
        turns();
        unpack();
        if (getClass() != Phone.class) {
            // An app with its own Java part can lend pictures, and only then Noice asks the graphics card for what that needs.
            try {
                Os.setenv("NOIRA_LENDS", "1", true);
            } catch (Exception e) {
                // Then it can't.
            }
        }
        boolean clear = isClear();
        // This starts the program.
        super.onCreate(state);
        if (clear) {
            // What came before makes it solid.
            getWindow().setFormat(PixelFormat.TRANSLUCENT);
        }
        box = new Box(this);
        addContentView(box, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        touchesNow();
        if (to != null) {
            start(this);
        }
    }

    // Whether the wallpaper is behind the window, which the theme in the manifest says. The program hears it too.
    boolean isClear() {
        TypedArray theme = obtainStyledAttributes(new int[] {android.R.attr.windowShowWallpaper});
        boolean clear = over || theme.getBoolean(0, false);
        theme.recycle();
        try {
            Os.setenv("NOIRA_WALLPAPER", clear ? "1" : "0", true);
        } catch (Exception e) {
            // Then the program draws a solid window.
        }
        return clear;
    }

    // Puts the files that the app brings into its folder, once after each installation, so that the program reads them like any others.
    void unpack() {
        File done = new File(getNoBackupFilesDir(), "noira_files");
        try {
            String now = "" + getPackageManager().getPackageInfo(getPackageName(), 0).lastUpdateTime;
            if (done.exists() && new BufferedReader(new FileReader(done)).readLine().equals(now)) {
                return;
            }
            try (ZipFile all = new ZipFile(getPackageCodePath())) {
                byte[] some = new byte[65536];
                for (ZipEntry each : Collections.list(all.entries())) {
                    if (!each.getName().startsWith("assets/")) {
                        continue;
                    }
                    File out = new File(getFilesDir(), each.getName().substring(7));
                    out.getParentFile().mkdirs();
                    try (InputStream in = all.getInputStream(each); FileOutputStream to = new FileOutputStream(out)) {
                        for (int count = in.read(some); count >= 0; count = in.read(some)) {
                            to.write(some, 0, count);
                        }
                    }
                }
            }
            try (FileOutputStream to = new FileOutputStream(done)) {
                to.write(now.getBytes());
            }
        } catch (Exception e) {
            // The program says which file it misses, and the next start tries again.
            Log.e("Noira", "Can't unpack the files of the app", e);
        }
    }

    static void start(Runnable what) {
        Thread thread = new Thread(what);
        thread.setDaemon(true);
        thread.start();
    }

    // One end of a new socket. The program finds the other one with the variable.
    static FileDescriptor shared(String variable) throws Exception {
        FileDescriptor own = new FileDescriptor(), other = new FileDescriptor();
        Os.socketpair(OsConstants.AF_UNIX, OsConstants.SOCK_STREAM, 0, own, other);
        Os.setenv(variable, "" + ParcelFileDescriptor.dup(other).detachFd(), true);
        Os.close(other);
        return own;
    }

    // Asks for the mode of the screen with the most turns a second, of those as large as the one now.
    void hurry() {
        Display screen = getWindowManager().getDefaultDisplay();
        Display.Mode best = screen.getMode();
        for (Display.Mode each : screen.getSupportedModes()) {
            if (each.getPhysicalWidth() == best.getPhysicalWidth() && each.getPhysicalHeight() == best.getPhysicalHeight()
                    && each.getRefreshRate() > best.getRefreshRate()) {
                best = each;
            }
        }
        WindowManager.LayoutParams wishes = getWindow().getAttributes();
        wishes.preferredDisplayModeId = best.getModeId();
        getWindow().setAttributes(wishes);
        rate = best.getRefreshRate();
        try {
            Os.setenv("NOIRA_RATE", Integer.toString(Math.round(best.getRefreshRate() * 1000)), true);
        } catch (Exception e) {
            // The program takes the rate that it hears with each turn.
        }
    }

    // Newer systems also want to hear it for what the program draws on, or they may hold that at 60.
    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        try {
            Surface.class.getMethod("setFrameRate", float.class, int.class).invoke(holder.getSurface(), rate, 0);
        } catch (Exception e) {
            // Android before 11 doesn't have it.
        }
        super.surfaceCreated(holder);
    }

    // Android 8 brought this one, and calls it in place of `surfaceRedrawNeeded`, which would have to wait here for the program.
    public void surfaceRedrawNeededAsync(SurfaceHolder holder, final Runnable drawn) {
        goOn();
        super.surfaceRedrawNeeded(holder);
        if (!tellsShown) {
            drawn.run();
            return;
        }
        goesOn = drawn;
        new Handler().postDelayed(new Runnable() {
            @Override
            public void run() {
                if (goesOn == drawn) {
                    goOn();
                }
            }
        }, LONGEST_WAIT);
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        goOn();
        super.surfaceDestroyed(holder);
    }

    // What the program asked of widgets before its first picture was there.
    void doLater() {
        wasShown = true;
        ArrayList<byte[]> all = new ArrayList<byte[]>(later);
        later.clear();
        for (byte[] each : all) {
            ask(ByteBuffer.wrap(each).order(ByteOrder.LITTLE_ENDIAN).getInt(0), Arrays.copyOfRange(each, 8, each.length));
        }
    }

    void goOn() {
        Runnable drawn = goesOn;
        goesOn = null;
        if (drawn != null) {
            drawn.run();
        }
    }

    // Android keeps the movement of fingers until the next turn of the screen, and then the program and Android's own thread would race for it.
    // From Android 11 on, an app can have it at once. The program works out itself where a finger is in each picture.
    void touchesNow() {
        try {
            View.class.getMethod("requestUnbufferedDispatch", int.class)
                    .invoke(getWindow().getDecorView(), InputDevice.SOURCE_CLASS_POINTER);
        } catch (Exception e) {
            // They come once for each turn.
        }
    }

    // Says when the screen takes its next picture, from a thread of its own, so that nothing else holds it up.
    void turns() {
        final Display screen = getWindowManager().getDefaultDisplay();
        try {
            final FileDescriptor own = shared("NOIRA_TURNS");
            start(new Runnable() {
                @Override
                public void run() {
                    android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_URGENT_DISPLAY);
                    Looper.prepare();
                    final Handler here = new Handler();
                    final Choreographer turns = Choreographer.getInstance();
                    final FileOutputStream answers = new FileOutputStream(own);
                    final Choreographer.FrameCallback turn = new Choreographer.FrameCallback() {
                        @Override
                        public void doFrame(long time) {
                            try {
                                answers.write(ByteBuffer.allocate(12).order(ByteOrder.LITTLE_ENDIAN).putLong(time / 1000)
                                        .putInt(Math.round(screen.getRefreshRate() * 1000)).array());
                            } catch (IOException e) {
                                // The program is gone.
                            }
                        }
                    };
                    final Runnable ask = new Runnable() {
                        @Override
                        public void run() {
                            turns.postFrameCallback(turn);
                        }
                    };
                    start(new Runnable() {
                        @Override
                        public void run() {
                            FileInputStream asked = new FileInputStream(own);
                            try {
                                while (asked.read() >= 0) {
                                    here.postAtFrontOfQueue(ask);
                                }
                            } catch (IOException e) {
                                // The program is gone.
                            }
                        }
                    });
                    Looper.loop();
                }
            });
        } catch (Exception e) {
            // The program goes by its own clock.
        }
    }

    // Answers what comes through a new socket, from a thread of its own.
    void answer(final String variable) {
        try {
            final FileDescriptor own = shared(variable);
            start(new Runnable() {
                @Override
                public void run() {
                    answer(variable, new DataInputStream(new FileInputStream(own)), new FileOutputStream(own));
                }
            });
        } catch (Exception e) {
            // The program goes on without it.
        }
    }

    void answer(String variable, DataInputStream asked, FileOutputStream answers) {
        try {
            while (true) {
                int what = Integer.reverseBytes(asked.readInt());
                byte[] more = new byte[Integer.reverseBytes(asked.readInt())];
                asked.readFully(more);
                byte[] out = new byte[0];
                try {
                    out = variable.equals("NOIRA_APPS") ? app(what, more)
                            : variable.equals("NOIRA_SOUNDS") ? sound(what, more) : copy(what, more);
                } catch (Exception e) {
                    // The text is too long for Android, another app doesn't give it away, or the app isn't there any more. Then the
                    // answer is empty.
                }
                answers.write(message(what, out));
            }
        } catch (IOException e) {
            // The program ended.
        }
    }

    byte[] copy(int what, byte[] more) throws Exception {
        if (what == COPY) {
            copies.setPrimaryClip(ClipData.newPlainText("", new String(more, "UTF-8")));
            return new byte[1];
        }
        ClipData all = copies.getPrimaryClip();
        if (what != PASTE || all == null || all.getItemCount() == 0) {
            return new byte[0];
        }
        return all.getItemAt(0).coerceToText(this).toString().getBytes("UTF-8");
    }

    byte[] sound(int what, byte[] more) {
        ByteBuffer all = ByteBuffer.wrap(more).order(ByteOrder.LITTLE_ENDIAN);
        int which = all.getInt();
        Stream stream;
        synchronized (streams) {
            stream = streams.get(which);
            if (what == END) {
                streams.remove(which);
                if (stream != null) {
                    stream.end();
                }
                return new byte[0];
            }
            if (stream == null) {
                stream = new Stream();
                streams.put(which, stream);
                stream.setDaemon(true);
                stream.start();
            }
            if (what == SOUND && !silent) {
                stream.put(all.getLong(), all);
            }
        }
        return ByteBuffer.allocate(8).order(ByteOrder.LITTLE_ENDIAN).putLong(stream.where()).array();
    }

    // An app that isn't on the screen is silent. The time of its streams goes on.
    @Override
    protected void onStart() {
        super.onStart();
        // Android sends what changed meanwhile, which takes this thread long as well. The program comes back first.
        new Handler().postDelayed(new Runnable() {
            @Override
            public void run() {
                if (widgets != null && !stopped) {
                    widgets.listen(true);
                }
                doLater();
            }
        }, LONGEST_WAIT);
        stopped = false;
        if (switches != null) {
            switches.show();
        }
        synchronized (streams) {
            silent = false;
        }
    }

    @Override
    protected void onStop() {
        super.onStop();
        stopped = true;
        if (widgets != null) {
            widgets.listen(false);
        }
        synchronized (streams) {
            silent = true;
            for (Stream each : streams.values()) {
                each.forget();
            }
        }
    }

    static class Stream extends Thread {
        static final int RATE = 48000, TURN = 480;
        // So many turns wait at the phone, 40 milliseconds.
        static final int WAITS = 4;
        // Almost 11 seconds, and a power of 2.
        static final int ROOM = 524288;

        final float[] room = new float[ROOM * 2];
        // The frame that plays next, and up to where something was put.
        long at, end;
        // When it began to rest, or 0. It doesn't keep the speaker while nothing plays.
        long rests = System.nanoTime();
        boolean over;

        synchronized long where() {
            return rests == 0 ? at : at + (System.nanoTime() - rests) * 3 / 62500;
        }

        synchronized void put(long from, ByteBuffer all) {
            wake();
            FloatBuffer waves = all.slice().order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer();
            int count = waves.remaining() / 2;
            for (int i = 0; i < count; i++) {
                if (from + i >= at && from + i < at + ROOM) {
                    int k = (int) ((from + i) % ROOM) * 2;
                    room[k] = waves.get(i * 2);
                    room[k + 1] = waves.get(i * 2 + 1);
                    end = Math.max(end, from + i + 1);
                }
            }
            notifyAll();
        }

        void wake() {
            at = where();
            rests = rests == 0 ? 0 : System.nanoTime();
        }

        synchronized void forget() {
            wake();
            Arrays.fill(room, 0);
            end = at;
        }

        synchronized void end() {
            over = true;
            notifyAll();
        }

        // The next frames, or false after the end. It waits while there is nothing to play.
        synchronized boolean next(float[] out) throws InterruptedException {
            while (!over && rests != 0 && end <= at) {
                wait();
            }
            if (rests != 0) {
                wake();
                rests = 0;
            }
            for (int i = 0; i < TURN; i++) {
                int k = (int) ((at + i) % ROOM) * 2;
                out[i * 2] = room[k];
                out[i * 2 + 1] = room[k + 1];
                room[k] = 0;
                room[k + 1] = 0;
            }
            at += TURN;
            return !over;
        }

        // Whether nothing came for three seconds. Starting takes a moment, so short pauses are played.
        synchronized boolean rests() {
            if (at - end < 3 * RATE) {
                return false;
            }
            rests = System.nanoTime();
            return true;
        }

        // What Android 7 and 8 brought isn't in the library that this is built with.
        static void ask(Object whom, String what, int value) {
            try {
                whom.getClass().getMethod(what, int.class).invoke(whom, value);
            } catch (ReflectiveOperationException e) {
                // Then the sound comes a little later.
            }
        }

        @Override
        public void run() {
            android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_URGENT_AUDIO);
            int size = AudioTrack.getMinBufferSize(RATE, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_FLOAT);
            AudioTrack track = null;
            float[] some = new float[TURN * 2];
            try {
                AudioTrack.Builder builder = new AudioTrack.Builder()
                        .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
                        .setAudioFormat(new AudioFormat.Builder().setSampleRate(RATE).setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                                .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).build())
                        .setBufferSizeInBytes(Math.max(size, WAITS * TURN * 8));
                // Fast sound.
                ask(builder, "setPerformanceMode", 1);
                track = builder.build();
                ask(track, "setBufferSizeInFrames", WAITS * TURN);
                while (next(some)) {
                    if (track.getPlayState() != AudioTrack.PLAYSTATE_PLAYING) {
                        track.play();
                        // It starts when its room is full, and that would take what is still being mixed.
                        float[] silence = new float[TURN * 2];
                        while (track.write(silence, 0, silence.length, AudioTrack.WRITE_NON_BLOCKING) == silence.length) {
                            // On to the next.
                        }
                    }
                    if (track.write(some, 0, some.length, AudioTrack.WRITE_BLOCKING) < 0) {
                        // The speaker went away, and Android gives no other one.
                        break;
                    }
                    if (rests()) {
                        track.stop();
                    }
                }
            } catch (InterruptedException e) {
                // Nobody does that.
            } catch (RuntimeException e) {
                // This phone gives the app no sound. The time goes on.
            }
            if (track != null) {
                track.release();
            }
            synchronized (this) {
                rests = System.nanoTime();
            }
        }
    }

    // From Android 8 on, most icons have two layers, which the phone cuts into its own shape. This draws them without cutting. Each layer
    // is half as wide again as what can be seen of it. False when the icon has no layers.
    // https://developer.android.com/reference/android/graphics/drawable/AdaptiveIconDrawable
    static boolean drawWhole(Drawable icon, Bitmap picture) {
        try {
            Class<?> layered = Class.forName("android.graphics.drawable.AdaptiveIconDrawable");
            if (!layered.isInstance(icon)) {
                return false;
            }
            int side = picture.getWidth(), more = side / 4;
            Canvas canvas = new Canvas(picture);
            boolean drew = false;
            for (String part : new String[] {"getBackground", "getForeground"}) {
                Drawable layer = (Drawable) layered.getMethod(part).invoke(icon);
                if (layer != null) {
                    layer.setBounds(-more, -more, side + more, side + more);
                    layer.draw(canvas);
                    drew = true;
                }
            }
            return drew;
        } catch (Exception e) {
            Log.w("Noira", "Can't draw the layers of an icon", e);
            return false;
        }
    }

    // How wide and how high a picture is, and red, green, blue and alpha of each dot.
    static byte[] dots_of(Bitmap picture) {
        int w = picture.getWidth(), h = picture.getHeight();
        int[] dots = new int[w * h];
        picture.getPixels(dots, 0, w, 0, 0, w, h);
        byte[] out = new byte[8 + dots.length * 4];
        put(out, 0, w);
        put(out, 4, h);
        for (int i = 0; i < dots.length; i++) {
            // From alpha, red, green and blue, with alpha in the highest bits.
            put(out, 8 + i * 4, dots[i] & 0xff00ff00 | dots[i] >> 16 & 255 | (dots[i] & 255) << 16);
        }
        return out;
    }

    byte[] app(int what, byte[] more) throws Exception {
        PackageManager all = getPackageManager();
        Intent opens = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        if (what >= OWNS && what <= LEAVE_PHONE || what == OWNER_SAYS) {
            return own(what, more);
        } else if (what == WIDGETS) {
            return Widgets.kinds(this).getBytes("UTF-8");
        } else if (what == WIDGET_PREVIEW) {
            int side = ByteBuffer.wrap(more).order(ByteOrder.LITTLE_ENDIAN).getInt(0);
            return side < 1 || side > 2048 ? new byte[0] : Widgets.preview(this, new String(more, 4, more.length - 4, "UTF-8"), side);
        } else if (what == WIDGET_PICTURE) {
            return widgets == null ? new byte[0] : widgets.take(ByteBuffer.wrap(more).order(ByteOrder.LITTLE_ENDIAN).getInt(0));
        } else if (what == SWITCH) {
            return new byte[switches != null && switches.turn(new String(more, "UTF-8")) ? 1 : 0];
        } else if (what == SETTINGS_PAGE) {
            return new byte[Switches.open(this, new String(more, "UTF-8")) ? 1 : 0];
        } else if (what == OWN_QUESTION) {
            byte[] out = askedByProgram(new String(more, "UTF-8"));
            return out == null ? new byte[0] : out;
        } else if (what == NOTIFICATIONS) {
            // Android has no other call for it that needs nothing from the person. "statusbar" is the name of the service.
            Class.forName("android.app.StatusBarManager").getMethod("expandNotificationsPanel").invoke(getSystemService("statusbar"));
            return new byte[1];
        } else if (what == LOCK) {
            return new byte[Locker.lock() ? 1 : 0];
        } else if (what == MAY_LOCK) {
            String allowed = Settings.Secure.getString(getContentResolver(), Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES);
            if (allowed != null) {
                for (String each : allowed.split(":")) {
                    if (new ComponentName(this, Locker.class).equals(ComponentName.unflattenFromString(each))) {
                        return new byte[1];
                    }
                }
            }
            return new byte[0];
        } else if (what == ASK_TO_LOCK) {
            startActivity(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            return new byte[1];
        } else if (what == APPS || what == APPS_NOW) {
            hearOfApps();
            StringBuilder out = new StringBuilder();
            for (ResolveInfo each : all.queryIntentActivities(opens, 0)) {
                String name = each.loadLabel(all).toString().replace("\0", "");
                out.append(each.activityInfo.packageName).append('/').append(each.activityInfo.name).append('\0');
                out.append(name).append('\0');
                if (what == APPS_NOW) {
                    out.append((each.activityInfo.applicationInfo.flags & SUSPENDED) != 0 ? "1" : "").append('\0');
                }
            }
            return out.toString().getBytes("UTF-8");
        } else if (what == ICON) {
            int side = ByteBuffer.wrap(more).order(ByteOrder.LITTLE_ENDIAN).getInt(0);
            boolean whole = side >> 16 == 1;
            side &= 0xffff;
            if (side < 1 || side > 1024) {
                return new byte[0];
            }
            Drawable icon = all.getActivityIcon(ComponentName.unflattenFromString(new String(more, 4, more.length - 4, "UTF-8")));
            Bitmap picture = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888);
            if (!whole || !drawWhole(icon, picture)) {
                icon.setBounds(0, 0, side, side);
                icon.draw(new Canvas(picture));
            }
            byte[] out = dots_of(picture);
            return Arrays.copyOfRange(out, 8, out.length);
        } else if (what == PLACES) {
            HashMap<String, RectF> now = new HashMap<String, RectF>();
            ByteBuffer from = ByteBuffer.wrap(more).order(ByteOrder.LITTLE_ENDIAN);
            for (int i = 0; i + 16 < more.length; i++) {
                int x = from.getInt(i), y = from.getInt(i + 4);
                RectF place = new RectF(x, y, x + from.getInt(i + 8), y + from.getInt(i + 12));
                int start = i + 16;
                for (i = start; i < more.length && more[i] != 0; i++) {
                }
                String name = new String(more, start, i - start, "UTF-8");
                now.put(name, place);
                now.put(name.split("/")[0], place);
            }
            places = now;
            return new byte[1];
        } else if (what == WALLPAPER) {
            ByteBuffer from = ByteBuffer.wrap(more).order(ByteOrder.LITTLE_ENDIAN);
            int where = from.getInt(0), w = from.getInt(4), h = from.getInt(8);
            int[] dots = new int[w * h];
            for (int i = 0; i < dots.length; i++) {
                int dot = from.getInt(12 + i * 4);
                dots[i] = 0xff000000 | dot & 0xff00 | dot >> 16 & 255 | (dot & 255) << 16;
            }
            Bitmap picture = Bitmap.createBitmap(dots, w, h, Bitmap.Config.ARGB_8888);
            // Android 7 brought the choice between the two screens.
            WallpaperManager.class.getMethod("setBitmap", Bitmap.class, Rect.class, boolean.class, int.class)
                    .invoke(WallpaperManager.getInstance(this), picture, null, true, where);
            return new byte[1];
        } else if (what == OPEN || what == OPEN_FROM) {
            int from = what == OPEN ? 0 : 20;
            Bundle how = null;
            if (what == OPEN_FROM) {
                ByteBuffer area = ByteBuffer.wrap(more).order(ByteOrder.LITTLE_ENDIAN);
                View whole = getWindow().getDecorView();
                int x = area.getInt(0), y = area.getInt(4), w = area.getInt(8), h = area.getInt(12), kind = area.getInt(16);
                ActivityOptions options = kind == 0 ? ActivityOptions.makeClipRevealAnimation(whole, x, y, w, h)
                        : kind == 1 ? ActivityOptions.makeScaleUpAnimation(whole, x, y, w, h)
                        : ActivityOptions.makeCustomAnimation(this, 0, 0);
                how = options.toBundle();
                if (kind == 2) {
                    // Some phones only listen to one of the three ways to say this.
                    opens.addFlags(Intent.FLAG_ACTIVITY_NO_ANIMATION);
                }
                Log.i("Noira", "Opens an app from " + x + ", " + y + ", " + w + " by " + h + " with " + how);
            }
            opens.setComponent(ComponentName.unflattenFromString(new String(more, from, more.length - from, "UTF-8")));
            startActivity(opens.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED), how);
            if ((opens.getFlags() & Intent.FLAG_ACTIVITY_NO_ANIMATION) != 0) {
                overridePendingTransition(0, 0);
            }
            return new byte[1];
        }
        return new byte[0];
    }

    // What only the owner of the phone can do. Android stops anyone else with a SecurityException, and then the answer is empty.
    byte[] own(int what, byte[] more) throws Exception {
        DevicePolicyManager rules = (DevicePolicyManager) getSystemService(Context.DEVICE_POLICY_SERVICE);
        ComponentName owner = new ComponentName(this, Owner.class);
        if (!rules.isDeviceOwnerApp(getPackageName())) {
            return new byte[0];
        }
        if (what == OWNS) {
            return new byte[1];
        } else if (what == LEAVE_PHONE) {
            rules.clearDeviceOwnerApp(getPackageName());
            return new byte[1];
        } else if (what == OWNER_SAYS) {
            String[] texts = new String(more, "UTF-8").split("\0", -1);
            String[] calls = {"setDeviceOwnerLockScreenInfo", "setShortSupportMessage"};
            for (int i = 0; i < calls.length; i++) {
                DevicePolicyManager.class.getMethod(calls[i], ComponentName.class, CharSequence.class)
                        .invoke(rules, owner, texts[i].isEmpty() ? null : texts[i]);
            }
            return new byte[1];
        }
        boolean on = ByteBuffer.wrap(more).order(ByteOrder.LITTLE_ENDIAN).getInt(0) != 0;
        String said = new String(more, 4, more.length - 4, "UTF-8");
        if (what == FORBID) {
            if (on) {
                rules.addUserRestriction(owner, said);
            } else {
                rules.clearUserRestriction(owner, said);
            }
            // It says nothing when it doesn't know the word.
            Bundle all = (Bundle) DevicePolicyManager.class.getMethod("getUserRestrictions", ComponentName.class).invoke(rules, owner);
            return new byte[all.getBoolean(said) == on ? 1 : 0];
        }
        // An app can have more than one name that a person can open, but it is paused as a whole.
        String[] ids = said.isEmpty() ? new String[0] : said.split("\0");
        LinkedHashSet<String> names = new LinkedHashSet<String>();
        for (String id : ids) {
            names.add(id.split("/")[0]);
        }
        String[] refused = (String[]) DevicePolicyManager.class
                .getMethod("setPackagesSuspended", ComponentName.class, String[].class, boolean.class)
                .invoke(rules, owner, names.toArray(new String[0]), on);
        StringBuilder out = new StringBuilder("+");
        for (String id : ids) {
            if (Arrays.asList(refused).contains(id.split("/")[0])) {
                out.append(id).append('\0');
            }
        }
        return out.toString().getBytes("UTF-8");
    }

    @Override
    protected void onActivityResult(int what, int answer, Intent more) {
        super.onActivityResult(what, answer, more);
        if (widgets != null) {
            widgets.answered(what, answer);
        }
    }

    @Override
    protected void onNewIntent(Intent opened) {
        super.onNewIntent(opened);
        if (hearsBack && opened.hasCategory(Intent.CATEGORY_HOME)) {
            press(KeyEvent.KEYCODE_HOME, 0);
        }
        shrink(opened);
    }

    // When a person swipes up to go home, the system asks the home screen for the icon of the app that they leave, and lets the app shrink
    // into it. The answer has to come at once. `GestureNavContract.java` in the launcher of Android has the names.
    void shrink(Intent opened) {
        try {
            Bundle asked = opened.getBundleExtra("gesture_nav_contract_v1");
            if (asked == null) {
                return;
            }
            ComponentName app = asked.getParcelable("android.intent.extra.COMPONENT_NAME");
            Message answer = asked.getParcelable("android.intent.extra.REMOTE_CALLBACK");
            RectF place = places.get(app.flattenToString());
            if (place == null) {
                place = places.get(app.getPackageName());
            }
            if (place == null) {
                return;
            }
            Bundle about = new Bundle();
            about.putParcelable("gesture_nav_contract_icon_position", place);
            Message copy = Message.obtain();
            copy.copyFrom(answer);
            copy.setData(about);
            answer.replyTo.send(copy);
        } catch (Exception e) {
            // The app only goes away without it.
            Log.w("Noira", "Can't say where the icon is", e);
        }
    }

    @Override
    public void onBackPressed() {
        if (hearsBack) {
            press(KeyEvent.KEYCODE_BACK, 0);
        } else {
            super.onBackPressed();
        }
    }

    // Hears what the program asks for.
    @Override
    public void run() {
        try {
            while (true) {
                final int what = Integer.reverseBytes(from.readInt());
                final byte[] more = new byte[Integer.reverseBytes(from.readInt())];
                from.readFully(more);
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        ask(what, more);
                    }
                });
            }
        } catch (IOException e) {
            // The program ended.
        }
    }

    void ask(int what, byte[] more) {
        ByteBuffer place = ByteBuffer.wrap(more).order(ByteOrder.LITTLE_ENDIAN);
        if (what == AROUND) {
            if (place.getInt(0) == sent) {
                look(more, place.getInt(4), place.getInt(8), place.getInt(12));
            }
            return;
        }
        if (what == BACK) {
            hearsBack = true;
            return;
        } else if (what == LEAVE) {
            moveTaskToBack(true);
            return;
        } else if (what == OWN_BAR) {
            hideBar(place.getInt(0) != 0);
            return;
        } else if (what == HEAR_SWITCHES) {
            if (switches == null) {
                switches = new Switches(this);
            }
            return;
        } else if (what == TELLS_SHOWN) {
            tellsShown = true;
            return;
        } else if (what == SHOWN) {
            goOn();
            if (!wasShown) {
                new Handler().post(new Runnable() {
                    @Override
                    public void run() {
                        doLater();
                    }
                });
            }
            return;
        } else if (what >= SHOW_WIDGET && what <= REMOVE_WIDGET) {
            if (!wasShown || !later.isEmpty()) {
                // Making the views takes this thread long, and it also has to tell Android that the first picture is there.
                later.add(message(what, more));
                return;
            }
            if (widgets == null) {
                widgets = new Widgets(this);
            }
            if (what == SHOW_WIDGET) {
                widgets.show(place.getInt(0), place.getInt(4), place.getInt(8));
            } else if (what == TOUCH_WIDGET) {
                widgets.touch(place.getInt(0), place.getInt(4), place.getInt(8), place.getInt(12));
            } else if (what == REMOVE_WIDGET) {
                widgets.remove(place.getInt(0));
            } else {
                widgets.add(new String(more, StandardCharsets.UTF_8));
            }
            return;
        }
        closeMenu();
        if (what == MENU) {
            menu = box.startActionMode(new Menu(place.getInt(0), place.getInt(4)), ActionMode.TYPE_FLOATING);
            return;
        } else if (what == NO_MENU) {
            return;
        }
        InputMethodManager keys = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        // The program kept the word that isn't done already, and Android ends it below.
        if (typing != null) {
            typing.quiet = true;
        }
        if (what == CLOSE) {
            does = 0;
            keys.hideSoftInputFromWindow(box.getWindowToken(), 0);
            keys.restartInput(box);
        } else if (what == TEXT || what == SECRET) {
            does = what;
            box.requestFocus();
            // The cursor can be somewhere else now, so what the keyboard knew doesn't count any more.
            keys.restartInput(box);
            keys.showSoftInput(box, 0);
        }
    }

    // The person can still pull Android's bar in from the top, and it goes away again by itself.
    void hideBar(boolean hidden) {
        WindowManager.LayoutParams wishes = getWindow().getAttributes();
        try {
            // The window stays as large as it is next to a camera in the screen, from Android 9 on: LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES.
            WindowManager.LayoutParams.class.getField("layoutInDisplayCutoutMode").setInt(wishes, hidden ? 1 : 0);
        } catch (ReflectiveOperationException e) {
            // Older ones have no word for it.
        }
        getWindow().setAttributes(wishes);
        if (hidden) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
        } else {
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
        }
    }

    // Only the thread of the window writes to the program.
    void saySwitches(final String now) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                say(SWITCHES, now);
            }
        });
    }

    // The keyboard may think that the text is another one, because the person moved the cursor, or the program changed it. Then it
    // hears of that. When both agree, which is after each letter, it is left alone.
    void look(byte[] more, int before, int picked, int ends) {
        String first, chosen, last;
        try {
            first = new String(more, 16, before, "UTF-8");
            chosen = new String(more, 16 + before, picked, "UTF-8");
            last = new String(more, 16 + before + picked, more.length - 16 - before - picked, "UTF-8");
        } catch (IOException e) {
            return;
        }
        around = first + chosen + last;
        picksFrom = first.length();
        picksTo = picksFrom + chosen.length();
        if (menu != null) {
            menu.invalidate();
        }
        if (does != TEXT || typing == null) {
            return;
        }
        Editable all = typing.getEditable();
        int from = typing.from(), until = typing.until();
        boolean starts = (ends & 1) != 0, stops = (ends & 2) != 0;
        if (all.subSequence(from, until).toString().equals(chosen)
                && (starts ? first.contentEquals(all.subSequence(0, from)) : all.subSequence(0, from).toString().endsWith(first))
                && (stops ? last.contentEquals(all.subSequence(until, all.length()))
                        : all.subSequence(until, all.length()).toString().startsWith(last))) {
            return;
        }
        InputMethodManager keys = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        if (around.contentEquals(all)) {
            // Only the cursor is somewhere else.
            typing.move(picksFrom, picksTo);
            keys.updateSelection(box, picksFrom, picksTo, BaseInputConnection.getComposingSpanStart(all),
                    BaseInputConnection.getComposingSpanEnd(all));
        } else {
            typing.quiet = true;
            keys.restartInput(box);
        }
    }

    // For an app with a Java part of its own, whose activity extends this class. The program asks with `noice.ask_java` and waits for the
    // answer. This runs on a thread of its own. An exception gives an empty answer.
    protected byte[] askedByProgram(String question) throws Exception {
        return new byte[0];
    }

    // Lends a picture to the program, which shows it without copying it. The number is for `noice.lent_picture`, which works once for it. `buffer`
    // is a `HardwareBuffer` that the graphics card may read, and the program keeps it for as long as it needs it. This
    // class closes `buffer` later, so give it one that nothing else uses, such as a new one from `Bitmap.getHardwareBuffer`.
    protected final int lend(Object buffer) {
        synchronized (lent) {
            lastLent++;
            lent.put(lastLent, buffer);
            return lastLent;
        }
    }

    // Noice calls this one by its name.
    final Object lent(int number) {
        Object out;
        synchronized (lent) {
            out = lent.remove(number);
        }
        // The program has the one before for itself by now. Without this, its memory would only come back when Java cleans up.
        Object before = given;
        given = out;
        if (before instanceof AutoCloseable) {
            try {
                ((AutoCloseable) before).close();
            } catch (Exception e) {
                // It was closed already.
            }
        }
        return out;
    }

    // Says something to the program, which finds it in `window.java_says`. It works on every thread. Keep it short, because the picture waits
    // for it. A long thing belongs into an answer.
    protected final void tellProgram(final String what) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                say(OWN_WORDS, what);
            }
        });
    }

    void hearOfApps() {
        if (hearsApps) {
            return;
        }
        hearsApps = true;
        BroadcastReceiver hears = new BroadcastReceiver() {
            @Override
            public void onReceive(Context context, Intent news) {
                // An update removes the old one first, and then the new one comes.
                if (news.getAction().equals(Intent.ACTION_PACKAGE_REMOVED) && news.getBooleanExtra(Intent.EXTRA_REPLACING, false)) {
                    return;
                }
                if (news.getData() != null) {
                    say(APP_CHANGED, news.getData().getSchemeSpecificPart());
                    return;
                }
                String[] all = news.getStringArrayExtra(Intent.EXTRA_CHANGED_PACKAGE_LIST);
                for (String each : all == null ? new String[0] : all) {
                    say(APP_CHANGED, each);
                }
            }
        };
        IntentFilter one = new IntentFilter(Intent.ACTION_PACKAGE_ADDED);
        one.addAction(Intent.ACTION_PACKAGE_REMOVED);
        one.addAction(Intent.ACTION_PACKAGE_CHANGED);
        one.addDataScheme("package");
        getApplicationContext().registerReceiver(hears, one);
        // Apps that are paused or go on, which Android tells since version 9.
        IntentFilter several = new IntentFilter("android.intent.action.PACKAGES_SUSPENDED");
        several.addAction("android.intent.action.PACKAGES_UNSUSPENDED");
        getApplicationContext().registerReceiver(hears, several);
    }

    void tell(int what, byte[] more) {
        if (to == null) {
            return;
        }
        sent++;
        try {
            to.write(message(what, more));
        } catch (IOException e) {
            // The program ended.
        }
    }

    void tell(int what, int number) {
        byte[] more = new byte[4];
        put(more, 0, number);
        tell(what, more);
    }

    static byte[] message(int what, byte[] more) {
        byte[] all = new byte[8 + more.length];
        put(all, 0, what);
        put(all, 4, more.length);
        System.arraycopy(more, 0, all, 8, more.length);
        return all;
    }

    void tell(int what, int first, int second) {
        byte[] more = new byte[8];
        put(more, 0, first);
        put(more, 4, second);
        tell(what, more);
    }

    void say(int what, CharSequence text) {
        try {
            tell(what, text.toString().getBytes("UTF-8"));
        } catch (IOException e) {
            // Every Android has UTF-8.
        }
    }

    static void put(byte[] to, int at, int n) {
        for (int i = 0; i < 4; i++) {
            to[at + i] = (byte) (n >> i * 8);
        }
    }

    // Keys of a real keyboard, and those that a keyboard on the screen sends as keys. The program saw them already and left them.
    @Override
    public boolean dispatchKeyEvent(KeyEvent e) {
        return take(e) || super.dispatchKeyEvent(e);
    }

    boolean take(KeyEvent e) {
        int key = e.getKeyCode();
        // The buttons of the phone keep what they do.
        if (to == null || e.isSystem() || key == KeyEvent.KEYCODE_BACK) {
            return false;
        }
        if (e.getAction() == KeyEvent.ACTION_MULTIPLE) {
            if (key == KeyEvent.KEYCODE_UNKNOWN && e.getCharacters() != null) {
                say(TYPED, e.getCharacters());
            }
            return true;
        }
        boolean down = e.getAction() == KeyEvent.ACTION_DOWN;
        int held = (e.isShiftPressed() ? 1 : 0) + (e.isCtrlPressed() ? 4 : 0) + (e.isAltPressed() ? 8 : 0);
        tell(KEY, key, held + (down ? 256 : 0) + (e.getRepeatCount() > 0 ? 512 : 0));
        int letter = e.getUnicodeChar();
        if (down && letter >= 32 && letter != 127 && !e.isCtrlPressed()) {
            say(TYPED, new String(Character.toChars(letter)));
        }
        return true;
    }

    // It is about a text that changes now.
    void closeMenu() {
        if (menu != null) {
            menu.finish();
        }
    }

    // The menu that Android has for texts, in the language of the person. What they choose comes to the program as Ctrl and a letter.
    class Menu extends ActionMode.Callback2 {
        final int[] names = {android.R.string.cut, android.R.string.copy, android.R.string.paste, android.R.string.selectAll};
        final int[] keys = {KeyEvent.KEYCODE_X, KeyEvent.KEYCODE_C, KeyEvent.KEYCODE_V, KeyEvent.KEYCODE_A};
        final int x, y;

        Menu(int x, int y) {
            this.x = x;
            this.y = y;
        }

        @Override
        public boolean onCreateActionMode(ActionMode mode, android.view.Menu all) {
            for (int i = 0; i < names.length; i++) {
                // Nothing goes out of a password.
                if (does != SECRET || i >= 2) {
                    all.add(0, i, i, names[i]);
                }
            }
            onPrepareActionMode(mode, all);
            return true;
        }

        @Override
        public boolean onPrepareActionMode(ActionMode mode, android.view.Menu all) {
            for (int i = 0; i < 2; i++) {
                if (all.findItem(i) != null) {
                    all.findItem(i).setVisible(picksFrom != picksTo);
                }
            }
            return true;
        }

        @Override
        public boolean onActionItemClicked(ActionMode mode, MenuItem item) {
            press(keys[item.getItemId()], 4);
            // After "Select all", the person wants to copy or cut it.
            if (item.getItemId() != 3) {
                mode.finish();
            }
            return true;
        }

        @Override
        public void onDestroyActionMode(ActionMode mode) {
            menu = null;
        }

        // The menu stays off the finger.
        @Override
        public void onGetContentRect(ActionMode mode, View view, Rect out) {
            int room = (int) (24 * getResources().getDisplayMetrics().density);
            out.set(x - room, y - room, x + room, y + room);
        }
    }

    void press(int key, int held) {
        tell(KEY, key, held + 256);
        tell(KEY, key, held);
    }

    // What the keyboard types into. Nobody sees it, because the program draws its text boxes itself.
    class Box extends View {
        Box(Context context) {
            super(context);
            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return does != 0;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo about) {
            if (does == 0) {
                return null;
            }
            about.inputType = InputType.TYPE_CLASS_TEXT;
            if (does == SECRET) {
                about.inputType |= InputType.TYPE_TEXT_VARIATION_PASSWORD;
            } else {
                about.inputType |= InputType.TYPE_TEXT_FLAG_MULTI_LINE;
            }
            // The keyboard never covers everything with a text box of its own.
            about.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI;
            typing = new Typing(this);
            if (does == TEXT) {
                typing.getEditable().append(around);
                typing.move(picksFrom, picksTo);
            }
            about.initialSelStart = typing.from();
            about.initialSelEnd = typing.until();
            return typing;
        }
    }

    // `super` keeps the text around the cursor, as the keyboard knows it.
    class Typing extends BaseInputConnection {
        boolean quiet;
        // The word that isn't done is in the text of the program already, as when the keyboard takes up one from before.
        boolean there;

        Typing(View view) {
            super(view, true);
        }

        // Both ends of what is selected.
        int from() {
            return Math.max(Math.min(Selection.getSelectionStart(getEditable()), Selection.getSelectionEnd(getEditable())), 0);
        }

        int until() {
            return Math.max(Math.max(Selection.getSelectionStart(getEditable()), Selection.getSelectionEnd(getEditable())), 0);
        }

        void move(int from, int until) {
            Selection.setSelection(getEditable(), from, until);
        }

        int letters(int from, int until) {
            return Character.codePointCount(getEditable(), from, until);
        }

        // Before other letters take the place of a word that the program has already.
        void takeBack() {
            Editable all = getEditable();
            int start = getComposingSpanStart(all), end = getComposingSpanEnd(all);
            if (!there || start < 0 || end <= start) {
                there = false;
                return;
            }
            there = false;
            if (from() != until() || from() < start || from() > end) {
                setSelection(end, end);
            }
            tell(DELETE, letters(start, from()), letters(from(), end));
        }

        @Override
        public boolean commitText(CharSequence text, int cursor) {
            closeMenu();
            takeBack();
            if (text.length() == 0 && from() != until() && getComposingSpanStart(getEditable()) < 0) {
                press(KeyEvent.KEYCODE_DEL, 0);
            } else {
                say(TYPED, text);
            }
            return super.commitText(text, cursor);
        }

        @Override
        public boolean setComposingText(CharSequence text, int cursor) {
            closeMenu();
            takeBack();
            say(WORD, text);
            return super.setComposingText(text, cursor);
        }

        @Override
        public boolean finishComposingText() {
            Editable all = getEditable();
            int start = getComposingSpanStart(all), end = getComposingSpanEnd(all);
            if (!quiet && !there && start >= 0 && end > start) {
                say(TYPED, all.subSequence(start, end));
            }
            there = false;
            return super.finishComposingText();
        }

        // Takes up a word that is done, as when the person deletes the space behind it. The program hears of it when it changes.
        @Override
        public boolean setComposingRegion(int start, int end) {
            if (getComposingSpanStart(getEditable()) >= 0) {
                finishComposingText();
            }
            there = start != end;
            return super.setComposingRegion(start, end);
        }

        // As the arrows do it: from what is selected to its beginning, then to the new place, and with Shift to the end.
        @Override
        public boolean setSelection(int start, int end) {
            Editable all = getEditable();
            if (start < 0 || end < 0 || start > all.length() || end > all.length()) {
                return super.setSelection(start, end);
            }
            if (!there) {
                finishComposingText();
            }
            if (start == from() && end == until()) {
                return true;
            }
            int now = from();
            if (from() != until()) {
                // One of them only leaves what is selected.
                boolean right = start >= until();
                now = right ? until() : from();
                press(right ? KeyEvent.KEYCODE_DPAD_RIGHT : KeyEvent.KEYCODE_DPAD_LEFT, 0);
            }
            arrows(now, start, 0);
            arrows(start, end, 1);
            return super.setSelection(start, end);
        }

        void arrows(int from, int until, int held) {
            for (int i = letters(Math.min(from, until), Math.max(from, until)); i > 0; i--) {
                press(from < until ? KeyEvent.KEYCODE_DPAD_RIGHT : KeyEvent.KEYCODE_DPAD_LEFT, held);
            }
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            closeMenu();
            Editable all = getEditable();
            int start = from(), end = until();
            if (!there && getComposingSpanStart(all) >= 0) {
                start = Math.min(start, getComposingSpanStart(all));
                end = Math.max(end, getComposingSpanEnd(all));
            }
            // The program may have more than is known here.
            int first = Math.max(start - before, 0), last = Math.min(end + after, all.length());
            tell(DELETE, letters(first, start) + before - (start - first), letters(end, last) + after - (last - end));
            return super.deleteSurroundingText(before, after);
        }

        @Override
        public boolean sendKeyEvent(KeyEvent e) {
            closeMenu();
            Editable all = getEditable();
            if (e.getAction() == KeyEvent.ACTION_DOWN && e.getKeyCode() == KeyEvent.KEYCODE_DEL) {
                if (from() != until()) {
                    all.delete(from(), until());
                } else if (from() > 0) {
                    all.delete(Character.offsetByCodePoints(all, from(), -1), from());
                }
            }
            return take(e) || super.sendKeyEvent(e);
        }

        @Override
        public boolean performEditorAction(int action) {
            press(KeyEvent.KEYCODE_ENTER, 0);
            return true;
        }

        // Some keyboards have buttons for these.
        @Override
        public boolean performContextMenuAction(int which) {
            int[] known = {android.R.id.cut, android.R.id.copy, android.R.id.paste, android.R.id.selectAll};
            int[] keys = {KeyEvent.KEYCODE_X, KeyEvent.KEYCODE_C, KeyEvent.KEYCODE_V, KeyEvent.KEYCODE_A};
            for (int i = 0; i < known.length; i++) {
                if (which == known[i]) {
                    press(keys[i], 4);
                    return true;
                }
            }
            return false;
        }
    }
}
