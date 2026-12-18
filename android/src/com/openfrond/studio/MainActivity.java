package com.openfrond.studio;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.MediaStore;
import android.util.Base64;
import android.view.Window;
import android.webkit.JavascriptInterface;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Toast;

import java.io.File;
import java.io.FileOutputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.ServerSocket;
import java.net.URL;

public class MainActivity extends Activity {
    private WebView webView;
    private Process serverProcess;
    private int serverPort = 7878;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        requestWindowFeature(Window.FEATURE_NO_TITLE);

        webView = new WebView(this);
        setContentView(webView);

        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        settings.setUseWideViewPort(true);
        settings.setLoadWithOverviewMode(true);

        webView.setWebViewClient(new WebViewClient());
        webView.setWebChromeClient(new WebChromeClient());
        webView.addJavascriptInterface(new AndroidExportBridge(), "AndroidExport");

        String splash = "<html><body style='margin:0;height:100vh;display:flex;flex-direction:column;"
                + "align-items:center;justify-content:center;background:#0b1120;color:#f1f5f9;"
                + "font-family:sans-serif;'>"
                + "<div style='width:52px;height:52px;border-radius:14px;background:#4f46e5;"
                + "display:flex;align-items:center;justify-content:center;font-weight:800;"
                + "font-size:22px;margin-bottom:14px;'>OF</div>"
                + "<div style='font-size:17px;font-weight:700;'>OpenFrond Studio</div>"
                + "<div style='font-size:12px;color:#94a3b8;margin-top:6px;'>Starting local Rust engine...</div>"
                + "</body></html>";
        webView.loadDataWithBaseURL(null, splash, "text/html", "utf-8", null);

        startLocalServerAndLoad();
    }

    private void startLocalServerAndLoad() {
        new Thread(() -> {
            try {
                serverPort = findFreePort();
                File projectDir = new File(getFilesDir(), "projects");
                if (!projectDir.exists()) {
                    projectDir.mkdirs();
                }

                File nativeBin = new File(getApplicationInfo().nativeLibraryDir, "libopenfrond_bin.so");
                ProcessBuilder pb = new ProcessBuilder(
                        nativeBin.getAbsolutePath(),
                        "--web",
                        "--bind", "127.0.0.1:" + serverPort,
                        "--project", projectDir.getAbsolutePath()
                );
                pb.directory(projectDir);
                pb.redirectErrorStream(true);
                serverProcess = pb.start();

                String baseUrl = "http://127.0.0.1:" + serverPort;
                boolean ready = waitForServer(baseUrl + "/manifest.json", 80);

                runOnUiThread(() -> {
                    if (ready) {
                        webView.loadUrl(baseUrl + "/");
                    } else {
                        webView.loadDataWithBaseURL(
                                null,
                                "<html><body style='font-family:sans-serif;padding:24px;'>"
                                        + "<h3>Could not start OpenFrond engine</h3>"
                                        + "<p>Binary: " + nativeBin.getAbsolutePath() + "</p>"
                                        + "</body></html>",
                                "text/html",
                                "utf-8",
                                null
                        );
                    }
                });
            } catch (Exception e) {
                final String msg = e.getMessage();
                runOnUiThread(() -> Toast.makeText(
                        MainActivity.this,
                        "Engine error: " + msg,
                        Toast.LENGTH_LONG
                ).show());
            }
        }).start();
    }

    private int findFreePort() {
        try (ServerSocket socket = new ServerSocket(0)) {
            socket.setReuseAddress(true);
            return socket.getLocalPort();
        } catch (Exception e) {
            return 7878;
        }
    }

    private boolean waitForServer(String healthUrl, int maxAttempts) {
        for (int i = 0; i < maxAttempts; i++) {
            try {
                HttpURLConnection conn = (HttpURLConnection) new URL(healthUrl).openConnection();
                conn.setConnectTimeout(150);
                conn.setReadTimeout(150);
                int code = conn.getResponseCode();
                conn.disconnect();
                if (code == 200) {
                    return true;
                }
            } catch (Exception ignored) {
            }
            try {
                Thread.sleep(50);
            } catch (InterruptedException ignored) {
                break;
            }
        }
        return false;
    }

    @Override
    public void onBackPressed() {
        if (webView != null && webView.canGoBack()) {
            webView.goBack();
        } else {
            super.onBackPressed();
        }
    }

    @Override
    protected void onDestroy() {
        if (serverProcess != null) {
            serverProcess.destroy();
            serverProcess = null;
        }
        super.onDestroy();
    }

    public class AndroidExportBridge {
        @JavascriptInterface
        public void saveBase64(String filename, String mimeType, String base64Data) {
            try {
                byte[] bytes = Base64.decode(base64Data, Base64.DEFAULT);
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    ContentResolver resolver = getContentResolver();
                    ContentValues values = new ContentValues();
                    values.put(MediaStore.Downloads.DISPLAY_NAME, filename);
                    values.put(MediaStore.Downloads.MIME_TYPE, mimeType);
                    values.put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS);
                    Uri uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values);
                    if (uri != null) {
                        try (OutputStream os = resolver.openOutputStream(uri)) {
                            if (os != null) {
                                os.write(bytes);
                            }
                        }
                    }
                } else {
                    File dir = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS);
                    if (!dir.exists()) {
                        dir.mkdirs();
                    }
                    File outFile = new File(dir, filename);
                    try (FileOutputStream fos = new FileOutputStream(outFile)) {
                        fos.write(bytes);
                    }
                }
                runOnUiThread(() -> Toast.makeText(
                        MainActivity.this,
                        "Saved to Downloads/" + filename,
                        Toast.LENGTH_SHORT
                ).show());
            } catch (Exception e) {
                final String msg = e.getMessage();
                runOnUiThread(() -> Toast.makeText(
                        MainActivity.this,
                        "Export failed: " + msg,
                        Toast.LENGTH_LONG
                ).show());
            }
        }
    }
}
