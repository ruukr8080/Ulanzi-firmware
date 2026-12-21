package org.neuzot.dial;

import java.net.InetSocketAddress;
import java.util.ArrayDeque;

public class ControllerProbe implements Controller.Host, Sender.Transport {
    final ArrayDeque<Runnable> io=new ArrayDeque<>(), main=new ArrayDeque<>();
    final InetSocketAddress target=new InetSocketAddress("127.0.0.1",39170);
    final Controller controller=new Controller(this,io::add,main::add,()->now());
    static final class Screen {Controller.Snapshot shown;}
    final Controller.Screens<Screen> screens=new Controller.Screens<>(controller::snapshot,
        (screen,state)->screen.shown=state);
    long time=123, epoch;
    int attempts,sends,phones,prompts,reply=-1,delay;
    Runnable retry;
    long now() {return time;}
    public int send(int action) throws Exception {
        if (action!=0) sends++;
        if (reply<0) throw new java.io.IOException();
        return reply;
    }
    public void cancel() {}
    public Sender.Transport open(InetSocketAddress address) {return this;}
    public void probe(long generation) {epoch=generation; attempts++;}
    public void schedule(int seconds,Runnable task) {delay=seconds; retry=task;}
    public void clear() {}
    public void prompt(String id,long token) {prompts++;}
    public void changed() {screens.refresh();}
    public void authenticated(InetSocketAddress address) {}
    public void busy(boolean busy) {}
    void begin(ControlPolicy.Policy policy) {
        Mapping map=new Mapping();
        map.signals[0]="A";
        map.actions[0]=6;
        map.signals[1]=LockedKeys.signal(25,1,0);
        controller.configure(map,ControlPolicy.Mode.AUTO_SWITCH,policy);
        controller.visit(1);
        controller.start("one");
        controller.resolve(1,"등록");
    }
    void input() {if (!controller.axis("A")) phones++;}
    void flush() {
        while (!io.isEmpty()) {io.remove().run(); main.remove().run();}
    }
    void checkCount() {
        begin(ControlPolicy.Policy.ASK);
        Controller c=controller;
        assert !c.key(2,25,1,0,true,false);
        assert !c.key(1,26,1,0,true,false);
        assert c.snapshot().mappedDowns==0;
        for (int i=0;i<10;i++) {
            assert c.key(1,25,1,0,true,false);
            assert c.key(1,25,1,0,true,false); // already held
            assert c.key(1,25,1,0,true,true);
            assert c.key(1,25,1,0,false,false);
        }
        input();
        assert prompts==1 && c.snapshot().mappedDowns==10;
        c.answer("one",c.snapshot().token,false);
        assert !c.key(1,25,1,0,true,false);
        assert !c.key(1,25,1,0,false,false);
        assert c.snapshot().mappedDowns==11;
        begin(ControlPolicy.Policy.AUTO);
        assert c.snapshot().mappedDowns==0;
        c.onResolved(epoch,target);
        assert c.key(1,25,1,0,true,false);
        assert c.key(1,25,1,0,true,true);
        assert c.key(1,25,1,0,false,false);
        assert c.snapshot().mappedDowns==1 && !io.isEmpty();
    }
    public static void main(String[] args) {
        new ControllerProbe().checkCount();
        ControllerProbe t=new ControllerProbe();
        t.begin(ControlPolicy.Policy.ASK);
        Controller c=t.controller;
        for(int i=0;i<10;i++) t.input();
        assert t.prompts==1 && t.attempts==0 && t.phones==0;
        long token=c.snapshot().token;
        c.visit(2);
        c.answer("one",token,true);
        assert t.attempts==0;
        t.input();
        c.answer("one",c.snapshot().token,true);
        assert t.attempts==1;
        t.input();
        assert t.phones==0;
        c.onResolved(t.epoch,t.target);
        Screen first=new Screen(),replacement=new Screen();
        t.screens.attach(first);
        t.input();
        Controller.Snapshot screen=first.shown;
        t.screens.detach(first);
        t.reply=1;
        t.io.remove().run();
        t.screens.attach(replacement);
        assert !t.screens.detach(first);
        assert screen.enabled && replacement.shown.enabled && screen.id.equals(replacement.shown.id);
        assert screen.approval.equals("승인됨") && screen.approval.equals(replacement.shown.approval);
        assert screen.lastAuth==replacement.shown.lastAuth && replacement.shown.canProbe;
        t.main.remove().run();
        assert t.sends==1 && replacement.shown.result.contains("실행 성공");
        assert first.shown==screen && t.attempts==1;
        t.reply=-1;
        c.resolve(0,"제거");
        c.resolve(2,"추가");
        assert screen.enabled && c.snapshot().enabled && c.snapshot().canProbe && t.attempts==1;
        t.input(); t.input(); t.flush();
        assert t.sends==2 && t.phones==0 && c.snapshot().result.contains("미확인 1건");
        t.input();
        assert t.phones==1;
        for (int seconds:new int[]{1,2,4,8,16,30,30}) {
            assert t.delay==seconds;
            t.retry.run();
            c.onFailure(t.epoch,"실패");
        }
        t.retry.run();
        c.onResolved(t.epoch,t.target);
        int before=t.attempts;
        t.reply=0;
        t.input(); t.flush();
        assert t.attempts==before && c.snapshot().result.contains("실행 실패");
        t.reply=2;
        t.input(); t.input(); t.time+=901; t.flush();
        assert t.sends==3 && c.snapshot().result.contains("생략");
        t.input(); t.flush();
        assert c.snapshot().result.contains("모의");
        c.retry(t.target);
        t.reply=0; t.flush();
        t.reply=1; t.input(); t.flush();
        assert c.snapshot().result.contains("실행 성공");
        t.reply=-1; t.input(); t.flush();
        assert t.delay==1;
        c.stop();
        t.retry.run();
        c.onResolved(t.epoch,t.target);
        assert !c.snapshot().enabled && t.attempts==before;
        t.begin(ControlPolicy.Policy.AUTO);
        long old=t.epoch;
        c.start("two");
        c.onResolved(old,t.target);
        t.input();
        assert t.io.isEmpty();
        c.onResolved(t.epoch,t.target);
        t.input(); t.input();
        int sent=t.sends;
        c.visit(3);
        t.io.remove().run();
        assert t.sends==sent && c.snapshot().result.contains("미확인 0건");
        c.onResolved(t.epoch,t.target);
        t.input(); t.input(); t.input();
        t.reply=1; t.io.remove().run();
        c.visit(4);
        assert c.snapshot().result.contains("미확인 1건");
        t.main.remove().run();
        sent++;
        assert t.sends==sent && t.io.isEmpty() && c.snapshot().result.contains("미확인 1건");
        c.retry(t.target);
        t.io.remove().run();
        c.retry(null);
        t.main.remove().run();
        assert c.snapshot().result.contains("미확인 1건");
        c.onResolved(t.epoch,t.target);
        t.input();
        t.io.remove().run();
        c.retry(null);
        t.main.remove().run();
        sent++;
        assert t.sends==sent && c.snapshot().result.contains("미확인 2건");
        c.onResolved(t.epoch,t.target);
        t.reply=1;
        for (int i=0;i<14;i++) t.input();
        t.flush();
        assert t.sends==sent+13 && c.snapshot().result.contains("생략 1건");
        t.input();
        t.io.remove().run();
        c.stop();
        t.main.remove().run();
        assert !c.snapshot().enabled && t.io.isEmpty();

        t.begin(ControlPolicy.Policy.DENY);
        before=t.attempts;
        c.retry(t.target);
        c.retry(null);
        t.input();
        assert t.attempts==before && t.io.isEmpty() && c.snapshot().path.contains("폰 전달");
        System.out.println("ControllerProbe passed");
    }
}
