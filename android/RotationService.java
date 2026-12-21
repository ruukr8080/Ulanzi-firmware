package org.neuzot.dial;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.AccessibilityServiceInfo;
import android.content.*;
import android.hardware.input.InputManager;
import android.os.*;
import android.net.Network;
import java.net.InetSocketAddress;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import android.widget.Toast;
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

    static SharedPreferences settings(Context context) {
        return context.getSharedPreferences("control",MODE_PRIVATE);
    }

    private static final String MISSING_SETUP="접근성 서비스를 켜고 다이얼과 PC를 등록하세요.";

    static String start() {
        return connected!=null && connected.permitted() ? connected.startSelected(true) : MISSING_SETUP;
    }

    private boolean permitted() {
        AccessibilityServiceInfo info=getServiceInfo();
        return info!=null && (info.getCapabilities() &
            AccessibilityServiceInfo.CAPABILITY_CAN_REQUEST_FILTER_KEY_EVENTS)!=0;
    }

    private String startSelected(boolean manual) {
        SharedPreferences prefs=settings(this);
        ProfileStore.Profile selected=profiles.selected();
        String dial=getSharedPreferences("registered-dial",MODE_PRIVATE).getString("descriptor",null);
        if (selected==null || dial==null) return MISSING_SETUP;
        if (manual) {
            String error=Startup.enable(prefs.getBoolean("enabled",false),
                value->prefs.edit().putBoolean("enabled",value).commit());
            if (error!=null) return error;
        }
        ControlPolicy.Mode mode=prefs.getBoolean("switch",false)
            ? ControlPolicy.Mode.AUTO_SWITCH : ControlPolicy.Mode.PC_ONLY;
        controller.configure(Main.mapping(Main.mappingPrefs(this,dial)),mode,selected.policy);
        profile=selected;
        descriptor=dial;
        reason="시작";
        resolveDial();
        controller.start(profile.id);
        update();
        return null;
    }

    private static void disableResume(Context context) {
        boolean saved=settings(context).edit().putBoolean("enabled",false).commit();
        String warning=Startup.stopWarning(saved);
        if (warning!=null) Toast.makeText(context,warning,Toast.LENGTH_LONG).show();
    }

    static void stop(Context context) {
        disableResume(context);
        // A registration key already consumed by the filter still owns its release.
        if (connected!=null) connected.clearSession();
        else update();
    }

    private void clearSession() {
        profile=null;
        controller.stop();
        update();
    }

    static void answer(Controller.Snapshot state,boolean allow) {
        if (connected!=null) connected.respond(state.id,state.token,allow);
    }

    private void respond(String id,long token,boolean allow) {
        Controller.Snapshot state=controller.snapshot();
        if (connected!=this || token==0 || token!=state.token || !id.equals(state.id)) return;
        // Preserve fallback routing now, but never prompt again after a service restart.
        if (!allow) disableResume(this);
        controller.answer(id,token,allow);
    }

    static boolean notifications(Context context) {
        return connected!=null ? connected.approval.available()
            : context.getSystemService(android.app.NotificationManager.class).areNotificationsEnabled();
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
        boolean active=registration.needsFilter(current()!=null,screen!=null && screen.rotationReady());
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

    private BroadcastReceiver unlock;

    @Override protected void onServiceConnected() {
        if (input!=null || unlock!=null) return;
        unlock=new BroadcastReceiver() {
            @Override public void onReceive(Context context,Intent intent) {connectAfterUnlock();}
        };
        registerReceiver(unlock,new IntentFilter(Intent.ACTION_USER_UNLOCKED));
        connectAfterUnlock();
    }

    private void stopWaiting() {
        if (unlock!=null) unregisterReceiver(unlock);
        unlock=null;
    }

    private void connectAfterUnlock() {
        boolean unlocked=getSystemService(UserManager.class).isUserUnlocked();
        if (unlock==null || !unlocked) return;
        stopWaiting();
        // Credential-protected stores must only be opened after the first unlock.
        input=getSystemService(InputManager.class);
        wake=getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK,"NeuzotDial:send");
        wake.setReferenceCounted(false);
        profiles=Main.profiles(this);
        approval=new Approval(this,this::respond);
        discovery=new PcDiscovery(this,this);
        discovery.watch();
        input.registerInputDeviceListener(this,null);
        connected=this;
        SharedPreferences prefs=settings(this);
        if (Startup.shouldResume(prefs.getBoolean("dedicated",false),prefs.getBoolean("enabled",false),
                unlocked,permitted())) startSelected(false);
        update();
    }

    @Override public boolean onUnbind(android.content.Intent intent) {
        disconnect();
        return super.onUnbind(intent);
    }

    private void disconnect() {
        stopWaiting();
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
