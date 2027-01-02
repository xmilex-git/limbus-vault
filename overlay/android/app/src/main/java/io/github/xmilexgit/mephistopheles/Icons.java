package io.github.xmilexgit.mephistopheles;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.HashMap;
import java.util.Map;

/** 기프트 그림. 파일의 모양은 overlay/vision/icon.blood에 있다. 화면 스레드에서만 쓴다. */
final class Icons {
    private static final int FEATURE = 16 * 16 * 4;

    private final byte[] file;
    private final ByteBuffer in;
    private final int count, table, images;
    private final Map<Integer, Bitmap> made = new HashMap<>();

    Icons(byte[] file) {
        this.file = file;
        in = ByteBuffer.wrap(file).order(ByteOrder.LITTLE_ENDIAN);
        count = in.getInt(4);
        table = 8 + count * FEATURE;
        images = table + (count + 1) * 4;
    }

    /** 없으면 null. */
    Bitmap get(int id) {
        if (id < 0 || id >= count) return null;
        return made.computeIfAbsent(id, n -> {
            int from = in.getInt(table + n * 4), to = in.getInt(table + n * 4 + 4);
            return BitmapFactory.decodeByteArray(file, images + from, to - from);
        });
    }
}
