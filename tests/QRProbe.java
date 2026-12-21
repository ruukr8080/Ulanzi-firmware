package org.neuzot.dial;

import com.google.zxing.common.BitMatrix;
import java.nio.file.*;

public class QRProbe {
    public static void main(String[] args) throws Exception {
        String host=args[0], key=Files.readString(Path.of(args[1])).trim();
        BitMatrix qr=ShowQR.encode(host,key);
        byte[] pixels=new byte[450*450];
        for(int y=0;y<450;y++) for(int x=0;x<450;x++)
            pixels[(449-x)*450+y]=(byte)(qr.get(x,y)?0:255);
        Pairing pair=Pairing.decode(pixels,450,450);
        assert pair.host.equals(host) && pair.secret.equals(key);
        for(String invalid:new String[]{"https://example.com","neuzot-dial-v1:127.0.0.1:"+key,
                "neuzot-dial-v1:8.8.8.8:"+key,"neuzot-dial-v1:"+host+":bad",
                "neuzot-dial-v1:"+host+":"+key+":extra"}) {
            try {
                new Pairing(invalid);
                throw new AssertionError();
            } catch(IllegalArgumentException expected) {}
        }
        if(args.length==3) pair.client.send(0);
        System.out.println("QR decode and validation OK");
    }
}
