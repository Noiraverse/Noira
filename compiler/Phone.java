// The part of an app that Android only takes from Java: text from its keyboards, and what is copied. Everything else is in Noira.
//
// The program gets one end of two sockets, whose numbers are in the variables NOIRA_KEYS and NOIRA_COPIES. A message is a number for what it is, how many
// bytes follow, and those bytes. Numbers have 32 bits, with the lowest byte first.
//
// Rebuild `phone.dex` after a change. CONTRIBUTING.md says how.
package noira;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Rect;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.system.Os;
import android.system.OsConstants;
import android.text.Editable;
import android.text.InputType;
import android.view.ActionMode;
import android.view.KeyEvent;
import android.view.MenuItem;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import java.io.DataInputStream;
import java.io.FileDescriptor;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

public class Phone extends NativeActivity implements Runnable {
    // To the program: letters that are done, the word that isn't, how much to delete before and after the cursor, and a key.
    static final int TYPED = 1, WORD = 2, DELETE = 3, KEY = 4;
    // From the program: open the keyboard for a text or for a password, close it, and show the menu with "Copy" and "Paste" or take it
    // away. For the menu, two numbers follow: where the finger is, in dots from the left and the top of what the program draws.
    static final int TEXT = 1, SECRET = 2, CLOSE = 3, MENU = 4, NO_MENU = 5;
    // Through the other socket: copy this text, or say what was copied. Each gets one message back, with the same number. The
    // program waits for it, so it comes from a thread of its own.
    static final int COPY = 1, PASTE = 2;

    FileOutputStream to;
    DataInputStream from;
    ClipboardManager copies;
    Box box;
    Typing typing;
    ActionMode menu;
    int does;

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
        try {
            final FileDescriptor own = shared("NOIRA_COPIES");
            start(new Runnable() {
                @Override
                public void run() {
                    copy(new DataInputStream(new FileInputStream(own)), new FileOutputStream(own));
                }
            });
        } catch (Exception e) {
            // And without copies.
        }
        // This starts the program.
        super.onCreate(state);
        box = new Box(this);
        addContentView(box, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        if (to != null) {
            start(this);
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

    void copy(DataInputStream asked, FileOutputStream answers) {
        try {
            while (true) {
                int what = Integer.reverseBytes(asked.readInt());
                byte[] more = new byte[Integer.reverseBytes(asked.readInt())];
                asked.readFully(more);
                byte[] out = new byte[0];
                try {
                    if (what == COPY) {
                        copies.setPrimaryClip(ClipData.newPlainText("", new String(more, "UTF-8")));
                        out = new byte[1];
                    } else if (what == PASTE) {
                        ClipData all = copies.getPrimaryClip();
                        if (all != null && all.getItemCount() > 0) {
                            out = all.getItemAt(0).coerceToText(this).toString().getBytes("UTF-8");
                        }
                    }
                } catch (RuntimeException e) {
                    // The text is too long for Android, or another app doesn't give it away. Then the answer is empty.
                }
                answers.write(message(what, out));
            }
        } catch (IOException e) {
            // The program ended.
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
        if (menu != null) {
            menu.finish();
        }
        if (what == MENU) {
            ByteBuffer place = ByteBuffer.wrap(more).order(ByteOrder.LITTLE_ENDIAN);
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

    void tell(int what, byte[] more) {
        if (to == null) {
            return;
        }
        try {
            to.write(message(what, more));
        } catch (IOException e) {
            // The program ended.
        }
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
            return true;
        }

        @Override
        public boolean onPrepareActionMode(ActionMode mode, android.view.Menu all) {
            return false;
        }

        @Override
        public boolean onActionItemClicked(ActionMode mode, MenuItem item) {
            press(keys[item.getItemId()], 4);
            mode.finish();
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
            about.initialSelStart = 0;
            about.initialSelEnd = 0;
            typing = new Typing(this);
            return typing;
        }
    }

    // `super` keeps what was typed since the keyboard opened, because some keyboards ask for it.
    class Typing extends BaseInputConnection {
        boolean quiet;

        Typing(View view) {
            super(view, true);
        }

        @Override
        public boolean commitText(CharSequence text, int cursor) {
            super.commitText(text, cursor);
            say(TYPED, text);
            return true;
        }

        @Override
        public boolean setComposingText(CharSequence text, int cursor) {
            super.setComposingText(text, cursor);
            say(WORD, text);
            return true;
        }

        @Override
        public boolean finishComposingText() {
            Editable all = getEditable();
            int start = getComposingSpanStart(all), end = getComposingSpanEnd(all);
            if (!quiet && start >= 0 && end > start) {
                say(TYPED, all.subSequence(start, end));
            }
            return super.finishComposingText();
        }

        // Makes the last word one that isn't done again, as when the person deletes the space behind it.
        @Override
        public boolean setComposingRegion(int start, int end) {
            Editable all = getEditable();
            int from = Math.max(Math.min(start, end), 0), until = Math.min(Math.max(start, end), all.length());
            if (from >= until || until != all.length() || getComposingSpanStart(all) >= 0) {
                return false;
            }
            tell(DELETE, letters(from, until), 0);
            super.setComposingRegion(from, until);
            say(WORD, all.subSequence(from, until));
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            Editable all = getEditable();
            int word = getComposingSpanStart(all);
            int end = word >= 0 ? word : all.length();
            // What is before that was there already when the keyboard opened.
            int known = Math.min(before, end);
            tell(DELETE, letters(end - known, end) + before - known, after);
            return super.deleteSurroundingText(before, after);
        }

        int letters(int from, int until) {
            return Character.codePointCount(getEditable(), from, until);
        }

        @Override
        public boolean sendKeyEvent(KeyEvent e) {
            Editable all = getEditable();
            if (e.getAction() == KeyEvent.ACTION_DOWN && e.getKeyCode() == KeyEvent.KEYCODE_DEL && all.length() > 0) {
                all.delete(Character.offsetByCodePoints(all, all.length(), -1), all.length());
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
