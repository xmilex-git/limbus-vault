package io.github.xmilexgit.mephistopheles;

import android.app.Activity;
import android.content.ComponentName;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Gravity;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

/** 권한을 켜는 화면 하나. */
public final class Setup extends Activity {
    private TextView state;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        int pad = (int) (24 * getResources().getDisplayMetrics().density);
        LinearLayout all = new LinearLayout(this);
        all.setOrientation(LinearLayout.VERTICAL);
        all.setGravity(Gravity.CENTER);
        all.setPadding(pad, pad, pad, pad);
        state = new TextView(this);
        state.setTextSize(18);
        state.setGravity(Gravity.CENTER);
        state.setPadding(0, 0, 0, pad);
        all.addView(state);
        button(all, "접근성 설정 열기", new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS));
        button(all, "앱 정보 열기 (제한된 설정 허용)",
            new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + getPackageName())));
        setContentView(all);
    }

    private void button(LinearLayout all, String text, Intent to) {
        Button b = new Button(this);
        b.setText(text);
        b.setOnClickListener(v -> startActivity(to));
        all.addView(b);
    }

    @Override protected void onResume() {
        super.onResume();
        String on = Settings.Secure.getString(getContentResolver(), Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES);
        boolean ready = on != null && on.contains(new ComponentName(this, Overlay.class).flattenToString());
        state.setText(ready
            ? "켜져 있습니다. 이제 림버스를 열면 됩니다."
            : "접근성 설정의 「설치된 앱」에서 메피스토펠레스를 켜 주세요.\n\n「제한된 설정」이라고 막히면 앱 정보에서 오른쪽 위 점 세 개를 눌러 「제한된 설정 허용」을 먼저 누릅니다.");
    }
}
