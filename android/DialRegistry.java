package org.neuzot.dial;

final class DialRegistry {
    static final class Device {
        final int id;
        final String descriptor;
        final boolean external, virtual;

        Device(int id, String descriptor, boolean external, boolean virtual) {
            this.id=id;
            this.descriptor=descriptor;
            this.external=external;
            this.virtual=virtual;
        }
    }

    static boolean eligible(int id, boolean external, boolean virtual) {
        return id>0 && external && !virtual;
    }

    static int resolve(String descriptor, Device[] devices) {
        if (descriptor==null || descriptor.trim().isEmpty()) return 0;
        int match=0;
        for (Device d:devices) {
            if (!eligible(d.id,d.external,d.virtual) || !descriptor.equals(d.descriptor)) continue;
            if (match!=0) return -1;
            match=d.id;
        }
        return match;
    }
}
