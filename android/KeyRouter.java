package org.neuzot.dial;

// Main thread only. A consumed down owns its release, even if policy changes.
final class KeyRouter {
    // Track the one key being learned independently of the screen's learning slot.
    static final class Registration {
        private int device,code,scan;

        boolean active() { return device>0; }

        boolean needsFilter(boolean controlling,boolean learning) {
            return active() || controlling || learning;
        }

        void resolve(int id) {
            if (device!=id) device=code=scan=0;
        }

        // 1 learns the initial down, -1 consumes followups, 0 passes through.
        int route(int id,int key,int scancode,boolean down,boolean repeat,boolean learning) {
            if (active()) {
                if (device!=id || code!=key || scan!=scancode) return 0;
                if (!down) resolve(0);
                return -1;
            }
            if (!learning || id<=0 || !down || repeat) return 0;
            device=id;
            code=key;
            scan=scancode;
            return 1;
        }
    }

    private final LockedKeys keys;
    private final ControlPolicy policy;
    private final Runnable prompt;
    private int resolved;
    private boolean passed;
    private long epoch,mappedDowns;

    long mappedDowns() { return mappedDowns; }
    void resetCount() { mappedDowns=0; }

    KeyRouter(Mapping map,ControlPolicy policy,Runnable prompt) {
        keys=new LockedKeys(map);
        this.policy=policy;
        this.prompt=prompt;
    }

    boolean passed() { return passed; }

    void reset() { keys.reset(); }
    void blockRepeats() { keys.blockRepeats(); }

    void removed(int id) {
        if (resolved==id) resolve(0);
    }

    void resolve(int id) {
        if (resolved!=id) reset();
        resolved=id;
    }

    int route(int deviceId,int code,int scan,int mods,boolean down,boolean repeat) {
        passed=false;
        if (resolved<=0 || deviceId!=resolved) return 0;
        if (epoch!=policy.epoch()) {
            keys.blockRepeats();
            epoch=policy.epoch();
        }
        if (!down || repeat) {
            int action=keys.event(true,code,scan,mods,down,repeat);
            if (action<=0 || decide(action)>0) return action;
            keys.hold(code,scan,-1);
            return -1;
        }
        if (keys.consumed(code,scan)) return -1;
        int action=keys.action(LockedKeys.signal(code,scan,mods));
        if (action==0) return 0;
        mappedDowns++;
        int result=decide(action);
        if (result!=0) keys.hold(code,scan,result);
        return result;
    }

    // Activity already checked the scroll event against the current registration.
    int axis(String signal) {
        passed=false;
        return decide(keys.action(signal));
    }

    private int decide(int action) {
        if (action==0) return 0;
        switch (policy.input()) {
            case PASS: passed=true; return 0;
            case SEND: return action;
            case PROMPT: prompt.run(); return -1;
            default: return -1;
        }
    }
}
