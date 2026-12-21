package org.neuzot.dial;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.AccessibilityServiceInfo;
import android.hardware.input.InputManager;
import android.os.*;
import android.net.Network;
import java.net.InetSocketAddress;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.accessibility.AccessibilityEvent;

// Only the resumed activity is referenced. The controller belongs to the service.
public final class RotationService extends AccessibilityService implements InputManager.InputDeviceListener, Controller.Host, PcDiscovery.Listener {
    private static RotationService connected;
    private static final Controller.Screens<Main> screens=new Controller.Screens<>(
        RotationService::current,(screen,state)->screen.showControl(state,
            state!=null && state.token!=0 && connected.approval.available()));
    private static final KeyRouter.Registration registration=new KeyRouter.Registration();
    private static InputDevice learningDevice;
    private final Handler main=new Handler(Looper.getMainLooper());
    private final ExecutorService io=Executors.newSingleThreadExecutor();
    private final Controller controller=new Controller(this,io,main::post,SystemClock::elapsedRealtime);
    private final Handler timer=new Handler(Looper.getMainLooper());
    private PcDiscovery discovery;
    private Approval approval;
    private PowerManager.WakeLock wake;
    private Network network;
    private ProfileStore profiles;
    private ProfileStore.Profile profile;
    private String descriptor,reason;
    private InputManager input;

    static void attach(Main activity) {
        screens.attach(activity);
        update();
    }

    static void detach(Main activity) {
        if (screens.detach(activity)) {
            if (connected==null) clearRegistration();
            else update();
        }
    }

    static Controller.Snapshot current() {
        return connected==null || connected.profile==null ? null : connected.controller.snapshot();
    }

    static boolean start() {
        return connected!=null && connected.startSelected();
    }

    private boolean startSelected() {
        ProfileStore.Profile selected=profiles.selected();
        String dial=getSharedPreferences("registered-dial",MODE_PRIVATE).getString("descriptor",null);
        if (selected==null || dial==null) return false;
        clearSession();
        controller.configure(Main.mapping(Main.mappingPrefs(this,dial)),ControlPolicy.Mode.PC_ONLY,selected.policy);
        profile=selected;
        descriptor=dial;
        reason="시작";
        resolveDial();
        controller.start(profile.id);
        update();
        return true;
    }

    static void stop() {
        if (connected!=null) connected.clearSession();
    }

    private void clearSession() {
        profile=null;
        controller.stop();
        update();
    }

    static void answer(Controller.Snapshot state,boolean allow) {
        if (connected!=null) connected.controller.answer(state.id,state.token,allow);
    }

    static void retry(InetSocketAddress address) {
        if (connected!=null) connected.controller.retry(address);
    }

    static boolean axis(String descriptor,String signal) {
        return connected!=null && descriptor.equals(connected.descriptor) && connected.controller.axis(signal);
    }

    public void onVisit(long visit,Network network) {
        this.network=network;
        controller.visit(visit);
    }
    public void onResolved(long epoch,InetSocketAddress address) {controller.onResolved(epoch,address);}
    public void onFailure(long epoch,String reason) {controller.onFailure(epoch,reason);}
    public void probe(long epoch) {discovery.start(network,profile,epoch);}
    public void schedule(int seconds,Runnable task) {timer.postDelayed(task,seconds*1000L);}
    public void clear() {
        timer.removeCallbacksAndMessages(null);
        discovery.stop();
        approval.cancel();
    }
    public void prompt(String id,long token) {approval.show(id,token);}
    public void changed() {
        if (connected==this) screens.refresh();
    }
    public void authenticated(InetSocketAddress address) {
        Main screen=screens.current();
        String host=address.getAddress().getHostAddress();
        if (host.equals(profile.host)) return;
        try {
            profiles.save(profile.id,profile.name,host,profile.policy);
            profile=profiles.selected();
            if (screen!=null) screen.showProfile();
        } catch (RuntimeException error) {
            // Keep the authenticated session even if caching the address failed.
            if (screen!=null) screen.addressSaveFailed();
        }
    }
    public Sender.Transport open(InetSocketAddress address) {
        Wire client=discovery.wire(network,address,new ProfileKeys().get(profile.id));
        return new Sender.Transport() {
            public int send(int action) throws Exception {return client.send(action);}
            public void cancel() {client.cancel();}
        };
    }
    public void busy(boolean active) {
        if (active) wake.acquire(6500);
        else if (wake.isHeld()) wake.release();
    }

    private boolean matches(InputDevice selected) {
        InputDevice d=input.getInputDevice(selected.getId());
        return Main.resolveId(input,selected.getDescriptor())==selected.getId() && d!=null && Mapping.accepts(selected.getId(),d.getId(),d.isExternal(),d.isVirtual(),
            selected.getDescriptor().equals(d.getDescriptor()));
    }

    private static void update() {
        Main screen=screens.current();
        boolean active=registration.active() || current()!=null || (screen!=null && screen.rotationReady());
        if (connected!=null) {
            AccessibilityServiceInfo info=connected.getServiceInfo();
            if (info!=null) {
                int flag=AccessibilityServiceInfo.FLAG_REQUEST_FILTER_KEY_EVENTS;
                int flags=active ? info.flags | flag : info.flags & ~flag;
                if (flags!=info.flags) {
                    info.flags=flags;
                    connected.setServiceInfo(info);
                }
            }
        }
        if (screen!=null) {
            screen.rotationStatus(connected!=null,active);
            screens.refresh();
        }
    }

    @Override protected void onServiceConnected() {
        input=getSystemService(InputManager.class);
        wake=getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK,"NeuzotDial:send");
        wake.setReferenceCounted(false);
        profiles=Main.profiles(this);
        approval=new Approval(this,controller::answer);
        discovery=new PcDiscovery(this,this);
        discovery.watch();
        input.registerInputDeviceListener(this,null);
        connected=this;
        update();
    }

    @Override public boolean onUnbind(android.content.Intent intent) {
        disconnect();
        return super.onUnbind(intent);
    }

    private void disconnect() {
        if (input!=null) input.unregisterInputDeviceListener(this);
        if (discovery!=null) {
            clearSession();
            discovery.close();
            approval.close();
        }
        discovery=null;
        input=null;
        network=null;
        controller.visit(0);
        if (connected==this) {
            connected=null;
            clearRegistration();
        }
    }

    @Override public void onDestroy() {
        disconnect();
        io.shutdownNow();
        super.onDestroy();
    }

    static int registrationKey(KeyEvent e,boolean learning) {
        if (e.getAction()!=KeyEvent.ACTION_DOWN && e.getAction()!=KeyEvent.ACTION_UP) return 0;
        if (learningDevice!=null && connected!=null && !connected.matches(learningDevice)) {
            clearRegistration();
        }
        int result=registration.route(e.getDeviceId(),e.getKeyCode(),e.getScanCode(),
            e.getAction()==KeyEvent.ACTION_DOWN,e.getRepeatCount()>0,learning);
        if (result==1) learningDevice=e.getDevice();
        if (result==-1 && !registration.active()) clearRegistration();
        return result;
    }

    private static void clearRegistration() {
        registration.resolve(0);
        learningDevice=null;
        update();
    }

    static void resolveRegistration(InputManager manager,int removedId) {
        if (learningDevice!=null && (learningDevice.getId()==removedId ||
                Main.resolveId(manager,learningDevice.getDescriptor())!=learningDevice.getId())) {
            clearRegistration();
        }
    }

    private void resolveDial() {
        resolveRegistration(input,0);
        if (profile!=null) controller.resolve(Main.resolveId(input,descriptor),reason);
    }

    public void onInputDeviceRemoved(int id) {
        resolveRegistration(input,id);
        reason="제거";
        controller.removed(id);
        resolveDial();
    }
    public void onInputDeviceChanged(int id) { reason="변경"; resolveDial(); }
    public void onInputDeviceAdded(int id) { reason="추가"; resolveDial(); }

    @Override protected boolean onKeyEvent(KeyEvent e) {
        if (connected!=this) return false;
        if (registrationKey(e,false)==-1) return true;
        Main screen=screens.current();
        if (profile==null) return screen!=null && screen.rotationReady() && screen.receiveRotation(e);
        if (e.getAction()!=KeyEvent.ACTION_DOWN && e.getAction()!=KeyEvent.ACTION_UP) return false;
        resolveDial();
        InputDevice d=e.getDevice();
        if (d==null || !DialRegistry.eligible(d.getId(),d.isExternal(),d.isVirtual())
                || !descriptor.equals(d.getDescriptor())) return false;
        return controller.key(e.getDeviceId(),e.getKeyCode(),e.getScanCode(),Main.modifiers(e),
            e.getAction()==KeyEvent.ACTION_DOWN,e.getRepeatCount()>0);
    }

    @Override public void onAccessibilityEvent(AccessibilityEvent event) {}
    @Override public void onInterrupt() {}
}
