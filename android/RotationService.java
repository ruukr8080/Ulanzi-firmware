package org.neuzot.dial;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.AccessibilityServiceInfo;
import android.app.KeyguardManager;
import android.hardware.input.InputManager;
import android.os.PowerManager;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.accessibility.AccessibilityEvent;

// Only the resumed activity is referenced. The locked session belongs to the service.
public final class RotationService extends AccessibilityService implements InputManager.InputDeviceListener {
    private static RotationService connected;
    private static Main screen;
    private LockedSession session;
    private PowerManager power;
    private KeyguardManager lock;
    private InputManager input;

    static void attach(Main activity) {
        screen=activity;
        update();
    }

    static void detach(Main activity) {
        if (screen==activity) {
            screen=null;
            update();
        }
    }

    static LockedSession current() { return connected==null ? null : connected.session; }

    static boolean start(Wire client, InputDevice device, Mapping map) {
        if (connected==null || device==null || !connected.matches(device)) return false;
        connected.clear();
        connected.session=new LockedSession(client,device,map,connected.power);
        update();
        return true;
    }

    static void stop(Wire client) {
        if (current()!=null && current().client==client) {
            connected.clear();
            update();
        }
    }

    private void clear() {
        if (session!=null) session.close();
        session=null;
    }

    static void showCounts(LockedSession session) {
        if (screen!=null && current()==session) screen.showLocked(session);
    }

    private boolean matches(InputDevice selected) {
        InputDevice d=input.getInputDevice(selected.getId());
        return d!=null && Mapping.accepts(selected.getId(),d.getId(),d.isExternal(),d.isVirtual(),
            selected.getDescriptor().equals(d.getDescriptor()));
    }

    private static void update() {
        boolean active=current()!=null || (screen!=null && screen.rotationReady());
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
        if (screen!=null) screen.rotationStatus(connected!=null,active);
    }

    @Override protected void onServiceConnected() {
        input=getSystemService(InputManager.class);
        power=getSystemService(PowerManager.class);
        lock=getSystemService(KeyguardManager.class);
        input.registerInputDeviceListener(this,null);
        connected=this;
        update();
    }

    @Override public void onDestroy() {
        if (input!=null) input.unregisterInputDeviceListener(this);
        clear();
        if (connected==this) {
            connected=null;
            update();
        }
        super.onDestroy();
    }

    public void onInputDeviceRemoved(int id) {
        if (session!=null && session.device.getId()==id) {
            clear();
            update();
        }
    }
    public void onInputDeviceChanged(int id) { onInputDeviceRemoved(id); }
    public void onInputDeviceAdded(int id) {}

    @Override protected boolean onKeyEvent(KeyEvent e) {
        if (connected!=this) return false;
        if (session!=null && e.getDeviceId()==session.device.getId() && matches(session.device)
                && (e.getAction()==KeyEvent.ACTION_DOWN || e.getAction()==KeyEvent.ACTION_UP)) {
            boolean locked=LockedKeys.locked(power.isInteractive(),lock.isKeyguardLocked());
            int action=session.keys.event(locked,e.getKeyCode(),e.getScanCode(),Main.modifiers(e),
                e.getAction()==KeyEvent.ACTION_DOWN,e.getRepeatCount()>0);
            if (action>0) session.send(action);
            if (locked || action!=0) return action!=0;
        }
        return screen!=null && screen.rotationReady() && screen.receiveRotation(e);
    }

    @Override public void onAccessibilityEvent(AccessibilityEvent event) {}
    @Override public void onInterrupt() {}
}
