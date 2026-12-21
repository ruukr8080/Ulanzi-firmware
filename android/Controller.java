package org.neuzot.dial;

import java.net.InetSocketAddress;
import java.util.concurrent.Executor;
import java.util.function.LongSupplier;
import java.util.function.BiConsumer;
import java.util.function.Supplier;

// One instance per service. Main-thread state survives screen replacement.
final class Controller implements Sender.Listener {
    // A resumed screen observes service state without acquiring session ownership.
    static final class Screens<T> {
        private final Supplier<Snapshot> state;
        private final BiConsumer<T,Snapshot> render;
        private T screen;
        Screens(Supplier<Snapshot> state,BiConsumer<T,Snapshot> render) {
            this.state=state;
            this.render=render;
        }
        T current() {return screen;}
        void attach(T activity) {
            screen=activity;
            refresh();
        }
        boolean detach(T activity) {
            if (screen!=activity) return false;
            screen=null;
            return true;
        }
        void refresh() {
            if (screen!=null) render.accept(screen,state.get());
        }
    }

    interface Host {
        Sender.Transport open(InetSocketAddress address);
        void probe(long epoch);
        void schedule(int seconds,Runnable task);
        void clear();
        void prompt(String id,long token);
        void changed();
        void authenticated(InetSocketAddress address);
        void busy(boolean active);
    }

    private final Host host;
    private final LongSupplier clock;
    private final ControlPolicy policy=new ControlPolicy();
    private final Sender sender;
    private ControlPolicy.Mode mode;
    private ControlPolicy.Policy rule;
    private KeyRouter router;
    private TransferStatus transfers=new TransferStatus();
    private String id,device="장치 대기",approval="",discovery="중지",path="입력 미확인";
    private long visit,epoch,lastAuth=-1;
    private int delay=1;
    private InetSocketAddress manual;
    private boolean searching,rejected,ready;

    Controller(Host host,Executor io,Executor main,LongSupplier clock) {
        this.host=host;
        this.clock=clock;
        sender=new Sender(io,main,clock,this);
    }

    static final class Snapshot {
        final boolean enabled,canProbe;
        final long token,lastAuth,mappedDowns;
        final String id,device,approval,discovery,path,result;
        Snapshot(Controller c) {
            id=c.id;
            enabled=id!=null;
            mappedDowns=enabled ? c.router.mappedDowns() : 0;
            token=c.policy.pendingToken();
            canProbe=c.policy.canProbe();
            device=c.device;
            approval=c.approval;
            discovery=c.discovery;
            lastAuth=c.lastAuth;
            path=c.path;
            result=c.transfers.summary();
        }
    }
    Snapshot snapshot() {return new Snapshot(this);}

    void configure(Mapping mapping,ControlPolicy.Mode mode,ControlPolicy.Policy rule) {
        if (id!=null) stop();
        this.mode=mode;
        this.rule=rule;
        router=new KeyRouter(mapping,policy,()->{
            approval="승인 대기";
            host.prompt(id,policy.pendingToken());
        });
    }

    void start(String profileId) {
        if (id!=null) stop();
        id=profileId;
        router.resetCount();
        policy.configure(id,mode,rule);
        policy.enable(true);
        rejected=false;
        transfers=new TransferStatus();
        path="입력 미확인";
        approval=rule==ControlPolicy.Policy.AUTO ? "자동" :
            rule==ControlPolicy.Policy.DENY ? "거부" : "첫 입력 대기";
        restart();
    }

    void stop() {
        policy.enable(false);
        id=null;
        approval="";
        restart();
    }

    void visit(long value) {
        if (visit==value) return;
        visit=value;
        policy.visit(value);
        if (id!=null) {
            if (rule==ControlPolicy.Policy.ASK && !rejected) approval="첫 입력 대기";
            restart();
        }
    }

    void answer(String profile,long token,boolean allow) {
        if (id==null || !id.equals(profile) || token==0 || token!=policy.pendingToken()) return;
        policy.answer(token,allow);
        rejected=!allow;
        approval=allow ? "승인됨" : "승인 거절";
        restart();
    }

    private void invalidate() {
        epoch++;
        searching=false;
        manual=null;
        sender.cancel();
        host.clear();
        if (router!=null) router.blockRepeats();
    }

    private void restart() {
        lastAuth=-1;
        ready=false;
        delay=1;
        if (policy.canProbe()) retry(null);
        else {
            invalidate();
            discovery=id==null ? "중지" : visit==0 ? "LAN 대기" : "탐색 안 함";
            host.changed();
        }
    }

    void retry(InetSocketAddress address) {
        if (!policy.canProbe()) return;
        invalidate();
        if (ready) policy.recovering();
        ready=false;
        searching=true;
        discovery=address==null ? "PC 탐색 중" : "수동 주소 인증 중";
        host.changed();
        if (address==null) host.probe(epoch);
        else {
            manual=address;
            try {sender.bind(epoch,host.open(address));}
            catch (RuntimeException e) {onFailure(epoch,"등록 키 확인 필요"); return;}
            sender.submit(epoch,0);
        }
    }

    void onResolved(long generation,InetSocketAddress address) {
        if (generation!=epoch || !searching || !policy.canProbe()) return;
        try {sender.bind(epoch,host.open(address));}
        catch (RuntimeException e) {onFailure(epoch,"등록 키 확인 필요"); return;}
        searching=false;
        manual=null;
        delay=1;
        lastAuth=clock.getAsLong();
        policy.availability(true);
        ready=true;
        discovery="인증 완료 · "+address.getAddress().getHostAddress();
        host.authenticated(address);
        host.changed();
    }

    void onFailure(long generation,String reason) {
        if (generation!=epoch || !searching || !policy.canProbe()) return;
        recover(reason);
    }

    private void recover(String reason) {
        invalidate();
        policy.availability(false);
        ready=false;
        discovery=reason+" · "+delay+"초 후 재탐색";
        long expected=epoch;
        host.schedule(delay,()->{if (epoch==expected) retry(null);});
        delay=Math.min(30,delay*2);
        host.changed();
    }

    public void uncertain() {transfers.uncertain();}

    public void busy(boolean active) {host.busy(active);}

    public void complete(long generation,int action,int result) {
        if (generation!=epoch) return;
        if (action==0) {
            if (result==0) onResolved(epoch,manual);
            else onFailure(epoch,"수동 주소 인증 실패");
            return;
        }
        if (result==Sender.UNKNOWN) {
            transfers.uncertain();
            recover("PC 응답 확인 실패");
            return;
        }
        if (result==Sender.SKIPPED) transfers.skip();
        else {
            lastAuth=clock.getAsLong();
            transfers.reply("명령",result);
        }
        host.changed();
    }

    void resolve(int number,String reason) {
        if (router==null) return;
        router.resolve(number);
        String next=reason+" · "+(number>0 ? "장치 확인" : number<0 ? "장치 중복" : "장치 대기");
        if (!next.equals(device)) {
            device=next;
            host.changed();
        }
    }

    void removed(int number) {if (router!=null) router.removed(number);}

    boolean key(int number,int code,int scan,int mods,boolean down,boolean repeat) {
        return id!=null && dispatch(router.route(number,code,scan,mods,down,repeat),"접근성 필터");
    }

    boolean axis(String signal) {
        return id!=null && dispatch(router.axis(signal),"앱 스크롤");
    }

    private boolean dispatch(int action,String source) {
        if (action==0 && !router.passed()) return false;
        path=action==0 ? source+" · 폰 전달" : source;
        if (action>0) sender.submit(epoch,action);
        host.changed();
        return action!=0;
    }
}
