package org.neuzot.dial;

import java.util.HashMap;

// Only keep keys whose down event was consumed. An up event can have different modifiers.
final class LockedKeys {
    private final Mapping map;
    private final HashMap<Long,Integer> held = new HashMap<>();
    LockedKeys(Mapping map) { this.map = map; }

    static boolean locked(boolean interactive, boolean keyguard) {
        return !interactive || keyguard;
    }

    static String signal(int code, int scan, int mods) {
        return "K"+code+" S"+scan+" M"+mods;
    }

    void reset() { held.clear(); }

    private long id(int code,int scan) {
        return ((long)code<<32) | (scan & 0xffffffffL);
    }

    boolean consumed(int code,int scan) { return held.containsKey(id(code,scan)); }

    void hold(int code,int scan,int action) { held.put(id(code,scan),action); }

    void blockRepeats() { held.replaceAll((key,action)->-1); }

    int action(String signal) {
        int index=map.slot(signal);
        if (index<0) return 0;
        int action=map.actions[index];
        return action>=1 && action<=6 ? action : 0;
    }

    // 0 = pass through, -1 = consume without sending, 1..6 = send.
    int event(boolean locked, int code, int scan, int mods, boolean down, boolean repeat) {
        long id=id(code,scan);
        if (!down) return held.remove(id)==null ? 0 : -1;
        if (repeat) {
            Integer action=held.get(id);
            if (action==null) return 0;
            return locked && action<=2 ? action : -1;
        }
        held.remove(id);
        if (!locked) return 0;
        int action=action(signal(code,scan,mods));
        if (action==0) return 0;
        hold(code,scan,action);
        return action;
    }
}
