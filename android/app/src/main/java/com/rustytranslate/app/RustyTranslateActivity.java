package com.rustytranslate.app;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.view.Gravity;
import android.view.Window;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.LinearLayout;
import androidx.appcompat.app.AlertDialog;
import androidx.core.view.WindowCompat;
import java.util.concurrent.atomic.AtomicReference;
import java.util.concurrent.atomic.AtomicBoolean;
import com.google.androidgamesdk.GameActivity;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;

/** Native activity bridge: only user-selected content enters private app storage. */
public class RustyTranslateActivity extends GameActivity {
    private static final int PICK_IMAGE = 4827;
    private static final long MAX_IMAGE_BYTES = 32L * 1024L * 1024L;

    // Native EditText captures Android IME composition, committed Unicode, and
    // autocorrect. winit 0.30's GameActivity backend does not forward these
    // text events to egui, although it can show the keyboard.
    private final AtomicReference<String> editorResult = new AtomicReference<>();
    private AlertDialog editorDialog;

    @Override
    public void onCreate(Bundle state) {
        super.onCreate(state);
        WindowCompat.setDecorFitsSystemWindows(getWindow(), true);
        getWindow().clearFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
    }

    /** Called on the Java main thread; never writes typed text to disk. */
    public void editTranslationText(String initial, String title, String action) {
        if (editorDialog != null && editorDialog.isShowing()) return;
        editorResult.set(null);
        EditText edit = new EditText(this);
        edit.setHint("Escribe o pega el texto que quieres traducir");
        edit.setText(initial);
        edit.setTextSize(18f);
        edit.setGravity(Gravity.TOP | Gravity.START);
        edit.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE
                | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        edit.setSingleLine(false);
        edit.setSelection(edit.length());
        boolean landscape = getResources().getConfiguration().orientation ==
                android.content.res.Configuration.ORIENTATION_LANDSCAPE;
        edit.setMinLines(landscape ? 1 : 3);
        edit.setMaxLines(landscape ? 3 : 6);
        edit.setHorizontallyScrolling(false);
        edit.setImeOptions(android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI);

        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        int padding = Math.round(16 * getResources().getDisplayMetrics().density);
        content.setPadding(padding, padding, padding, 0);
        content.addView(edit, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));

        // Publish exactly one result, even if the native event loop reads the
        // mailbox before Dialog.onDismiss is delivered.
        AtomicBoolean settled = new AtomicBoolean(false);
        editorDialog = new AlertDialog.Builder(this)
                .setTitle(title)
                .setView(content)
                .setNegativeButton("Cancelar", (dialog, which) -> {
                    if (settled.compareAndSet(false, true)) editorResult.set("CANCEL");
                })
                .setPositiveButton(action, (dialog, which) -> {
                    if (settled.compareAndSet(false, true))
                        editorResult.set("OK:" + edit.getText().toString());
                })
                .create();
        editorDialog.setOnCancelListener(dialog -> {
            if (settled.compareAndSet(false, true)) editorResult.set("CANCEL");
        });
        editorDialog.setOnDismissListener(dialog -> {
            if (settled.compareAndSet(false, true)) editorResult.set("CANCEL");
            editorDialog = null;
        });
        editorDialog.show();
        Window window = editorDialog.getWindow();
        if (window != null) {
            window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE
                    | WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
        }
        edit.requestFocus();
        edit.post(() -> {
            if (editorDialog != null && editorDialog.isShowing()) {
                InputMethodManager keyboard =
                        (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (keyboard != null) keyboard.showSoftInput(edit, InputMethodManager.SHOW_IMPLICIT);
            }
        });
    }

    /** Thread-safe mailbox: null means pending; OK includes all committed Unicode. */
    public String takeTranslationText() {
        return editorResult.getAndSet(null);
    }

    public String readClipboardText() {
        ClipboardManager manager = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (manager == null || !manager.hasPrimaryClip()) return "";
        ClipData data = manager.getPrimaryClip();
        if (data == null || data.getItemCount() == 0) return "";
        CharSequence value = data.getItemAt(0).getText();
        return value == null ? "" : value.toString();
    }

    public void copyClipboardText(String value) {
        ClipboardManager manager = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (manager != null) manager.setPrimaryClip(ClipData.newPlainText("RustyTranslate", value));
    }

    public void openImagePicker() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.setType("image/*");
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        startActivityForResult(intent, PICK_IMAGE);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != PICK_IMAGE) return;
        if (resultCode != Activity.RESULT_OK || data == null || data.getData() == null) {
            writeStatus("cancel");
            return;
        }
        Uri uri = data.getData();
        new Thread(() -> {
            File part = new File(getFilesDir(), "rustytranslate-image.part");
            File image = new File(getFilesDir(), "rustytranslate-image.input");
            boolean tooLarge = false;
            try (InputStream input = getContentResolver().openInputStream(uri);
                 FileOutputStream output = new FileOutputStream(part)) {
                if (input == null) throw new IllegalStateException("Image unavailable");
                byte[] buffer = new byte[65536];
                long total = 0;
                int count;
                while ((count = input.read(buffer)) != -1) {
                    total += count;
                    if (total > MAX_IMAGE_BYTES) {
                        tooLarge = true;
                        throw new IllegalStateException("Image larger than 32 MB");
                    }
                    output.write(buffer, 0, count);
                }
                output.getFD().sync();
                Files.move(part.toPath(), image.toPath(), StandardCopyOption.REPLACE_EXISTING);
                writeStatus("ok");
            } catch (Exception ex) {
                part.delete();
                image.delete();
                writeStatus(tooLarge ? "too-large" : "error");
            }
        }).start();
    }

    // Private status marker written atomically after image copy completes.
    private void writeStatus(String status) {
        File part = new File(getFilesDir(), "rustytranslate-picker-status.part");
        File done = new File(getFilesDir(), "rustytranslate-picker-status");
        try {
            Files.write(part.toPath(), status.getBytes(StandardCharsets.UTF_8));
            Files.move(part.toPath(), done.toPath(), StandardCopyOption.REPLACE_EXISTING);
        } catch (Exception ex) {
            part.delete();
            android.util.Log.e("RustyTranslate", "Image picker status failed", ex);
        }
    }
}
