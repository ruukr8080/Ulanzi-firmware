package org.neuzot.dial;

final class NetworkVisit {
    private long handle, sequence;

    long changed(long networkHandle) {
        if (handle!=networkHandle) {
            handle=networkHandle;
            if (handle!=0) sequence++;
        }
        return handle==0 ? 0 : sequence;
    }
}
