package org.neuzot.dial;

import com.google.zxing.BarcodeFormat;
import com.google.zxing.common.BitMatrix;
import com.google.zxing.qrcode.QRCodeWriter;
import java.awt.image.BufferedImage;
import java.nio.file.*;
import javax.swing.*;

public final class ShowQR {
    static BitMatrix encode(String ip, String key) throws Exception {
        String text = "neuzot-dial-v1:" + ip + ":" + key;
        new Pairing(text);
        return new QRCodeWriter().encode(text, BarcodeFormat.QR_CODE, 450, 450);
    }

    public static void main(String[] args) throws Exception {
        BitMatrix qr = encode(args[0], Files.readString(Path.of(args[1])).trim());
        BufferedImage image = new BufferedImage(450,450,BufferedImage.TYPE_INT_RGB);
        for (int y=0; y<450; y++) for (int x=0; x<450; x++)
            image.setRGB(x,y,qr.get(x,y) ? 0 : 0xffffff);
        SwingUtilities.invokeLater(() -> {
            JFrame window = new JFrame("Neuzot Dial  ·  " + args[0]);
            window.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
            window.add(new JLabel(new ImageIcon(image)));
            window.pack();
            window.setResizable(false);
            window.setLocationRelativeTo(null);
            window.setVisible(true);
            new Timer(300000, e -> System.exit(0)).start();
        });
    }
}
