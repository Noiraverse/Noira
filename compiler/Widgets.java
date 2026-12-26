// The widgets of other apps on a home screen with `shows_widgets` in its app.txt. They are Android's own views, which nobody else can draw.
// They are in the window, so that Android keeps them up to date and they can take a finger, but nobody sees them there, because the program
// draws the window. Each one that changes is drawn into a picture, and the program shows that.
package noira;

import android.app.Activity;
import android.appwidget.AppWidgetHost;
import android.appwidget.AppWidgetHostView;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProviderInfo;
import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Picture;
import android.graphics.PorterDuff;
import android.graphics.PorterDuffXfermode;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.drawable.Drawable;
import android.os.Build;
import android.os.SystemClock;
import android.util.Log;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewParent;
import android.widget.FrameLayout;
import java.util.HashMap;

class Widgets {
    // For Android, to tell what an activity answers to.
    static final int MAY = 1001, SETS_UP = 1002;
    // What a widget says about itself, from the class AppWidgetProviderInfo of Android 9 and 12.
    static final int CAN_CHANGE = 1, IS_HIDDEN = 2, NEEDS_NO_SETUP = 4;

    final Phone phone;
    final AppWidgetManager all;
    final AppWidgetHost host;
    final FrameLayout room;
    final HashMap<Integer, Shown> shown = new HashMap<Integer, Shown>();
    // Pictures that the program hasn't taken yet.
    final HashMap<Integer, byte[]> pictures = new HashMap<Integer, byte[]>();
    // The one that a person is asked about, or 0.
    int asked;

    Widgets(Phone phone) {
        this.phone = phone;
        all = AppWidgetManager.getInstance(phone);
        host = new AppWidgetHost(phone, 1);
        room = new FrameLayout(phone);
        // The keyboard belongs to the program.
        room.setDescendantFocusability(ViewGroup.FOCUS_BLOCK_DESCENDANTS);
        room.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        phone.addContentView(room, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        listen(true);
    }

    // Changes come only while the app is on the screen, and all that were missed come first.
    void listen(boolean on) {
        try {
            if (on) {
                host.startListening();
            } else {
                host.stopListening();
            }
        } catch (RuntimeException e) {
            // The widgets together are too large for one message of Android. They come one by one then.
            Log.w("Noira", "Android didn't send all widgets", e);
        }
    }

    // One widget, as large as the program shows it.
    class Shown extends FrameLayout {
        final int number;
        final AppWidgetHostView view;
        // Whether it is drawn at the next turn, whether the program still has to take the last picture, and whether it changed since.
        boolean due, waits, changed;
        long since;

        Shown(int number, AppWidgetProviderInfo about) {
            super(phone);
            this.number = number;
            view = host.createView(phone, number, about);
            addView(view, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        }

        // Something in it looks different now. Android calls the first one of these, or the second from Android 8 on when its graphics
        // card draws.
        @Override
        public ViewParent invalidateChildInParent(int[] place, Rect area) {
            change();
            return null;
        }

        public void onDescendantInvalidated(View child, View target) {
            change();
        }

        @Override
        protected void onLayout(boolean isNew, int left, int top, int right, int bottom) {
            super.onLayout(isNew, left, top, right, bottom);
            change();
        }

        void change() {
            if (waits) {
                changed = true;
            } else if (!due) {
                due = true;
                postOnAnimation(new Runnable() {
                    @Override
                    public void run() {
                        due = false;
                        show();
                    }
                });
            }
        }

        void show() {
            if (getWidth() < 1 || getHeight() < 1 || isLayoutRequested()) {
                // `onLayout` comes next.
                return;
            }
            final Bitmap picture = drawn();
            if (picture == null) {
                return;
            }
            changed = false;
            waits = true;
            // Reading all of its dots takes a moment, which would hold up what a person does.
            Phone.start(new Runnable() {
                @Override
                public void run() {
                    byte[] dots = Phone.dots_of(picture);
                    synchronized (pictures) {
                        pictures.put(number, dots);
                    }
                    phone.runOnUiThread(new Runnable() {
                        @Override
                        public void run() {
                            phone.tell(Phone.WIDGET_CHANGED, number);
                        }
                    });
                }
            });
        }

        void taken() {
            waits = false;
            if (changed) {
                change();
            }
        }

        Bitmap drawn() {
            Bitmap out = Bitmap.createBitmap(getWidth(), getHeight(), Bitmap.Config.ARGB_8888);
            try {
                draw(new Canvas(out));
            } catch (RuntimeException e) {
                out = drawnByCard();
            }
            if (out != null && Build.VERSION.SDK_INT >= 31) {
                cut(out);
            }
            return out;
        }

        // A picture in the memory of the graphics card doesn't go into one that the processor draws. Android 9 brought the call that lets
        // the card draw all of it.
        Bitmap drawnByCard() {
            try {
                Picture steps = new Picture();
                draw(steps.beginRecording(getWidth(), getHeight()));
                steps.endRecording();
                Bitmap out = (Bitmap) Bitmap.class.getMethod("createBitmap", Picture.class, int.class, int.class, Bitmap.Config.class)
                        .invoke(null, steps, getWidth(), getHeight(), Bitmap.Config.valueOf("HARDWARE"));
                return out.copy(Bitmap.Config.ARGB_8888, true);
            } catch (Exception e) {
                Log.w("Noira", "Can't draw widget " + number, e);
                return null;
            }
        }

        // From Android 12 on, all widgets have round corners. Only the graphics card cuts them by itself. A widget can say which part is its
        // background and how round that is. For the others, it is the part that Android's own home screen takes.
        void cut(Bitmap out) {
            View back = named(view);
            boolean itself = back != null && back.getClipToOutline();
            if (back == null && view.getChildCount() > 0) {
                back = first(view.getChildAt(0));
            }
            if (back == null) {
                back = view;
            }
            float round = 0;
            if (back.getClipToOutline() && back.getOutlineProvider() != null) {
                try {
                    Outline line = new Outline();
                    back.getOutlineProvider().getOutline(back, line);
                    round = (Float) Outline.class.getMethod("getRadius").invoke(line);
                } catch (Exception e) {
                    // Then as all others.
                }
            }
            if (!itself || round < 0) {
                int id = getResources().getIdentifier("system_app_widget_background_radius", "dimen", "android");
                float most = 16 * getResources().getDisplayMetrics().density;
                round = Math.max(round, id == 0 ? 0 : Math.min(getResources().getDimension(id), most));
            }
            if (round <= 0) {
                return;
            }
            Rect area = new Rect(0, 0, back.getWidth(), back.getHeight());
            offsetDescendantRectToMyCoords(back, area);
            Path corners = new Path();
            corners.setFillType(Path.FillType.EVEN_ODD);
            corners.addRect(new RectF(area), Path.Direction.CW);
            corners.addRoundRect(new RectF(visible(out, area)), round, round, Path.Direction.CW);
            Paint nothing = new Paint(Paint.ANTI_ALIAS_FLAG);
            nothing.setXfermode(new PorterDuffXfermode(PorterDuff.Mode.CLEAR));
            new Canvas(out).drawPath(corners, nothing);
        }

        // Older widgets have a background with some empty room or a shadow around it, in which round corners would hardly show. So this
        // looks for its edges from the middle of each side. When it has round corners itself or no clear edge, `area` stays as it is.
        Rect visible(Bitmap from, Rect area) {
            Rect all = new Rect(area);
            if (!all.intersect(0, 0, from.getWidth(), from.getHeight()) || all.width() < 16 || all.height() < 16) {
                return area;
            }
            int x = all.centerX(), y = all.centerY(), most = Math.min(all.width(), all.height()) / 8;
            int left = 0, top = 0, right = 0, bottom = 0;
            while (left < most && isEmpty(from, all.left + left, y)) {
                left++;
            }
            while (top < most && isEmpty(from, x, all.top + top)) {
                top++;
            }
            while (right < most && isEmpty(from, all.right - 1 - right, y)) {
                right++;
            }
            while (bottom < most && isEmpty(from, x, all.bottom - 1 - bottom)) {
                bottom++;
            }
            if (left == most || top == most || right == most || bottom == most) {
                return area;
            }
            Rect out = new Rect(all.left + left, all.top + top, all.right - right, all.bottom - bottom);
            // A dot a little inside of each corner. The round corners of old widgets are very small.
            int in = Math.round(3 * getResources().getDisplayMetrics().density);
            boolean open = isEmpty(from, out.left + in, out.top + in) || isEmpty(from, out.right - 1 - in, out.top + in)
                    || isEmpty(from, out.left + in, out.bottom - 1 - in) || isEmpty(from, out.right - 1 - in, out.bottom - 1 - in);
            return open ? area : out;
        }

        boolean isEmpty(Bitmap from, int x, int y) {
            return from.getPixel(x, y) >>> 24 < 128;
        }

        void touch(int what, float x, float y) {
            long now = SystemClock.uptimeMillis();
            if (what == MotionEvent.ACTION_DOWN) {
                since = now;
            }
            MotionEvent event = MotionEvent.obtain(since, now, what, x, y, 0);
            event.setSource(InputDevice.SOURCE_TOUCHSCREEN);
            dispatchTouchEvent(event);
            event.recycle();
        }
    }

    // Makes a widget this large, in dots of the screen.
    void show(int number, int w, int h) {
        Shown one = shown.get(number);
        if (one == null) {
            AppWidgetProviderInfo about = all.getAppWidgetInfo(number);
            if (about == null) {
                // Its app is gone.
                return;
            }
            one = new Shown(number, about);
            shown.put(number, one);
            room.addView(one, new FrameLayout.LayoutParams(w, h));
        } else {
            one.setLayoutParams(new FrameLayout.LayoutParams(w, h));
        }
        // The program asks again when it lost the last one, so it doesn't have to take that first.
        one.waits = false;
        one.requestLayout();
        float dot = phone.getResources().getDisplayMetrics().density;
        one.view.updateAppWidgetSize(null, (int) (w / dot), (int) (h / dot), (int) (w / dot), (int) (h / dot));
    }

    void touch(int number, int what, int x, int y) {
        Shown one = shown.get(number);
        if (one != null) {
            one.touch(what, x, y);
        }
    }

    // The next picture of this widget may come.
    void next(final int number) {
        phone.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Shown one = shown.get(number);
                if (one != null) {
                    one.taken();
                }
            }
        });
    }

    // The last picture of a widget, for the program, which takes it from another thread.
    byte[] take(int number) {
        byte[] out;
        synchronized (pictures) {
            out = pictures.remove(number);
        }
        next(number);
        return out == null ? new byte[0] : out;
    }

    // Android asks the person whether this app may show widgets, and a widget can have settings that come first.
    void add(String id) {
        give(-1);
        ComponentName which = ComponentName.unflattenFromString(id);
        asked = host.allocateAppWidgetId();
        try {
            if (all.bindAppWidgetIdIfAllowed(asked, which)) {
                setUp();
                return;
            }
            phone.startActivityForResult(new Intent(AppWidgetManager.ACTION_APPWIDGET_BIND)
                    .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, asked)
                    .putExtra(AppWidgetManager.EXTRA_APPWIDGET_PROVIDER, which), MAY);
        } catch (RuntimeException e) {
            Log.w("Noira", "Can't add the widget " + id, e);
            give(-1);
        }
    }

    void setUp() {
        AppWidgetProviderInfo about = all.getAppWidgetInfo(asked);
        int says = features(about);
        if (about.configure == null || (says & NEEDS_NO_SETUP) != 0 && (says & CAN_CHANGE) != 0) {
            give(asked);
        } else {
            host.startAppWidgetConfigureActivityForResult(phone, asked, 0, SETS_UP, null);
        }
    }

    void answered(int what, int answer) {
        if (asked == 0 || what != MAY && what != SETS_UP) {
            return;
        }
        try {
            if (answer != Activity.RESULT_OK) {
                give(-1);
            } else if (what == MAY) {
                setUp();
            } else {
                give(asked);
            }
        } catch (RuntimeException e) {
            Log.w("Noira", "Can't set up a widget", e);
            give(-1);
        }
    }

    // Tells the program how it went, when it waits for that.
    void give(int number) {
        if (asked == 0) {
            return;
        }
        if (number < 0) {
            host.deleteAppWidgetId(asked);
        }
        asked = 0;
        phone.tell(Phone.WIDGET_ADDED, number);
    }

    void remove(int number) {
        Shown one = shown.remove(number);
        if (one != null) {
            room.removeView(one);
        }
        synchronized (pictures) {
            pictures.remove(number);
        }
        host.deleteAppWidgetId(number);
    }

    // The part that a widget calls its background, or null when there is none or more than one.
    static View named(View all) {
        View[] found = new View[1];
        return count(all, found) == 1 ? found[0] : null;
    }

    static int count(View from, View[] found) {
        if (from.getId() == android.R.id.background) {
            found[0] = from;
            return 1;
        }
        int out = 0;
        if (from instanceof ViewGroup) {
            ViewGroup group = (ViewGroup) from;
            for (int i = 0; i < group.getChildCount(); i++) {
                out += count(group.getChildAt(i), found);
            }
        }
        return out;
    }

    // The outermost part that shows something itself or holds more than one that does. Parts around it only leave room.
    static View first(View from) {
        if (from.getVisibility() != View.VISIBLE) {
            return null;
        }
        if (!from.willNotDraw() || from.getForeground() != null || from.getBackground() != null) {
            return from;
        }
        View out = null;
        if (from instanceof ViewGroup) {
            ViewGroup group = (ViewGroup) from;
            for (int i = 0; i < group.getChildCount(); i++) {
                View one = first(group.getChildAt(i));
                if (one != null && out != null) {
                    return from;
                }
                out = one != null ? one : out;
            }
        }
        return out;
    }

    static int features(AppWidgetProviderInfo about) {
        return number(about, "widgetFeatures");
    }

    // What the library that this is built with doesn't have yet.
    static int number(AppWidgetProviderInfo about, String what) {
        try {
            return AppWidgetProviderInfo.class.getField(what).getInt(about);
        } catch (Exception e) {
            return 0;
        }
    }

    // For each kind: its name for Android, its own, that of its app, and numbers with a space between them.
    static String kinds(Phone phone) {
        PackageManager apps = phone.getPackageManager();
        StringBuilder out = new StringBuilder();
        for (AppWidgetProviderInfo each : AppWidgetManager.getInstance(phone).getInstalledProviders()) {
            if ((each.widgetCategory & AppWidgetProviderInfo.WIDGET_CATEGORY_HOME_SCREEN) == 0 || (features(each) & IS_HIDDEN) != 0) {
                continue;
            }
            String app = each.provider.getPackageName();
            try {
                app = apps.getApplicationLabel(apps.getApplicationInfo(app, 0)).toString();
            } catch (PackageManager.NameNotFoundException e) {
                // It was removed just now.
            }
            String name = each.loadLabel(apps);
            out.append(each.provider.flattenToString()).append('\0');
            out.append((name == null ? app : name).replace("\0", "")).append('\0');
            out.append(app.replace("\0", "")).append('\0');
            int w = each.minWidth, h = each.minHeight;
            boolean wider = (each.resizeMode & AppWidgetProviderInfo.RESIZE_HORIZONTAL) != 0;
            boolean higher = (each.resizeMode & AppWidgetProviderInfo.RESIZE_VERTICAL) != 0;
            int leastW = wider && each.minResizeWidth > 0 ? Math.min(each.minResizeWidth, w) : w;
            int leastH = higher && each.minResizeHeight > 0 ? Math.min(each.minResizeHeight, h) : h;
            for (int n : new int[] {w, h, leastW, leastH, number(each, "targetCellWidth"), number(each, "targetCellHeight"),
                    wider ? 1 : 0, higher ? 1 : 0}) {
                out.append(n).append(' ');
            }
            out.append('\0');
        }
        return out.toString();
    }

    // What a kind looks like, no larger than `side`.
    static byte[] preview(Phone phone, String id, int side) {
        ComponentName which = ComponentName.unflattenFromString(id);
        for (AppWidgetProviderInfo each : AppWidgetManager.getInstance(phone).getInstalledProviders()) {
            if (!each.provider.equals(which)) {
                continue;
            }
            Drawable look = each.loadPreviewImage(phone, 0);
            if (look == null) {
                look = each.loadIcon(phone, 0);
            }
            if (look == null) {
                return new byte[0];
            }
            float w = Math.max(look.getIntrinsicWidth(), 1), h = Math.max(look.getIntrinsicHeight(), 1);
            float much = side / Math.max(w, h);
            Bitmap out = Bitmap.createBitmap(Math.max((int) (w * much), 1), Math.max((int) (h * much), 1), Bitmap.Config.ARGB_8888);
            look.setBounds(0, 0, out.getWidth(), out.getHeight());
            look.draw(new Canvas(out));
            return Phone.dots_of(out);
        }
        return new byte[0];
    }
}
