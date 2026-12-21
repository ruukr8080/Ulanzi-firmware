package org.neuzot.dial;

import java.util.*;
import java.net.*;
import java.io.IOException;
import java.util.concurrent.*;
import javax.crypto.spec.SecretKeySpec;
import static org.neuzot.dial.ControlPolicy.Policy.*;

final class ProfileProbe implements ProfileStore.Storage, ProfileStore.Keys {
    final Map<String,String> values=new HashMap<>();
    final Map<String,byte[]> keys=new HashMap<>();
    boolean fail;
    public Map<String,String> read() {return new HashMap<>(values);}
    public void write(Map<String,String> data) {
        values.clear();
        values.putAll(data);
        if (fail) throw new IllegalStateException();
    }
    public void put(String id,byte[] key) {keys.put(id,key.clone());}
    public void delete(String id) {keys.remove(id);}

    ProfileStore store() {return new ProfileStore(this,this);}

    boolean removedProfileCannotResume() {
        store().remove("pc-b");
        assert keys.isEmpty() && store().selected()==null;
        try {store().select("pc-b");return false;}
        catch (IllegalArgumentException expected) {return store().all().size()==1;}
    }

    boolean failedPairingKeepsOldKey() {
        Map<String,String> before=read();
        byte[] old=keys.get("pc-b");
        fail=true;
        try {store().register("같은 이름","192.168.0.2",AUTO,new byte[32]);return false;}
        catch (IllegalStateException expected) {
            return keys.size()==1 && keys.get("pc-b")==old && store().selected().id.equals("pc-b")
                && store().all().size()==2 && before.equals(read());
        } finally {fail=false;}
    }

    void check() {
        ProfileStore s=store();
        s.save("pc-a","같은 이름","192.168.0.1",DENY);
        s.save("pc-b","같은 이름","192.168.0.2",ASK);
        put("pc-b",new byte[32]);
        s.select("pc-b");
        ProfileStore restored=store();
        assert restored.selected().id.equals("pc-b");
        assert restored.selected().policy==ASK;
        assert failedPairingKeepsOldKey();
        fail=true;
        Map<String,String> before=read();
        try {s.select("pc-a");throw new AssertionError();}
        catch (IllegalStateException expected) {assert before.equals(read());}
        try {s.save("pc-b","changed","192.168.0.3",AUTO);throw new AssertionError();}
        catch (IllegalStateException expected) {assert before.equals(read());}
        try {s.remove("pc-b");throw new AssertionError();}
        catch (IllegalStateException expected) {assert before.equals(read()) && keys.containsKey("pc-b");}
        fail=false;
        assert removedProfileCannotResume();
        String secret=UUID.randomUUID().toString().replace("-","");
        s.register("a:b","192.168.0.3",AUTO,secret.getBytes());
        String metadata=values.toString();
        assert !metadata.contains(secret);
        assert !metadata.contains(Base64.getEncoder().encodeToString(secret.getBytes()));
        assert !metadata.contains(Arrays.toString(secret.getBytes()));
        assert store().selected().name.equals("a:b") && keys.containsKey(store().selected().id);
    }

    static void cancelledProbeStops() throws Exception {
        try (ServerSocket server=new ServerSocket(0,1,InetAddress.getByName("127.0.0.1"))) {
            server.setSoTimeout(2000);
            Wire client=new Wire((InetSocketAddress)server.getLocalSocketAddress(),
                new SecretKeySpec(new byte[32],"HmacSHA256"));
            FutureTask<Boolean> task=new FutureTask<>(()->{
                try {client.send(0);return false;}
                catch (IOException cancelled) {return true;}
            });
            new Thread(task).start();
            try (Socket peer=server.accept()) {
                client.cancel();
                assert task.get(1,TimeUnit.SECONDS);
                peer.setSoTimeout(1000);
                assert peer.getInputStream().read()==-1;
            }
            try {client.send(1);throw new AssertionError();}
            catch (IOException expected) {}
        }
    }

    public static void main(String[] args) throws Exception {
        cancelledProbeStops();
        new ProfileProbe().check();
        System.out.println("ProfileProbe passed");
    }
}
