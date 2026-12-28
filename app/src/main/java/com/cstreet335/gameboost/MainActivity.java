package com.cstreet335.gameboost;

import android.app.Activity;
import android.os.Bundle;
import android.os.Process;
import android.text.InputType;
import android.util.Log;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.regex.Pattern;

public final class MainActivity extends Activity {
    private static final String LOG_TAG = "GameBoost";
    private static final Pattern PACKAGE_NAME =
            Pattern.compile("[A-Za-z][A-Za-z0-9_]*(\\.[A-Za-z][A-Za-z0-9_]*)*");
    private static final Pattern CPU_LIST = Pattern.compile("\\d+(,\\d+)*");

    private EditText packageInput;
    private EditText cpuInput;
    private EditText niceInput;
    private TextView status;
    private TextView logOutput;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        int padding = dp(20);
        content.setPadding(padding, padding, padding, padding);

        addLabel(content, "Rust Game Performance Controls");
        addLabel(content, "Root is required. Changes apply to running threads of the selected package.");

        packageInput = addInput(content, "Game package name (for example com.example.game)",
                InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        cpuInput = addInput(content, "Allowed CPU indices, comma-separated (for example 4,5)",
                InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        niceInput = addInput(content, "Nice value (-20 to 19; default 0)",
                InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_SIGNED);
        niceInput.setText("0");

        Button apply = new Button(this);
        apply.setText("Apply to running game");
        content.addView(apply, matchWrap());
        apply.setOnClickListener(view -> applySettings());

        status = new TextView(this);
        status.setText("This changes CPU affinity and normal scheduler nice values only. It does not disable thermal or hardware safeguards.");
        content.addView(status, matchWrap());

        addLabel(content, "Log");
        logOutput = new TextView(this);
        logOutput.setText("Menunggu penerapan pengaturan.");
        logOutput.setTextIsSelectable(true);
        content.addView(logOutput, matchWrap());

        ScrollView scroll = new ScrollView(this);
        scroll.addView(content);
        setContentView(scroll);
    }

    private void applySettings() {
        String packageName = packageInput.getText().toString().trim();
        String cpuList = cpuInput.getText().toString().trim();
        String niceText = niceInput.getText().toString().trim();
        if (!PACKAGE_NAME.matcher(packageName).matches()) {
            status.setText("Enter a valid Android package name.");
            appendLog("VALIDATION", "Enter a valid Android package name.");
            return;
        }
        if (!CPU_LIST.matcher(cpuList).matches()) {
            status.setText("Enter CPU indices as a comma-separated list, such as 4,5.");
            appendLog("VALIDATION", "Enter CPU indices as a comma-separated list.");
            return;
        }

        final int nice;
        try {
            nice = Integer.parseInt(niceText);
        } catch (NumberFormatException error) {
            status.setText("Nice value must be an integer from -20 to 19.");
            appendLog("VALIDATION", "Nice value must be an integer from -20 to 19.");
            return;
        }
        if (nice < -20 || nice > 19) {
            status.setText("Nice value must be from -20 to 19.");
            appendLog("VALIDATION", "Nice value must be from -20 to 19.");
            return;
        }

        status.setText("Requesting root and applying thread settings...");
        appendLog("APPLY",
                "Package=" + packageName + ", CPU=" + cpuList + ", nice=" + nice);
        Log.i(LOG_TAG, "Applying package=" + packageName
                + " cpu=" + cpuList + " nice=" + nice);
        new Thread(() -> runHelper(packageName, cpuList, nice), "game-boost-apply").start();
    }

    private void runHelper(String packageName, String cpuList, int nice) {
        try {
            File helper = new File(getCacheDir(), "game_boost_ctl");
            try (InputStream input = getAssets().open("arm64-v8a/game_boost_ctl");
                 FileOutputStream output = new FileOutputStream(helper)) {
                byte[] buffer = new byte[8192];
                int count;
                while ((count = input.read(buffer)) != -1) {
                    output.write(buffer, 0, count);
                }
            }

            String destination = "/data/local/tmp/game_boost_ctl_" + Process.myUid();
            String command = "cp " + quote(helper.getAbsolutePath())
                    + " " + quote(destination)
                    + " && chmod 755 " + quote(destination)
                    + " && exec " + quote(destination)
                    + " " + quote(packageName)
                    + " " + cpuList
                    + " " + nice;
            java.lang.Process process = new ProcessBuilder("su", "-c", command)
                    .redirectErrorStream(true)
                    .start();
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            try (InputStream stream = process.getInputStream()) {
                byte[] buffer = new byte[4096];
                int count;
                while ((count = stream.read(buffer)) != -1) {
                    output.write(buffer, 0, count);
                }
            }
            int exitCode = process.waitFor();
            String result = output.toString(StandardCharsets.UTF_8.name()).trim();
            String message = result.isEmpty()
                    ? (exitCode == 0 ? "Settings applied." : "Root helper failed (exit " + exitCode + ").")
                    : result;
            runOnUiThread(() -> {
                status.setText(message);
                appendLog(exitCode == 0 ? "SUCCESS" : "FAILED",
                        "exit=" + exitCode + " " + message);
            });
            if (exitCode == 0) {
                Log.i(LOG_TAG, "Success: " + message);
            } else {
                Log.e(LOG_TAG, "Failed (exit " + exitCode + "): " + message);
            }
        } catch (Exception error) {
            String message = "Could not run the root helper: " + error.getMessage();
            Log.e(LOG_TAG, message, error);
            runOnUiThread(() -> {
                status.setText(message);
                appendLog("ERROR", message);
            });
        }
    }

    private void appendLog(String level, String message) {
        String timestamp = new SimpleDateFormat("HH:mm:ss", Locale.US).format(new Date());
        String entry = timestamp + " [" + level + "] " + message;
        String current = logOutput.getText().toString();
        logOutput.setText(entry + "\n" + current);
    }

    private String quote(String value) {
        return "'" + value.replace("'", "'\\''") + "'";
    }

    private EditText addInput(LinearLayout parent, String hint, int inputType) {
        EditText input = new EditText(this);
        input.setHint(hint);
        input.setSingleLine(true);
        input.setInputType(inputType);
        parent.addView(input, matchWrap());
        return input;
    }

    private void addLabel(LinearLayout parent, String text) {
        TextView label = new TextView(this);
        label.setText(text);
        label.setTextSize(16);
        parent.addView(label, matchWrap());
    }

    private LinearLayout.LayoutParams matchWrap() {
        return new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }
}
