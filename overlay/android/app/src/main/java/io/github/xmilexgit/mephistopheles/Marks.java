package io.github.xmilexgit.mephistopheles;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.view.View;

/** 게임 위의 등급. Engine.marks가 준 줄을 그대로 그린다. */
final class Marks extends View {
    /** overlay/phone/phone.blood의 colour 순서. 값은 PC판과 같다. */
    static final int[] INK = {0xFFF0814E, 0xFF6BA0FA, 0xFF9FB0C0, 0xFFA9B4BE, 0xFFFF4D4F, 0xFFF2C14E, 0xFF3DDBB4};
    private static final int DARK = 0xFF121923;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF box = new RectF();
    private String[] rows = {};
    private int left, top;

    Marks(Context c) {
        super(c);
        paint.setTypeface(Typeface.DEFAULT_BOLD);
    }

    /** 게임 화면의 왼쪽 위가 화면의 `left`, `top`에 있다. */
    void show(String text, int left, int top) {
        rows = text.isEmpty() ? new String[0] : text.split("\n");
        this.left = left;
        this.top = top;
        invalidate();
    }

    private void round(Canvas c, float x, float y, float w, float h, float r, int color) {
        paint.setColor(color);
        box.set(x, y, x + w, y + h);
        c.drawRoundRect(box, r, r, paint);
    }

    private void grade(Canvas c, float x, float y, float d, int ink, String letter) {
        float r = d * 0.28f;
        round(c, x - 2, y - 2, d + 4, d + 4, r + 2, DARK);
        round(c, x, y, d, d, r, INK[ink]);
        paint.setColor(0xFF081410);
        paint.setTextSize(d * 0.66f);
        paint.setTextAlign(Paint.Align.CENTER);
        c.drawText(letter, x + d / 2, y + d / 2 - (paint.ascent() + paint.descent()) / 2, paint);
    }

    /** 선택지 설명: 첫 줄에 안전한지와 결과, 둘째 줄에 누가 몇 퍼센트인지. */
    private void note(Canvas c, String[] v) {
        float x = f(v[1]), y = f(v[2]), w = f(v[3]), h = f(v[4]), pad = w * 0.015f;
        int color = INK[Integer.parseInt(v[5])];
        boolean two = !v[8].isEmpty();
        float line = h / (two ? 2 : 1), size = Math.min(line * 0.74f, w / 24);
        round(c, x, y, w, h, h * 0.14f, 0xF0121923);
        round(c, x, y, pad * 0.6f, h, pad * 0.3f, color);
        paint.setTextAlign(Paint.Align.LEFT);
        float used = words(c, v[6], x + pad * 1.6f, y + line / 2, size * 0.86f, w * 0.3f, color);
        words(c, v[7], x + pad * 3 + used, y + line / 2, size, w - used - pad * 4, 0xFFEEF3F6);
        if (two) words(c, v[8], x + pad * 1.6f, y + line * 1.5f, size, w - pad * 2.6f, 0xFFFFE066);
    }

    /** 너비에 맞게 줄여 적고, 그래도 길면 끝을 자른다. 쓴 너비를 돌려준다. */
    private float words(Canvas c, String text, float x, float middle, float size, float room, int color) {
        paint.setColor(color);
        paint.setTextSize(size);
        float long_ = paint.measureText(text);
        if (long_ > room) paint.setTextSize(size * Math.max(0.72f, room / long_));
        if (paint.measureText(text) > room) {
            int n = paint.breakText(text, true, room - paint.measureText("…"), null);
            text = text.substring(0, Math.max(0, n)) + "…";
        }
        c.drawText(text, x, middle - (paint.ascent() + paint.descent()) / 2, paint);
        return paint.measureText(text);
    }

    @Override protected void onDraw(Canvas c) {
        int[] at = new int[2];
        getLocationOnScreen(at);
        c.translate(left - at[0], top - at[1]);
        float x = 0, y = 0, tall = 0;
        for (String row : rows) {
            String[] v = row.split("\t", -1);
            switch (v[0]) {
                case "N" -> note(c, v);
                case "S" -> c.scale(f(v[1]), f(v[1]));
                case "B" -> grade(c, f(v[1]), f(v[2]), f(v[3]), Integer.parseInt(v[4]), v[5]);
                case "P" -> {
                    round(c, f(v[1]), f(v[2]), f(v[3]), f(v[4]), 12, 0xEB121923);
                    x = f(v[1]) + 8;
                    y = f(v[2]) + 6;
                    tall = f(v[5]);
                }
                case "L" -> {
                    int ink = Integer.parseInt(v[1]);
                    grade(c, x, y + (tall - 22) / 2, 22, ink, v[2]);
                    paint.setTextAlign(Paint.Align.LEFT);
                    paint.setTextSize(16);
                    paint.setColor(ink == 4 ? INK[4] : 0xFFEEF3F6);
                    c.drawText(v[3], x + 32, y + tall / 2 - (paint.ascent() + paint.descent()) / 2, paint);
                    y += tall;
                }
                default -> { }
            }
        }
    }

    private static float f(String s) { return Float.parseFloat(s); }
}
