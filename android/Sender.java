package org.neuzot.dial;

import java.util.ArrayDeque;
import java.util.concurrent.Executor;
import java.util.function.LongSupplier;

// Only one job leaves the main thread. Decide whether to drain the queue
// after applying its result, so a lost reply cannot race the next send.
final class Sender {
    interface Transport {
        int send(int action) throws Exception;
        void cancel();
    }
    interface Listener {
        void busy(boolean active);
        void uncertain();
        void complete(long epoch,int action,int result);
    }
    static final int UNKNOWN=-1, SKIPPED=-2;
    private final Executor io,main;
    private final LongSupplier clock;
    private final Listener listener;
    private final ArrayDeque<Job> waiting=new ArrayDeque<>();
    private volatile Job active;
    private Transport transport;
    private long epoch;

    Sender(Executor io,Executor main,LongSupplier clock,Listener listener) {
        this.io=io;
        this.main=main;
        this.clock=clock;
        this.listener=listener;
    }

    void bind(long epoch,Transport transport) {
        cancel();
        this.epoch=epoch;
        this.transport=transport;
    }

    void submit(long epoch,int action) {
        if (epoch!=this.epoch || transport==null) return;
        if (waiting.size()>=12) {
            listener.complete(epoch,action,SKIPPED);
            return;
        }
        waiting.add(new Job(epoch,action,transport));
        drain();
    }

    private void drain() {
        if (active!=null) return;
        active=waiting.poll();
        listener.busy(active!=null);
        if (active!=null) io.execute(active);
    }

    void cancel() {
        waiting.clear();
        Job old=active;
        if (old!=null) {
            // Serialize cancellation with entry into transport, never with the socket I/O.
            synchronized (old) {
                active=null;
                if (old.inFlight) listener.uncertain();
            }
            listener.busy(false);
        }
        if (transport!=null) transport.cancel();
        transport=null;
    }

    private final class Job implements Runnable {
        final long generation,start=clock.getAsLong();
        final int action;
        final Transport client;
        boolean inFlight;
        Job(long epoch,int action,Transport client) {
            generation=epoch;
            this.action=action;
            this.client=client;
        }
        public void run() {
            boolean expired;
            synchronized (this) {
                if (active!=this) return;
                expired=clock.getAsLong()-start>900;
                inFlight=!expired && action!=0;
            }
            int result;
            try {
                result=expired ? SKIPPED : client.send(action);
                if (result>2) result=UNKNOWN;
            } catch (Exception error) {result=UNKNOWN;}
            int reply=result;
            main.execute(()->{
                if (active!=this) return;
                inFlight=false;
                listener.complete(generation,action,reply);
                if (active!=this) return;
                active=null;
                drain();
            });
        }
    }
}
