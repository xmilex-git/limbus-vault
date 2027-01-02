package io.github.xmilexgit.mephistopheles;

import android.content.Context;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;

/** 공략 데이터. PC판과 같은 것을 받고, 못 받으면 앱에 든 것을 쓴다. */
final class Supply {
    private static final String HOME = "https://raw.githubusercontent.com/xmilex-git/limbus-vault/main/overlay/pack/";
    private static final String KEPT = "pack", PROGRESS = "progress";

    private final Context context;

    /** 지금 연 데이터의 그림들. */
    volatile Icons icons;

    Supply(Context context) { this.context = context; }

    private byte[] asset(String name) throws IOException {
        try (InputStream in = context.getAssets().open(name)) { return in.readAllBytes(); }
    }

    private File file(String name) { return new File(context.getFilesDir(), name); }

    private byte[] kept(String name) throws IOException { return Files.readAllBytes(file(KEPT + "." + name).toPath()); }

    /** 받아 둔 것이 멀쩡하면 그것을 연다. */
    long open() throws IOException {
        byte[] saved = file(PROGRESS).exists() ? Files.readAllBytes(file(PROGRESS).toPath()) : new byte[0];
        byte[] cards = asset("cards.bin"), titles = asset("titles.bin");
        if (fresher()) {
            try {
                byte[] pictures = kept("icons.bin");
                long h = Engine.open(new byte[][] {kept("head"), kept("data.db"), pictures, cards, titles, saved});
                if (h != 0) { icons = new Icons(pictures); return h; }
            } catch (IOException e) { /* 앱에 든 것을 쓴다 */ }
        }
        byte[] pictures = asset("icons.bin");
        icons = new Icons(pictures);
        return Engine.open(new byte[][] {asset("head"), asset("data.db"), pictures, cards, titles, saved});
    }

    /** 앱을 새로 깔았으면 앱에 든 것이 더 새것일 수 있다. */
    private boolean fresher() {
        try {
            long installed = context.getPackageManager().getPackageInfo(context.getPackageName(), 0).lastUpdateTime;
            return file(KEPT + ".head").lastModified() > installed;
        } catch (Exception e) { return false; }
    }

    void save(byte[] progress) {
        try { replace(PROGRESS, progress); } catch (IOException e) { /* 다음에 다시 적는다 */ }
    }

    private void replace(String name, byte[] bytes) throws IOException {
        File next = file(name + ".new");
        Files.write(next.toPath(), bytes);
        Files.move(next.toPath(), file(name).toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
    }

    /** 새 데이터를 받았으면 참. 망가진 것인지는 열 때 가린다. */
    boolean fetch() {
        try {
            byte[] head = get("head", 4096);
            byte[] now = fresher() ? kept("head") : asset("head");
            if (java.util.Arrays.equals(head, now)) return false;
            String[] next = cells(head), old = cells(now);
            if (next.length < 5 || !next[1].equals(old[1])) return false;
            byte[] data = get("data.db", 32 << 20);
            byte[] icons = next[3].equals(old[3]) ? (fresher() ? kept("icons.bin") : asset("icons.bin")) : get("icons.bin", 64 << 20);
            replace(KEPT + ".data.db", data);
            replace(KEPT + ".icons.bin", icons);
            replace(KEPT + ".head", head);
            return true;
        } catch (IOException | RuntimeException e) { return false; }
    }

    private static String[] cells(byte[] head) { return new String(head, StandardCharsets.UTF_8).trim().split("\t"); }

    private static byte[] get(String name, int most) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(HOME + name).openConnection();
        c.setConnectTimeout(10_000);
        c.setReadTimeout(20_000);
        try {
            if (c.getResponseCode() != 200) throw new IOException(name);
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] part = new byte[65536];
            try (InputStream in = c.getInputStream()) {
                for (int n; (n = in.read(part)) > 0; ) {
                    out.write(part, 0, n);
                    if (out.size() > most) throw new IOException(name);
                }
            }
            return out.toByteArray();
        } finally { c.disconnect(); }
    }
}
