package org.neuzot.dial;

final class RouterProbe {
    private final ControlPolicy policy=new ControlPolicy();
    private final KeyRouter router;
    private int prompts;

    RouterProbe() {
        Mapping map=new Mapping();
        map.learn(0,LockedKeys.signal(24,115,0));
        map.learn(2,LockedKeys.signal(164,113,0));
        policy.configure("demo",ControlPolicy.Mode.PC_ONLY,ControlPolicy.Policy.AUTO);
        policy.enable(true);
        policy.visit(1);
        policy.availability(true);
        router=new KeyRouter(map,policy,()->prompts++);
        router.resolve(7);
    }

    private int volume(boolean down,boolean repeat) {
        return router.route(7,24,115,0,down,repeat);
    }

    private int sendsAcrossFold() {
        int sends=router.route(7,164,113,0,true,false)>0 ? 1 : 0;
        router.resolve(7);
        assert router.route(7,164,113,0,true,true)==-1;
        if (router.route(7,164,113,0,true,false)>0) sends++;
        assert router.route(7,164,113,1,false,false)==-1;
        return sends;
    }

    private int releaseAfterModeChange() {
        assert volume(true,false)==1;
        assert volume(true,true)==1;
        policy.configure("demo",ControlPolicy.Mode.AUTO_SWITCH,ControlPolicy.Policy.AUTO);
        policy.availability(false);
        assert volume(true,true)==-1;
        return volume(false,false);
    }

    private int phoneVolumeKey() { return router.route(1,24,115,0,true,false); }
    private int unregisteredKey() { return router.route(7,25,114,0,true,false); }

    private void registration() {
        KeyRouter.Registration held=new KeyRouter.Registration();
        assert held.route(7,24,115,true,false,false)==0;
        assert held.route(7,24,115,true,true,true)==0;
        assert held.route(7,24,115,false,false,true)==0;
        assert held.route(7,24,115,true,false,true)==1;
        assert held.active();
        // Switching learning slots or stopping control cannot orphan a consumed down.
        assert held.needsFilter(false,false);
        held.resolve(7);
        assert held.route(7,24,115,true,true,true)==-1;
        assert held.route(7,24,115,false,false,true)==-1;
        assert !held.needsFilter(false,false);
        assert held.needsFilter(false,true);
        assert held.route(7,24,115,true,false,true)==1;
        held.resolve(0);
        assert !held.needsFilter(false,false);
        assert held.route(7,24,115,true,false,true)==1;
        assert held.route(7,24,115,true,true,false)==-1;
        assert held.route(1,24,115,false,false,false)==0;
        assert held.route(7,24,115,false,false,false)==-1;
        assert !held.active();
        assert held.route(7,24,115,false,false,false)==0;
    }

    private void check() {
        registration();
        assert phoneVolumeKey()==0;
        assert unregisteredKey()==0;
        assert sendsAcrossFold()==1;
        assert releaseAfterModeChange()==-1;
        assert volume(true,false)==0;
        policy.availability(true);
        assert volume(true,true)==0;
        assert volume(false,false)==0;
        policy.configure("demo",ControlPolicy.Mode.AUTO_SWITCH,ControlPolicy.Policy.ASK);
        for (int i=0;i<10;i++) {
            assert volume(true,false)==-1;
            if (i<9) assert volume(false,false)==-1;
        }
        assert prompts==1;
        policy.answer(policy.pendingToken(),true);
        policy.availability(true);
        assert volume(true,true)==-1;
        assert volume(false,false)==-1;
        assert volume(true,false)==1;
        router.resolve(-1);
        assert volume(false,false)==0;
        router.resolve(8);
        assert volume(true,false)==0;
        assert router.route(8,24,115,0,true,false)==1;
        router.removed(8);
        router.resolve(8);
        assert router.route(8,24,115,0,true,true)==0;
        assert router.route(8,24,115,0,true,false)==1;
        policy.visit(2);
        assert router.route(8,24,115,0,true,true)==-1;
        assert prompts==1;
    }

    public static void main(String[] args) {
        new RouterProbe().check();
        System.out.println("RouterProbe passed");
    }
}
