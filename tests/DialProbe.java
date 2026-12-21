package org.neuzot.dial;

import org.neuzot.dial.DialRegistry.Device;

final class DialProbe {
    private static int resolveAfterReplug(int oldId, int newId) {
        assert DialRegistry.resolve("dial", new Device[]{new Device(oldId,"dial",true,false)}) == oldId;
        assert DialRegistry.resolve("dial", new Device[0]) == 0;
        return DialRegistry.resolve("dial", new Device[]{new Device(newId,"dial",true,false)});
    }

    private static int reusedIdWithOtherDescriptor() {
        return DialRegistry.resolve("dial", new Device[]{new Device(14,"keyboard",true,false)});
    }

    private static int duplicateDescriptors() {
        return DialRegistry.resolve("dial", new Device[]{
            new Device(14,"dial",true,false), new Device(21,"dial",true,false)});
    }

    public static void main(String[] args) {
        assert resolveAfterReplug(14,21)==21;
        assert reusedIdWithOtherDescriptor()==0;
        assert duplicateDescriptors()==-1;
        Device[] excluded = {new Device(1,"dial",false,false), new Device(2,"dial",true,true),
            new Device(0,"dial",true,false), new Device(-1,"dial",true,false)};
        assert DialRegistry.resolve("dial",excluded)==0;
        assert DialRegistry.resolve(null,excluded)==0;
        assert DialRegistry.resolve("",new Device[]{new Device(1,"",true,false)})==0;
        System.out.println("DialProbe passed");
    }
}
