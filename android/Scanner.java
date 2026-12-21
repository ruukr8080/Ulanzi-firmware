package org.neuzot.dial;

import android.app.*;
import android.hardware.Camera;
import android.view.*;
import android.widget.*;
import java.util.concurrent.*;
import com.google.zxing.ReaderException;

@SuppressWarnings("deprecation")
final class Scanner extends Dialog implements SurfaceHolder.Callback {
    private final Main owner;
    private final TextView status;
    private final ExecutorService decoder = Executors.newSingleThreadExecutor();
    private Camera camera;

    Scanner(Main activity) {
        super(activity);
        owner = activity;
        requestWindowFeature(Window.FEATURE_NO_TITLE);
        LinearLayout layout = new LinearLayout(activity);
        layout.setOrientation(LinearLayout.VERTICAL);
        status = new TextView(activity);
        status.setPadding(24,24,24,24);
        status.setText("PC의 Neuzot Dial QR 전체를 화면에 맞추세요.");
        layout.addView(status);
        SurfaceView preview = new SurfaceView(activity);
        preview.getHolder().addCallback(this);
        int side = (int)(activity.getResources().getDisplayMetrics().widthPixels * .78);
        layout.addView(preview, side, side);
        Button cancel = new Button(activity);
        cancel.setText("취소");
        cancel.setOnClickListener(v -> dismiss());
        layout.addView(cancel,-1,-2);
        setContentView(layout);
    }

    @Override public void surfaceCreated(SurfaceHolder holder) {
        try {
            Camera.CameraInfo info = new Camera.CameraInfo();
            int id=0;
            for (;id<Camera.getNumberOfCameras();id++) {
                Camera.getCameraInfo(id,info);
                if (info.facing==Camera.CameraInfo.CAMERA_FACING_BACK) break;
            }
            camera = Camera.open(id);
            Camera.Parameters params = camera.getParameters();
            Camera.Size best = null;
            for (Camera.Size size:params.getSupportedPreviewSizes()) {
                if (best==null || Math.abs(size.width-960)<Math.abs(best.width-960)) best=size;
            }
            params.setPreviewSize(best.width,best.height);
            params.setPreviewFormat(android.graphics.ImageFormat.NV21);
            if (params.getSupportedFocusModes().contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE))
                params.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE);
            camera.setParameters(params);
            int rotation = owner.getWindowManager().getDefaultDisplay().getRotation()*90;
            camera.setDisplayOrientation((info.orientation-rotation+360)%360);
            camera.setPreviewDisplay(holder);
            camera.startPreview();
            nextFrame();
        } catch (Exception error) {
            release();
            status.setText("후면 카메라를 열 수 없습니다. 카메라 권한을 확인하세요.");
        }
    }

    private void nextFrame() {
        if (camera==null || decoder.isShutdown()) return;
        camera.setOneShotPreviewCallback((bytes,source) -> {
            if (camera!=source || decoder.isShutdown()) return;
            Camera.Size size = source.getParameters().getPreviewSize();
            decoder.execute(() -> {
                try {
                    Pairing result = Pairing.decode(bytes,size.width,size.height);
                    owner.runOnUiThread(() -> {
                        if (camera!=source || !isShowing()) return;
                        dismiss();
                        owner.verifyPairing(result);
                    });
                } catch (Exception error) {
                    owner.runOnUiThread(() -> {
                        if (camera!=source || !isShowing()) return;
                        if (!(error instanceof ReaderException))
                            status.setText("Neuzot Dial 연결 QR을 비춰 주세요.");
                        nextFrame();
                    });
                }
            });
        });
    }

    private void release() {
        if (camera!=null) {
            camera.release();
            camera=null;
        }
    }

    @Override protected void onStop() {
        release();
        decoder.shutdownNow();
        super.onStop();
    }
    public void surfaceChanged(SurfaceHolder holder,int format,int w,int h) {}
    public void surfaceDestroyed(SurfaceHolder holder) { release(); }
}
