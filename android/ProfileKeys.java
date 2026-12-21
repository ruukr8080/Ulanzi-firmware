package org.neuzot.dial;

import android.security.keystore.KeyProperties;
import android.security.keystore.KeyProtection;
import java.security.KeyStore;
import javax.crypto.SecretKey;
import javax.crypto.spec.SecretKeySpec;

final class ProfileKeys implements ProfileStore.Keys {
    private static final String PREFIX="neuzot-dial.pc.";

    private KeyStore open() throws Exception {
        KeyStore store=KeyStore.getInstance("AndroidKeyStore");
        store.load(null);
        return store;
    }

    public void put(String id,byte[] key) {
        if (key.length!=32) throw new IllegalArgumentException();
        KeyProtection protection=new KeyProtection.Builder(KeyProperties.PURPOSE_SIGN)
            .setDigests(KeyProperties.DIGEST_SHA256).build();
        try {
            open().setEntry(PREFIX+id,new KeyStore.SecretKeyEntry(
                new SecretKeySpec(key,KeyProperties.KEY_ALGORITHM_HMAC_SHA256)),protection);
        } catch (Exception e) {throw new IllegalStateException(e);}
    }

    SecretKey get(String id) {
        try {
            SecretKey key=(SecretKey)open().getKey(PREFIX+id,null);
            if (key==null) throw new IllegalStateException();
            return key;
        } catch (Exception e) {throw new IllegalStateException(e);}
    }

    public void delete(String id) {
        try {open().deleteEntry(PREFIX+id);}
        catch (Exception e) {throw new IllegalStateException(e);}
    }
}
