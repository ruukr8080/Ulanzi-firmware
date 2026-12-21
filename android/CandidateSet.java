package org.neuzot.dial;

import java.net.*;
import java.nio.ByteBuffer;
import java.util.ArrayDeque;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.HashSet;
import java.util.Set;

final class CandidateSet {
    // One NSD resolution at a time. A null result skips only the failed service.
    static final class Resolutions<T> {
        private final ArrayDeque<T> queue=new ArrayDeque<>();
        private final BiConsumer<T,Consumer<T>> resolve;
        private final Consumer<T> found;
        private final Runnable drained;
        private Consumer<T> active;
        private boolean stopped;
        private int requests;

        Resolutions(BiConsumer<T,Consumer<T>> resolve,Consumer<T> found,Runnable drained) {
            this.resolve=resolve;
            this.found=found;
            this.drained=drained;
        }

        boolean add(T service) {
            if (stopped || requests>=16) return false;
            requests++;
            queue.add(service);
            if (active==null) next();
            return true;
        }

        private void next() {
            if (queue.isEmpty()) {drained.run(); return;}
            active=new Consumer<T>() {
                public void accept(T result) {
                    if (active!=this) return;
                    active=null;
                    if (result!=null) found.accept(result);
                    next();
                }
            };
            resolve.accept(queue.remove(),active);
        }

        boolean idle() {return active==null && queue.isEmpty();}
        void stop() {
            stopped=true;
            active=null;
            queue.clear();
        }
    }

    interface Probe { boolean send(InetSocketAddress address,int action); }
    private final long epoch;
    private final Set<InetSocketAddress> tried=new HashSet<>(), verified=new HashSet<>();
    private boolean stopped;

    CandidateSet(long epoch) {this.epoch=epoch;}

    private static boolean valid(InetSocketAddress address) {
        return address.getAddress() instanceof Inet4Address && address.getPort()==39170
            && address.getAddress().isSiteLocalAddress();
    }

    static boolean onLink(InetSocketAddress address,InetAddress local,int prefix) {
        if (!valid(address) || !(local instanceof Inet4Address) || prefix<=0 || prefix>32) return false;
        int ip=ByteBuffer.wrap(address.getAddress().getAddress()).getInt();
        int own=ByteBuffer.wrap(local.getAddress()).getInt();
        int mask=-1 << (32-prefix);
        return ip!=own && (ip&mask)==(own&mask)
            && (prefix>=31 || ((ip&~mask)!=0 && (ip&~mask)!=~mask));
    }

    void probe(InetSocketAddress address,Probe probe) {
        synchronized (this) {
            if (stopped || !valid(address) || !tried.add(address)) return;
        }
        accept(epoch,address,probe.send(address,0));
    }

    synchronized void accept(long epoch,InetSocketAddress address,boolean authenticated) {
        if (!stopped && this.epoch==epoch && authenticated && valid(address)) verified.add(address);
    }

    synchronized InetSocketAddress unique(long epoch) {
        return !stopped && this.epoch==epoch && verified.size()==1 ? verified.iterator().next() : null;
    }

    synchronized boolean ambiguous() {return verified.size()>1;}
    synchronized void stop() {stopped=true;}
}
