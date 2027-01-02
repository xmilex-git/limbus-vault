package io.github.xmilexgit.mephistopheles;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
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
    /** 설정 화면으로 보냈는지. 켜지면 서비스가 이것을 보고 이 화면으로 돌아온다. */
    static boolean sent;

    private TextView state;
    private AlertDialog asking;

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
        button(all, "접근성 설정 열기", this::openAccessibility);
        button(all, "앱 정보 열기 (제한된 설정 허용)", this::openInfo);
        setContentView(all);
    }

    private void button(LinearLayout all, String text, Runnable run) {
        Button b = new Button(this);
        b.setText(text);
        b.setOnClickListener(v -> run.run());
        all.addView(b);
    }

    /** 우리 앱을 켜는 곳에 가장 가까운 설정 화면을 연다. 앱이 스스로 켜거나 허용 창을 띄울 수는 없다. */
    private void openAccessibility() {
        sent = true;
        String me = new ComponentName(this, Overlay.class).flattenToString();
        // 삼성은 「설치된 앱」이 한 단계 안쪽에 있다.
        for (String action : new String[] {"com.samsung.accessibility.installed_service", Settings.ACTION_ACCESSIBILITY_SETTINGS}) {
            // 목록에서 우리 앱 줄을 짚어 준다. 모르는 폰은 그냥 무시한다.
            Bundle row = new Bundle();
            row.putString(":settings:fragment_args_key", me);
            Intent to = new Intent(action).putExtra(":settings:fragment_args_key", me)
                .putExtra(":settings:show_fragment_args", row);
            try {
                startActivity(to);
                return;
            } catch (ActivityNotFoundException | SecurityException e) { /* 다음 것 */ }
        }
    }

    private void openInfo() {
        startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + getPackageName())));
    }

    private void ask() {
        AlertDialog.Builder b = new AlertDialog.Builder(this).setNegativeButton("나중에", null);
        if (!sent) {
            b.setTitle("접근성 권한이 필요합니다")
                .setMessage(getString(R.string.about) + "\n\n다음 화면에서 「메피스토펠레스」를 누르고 켜 주세요. 켜면 이 앱으로 돌아옵니다.")
                .setPositiveButton("켜러 가기", (d, w) -> openAccessibility());
        } else {
            b.setTitle("아직 꺼져 있습니다")
                .setMessage("「제한된 설정」이라고 막혔다면 앱 정보에서 오른쪽 위 점 세 개 → 「제한된 설정 허용」을 누르고, 돌아와서 다시 켜 주세요.")
                .setPositiveButton("다시 켜러 가기", (d, w) -> openAccessibility())
                .setNeutralButton("앱 정보 열기", (d, w) -> openInfo());
        }
        asking = b.show();
    }

    @Override protected void onPause() {
        super.onPause();
        if (asking != null) asking.dismiss();
        asking = null;
    }

    @Override protected void onResume() {
        super.onResume();
        String on = Settings.Secure.getString(getContentResolver(), Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES);
        boolean ready = on != null && on.contains(new ComponentName(this, Overlay.class).flattenToString());
        state.setText(ready
            ? "켜져 있습니다. 이제 림버스를 열면 됩니다."
            : "접근성 설정의 「설치된 앱」에서 메피스토펠레스를 켜 주세요.\n\n「제한된 설정」이라고 막히면 앱 정보에서 오른쪽 위 점 세 개를 눌러 「제한된 설정 허용」을 먼저 누릅니다.");
        if (ready) sent = false; else ask();
    }
}
