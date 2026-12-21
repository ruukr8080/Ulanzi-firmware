package org.neuzot.dial;

import com.google.zxing.*;
import com.google.zxing.qrcode.QRCodeReader;
import com.google.zxing.common.HybridBinarizer;
import java.io.IOException;

final class Pairing {
    final String host, secret;
    final Wire client;

    Pairing(String text) throws IOException {
        String[] parts = text.split(":", -1);
        if (parts.length != 3 || !parts[0].equals("neuzot-dial-v1"))
            throw new IllegalArgumentException();
        host = parts[1];
        secret = parts[2];
        client = new Wire(host, secret);
        if (!client.address.getAddress().isSiteLocalAddress()
                || !host.equals(client.address.getAddress().getHostAddress()))
            throw new IllegalArgumentException();
    }

    byte[] keyBytes() {return Wire.parseKey(secret);}

    static Pairing decode(byte[] data, int width, int height) throws ReaderException, IOException {
        LuminanceSource source = new PlanarYUVLuminanceSource(data,width,height,0,0,width,height,false);
        BinaryBitmap bitmap = new BinaryBitmap(new HybridBinarizer(source));
        return new Pairing(new QRCodeReader().decode(bitmap).getText());
    }
}
