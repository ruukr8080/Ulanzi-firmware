package org.neuzot.dial;

import java.nio.file.*;

public class Probe {
    public static void main(String[] args) throws Exception {
        TransferStatus report=new TransferStatus();
        assert report.input("K24",null,0,false).contains("미등록");
        assert report.input("K25","반시계 방향",0,false).contains("전송 안 함");
        assert report.input("K164","누름",3,true).contains("반복 제외");
        report.reply("음량 +",2);
        assert report.summary().contains("모의 실행") && report.summary().contains("누적 0건");
        report.reply("음량 +",1);
        report.reply("음량 +",0);
        report.skip();
        assert report.summary().contains("실행 실패") && report.summary().contains("누적 1건");
        assert report.summary().contains("생략 1건");
        assert TransferStatus.error(new SecurityException()).contains("인증 실패");
        assert TransferStatus.error(new java.io.IOException()).contains("연결 실패");
        assert Mapping.accepts(9,9,true,false,true);
        assert !Mapping.accepts(9,2,true,false,true);
        assert !Mapping.accepts(9,9,false,false,true);
        assert !Mapping.accepts(9,9,true,true,true);
        assert !Mapping.accepts(9,9,true,false,false);
        assert !Mapping.accepts(-1,-1,true,false,true);
        assert LockedKeys.locked(false,false);
        assert LockedKeys.locked(false,true);
        assert LockedKeys.locked(true,true);
        assert !LockedKeys.locked(true,false);
        Mapping lockedMap=new Mapping();
        lockedMap.signals[0]="K24 S115 M0";
        lockedMap.signals[1]="K25 S114 M0";
        lockedMap.signals[2]="K164 S113 M0";
        lockedMap.signals[3]="K31 S46 M4096";
        LockedKeys keys=new LockedKeys(lockedMap);
        assert keys.event(false,24,115,0,true,false)==0;
        assert keys.event(true,24,115,0,true,false)==1;
        assert keys.event(true,24,115,0,true,true)==1;
        assert keys.event(false,24,115,0,false,false)==-1;
        assert keys.event(true,25,114,0,true,false)==2;
        assert keys.event(true,164,113,0,true,false)==3;
        assert keys.event(true,164,113,0,true,true)==-1;
        assert keys.event(true,164,113,0,false,false)==-1;
        assert keys.event(true,31,46,4096,true,false)==0;
        lockedMap.actions[3]=5;
        assert keys.event(true,31,46,0,true,false)==0;
        assert keys.event(true,31,46,4096,true,false)==5;
        assert keys.event(true,31,46,0,false,false)==-1;
        assert keys.event(true,99,15,0,true,false)==0;
        for (int id=1;id<=6;id++) {
            lockedMap.actions[3]=id;
            assert keys.event(true,31,46,4096,true,false)==id;
        }
        Mapping m=new Mapping();
        for (int code=0;code<=400;code++)
            assert Mapping.volumeKey(code)==(code==24 || code==25);
        assert !m.misplacedMute();
        m.signals[0]="K164 S113 M0";
        assert m.misplacedMute();
        m.signals[2]="K85 S164 M0";
        assert !m.misplacedMute();
        m.signals[2]=null;
        for (int i=0;i<10;i++) {
            assert m.learn(i,"K"+i)==-1;
            assert m.slot("K"+i)==i;
        }
        assert m.learn(3,"K2")==2 && m.slot("K3")==3;
        String key=Files.readString(Path.of(args[0])).trim();
        int port=Integer.parseInt(args[1]);
        Wire w=new Wire("127.0.0.1",key,port);
        assert w.send(0)==0;
        for (int i=1;i<=6;i++) {
            int status=w.send(i);
            assert status==Integer.parseInt(args[2]);
        }
        try {
            new Wire("127.0.0.1","00".repeat(32),port).send(0);
            throw new AssertionError("wrong key accepted");
        } catch (SecurityException expected) {}
    }
}
