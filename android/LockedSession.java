package org.neuzot.dial;

import android.os.*;
import android.view.InputDevice;
import java.util.concurrent.*;

final class LockedSession {
    final Wire client;
    final InputDevice device;
    final KeyRouter router;
    private final Handler main=new Handler(Looper.getMainLooper());
    private final ThreadPoolExecutor queue=new ThreadPoolExecutor(1,1,0,TimeUnit.SECONDS,
        new ArrayBlockingQueue<Runnable>(12));
    private final PowerManager.WakeLock wake;
    private volatile boolean closed;
    private int received, success, dry, failed, skipped, pending;

    LockedSession(Wire client, InputDevice device, Mapping map, PowerManager power) {
        this.client=client;
        this.device=device;
        // This temporary demo session starts only after an authenticated probe.
        ControlPolicy policy=new ControlPolicy();
        policy.configure("demo",ControlPolicy.Mode.PC_ONLY,ControlPolicy.Policy.AUTO);
        policy.visit(1);
        policy.enable(true);
        policy.availability(true);
        router=new KeyRouter(map,policy,()->{});
        router.resolve(device.getId());
        wake=power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK,"NeuzotDial:send");
        wake.setReferenceCounted(false);
    }

    void send(int action) {
        received++;
        long start=SystemClock.elapsedRealtime();
        pending++;
        wake.acquire(6500);
        try {
            queue.execute(()->{
                if (closed) return;
                if (SystemClock.elapsedRealtime()-start>900) {
                    main.post(()->complete(-1));
                    return;
                }
                try {
                    int result=client.send(action);
                    main.post(()->complete(result));
                } catch (Exception error) {
                    main.post(()->complete(0));
                }
            });
        } catch (RejectedExecutionException busy) { complete(-1); }
    }

    private void complete(int result) {
        if (closed) return;
        if (result==1) success++;
        else if (result==2) dry++;
        else if (result==-1) skipped++;
        else failed++;
        if (--pending==0 && wake.isHeld()) wake.release();
        RotationService.showCounts(this);
    }

    String summary() {
        return "서비스 감지 "+received+"건 · 성공 "+success+"건 · 실패 "+failed+"건"
            +(dry>0 ? " · 모의 "+dry+"건" : "")+(skipped>0 ? " · 생략 "+skipped+"건" : "")
            +(pending>0 ? " · 전송 중 "+pending+"건" : "");
    }

    void close() {
        closed=true;
        queue.shutdownNow();
        if (wake.isHeld()) wake.release();
    }
}
