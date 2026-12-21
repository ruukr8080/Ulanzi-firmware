package org.neuzot.dial;

import java.io.*;
import java.net.*;
import java.security.*;
import javax.crypto.Mac;
import javax.crypto.SecretKey;
import javax.crypto.spec.SecretKeySpec;

final class Wire {
    final InetSocketAddress address;
    private final SecretKey key;
    interface Binder {void bind(Socket socket) throws IOException;}
    private final Binder binder;
    private Socket active;
    private boolean cancelled;

    Wire(InetSocketAddress address,SecretKey key) {
        this(address,key,null);
    }

    Wire(InetSocketAddress address,SecretKey key,Binder binder) {
        this.binder=binder;
        if (address.isUnresolved() || (!address.getAddress().isSiteLocalAddress()
            && !address.getAddress().isLoopbackAddress())) throw new IllegalArgumentException();
        this.address=address;
        this.key=key;
    }

    static InetSocketAddress address(String host) throws IOException {
        if (!host.matches("[0-9]{1,3}(\\.[0-9]{1,3}){3}")) throw new IllegalArgumentException();
        InetAddress ip=InetAddress.getByName(host);
        if (!ip.isSiteLocalAddress() || !host.equals(ip.getHostAddress())) throw new IllegalArgumentException();
        return new InetSocketAddress(ip,39170);
    }

    synchronized void cancel() {
        cancelled=true;
        if (active!=null) try {active.close();} catch (IOException ignored) {}
    }

    Wire(String host, String secret) throws IOException {
        this(host, secret, 39170);
    }

    Wire(String host, String secret, int port) throws IOException {
        if (!host.matches("[0-9]{1,3}(\\.[0-9]{1,3}){3}") || !secret.matches("[0-9a-fA-F]{64}"))
            throw new IllegalArgumentException();
        InetAddress ip = InetAddress.getByName(host);
        if (!ip.isSiteLocalAddress() && !ip.isLoopbackAddress()) throw new IllegalArgumentException();
        address = new InetSocketAddress(ip, port);
        binder=null;
        key=new SecretKeySpec(parseKey(secret),"HmacSHA256");
    }

    static byte[] parseKey(String secret) {
        if (!secret.matches("[0-9a-fA-F]{64}")) throw new IllegalArgumentException();
        byte[] bytes = new byte[32];
        for (int i=0; i<32; i++) bytes[i]=(byte)Integer.parseInt(secret.substring(i*2,i*2+2),16);
        return bytes;
    }

    private byte[] tag(byte[] nonce, int role, int value) throws GeneralSecurityException {
        Mac mac = Mac.getInstance("HmacSHA256");
        mac.init(key);
        mac.update(new byte[]{'N','D','1'});
        mac.update(nonce);
        mac.update((byte)role);
        mac.update((byte)value);
        return mac.doFinal();
    }

    int send(int action) throws IOException, GeneralSecurityException {
        try (Socket socket = new Socket()) {
            synchronized (this) {
                if (cancelled || active!=null) throw new IOException();
                active=socket;
            }
            try {return exchange(socket,action);}
            finally {synchronized (this) {active=null;}}
        }
    }

    private int exchange(Socket socket,int action) throws IOException, GeneralSecurityException {
        if (binder!=null) binder.bind(socket);
        socket.connect(address, 1000);
        socket.setSoTimeout(1500);
        DataInputStream in = new DataInputStream(socket.getInputStream());
        byte[] nonce = new byte[32], proof = new byte[32];
        in.readFully(nonce);
        in.readFully(proof);
        if (!MessageDigest.isEqual(proof,tag(nonce,0,0))) throw new SecurityException();
        if (action == 0) return 0; // Authenticated probe, no command.
        DataOutputStream out = new DataOutputStream(new BufferedOutputStream(socket.getOutputStream()));
        out.writeByte(action);
        out.write(tag(nonce,1,action));
        out.flush();
        socket.setSoTimeout(4000);
        int result = in.readUnsignedByte();
        in.readFully(proof);
        if (!MessageDigest.isEqual(proof,tag(nonce,2,result))) throw new SecurityException();
        return result;
    }
}
