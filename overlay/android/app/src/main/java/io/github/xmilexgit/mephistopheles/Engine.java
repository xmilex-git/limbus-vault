package io.github.xmilexgit.mephistopheles;

import android.graphics.Bitmap;
import android.graphics.Rect;
import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.vision.common.InputImage;
import com.google.mlkit.vision.text.Text;
import com.google.mlkit.vision.text.TextRecognition;
import com.google.mlkit.vision.text.TextRecognizer;
import com.google.mlkit.vision.text.korean.KoreanTextRecognizerOptions;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.TimeUnit;

/** 화면을 읽고 등급을 정하는 쪽(overlay/phone). 읽는 스레드에서만 부른다. */
final class Engine {
    static { System.loadLibrary("phone"); }

    private Engine() {}

    /** head, data.db, icons.bin, cards.bin, titles.bin, 저장해 둔 진행. 못 쓰는 데이터면 0. */
    static native long open(byte[][] parts);
    static native void close(long h);
    static native long look(long h, ByteBuffer rgba, int stride, int x, int width, int height, long now);
    static native void rest(long h);
    static native void act(long h, int what, int n);
    static native byte[] marks(long h, int width, int height);
    static native byte[] board(long h);
    static native byte[] saved(long h);
    static native byte[] gifts(long h);
    static native byte[] heard(long h);

    static String text(byte[] b) { return new String(b, StandardCharsets.UTF_8); }

    private static TextRecognizer reader;
    /** ML Kit은 가로세로 32픽셀보다 작은 그림을 안 받는다. */
    private static final int LEAST = 32;

    /** C에서 부른다. 줄마다 x, y, 너비, 높이, 글. */
    static byte[] read(ByteBuffer rgba, int width, int height) throws Exception {
        if (reader == null) reader = TextRecognition.getClient(new KoreanTextRecognizerOptions.Builder().build());
        Bitmap picture = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
        picture.copyPixelsFromBuffer(rgba);
        if (width < LEAST || height < LEAST) {
            Bitmap wide = Bitmap.createBitmap(Math.max(width, LEAST), Math.max(height, LEAST), Bitmap.Config.ARGB_8888);
            new android.graphics.Canvas(wide).drawBitmap(picture, 0, 0, null);
            picture = wide;
        }
        Text found = Tasks.await(reader.process(InputImage.fromBitmap(picture, 0)), 5, TimeUnit.SECONDS);
        StringBuilder out = new StringBuilder();
        for (Text.TextBlock block : found.getTextBlocks()) {
            for (Text.Line line : block.getLines()) {
                Rect r = line.getBoundingBox();
                if (r == null) continue;
                out.append(r.left).append('\t').append(r.top).append('\t').append(r.width()).append('\t')
                    .append(r.height()).append('\t').append(line.getText().replace('\t', ' ').replace('\n', ' ')).append('\n');
            }
        }
        return out.toString().getBytes(StandardCharsets.UTF_8);
    }
}
