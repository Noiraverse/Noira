// The part of an app that Android only takes from Java: text from its keyboards. Everything else is in Noira.
//
// The program gets one end of a socket, whose number is in the variable NOIRA_KEYS. A message is a number for what it is, how many
// bytes follow, and those bytes. Numbers have 32 bits, with the lowest byte first.
//
// Rebuild `phone.dex` after a change. CONTRIBUTING.md says how.
package noira;

import android.app.NativeActivity;
import android.content.Context;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.system.Os;
import android.system.OsConstants;
import android.text.Editable;
import android.text.InputType;
import android.view.KeyEvent;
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

public class Phone extends NativeActivity implements Runnable {
    // To the program: letters that are done, the word that isn't, how much to delete before and after the cursor, and a key.
    static final int TYPED = 1, WORD = 2, DELETE = 3, KEY = 4;
    // From the program: open the keyboard for a text or for a password, and close it.
    static final int TEXT = 1, SECRET = 2, CLOSE = 3;

    FileOutputStream to;
    DataInputStream from;
    Box box;
    Typing typing;
    int does;

    @Override
    protected void onCreate(Bundle state) {
        try {
            FileDescriptor own = new FileDescriptor(), other = new FileDescriptor();
            Os.socketpair(OsConstants.AF_UNIX, OsConstants.SOCK_STREAM, 0, own, other);
            to = new FileOutputStream(own);
            from = new DataInputStream(new FileInputStream(own));
            Os.setenv("NOIRA_KEYS", "" + ParcelFileDescriptor.dup(other).detachFd(), true);
            Os.close(other);
        } catch (Exception e) {
            // The program goes on without a keyboard.
            to = null;
        }
        // This starts the program.
        super.onCreate(state);
        box = new Box(this);
        addContentView(box, new ViewGroup.LayoutParams(1, 1));
        if (to != null) {
            Thread listens = new Thread(this);
            listens.setDaemon(true);
            listens.start();
        }
    }

    // Hears what the program asks for.
    @Override
    public void run() {
        try {
            while (true) {
                final int what = Integer.reverseBytes(from.readInt());
                from.readFully(new byte[Integer.reverseBytes(from.readInt())]);
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        ask(what);
                    }
                });
            }
        } catch (IOException e) {
            // The program ended.
        }
    }

    void ask(int what) {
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
        byte[] all = new byte[8 + more.length];
        put(all, 0, what);
        put(all, 4, more.length);
        System.arraycopy(more, 0, all, 8, more.length);
        try {
            to.write(all);
        } catch (IOException e) {
            // The program ended.
        }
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
            tell(KEY, KeyEvent.KEYCODE_ENTER, 256);
            tell(KEY, KeyEvent.KEYCODE_ENTER, 0);
            return true;
        }
    }
}
