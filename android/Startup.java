package org.neuzot.dial;

final class Startup {
    static boolean shouldResume(boolean dedicated,boolean enabled,boolean unlocked,boolean permitted) {
        return dedicated && enabled && unlocked && permitted;
    }
}
