package io.github.xmilexgit.mephistopheles;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.ColorMatrix;
import android.graphics.ColorMatrixColorFilter;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.view.View;

/** 현황판. Engine.board가 준 줄을 그린다. 먹은 것은 밝고, 먹을 것은 어둡다. 꼭 먹을 것에는 주황 테두리를 두른다. */
final class Board extends View {
    private static final float ICON = 26, HEAD = 15, LINE = 17, PAD = 7, LABEL = 42, SMALLEST = 0.6f;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final Paint dim = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final RectF box = new RectF();
    private final float dp;
    private String[] rows = {};
    private Icons icons;
    /** 그릴 수 있는 자리 (화면 좌표)와 그 안에 맞춘 배율. */
    private final RectF room = new RectF();
    private float k = 1, tall;

    Board(Context c) {
        super(c);
        dp = getResources().getDisplayMetrics().density;
        paint.setTypeface(Typeface.DEFAULT_BOLD);
        ColorMatrix grey = new ColorMatrix();
        grey.setSaturation(0.55f);
        dim.setColorFilter(new ColorMatrixColorFilter(grey));
        dim.setAlpha(160);
    }

    /** 첫 줄은 화면 이름이라 안 그린다. 자리가 없으면 아무것도 안 그린다. */
    void show(String text, Icons icons, RectF at) {
        this.icons = icons;
        rows = text.isEmpty() || at == null ? new String[0] : text.split("\n");
        if (rows.length < 2) rows = new String[0];
        if (at != null) room.set(at);
        for (k = 1; ; k -= 0.05f) {
            tall = lay(null);
            if (tall <= room.height() || k <= SMALLEST) break;
        }
        invalidate();
    }

    @Override protected void onDraw(Canvas c) {
        if (rows.length == 0) return;
        int[] at = new int[2];
        getLocationOnScreen(at);
        c.translate(room.left - at[0], room.top - at[1]);
        paint.setColor(0xE6121923);
        box.set(0, 0, room.width(), Math.min(tall, room.height()));
        c.drawRoundRect(box, 9 * dp, 9 * dp, paint);
        c.clipRect(box);
        lay(c);
    }

    /** 줄들을 놓고 높이를 돌려준다. `c`가 없으면 재기만 한다. */
    private float lay(Canvas c) {
        float u = dp * k, pad = PAD * u, icon = ICON * u, right = room.width() - pad;
        float y = pad, x = pad;
        boolean flowing = false;
        for (int i = 1; i < rows.length; i++) {
            String[] v = rows[i].split("\t", -1);
            if (flowing && !v[0].equals("C")) { y += icon + 3 * u; x = pad; flowing = false; }
            switch (v[0]) {
                case "H" -> {
                    text(c, v[1], pad, y + HEAD * u / 2, 11 * u, right - pad, 0xFF9FB0C0);
                    y += HEAD * u + 1 * u;
                }
                case "I" -> {
                    text(c, v[1], pad, y + icon / 2, 12 * u, LABEL * u - 4 * u, 0xFFEEF3F6);
                    y = icons(c, v, 2, pad + LABEL * u, y, right, icon, u);
                }
                case "P" -> {
                    float wide = text(c, v[2], pad, y + icon / 2, 12 * u, (right - pad) * 0.6f, Marks.INK[Integer.parseInt(v[1])]);
                    y = icons(c, v, 3, pad + wide + 6 * u, y, right, icon, u);
                }
                case "C" -> {
                    float small = icon * 0.88f, number = v[1].isEmpty() ? 0 : 15 * u;
                    float wide = number + (v.length - 2) * small + 12 * u;
                    if (flowing && x + wide > right) { y += icon + 3 * u; x = pad; }
                    flowing = true;
                    float at = x;
                    if (number > 0) { text(c, v[1], at, y + icon / 2, 13 * u, number, Marks.INK[6]); at += number; }
                    for (int n = 3; n < v.length; n++) { picture(c, v[n], at, y, small - 2 * u, u); at += small; }
                    text(c, "→", at, y + icon / 2, 11 * u, 12 * u, 0xFF9FB0C0);
                    at += 12 * u;
                    // 결과는 늘 밝게. 지금 되면 초록 테두리.
                    picture(c, v[2].split(",")[0] + (number > 0 ? ",3" : ",4"), at, y, small - 2 * u, u);
                    x += wide + 10 * u;
                }
                case "T" -> {
                    text(c, v[2], pad, y + LINE * u / 2, 12 * u, right - pad, Marks.INK[Integer.parseInt(v[1])]);
                    y += LINE * u;
                }
                default -> { }
            }
        }
        if (flowing) y += icon + 3 * u;
        return y + pad - 3 * u;
    }

    private float icons(Canvas c, String[] v, int from, float left, float y, float right, float icon, float u) {
        float x = left;
        for (int n = from; n < v.length; n++) {
            if (x + icon > right + 2 * u && x > left) { x = left; y += icon; }
            picture(c, v[n], x, y, icon - 2 * u, u);
            x += icon;
        }
        return y + icon + 2 * u;
    }

    /** `번호,상태`: 0 먹을 것, 1 먹은 것, 2 꼭 먹을 것, 3 지금 만들 수 있는 것, 4 만들 것. */
    private void picture(Canvas c, String what, float x, float y, float d, float u) {
        if (c == null) return;
        String[] v = what.split(",");
        int state = Integer.parseInt(v[1]);
        box.set(x, y, x + d, y + d);
        paint.setColor(0xFF05070B);
        c.drawRoundRect(box, d * 0.2f, d * 0.2f, paint);
        Bitmap b = icons == null ? null : icons.get(Integer.parseInt(v[0]));
        paint.setColor(0xFFFFFFFF);
        if (b != null) c.drawBitmap(b, null, box, state == 0 || state == 2 ? dim : paint);
        int edge = state == 1 || state == 3 ? Marks.INK[6] : state == 2 ? Marks.INK[0] : 0;
        if (edge == 0) return;
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(1.4f * u);
        paint.setColor(edge);
        c.drawRoundRect(box, d * 0.2f, d * 0.2f, paint);
        paint.setStyle(Paint.Style.FILL);
    }

    /** 한 줄 적고 너비를 돌려준다. 길면 줄이고, 그래도 길면 끝을 자른다. */
    private float text(Canvas c, String s, float x, float middle, float size, float most, int color) {
        paint.setTextSize(size);
        float wide = paint.measureText(s);
        if (wide > most) paint.setTextSize(size * Math.max(0.75f, most / wide));
        if (paint.measureText(s) > most + 1) {
            int n = paint.breakText(s, true, most - paint.measureText("…"), null);
            s = s.substring(0, Math.max(0, n)) + "…";
        }
        if (c != null) {
            paint.setColor(color);
            c.drawText(s, x, middle - (paint.ascent() + paint.descent()) / 2, paint);
        }
        return paint.measureText(s);
    }
}
