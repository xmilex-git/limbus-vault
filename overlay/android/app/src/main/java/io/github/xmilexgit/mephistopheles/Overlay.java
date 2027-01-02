package io.github.xmilexgit.mephistopheles;

import android.accessibilityservice.AccessibilityService;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.RectF;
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
    private static final String GAME = "com.ProjectMoon.LimbusCompany", TITLE = "LimbusCompany", TAG = "mephisto";
    private static final long NEWS = 5 * 60_000, LOST = 5000;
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
    /** 찍어 달라고 하고 답을 기다리는 중이다. */
    private boolean waiting;
    private volatile boolean playing;
    private volatile boolean hidden;
    /** 게임 화면을 마지막으로 누른 때와, 지금 보는 화면을 찍은 때. */
    private volatile long touched;
    private long shot;

    // 화면 스레드의 것.
    private Marks marks;
    private Board board;
    private String boardText = "", markText = "";
    /** 게임 화면의 자리. */
    private final Rect field = new Rect();
    private LinearLayout panel;
    private volatile TextView button;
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
            check();
        });
    }

    private void load() {
        long old = engine;
        if (old != 0) supply.save(Engine.saved(old));
        try { engine = supply.open(); } catch (java.io.IOException e) { engine = 0; }
        if (old != 0) Engine.close(old);
        Log.i(TAG, "data " + (engine != 0));
    }

    @Override public void onAccessibilityEvent(AccessibilityEvent e) { recheck(0); }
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

    /** 마지막으로 본 림버스 창의 번호. 게임이 멈춰 있어도 이것으로 알아본다. */
    private int known = -1;
    /** 앞에 있는 앱이 대답을 안 해서 림버스인지 아직 모른다. */
    private boolean unsure;

    /** 지금 보이는 림버스 창. 그 위에 다른 앱이 있으면 없는 것으로 친다. 게임이 멈춰 있으면 몇 초 걸릴 수 있다. */
    private AccessibilityWindowInfo game() {
        unsure = false;
        for (AccessibilityWindowInfo w : getWindows()) {
            if (w.getType() != AccessibilityWindowInfo.TYPE_APPLICATION) continue;
            if (w.getId() == known) return w;
            AccessibilityNodeInfo root = w.getRoot();
            CharSequence owner = root == null ? null : root.getPackageName();
            // 게임이 대답을 안 하면 창 이름으로 알아본다.
            if (owner != null ? GAME.contentEquals(owner) : w.getTitle() != null && TITLE.contentEquals(w.getTitle())) {
                Log.i(TAG, "window " + w.getId() + (owner == null ? " by title" : ""));
                known = w.getId();
                // 게임을 새로 켰으면 숨겨 둔 것도 푼다.
                hidden = false;
                return w;
            }
            if (owner == null) unsure = true;
            if (w.isActive()) return null;
        }
        return null;
    }

    private final Runnable check = this::check;

    private void recheck(long ms) {
        if (work == null) return;
        work.removeCallbacks(check);
        work.postDelayed(check, ms);
    }

    /** 읽는 스레드에서 부른다. */
    private void check() {
        boolean now = game() != null;
        // 창 소식은 바뀔 때만 온다. 모르는 채로 두면 다시 물어볼 계기가 없다.
        if (!now && unsure) recheck(1000);
        if (now == playing) return;
        playing = now;
        Log.i(TAG, now ? "game" : "no game");
        if (now) {
            later(0);
        } else {
            main.post(this::hide);
            if (engine != 0) Engine.rest(engine);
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
        AccessibilityWindowInfo w = game();
        if (w == null) { check(); later(500); return; }
        Rect at = new Rect();
        w.getBoundsInScreen(at);
        if (hidden) {
            // 숨긴 채로 다른 앱에 다녀와도 「보기」 단추는 있어야 한다.
            if (button == null) main.post(() -> show("", at.left, at.top, at.height()));
            later(1000);
            return;
        }
        // 게임이 꺼지는 중이면 답이 안 올 수 있다. 그래도 멈추지 않게 미리 걸어 둔다.
        later(LOST);
        if (waiting) Log.w(TAG, "shot lost");
        waiting = true;
        shot = SystemClock.elapsedRealtime();
        // 창만 찍으므로 우리가 띄운 것은 안 찍힌다.
        takeScreenshotOfWindow(w.getId(), work::post, new TakeScreenshotCallback() {
            @Override public void onSuccess(ScreenshotResult r) {
                waiting = false;
                if (engine == 0) { r.getHardwareBuffer().close(); return; }
                long next = 500;
                try { next = look(r, at); } catch (RuntimeException e) { Log.w(TAG, e); }
                later(next);
            }
            @Override public void onFailure(int code) {
                waiting = false;
                Log.w(TAG, "shot " + code);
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
        String now = Engine.text(Engine.board(engine));
        byte[] progress = Engine.saved(engine);
        if (!Arrays.equals(progress, saved)) { supply.save(progress); saved = progress; }
        long seen = shot;
        // 찍은 뒤에 눌렀으면 이미 지난 화면의 표시다.
        main.post(() -> {
            boardText = now;
            field.set(x, y, x + wide, y + height);
            show(seen < touched ? "" : text, x, y, height);
        });
    }

    /** 게임 화면을 눌렀다. 옛 표시가 새 화면에 남지 않게 먼저 치우고 바로 다시 읽는다. */
    private void touch() {
        touched = SystemClock.elapsedRealtime();
        if (marks != null) marks.show("", 0, 0);
        work.post(() -> {
            if (engine == 0 || hidden) return;
            Engine.act(engine, 4, 0);
            later(350);
        });
    }

    private void act(int what, int n) {
        work.post(() -> {
            if (engine == 0) return;
            Engine.act(engine, what, n);
            shot = SystemClock.elapsedRealtime();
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
            board = new Board(windowContext());
            windows.addView(board, layout(-1, -1, WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE));
            addButton(x, y, height);
        }
        for (String row : text.split("\n")) {
            String[] v = row.split("\t", -1);
            if (v[0].equals("F")) { floor = v[1]; deck = v[2]; }
        }
        marks.show(hidden ? "" : text, x, y);
        if (!text.isEmpty()) markText = text;
        label();
        inside();
        spread();
    }

    private Context windowContext() { return this; }

    private void hide() {
        if (marks != null) windows.removeView(marks);
        if (board != null) windows.removeView(board);
        if (panel != null) windows.removeView(panel);
        board = null; boardText = ""; marks = null; panel = null; button = null; open = false;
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
        t.setSingleLine(true);
        int p = (int) (10 * dp);
        t.setPadding(p * 8 / 10, p, p * 8 / 10, p);
        if (tap != null) t.setOnClickListener(v -> tap.run());
        return t;
    }

    private void addButton(int x, int y, int height) {
        panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        place = layout(-2, -2, WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH);
        // 어디를 눌렀는지는 모르고, 눌렀다는 것만 안다. 누른 것은 그대로 게임으로 간다.
        panel.setOnTouchListener((v, e) -> {
            if (e.getActionMasked() == MotionEvent.ACTION_OUTSIDE) touch();
            return false;
        });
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
        int y = Math.max(0, Math.min(place.y, whole.height() - Math.max(panel.getHeight(), (int) (44 * dp)) - (open ? (int) (26 * dp) : 0)));
        if (x == place.x && y == place.y) return;
        place.x = x;
        place.y = y;
        windows.updateViewLayout(panel, place);
    }

    /** 현황판을 화면마다 비어 있는 곳에 둔다. 지도와 상점, 키워드 새로고침, 합성창에서는 저절로 뜨고, 다른 데서는 단추를 펼쳤을 때 뜬다. */
    private void spread() {
        if (board == null) return;
        String kind = boardText.isEmpty() ? "none" : boardText.substring(0, boardText.indexOf('\n')).split("\t")[1];
        boolean listing = open && panel.getChildCount() > 2;
        RectF at = hidden || listing || field.isEmpty() ? null : open ? beside() : kept.getBoolean("board", true) ? spare(kind) : null;
        board.show(boardText, supply == null ? null : supply.icons, at);
    }

    /** 펼친 단추의 위나 아래 중 넓은 쪽. */
    private RectF beside() {
        float gap = 6 * dp, wide = Math.min(250 * dp, field.width() * 0.4f);
        float left = Math.max(field.left, Math.min(place.x, field.right - wide));
        float under = place.y + panel.getHeight() + gap;
        return place.y - field.top > field.bottom - under
            ? new RectF(left, field.top + gap, left + wide, place.y - gap)
            : new RectF(left, under, left + wide, field.bottom - gap);
    }

    /** 화면마다 그림이나 바탕뿐인 자리. 없으면 null. 숫자는 너비 2560, 높이 1369로 잰 화면의 것이다. */
    private RectF spare(String kind) {
        float s = field.width() / 2560f, top = field.top + (field.height() - 1369 * s) / 2, gap = 6 * dp;
        float edge = place.x + panel.getWidth() + gap;
        boolean left = place.x < field.left + field.width() * 0.25f;
        switch (kind) {
            case "map" -> {
                // 층과 팩 이름은 맨 위에 붙어 있다.
                float x = left ? edge : field.left + gap, y = field.top + 300 * s;
                return new RectF(x, y, Math.min(x + 250 * dp, field.left + 800 * s), field.bottom - gap);
            }
            case "shop" -> {
                float y = Math.max(field.top + gap, top + 240 * s);
                return new RectF(field.left + 240 * s, y, field.left + 920 * s, y + 440 * s);
            }
            // 창 오른쪽의 어두운 바탕.
            case "keyword" -> {
                return new RectF(field.left + 2184 * s, field.top + gap, field.left + 2552 * s, top + 1120 * s);
            }
            case "fuse" -> {
                // 지금 되는 합성 목록의 바로 아래.
                float y = Math.max(field.top + field.height() * 0.185f, top + 141 * s), x = field.left + 14 * s, scale = 1;
                for (String row : markText.split("\n")) {
                    String[] v = row.split("\t", -1);
                    if (v[0].equals("S")) scale = Float.parseFloat(v[1]);
                    if (v[0].equals("P")) y = field.top + (Float.parseFloat(v[2]) + Float.parseFloat(v[4])) * scale + gap;
                }
                float right = x + 330 * s, bottom = left && place.y > y ? place.y - gap : field.bottom - gap;
                return bottom - y < 60 * dp ? null : new RectF(x, y, right, bottom);
            }
            default -> { return null; }
        }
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
                    if (moved) spread();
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
        Log.i(TAG, on ? "hidden" : "shown");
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
            boolean auto = kept.getBoolean("board", true);
            row.addView(cell(auto ? "판 끄기" : "판 켜기", 0xFFF2F5F8, () -> {
                kept.edit().putBoolean("board", !auto).apply();
                unfold(false);
            }));
            row.addView(cell("새 등반", 0xFFF2F5F8, () -> act(3, 0)));
            row.addView(cell("숨기기", 0xFFF2F5F8, () -> setHidden(true)));
            panel.addView(row);
        }
        label();
        settle();
    }

    /** 단추의 새 크기가 정해진 다음에 화면 안으로 넣고 현황판을 옮긴다. */
    private void settle() {
        panel.post(() -> {
            if (panel == null) return;
            inside();
            spread();
        });
    }

    /** 가진 기프트 고치기. 누르면 가졌다, 안 가졌다가 바뀐다. */
    private void gifts() {
        if (panel.getChildCount() > 2) { panel.removeViewAt(2); settle(); return; }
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
                settle();
            });
        });
    }
}
