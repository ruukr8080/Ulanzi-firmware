package org.neuzot.dial;

import java.net.*;

public final class DiscoveryProbe {
    public static void main(String[] args) throws Exception {
        NetworkVisit visits=new NetworkVisit();
        long first=visits.changed(10);
        assert first!=0 && visits.changed(10)==first; // INTERNET/VALIDATED changed only
        assert visits.changed(0)==0;
        long next=visits.changed(10);
        assert next!=0 && next!=first;
        assert visits.changed(11)!=next;

        InetSocketAddress old=Wire.address("192.168.1.2"), pc=Wire.address("192.168.1.42");
        InetAddress local=InetAddress.getByName("192.168.1.100");
        assert CandidateSet.onLink(pc,local,24);
        assert !CandidateSet.onLink(Wire.address("192.168.2.1"),local,24);
        assert !CandidateSet.onLink(new InetSocketAddress(pc.getAddress(),123),local,24);
        assert !CandidateSet.onLink(new InetSocketAddress("8.8.8.8",39170),local,0);
        assert !CandidateSet.onLink(Wire.address("192.168.1.255"),local,24);

        boolean[] bound={false};
        Wire boundWire=new Wire(pc,null,socket->{
            assert !socket.isConnected();
            bound[0]=true;
            throw new java.io.IOException();
        });
        try {boundWire.send(0); throw new AssertionError();}
        catch (java.io.IOException expected) {assert bound[0];}

        ControlPolicy policy=new ControlPolicy();
        policy.configure("pc",ControlPolicy.Mode.PC_ONLY,ControlPolicy.Policy.DENY);
        policy.enable(true);
        policy.visit(next);
        int[] probes={0}, commandsToOldIp={0};
        CandidateSet.Probe fake=(address,action)->{
            probes[0]++;
            if (address.equals(old) && action!=0) commandsToOldIp[0]++;
            return address.equals(pc);
        };
        if (policy.canProbe()) new CandidateSet(policy.epoch()).probe(old,fake);
        assert probes[0]==0;
        policy.configure("pc",ControlPolicy.Mode.PC_ONLY,ControlPolicy.Policy.AUTO);
        long epoch=policy.epoch();
        CandidateSet round=new CandidateSet(epoch);
        round.probe(old,fake);
        round.probe(pc,fake);
        round.probe(pc,fake);
        assert commandsToOldIp[0]==0 && probes[0]==2;
        assert round.unique(epoch).getAddress().getHostAddress().equals("192.168.1.42");
        round.accept(epoch-1,old,true);
        assert pc.equals(round.unique(epoch));
        round.accept(epoch,old,true);
        assert round.unique(epoch)==null;
        CandidateSet late=new CandidateSet(epoch);
        policy.enable(false);
        late.stop();
        late.accept(epoch,pc,true);
        assert late.unique(epoch)==null && late.unique(policy.epoch())==null;
        late.probe(old,fake);
        assert probes[0]==2;
        System.out.println("DiscoveryProbe passed");
    }
}
