package org.neuzot.dial;

import android.content.Context;
import android.net.*;
import android.net.nsd.*;
import android.os.*;
import java.io.IOException;
import java.net.*;
import java.util.*;
import java.util.concurrent.*;
import javax.crypto.SecretKey;

// Service-owned. All transitions and callbacks run on main, socket work runs on io.
final class PcDiscovery {
    interface Listener {
        void onVisit(long visit,Network network);
        void onResolved(long epoch,InetSocketAddress address);
        void onFailure(long epoch,String reason);
    }

    private static final String TYPE="_neuzot-dial._tcp.";
    private final Handler main=new Handler(Looper.getMainLooper());
    private final ExecutorService io=Executors.newSingleThreadExecutor();
    private final ConnectivityManager connectivity;
    private final NsdManager nsd;
    private final Listener listener;
    private final NetworkVisit visits=new NetworkVisit();
    private final Map<Network,Set<String>> links=new LinkedHashMap<>();
    private volatile Network current;
    private boolean watching,closed;
    private Round round;

    PcDiscovery(Context context,Listener listener) {
        this.listener=listener;
        connectivity=context.getSystemService(ConnectivityManager.class);
        nsd=context.getSystemService(NsdManager.class);
    }

    // Default-network switches to cellular during internet outages are irrelevant.
    private final ConnectivityManager.NetworkCallback changes=new ConnectivityManager.NetworkCallback() {
        public void onLost(Network network) {update(network,null);}
        public void onLinkPropertiesChanged(Network network,LinkProperties properties) {
            update(network,properties);
        }
    };

    void watch() {
        if (watching || closed) return;
        NetworkRequest request=new NetworkRequest.Builder()
            .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
            .addTransportType(NetworkCapabilities.TRANSPORT_ETHERNET)
            .addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build();
        connectivity.registerNetworkCallback(request,changes,main);
        watching=true;
    }

    private void update(Network network,LinkProperties properties) {
        if (!watching) return;
        Set<String> addresses=new HashSet<>();
        if (properties!=null) for (LinkAddress link:properties.getLinkAddresses())
            if (link.getAddress() instanceof Inet4Address) addresses.add(link.getAddress().getHostAddress()+"/"+link.getPrefixLength());
        Set<String> before=addresses.isEmpty() ? links.remove(network) : links.put(network,addresses);
        Network next=links.containsKey(current) ? current :
            (links.isEmpty() ? null : links.keySet().iterator().next());
        if (Objects.equals(current,next)) {
            if (!network.equals(current) || addresses.equals(before)) return;
            visits.changed(0); // Same handle, changed local addressing. Continuity uncertain.
        }
        stop();
        current=next;
        listener.onVisit(visits.changed(next==null ? 0 : next.getNetworkHandle()),next);
    }

    private boolean local(Network network,InetSocketAddress address) {
        if (!network.equals(current)) return false;
        LinkProperties properties=connectivity.getLinkProperties(network);
        if (properties!=null) for (LinkAddress link:properties.getLinkAddresses())
            if (CandidateSet.onLink(address,link.getAddress(),link.getPrefixLength())) return true;
        return false;
    }

    Wire wire(Network network,InetSocketAddress address,SecretKey key) {
        return new Wire(address,key,socket->{
            if (!local(network,address)) throw new IOException();
            network.bindSocket(socket);
        });
    }

    void start(Network network,ProfileStore.Profile profile,long epoch) {
        stop();
        if (closed || network==null || !network.equals(current)
            || profile.policy==ControlPolicy.Policy.DENY) return;
        round=new Round(network,profile.id,epoch);
        round.begin(profile.host);
    }

    void stop() {
        Round old=round;
        round=null;
        if (old!=null) old.cancel();
    }

    void close() {
        closed=true;
        stop();
        current=null;
        if (watching) {
            watching=false;
            connectivity.unregisterNetworkCallback(changes);
        }
        io.shutdownNow();
    }

    // A new identity for every attempt, even retries sharing the same policy epoch.
    private final class Round implements NsdManager.DiscoveryListener {
        final Network network;
        final String profile;
        final long epoch;
        final CandidateSet candidates;
        final Queue<NsdServiceInfo> queue=new ArrayDeque<>();
        final Set<String> names=new HashSet<>();
        final Runnable deadline=()->fail("탐색 시간 초과");
        final Runnable endSearch=this::endSearch;
        NsdManager.ResolveListener resolving;
        boolean searching,finished,stopRetried;
        int pending;
        volatile boolean cancelled;
        volatile Wire active;

        Round(Network network,String profile,long epoch) {
            this.network=network;
            this.profile=profile;
            this.epoch=epoch;
            candidates=new CandidateSet(epoch);
        }

        void begin(String host) {
            main.postDelayed(deadline,10000);
            try {probe(Wire.address(host));}
            catch (IOException | IllegalArgumentException ignored) {}
            // Collect advertisements even if the saved address succeeds, to detect duplicates.
            try {
                if (Build.VERSION.SDK_INT>=33)
                    nsd.discoverServices(TYPE,NsdManager.PROTOCOL_DNS_SD,network,main::post,this);
                else nsd.discoverServices(TYPE,NsdManager.PROTOCOL_DNS_SD,this);
                searching=true;
                main.postDelayed(endSearch,2500);
            } catch (RuntimeException unavailable) {endSearch();}
        }

        private void probe(InetSocketAddress address) {
            if (!local(network,address)) return;
            pending++;
            io.execute(()->{
                candidates.probe(address,(target,action)->{
                    try {
                        Wire connection=wire(network,target,new ProfileKeys().get(profile));
                        active=connection;
                        return !cancelled && connection.send(action)==0;
                    } catch (Exception unavailable) {return false;}
                    finally {active=null;}
                });
                main.post(()->{
                    if (round!=this) return;
                    pending--;
                    complete();
                });
            });
        }

        public void onDiscoveryStarted(String type) {}
        public void onDiscoveryStopped(String type) {}
        public void onServiceLost(NsdServiceInfo info) {}
        public void onStartDiscoveryFailed(String type,int error) {
            main.post(()->{
                if (round!=this) return;
                searching=false;
                endSearch();
            });
        }
        public void onStopDiscoveryFailed(String type,int error) {
            main.post(()->{
                if (stopRetried) return;
                stopRetried=true;
                try {nsd.stopServiceDiscovery(this);} catch (RuntimeException ignored) {}
            });
        }

        private boolean matches(NsdServiceInfo info) {
            return Build.VERSION.SDK_INT<33 || info.getNetwork()==null || network.equals(info.getNetwork());
        }

        public void onServiceFound(NsdServiceInfo info) {
            main.post(()->{
                if (round!=this || finished || !matches(info) || !names.add(info.getServiceName())) return;
                if (names.size()>16) {fail("탐색 후보가 너무 많습니다"); return;}
                queue.add(info);
                resolveNext();
            });
        }

        // Older NSD implementations only allow one resolution in flight.
        private void resolveNext() {
            if (resolving!=null || queue.isEmpty()) return;
            resolving=new NsdManager.ResolveListener() {
                public void onResolveFailed(NsdServiceInfo info,int error) {
                    main.post(()->{
                        if (round==Round.this && resolving==this) fail("PC 주소 확인 실패");
                    });
                }
                public void onServiceResolved(NsdServiceInfo info) {
                    main.post(()->{
                        if (round!=Round.this || resolving!=this) return;
                        resolving=null;
                        if (matches(info) && info.getPort()==39170) {
                            List<InetAddress> hosts=Build.VERSION.SDK_INT>=34 ?
                                info.getHostAddresses() : Collections.singletonList(info.getHost());
                            for (InetAddress host:hosts) if (host instanceof Inet4Address)
                                probe(new InetSocketAddress(host,info.getPort()));
                        }
                        resolveNext();
                        complete();
                    });
                }
            };
            try {nsd.resolveService(queue.remove(),resolving);}
            catch (RuntimeException unavailable) {fail("PC 주소 확인 실패");}
        }

        private void endSearch() {
            if (round!=this) return;
            finished=true;
            stopSearch();
            complete();
        }

        private void complete() {
            if (round!=this || !finished || pending!=0 || resolving!=null || !queue.isEmpty()) return;
            InetSocketAddress address=candidates.unique(epoch);
            if (candidates.ambiguous()) {fail("인증된 PC 주소가 여러 개입니다"); return;}
            if (address==null || !local(network,address)) {fail("LAN 탐색 또는 PC 인증 실패"); return;}
            stop();
            listener.onResolved(epoch,address);
        }

        private void fail(String reason) {
            if (round!=this) return;
            stop();
            listener.onFailure(epoch,reason+" · 재시도하거나 주소를 직접 입력하세요.");
        }

        private void stopSearch() {
            if (!searching) return;
            searching=false;
            try {nsd.stopServiceDiscovery(this);} catch (RuntimeException ignored) {}
        }

        void cancel() {
            cancelled=true;
            candidates.stop();
            Wire connection=active;
            if (connection!=null) connection.cancel();
            main.removeCallbacks(deadline);
            main.removeCallbacks(endSearch);
            stopSearch();
            if (resolving!=null && Build.VERSION.SDK_INT>=34)
                try {nsd.stopServiceResolution(resolving);} catch (RuntimeException ignored) {}
        }
    }
}
