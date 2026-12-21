package org.neuzot.dial;

final class Mapping {
    final String[] signals = new String[10];
    final int[] actions = {1,2,3,0,0,0,0,0,0,0};

    static boolean accepts(int selected, int id, boolean external, boolean virtual, boolean sameDescriptor) {
        return selected == id && DialRegistry.eligible(id,external,virtual) && sameDescriptor;
    }

    static boolean volumeKey(int code) {
        return code == 24 || code == 25; // Android KEYCODE_VOLUME_UP / DOWN
    }

    boolean misplacedMute() {
        return "K164 S113 M0".equals(signals[0]) && signals[2] == null;
    }

    int slot(String signal) {
        for (int i=0; i<signals.length; i++) if (signal.equals(signals[i])) return i;
        return -1;
    }

    int learn(int index, String signal) {
        int old = slot(signal);
        if (old < 0 || old == index) signals[index] = signal;
        return old;
    }
}
