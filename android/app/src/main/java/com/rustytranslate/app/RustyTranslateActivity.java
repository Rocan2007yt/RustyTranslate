package com.rustytranslate.app;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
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
            try (InputStream input = getContentResolver().openInputStream(uri);
                 FileOutputStream output = new FileOutputStream(part)) {
                if (input == null) throw new IllegalStateException("Image unavailable");
                byte[] buffer = new byte[65536];
                long total = 0;
                int count;
                while ((count = input.read(buffer)) != -1) {
                    total += count;
                    if (total > MAX_IMAGE_BYTES) throw new IllegalStateException("Image larger than 32 MB");
                    output.write(buffer, 0, count);
                }
                output.getFD().sync();
                Files.move(part.toPath(), image.toPath(), StandardCopyOption.REPLACE_EXISTING);
                writeStatus("ok");
            } catch (Exception ex) {
                part.delete();
                image.delete();
                writeStatus("error");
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
