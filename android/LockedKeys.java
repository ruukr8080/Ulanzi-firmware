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

    // 0 = pass through, -1 = consume without sending, 1..6 = send.
    int event(boolean locked, int code, int scan, int mods, boolean down, boolean repeat) {
        long id = ((long)code<<32) | (scan & 0xffffffffL);
        if (!down) return held.remove(id)==null ? 0 : -1;
        if (repeat) {
            Integer action=held.get(id);
            if (action==null) return 0;
            return locked && action<=2 ? action : -1;
        }
        held.remove(id);
        if (!locked) return 0;
        int index=map.slot(signal(code,scan,mods));
        if (index<0) return 0;
        int action=map.actions[index];
        if (action<1 || action>6) return 0;
        held.put(id,action);
        return action;
    }
}
