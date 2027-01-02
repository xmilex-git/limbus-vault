package io.github.xmilexgit.mephistopheles;

import android.accessibilityservice.AccessibilityService;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.drawable.GradientDrawable;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.nio.ByteBuffer;
import java.util.Arrays;

/** 림버스가 앞에 있는 동안 그 창만 찍어 읽고, 등급과 작은 단추를 띄운다. */
public final class Overlay extends AccessibilityService {
    private static final String GAME = "com.ProjectMoon.LimbusCompany", TAG = "mephisto";
    private static final long NEWS = 5 * 60_000;
    /** 게임은 이보다 긴 화면에서 양옆을 비운다. */
    private static final int LONG = 20, SHORT = 9;

    private final Handler main = new Handler(Looper.getMainLooper());
    private HandlerThread thread;
    private Handler work;
    private WindowManager windows;
    private SharedPreferences kept;
    private float dp;

    // 읽는 스레드의 것.
    private Supply supply;
    private long engine;
    private ByteBuffer pixels;
    private byte[] saved = {};
    private long asked;
    private volatile boolean playing;
    private volatile boolean hidden;

    // 화면 스레드의 것.
    private Marks marks;
    private LinearLayout panel;
    private TextView button;
    private WindowManager.LayoutParams place;
    private boolean open;
    private String floor = "0", deck = "";

    @Override protected void onServiceConnected() {
        if (Setup.sent) {
            startActivity(new Intent(this, Setup.class)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP));
        }
        windows = (WindowManager) createDisplayContext(getSystemService(android.hardware.display.DisplayManager.class)
            .getDisplay(0)).getSystemService(Context.WINDOW_SERVICE);
        kept = getSharedPreferences("place", MODE_PRIVATE);
        dp = getResources().getDisplayMetrics().density;
        thread = new HandlerThread("eye", android.os.Process.THREAD_PRIORITY_BACKGROUND);
        thread.start();
        work = new Handler(thread.getLooper());
        work.post(() -> {
            supply = new Supply(this);
            load();
            main.post(this::check);
        });
    }

    private void load() {
        long old = engine;
        if (old != 0) supply.save(Engine.saved(old));
        try { engine = supply.open(); } catch (java.io.IOException e) { engine = 0; }
        if (old != 0) Engine.close(old);
        Log.i(TAG, "data " + (engine != 0));
    }

    @Override public void onAccessibilityEvent(AccessibilityEvent e) { check(); }
    @Override public void onInterrupt() {}

    @Override public void onDestroy() {
        playing = false;
        hide();
        if (work != null) {
            work.removeCallbacksAndMessages(null);
            work.post(() -> { if (engine != 0) Engine.close(engine); engine = 0; });
            thread.quitSafely();
        }
        super.onDestroy();
    }

    /** 지금 보이는 림버스 창. 그 위에 다른 앱이 있으면 없는 것으로 친다. */
    private AccessibilityWindowInfo game() {
        for (AccessibilityWindowInfo w : getWindows()) {
            if (w.getType() != AccessibilityWindowInfo.TYPE_APPLICATION) continue;
            AccessibilityNodeInfo root = w.getRoot();
            if (root != null && GAME.contentEquals(root.getPackageName() == null ? "" : root.getPackageName())) return w;
            if (w.isActive()) return null;
        }
        return null;
    }

    private void check() {
        if (work == null) return;
        boolean now = game() != null;
        if (now == playing) return;
        playing = now;
        if (now) {
            work.post(this::tick);
        } else {
            hide();
            work.post(() -> { if (engine != 0) Engine.rest(engine); });
        }
    }

    // ── 읽기 ──

    private final Runnable tick = this::tick;

    private void later(long ms) {
        work.removeCallbacks(tick);
        if (playing) work.postDelayed(tick, ms);
    }

    private void tick() {
        if (!playing || engine == 0) return;
        long now = SystemClock.elapsedRealtime();
        if (asked == 0 || now - asked > NEWS) {
            asked = now;
            // 인터넷이 느려도 읽기를 막지 않는다.
            new Thread(() -> { if (supply.fetch()) work.post(this::load); }).start();
        }
        if (hidden) { later(1000); return; }
        AccessibilityWindowInfo w = game();
        if (w == null) { main.post(this::check); return; }
        Rect at = new Rect();
        w.getBoundsInScreen(at);
        // 창만 찍으므로 우리가 띄운 것은 안 찍힌다.
        takeScreenshotOfWindow(w.getId(), work::post, new TakeScreenshotCallback() {
            @Override public void onSuccess(ScreenshotResult r) {
                long next = 500;
                try { next = look(r, at); } catch (RuntimeException e) { Log.w(TAG, e); }
                later(next);
            }
            @Override public void onFailure(int code) {
                if (code != ERROR_TAKE_SCREENSHOT_INTERVAL_TIME_SHORT) Log.w(TAG, "shot " + code);
                later(500);
            }
        });
    }

    private long look(ScreenshotResult r, Rect at) {
        Bitmap soft;
        try (android.hardware.HardwareBuffer b = r.getHardwareBuffer()) {
            Bitmap hard = Bitmap.wrapHardwareBuffer(b, r.getColorSpace());
            if (hard == null) return 500;
            soft = hard.copy(Bitmap.Config.ARGB_8888, false);
        }
        int width = soft.getWidth(), height = soft.getHeight();
        if (width <= height && width * 10 < height * 9) { soft.recycle(); return 800; }
        int size = soft.getByteCount(), stride = soft.getRowBytes();
        if (pixels == null || pixels.capacity() < size) pixels = ByteBuffer.allocateDirect(size);
        pixels.clear();
        soft.copyPixelsToBuffer(pixels);
        soft.recycle();
        int wide = Math.min(width, height * LONG / SHORT), x = (width - wide) / 2;
        long start = SystemClock.elapsedRealtime();
        long got = Engine.look(engine, pixels, stride, x, wide, height, start);
        if ((got >> 32) != 0) {
            Log.i(TAG, (SystemClock.elapsedRealtime() - start) + "ms " + wide + "x" + height + " " + Engine.text(Engine.heard(engine)));
            publish(wide, height, at.left + x, at.top);
        } else if (button == null) {
            publish(wide, height, at.left + x, at.top);
        }
        return Math.max(0, (int) got - (SystemClock.elapsedRealtime() - start));
    }

    private int lastWide, lastHeight, lastX, lastY;

    private void publish(int wide, int height, int x, int y) {
        lastWide = wide; lastHeight = height; lastX = x; lastY = y;
        String text = Engine.text(Engine.marks(engine, wide, height));
        byte[] progress = Engine.saved(engine);
        if (!Arrays.equals(progress, saved)) { supply.save(progress); saved = progress; }
        main.post(() -> show(text, x, y, height));
    }

    private void act(int what, int n) {
        work.post(() -> {
            if (engine == 0) return;
            Engine.act(engine, what, n);
            publish(lastWide, lastHeight, lastX, lastY);
        });
    }

    // ── 띄우기 ──

    private WindowManager.LayoutParams layout(int w, int h, int flags) {
        WindowManager.LayoutParams p = new WindowManager.LayoutParams(w, h,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS | flags, PixelFormat.TRANSLUCENT);
        p.gravity = Gravity.TOP | Gravity.LEFT;
        p.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        p.setFitInsetsTypes(0);
        return p;
    }

    private void show(String text, int x, int y, int height) {
        if (!playing) return;
        if (marks == null) {
            marks = new Marks(windowContext());
            windows.addView(marks, layout(-1, -1, WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE));
            addButton(x, y, height);
        }
        for (String row : text.split("\n")) {
            String[] v = row.split("\t", -1);
            if (v[0].equals("F")) { floor = v[1]; deck = v[2]; }
        }
        marks.show(hidden ? "" : text, x, y);
        label();
        inside();
    }

    private Context windowContext() { return this; }

    private void hide() {
        if (marks != null) windows.removeView(marks);
        if (panel != null) windows.removeView(panel);
        marks = null; panel = null; button = null; open = false;
    }

    private GradientDrawable plate(int color, float radius) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(radius * dp);
        return d;
    }

    private TextView cell(String text, int color, Runnable tap) {
        TextView t = new TextView(this);
        t.setText(text);
        t.setTextSize(14);
        t.setTextColor(color);
        t.setGravity(Gravity.CENTER);
        int p = (int) (10 * dp);
        t.setPadding(p, p, p, p);
        if (tap != null) t.setOnClickListener(v -> tap.run());
        return t;
    }

    private void addButton(int x, int y, int height) {
        panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        place = layout(-2, -2, 0);
        place.x = kept.getInt("x", x + (int) (8 * dp));
        // 왼쪽 위에는 합성 목록이 뜬다.
        place.y = kept.getInt("y", y + height * 55 / 100);
        button = cell("?", 0xFFFFE066, null);
        button.setMinWidth((int) (44 * dp));
        button.setOnTouchListener(new Drag());
        panel.addView(button);
        panel.setBackground(plate(0xE0121923, 12));
        windows.addView(panel, place);
    }

    /** 폴드를 접거나 펴서 화면이 작아져도 단추가 밖에 남지 않게 한다. */
    private void inside() {
        Rect whole = windows.getCurrentWindowMetrics().getBounds();
        int x = Math.max(0, Math.min(place.x, whole.width() - Math.max(panel.getWidth(), (int) (44 * dp))));
        int y = Math.max(0, Math.min(place.y, whole.height() - Math.max(panel.getHeight(), (int) (44 * dp))));
        if (x == place.x && y == place.y) return;
        place.x = x;
        place.y = y;
        windows.updateViewLayout(panel, place);
    }

    private void label() {
        if (button == null) return;
        boolean known = !deck.isEmpty();
        button.setText(hidden ? "보기" : known ? floor + "층" + (open ? "  " + deck : "") : "?");
        button.setTextColor(known ? 0xFF3DDBB4 : 0xFFFFE066);
    }

    /** 끌면 옮기고, 누르면 펼친다. */
    private final class Drag implements View.OnTouchListener {
        private float x, y;
        private int left, top;
        private boolean moved;

        @Override public boolean onTouch(View v, MotionEvent e) {
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN -> { x = e.getRawX(); y = e.getRawY(); left = place.x; top = place.y; moved = false; }
                case MotionEvent.ACTION_MOVE -> {
                    if (!moved && Math.hypot(e.getRawX() - x, e.getRawY() - y) < 8 * dp) return true;
                    moved = true;
                    Rect whole = windows.getCurrentWindowMetrics().getBounds();
                    place.x = Math.max(0, Math.min(whole.width() - panel.getWidth(), left + (int) (e.getRawX() - x)));
                    place.y = Math.max(0, Math.min(whole.height() - panel.getHeight(), top + (int) (e.getRawY() - y)));
                    windows.updateViewLayout(panel, place);
                }
                case MotionEvent.ACTION_UP -> {
                    if (moved) kept.edit().putInt("x", place.x).putInt("y", place.y).apply();
                    else if (hidden) setHidden(false);
                    else unfold(!open);
                }
                default -> { }
            }
            return true;
        }
    }

    private void setHidden(boolean on) {
        hidden = on;
        unfold(false);
        if (on) marks.show("", 0, 0); else act(-1, 0);
        label();
    }

    private void unfold(boolean on) {
        open = on;
        while (panel.getChildCount() > 1) panel.removeViewAt(1);
        if (on) {
            LinearLayout row = new LinearLayout(this);
            row.addView(cell("층 −", 0xFFF2F5F8, () -> act(0, 0)));
            row.addView(cell("층 +", 0xFFF2F5F8, () -> act(1, 0)));
            row.addView(cell("기프트", 0xFFF2F5F8, this::gifts));
            row.addView(cell("숨기기", 0xFFF2F5F8, () -> setHidden(true)));
            panel.addView(row);
        }
        label();
    }

    /** 가진 기프트 고치기. 누르면 가졌다, 안 가졌다가 바뀐다. */
    private void gifts() {
        if (panel.getChildCount() > 2) { panel.removeViewAt(2); return; }
        work.post(() -> {
            if (engine == 0) return;
            String all = Engine.text(Engine.gifts(engine));
            main.post(() -> {
                if (!open || panel == null || panel.getChildCount() != 2) return;
                LinearLayout list = new LinearLayout(this);
                list.setOrientation(LinearLayout.VERTICAL);
                for (String line : all.split("\n")) {
                    String[] v = line.split("\t", -1);
                    if (v.length < 4) continue;
                    boolean[] own = {v[2].equals("1")};
                    TextView t = cell("", 0, null);
                    t.setGravity(Gravity.START);
                    Runnable paint = () -> {
                        t.setText((own[0] ? "✓  " : "–  ") + v[3]);
                        t.setTextColor(own[0] ? 0xFF3DDBB4 : 0xFF9AA5B1);
                    };
                    paint.run();
                    t.setOnClickListener(x -> { own[0] = !own[0]; paint.run(); act(2, Integer.parseInt(v[1])); });
                    list.addView(t);
                }
                if (list.getChildCount() == 0) list.addView(cell("편성 화면을 먼저 열어 주세요", 0xFF9AA5B1, null));
                ScrollView s = new ScrollView(this);
                s.addView(list);
                int tall = Math.min((int) (260 * dp), windows.getCurrentWindowMetrics().getBounds().height() / 2);
                panel.addView(s, new LinearLayout.LayoutParams(-1, tall));
            });
        });
    }
}
