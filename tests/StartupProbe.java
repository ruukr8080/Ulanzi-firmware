package org.neuzot.dial;

public final class StartupProbe {
    public static void main(String[] args) {
        for (int mask=0;mask<16;mask++) {
            boolean d=(mask&1)!=0, e=(mask&2)!=0, u=(mask&4)!=0, p=(mask&8)!=0;
            assert Startup.shouldResume(d,e,u,p)==(d && e && u && p);
        }
        assert !Startup.shouldResume(true,false,true,true); // stopped before reboot
        assert !Startup.shouldResume(true,true,true,false); // permission revoked
        for (boolean previous:new boolean[]{false,true}) {
            boolean[] enabled={previous};
            String error=Startup.enable(previous,value->{
                enabled[0]=value;
                return false; // disk failed after updating memory, even on rollback
            });
            assert error.contains("저장") && enabled[0]==previous;
            assert Startup.shouldResume(true,enabled[0],true,true)==previous;
        }
        assert Startup.enable(false,value->value)==null;
        assert Startup.stopWarning(true)==null;
        assert Startup.stopWarning(false).contains("접근성 설정");
        System.out.println("StartupProbe passed");
    }
}
