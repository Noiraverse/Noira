// A window of the program that lies over other apps, such as a bar or a panel, for an app with a Java part of its own. `Phone.startOver`
// starts the program for it. There can be several, and the program draws into one of them at a time, the one of the last `use`. What it drew
// into the others stays there.
//
// Everything here belongs to the main thread.
package noira;

import android.app.Dialog;
import android.view.InputQueue;
import android.view.KeyEvent;
import android.view.SurfaceHolder;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;

public class Pane implements SurfaceHolder.Callback2, InputQueue.Callback {
    final Phone phone;
    final Dialog window;
    final boolean fingers;
    // What Android gave this window, while it can be seen.
    SurfaceHolder holder;
    InputQueue queue;
    // What the keyboard types into, because Android only gives letters to a view in the window that has the keys.
    final Phone.Box box;

    // `place` says how large the window is, where, and of which type. Without FLAG_NOT_TOUCHABLE in it, the program gets the fingers.
    // `content` can be null. Nobody sees it, but a screen reader does.
    public Pane(Phone phone, WindowManager.LayoutParams place, View content) {
        this.phone = phone;
        fingers = (place.flags & WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE) == 0;
        window = new Dialog(phone.getBaseContext(), android.R.style.Theme_Translucent_NoTitleBar) {
            @Override
            public boolean dispatchKeyEvent(KeyEvent e) {
                if (e.getKeyCode() == KeyEvent.KEYCODE_BACK || e.getKeyCode() == KeyEvent.KEYCODE_ESCAPE) {
                    if (e.getAction() == KeyEvent.ACTION_UP && !e.isCanceled()) {
                        Pane.this.phone.press(KeyEvent.KEYCODE_BACK, 0);
                    }
                    return true;
                }
                return Pane.this.phone.take(e) || super.dispatchKeyEvent(e);
            }

            // New Androids ask for it this way.
            @Override
            public void onBackPressed() {
                Pane.this.phone.press(KeyEvent.KEYCODE_BACK, 0);
            }
        };
        window.setCanceledOnTouchOutside(false);
        window.getWindow().takeSurface(this);
        if (fingers) {
            window.getWindow().takeInputQueue(this);
        }
        box = fingers ? phone.new Box(window.getContext()) : null;
        if (box != null) {
            // A screen reader hears of the text boxes from `content`.
            box.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
            window.setContentView(box);
        }
        if (content != null) {
            window.addContentView(content, new ViewGroup.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        }
        window.getWindow().setAttributes(place);
    }

    // The place of the window, to change something in it and give it to `move`.
    public final WindowManager.LayoutParams place() {
        return window.getWindow().getAttributes();
    }

    public final void move(WindowManager.LayoutParams place) {
        window.getWindow().setAttributes(place);
    }

    // It is empty until the program draws into it.
    public final void show() {
        window.show();
    }

    public final void hide() {
        window.hide();
    }

    // Takes the window away for good.
    public final void close() {
        window.dismiss();
    }

    public final boolean isUsed() {
        return phone.pane == this;
    }

    // From now on, the program draws into this one and gets its fingers. When this returns, it has let go of the one before.
    public final void use() {
        Pane before = phone.pane;
        if (before == this) {
            return;
        }
        if (before != null) {
            before.leave();
        }
        phone.pane = this;
        if (box != null) {
            phone.box = box;
        }
        if (holder != null) {
            enter();
        }
        if (queue != null) {
            listen();
        }
    }

    // A window that goes away under a finger still gets the end of that touch, and Android closes an app that doesn't answer it. So the
    // program keeps listening to the last one with fingers, also while it draws into another one.
    // shortcut: it listens to one at a time, so hide one with a finger on it before using the next one with fingers, until Noice hears several.
    void listen() {
        if (phone.hears == this) {
            return;
        }
        if (phone.hears != null && phone.hears.queue != null) {
            phone.onInputQueueDestroyed(phone.hears.queue);
        }
        phone.hears = this;
        phone.onInputQueueCreated(queue);
    }

    void enter() {
        phone.surfaceCreated(holder);
        phone.surfaceChanged(holder, 0, holder.getSurfaceFrame().width(), holder.getSurfaceFrame().height());
    }

    void leave() {
        if (holder != null) {
            phone.surfaceDestroyed(holder);
        }
    }

    @Override
    public void surfaceCreated(SurfaceHolder now) {
        holder = now;
        if (isUsed()) {
            phone.surfaceCreated(now);
        }
    }

    @Override
    public void surfaceChanged(SurfaceHolder now, int form, int w, int h) {
        if (isUsed()) {
            phone.surfaceChanged(now, form, w, h);
        }
    }

    @Override
    public void surfaceRedrawNeeded(SurfaceHolder now) {
        if (isUsed()) {
            phone.surfaceRedrawNeeded(now);
        }
    }

    // As in `Phone`.
    public void surfaceRedrawNeededAsync(SurfaceHolder now, Runnable drawn) {
        if (isUsed()) {
            phone.surfaceRedrawNeededAsync(now, drawn);
        } else {
            drawn.run();
        }
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder now) {
        if (isUsed()) {
            phone.surfaceDestroyed(now);
        }
        holder = null;
    }

    @Override
    public void onInputQueueCreated(InputQueue now) {
        queue = now;
        if (isUsed()) {
            listen();
        }
    }

    @Override
    public void onInputQueueDestroyed(InputQueue now) {
        if (phone.hears == this) {
            phone.onInputQueueDestroyed(now);
            phone.hears = null;
        }
        queue = null;
    }
}
